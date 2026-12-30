//! Comprehensive integration test suite for `la-engine` covering all 83 RPC operations,
//! the starter workspace seeder, Undo/Redo, CRDT op logs, FTS5 search & link graphs,
//! Edgeless canvas geometry/routing/mindmaps/frames/SVG, multi-view Databases,
//! Collections, Tags, Folders, Favorites, Journals, Templates, Comments, and Import/Export.

use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Write as _};

use chrono::Utc;
use la_engine::{Engine, MindmapMutation};
use la_model::{
    Block, BlockKind, CanvasAlignment, CodePreviewMode, Collection, CollectionRule,
    ConnectorEndpoint, ConnectorMode, CustomPropertyDef, CustomPropertyType, CustomPropertyValue,
    DbCellValue, DbColumn, DbColumnType, DbFilter, DbSort, DbView, DbViewKind, Doc, DocMode,
    EdgelessBackground, EdgelessElement, ElementKind, ErrorCode, ExportFormat, FavoriteItem,
    FavoriteTarget, FilterMethod, FilterValue, FolderNode, FramePreset, GroupByParams,
    ImportFormat, MindmapLayout, MindmapNode, MindmapStyle, NumberFormat, OrderByParams,
    PaperStock, PointStyle, RichTextSpan, RpcData, RpcRequest, RpcResponse, RuleField, SearchQuery,
    ShapeStyle, ShapeType, SortDirection, Tag, TextMarks, Theme, Viewport, WorkspaceMeta,
    WorkspaceSettings, XYWH, ZOrderAction, new_id,
};

fn expect_ok(resp: RpcResponse) -> RpcData {
    match resp {
        RpcResponse::Ok { data } => data,
        RpcResponse::Error { code, message, .. } => {
            panic!("expected RpcResponse::Ok, got Error({code:?}): {message}")
        }
    }
}

fn expect_err(resp: RpcResponse, expected: ErrorCode) -> String {
    match resp {
        RpcResponse::Error { code, message, .. } => {
            assert_eq!(code, expected, "unexpected error message: {message}");
            message
        }
        RpcResponse::Ok { data } => panic!("expected Error({expected:?}), got Ok({data:?})"),
    }
}

fn create_test_workspace(engine: &Engine, name: &str) -> String {
    match expect_ok(engine.dispatch(RpcRequest::CreateWorkspace {
        name: name.to_owned(),
        icon: Some("book".to_owned()),
        description: Some("Test workspace".to_owned()),
    })) {
        RpcData::Workspace(ws) => ws.id,
        other => panic!("expected Workspace, got {other:?}"),
    }
}

fn create_test_doc(engine: &Engine, ws_id: &str, title: &str, mode: DocMode) -> Doc {
    match expect_ok(engine.dispatch(RpcRequest::CreateDoc {
        workspace_id: ws_id.to_owned(),
        title: Some(title.to_owned()),
        mode: Some(mode),
        folder_id: None,
        template_id: None,
        tags: Vec::new(),
        is_template: false,
    })) {
        RpcData::Doc(doc) => *doc,
        other => panic!("expected Doc, got {other:?}"),
    }
}

fn make_shape(id: &str, x: f64, y: f64, w: f64, h: f64, z: i64, text: &str) -> EdgelessElement {
    let now = Utc::now();
    EdgelessElement {
        id: id.to_owned(),
        xywh: XYWH::new(x, y, w, h),
        rotate: 0.0,
        z_index: z,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::Shape {
            shape_type: ShapeType::RoundedRect,
            style: ShapeStyle::Scribbled,
            fill: Some("#fbf6e9".to_owned()),
            stroke: "#2a2420".to_owned(),
            stroke_width: 2.0,
            dashed: false,
            text: text.to_owned(),
            font_size: 16.0,
            radius: 8.0,
        },
        created_at: now,
        updated_at: now,
    }
}

fn make_connector(
    id: &str,
    mode: ConnectorMode,
    src_id: &str,
    dst_id: &str,
    z: i64,
) -> EdgelessElement {
    let now = Utc::now();
    EdgelessElement {
        id: id.to_owned(),
        xywh: XYWH::new(0.0, 0.0, 10.0, 10.0),
        rotate: 0.0,
        z_index: z,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::Connector {
            mode,
            source: ConnectorEndpoint::Element {
                element_id: src_id.to_owned(),
                anchor: [1.0, 0.5],
            },
            target: ConnectorEndpoint::Element {
                element_id: dst_id.to_owned(),
                anchor: [0.0, 0.5],
            },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2c4f9e".to_owned(),
            stroke_width: 2.0,
            dashed: false,
            label: Some("connects".to_owned()),
            waypoints: Vec::new(),
        },
        created_at: now,
        updated_at: now,
    }
}

// =============================================================================
// 1. System & Starter Workspace Seeder Tests
// =============================================================================

#[test]
fn test_01_ping_and_health() {
    let engine = Engine::open_in_memory().expect("open");
    let data = expect_ok(engine.dispatch(RpcRequest::Ping));
    let RpcData::Health(info) = data else {
        panic!("expected Health");
    };
    assert_eq!(info.engine, "la-engine");
    assert!(info.local_only);
    assert!(!info.version.is_empty());
}

#[test]
fn test_02_open_disk_auto_seeds_starter_workspace_and_persists_across_reopen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ws_id = {
        let engine = Engine::open(dir.path()).expect("open disk");
        let RpcData::Workspaces(workspaces) = expect_ok(engine.dispatch(RpcRequest::ListWorkspaces))
        else {
            panic!("expected Workspaces");
        };
        assert_eq!(workspaces.len(), 1);
        assert_eq!(workspaces[0].meta.name, "My Looseleaf Studio");
        workspaces[0].id.clone()
    };

    // Reopening must NOT duplicate the seeded workspace.
    let reopened = Engine::open(dir.path()).expect("reopen disk");
    let RpcData::Workspaces(workspaces) = expect_ok(reopened.dispatch(RpcRequest::ListWorkspaces))
    else {
        panic!("expected Workspaces");
    };
    assert_eq!(workspaces.len(), 1);
    assert_eq!(workspaces[0].id, ws_id);
}

#[test]
fn test_03_seeded_workspace_contains_all_rich_starter_artifacts() {
    let engine = Engine::open_in_memory_seeded().expect("open seeded");
    let RpcData::Workspaces(workspaces) = expect_ok(engine.dispatch(RpcRequest::ListWorkspaces))
    else {
        panic!("expected Workspaces");
    };
    let ws = &workspaces[0];
    assert_eq!(ws.meta.name, "My Looseleaf Studio");

    // 6 docs: Welcome, Architecture Whiteboard, Project Roadmap, Today's Journal, 2 Templates
    let RpcData::Docs(docs) = expect_ok(engine.dispatch(RpcRequest::ListDocs {
        workspace_id: ws.id.clone(),
        include_trashed: false,
        folder_id: None,
        tag_id: None,
        templates_only: false,
        journals_only: false,
    })) else {
        panic!("expected Docs");
    };
    assert_eq!(docs.len(), 6);

    let welcome_summary = docs
        .iter()
        .find(|d| d.title == "Welcome to Looseleaf AFFiNE")
        .expect("welcome doc");
    assert_eq!(welcome_summary.icon.as_deref(), Some("book"));
    assert_eq!(welcome_summary.primary_mode, DocMode::Page);
    assert!(welcome_summary.tags.contains(&"design".to_owned()));
    assert!(welcome_summary.tags.contains(&"guide".to_owned()));

    let RpcData::Doc(welcome) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws.id.clone(),
        doc_id: welcome_summary.id.clone(),
    })) else {
        panic!("expected Welcome doc");
    };
    assert!(welcome.blocks.values().any(|b| matches!(b.kind, BlockKind::Callout { .. })));
    assert!(welcome.blocks.values().any(|b| matches!(b.kind, BlockKind::TodoList { .. })));
    assert!(welcome.blocks.values().any(|b| matches!(&b.kind, BlockKind::Code { language, .. } if language == "mermaid")));
    assert!(welcome.blocks.values().any(|b| matches!(b.kind, BlockKind::Latex { .. })));
    assert!(welcome.blocks.values().any(|b| matches!(b.kind, BlockKind::SimpleTable { .. })));
    assert!(welcome.blocks.values().any(|b| matches!(b.kind, BlockKind::SurfaceRef { .. })));
    assert!(!welcome.comments.is_empty(), "welcome doc has margin comment");

    // Architecture Whiteboard (Edgeless)
    let arch_summary = docs
        .iter()
        .find(|d| d.title == "Architecture Whiteboard")
        .expect("arch whiteboard");
    assert_eq!(arch_summary.primary_mode, DocMode::Edgeless);
    let RpcData::Doc(arch) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws.id.clone(),
        doc_id: arch_summary.id.clone(),
    })) else {
        panic!("expected Arch doc");
    };
    assert_eq!(arch.meta.paper_stock, Some(PaperStock::DotGrid));
    assert!(arch.elements.values().any(|e| matches!(e.kind, ElementKind::NoteCard { .. })));
    let stickies: Vec<_> = arch
        .elements
        .values()
        .filter(|e| matches!(e.kind, ElementKind::StickyNote { .. }))
        .collect();
    assert_eq!(stickies.len(), 3);
    assert!(arch.elements.values().any(|e| matches!(e.kind, ElementKind::Connector { mode: ConnectorMode::Curve, ref waypoints, .. } if !waypoints.is_empty())));
    assert!(arch.elements.values().any(|e| matches!(e.kind, ElementKind::Connector { mode: ConnectorMode::Orthogonal, ref waypoints, .. } if !waypoints.is_empty())));
    assert!(arch.elements.values().any(|e| matches!(e.kind, ElementKind::Mindmap { layout: MindmapLayout::Balanced, .. })));
    let frames = engine
        .ordered_presentation_frames(&ws.id, &arch.id)
        .expect("frames");
    assert_eq!(frames.len(), 2);
    assert!(matches!(&frames[0].kind, ElementKind::Frame { title, order: 0, .. } if title == "Slide 1: Core Architecture"));
    assert!(matches!(&frames[1].kind, ElementKind::Frame { title, order: 1, .. } if title == "Slide 2: Crate Mindmap"));

    // Verify SurfaceRef in Welcome doc points to Slide 1 frame!
    assert!(welcome.blocks.values().any(|b| matches!(&b.kind, BlockKind::SurfaceRef { target_element_id, .. } if target_element_id == &frames[0].id)));

    // Project Roadmap & Tasks + 4-view Database with 6 rows
    let roadmap_summary = docs
        .iter()
        .find(|d| d.title == "Project Roadmap & Tasks")
        .expect("roadmap doc");
    let RpcData::Doc(roadmap) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws.id.clone(),
        doc_id: roadmap_summary.id.clone(),
    })) else {
        panic!("expected Roadmap doc");
    };
    let db_id = roadmap
        .blocks
        .values()
        .find_map(|b| match &b.kind {
            BlockKind::Database { database_id } => Some(database_id.clone()),
            _ => None,
        })
        .expect("embedded database block");
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::GetDatabase {
        workspace_id: ws.id.clone(),
        database_id: db_id,
    })) else {
        panic!("expected Database");
    };
    assert_eq!(db.rows.len(), 6);
    assert_eq!(db.views.len(), 4);
    assert!(db.columns.iter().any(|c| matches!(&c.column_type, DbColumnType::Number { format: NumberFormat::Currency(code) } if code == "USD")));
    assert!(db.columns.iter().any(|c| matches!(c.column_type, DbColumnType::Progress)));
    assert!(db.columns.iter().any(|c| matches!(c.column_type, DbColumnType::Checkbox)));

    // Templates, Journals, Collections, Tags, Folders, Favorites
    let RpcData::Docs(templates) = expect_ok(engine.dispatch(RpcRequest::ListDocs {
        workspace_id: ws.id.clone(),
        include_trashed: false,
        folder_id: None,
        tag_id: None,
        templates_only: true,
        journals_only: false,
    })) else {
        panic!("expected templates");
    };
    assert_eq!(templates.len(), 2);

    let RpcData::Docs(journals) = expect_ok(engine.dispatch(RpcRequest::ListDocs {
        workspace_id: ws.id.clone(),
        include_trashed: false,
        folder_id: None,
        tag_id: None,
        templates_only: false,
        journals_only: true,
    })) else {
        panic!("expected journals");
    };
    assert_eq!(journals.len(), 1);
    assert!(journals[0].tags.contains(&"journal".to_owned()));

    let RpcData::Collections(cols) = expect_ok(engine.dispatch(RpcRequest::ListCollections {
        workspace_id: ws.id.clone(),
    })) else {
        panic!("expected collections");
    };
    assert_eq!(cols.len(), 2);

    let RpcData::Tags(tags) = expect_ok(engine.dispatch(RpcRequest::ListTags {
        workspace_id: ws.id.clone(),
    })) else {
        panic!("expected tags");
    };
    assert_eq!(tags.len(), 5);

    let RpcData::Folders(folders) = expect_ok(engine.dispatch(RpcRequest::ListFolders {
        workspace_id: ws.id.clone(),
    })) else {
        panic!("expected folders");
    };
    assert!(folders.len() >= 2);
    assert!(folders.iter().any(|f| f.name == "Projects"));
    assert!(folders.iter().any(|f| f.name == "Study Notes"));

    let RpcData::Favorites(favs) = expect_ok(engine.dispatch(RpcRequest::ListFavorites {
        workspace_id: ws.id.clone(),
    })) else {
        panic!("expected favorites");
    };
    assert!(!favs.is_empty());
}

