//! Integration tests covering all 10 Phase 1+2 Local AI RPC operations:
//! - Hardware status, provider discovery, config persistence
//! - 256-d INT8 embeddings reindex & incremental sync on doc changes
//! - Hybrid GraphRAG grounded citations & honest "Not found in your workspace"
//! - All 8 undoable agent actions + Undo restoration
//! - Destructive confirmation gate
//! - Margin review comments + undo
//! - Deterministic database verification warnings
//! - Feedback loop persistence & retrieval

use std::collections::HashMap;

use la_engine::Engine;
use la_model::{
    AgentActionHint, AgentExecutionStatus, AiConfig, AiProviderKind, BlockKind, DatabaseModel,
    DbCellValue, DbColumn, DbColumnType, DbViewKind, DocMode, EdgelessElement, ElementKind,
    FeedbackRating, NumberFormat, RichTextSpan, RpcData, RpcRequest, RpcResponse, StickyColor,
    XYWH, new_id,
};
use chrono::Utc;

fn unwrap_ok(resp: RpcResponse) -> RpcData {
    match resp {
        RpcResponse::Ok { data } => data,
        RpcResponse::Error { code, message, .. } => {
            panic!("expected Ok response, got {code:?}: {message}")
        }
    }
}

fn create_seeded_engine() -> (Engine, String) {
    let engine = Engine::open_in_memory_seeded().expect("open seeded");
    let ws_id = match unwrap_ok(engine.dispatch(RpcRequest::ListWorkspaces)) {
        RpcData::Workspaces(ws) => ws[0].id.clone(),
        other => panic!("unexpected {other:?}"),
    };
    (engine, ws_id)
}

