//! RPC handlers for Local AI status/config/discovery, 256-d INT8 embeddings reindexing,
//! 3-signal Hybrid GraphRAG, undoable Agent workflows, margin review, DB verification,
//! and feedback memory persistence.

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use chrono::Utc;
use la_ai::{
    build_follow_up_chips, build_outline_from_doc_or_prompt, build_slides_from_doc_or_prompt,
    check_destructive_gate, classify_intent, cluster_stickies_for_frames,
    cluster_stickies_for_kanban, detect_hardware_profile, discover_local_providers_sync,
    extract_collection_spec_from_nl, extract_feedback_hints, suggest_tags_and_links,
    synthesize_rag_answer_sync, verify_database_model,
};
use la_model::{
    AgentActionHint, AgentChangeItem, AgentExecutionResult, AgentExecutionStatus, AiConfig,
    AiFeedbackEvent, AiProviderKind, AiStatus, Block, BlockKind, DatabaseModel,
    DatabaseVerificationResult, DbCellValue, DbColumn, DbColumnType, DbGroupBy, DbView,
    DbViewKind, DetectedProvider, Doc, DocId, EdgelessElement, ElementKind,
    FeedbackRating, FontFamily, FramePreset, MarginReviewResult, MindmapLayout, MindmapStyle,
    ReindexStats, RichTextSpan, RpcData, SelectOption, SortDirection, Tag, TextAlign, TextMarks,
    VerificationSeverity, WorkspaceId, XYWH, new_id,
};
use la_query::RuleEvalContext;

use crate::error::{EngineError, EngineResult};
use crate::state::EngineInner;

fn load_providers_for_config(config: &AiConfig) -> Vec<DetectedProvider> {
    if config.provider_kind == AiProviderKind::LocalBuiltin {
        vec![la_ai::builtin_provider()]
    } else {
        discover_local_providers_sync()
    }
}

fn load_feedback_hints(inner: &EngineInner, workspace_id: &str, query: &str) -> Vec<String> {
    let Ok(rows) = inner.storage.list_ai_feedback_with_vectors(workspace_id, 30) else {
        return Vec::new();
    };
    let tuples: Vec<(AiFeedbackEvent, Vec<u8>, f32)> = rows
        .into_iter()
        .map(|r| (r.event, r.vec_int8, r.vec_scale))
        .collect();
    extract_feedback_hints(query, &tuples)
}

fn format_mcp_command(inner: &EngineInner) -> String {
    match inner.storage.data_dir() {
        Some(dir) => format!("la-mcp --data-dir \"{}\"", dir.display()),
        None => "la-mcp --data-dir ./.la-data".to_owned(),
    }
}

pub(crate) fn get_ai_status(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let hardware_profile = detect_hardware_profile();
    let active_config = inner.storage.get_ai_config(workspace_id)?.unwrap_or_default();
    let providers = discover_local_providers_sync();
    let indexed_vectors = inner.storage.count_ai_vectors(workspace_id)?;
    let feedback_count = inner.storage.count_ai_feedback(workspace_id)?;
    let mcp_command = format_mcp_command(inner);

    Ok(RpcData::AiStatus(Box::new(AiStatus {
        hardware_profile,
        providers,
        active_config,
        indexed_chunks: indexed_vectors,
        indexed_vectors,
        feedback_count,
        mcp_command,
    })))
}

pub(crate) fn update_ai_config(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    mut config: AiConfig,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    config.temperature = config.temperature.clamp(0.0, 2.0);
    config.max_rag_chunks = config.max_rag_chunks.clamp(1, 32);
    inner.storage.upsert_ai_config(workspace_id, &config)?;
    Ok(RpcData::AiConfig(Box::new(config)))
}

pub(crate) fn discover_local_providers() -> EngineResult<RpcData> {
    Ok(RpcData::DetectedProviders(discover_local_providers_sync()))
}

pub(crate) fn reindex_embeddings(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    la_search::reindex_workspace(inner.storage.conn(), workspace_id)?;
    let (docs_indexed, chunks_indexed) =
        la_search::reindex_workspace_vectors(inner.storage.conn(), workspace_id)?;
    let vectors_stored = inner.storage.count_ai_vectors(workspace_id)?;

    Ok(RpcData::ReindexStats(ReindexStats {
        docs_indexed,
        chunks_indexed,
        vectors_stored,
        dims: la_search::EMBED_DIMS,
    }))
}