#[test]
fn test_04_seeded_workspace_fts5_search_backlinks_and_collections_work_immediately() {
    let engine = Engine::open_in_memory_seeded().expect("seeded");
    let RpcData::Workspaces(workspaces) = expect_ok(engine.dispatch(RpcRequest::ListWorkspaces))
    else {
        panic!("expected workspaces");
    };
    let ws_id = workspaces[0].id.clone();

    // FTS5 finds mindmap node text, database rows, and page text immediately.
    let RpcData::SearchHits(mm_hits) = expect_ok(engine.dispatch(RpcRequest::Search {
        workspace_id: ws_id.clone(),
        query: SearchQuery {
            query: "la-canvas".to_owned(),
            ..SearchQuery::default()
        },
    })) else {
        panic!("expected hits");
    };
    assert!(!mm_hits.is_empty());

    let RpcData::LinkGraph(graph) = expect_ok(engine.dispatch(RpcRequest::GetLinkGraph {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected link graph");
    };
    assert!(graph.edges.len() >= 3, "seeded docs link bidirectionally");

    // Evaluate both starter smart collections
    let RpcData::Collections(cols) = expect_ok(engine.dispatch(RpcRequest::ListCollections {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected collections");
    };
    for col in cols {
        let RpcData::EvaluatedCollection(eval) =
            expect_ok(engine.dispatch(RpcRequest::EvaluateCollection {
                workspace_id: ws_id.clone(),
                collection_id: col.id.clone(),
            }))
        else {
            panic!("expected EvaluatedCollection");
        };
        assert!(eval.total_docs >= 1, "collection '{}' should match seeded docs", col.name);
    }
}

// =============================================================================
// 2. Workspaces, Settings & Custom Properties Tests
// =============================================================================

#[test]
fn test_05_workspace_crud_and_validation() {
    let engine = Engine::open_in_memory().expect("open");

    // Empty name rejected
    expect_err(
        engine.dispatch(RpcRequest::CreateWorkspace {
            name: "   ".to_owned(),
            icon: None,
            description: None,
        }),
        ErrorCode::ValidationFailed,
    );

    let ws_id = create_test_workspace(&engine, "Field Notebook");

    let RpcData::Workspace(ws) = expect_ok(engine.dispatch(RpcRequest::GetWorkspace {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected Workspace");
    };
    assert_eq!(ws.meta.name, "Field Notebook");

    // Update meta
    let RpcData::Workspace(updated) = expect_ok(engine.dispatch(RpcRequest::UpdateWorkspaceMeta {
        workspace_id: ws_id.clone(),
        meta: Box::new(WorkspaceMeta {
            name: "Botanical Field Notebook".to_owned(),
            icon: Some("leaf".to_owned()),
            description: "Updated".to_owned(),
            avatar_blob_hash: None,
        }),
    })) else {
        panic!("expected Workspace");
    };
    assert_eq!(updated.meta.name, "Botanical Field Notebook");

    // Delete workspace
    expect_ok(engine.dispatch(RpcRequest::DeleteWorkspace {
        workspace_id: ws_id.clone(),
    }));
    expect_err(
        engine.dispatch(RpcRequest::GetWorkspace {
            workspace_id: ws_id,
        }),
        ErrorCode::NotFound,
    );
}

#[test]
fn test_06_workspace_settings_and_custom_property_defs() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Settings Lab");

    // Invalid calendarFirstDayOfWeek rejected
    let bad_settings = WorkspaceSettings {
        calendar_first_day_of_week: 9,
        ..WorkspaceSettings::default()
    };
    expect_err(
        engine.dispatch(RpcRequest::UpdateWorkspaceSettings {
            workspace_id: ws_id.clone(),
            settings: Box::new(bad_settings),
        }),
        ErrorCode::ValidationFailed,
    );

    let good_settings = WorkspaceSettings {
        theme: Theme::DarkChalkboard,
        paper_stock: PaperStock::Graph,
        edgeless_background: EdgelessBackground::Graph,
        calendar_first_day_of_week: 1,
        auto_title_with_date: true,
        date_title_format: "YYYY-MM-DD".to_owned(),
        ..WorkspaceSettings::default()
    };
    let RpcData::Workspace(ws) = expect_ok(engine.dispatch(RpcRequest::UpdateWorkspaceSettings {
        workspace_id: ws_id.clone(),
        settings: Box::new(good_settings.clone()),
    })) else {
        panic!("expected Workspace");
    };
    assert_eq!(ws.settings.theme, Theme::DarkChalkboard);
    assert_eq!(ws.settings.calendar_first_day_of_week, 1);

    // Upsert & update & delete custom property definition
    let def = CustomPropertyDef {
        id: "prop-priority".to_owned(),
        name: "Priority".to_owned(),
        property_type: CustomPropertyType::Number,
        icon: Some("hash".to_owned()),
        order: 1,
    };
    let RpcData::Workspace(ws) = expect_ok(engine.dispatch(RpcRequest::UpsertCustomPropertyDef {
        workspace_id: ws_id.clone(),
        def,
    })) else {
        panic!("expected Workspace");
    };
    assert_eq!(ws.custom_properties.len(), 1);

    let RpcData::Workspace(ws) = expect_ok(engine.dispatch(RpcRequest::DeleteCustomPropertyDef {
        workspace_id: ws_id,
        property_id: "prop-priority".to_owned(),
    })) else {
        panic!("expected Workspace");
    };
    assert!(ws.custom_properties.is_empty());
}

// =============================================================================
// 3. Docs, Meta, Duplicate, Trash, Journals & Templates Tests
// =============================================================================

#[test]
fn test_07_doc_lifecycle_meta_duplicate_trash_restore_delete_empty_trash() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Doc Studio");

    let doc = create_test_doc(&engine, &ws_id, "Draft Essay", DocMode::Page);
    let RpcData::Block(b1) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("Original essay body")],
    })) else {
        panic!("expected Block");
    };

    // Update doc meta (tags, mode, paperStock, custom properties)
    let mut new_meta = doc.meta.clone();
    new_meta.title = "Final Essay".to_owned();
    new_meta.tags = vec!["writing".to_owned()];
    new_meta.paper_stock = Some(PaperStock::Parchment);
    new_meta.properties.insert(
        "prop-score".to_owned(),
        CustomPropertyValue::Number(9.5),
    );
    let RpcData::Doc(updated) = expect_ok(engine.dispatch(RpcRequest::UpdateDocMeta {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        meta: Box::new(new_meta),
    })) else {
        panic!("expected Doc");
    };
    assert_eq!(updated.meta.title, "Final Essay");
    assert_eq!(updated.meta.paper_stock, Some(PaperStock::Parchment));

    // Duplicate doc clones blocks with fresh IDs
    let RpcData::Doc(dup) = expect_ok(engine.dispatch(RpcRequest::DuplicateDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected duplicated Doc");
    };
    assert_ne!(dup.id, doc.id);
    assert_eq!(dup.meta.title, "Final Essay (Copy)");
    assert_eq!(dup.blocks.len(), 1);
    assert!(!dup.blocks.contains_key(&b1.id));

    // Trash & restore
    let RpcData::Doc(trashed) = expect_ok(engine.dispatch(RpcRequest::TrashDoc {
        workspace_id: ws_id.clone(),
        doc_id: dup.id.clone(),
    })) else {
        panic!("expected trashed Doc");
    };
    assert!(trashed.meta.trashed);
    assert!(trashed.meta.trashed_at.is_some());

    let RpcData::Doc(restored) = expect_ok(engine.dispatch(RpcRequest::RestoreDoc {
        workspace_id: ws_id.clone(),
        doc_id: dup.id.clone(),
    })) else {
        panic!("expected restored Doc");
    };
    assert!(!restored.meta.trashed);

    // Trash again & empty trash
    expect_ok(engine.dispatch(RpcRequest::TrashDoc {
        workspace_id: ws_id.clone(),
        doc_id: dup.id.clone(),
    }));
    let RpcData::Count(emptied) = expect_ok(engine.dispatch(RpcRequest::EmptyTrash {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected Count");
    };
    assert_eq!(emptied, 1);

    // Permanent delete of original doc
    expect_ok(engine.dispatch(RpcRequest::DeleteDocPermanently {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    }));
    expect_err(
        engine.dispatch(RpcRequest::GetDoc {
            workspace_id: ws_id,
            doc_id: doc.id,
        }),
        ErrorCode::NotFound,
    );
}

#[test]
fn test_08_templates_clone_blocks_canvas_and_databases_with_fresh_ids() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Template Lab");

    let base = create_test_doc(&engine, &ws_id, "Sprint Source", DocMode::Page);
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::CreateDatabase {
        workspace_id: ws_id.clone(),
        doc_id: base.id.clone(),
        title: "Tasks".to_owned(),
    })) else {
        panic!("expected DB");
    };
    expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: base.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Database {
            database_id: db.id.clone(),
        }),
        content: Vec::new(),
    }));
    expect_ok(engine.dispatch(RpcRequest::UpsertElement {
        workspace_id: ws_id.clone(),
        doc_id: base.id.clone(),
        element: Box::new(make_shape("el-src", 10.0, 20.0, 120.0, 80.0, 1, "Node")),
    }));

    // Save as template
    let RpcData::Doc(tpl) = expect_ok(engine.dispatch(RpcRequest::SaveDocAsTemplate {
        workspace_id: ws_id.clone(),
        doc_id: base.id.clone(),
        title: Some("Sprint Template".to_owned()),
    })) else {
        panic!("expected template");
    };
    assert!(tpl.meta.is_template);
    assert_eq!(tpl.meta.title, "Sprint Template");

    // Create a new doc from the template
    let RpcData::Doc(inst) = expect_ok(engine.dispatch(RpcRequest::CreateDoc {
        workspace_id: ws_id.clone(),
        title: Some("Sprint 42".to_owned()),
        mode: None,
        folder_id: None,
        template_id: Some(tpl.id.clone()),
        tags: vec!["sprint".to_owned()],
        is_template: false,
    })) else {
        panic!("expected instance doc");
    };
    assert!(!inst.meta.is_template);
    assert_eq!(inst.meta.title, "Sprint 42");
    assert_eq!(inst.elements.len(), 1);
    assert!(!inst.elements.contains_key("el-src"));

    let cloned_db_id = inst
        .blocks
        .values()
        .find_map(|b| match &b.kind {
            BlockKind::Database { database_id } => Some(database_id.clone()),
            _ => None,
        })
        .expect("cloned database block");
    assert_ne!(cloned_db_id, db.id);
    let RpcData::Database(cloned_db) = expect_ok(engine.dispatch(RpcRequest::GetDatabase {
        workspace_id: ws_id,
        database_id: cloned_db_id,
    })) else {
        panic!("expected cloned DB");
    };
    assert_eq!(cloned_db.doc_id, inst.id);
}