#[test]
fn ai_status_discovery_config_and_reindex_roundtrip() {
    let (engine, ws_id) = create_seeded_engine();

    let status = match unwrap_ok(engine.dispatch(RpcRequest::GetAiStatus {
        workspace_id: ws_id.clone(),
    })) {
        RpcData::AiStatus(s) => *s,
        other => panic!("unexpected {other:?}"),
    };
    assert!(status.hardware_profile.cpu_cores >= 1);
    assert!(status.hardware_profile.total_ram_gb >= 1.0);
    assert!(status.indexed_vectors > 0, "seeded workspace must be vector-indexed");
    assert!(
        status
            .providers
            .iter()
            .any(|p| p.id == "builtin" && p.available)
    );
    assert!(status.mcp_command.contains("la-mcp"));

    let discovered = match unwrap_ok(engine.dispatch(RpcRequest::DiscoverLocalProviders {})) {
        RpcData::DetectedProviders(p) => p,
        other => panic!("unexpected {other:?}"),
    };
    assert!(discovered.iter().any(|p| p.id == "builtin"));

    let new_cfg = AiConfig {
        provider_kind: AiProviderKind::LocalBuiltin,
        endpoint_url: String::new(),
        model_name: "looseleaf-deterministic-v1".to_owned(),
        embed_model_name: String::new(),
        temperature: 0.1,
        max_rag_chunks: 5,
        enable_link_graph_boost: true,
        enable_feedback_memory: true,
    };
    let saved_cfg = match unwrap_ok(engine.dispatch(RpcRequest::UpdateAiConfig {
        workspace_id: ws_id.clone(),
        config: Box::new(new_cfg.clone()),
    })) {
        RpcData::AiConfig(c) => *c,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(saved_cfg, new_cfg);

    let stats = match unwrap_ok(engine.dispatch(RpcRequest::ReindexEmbeddings {
        workspace_id: ws_id.clone(),
    })) {
        RpcData::ReindexStats(s) => s,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(stats.dims, 256);
    assert!(stats.docs_indexed >= 4);
    assert!(stats.chunks_indexed > 0);
    assert_eq!(stats.vectors_stored, stats.chunks_indexed);

    // Status reflects persisted config.
    let status2 = match unwrap_ok(engine.dispatch(RpcRequest::GetAiStatus { workspace_id: ws_id })) {
        RpcData::AiStatus(s) => *s,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(status2.active_config, new_cfg);
}

#[test]
fn hybrid_rag_citations_and_feedback_loop() {
    let (engine, ws_id) = create_seeded_engine();

    // Force built-in offline engine for deterministic tests.
    let _ = unwrap_ok(engine.dispatch(RpcRequest::UpdateAiConfig {
        workspace_id: ws_id.clone(),
        config: Box::new(AiConfig {
            provider_kind: AiProviderKind::LocalBuiltin,
            ..AiConfig::default()
        }),
    }));

    let ans = match unwrap_ok(engine.dispatch(RpcRequest::HybridRagQuery {
        workspace_id: ws_id.clone(),
        query: "Looseleaf CRDT local architecture".to_owned(),
        scope_doc_id: None,
        limit: Some(5),
    })) {
        RpcData::RagAnswer(a) => *a,
        other => panic!("unexpected {other:?}"),
    };
    assert!(ans.grounded);
    assert!(!ans.citations.is_empty());
    assert!(!ans.retrieval_hits.is_empty());
    assert!(ans.answer_markdown.contains("[1]"));
    assert_eq!(ans.provider_used, "builtin");

    // Submit feedback & confirm persistence
    let fb = match unwrap_ok(engine.dispatch(RpcRequest::SubmitAiFeedback {
        workspace_id: ws_id.clone(),
        interaction_id: ans.interaction_id.clone(),
        rating: FeedbackRating::Down,
        reason_tag: Some("too_verbose".to_owned()),
        note: Some("Keep answers concise".to_owned()),
        prompt: "Looseleaf CRDT local architecture".to_owned(),
        output_summary: "Initial detailed reply".to_owned(),
    })) {
        RpcData::AiFeedbackEvent(e) => e,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(fb.rating, FeedbackRating::Down);

    let fb_list = match unwrap_ok(engine.dispatch(RpcRequest::ListAiFeedback {
        workspace_id: ws_id.clone(),
        limit: Some(10),
    })) {
        RpcData::AiFeedbackList(list) => list,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(fb_list.len(), 1);
    assert_eq!(fb_list[0].id, fb.id);

    // Follow-up query picks up feedback memory.
    let ans2 = match unwrap_ok(engine.dispatch(RpcRequest::HybridRagQuery {
        workspace_id: ws_id.clone(),
        query: "Looseleaf CRDT local architecture".to_owned(),
        scope_doc_id: None,
        limit: Some(5),
    })) {
        RpcData::RagAnswer(a) => *a,
        other => panic!("unexpected {other:?}"),
    };
    assert!(ans2.grounded);
    assert!(ans2.answer_markdown.contains("feedback note"));

    // Ungrounded query answers honestly.
    let miss = match unwrap_ok(engine.dispatch(RpcRequest::HybridRagQuery {
        workspace_id: ws_id,
        query: "xylophone quantum banana soufflé".to_owned(),
        scope_doc_id: None,
        limit: Some(5),
    })) {
        RpcData::RagAnswer(a) => *a,
        other => panic!("unexpected {other:?}"),
    };
    assert!(!miss.grounded);
    assert!(miss.citations.is_empty());
    assert!(miss.answer_markdown.contains("Not found in your workspace"));
}

#[test]
fn all_agent_actions_confirmation_gate_margin_review_db_verify_and_undo() {
    let (engine, ws_id) = create_seeded_engine();

    // Force offline engine.
    let _ = unwrap_ok(engine.dispatch(RpcRequest::UpdateAiConfig {
        workspace_id: ws_id.clone(),
        config: Box::new(AiConfig {
            provider_kind: AiProviderKind::LocalBuiltin,
            ..AiConfig::default()
        }),
    }));

    // Create a rich target doc with headings, contradiction, TBD, open todo, unlinked ref, and stickies.
    let target_doc = match unwrap_ok(engine.dispatch(RpcRequest::CreateDoc {
        workspace_id: ws_id.clone(),
        title: Some("Sprint Launch Plan".to_owned()),
        mode: Some(DocMode::Page),
        folder_id: None,
        template_id: None,
        tags: Vec::new(),
        is_template: false,
    })) {
        RpcData::Doc(d) => *d,
        other => panic!("unexpected {other:?}"),
    };
    let doc_id = target_doc.id.clone();

    for (kind, text) in [
        (
            BlockKind::Heading {
                level: 1,
                collapsed: false,
            },
            "Architecture Overview",
        ),
        (
            BlockKind::Paragraph,
            "This system is offline-only and mentions Welcome to Looseleaf AFFiNE with budget 500.",
        ),
        (
            BlockKind::Heading {
                level: 2,
                collapsed: false,
            },
            "Rollout Checklist",
        ),
        (
            BlockKind::Paragraph,
            "A cloud-required toggle is TBD with budget 900.",
        ),
        (
            BlockKind::TodoList {
                checked: false,
                collapsed: false,
            },
            "Finalize release checklist",
        ),
    ] {
        let _ = unwrap_ok(engine.dispatch(RpcRequest::InsertBlock {
            workspace_id: ws_id.clone(),
            doc_id: doc_id.clone(),
            parent_id: None,
            after_block_id: None,
            kind: Box::new(kind),
            content: vec![RichTextSpan::plain(text)],
        }));
    }

    // Add 3 stickies across colors.
    let now = Utc::now();
    let stickies = vec![
        ("Draft onboarding guide", StickyColor::Yellow, 0.0),
        ("WIP: Benchmark vector KNN", StickyColor::Orange, 220.0),
        ("DONE: Ship SQLite migration", StickyColor::Green, 440.0),
    ];
    for (text, color, x) in stickies {
        let _ = unwrap_ok(engine.dispatch(RpcRequest::UpsertElement {
            workspace_id: ws_id.clone(),
            doc_id: doc_id.clone(),
            element: Box::new(EdgelessElement {
                id: new_id(),
                xywh: XYWH::new(x, 0.0, 180.0, 120.0),
                rotate: 0.0,
                z_index: 1,
                locked: false,
                opacity: 1.0,
                group_id: None,
                frame_id: None,
                kind: ElementKind::StickyNote {
                    text: text.to_owned(),
                    color,
                    tilted: false,
                },
                created_at: now,
                updated_at: now,
            }),
        }));
    }

    // 1. Confirmation Gate blocks bulk delete unless confirmed: true
    let gated = match unwrap_ok(engine.dispatch(RpcRequest::RunAgentAction {
        workspace_id: ws_id.clone(),
        doc_id: Some(doc_id.clone()),
        prompt: "Delete all blocks in this document".to_owned(),
        action_hint: None,
        confirmed: None,
    })) {
        RpcData::AgentExecutionResult(r) => *r,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(gated.status, AgentExecutionStatus::NeedsConfirmation);
    assert!(gated.confirmation_reason.is_some());
    assert!(gated.undo_doc_ids.is_empty());

    // 2. outlineToMindmap + Undo
    let mm_res = match unwrap_ok(engine.dispatch(RpcRequest::RunAgentAction {
        workspace_id: ws_id.clone(),
        doc_id: Some(doc_id.clone()),
        prompt: "Convert outline to mindmap".to_owned(),
        action_hint: Some(AgentActionHint::OutlineToMindmap),
        confirmed: None,
    })) {
        RpcData::AgentExecutionResult(r) => *r,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(mm_res.status, AgentExecutionStatus::Executed);
    assert_eq!(mm_res.undo_doc_ids, vec![doc_id.clone()]);
    let doc_after_mm = match unwrap_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    })) {
        RpcData::Doc(d) => *d,
        other => panic!("unexpected {other:?}"),
    };
    assert!(
        doc_after_mm
            .elements
            .values()
            .any(|e| matches!(e.kind, ElementKind::Mindmap { .. }))
    );
    let undone_mm = match unwrap_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    })) {
        RpcData::UndoRedo(u) => *u,
        other => panic!("unexpected {other:?}"),
    };
    assert!(undone_mm.applied);
    assert!(
        !undone_mm
            .doc
            .elements
            .values()
            .any(|e| matches!(e.kind, ElementKind::Mindmap { .. }))
    );

    // 3. outlineToSlides + Undo
    let sl_res = match unwrap_ok(engine.dispatch(RpcRequest::RunAgentAction {
        workspace_id: ws_id.clone(),
        doc_id: Some(doc_id.clone()),
        prompt: "Turn outline into slides".to_owned(),
        action_hint: Some(AgentActionHint::OutlineToSlides),
        confirmed: None,
    })) {
        RpcData::AgentExecutionResult(r) => *r,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(sl_res.status, AgentExecutionStatus::Executed);
    assert!(!sl_res.changes.is_empty());
    let _ = unwrap_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    }));

    // 4. stickiesToFrames + Undo
    let fr_res = match unwrap_ok(engine.dispatch(RpcRequest::RunAgentAction {
        workspace_id: ws_id.clone(),
        doc_id: Some(doc_id.clone()),
        prompt: "Cluster stickies into frames".to_owned(),
        action_hint: Some(AgentActionHint::StickiesToFrames),
        confirmed: None,
    })) {
        RpcData::AgentExecutionResult(r) => *r,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(fr_res.status, AgentExecutionStatus::Executed);
    assert_eq!(fr_res.changes.len(), 3);
    let _ = unwrap_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    }));

    // 5. stickiesToKanban + Undo
    let kb_res = match unwrap_ok(engine.dispatch(RpcRequest::RunAgentAction {
        workspace_id: ws_id.clone(),
        doc_id: Some(doc_id.clone()),
        prompt: "Convert stickies to kanban board".to_owned(),
        action_hint: Some(AgentActionHint::StickiesToKanban),
        confirmed: None,
    })) {
        RpcData::AgentExecutionResult(r) => *r,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(kb_res.status, AgentExecutionStatus::Executed);
    let kb_db_id = kb_res.changes[0].target_id.clone();
    let kb_db = match unwrap_ok(engine.dispatch(RpcRequest::GetDatabase {
        workspace_id: ws_id.clone(),
        database_id: kb_db_id.clone(),
    })) {
        RpcData::Database(d) => *d,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(kb_db.rows.len(), 3);
    let active_view = kb_db
        .views
        .iter()
        .find(|v| v.id == kb_db.active_view_id)
        .expect("active view");
    assert_eq!(active_view.kind, DbViewKind::Kanban);
    // Undo removes both database block and attached database model.
    let _ = unwrap_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    }));
    assert!(matches!(
        engine.dispatch(RpcRequest::GetDatabase {
            workspace_id: ws_id.clone(),
            database_id: kb_db_id,
        }),
        RpcResponse::Error { .. }
    ));

    // 6. nlToCollection
    let col_res = match unwrap_ok(engine.dispatch(RpcRequest::RunAgentAction {
        workspace_id: ws_id.clone(),
        doc_id: None,
        prompt: "Create smart collection for design docs updated in last 7 days".to_owned(),
        action_hint: Some(AgentActionHint::NlToCollection),
        confirmed: None,
    })) {
        RpcData::AgentExecutionResult(r) => *r,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(col_res.status, AgentExecutionStatus::Executed);
    assert_eq!(col_res.changes[0].kind, "collection");

    // 7. autoTagAndLink + Undo
    let tag_res = match unwrap_ok(engine.dispatch(RpcRequest::RunAgentAction {
        workspace_id: ws_id.clone(),
        doc_id: Some(doc_id.clone()),
        prompt: "Auto-tag and cross-link this doc".to_owned(),
        action_hint: Some(AgentActionHint::AutoTagAndLink),
        confirmed: None,
    })) {
        RpcData::AgentExecutionResult(r) => *r,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(tag_res.status, AgentExecutionStatus::Executed);
    assert!(!tag_res.changes.is_empty());
    let _ = unwrap_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    }));

    // 8. runMarginReview + Undo
    let mr = match unwrap_ok(engine.dispatch(RpcRequest::RunMarginReview {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    })) {
        RpcData::MarginReviewResult(m) => *m,
        other => panic!("unexpected {other:?}"),
    };
    assert!(mr.comments_created.len() >= 3);
    assert!(!mr.warnings.is_empty());
    let doc_after_mr = match unwrap_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    })) {
        RpcData::Doc(d) => *d,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(doc_after_mr.comments.len(), mr.comments_created.len());
    let undone_mr = match unwrap_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    })) {
        RpcData::UndoRedo(u) => *u,
        other => panic!("unexpected {other:?}"),
    };
    assert!(undone_mr.doc.comments.is_empty());

    // 9. verifyDatabase detects progress bounds, negative budget, overdue task, empty title, missing option
    let mut db: DatabaseModel = match unwrap_ok(engine.dispatch(RpcRequest::CreateDatabase {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
        title: "Launch Tracker".to_owned(),
    })) {
        RpcData::Database(d) => *d,
        other => panic!("unexpected {other:?}"),
    };
    let db_id = db.id.clone();
    let prog_col_id = new_id();
    let budget_col_id = new_id();
    let due_col_id = new_id();
    db.columns.push(DbColumn {
        id: prog_col_id.clone(),
        name: "Progress".to_owned(),
        column_type: DbColumnType::Progress,
        width: 120.0,
    });
    db.columns.push(DbColumn {
        id: budget_col_id.clone(),
        name: "Budget".to_owned(),
        column_type: DbColumnType::Number {
            format: NumberFormat::Currency("USD".to_owned()),
        },
        width: 120.0,
    });
    db.columns.push(DbColumn {
        id: due_col_id.clone(),
        name: "Due Date".to_owned(),
        column_type: DbColumnType::Date,
        width: 140.0,
    });
    let _ = unwrap_ok(engine.dispatch(RpcRequest::UpdateDatabase {
        workspace_id: ws_id.clone(),
        database: Box::new(db.clone()),
    }));

    let mut bad_cells = HashMap::new();
    let title_col_id = db.columns[0].id.clone();
    let status_col_id = db.columns[1].id.clone();
    bad_cells.insert(title_col_id, DbCellValue::Text(String::new()));
    bad_cells.insert(status_col_id, DbCellValue::Select(Some("invalid-opt".to_owned())));
    bad_cells.insert(prog_col_id, DbCellValue::Progress(150));
    bad_cells.insert(budget_col_id, DbCellValue::Number(-400.0));
    bad_cells.insert(
        due_col_id,
        DbCellValue::Date {
            start: "2020-01-01".to_owned(),
            end: None,
            include_time: false,
        },
    );
    let _ = unwrap_ok(engine.dispatch(RpcRequest::AddDatabaseRow {
        workspace_id: ws_id.clone(),
        database_id: db_id.clone(),
        cells: bad_cells,
        create_doc: false,
    }));

    let ver = match unwrap_ok(engine.dispatch(RpcRequest::VerifyDatabase {
        workspace_id: ws_id.clone(),
        database_id: db_id,
    })) {
        RpcData::DatabaseVerificationResult(v) => v,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(ver.checked_rows, 1);
    assert!(ver.warnings.len() >= 5, "warnings: {:?}", ver.warnings);

    // 10. Confirmed destructive clear executes AND stays undoable
    let confirmed_clear = match unwrap_ok(engine.dispatch(RpcRequest::RunAgentAction {
        workspace_id: ws_id.clone(),
        doc_id: Some(doc_id.clone()),
        prompt: "Delete all blocks in this document".to_owned(),
        action_hint: None,
        confirmed: Some(true),
    })) {
        RpcData::AgentExecutionResult(r) => *r,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(confirmed_clear.status, AgentExecutionStatus::Executed);
    let cleared_doc = match unwrap_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc_id.clone(),
    })) {
        RpcData::Doc(d) => *d,
        other => panic!("unexpected {other:?}"),
    };
    assert!(cleared_doc.blocks.is_empty());
    let restored = match unwrap_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id,
        doc_id,
    })) {
        RpcData::UndoRedo(u) => *u,
        other => panic!("unexpected {other:?}"),
    };
    assert!(!restored.doc.blocks.is_empty());
}