pub(crate) fn hybrid_rag_query(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    query: String,
    scope_doc_id: Option<DocId>,
    limit: Option<usize>,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    if let Some(ref sid) = scope_doc_id {
        let _doc = inner.require_doc(workspace_id, sid)?;
    }
    let config = inner.storage.get_ai_config(workspace_id)?.unwrap_or_default();
    let eff_limit = limit.unwrap_or(config.max_rag_chunks).clamp(1, 32);

    let hits = la_search::hybrid_search(
        inner.storage.conn(),
        workspace_id,
        &query,
        scope_doc_id.as_deref(),
        eff_limit,
        config.enable_link_graph_boost,
    )?;
    let feedback_hints = if config.enable_feedback_memory {
        load_feedback_hints(inner, workspace_id, &query)
    } else {
        Vec::new()
    };
    let providers = load_providers_for_config(&config);
    let answer = synthesize_rag_answer_sync(query, hits, config, providers, feedback_hints);
    Ok(RpcData::RagAnswer(Box::new(answer)))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn submit_ai_feedback(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    interaction_id: String,
    rating: FeedbackRating,
    reason_tag: Option<String>,
    note: Option<String>,
    prompt: String,
    output_summary: String,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let event = AiFeedbackEvent {
        id: new_id(),
        workspace_id: workspace_id.clone(),
        interaction_id,
        rating,
        reason_tag,
        note,
        prompt,
        output_summary,
        created_at: Utc::now(),
    };
    let embed_text = format!(
        "{} {}",
        event.prompt,
        event.note.as_deref().unwrap_or("")
    );
    let (vec_int8, vec_scale) = la_search::embed_and_quantize_local(&embed_text);
    inner
        .storage
        .insert_ai_feedback(&event, &vec_int8, vec_scale)?;
    Ok(RpcData::AiFeedbackEvent(event))
}

pub(crate) fn list_ai_feedback(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    limit: Option<usize>,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let lim = limit.unwrap_or(50).clamp(1, 500);
    let events = inner.storage.list_ai_feedback(workspace_id, lim)?;
    Ok(RpcData::AiFeedbackList(events))
}

pub(crate) fn verify_database(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &str,
) -> EngineResult<RpcData> {
    let db = inner.require_database(workspace_id, database_id)?;
    let warnings = verify_database_model(&db, Utc::now().date_naive());
    let summary = format_verification_summary(&db.title, db.rows.len(), &warnings);
    Ok(RpcData::DatabaseVerificationResult(
        DatabaseVerificationResult {
            checked_rows: db.rows.len(),
            warnings,
            summary,
        },
    ))
}

fn format_verification_summary(
    db_title: &str,
    checked_rows: usize,
    warnings: &[la_model::VerificationWarning],
) -> String {
    if warnings.is_empty() {
        format!("Verified {checked_rows} row(s) in '{db_title}': no issues found.")
    } else {
        let errs = warnings
            .iter()
            .filter(|w| w.severity == VerificationSeverity::Error)
            .count();
        let warns = warnings
            .iter()
            .filter(|w| w.severity == VerificationSeverity::Warning)
            .count();
        let infos = warnings
            .iter()
            .filter(|w| w.severity == VerificationSeverity::Info)
            .count();
        format!(
            "Checked {checked_rows} row(s) in '{db_title}': found {} issue(s) ({errs} error, {warns} warning, {infos} info).",
            warnings.len()
        )
    }
}

pub(crate) fn run_margin_review(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let res = execute_margin_review(inner, workspace_id, doc_id)?;
    Ok(RpcData::MarginReviewResult(Box::new(res)))
}

fn execute_margin_review(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<MarginReviewResult> {
    let bundle = inner.require_doc_bundle(workspace_id, doc_id)?;
    let other_docs: Vec<(String, String)> = inner
        .storage
        .list_docs(workspace_id, false)?
        .into_iter()
        .filter(|d| d.id != *doc_id)
        .map(|d| (d.id, d.meta.title))
        .collect();

    let (comments_created, warnings) = la_ai::analyze_doc_for_margin_review(
        &bundle.doc,
        &other_docs,
        &bundle.databases,
        Utc::now().date_naive(),
    );

    if !comments_created.is_empty() {
        let before = bundle.doc.clone();
        let mut after = bundle.doc;
        after.comments.extend(comments_created.clone());
        after.revision = after.revision.saturating_add(1);
        after.meta.updated_at = Utc::now();
        inner.commit_doc_change(before, &after, "AI margin review", Vec::new())?;
    }

    let summary = format!(
        "Created {} pencil margin comment(s) with {} diagnostic warning(s).",
        comments_created.len(),
        warnings.len()
    );
    Ok(MarginReviewResult {
        interaction_id: new_id(),
        comments_created,
        warnings,
        summary,
    })
}

fn next_canvas_origin(doc: &Doc) -> [f64; 2] {
    let mut max_right = 0.0_f64;
    let mut min_y = 0.0_f64;
    let mut any = false;
    for el in doc.elements.values() {
        let right = el.xywh.x + el.xywh.w;
        if !any || right > max_right {
            max_right = right;
        }
        if !any || el.xywh.y < min_y {
            min_y = el.xywh.y;
        }
        any = true;
    }
    if any {
        [max_right + 160.0, min_y]
    } else {
        [80.0, 80.0]
    }
}

fn next_z_index(doc: &Doc) -> i64 {
    doc.elements
        .values()
        .map(|e| e.z_index)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

fn resolve_target_doc_id(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: Option<&DocId>,
) -> EngineResult<DocId> {
    if let Some(did) = doc_id {
        let _ = inner.require_doc(workspace_id, did)?;
        return Ok(did.clone());
    }
    let docs = inner.storage.list_docs(workspace_id, false)?;
    docs.into_iter()
        .next()
        .map(|d| d.id)
        .ok_or_else(|| EngineError::NotFound("no active documents found in workspace".to_owned()))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_agent_action(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: Option<DocId>,
    prompt: String,
    action_hint: Option<AgentActionHint>,
    confirmed: Option<bool>,
) -> EngineResult<RpcData> {
    let started = Instant::now();
    let interaction_id = new_id();
    let _ws = inner.require_workspace(workspace_id)?;

    // 1. Destructive / bulk Confirmation Gate
    if let Some((reason, planned_actions)) = check_destructive_gate(&prompt, confirmed) {
        return Ok(RpcData::AgentExecutionResult(Box::new(
            AgentExecutionResult {
                interaction_id,
                status: AgentExecutionStatus::NeedsConfirmation,
                summary: "Confirmation required before executing destructive action.".to_owned(),
                confirmation_reason: Some(reason),
                planned_actions,
                changes: Vec::new(),
                verification_warnings: Vec::new(),
                follow_up_chips: Vec::new(),
                undo_doc_ids: Vec::new(),
                provider_used: la_ai::BUILTIN_PROVIDER_ID.to_owned(),
                latency_ms: started.elapsed().as_millis() as u64,
            },
        )));
    }

    // 2. Confirmed destructive execution path (still undoable where document-scoped!)
    if confirmed == Some(true) && check_destructive_gate(&prompt, None).is_some() {
        let res = execute_confirmed_destructive(inner, workspace_id, doc_id.as_ref(), &prompt, interaction_id, started)?;
        return Ok(RpcData::AgentExecutionResult(Box::new(res)));
    }

    let config = inner.storage.get_ai_config(workspace_id)?.unwrap_or_default();
    let providers = load_providers_for_config(&config);
    let intent = classify_intent(&prompt, action_hint, &config, &providers);
    let provider_used = la_ai::BUILTIN_PROVIDER_ID.to_owned();

    let (summary, planned_actions, changes, verification_warnings, undo_doc_ids, doc_mode) =
        match intent {
            AgentActionHint::OutlineToMindmap => {
                let target_id = resolve_target_doc_id(inner, workspace_id, doc_id.as_ref())?;
                let doc = inner.require_doc(workspace_id, &target_id)?;
                let mode = doc.meta.primary_mode;
                let before = doc.clone();
                let mut after = doc;
                let outline = build_outline_from_doc_or_prompt(&after, &prompt);
                let root = la_io::import_outline_to_mindmap(&outline);
                let origin = next_canvas_origin(&after);
                let layout =
                    la_canvas::layout_mindmap(&root, origin, MindmapLayout::Balanced, MindmapStyle::One);
                let elem_id = new_id();
                let z = next_z_index(&after);
                let now = Utc::now();
                let node_count = count_mindmap_nodes(&root);
                after.elements.insert(
                    elem_id.clone(),
                    EdgelessElement {
                        id: elem_id.clone(),
                        xywh: layout.bounds,
                        rotate: 0.0,
                        z_index: z,
                        locked: false,
                        opacity: 1.0,
                        group_id: None,
                        frame_id: None,
                        kind: ElementKind::Mindmap {
                            layout: MindmapLayout::Balanced,
                            style: MindmapStyle::One,
                            root: Box::new(root),
                        },
                        created_at: now,
                        updated_at: now,
                    },
                );
                after.revision = after.revision.saturating_add(1);
                after.meta.updated_at = now;
                inner.commit_doc_change(before, &after, "AI outline to mindmap", Vec::new())?;
                (
                    format!("Created a {node_count}-node mindmap from '{}' on the Edgeless canvas.", after.meta.title),
                    vec!["Extract document outline".to_owned(), "Auto-layout balanced mindmap".to_owned()],
                    vec![AgentChangeItem {
                        kind: "mindmap".to_owned(),
                        target_id: elem_id,
                        doc_id: Some(target_id.clone()),
                        label: format!("Mindmap: {}", after.meta.title),
                        detail: format!("{node_count} nodes added"),
                    }],
                    Vec::new(),
                    vec![target_id],
                    Some(mode),
                )
            }
            AgentActionHint::OutlineToSlides => {
                let target_id = resolve_target_doc_id(inner, workspace_id, doc_id.as_ref())?;
                let doc = inner.require_doc(workspace_id, &target_id)?;
                let mode = doc.meta.primary_mode;
                let before = doc.clone();
                let mut after = doc;
                let drafts = build_slides_from_doc_or_prompt(&after, &prompt);
                let origin = next_canvas_origin(&after);
                let slide_w = 960.0_f64;
                let slide_h = 540.0_f64;
                let gap = 120.0_f64;
                let base_order = after
                    .elements
                    .values()
                    .filter_map(|e| match e.kind {
                        ElementKind::Frame { order, .. } => Some(order + 1),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(0);
                let mut z = next_z_index(&after);
                let now = Utc::now();
                let mut changes = Vec::new();
                let mut count = 0usize;

                for (idx, slide) in drafts.into_iter().enumerate() {
                    let frame_id = new_id();
                    let fx = origin[0] + idx as f64 * (slide_w + gap);
                    let fy = origin[1];
                    after.elements.insert(
                        frame_id.clone(),
                        EdgelessElement {
                            id: frame_id.clone(),
                            xywh: XYWH::new(fx, fy, slide_w, slide_h),
                            rotate: 0.0,
                            z_index: z,
                            locked: false,
                            opacity: 1.0,
                            group_id: None,
                            frame_id: None,
                            kind: ElementKind::Frame {
                                title: slide.title.clone(),
                                background: Some("#fbf8f1".to_owned()),
                                preset: FramePreset::Presentation16x9,
                                order: base_order + idx as i32,
                            },
                            created_at: now,
                            updated_at: now,
                        },
                    );
                    z += 1;

                    let title_el_id = new_id();
                    after.elements.insert(
                        title_el_id.clone(),
                        EdgelessElement {
                            id: title_el_id,
                            xywh: XYWH::new(fx + 56.0, fy + 48.0, slide_w - 112.0, 64.0),
                            rotate: 0.0,
                            z_index: z,
                            locked: false,
                            opacity: 1.0,
                            group_id: None,
                            frame_id: Some(frame_id.clone()),
                            kind: ElementKind::EdgelessText {
                                spans: vec![RichTextSpan {
                                    text: slide.title.clone(),
                                    marks: TextMarks {
                                        bold: true,
                                        ..TextMarks::default()
                                    },
                                }],
                                font_size: 32.0,
                                font_family: FontFamily::Serif,
                                color: "#22201d".to_owned(),
                                align: TextAlign::Left,
                            },
                            created_at: now,
                            updated_at: now,
                        },
                    );
                    z += 1;

                    if !slide.body_lines.is_empty() {
                        let body_text = slide
                            .body_lines
                            .iter()
                            .map(|l| format!("• {l}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        let body_el_id = new_id();
                        after.elements.insert(
                            body_el_id.clone(),
                            EdgelessElement {
                                id: body_el_id,
                                xywh: XYWH::new(fx + 56.0, fy + 136.0, slide_w - 112.0, 340.0),
                                rotate: 0.0,
                                z_index: z,
                                locked: false,
                                opacity: 1.0,
                                group_id: None,
                                frame_id: Some(frame_id.clone()),
                                kind: ElementKind::EdgelessText {
                                    spans: vec![RichTextSpan::plain(body_text)],
                                    font_size: 20.0,
                                    font_family: FontFamily::Sans,
                                    color: "#3d3934".to_owned(),
                                    align: TextAlign::Left,
                                },
                                created_at: now,
                                updated_at: now,
                            },
                        );
                        z += 1;
                    }

                    changes.push(AgentChangeItem {
                        kind: "frame".to_owned(),
                        target_id: frame_id,
                        doc_id: Some(target_id.clone()),
                        label: format!("Slide {}: {}", idx + 1, slide.title),
                        detail: format!("{} bullet line(s)", slide.body_lines.len()),
                    });
                    count += 1;
                }

                after.revision = after.revision.saturating_add(1);
                after.meta.updated_at = now;
                inner.commit_doc_change(before, &after, "AI outline to slides", Vec::new())?;
                (
                    format!("Generated {count} 16:9 presentation slide frame(s) in '{}'.", after.meta.title),
                    vec!["Split headings into slides".to_owned(), "Create 16:9 presentation frames with text".to_owned()],
                    changes,
                    Vec::new(),
                    vec![target_id],
                    Some(mode),
                )
            }
            AgentActionHint::StickiesToKanban => {
                let target_id = resolve_target_doc_id(inner, workspace_id, doc_id.as_ref())?;
                let bundle = inner.require_doc_bundle(workspace_id, &target_id)?;
                let mode = bundle.doc.meta.primary_mode;
                let before_doc = bundle.doc.clone();
                let before_dbs = bundle.databases.clone();
                let mut after_doc = bundle.doc;
                let mut after_dbs = bundle.databases;
                let buckets = cluster_stickies_for_kanban(&after_doc);

                let now = Utc::now();
                let db_id = new_id();
                let col_title_id = new_id();
                let col_status_id = new_id();
                let table_view_id = new_id();
                let kanban_view_id = new_id();

                let mut rows = Vec::new();
                let mut row_order = 0i64;
                for bucket in &buckets {
                    for text in &bucket.texts {
                        let mut cells = HashMap::new();
                        cells.insert(col_title_id.clone(), DbCellValue::Text(text.clone()));
                        cells.insert(
                            col_status_id.clone(),
                            DbCellValue::Select(Some(bucket.status_id.clone())),
                        );
                        rows.push(la_model::DbRow {
                            id: new_id(),
                            doc_id: None,
                            cells,
                            order: row_order,
                            created_at: now,
                            updated_at: now,
                        });
                        row_order += 1;
                    }
                }

                let db = DatabaseModel {
                    id: db_id.clone(),
                    workspace_id: workspace_id.clone(),
                    doc_id: target_id.clone(),
                    title: format!("{} Kanban Board", after_doc.meta.title),
                    columns: vec![
                        DbColumn {
                            id: col_title_id,
                            name: "Task".to_owned(),
                            column_type: DbColumnType::Title,
                            width: 260.0,
                        },
                        DbColumn {
                            id: col_status_id.clone(),
                            name: "Status".to_owned(),
                            column_type: DbColumnType::Select {
                                options: vec![
                                    SelectOption {
                                        id: "todo".to_owned(),
                                        label: "To Do".to_owned(),
                                        color: "#8e887f".to_owned(),
                                    },
                                    SelectOption {
                                        id: "in-progress".to_owned(),
                                        label: "In Progress".to_owned(),
                                        color: "#2c4f9e".to_owned(),
                                    },
                                    SelectOption {
                                        id: "done".to_owned(),
                                        label: "Done".to_owned(),
                                        color: "#3b7a4b".to_owned(),
                                    },
                                ],
                            },
                            width: 160.0,
                        },
                    ],
                    rows,
                    views: vec![
                        DbView {
                            id: kanban_view_id.clone(),
                            name: "Kanban Board".to_owned(),
                            kind: DbViewKind::Kanban,
                            filters: Vec::new(),
                            sorts: Vec::new(),
                            group_by: Some(DbGroupBy {
                                column_id: col_status_id,
                                direction: SortDirection::Asc,
                                hide_empty: false,
                            }),
                            hidden_column_ids: Vec::new(),
                            column_widths: BTreeMap::new(),
                            date_column_id: None,
                            cover_column_id: None,
                        },
                        DbView {
                            id: table_view_id,
                            name: "Table".to_owned(),
                            kind: DbViewKind::Table,
                            filters: Vec::new(),
                            sorts: Vec::new(),
                            group_by: None,
                            hidden_column_ids: Vec::new(),
                            column_widths: BTreeMap::new(),
                            date_column_id: None,
                            cover_column_id: None,
                        },
                    ],
                    active_view_id: kanban_view_id,
                    created_at: now,
                    updated_at: now,
                };
                let db_row_count = db.rows.len();
                let db_title = db.title.clone();
                after_dbs.push(db);

                let block_id = new_id();
                after_doc.root_block_ids.push(block_id.clone());
                after_doc.blocks.insert(
                    block_id.clone(),
                    Block {
                        id: block_id.clone(),
                        parent_id: None,
                        kind: BlockKind::Database {
                            database_id: db_id.clone(),
                        },
                        content: Vec::new(),
                        children: Vec::new(),
                        created_at: now,
                        updated_at: now,
                    },
                );
                after_doc.revision = after_doc.revision.saturating_add(1);
                after_doc.meta.updated_at = now;

                inner.commit_bundle_change(
                    before_doc,
                    &after_doc,
                    before_dbs,
                    after_dbs,
                    "AI stickies to Kanban",
                    Vec::new(),
                )?;
                (
                    format!("Converted {db_row_count} sticky/todo item(s) into Kanban database '{db_title}'."),
                    vec!["Cluster sticky notes into To Do / In Progress / Done".to_owned(), "Create inline Kanban database block".to_owned()],
                    vec![AgentChangeItem {
                        kind: "database".to_owned(),
                        target_id: db_id,
                        doc_id: Some(target_id.clone()),
                        label: db_title,
                        detail: format!("{db_row_count} Kanban row(s) created"),
                    }],
                    Vec::new(),
                    vec![target_id],
                    Some(mode),
                )
            }
            AgentActionHint::StickiesToFrames => {
                let target_id = resolve_target_doc_id(inner, workspace_id, doc_id.as_ref())?;
                let doc = inner.require_doc(workspace_id, &target_id)?;
                let mode = doc.meta.primary_mode;
                let before = doc.clone();
                let mut after = doc;
                let clusters = cluster_stickies_for_frames(&after);
                let origin = next_canvas_origin(&after);
                let mut z = next_z_index(&after);
                let now = Utc::now();
                let mut changes = Vec::new();
                let mut frame_x = origin[0];
                let frame_y = origin[1];

                for (idx, bucket) in clusters.into_iter().enumerate() {
                    let count = bucket.element_ids.len();
                    let cols = 2usize;
                    let rows_n = count.div_ceil(cols).max(1);
                    let fw = 520.0_f64;
                    let fh = 100.0 + rows_n as f64 * 170.0;
                    let frame_id = new_id();
                    after.elements.insert(
                        frame_id.clone(),
                        EdgelessElement {
                            id: frame_id.clone(),
                            xywh: XYWH::new(frame_x, frame_y, fw, fh),
                            rotate: 0.0,
                            z_index: z,
                            locked: false,
                            opacity: 1.0,
                            group_id: None,
                            frame_id: None,
                            kind: ElementKind::Frame {
                                title: bucket.label.clone(),
                                background: Some("#f7f4ec".to_owned()),
                                preset: FramePreset::Custom,
                                order: idx as i32,
                            },
                            created_at: now,
                            updated_at: now,
                        },
                    );
                    z += 1;

                    for (pos, el_id) in bucket.element_ids.iter().enumerate() {
                        if let Some(el) = after.elements.get_mut(el_id) {
                            let c = pos % cols;
                            let r = pos / cols;
                            el.xywh.x = frame_x + 36.0 + c as f64 * 230.0;
                            el.xywh.y = frame_y + 72.0 + r as f64 * 165.0;
                            el.frame_id = Some(frame_id.clone());
                            el.z_index = z;
                            el.updated_at = now;
                            z += 1;
                        }
                    }

                    changes.push(AgentChangeItem {
                        kind: "frame".to_owned(),
                        target_id: frame_id,
                        doc_id: Some(target_id.clone()),
                        label: bucket.label,
                        detail: format!("{count} sticky note(s) grouped"),
                    });
                    frame_x += fw + 80.0;
                }

                let frame_count = changes.len();
                if frame_count > 0 {
                    after.revision = after.revision.saturating_add(1);
                    after.meta.updated_at = now;
                    inner.commit_doc_change(before, &after, "AI stickies to frames", Vec::new())?;
                }
                (
                    if frame_count == 0 {
                        "No sticky notes found on the canvas to cluster into frames.".to_owned()
                    } else {
                        format!("Grouped sticky notes into {frame_count} labeled frame(s).")
                    },
                    vec!["Group sticky notes by color".to_owned(), "Arrange stickies inside labeled frames".to_owned()],
                    changes,
                    Vec::new(),
                    if frame_count > 0 { vec![target_id] } else { Vec::new() },
                    Some(mode),
                )
            }
            AgentActionHint::NlToCollection => {
                let ws = inner.require_workspace(workspace_id)?;
                let known_tags: Vec<String> = inner
                    .storage
                    .list_tags(workspace_id)?
                    .into_iter()
                    .map(|t| t.name)
                    .collect();
                let collection = extract_collection_spec_from_nl(workspace_id, &prompt, &known_tags);
                inner.storage.upsert_collection(&collection)?;

                let docs = inner.storage.list_docs(workspace_id, true)?;
                let mut ctx = RuleEvalContext::from_docs(&docs)
                    .with_first_day_of_week(ws.settings.calendar_first_day_of_week);
                if let Ok(graph) = la_search::build_link_graph(inner.storage.conn(), workspace_id) {
                    for node in graph.nodes {
                        if node.in_degree > 0 {
                            ctx.backlinked_doc_ids.insert(node.doc_id);
                        }
                    }
                }
                let matched = la_query::evaluate_collection_with_context(&docs, &collection, Utc::now(), &ctx);
                (
                    format!(
                        "Created smart collection '{}' with {} rule(s) matching {} doc(s).",
                        collection.name,
                        collection.rules.len(),
                        matched.len()
                    ),
                    vec!["Parse natural-language filter rules".to_owned(), "Save smart collection to workspace".to_owned()],
                    vec![AgentChangeItem {
                        kind: "collection".to_owned(),
                        target_id: collection.id,
                        doc_id: None,
                        label: collection.name,
                        detail: format!("{} rule(s), {} match(es)", collection.rules.len(), matched.len()),
                    }],
                    Vec::new(),
                    Vec::new(),
                    None,
                )
            }
            AgentActionHint::AutoTagAndLink => {
                let target_id = resolve_target_doc_id(inner, workspace_id, doc_id.as_ref())?;
                let doc = inner.require_doc(workspace_id, &target_id)?;
                let mode = doc.meta.primary_mode;
                let existing_tags = inner.storage.list_tags(workspace_id)?;
                let tag_names: Vec<String> = existing_tags.iter().map(|t| t.name.clone()).collect();
                let other_docs: Vec<(String, String)> = inner
                    .storage
                    .list_docs(workspace_id, false)?
                    .into_iter()
                    .filter(|d| d.id != target_id)
                    .map(|d| (d.id, d.meta.title))
                    .collect();

                let (new_tags, to_link) = suggest_tags_and_links(&doc, &tag_names, &other_docs);
                let before = doc.clone();
                let mut after = doc;
                let now = Utc::now();
                let mut changes = Vec::new();

                for tag_name in &new_tags {
                    if !existing_tags
                        .iter()
                        .any(|t| t.name.eq_ignore_ascii_case(tag_name))
                    {
                        let _ = inner.storage.upsert_tag(&Tag {
                            id: tag_name.to_lowercase(),
                            workspace_id: workspace_id.clone(),
                            name: tag_name.clone(),
                            color: "#2c4f9e".to_owned(),
                            created_at: now,
                        });
                    }
                    after.meta.tags.push(tag_name.clone());
                    changes.push(AgentChangeItem {
                        kind: "tag".to_owned(),
                        target_id: tag_name.clone(),
                        doc_id: Some(target_id.clone()),
                        label: format!("#{tag_name}"),
                        detail: "Added tag to document".to_owned(),
                    });
                }

                if !to_link.is_empty() {
                    let mut spans = vec![RichTextSpan::plain("Related Links: ")];
                    for (idx, (other_id, other_title)) in to_link.iter().enumerate() {
                        if idx > 0 {
                            spans.push(RichTextSpan::plain(", "));
                        }
                        spans.push(RichTextSpan {
                            text: format!("@{other_title}"),
                            marks: TextMarks {
                                doc_ref: Some(other_id.clone()),
                                ..TextMarks::default()
                            },
                        });
                        changes.push(AgentChangeItem {
                            kind: "link".to_owned(),
                            target_id: other_id.clone(),
                            doc_id: Some(target_id.clone()),
                            label: format!("[[{other_title}]]"),
                            detail: "Added clickable cross-link".to_owned(),
                        });
                    }
                    let bid = new_id();
                    after.root_block_ids.push(bid.clone());
                    after.blocks.insert(
                        bid.clone(),
                        Block {
                            id: bid,
                            parent_id: None,
                            kind: BlockKind::Paragraph,
                            content: spans,
                            children: Vec::new(),
                            created_at: now,
                            updated_at: now,
                        },
                    );
                }

                let mutated = !new_tags.is_empty() || !to_link.is_empty();
                if mutated {
                    after.revision = after.revision.saturating_add(1);
                    after.meta.updated_at = now;
                    inner.commit_doc_change(before, &after, "AI auto-tag and link", Vec::new())?;
                }
                (
                    format!(
                        "Added {} tag(s) and {} cross-link(s) on '{}'.",
                        new_tags.len(),
                        to_link.len(),
                        after.meta.title
                    ),
                    vec!["Match document text against workspace tags".to_owned(), "Insert clickable @doc cross-links for mentioned titles".to_owned()],
                    changes,
                    Vec::new(),
                    if mutated { vec![target_id] } else { Vec::new() },
                    Some(mode),
                )
            }
            AgentActionHint::VerifyDatabase => {
                let dbs = inner.storage.list_databases_for_workspace(workspace_id)?;
                let target_db = dbs
                    .iter()
                    .find(|db| prompt.contains(&db.id) || prompt.to_lowercase().contains(&db.title.to_lowercase()))
                    .or_else(|| {
                        doc_id.as_ref().and_then(|did| dbs.iter().find(|db| db.doc_id == *did))
                    })
                    .or_else(|| dbs.first())
                    .ok_or_else(|| EngineError::NotFound("no database found in workspace to verify".to_owned()))?;
                let warnings = verify_database_model(target_db, Utc::now().date_naive());
                let summary = format_verification_summary(&target_db.title, target_db.rows.len(), &warnings);
                (
                    summary,
                    vec![format!("Verify schema and bounds for database '{}'", target_db.title)],
                    Vec::new(),
                    warnings,
                    Vec::new(),
                    None,
                )
            }
            AgentActionHint::MarginReview | AgentActionHint::Auto => {
                let target_id = resolve_target_doc_id(inner, workspace_id, doc_id.as_ref())?;
                let mode = inner.require_doc(workspace_id, &target_id)?.meta.primary_mode;
                let review = execute_margin_review(inner, workspace_id, &target_id)?;
                let changes: Vec<AgentChangeItem> = review
                    .comments_created
                    .iter()
                    .map(|c| AgentChangeItem {
                        kind: "comment".to_owned(),
                        target_id: c.id.clone(),
                        doc_id: Some(target_id.clone()),
                        label: "Margin Note".to_owned(),
                        detail: c.body.clone(),
                    })
                    .collect();
                let mutated = !changes.is_empty();
                (
                    review.summary,
                    vec!["Scan document for contradictions, placeholders, open action items, and unlinked mentions".to_owned()],
                    changes,
                    review.warnings,
                    if mutated { vec![target_id] } else { Vec::new() },
                    Some(mode),
                )
            }
        };

    let follow_up_chips = build_follow_up_chips(intent, doc_mode);
    Ok(RpcData::AgentExecutionResult(Box::new(
        AgentExecutionResult {
            interaction_id,
            status: AgentExecutionStatus::Executed,
            summary,
            confirmation_reason: None,
            planned_actions,
            changes,
            verification_warnings,
            follow_up_chips,
            undo_doc_ids,
            provider_used,
            latency_ms: started.elapsed().as_millis() as u64,
        },
    )))
}

fn execute_confirmed_destructive(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: Option<&DocId>,
    prompt: &str,
    interaction_id: String,
    started: Instant,
) -> EngineResult<AgentExecutionResult> {
    let lower = prompt.to_lowercase();
    let mut changes = Vec::new();
    let mut undo_doc_ids = Vec::new();
    let summary;

    if lower.contains("empty trash") || lower.contains("purge trash") {
        let deleted = inner.storage.empty_trash(workspace_id)?;
        summary = format!("Emptied trash: permanently removed {deleted} trashed document(s).");
        changes.push(AgentChangeItem {
            kind: "trash".to_owned(),
            target_id: workspace_id.clone(),
            doc_id: None,
            label: "Empty Trash".to_owned(),
            detail: format!("{deleted} document(s) permanently deleted"),
        });
    } else if let Some(did) = doc_id {
        let doc = inner.require_doc(workspace_id, did)?;
        let before = doc.clone();
        let mut after = doc;
        let cleared_blocks = after.blocks.len();
        let cleared_elements = after.elements.len();
        if lower.contains("element") || lower.contains("canvas") || lower.contains("stick") {
            after.elements.clear();
        } else if lower.contains("block") {
            after.root_block_ids.clear();
            after.blocks.clear();
        } else {
            after.root_block_ids.clear();
            after.blocks.clear();
            after.elements.clear();
        }
        after.revision = after.revision.saturating_add(1);
        after.meta.updated_at = Utc::now();
        inner.commit_doc_change(before, &after, "Confirmed AI bulk clear", Vec::new())?;
        undo_doc_ids.push(did.clone());
        summary = format!(
            "Cleared content in '{}' ({cleared_blocks} block(s), {cleared_elements} canvas element(s)). Undo is available.",
            after.meta.title
        );
        changes.push(AgentChangeItem {
            kind: "docClear".to_owned(),
            target_id: did.clone(),
            doc_id: Some(did.clone()),
            label: after.meta.title,
            detail: "Cleared after confirmation".to_owned(),
        });
    } else {
        let docs = inner.storage.list_docs(workspace_id, false)?;
        let mut trashed = 0usize;
        for mut d in docs {
            let before = d.clone();
            d.meta.trashed = true;
            d.meta.trashed_at = Some(Utc::now());
            d.meta.updated_at = Utc::now();
            d.revision = d.revision.saturating_add(1);
            let did = d.id.clone();
            inner.commit_doc_change(before, &d, "Confirmed AI trash all docs", Vec::new())?;
            undo_doc_ids.push(did.clone());
            changes.push(AgentChangeItem {
                kind: "docTrash".to_owned(),
                target_id: did.clone(),
                doc_id: Some(did),
                label: d.meta.title,
                detail: "Moved to trash after confirmation".to_owned(),
            });
            trashed += 1;
        }
        summary = format!("Moved {trashed} document(s) to trash after confirmation.");
    }

    Ok(AgentExecutionResult {
        interaction_id,
        status: AgentExecutionStatus::Executed,
        summary,
        confirmation_reason: None,
        planned_actions: vec!["Executed confirmed destructive action".to_owned()],
        changes,
        verification_warnings: Vec::new(),
        follow_up_chips: Vec::new(),
        undo_doc_ids,
        provider_used: la_ai::BUILTIN_PROVIDER_ID.to_owned(),
        latency_ms: started.elapsed().as_millis() as u64,
    })
}

fn count_mindmap_nodes(node: &la_model::MindmapNode) -> usize {
    1 + node.children.iter().map(count_mindmap_nodes).sum::<usize>()
}

/// Helper invoked directly by `la-mcp` for raw hybrid search without answer synthesis.
pub(crate) fn hybrid_search_only(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    query: &str,
    scope_doc_id: Option<&str>,
    limit: usize,
) -> EngineResult<Vec<la_model::HybridHit>> {
    let _ws = inner.require_workspace(workspace_id)?;
    let config = inner.storage.get_ai_config(workspace_id)?.unwrap_or_default();
    let hits = la_search::hybrid_search(
        inner.storage.conn(),
        workspace_id,
        query,
        scope_doc_id,
        limit.clamp(1, 32),
        config.enable_link_graph_boost,
    )?;
    Ok(hits)
}