#[test]
fn test_09_journals_get_or_create_idempotent_template_application_and_month_listing() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Journal Studio");

    // Create a journal template and assign it to workspace.settings.default_journal_template_id
    let RpcData::Doc(jtpl) = expect_ok(engine.dispatch(RpcRequest::CreateDoc {
        workspace_id: ws_id.clone(),
        title: Some("Daily Log {{date}}".to_owned()),
        mode: Some(DocMode::Page),
        folder_id: None,
        template_id: None,
        tags: vec!["routine".to_owned()],
        is_template: true,
    })) else {
        panic!("expected template");
    };
    expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: jtpl.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::TodoList {
            checked: false,
            collapsed: false,
        }),
        content: vec![RichTextSpan::plain("Morning standup notes")],
    }));

    let RpcData::Workspace(ws) = expect_ok(engine.dispatch(RpcRequest::GetWorkspace {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected ws");
    };
    let mut settings = ws.settings;
    settings.default_journal_template_id = Some(jtpl.id.clone());
    expect_ok(engine.dispatch(RpcRequest::UpdateWorkspaceSettings {
        workspace_id: ws_id.clone(),
        settings: Box::new(settings),
    }));

    // Invalid date rejected
    expect_err(
        engine.dispatch(RpcRequest::GetOrCreateJournal {
            workspace_id: ws_id.clone(),
            date: "not-a-date".to_owned(),
        }),
        ErrorCode::ValidationFailed,
    );

    // Get or create journal applies template and substitutes {{date}}
    let RpcData::Doc(j1) = expect_ok(engine.dispatch(RpcRequest::GetOrCreateJournal {
        workspace_id: ws_id.clone(),
        date: "2026-12-15".to_owned(),
    })) else {
        panic!("expected journal");
    };
    assert!(j1.meta.is_journal);
    assert_eq!(j1.meta.journal_date.as_deref(), Some("2026-12-15"));
    assert_eq!(j1.meta.title, "Daily Log 2026-12-15");
    assert_eq!(j1.blocks.len(), 1);
    assert!(j1.meta.tags.contains(&"journal".to_owned()));
    assert!(j1.meta.tags.contains(&"routine".to_owned()));

    // Calling again returns the EXACT same journal doc idempotently
    let RpcData::Doc(j1_again) = expect_ok(engine.dispatch(RpcRequest::GetOrCreateJournal {
        workspace_id: ws_id.clone(),
        date: "2026-12-15".to_owned(),
    })) else {
        panic!("expected journal");
    };
    assert_eq!(j1_again.id, j1.id);

    // Second day in same month + monthly listing
    expect_ok(engine.dispatch(RpcRequest::GetOrCreateJournal {
        workspace_id: ws_id.clone(),
        date: "2026-12-20".to_owned(),
    }));
    let RpcData::Docs(dec) = expect_ok(engine.dispatch(RpcRequest::ListJournalsByMonth {
        workspace_id: ws_id.clone(),
        year: 2026,
        month: 12,
    })) else {
        panic!("expected journals");
    };
    assert_eq!(dec.len(), 2);

    // Invalid month rejected
    expect_err(
        engine.dispatch(RpcRequest::ListJournalsByMonth {
            workspace_id: ws_id,
            year: 2026,
            month: 13,
        }),
        ErrorCode::ValidationFailed,
    );
}

// =============================================================================
// 4. Page Blocks & Conversions Tests
// =============================================================================

#[test]
fn test_10_block_insert_update_move_cycle_guard_delete_and_replace() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Blocks");
    let doc = create_test_doc(&engine, &ws_id, "Outline", DocMode::Page);

    let RpcData::Block(b1) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Heading {
            level: 1,
            collapsed: false,
        }),
        content: vec![RichTextSpan::plain("Section 1")],
    })) else {
        panic!("expected Block");
    };

    let RpcData::Block(b2) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: Some(b1.id.clone()),
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("Paragraph A")],
    })) else {
        panic!("expected Block");
    };

    let RpcData::Block(b3) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: Some(b2.id.clone()),
        after_block_id: None,
        kind: Box::new(BlockKind::BulletedList { collapsed: false }),
        content: vec![RichTextSpan::plain("Child bullet")],
    })) else {
        panic!("expected Block");
    };

    // Update block content & kind
    let RpcData::Block(b2_updated) = expect_ok(engine.dispatch(RpcRequest::UpdateBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: b2.id.clone(),
        kind: Some(Box::new(BlockKind::Quote)),
        content: Some(vec![RichTextSpan::plain("Updated quote")]),
    })) else {
        panic!("expected Block");
    };
    assert_eq!(b2_updated.kind, BlockKind::Quote);
    assert_eq!(b2_updated.content[0].text, "Updated quote");

    // Cycle move rejected (cannot move b2 under its own child b3)
    expect_err(
        engine.dispatch(RpcRequest::MoveBlock {
            workspace_id: ws_id.clone(),
            doc_id: doc.id.clone(),
            block_id: b2.id.clone(),
            new_parent_id: Some(b3.id.clone()),
            index: 0,
        }),
        ErrorCode::ValidationFailed,
    );

    // Valid move: promote b3 to root index 0
    let RpcData::Doc(moved_doc) = expect_ok(engine.dispatch(RpcRequest::MoveBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: b3.id.clone(),
        new_parent_id: None,
        index: 0,
    })) else {
        panic!("expected Doc");
    };
    assert_eq!(moved_doc.root_block_ids[0], b3.id);

    // Delete b2
    let RpcData::Doc(after_del) = expect_ok(engine.dispatch(RpcRequest::DeleteBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: b2.id.clone(),
    })) else {
        panic!("expected Doc");
    };
    assert!(!after_del.blocks.contains_key(&b2.id));

    // ReplaceDocBlocks
    let now = Utc::now();
    let mut new_blocks = BTreeMap::new();
    let fresh_id = new_id();
    new_blocks.insert(
        fresh_id.clone(),
        Block {
            id: fresh_id.clone(),
            parent_id: None,
            kind: BlockKind::Divider,
            content: Vec::new(),
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
    );
    let RpcData::Doc(replaced) = expect_ok(engine.dispatch(RpcRequest::ReplaceDocBlocks {
        workspace_id: ws_id,
        doc_id: doc.id,
        root_block_ids: vec![fresh_id.clone()],
        blocks: new_blocks,
    })) else {
        panic!("expected Doc");
    };
    assert_eq!(replaced.root_block_ids, vec![fresh_id]);
    assert_eq!(replaced.blocks.len(), 1);
}

#[test]
fn test_11_convert_blocks_to_database_and_back_with_undo() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Convert");
    let doc = create_test_doc(&engine, &ws_id, "Task List", DocMode::Page);

    let RpcData::Block(t1) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::TodoList {
            checked: true,
            collapsed: false,
        }),
        content: vec![RichTextSpan::plain("Design schema")],
    })) else {
        panic!("expected block");
    };
    let RpcData::Block(t2) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::TodoList {
            checked: false,
            collapsed: false,
        }),
        content: vec![RichTextSpan::plain("Implement RPC")],
    })) else {
        panic!("expected block");
    };

    let (doc_after, db) = engine
        .convert_blocks_to_database(&ws_id, &doc.id, &[t1.id.clone(), t2.id.clone()], "Tasks")
        .expect("blocks -> db");
    assert_eq!(db.rows.len(), 2);
    assert!(doc_after
        .blocks
        .values()
        .any(|b| matches!(&b.kind, BlockKind::Database { database_id } if database_id == &db.id)));

    let (doc_back, blocks_back) = engine
        .convert_database_to_blocks(&ws_id, &db.id)
        .expect("db -> blocks");
    assert_eq!(blocks_back.len(), 3);
    assert!(blocks_back.iter().any(|b| matches!(b.kind, BlockKind::Heading { .. })));
    assert_eq!(doc_back.blocks.len(), 3);
    expect_err(
        engine.dispatch(RpcRequest::GetDatabase {
            workspace_id: ws_id.clone(),
            database_id: db.id.clone(),
        }),
        ErrorCode::NotFound,
    );

    // Undo restores the database atomically!
    let RpcData::UndoRedo(undone) = expect_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected undo");
    };
    assert!(undone.applied);
    let RpcData::Database(restored_db) = expect_ok(engine.dispatch(RpcRequest::GetDatabase {
        workspace_id: ws_id,
        database_id: db.id,
    })) else {
        panic!("expected restored db");
    };
    assert_eq!(restored_db.rows.len(), 2);
}

// =============================================================================
// 5. Undo/Redo, CRDT Op Logs, Snapshots & Comments Tests
// =============================================================================

#[test]
fn test_12_undo_redo_restores_doc_and_syncs_fts5_search_and_crdt_op_logs() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Undo Lab");
    let doc = create_test_doc(&engine, &ws_id, "History Note", DocMode::Page);

    // Undo on fresh doc returns applied = false
    let RpcData::UndoRedo(empty_undo) = expect_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected UndoRedo");
    };
    assert!(!empty_undo.applied);

    let RpcData::Block(blk) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("unique_quasar_token")],
    })) else {
        panic!("expected block");
    };

    // CRDT op log recorded!
    let op_logs = engine.list_op_logs(&doc.id).expect("op logs");
    assert!(op_logs.len() >= 2);

    // Searchable immediately
    let RpcData::SearchHits(hits) = expect_ok(engine.dispatch(RpcRequest::Search {
        workspace_id: ws_id.clone(),
        query: SearchQuery {
            query: "unique_quasar_token".to_owned(),
            ..SearchQuery::default()
        },
    })) else {
        panic!("expected hits");
    };
    assert_eq!(hits.len(), 1);

    // Undo removes the block AND removes it from FTS5!
    let RpcData::UndoRedo(u) = expect_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected UndoRedo");
    };
    assert!(u.applied);
    assert!(u.can_redo);
    assert!(!u.doc.blocks.contains_key(&blk.id));

    let RpcData::SearchHits(after_undo_hits) = expect_ok(engine.dispatch(RpcRequest::Search {
        workspace_id: ws_id.clone(),
        query: SearchQuery {
            query: "unique_quasar_token".to_owned(),
            ..SearchQuery::default()
        },
    })) else {
        panic!("expected hits");
    };
    assert!(after_undo_hits.is_empty());

    // Redo restores the block AND reindexes FTS5!
    let RpcData::UndoRedo(r) = expect_ok(engine.dispatch(RpcRequest::Redo {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected UndoRedo");
    };
    assert!(r.applied);
    assert!(r.doc.blocks.contains_key(&blk.id));

    let RpcData::SearchHits(after_redo_hits) = expect_ok(engine.dispatch(RpcRequest::Search {
        workspace_id: ws_id,
        query: SearchQuery {
            query: "unique_quasar_token".to_owned(),
            ..SearchQuery::default()
        },
    })) else {
        panic!("expected hits");
    };
    assert_eq!(after_redo_hits.len(), 1);
}

#[test]
fn test_13_doc_snapshots_create_list_get_and_restore() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Snapshots");
    let doc = create_test_doc(&engine, &ws_id, "Spec v1", DocMode::Page);

    let RpcData::Block(b1) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("Version 1 text")],
    })) else {
        panic!("expected block");
    };

    let RpcData::SnapshotMeta(snap_meta) = expect_ok(engine.dispatch(RpcRequest::CreateSnapshot {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        label: Some("Milestone v1".to_owned()),
    })) else {
        panic!("expected SnapshotMeta");
    };

    // Mutate block to v2
    expect_ok(engine.dispatch(RpcRequest::UpdateBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: b1.id.clone(),
        kind: None,
        content: Some(vec![RichTextSpan::plain("Version 2 overwritten")]),
    }));

    let RpcData::SnapshotMetas(list) = expect_ok(engine.dispatch(RpcRequest::ListSnapshots {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected SnapshotMetas");
    };
    assert_eq!(list.len(), 1);

    let RpcData::Snapshot(fetched) = expect_ok(engine.dispatch(RpcRequest::GetSnapshot {
        workspace_id: ws_id.clone(),
        snapshot_id: snap_meta.id.clone(),
    })) else {
        panic!("expected Snapshot");
    };
    assert_eq!(fetched.doc.blocks[&b1.id].content[0].text, "Version 1 text");

    // Restore snapshot brings v1 text back
    let RpcData::Doc(restored) = expect_ok(engine.dispatch(RpcRequest::RestoreSnapshot {
        workspace_id: ws_id,
        doc_id: doc.id,
        snapshot_id: snap_meta.id,
    })) else {
        panic!("expected restored Doc");
    };
    assert_eq!(restored.blocks[&b1.id].content[0].text, "Version 1 text");
}

#[test]
fn test_14_local_comments_add_reply_resolve_and_delete() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Comments");
    let doc = create_test_doc(&engine, &ws_id, "Review Doc", DocMode::Page);
    let RpcData::Block(b1) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("Check this sentence.")],
    })) else {
        panic!("expected block");
    };

    let RpcData::Comment(c) = expect_ok(engine.dispatch(RpcRequest::AddComment {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: Some(b1.id),
        anchor_quote: Some("Check this".to_owned()),
        author: "Alice".to_owned(),
        body: "Clarify phrasing?".to_owned(),
    })) else {
        panic!("expected Comment");
    };
    assert!(!c.resolved);

    let RpcData::Comment(replied) = expect_ok(engine.dispatch(RpcRequest::ReplyComment {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        comment_id: c.id.clone(),
        author: "Bob".to_owned(),
        body: "Updated!".to_owned(),
    })) else {
        panic!("expected Comment");
    };
    assert_eq!(replied.replies.len(), 1);

    let RpcData::Comment(resolved) = expect_ok(engine.dispatch(RpcRequest::ResolveComment {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        comment_id: c.id.clone(),
        resolved: true,
    })) else {
        panic!("expected Comment");
    };
    assert!(resolved.resolved);

    expect_ok(engine.dispatch(RpcRequest::DeleteComment {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        comment_id: c.id,
    }));

    let RpcData::Doc(final_doc) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id,
        doc_id: doc.id,
    })) else {
        panic!("expected Doc");
    };
    assert!(final_doc.comments.is_empty());
}

// =============================================================================
// 6. Edgeless Canvas, Connectors, Alignment, Grouping, Mindmaps, Frames & SVG
// =============================================================================

#[test]
fn test_15_canvas_upsert_batch_connector_routing_and_live_rerouting() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Canvas");
    let doc = create_test_doc(&engine, &ws_id, "Board", DocMode::Edgeless);

    let s1 = make_shape("s1", 0.0, 0.0, 120.0, 60.0, 1, "Source");
    let s2 = make_shape("s2", 300.0, 0.0, 120.0, 60.0, 2, "Target");
    let conn = make_connector("c1", ConnectorMode::Orthogonal, "s1", "s2", 3);

    let RpcData::Elements(batch) = expect_ok(engine.dispatch(RpcRequest::BatchUpsertElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        elements: vec![s1, s2.clone(), conn],
    })) else {
        panic!("expected Elements");
    };
    assert_eq!(batch.len(), 3);

    // Explicit RouteConnector populates waypoints
    let RpcData::Element(routed) = expect_ok(engine.dispatch(RpcRequest::RouteConnector {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_id: "c1".to_owned(),
    })) else {
        panic!("expected routed connector");
    };
    let ElementKind::Connector {
        waypoints: initial_wp,
        ..
    } = &routed.kind
    else {
        panic!("expected connector");
    };
    assert!(initial_wp.len() >= 2);

    // Moving s2 automatically reroutes connected connector c1!
    let mut moved_s2 = s2;
    moved_s2.xywh = XYWH::new(500.0, 250.0, 120.0, 60.0);
    expect_ok(engine.dispatch(RpcRequest::UpsertElement {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element: Box::new(moved_s2),
    }));

    let RpcData::Doc(updated_doc) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected Doc");
    };
    let ElementKind::Connector {
        waypoints: rerouted_wp,
        ..
    } = &updated_doc.elements["c1"].kind
    else {
        panic!("expected connector");
    };
    assert_ne!(rerouted_wp, initial_wp);

    // Delete elements
    let RpcData::Count(del_count) = expect_ok(engine.dispatch(RpcRequest::DeleteElements {
        workspace_id: ws_id,
        doc_id: doc.id,
        element_ids: vec!["c1".to_owned()],
    })) else {
        panic!("expected Count");
    };
    assert_eq!(del_count, 1);
}

#[test]
fn test_16_canvas_align_distribute_zorder_group_ungroup_and_viewport() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Layout");
    let doc = create_test_doc(&engine, &ws_id, "Grid", DocMode::Edgeless);

    let a = make_shape("a", 10.0, 50.0, 100.0, 40.0, 1, "A");
    let b = make_shape("b", 80.0, 10.0, 100.0, 40.0, 2, "B");
    let c = make_shape("c", 400.0, 90.0, 100.0, 40.0, 3, "C");
    expect_ok(engine.dispatch(RpcRequest::BatchUpsertElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        elements: vec![a, b, c],
    }));

    // Align Top -> all y == 10.0
    let RpcData::Elements(aligned) = expect_ok(engine.dispatch(RpcRequest::AlignElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
        alignment: CanvasAlignment::Top,
    })) else {
        panic!("expected aligned");
    };
    assert_eq!(aligned.len(), 3);
    assert!(aligned.iter().all(|e| (e.xywh.y - 10.0).abs() < 1e-6));

    // Distribute horizontally -> middle element evenly spaced
    let RpcData::Elements(dist) = expect_ok(engine.dispatch(RpcRequest::AlignElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
        alignment: CanvasAlignment::DistributeH,
    })) else {
        panic!("expected distributed");
    };
    let mid_x = dist.iter().find(|e| e.id == "b").expect("b").xywh.x;
    assert!((mid_x - 205.0).abs() < 1e-6);

    // Z-order bring "a" to front
    let RpcData::Elements(z_out) = expect_ok(engine.dispatch(RpcRequest::ReorderElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec!["a".to_owned()],
        action: ZOrderAction::BringToFront,
    })) else {
        panic!("expected reordered");
    };
    assert_eq!(z_out.last().expect("top").id, "a");

    // Group & Ungroup
    let RpcData::Element(group) = expect_ok(engine.dispatch(RpcRequest::GroupElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec!["a".to_owned(), "b".to_owned()],
        title: Some("Pair".to_owned()),
    })) else {
        panic!("expected group");
    };
    let RpcData::Elements(released) = expect_ok(engine.dispatch(RpcRequest::UngroupElement {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        group_id: group.id,
    })) else {
        panic!("expected released");
    };
    assert_eq!(released.len(), 2);
    assert!(released.iter().all(|e| e.group_id.is_none()));

    // Viewport update & validation
    expect_err(
        engine.dispatch(RpcRequest::UpdateViewport {
            workspace_id: ws_id.clone(),
            doc_id: doc.id.clone(),
            viewport: Viewport {
                x: 0.0,
                y: 0.0,
                zoom: 0.0,
            },
        }),
        ErrorCode::ValidationFailed,
    );
    let RpcData::Viewport(vp) = expect_ok(engine.dispatch(RpcRequest::UpdateViewport {
        workspace_id: ws_id,
        doc_id: doc.id,
        viewport: Viewport {
            x: 120.0,
            y: -45.0,
            zoom: 1.5,
        },
    })) else {
        panic!("expected viewport");
    };
    assert!((vp.zoom - 1.5).abs() < 1e-9);
}

#[test]
fn test_17_mindmap_auto_layout_and_tree_mutations_plus_frame_capture_and_svg_export() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Mindmap");
    let doc = create_test_doc(&engine, &ws_id, "System Map", DocMode::Edgeless);

    let now = Utc::now();
    let mm_el = EdgelessElement {
        id: "mm-1".to_owned(),
        xywh: XYWH::new(200.0, 200.0, 100.0, 50.0),
        rotate: 0.0,
        z_index: 5,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::Mindmap {
            layout: MindmapLayout::Right,
            style: MindmapStyle::One,
            root: Box::new(MindmapNode {
                id: "root".to_owned(),
                text: "Central".to_owned(),
                collapsed: false,
                color: None,
                children: Vec::new(),
            }),
        },
        created_at: now,
        updated_at: now,
    };
    expect_ok(engine.dispatch(RpcRequest::UpsertElement {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element: Box::new(mm_el),
    }));

    // Add child, add sibling, update text, toggle collapse, change layout/style, reparent, delete
    let (_, c1) = engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm-1".to_owned(),
            MindmapMutation::AddChild {
                parent_node_id: "root".to_owned(),
                text: "Branch One".to_owned(),
            },
        )
        .expect("add child");
    let c1_id = c1.expect("child id");

    let (_, c2) = engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm-1".to_owned(),
            MindmapMutation::AddSibling {
                sibling_node_id: c1_id.clone(),
                text: "Branch Two".to_owned(),
            },
        )
        .expect("add sibling");
    let c2_id = c2.expect("sibling id");

    engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm-1".to_owned(),
            MindmapMutation::UpdateText {
                node_id: c2_id.clone(),
                text: "Renamed Branch".to_owned(),
            },
        )
        .expect("update text");
    engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm-1".to_owned(),
            MindmapMutation::ReparentNode {
                node_id: c2_id.clone(),
                new_parent_id: c1_id.clone(),
                index: Some(0),
            },
        )
        .expect("reparent");
    engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm-1".to_owned(),
            MindmapMutation::ToggleCollapse {
                node_id: c1_id.clone(),
            },
        )
        .expect("toggle collapse");
    engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm-1".to_owned(),
            MindmapMutation::SetLayoutAndStyle {
                layout: Some(MindmapLayout::Balanced),
                style: Some(MindmapStyle::Three),
            },
        )
        .expect("layout/style");

    let RpcData::Element(laid) = expect_ok(engine.dispatch(RpcRequest::AutoLayoutMindmap {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_id: "mm-1".to_owned(),
    })) else {
        panic!("expected mindmap");
    };
    assert!(laid.xywh.w > 100.0);

    // Delete child node
    engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm-1".to_owned(),
            MindmapMutation::DeleteNode { node_id: c2_id },
        )
        .expect("delete node");

    // Add 2 frames + sticky note inside Frame 1, capture & reorder slides, export SVG!
    let f1 = EdgelessElement {
        id: "frame-1".to_owned(),
        xywh: XYWH::new(0.0, 0.0, 800.0, 600.0),
        rotate: 0.0,
        z_index: 1,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::Frame {
            title: "Intro Slide".to_owned(),
            background: None,
            preset: FramePreset::Presentation16x9,
            order: 0,
        },
        created_at: now,
        updated_at: now,
    };
    let f2 = EdgelessElement {
        id: "frame-2".to_owned(),
        xywh: XYWH::new(900.0, 0.0, 800.0, 600.0),
        rotate: 0.0,
        z_index: 2,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::Frame {
            title: "Deep Dive".to_owned(),
            background: None,
            preset: FramePreset::Presentation16x9,
            order: 1,
        },
        created_at: now,
        updated_at: now,
    };
    expect_ok(engine.dispatch(RpcRequest::BatchUpsertElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        elements: vec![f1, f2],
    }));

    let captured = engine
        .capture_frame_elements(&ws_id, &doc.id, &"frame-1".to_owned())
        .expect("capture");
    assert!(captured.contains(&"mm-1".to_owned()));

    let reordered = engine
        .reorder_presentation_frames(&ws_id, &doc.id, &["frame-2".to_owned(), "frame-1".to_owned()])
        .expect("reorder slides");
    assert_eq!(reordered[0].id, "frame-2");
    assert_eq!(reordered[1].id, "frame-1");

    // Full canvas SVG and single frame SVG
    let RpcData::ExportedFile(full_svg) = expect_ok(engine.dispatch(RpcRequest::ExportCanvasSvg {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        frame_id: None,
    })) else {
        panic!("expected SVG");
    };
    assert_eq!(full_svg.mime, "image/svg+xml");
    assert!(full_svg.content_utf8.as_deref().unwrap_or("").starts_with("<svg"));

    let RpcData::ExportedFile(frame_svg) = expect_ok(engine.dispatch(RpcRequest::ExportCanvasSvg {
        workspace_id: ws_id,
        doc_id: doc.id,
        frame_id: Some("frame-1".to_owned()),
    })) else {
        panic!("expected frame SVG");
    };
    assert!(frame_svg.content_utf8.as_deref().unwrap_or("").contains("Intro Slide"));
}

// =============================================================================
// 7. Databases Multi-View CRUD & Query Tests
// =============================================================================

#[test]
fn test_18_database_full_crud_columns_rows_cells_views_and_query_views() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "DB Lab");
    let doc = create_test_doc(&engine, &ws_id, "Tracker", DocMode::Page);

    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::CreateDatabase {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        title: "Releases".to_owned(),
    })) else {
        panic!("expected DB");
    };
    let title_col_id = db.columns[0].id.clone();
    let status_col_id = db.columns[1].id.clone();

    // Add numeric currency column & date column
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::AddDatabaseColumn {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        column: DbColumn {
            id: "col-budget".to_owned(),
            name: "Budget".to_owned(),
            column_type: DbColumnType::Number {
                format: NumberFormat::Currency("USD".to_owned()),
            },
            width: 120.0,
        },
    })) else {
        panic!("expected DB");
    };
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::AddDatabaseColumn {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        column: DbColumn {
            id: "col-date".to_owned(),
            name: "Target".to_owned(),
            column_type: DbColumnType::Date,
            width: 140.0,
        },
    })) else {
        panic!("expected DB");
    };

    // Update column name
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::UpdateDatabaseColumn {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        column: DbColumn {
            id: "col-budget".to_owned(),
            name: "Cost (USD)".to_owned(),
            column_type: DbColumnType::Number {
                format: NumberFormat::Currency("USD".to_owned()),
            },
            width: 130.0,
        },
    })) else {
        panic!("expected DB");
    };
    assert!(db.columns.iter().any(|c| c.name == "Cost (USD)"));

    // Add 2 rows (one with create_doc: true!)
    let mut cells1 = HashMap::new();
    cells1.insert(title_col_id.clone(), DbCellValue::Text("Alpha".to_owned()));
    cells1.insert(
        status_col_id.clone(),
        DbCellValue::Select(Some("in-progress".to_owned())),
    );
    cells1.insert("col-budget".to_owned(), DbCellValue::Number(500.0));
    cells1.insert(
        "col-date".to_owned(),
        DbCellValue::Date {
            start: "2026-12-30".to_owned(),
            end: None,
            include_time: false,
        },
    );

    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::AddDatabaseRow {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        cells: cells1,
        create_doc: true,
    })) else {
        panic!("expected DB");
    };
    assert_eq!(db.rows.len(), 1);
    let r1_id = db.rows[0].id.clone();
    let backing_doc_id = db.rows[0].doc_id.clone().expect("backing doc created");
    let RpcData::Doc(backing_doc) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id.clone(),
        doc_id: backing_doc_id,
    })) else {
        panic!("expected backing doc");
    };
    assert_eq!(backing_doc.meta.title, "Alpha");

    let mut cells2 = HashMap::new();
    cells2.insert(title_col_id.clone(), DbCellValue::Text("Beta".to_owned()));
    cells2.insert(
        status_col_id.clone(),
        DbCellValue::Select(Some("done".to_owned())),
    );
    cells2.insert("col-budget".to_owned(), DbCellValue::Number(1200.0));
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::AddDatabaseRow {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        cells: cells2,
        create_doc: false,
    })) else {
        panic!("expected DB");
    };
    let r2_id = db.rows[1].id.clone();

    // Update cell & reorder row
    expect_ok(engine.dispatch(RpcRequest::UpdateDatabaseCell {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        row_id: r1_id.clone(),
        column_id: "col-budget".to_owned(),
        value: DbCellValue::Number(750.0),
    }));
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::ReorderDatabaseRow {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        row_id: r2_id.clone(),
        new_order: -1,
    })) else {
        panic!("expected DB");
    };
    assert_eq!(db.rows[0].id, r2_id);

    // Upsert filtered Calendar view & Kanban view, then QueryDatabaseView
    let cal_view = DbView {
        id: "v-cal".to_owned(),
        name: "Schedule".to_owned(),
        kind: DbViewKind::Calendar,
        filters: vec![DbFilter {
            column_id: "col-budget".to_owned(),
            method: FilterMethod::Gte,
            value: Some(FilterValue::Number(700.0)),
        }],
        sorts: vec![DbSort {
            column_id: "col-budget".to_owned(),
            direction: SortDirection::Desc,
        }],
        group_by: None,
        hidden_column_ids: Vec::new(),
        column_widths: BTreeMap::new(),
        date_column_id: Some("col-date".to_owned()),
        cover_column_id: None,
    };
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::UpsertDatabaseView {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        view: Box::new(cal_view),
    })) else {
        panic!("expected DB");
    };

    let RpcData::QueriedDatabaseView(queried) =
        expect_ok(engine.dispatch(RpcRequest::QueryDatabaseView {
            workspace_id: ws_id.clone(),
            database_id: db.id.clone(),
            view_id: "v-cal".to_owned(),
        }))
    else {
        panic!("expected QueriedDatabaseView");
    };
    assert_eq!(queried.total_rows, 2);

    // Query Kanban view -> grouped into status lanes
    let kanban_id = db
        .views
        .iter()
        .find(|v| v.kind == DbViewKind::Kanban)
        .expect("kanban view")
        .id
        .clone();
    let RpcData::QueriedDatabaseView(kanban) =
        expect_ok(engine.dispatch(RpcRequest::QueryDatabaseView {
            workspace_id: ws_id.clone(),
            database_id: db.id.clone(),
            view_id: kanban_id,
        }))
    else {
        panic!("expected Kanban view");
    };
    assert!(kanban.groups.len() >= 3);

    // UpdateDatabase directly, DeleteDatabaseRow, DeleteDatabaseColumn, DeleteDatabaseView, DeleteDatabase
    let mut modified_db = *db;
    modified_db.title = "Release Pipeline".to_owned();
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::UpdateDatabase {
        workspace_id: ws_id.clone(),
        database: Box::new(modified_db),
    })) else {
        panic!("expected DB");
    };
    assert_eq!(db.title, "Release Pipeline");

    expect_ok(engine.dispatch(RpcRequest::DeleteDatabaseRow {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        row_id: r2_id,
    }));
    expect_ok(engine.dispatch(RpcRequest::DeleteDatabaseColumn {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        column_id: "col-budget".to_owned(),
    }));
    expect_ok(engine.dispatch(RpcRequest::DeleteDatabaseView {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        view_id: "v-cal".to_owned(),
    }));
    expect_ok(engine.dispatch(RpcRequest::DeleteDatabase {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
    }));
    expect_err(
        engine.dispatch(RpcRequest::GetDatabase {
            workspace_id: ws_id,
            database_id: db.id,
        }),
        ErrorCode::NotFound,
    );
}

#[test]
fn test_19_database_cannot_delete_last_view_and_supports_undo() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "DB Undo");
    let doc = create_test_doc(&engine, &ws_id, "Doc", DocMode::Page);

    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::CreateDatabase {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        title: "Board".to_owned(),
    })) else {
        panic!("expected DB");
    };
    // Delete second view -> leaves 1 view
    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::DeleteDatabaseView {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        view_id: db.views[1].id.clone(),
    })) else {
        panic!("expected DB");
    };
    // Deleting the sole remaining view must fail ValidationFailed
    expect_err(
        engine.dispatch(RpcRequest::DeleteDatabaseView {
            workspace_id: ws_id.clone(),
            database_id: db.id.clone(),
            view_id: db.views[0].id.clone(),
        }),
        ErrorCode::ValidationFailed,
    );

    // Undo restores the deleted second view!
    let RpcData::UndoRedo(u) = expect_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc.id,
    })) else {
        panic!("expected UndoRedo");
    };
    assert!(u.applied);
    let RpcData::Database(after_undo) = expect_ok(engine.dispatch(RpcRequest::GetDatabase {
        workspace_id: ws_id,
        database_id: db.id,
    })) else {
        panic!("expected DB");
    };
    assert_eq!(after_undo.views.len(), 2);
}

// =============================================================================
// 8. Organization: Collections, Tags, Folders, Favorites, Search & LinkGraph
// =============================================================================

#[test]
fn test_20_collections_crud_smart_rules_grouping_and_save_filters() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Collections");

    let d1 = create_test_doc(&engine, &ws_id, "Canvas Alpha", DocMode::Edgeless);
    let d2 = create_test_doc(&engine, &ws_id, "Page Beta", DocMode::Page);
    let mut m1 = d1.meta.clone();
    m1.tags = vec!["rust".to_owned()];
    expect_ok(engine.dispatch(RpcRequest::UpdateDocMeta {
        workspace_id: ws_id.clone(),
        doc_id: d1.id.clone(),
        meta: Box::new(m1),
    }));

    let now = Utc::now();
    let col = Collection {
        id: String::new(),
        workspace_id: ws_id.clone(),
        name: "Rust Whiteboards".to_owned(),
        icon: Some("compass".to_owned()),
        allow_list: vec![d2.id.clone()],
        rules: vec![
            CollectionRule {
                field: RuleField::PrimaryMode,
                method: FilterMethod::Is,
                value: Some(FilterValue::String("edgeless".to_owned())),
            },
            CollectionRule {
                field: RuleField::Tags,
                method: FilterMethod::IncludeAnyOf,
                value: Some(FilterValue::Strings(vec!["rust".to_owned()])),
            },
        ],
        match_all: true,
        group_by: Some(GroupByParams {
            field: RuleField::PrimaryMode,
            direction: SortDirection::Asc,
        }),
        order_by: Some(OrderByParams {
            field: RuleField::Title,
            direction: SortDirection::Asc,
        }),
        created_at: now,
        updated_at: now,
    };

    let RpcData::Collection(saved) = expect_ok(engine.dispatch(RpcRequest::UpsertCollection {
        workspace_id: ws_id.clone(),
        collection: Box::new(col),
    })) else {
        panic!("expected Collection");
    };

    let RpcData::EvaluatedCollection(eval) =
        expect_ok(engine.dispatch(RpcRequest::EvaluateCollection {
            workspace_id: ws_id.clone(),
            collection_id: saved.id.clone(),
        }))
    else {
        panic!("expected EvaluatedCollection");
    };
    // d1 matched by rules + d2 pinned via allow_list
    assert_eq!(eval.total_docs, 2);
    assert_eq!(eval.groups.len(), 2);

    // save_filters_as_collection helper
    let saved_filter_col = engine
        .save_filters_as_collection(
            &ws_id,
            "Saved Filter".to_owned(),
            None,
            vec![CollectionRule {
                field: RuleField::Title,
                method: FilterMethod::Contains,
                value: Some(FilterValue::String("Alpha".to_owned())),
            }],
            true,
            None,
            None,
        )
        .expect("save filters");
    let RpcData::Collections(all_cols) = expect_ok(engine.dispatch(RpcRequest::ListCollections {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected Collections");
    };
    assert_eq!(all_cols.len(), 2);

    expect_ok(engine.dispatch(RpcRequest::DeleteCollection {
        workspace_id: ws_id,
        collection_id: saved_filter_col.id,
    }));
}

#[test]
fn test_21_tags_folders_cycle_guard_reparent_on_delete_and_favorites_sync() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Organize");
    let now = Utc::now();

    // Tags CRUD + doc tag cleanup on DeleteTag
    let RpcData::Tag(tag) = expect_ok(engine.dispatch(RpcRequest::UpsertTag {
        workspace_id: ws_id.clone(),
        tag: Tag {
            id: "tag-urgent".to_owned(),
            workspace_id: ws_id.clone(),
            name: "urgent".to_owned(),
            color: "#e8483a".to_owned(),
            created_at: now,
        },
    })) else {
        panic!("expected Tag");
    };
    let doc = create_test_doc(&engine, &ws_id, "Urgent Note", DocMode::Page);
    let mut meta = doc.meta.clone();
    meta.tags = vec![tag.id.clone()];
    expect_ok(engine.dispatch(RpcRequest::UpdateDocMeta {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        meta: Box::new(meta),
    }));

    expect_ok(engine.dispatch(RpcRequest::DeleteTag {
        workspace_id: ws_id.clone(),
        tag_id: tag.id.clone(),
    }));
    let RpcData::Doc(doc_after_tag_del) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected Doc");
    };
    assert!(doc_after_tag_del.meta.tags.is_empty());

    // Nested Folders + cycle guard + safe reparent on delete
    let RpcData::Folder(root_f) = expect_ok(engine.dispatch(RpcRequest::UpsertFolder {
        workspace_id: ws_id.clone(),
        folder: FolderNode {
            id: "f-root".to_owned(),
            workspace_id: ws_id.clone(),
            parent_id: None,
            name: "Root".to_owned(),
            icon: None,
            order: 0,
            created_at: now,
            updated_at: now,
        },
    })) else {
        panic!("expected Folder");
    };
    let RpcData::Folder(child_f) = expect_ok(engine.dispatch(RpcRequest::UpsertFolder {
        workspace_id: ws_id.clone(),
        folder: FolderNode {
            id: "f-child".to_owned(),
            workspace_id: ws_id.clone(),
            parent_id: Some(root_f.id.clone()),
            name: "Child".to_owned(),
            icon: None,
            order: 0,
            created_at: now,
            updated_at: now,
        },
    })) else {
        panic!("expected Folder");
    };

    // Trying to make f-root a child of f-child must fail ValidationFailed!
    let mut cyclic = root_f.clone();
    cyclic.parent_id = Some(child_f.id.clone());
    expect_err(
        engine.dispatch(RpcRequest::UpsertFolder {
            workspace_id: ws_id.clone(),
            folder: cyclic,
        }),
        ErrorCode::ValidationFailed,
    );

    // Put doc into f-root, then delete f-root -> f-child promoted to root, doc folder_id -> None
    let mut m = doc_after_tag_del.meta;
    m.folder_id = Some(root_f.id.clone());
    expect_ok(engine.dispatch(RpcRequest::UpdateDocMeta {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        meta: Box::new(m),
    }));
    expect_ok(engine.dispatch(RpcRequest::DeleteFolder {
        workspace_id: ws_id.clone(),
        folder_id: root_f.id,
    }));
    let RpcData::Folders(folders_after) = expect_ok(engine.dispatch(RpcRequest::ListFolders {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected Folders");
    };
    assert_eq!(folders_after.len(), 1);
    assert_eq!(folders_after[0].id, child_f.id);
    assert_eq!(folders_after[0].parent_id, None);

    // Favorites sync with doc.meta.favorite
    let RpcData::Favorite(fav) = expect_ok(engine.dispatch(RpcRequest::UpsertFavorite {
        workspace_id: ws_id.clone(),
        item: FavoriteItem {
            id: String::new(),
            workspace_id: ws_id.clone(),
            target: FavoriteTarget::Doc {
                doc_id: doc.id.clone(),
            },
            order: 0,
            created_at: now,
        },
    })) else {
        panic!("expected Favorite");
    };
    let RpcData::Doc(fav_doc) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected Doc");
    };
    assert!(fav_doc.meta.favorite);

    expect_ok(engine.dispatch(RpcRequest::DeleteFavorite {
        workspace_id: ws_id.clone(),
        favorite_id: fav.id,
    }));
    let RpcData::Doc(unfav_doc) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id,
        doc_id: doc.id,
    })) else {
        panic!("expected Doc");
    };
    assert!(!unfav_doc.meta.favorite);
}

#[test]
fn test_22_search_backlinks_outgoing_links_and_link_graph() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Knowledge Graph");

    let hub = create_test_doc(&engine, &ws_id, "Index Hub", DocMode::Page);
    let target = create_test_doc(&engine, &ws_id, "Quantum Notes", DocMode::Page);

    expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: hub.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![
            RichTextSpan::plain("Read "),
            RichTextSpan {
                text: "Quantum Notes".to_owned(),
                marks: TextMarks {
                    doc_ref: Some(target.id.clone()),
                    ..TextMarks::default()
                },
            },
        ],
    }));

    let RpcData::Backlinks(bl) = expect_ok(engine.dispatch(RpcRequest::GetBacklinks {
        workspace_id: ws_id.clone(),
        doc_id: target.id.clone(),
    })) else {
        panic!("expected Backlinks");
    };
    assert_eq!(bl.len(), 1);
    assert_eq!(bl[0].source_doc_id, hub.id);

    let outgoing = engine
        .get_outgoing_links(&ws_id, &hub.id)
        .expect("outgoing");
    assert_eq!(outgoing.len(), 1);
    assert_eq!(outgoing[0].target_doc_id, target.id);

    let RpcData::LinkGraph(graph) = expect_ok(engine.dispatch(RpcRequest::GetLinkGraph {
        workspace_id: ws_id,
    })) else {
        panic!("expected LinkGraph");
    };
    assert_eq!(graph.nodes.len(), 2);
    assert_eq!(graph.edges.len(), 1);
}

// =============================================================================
// 9. Blobs, Doc Export/Import, Workspace ZIP & Outline/XMind Mindmap Import
// =============================================================================

#[test]
fn test_23_blobs_upload_dedup_get_list_and_delete() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Blobs");

    let payload = b"looseleaf-png-bytes-123456";
    let m1 = engine
        .upload_blob(&ws_id, "sketch.png", "image/png", payload)
        .expect("upload 1");
    let m2 = engine
        .upload_blob(&ws_id, "sketch-copy.png", "image/png", payload)
        .expect("upload dup");
    assert_eq!(m1.hash, m2.hash);

    let (fetched_meta, fetched_bytes) = engine.get_blob(&m1.hash).expect("get blob");
    assert_eq!(fetched_meta.hash, m1.hash);
    assert_eq!(fetched_bytes, payload);

    let blob_data = engine.get_blob_data(&ws_id, &m1.hash).expect("blob data");
    assert!(!blob_data.data_base64.is_empty());

    let RpcData::Blobs(list) = expect_ok(engine.dispatch(RpcRequest::ListBlobs {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected Blobs");
    };
    assert_eq!(list.len(), 1);

    expect_ok(engine.dispatch(RpcRequest::DeleteBlob {
        workspace_id: ws_id.clone(),
        hash: m1.hash.clone(),
    }));
    assert!(engine.get_blob(&m1.hash).is_err());

    // Invalid hash rejected cleanly
    expect_err(
        engine.dispatch(RpcRequest::DeleteBlob {
            workspace_id: ws_id,
            hash: "../bad".to_owned(),
        }),
        ErrorCode::ValidationFailed,
    );
}

#[test]
fn test_24_export_and_import_doc_markdown_html_json_and_svg() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "IO Studio");
    let doc = create_test_doc(&engine, &ws_id, "Field Report", DocMode::Page);

    expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Heading {
            level: 2,
            collapsed: false,
        }),
        content: vec![RichTextSpan::plain("Findings")],
    }));
    expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Code {
            language: "rust".to_owned(),
            caption: String::new(),
            line_numbers: true,
            wrap: false,
            preview_mode: CodePreviewMode::Code,
        }),
        content: vec![RichTextSpan::plain("fn hello() {}")],
    }));

    // Export Markdown & re-import
    let RpcData::ExportedFile(md_file) = expect_ok(engine.dispatch(RpcRequest::ExportDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        format: ExportFormat::Markdown,
    })) else {
        panic!("expected ExportedFile");
    };
    let md_text = md_file.content_utf8.expect("md text");
    assert!(md_text.contains("# Field Report"));
    assert!(md_text.contains("```rust"));

    let RpcData::ImportedDoc(md_imp) = expect_ok(engine.dispatch(RpcRequest::ImportDoc {
        workspace_id: ws_id.clone(),
        format: ImportFormat::Markdown,
        filename: "report.md".to_owned(),
        content: md_text,
        folder_id: None,
    })) else {
        panic!("expected ImportedDoc");
    };
    assert_eq!(md_imp.doc.meta.title, "Field Report");
    assert!(!md_imp.doc.blocks.is_empty());

    // Export HTML & re-import
    let RpcData::ExportedFile(html_file) = expect_ok(engine.dispatch(RpcRequest::ExportDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        format: ExportFormat::Html,
    })) else {
        panic!("expected HTML");
    };
    let html_text = html_file.content_utf8.expect("html text");
    assert!(html_text.contains("<!DOCTYPE html>"));
    let RpcData::ImportedDoc(html_imp) = expect_ok(engine.dispatch(RpcRequest::ImportDoc {
        workspace_id: ws_id.clone(),
        format: ImportFormat::Html,
        filename: "report.html".to_owned(),
        content: html_text,
        folder_id: None,
    })) else {
        panic!("expected ImportedDoc");
    };
    assert_eq!(html_imp.doc.meta.title, "Field Report");
    assert!(!html_imp.doc.blocks.is_empty());

    // Export JSON snapshot & re-import (verifies fresh IDs without PK collision)
    let RpcData::ExportedFile(json_file) = expect_ok(engine.dispatch(RpcRequest::ExportDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        format: ExportFormat::Json,
    })) else {
        panic!("expected JSON");
    };
    let RpcData::ImportedDoc(json_imp) = expect_ok(engine.dispatch(RpcRequest::ImportDoc {
        workspace_id: ws_id.clone(),
        format: ImportFormat::Json,
        filename: "report.leafdoc.json".to_owned(),
        content: json_file.content_utf8.expect("json text"),
        folder_id: None,
    })) else {
        panic!("expected ImportedDoc");
    };
    assert_ne!(json_imp.doc.id, doc.id);
    assert_eq!(json_imp.doc.blocks.len(), 2);

    // Export SVG via ExportDoc
    let RpcData::ExportedFile(svg_file) = expect_ok(engine.dispatch(RpcRequest::ExportDoc {
        workspace_id: ws_id,
        doc_id: doc.id,
        format: ExportFormat::Svg,
    })) else {
        panic!("expected SVG");
    };
    assert!(svg_file.content_utf8.unwrap_or_default().starts_with("<svg"));
}

#[test]
fn test_25_workspace_zip_export_and_collision_free_import_preserves_everything() {
    let engine = Engine::open_in_memory_seeded().expect("seeded");
    let RpcData::Workspaces(workspaces) = expect_ok(engine.dispatch(RpcRequest::ListWorkspaces))
    else {
        panic!("expected workspaces");
    };
    let orig_ws_id = workspaces[0].id.clone();

    // Attach a binary blob to the seeded workspace before exporting!
    let blob_meta = engine
        .upload_blob(&orig_ws_id, "diagram.bin", "application/octet-stream", b"hello-zip-blob")
        .expect("upload blob");

    let RpcData::ExportedWorkspaceZip(exported) =
        expect_ok(engine.dispatch(RpcRequest::ExportWorkspaceZip {
            workspace_id: orig_ws_id.clone(),
        }))
    else {
        panic!("expected ExportedWorkspaceZip");
    };
    assert!(exported.size_bytes > 0);
    assert!(exported.filename.ends_with(".la-archive.zip"));

    // Import into the SAME database with a new workspace name (must have zero PK collisions!)
    let RpcData::ImportedWorkspace(imported) =
        expect_ok(engine.dispatch(RpcRequest::ImportWorkspaceZip {
            archive_base64: exported.archive_base64,
            workspace_name: Some("Restored Studio Backup".to_owned()),
        }))
    else {
        panic!("expected ImportedWorkspace");
    };
    assert_ne!(imported.workspace.id, orig_ws_id);
    assert_eq!(imported.workspace.meta.name, "Restored Studio Backup");
    assert_eq!(imported.doc_count, 6);
    assert_eq!(imported.database_count, 2);
    assert_eq!(imported.blob_count, 1);

    // Imported blob is accessible under the restored workspace!
    let (_, bytes) = engine
        .get_blob_for_workspace(&imported.workspace.id, &blob_meta.hash)
        .expect("restored blob");
    assert_eq!(bytes, b"hello-zip-blob");

    // Restored workspace is immediately searchable via FTS5!
    let RpcData::SearchHits(hits) = expect_ok(engine.dispatch(RpcRequest::Search {
        workspace_id: imported.workspace.id,
        query: SearchQuery {
            query: "Looseleaf".to_owned(),
            ..SearchQuery::default()
        },
    })) else {
        panic!("expected hits");
    };
    assert!(!hits.is_empty());
}

#[test]
fn test_26_import_outline_and_xmind_into_mindmap() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Mindmap Import");
    let doc = create_test_doc(&engine, &ws_id, "Ideas", DocMode::Edgeless);

    let outline = "# Product Vision\n- Local Storage\n  - SQLite WAL\n  - SHA-256 Blobs\n- Canvas\n  - Smart Routing\n";
    let mm1 = engine
        .import_outline_mindmap(
            &ws_id,
            &doc.id,
            outline,
            [100.0, 100.0],
            MindmapLayout::Balanced,
            MindmapStyle::Two,
        )
        .expect("outline -> mindmap");
    assert!(matches!(&mm1.kind, ElementKind::Mindmap { root, .. } if root.text == "Product Vision" && root.children.len() == 2));

    // Build minimal valid .xmind ZIP containing content.json
    let xmind_json = r#"[{"rootTopic":{"id":"r1","title":"XMind Root","children":{"attached":[{"id":"c1","title":"Child A"},{"id":"c2","title":"Child B"}]}}}]"#;
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut cursor);
        zw.start_file("content.json", zip::write::SimpleFileOptions::default())
            .expect("start file");
        zw.write_all(xmind_json.as_bytes()).expect("write");
        zw.finish().expect("finish");
    }
    let mm2 = engine
        .import_xmind_mindmap(
            &ws_id,
            &doc.id,
            cursor.get_ref(),
            [500.0, 100.0],
            MindmapLayout::Right,
            MindmapStyle::One,
        )
        .expect("xmind -> mindmap");
    assert!(matches!(&mm2.kind, ElementKind::Mindmap { root, .. } if root.text == "XMind Root" && root.children.len() == 2));
}

// =============================================================================
// 10. Error Handling, Workspace Isolation & Concurrency Tests
// =============================================================================

#[test]
fn test_27_cross_workspace_isolation_returns_not_found() {
    let engine = Engine::open_in_memory().expect("open");
    let ws1 = create_test_workspace(&engine, "WS 1");
    let ws2 = create_test_workspace(&engine, "WS 2");
    let doc1 = create_test_doc(&engine, &ws1, "Secret Doc", DocMode::Page);

    expect_err(
        engine.dispatch(RpcRequest::GetDoc {
            workspace_id: ws2.clone(),
            doc_id: doc1.id.clone(),
        }),
        ErrorCode::NotFound,
    );
    expect_err(
        engine.dispatch(RpcRequest::DeleteDocPermanently {
            workspace_id: ws2,
            doc_id: doc1.id,
        }),
        ErrorCode::NotFound,
    );
}

#[test]
fn test_28_engine_clone_is_thread_safe_under_concurrent_dispatches() {
    let engine = Engine::open_in_memory_seeded().expect("seeded");
    let RpcData::Workspaces(workspaces) = expect_ok(engine.dispatch(RpcRequest::ListWorkspaces))
    else {
        panic!("expected workspaces");
    };
    let ws_id = workspaces[0].id.clone();

    let handles: Vec<_> = (0..8)
        .map(|i| {
            let eng = engine.clone();
            let ws = ws_id.clone();
            std::thread::spawn(move || {
                let d = create_test_doc(&eng, &ws, &format!("Concurrent Doc {i}"), DocMode::Page);
                expect_ok(eng.dispatch(RpcRequest::InsertBlock {
                    workspace_id: ws.clone(),
                    doc_id: d.id.clone(),
                    parent_id: None,
                    after_block_id: None,
                    kind: Box::new(BlockKind::Paragraph),
                    content: vec![RichTextSpan::plain(format!("thread_token_{i}"))],
                }));
                let RpcData::SearchHits(hits) = expect_ok(eng.dispatch(RpcRequest::Search {
                    workspace_id: ws,
                    query: SearchQuery {
                        query: format!("thread_token_{i}"),
                        ..SearchQuery::default()
                    },
                })) else {
                    panic!("expected hits");
                };
                assert_eq!(hits.len(), 1);
            })
        })
        .collect();

    for h in handles {
        h.join().expect("thread join");
    }
}

#[test]
fn test_29_list_docs_filters_by_folder_tag_templates_journals_and_trash() {
    let engine = Engine::open_in_memory_seeded().expect("seeded");
    let RpcData::Workspaces(workspaces) = expect_ok(engine.dispatch(RpcRequest::ListWorkspaces))
    else {
        panic!("expected workspaces");
    };
    let ws_id = workspaces[0].id.clone();

    let RpcData::Folders(folders) = expect_ok(engine.dispatch(RpcRequest::ListFolders {
        workspace_id: ws_id.clone(),
    })) else {
        panic!("expected folders");
    };
    let projects_id = folders
        .iter()
        .find(|f| f.name == "Projects")
        .expect("Projects")
        .id
        .clone();

    let RpcData::Docs(in_projects) = expect_ok(engine.dispatch(RpcRequest::ListDocs {
        workspace_id: ws_id.clone(),
        include_trashed: false,
        folder_id: Some(projects_id),
        tag_id: None,
        templates_only: false,
        journals_only: false,
    })) else {
        panic!("expected docs");
    };
    assert!(in_projects.len() >= 2);

    let RpcData::Docs(design_docs) = expect_ok(engine.dispatch(RpcRequest::ListDocs {
        workspace_id: ws_id,
        include_trashed: false,
        folder_id: None,
        tag_id: Some("design".to_owned()),
        templates_only: false,
        journals_only: false,
    })) else {
        panic!("expected docs");
    };
    assert_eq!(design_docs.len(), 2);
}

#[test]
fn test_30_default_doc_mode_and_auto_title_with_date_settings() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Defaults");

    let settings = WorkspaceSettings {
        default_doc_mode: la_model::DefaultDocMode::Edgeless,
        auto_title_with_date: true,
        date_title_format: "YYYY-MM-DD".to_owned(),
        ..WorkspaceSettings::default()
    };
    expect_ok(engine.dispatch(RpcRequest::UpdateWorkspaceSettings {
        workspace_id: ws_id.clone(),
        settings: Box::new(settings),
    }));

    let RpcData::Doc(doc) = expect_ok(engine.dispatch(RpcRequest::CreateDoc {
        workspace_id: ws_id,
        title: None,
        mode: None,
        folder_id: None,
        template_id: None,
        tags: Vec::new(),
        is_template: false,
    })) else {
        panic!("expected doc");
    };
    assert_eq!(doc.meta.primary_mode, DocMode::Edgeless);
    assert_eq!(doc.meta.title, Utc::now().format("%Y-%m-%d").to_string());
}

#[test]
fn test_31_invalid_json_and_zip_imports_return_structured_errors() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_test_workspace(&engine, "Bad IO");

    expect_err(
        engine.dispatch(RpcRequest::ImportDoc {
            workspace_id: ws_id,
            format: ImportFormat::Json,
            filename: "broken.leafdoc.json".to_owned(),
            content: "{not valid json".to_owned(),
            folder_id: None,
        }),
        ErrorCode::ValidationFailed,
    );

    expect_err(
        engine.dispatch(RpcRequest::ImportWorkspaceZip {
            archive_base64: "!!!not-base64!!!".to_owned(),
            workspace_name: None,
        }),
        ErrorCode::ValidationFailed,
    );

    // Valid base64 but not a ZIP archive
    expect_err(
        engine.dispatch(RpcRequest::ImportWorkspaceZip {
            archive_base64: "aGVsbG8=".to_owned(),
            workspace_name: None,
        }),
        ErrorCode::IoError,
    );
}
