//! Additional edge-case, error-handling, and full-surface integration tests for `la-engine`.

use std::collections::{BTreeMap, HashMap};

use chrono::Utc;
use la_engine::{Engine, MindmapMutation};
use la_model::{
    Block, BlockKind, CanvasAlignment, Collection, CollectionRule, DbCellValue, DbColumn,
    DbColumnType, DbFilter, DbGroupBy, DbSort, DbView, DbViewKind, Doc, DocMode, EdgelessElement,
    ElementKind, ErrorCode, FilterMethod, FilterValue, ImportFormat, MindmapLayout, MindmapNode,
    MindmapStyle, RichTextSpan, RpcData, RpcRequest, RpcResponse, RuleField, SearchQuery,
    ShapeStyle, ShapeType, SortDirection, Theme, WorkspaceMeta, WorkspaceSettings, XYWH,
    ZOrderAction,
};

fn expect_ok(resp: RpcResponse) -> RpcData {
    match resp {
        RpcResponse::Ok { data } => data,
        RpcResponse::Error { code, message, .. } => {
            panic!("expected RpcResponse::Ok, got Error({code:?}): {message}")
        }
    }
}

fn expect_err(resp: RpcResponse, expected: ErrorCode) {
    match resp {
        RpcResponse::Error { code, message, .. } => {
            assert_eq!(code, expected, "unexpected error message: {message}");
        }
        RpcResponse::Ok { data } => panic!("expected Error({expected:?}), got Ok({data:?})"),
    }
}

fn create_ws(engine: &Engine, name: &str) -> String {
    match expect_ok(engine.dispatch(RpcRequest::CreateWorkspace {
        name: name.to_owned(),
        icon: None,
        description: None,
    })) {
        RpcData::Workspace(ws) => ws.id,
        other => panic!("expected Workspace, got {other:?}"),
    }
}

fn create_doc(engine: &Engine, ws_id: &str, title: &str, mode: DocMode) -> Doc {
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

fn make_box(id: &str, x: f64, y: f64, w: f64, h: f64, z: i64) -> EdgelessElement {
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
            shape_type: ShapeType::Rect,
            style: ShapeStyle::General,
            fill: None,
            stroke: "#2a2420".to_owned(),
            stroke_width: 2.0,
            dashed: false,
            text: id.to_owned(),
            font_size: 14.0,
            radius: 0.0,
        },
        created_at: now,
        updated_at: now,
    }
}

#[test]
fn test_32_default_doc_template_setting_applied_automatically_on_create_doc() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "AutoTpl");

    let RpcData::Doc(tpl) = expect_ok(engine.dispatch(RpcRequest::CreateDoc {
        workspace_id: ws_id.clone(),
        title: Some("Meeting Notes".to_owned()),
        mode: Some(DocMode::Page),
        folder_id: None,
        template_id: None,
        tags: vec!["meeting".to_owned()],
        is_template: true,
    })) else {
        panic!("expected template");
    };
    expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: tpl.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Heading {
            level: 2,
            collapsed: false,
        }),
        content: vec![RichTextSpan::plain("Agenda")],
    }));

    let settings = WorkspaceSettings {
        default_doc_template_id: Some(tpl.id),
        ..WorkspaceSettings::default()
    };
    expect_ok(engine.dispatch(RpcRequest::UpdateWorkspaceSettings {
        workspace_id: ws_id.clone(),
        settings: Box::new(settings),
    }));

    // Create doc with no explicit template_id -> inherits default_doc_template_id!
    let RpcData::Doc(created) = expect_ok(engine.dispatch(RpcRequest::CreateDoc {
        workspace_id: ws_id,
        title: Some("Q1 Sync".to_owned()),
        mode: None,
        folder_id: None,
        template_id: None,
        tags: Vec::new(),
        is_template: false,
    })) else {
        panic!("expected doc");
    };
    assert_eq!(created.blocks.len(), 1);
    assert!(created.meta.tags.contains(&"meeting".to_owned()));
}

#[test]
fn test_33_update_workspace_meta_rejects_blank_name_and_missing_workspace() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "Valid");

    expect_err(
        engine.dispatch(RpcRequest::UpdateWorkspaceMeta {
            workspace_id: ws_id,
            meta: Box::new(WorkspaceMeta {
                name: "   ".to_owned(),
                icon: None,
                description: String::new(),
                avatar_blob_hash: None,
            }),
        }),
        ErrorCode::ValidationFailed,
    );
    expect_err(
        engine.dispatch(RpcRequest::UpdateWorkspaceMeta {
            workspace_id: "missing-ws".to_owned(),
            meta: Box::new(WorkspaceMeta {
                name: "Renamed".to_owned(),
                icon: None,
                description: String::new(),
                avatar_blob_hash: None,
            }),
        }),
        ErrorCode::NotFound,
    );
}

#[test]
fn test_34_delete_workspace_cleans_up_fts5_search_and_blobs() {
    let engine = Engine::open_in_memory().expect("open");
    let ws1 = create_ws(&engine, "Doomed WS");
    let ws2 = create_ws(&engine, "Surviving WS");

    let doc = create_doc(&engine, &ws1, "Doomed Doc", DocMode::Page);
    expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws1.clone(),
        doc_id: doc.id,
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("ephemeral_comet_token")],
    }));
    let blob = engine
        .upload_blob(&ws1, "temp.txt", "text/plain", b"temp-data")
        .expect("upload");

    expect_ok(engine.dispatch(RpcRequest::DeleteWorkspace {
        workspace_id: ws1,
    }));

    assert!(engine.get_blob(&blob.hash).is_err());
    let RpcData::SearchHits(hits) = expect_ok(engine.dispatch(RpcRequest::Search {
        workspace_id: ws2,
        query: SearchQuery {
            query: "ephemeral_comet_token".to_owned(),
            ..SearchQuery::default()
        },
    })) else {
        panic!("expected hits");
    };
    assert!(hits.is_empty());
}

#[test]
fn test_35_insert_block_after_block_id_and_nested_children_ordering() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "Order");
    let doc = create_doc(&engine, &ws_id, "List", DocMode::Page);

    let RpcData::Block(b1) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("First")],
    })) else {
        panic!("expected block");
    };
    let RpcData::Block(b3) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: Some(b1.id.clone()),
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("Third")],
    })) else {
        panic!("expected block");
    };
    // Insert b2 immediately after b1 (between b1 and b3)
    let RpcData::Block(b2) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: Some(b1.id.clone()),
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("Second")],
    })) else {
        panic!("expected block");
    };

    let RpcData::Doc(loaded) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id,
        doc_id: doc.id,
    })) else {
        panic!("expected doc");
    };
    assert_eq!(loaded.root_block_ids, vec![b1.id, b2.id, b3.id]);
}

#[test]
fn test_36_replace_doc_blocks_validates_dangling_root_and_child_ids() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "ValidateBlocks");
    let doc = create_doc(&engine, &ws_id, "Doc", DocMode::Page);

    expect_err(
        engine.dispatch(RpcRequest::ReplaceDocBlocks {
            workspace_id: ws_id.clone(),
            doc_id: doc.id.clone(),
            root_block_ids: vec!["nonexistent-root".to_owned()],
            blocks: BTreeMap::new(),
        }),
        ErrorCode::ValidationFailed,
    );

    let now = Utc::now();
    let mut blocks = BTreeMap::new();
    blocks.insert(
        "b1".to_owned(),
        Block {
            id: "b1".to_owned(),
            parent_id: None,
            kind: BlockKind::Paragraph,
            content: Vec::new(),
            children: vec!["missing-child".to_owned()],
            created_at: now,
            updated_at: now,
        },
    );
    expect_err(
        engine.dispatch(RpcRequest::ReplaceDocBlocks {
            workspace_id: ws_id,
            doc_id: doc.id,
            root_block_ids: vec!["b1".to_owned()],
            blocks,
        }),
        ErrorCode::ValidationFailed,
    );
}

#[test]
fn test_37_delete_block_removes_entire_nested_subtree_and_undo_restores_it() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "Subtree");
    let doc = create_doc(&engine, &ws_id, "Tree", DocMode::Page);

    let RpcData::Block(parent) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::BulletedList { collapsed: false }),
        content: vec![RichTextSpan::plain("Parent")],
    })) else {
        panic!("expected block");
    };
    let RpcData::Block(child) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: Some(parent.id.clone()),
        after_block_id: None,
        kind: Box::new(BlockKind::BulletedList { collapsed: false }),
        content: vec![RichTextSpan::plain("Child")],
    })) else {
        panic!("expected block");
    };
    let RpcData::Block(grand) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: Some(child.id.clone()),
        after_block_id: None,
        kind: Box::new(BlockKind::BulletedList { collapsed: false }),
        content: vec![RichTextSpan::plain("Grandchild")],
    })) else {
        panic!("expected block");
    };

    let RpcData::Doc(after_del) = expect_ok(engine.dispatch(RpcRequest::DeleteBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: parent.id.clone(),
    })) else {
        panic!("expected doc");
    };
    assert!(after_del.blocks.is_empty());

    let RpcData::UndoRedo(restored) = expect_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id,
        doc_id: doc.id,
    })) else {
        panic!("expected undo");
    };
    assert!(restored.applied);
    assert!(restored.doc.blocks.contains_key(&parent.id));
    assert!(restored.doc.blocks.contains_key(&child.id));
    assert!(restored.doc.blocks.contains_key(&grand.id));
}

#[test]
fn test_38_canvas_delete_cleans_up_group_child_ids_and_frame_refs() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "CanvasCleanup");
    let doc = create_doc(&engine, &ws_id, "Board", DocMode::Edgeless);

    let b1 = make_box("b1", 0.0, 0.0, 80.0, 40.0, 1);
    let b2 = make_box("b2", 100.0, 0.0, 80.0, 40.0, 2);
    expect_ok(engine.dispatch(RpcRequest::BatchUpsertElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        elements: vec![b1, b2],
    }));

    let RpcData::Element(group) = expect_ok(engine.dispatch(RpcRequest::GroupElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec!["b1".to_owned(), "b2".to_owned()],
        title: None,
    })) else {
        panic!("expected group");
    };

    // Deleting b1 removes it from group's child_ids
    expect_ok(engine.dispatch(RpcRequest::DeleteElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec!["b1".to_owned()],
    }));
    let RpcData::Doc(d1) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected doc");
    };
    assert!(matches!(&d1.elements[&group.id].kind, ElementKind::Group { child_ids, .. } if child_ids == &["b2".to_owned()]));

    // Deleting group clears b2.group_id
    expect_ok(engine.dispatch(RpcRequest::DeleteElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec![group.id],
    }));
    let RpcData::Doc(d2) = expect_ok(engine.dispatch(RpcRequest::GetDoc {
        workspace_id: ws_id,
        doc_id: doc.id,
    })) else {
        panic!("expected doc");
    };
    assert_eq!(d2.elements["b2"].group_id, None);
}

#[test]
fn test_39_canvas_align_all_modes_left_center_right_bottom_distribute_v() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "AlignModes");
    let doc = create_doc(&engine, &ws_id, "Align", DocMode::Edgeless);

    let elements = vec![
        make_box("e1", 0.0, 0.0, 100.0, 40.0, 1),
        make_box("e2", 50.0, 120.0, 60.0, 40.0, 2),
        make_box("e3", 200.0, 300.0, 100.0, 40.0, 3),
    ];
    expect_ok(engine.dispatch(RpcRequest::BatchUpsertElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        elements,
    }));

    let ids = vec!["e1".to_owned(), "e2".to_owned(), "e3".to_owned()];
    for mode in [
        CanvasAlignment::Left,
        CanvasAlignment::CenterH,
        CanvasAlignment::Right,
        CanvasAlignment::CenterV,
        CanvasAlignment::Bottom,
        CanvasAlignment::DistributeV,
    ] {
        let RpcData::Elements(res) = expect_ok(engine.dispatch(RpcRequest::AlignElements {
            workspace_id: ws_id.clone(),
            doc_id: doc.id.clone(),
            element_ids: ids.clone(),
            alignment: mode,
        })) else {
            panic!("expected aligned elements for {mode:?}");
        };
        assert_eq!(res.len(), 3);
    }
}

#[test]
fn test_40_canvas_reorder_bring_forward_send_backward_send_to_back() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "ZOrder");
    let doc = create_doc(&engine, &ws_id, "Stack", DocMode::Edgeless);

    expect_ok(engine.dispatch(RpcRequest::BatchUpsertElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        elements: vec![
            make_box("z1", 0.0, 0.0, 50.0, 50.0, 1),
            make_box("z2", 10.0, 10.0, 50.0, 50.0, 2),
            make_box("z3", 20.0, 20.0, 50.0, 50.0, 3),
        ],
    }));

    let RpcData::Elements(fwd) = expect_ok(engine.dispatch(RpcRequest::ReorderElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec!["z1".to_owned()],
        action: ZOrderAction::BringForward,
    })) else {
        panic!("expected reordered");
    };
    assert_eq!(fwd[1].id, "z1");

    let RpcData::Elements(bwd) = expect_ok(engine.dispatch(RpcRequest::ReorderElements {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element_ids: vec!["z3".to_owned()],
        action: ZOrderAction::SendBackward,
    })) else {
        panic!("expected reordered");
    };
    assert_eq!(bwd[1].id, "z3");

    let RpcData::Elements(back) = expect_ok(engine.dispatch(RpcRequest::ReorderElements {
        workspace_id: ws_id,
        doc_id: doc.id,
        element_ids: vec!["z1".to_owned()],
        action: ZOrderAction::SendToBack,
    })) else {
        panic!("expected reordered");
    };
    assert_eq!(back[0].id, "z1");
}

#[test]
fn test_41_canvas_export_svg_dark_chalkboard_and_missing_frame_returns_not_found() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "DarkBoard");
    expect_ok(engine.dispatch(RpcRequest::UpdateWorkspaceSettings {
        workspace_id: ws_id.clone(),
        settings: Box::new(WorkspaceSettings {
            theme: Theme::DarkChalkboard,
            ..WorkspaceSettings::default()
        }),
    }));
    let doc = create_doc(&engine, &ws_id, "Chalk", DocMode::Edgeless);
    expect_ok(engine.dispatch(RpcRequest::UpsertElement {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element: Box::new(make_box("bx", 10.0, 10.0, 120.0, 60.0, 1)),
    }));

    let RpcData::ExportedFile(svg) = expect_ok(engine.dispatch(RpcRequest::ExportCanvasSvg {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        frame_id: None,
    })) else {
        panic!("expected SVG");
    };
    let svg_str = svg.content_utf8.unwrap_or_default();
    assert!(svg_str.contains("#24282b") || svg_str.contains("#1b2022"));
    assert!(!svg_str.contains("#f8f5ee"));

    expect_err(
        engine.dispatch(RpcRequest::ExportCanvasSvg {
            workspace_id: ws_id,
            doc_id: doc.id,
            frame_id: Some("missing-frame".to_owned()),
        }),
        ErrorCode::NotFound,
    );
}

#[test]
fn test_42_mindmap_mutation_error_cases_root_delete_and_cycle_reparent() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "MMErr");
    let doc = create_doc(&engine, &ws_id, "Map", DocMode::Edgeless);
    let now = Utc::now();

    let mm = EdgelessElement {
        id: "mm".to_owned(),
        xywh: XYWH::new(0.0, 0.0, 100.0, 50.0),
        rotate: 0.0,
        z_index: 1,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::Mindmap {
            layout: MindmapLayout::Right,
            style: MindmapStyle::One,
            root: Box::new(MindmapNode {
                id: "r".to_owned(),
                text: "Root".to_owned(),
                collapsed: false,
                color: None,
                children: vec![MindmapNode {
                    id: "c".to_owned(),
                    text: "Child".to_owned(),
                    collapsed: false,
                    color: None,
                    children: vec![MindmapNode {
                        id: "g".to_owned(),
                        text: "Grand".to_owned(),
                        collapsed: false,
                        color: None,
                        children: Vec::new(),
                    }],
                }],
            }),
        },
        created_at: now,
        updated_at: now,
    };
    expect_ok(engine.dispatch(RpcRequest::UpsertElement {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        element: Box::new(mm),
    }));

    // Cannot delete root
    assert!(engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm".to_owned(),
            MindmapMutation::DeleteNode {
                node_id: "r".to_owned()
            }
        )
        .is_err());

    // Cannot add sibling to root
    assert!(engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm".to_owned(),
            MindmapMutation::AddSibling {
                sibling_node_id: "r".to_owned(),
                text: "Bad".to_owned()
            }
        )
        .is_err());

    // Cannot reparent child under its own descendant
    assert!(engine
        .mutate_mindmap(
            &ws_id,
            &doc.id,
            &"mm".to_owned(),
            MindmapMutation::ReparentNode {
                node_id: "c".to_owned(),
                new_parent_id: "g".to_owned(),
                index: None
            }
        )
        .is_err());
}

#[test]
fn test_43_database_column_conflict_missing_row_and_delete_column_cleans_view_refs() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "DBEdge");
    let doc = create_doc(&engine, &ws_id, "DB", DocMode::Page);

    let RpcData::Database(db) = expect_ok(engine.dispatch(RpcRequest::CreateDatabase {
        workspace_id: ws_id.clone(),
        doc_id: doc.id,
        title: "Metrics".to_owned(),
    })) else {
        panic!("expected DB");
    };

    // Duplicate column ID returns Conflict
    expect_err(
        engine.dispatch(RpcRequest::AddDatabaseColumn {
            workspace_id: ws_id.clone(),
            database_id: db.id.clone(),
            column: db.columns[0].clone(),
        }),
        ErrorCode::Conflict,
    );

    // Updating cell on missing row returns NotFound
    expect_err(
        engine.dispatch(RpcRequest::UpdateDatabaseCell {
            workspace_id: ws_id.clone(),
            database_id: db.id.clone(),
            row_id: "missing-row".to_owned(),
            column_id: db.columns[0].id.clone(),
            value: DbCellValue::Text("x".to_owned()),
        }),
        ErrorCode::NotFound,
    );

    // Add custom column referenced in view filter, sort, group_by, date_column_id
    expect_ok(engine.dispatch(RpcRequest::AddDatabaseColumn {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        column: DbColumn {
            id: "col-x".to_owned(),
            name: "X".to_owned(),
            column_type: DbColumnType::Date,
            width: 120.0,
        },
    }));
    expect_ok(engine.dispatch(RpcRequest::UpsertDatabaseView {
        workspace_id: ws_id.clone(),
        database_id: db.id.clone(),
        view: Box::new(DbView {
            id: "v-x".to_owned(),
            name: "By X".to_owned(),
            kind: DbViewKind::Calendar,
            filters: vec![DbFilter {
                column_id: "col-x".to_owned(),
                method: FilterMethod::IsNotEmpty,
                value: None,
            }],
            sorts: vec![DbSort {
                column_id: "col-x".to_owned(),
                direction: SortDirection::Asc,
            }],
            group_by: Some(DbGroupBy {
                column_id: "col-x".to_owned(),
                direction: SortDirection::Asc,
                hide_empty: false,
            }),
            hidden_column_ids: vec!["col-x".to_owned()],
            column_widths: BTreeMap::from([("col-x".to_owned(), 160.0)]),
            date_column_id: Some("col-x".to_owned()),
            cover_column_id: Some("col-x".to_owned()),
        }),
    }));

    // Delete col-x -> cleans up all references in v-x!
    let RpcData::Database(cleaned) = expect_ok(engine.dispatch(RpcRequest::DeleteDatabaseColumn {
        workspace_id: ws_id,
        database_id: db.id,
        column_id: "col-x".to_owned(),
    })) else {
        panic!("expected DB");
    };
    let vx = cleaned.views.iter().find(|v| v.id == "v-x").expect("v-x");
    assert!(vx.filters.is_empty());
    assert!(vx.sorts.is_empty());
    assert!(vx.group_by.is_none());
    assert!(vx.date_column_id.is_none());
    assert!(vx.cover_column_id.is_none());
    assert!(vx.hidden_column_ids.is_empty());
}

#[test]
fn test_44_collection_has_backlinks_rule_matches_wiki_linked_docs() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "WikiBacklinks");
    let src = create_doc(&engine, &ws_id, "Source", DocMode::Page);
    let tgt = create_doc(&engine, &ws_id, "Linked Target", DocMode::Page);
    let _orphan = create_doc(&engine, &ws_id, "Lonely", DocMode::Page);

    expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: src.id,
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("See [[Linked Target]] for context")],
    }));

    let col = engine
        .save_filters_as_collection(
            &ws_id,
            "Has Backlinks".to_owned(),
            None,
            vec![CollectionRule {
                field: RuleField::HasBacklinks,
                method: FilterMethod::Is,
                value: Some(FilterValue::Bool(true)),
            }],
            true,
            None,
            None,
        )
        .expect("save col");

    let RpcData::EvaluatedCollection(eval) =
        expect_ok(engine.dispatch(RpcRequest::EvaluateCollection {
            workspace_id: ws_id,
            collection_id: col.id,
        }))
    else {
        panic!("expected eval");
    };
    assert_eq!(eval.total_docs, 1);
    assert_eq!(eval.groups[0].docs[0].id, tgt.id);
}

#[test]
fn test_45_comments_validation_blank_body_and_wrong_doc_isolation() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "CommentEdge");
    let d1 = create_doc(&engine, &ws_id, "D1", DocMode::Page);
    let d2 = create_doc(&engine, &ws_id, "D2", DocMode::Page);

    expect_err(
        engine.dispatch(RpcRequest::AddComment {
            workspace_id: ws_id.clone(),
            doc_id: d1.id.clone(),
            block_id: None,
            anchor_quote: None,
            author: "A".to_owned(),
            body: "   ".to_owned(),
        }),
        ErrorCode::ValidationFailed,
    );

    let RpcData::Comment(c) = expect_ok(engine.dispatch(RpcRequest::AddComment {
        workspace_id: ws_id.clone(),
        doc_id: d1.id,
        block_id: None,
        anchor_quote: None,
        author: String::new(),
        body: "Valid comment".to_owned(),
    })) else {
        panic!("expected comment");
    };
    assert_eq!(c.author, "Local Author");

    // Attempting to resolve d1's comment via d2 must return NotFound
    expect_err(
        engine.dispatch(RpcRequest::ResolveComment {
            workspace_id: ws_id,
            doc_id: d2.id,
            comment_id: c.id,
            resolved: true,
        }),
        ErrorCode::NotFound,
    );
}

#[test]
fn test_46_undo_redo_multi_step_and_redo_cleared_after_new_mutation() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "MultiUndo");
    let doc = create_doc(&engine, &ws_id, "Doc", DocMode::Page);

    let RpcData::Block(b1) = expect_ok(engine.dispatch(RpcRequest::InsertBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        parent_id: None,
        after_block_id: None,
        kind: Box::new(BlockKind::Paragraph),
        content: vec![RichTextSpan::plain("Step 1")],
    })) else {
        panic!("expected block");
    };
    expect_ok(engine.dispatch(RpcRequest::UpdateBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: b1.id.clone(),
        kind: None,
        content: Some(vec![RichTextSpan::plain("Step 2")]),
    }));
    expect_ok(engine.dispatch(RpcRequest::UpdateBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: b1.id.clone(),
        kind: None,
        content: Some(vec![RichTextSpan::plain("Step 3")]),
    }));

    // Undo twice -> back to Step 1
    let RpcData::UndoRedo(u1) = expect_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected undo");
    };
    assert_eq!(u1.doc.blocks[&b1.id].content[0].text, "Step 2");

    let RpcData::UndoRedo(u2) = expect_ok(engine.dispatch(RpcRequest::Undo {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
    })) else {
        panic!("expected undo");
    };
    assert_eq!(u2.doc.blocks[&b1.id].content[0].text, "Step 1");
    assert!(u2.can_redo);

    // New edit clears redo stack!
    expect_ok(engine.dispatch(RpcRequest::UpdateBlock {
        workspace_id: ws_id.clone(),
        doc_id: doc.id.clone(),
        block_id: b1.id,
        kind: None,
        content: Some(vec![RichTextSpan::plain("Branched Step")]),
    }));
    let RpcData::UndoRedo(r) = expect_ok(engine.dispatch(RpcRequest::Redo {
        workspace_id: ws_id,
        doc_id: doc.id,
    })) else {
        panic!("expected redo");
    };
    assert!(!r.applied);
}

#[test]
fn test_47_html_import_strips_script_and_style_tags_safely() {
    let engine = Engine::open_in_memory().expect("open");
    let ws_id = create_ws(&engine, "SafeHtml");

    let html = r#"<!doctype html>
<html>
<head>
  <title>Clean &amp; Safe</title>
  <style>body { color: red; }</style>
  <script>alert('xss_payload_should_not_appear')</script>
</head>
<body>
  <h1>Heading One</h1>
  <p>Hello &lt;world&gt;!</p>
  <ul><li>Bullet item</li></ul>
  <hr/>
</body>
</html>"#;

    let RpcData::ImportedDoc(imp) = expect_ok(engine.dispatch(RpcRequest::ImportDoc {
        workspace_id: ws_id,
        format: ImportFormat::Html,
        filename: "sample.html".to_owned(),
        content: html.to_owned(),
        folder_id: None,
    })) else {
        panic!("expected ImportedDoc");
    };
    assert_eq!(imp.doc.meta.title, "Clean & Safe");
    let all_text: String = imp
        .doc
        .blocks
        .values()
        .flat_map(|b| b.content.iter().map(|s| s.text.as_str()))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(all_text.contains("Heading One"));
    assert!(all_text.contains("Hello <world>!"));
    assert!(all_text.contains("Bullet item"));
    assert!(!all_text.contains("xss_payload"));
    assert!(!all_text.contains("color: red"));
}

#[test]
fn test_48_search_with_special_fts5_characters_mode_tag_and_trash_filters() {
    let engine = Engine::open_in_memory_seeded().expect("seeded");
    let RpcData::Workspaces(workspaces) = expect_ok(engine.dispatch(RpcRequest::ListWorkspaces))
    else {
        panic!("expected workspaces");
    };
    let ws_id = workspaces[0].id.clone();

    // Malicious / punctuation-heavy FTS5 queries must never fail!
    for tricky in [
        "\"unclosed quote",
        "AND OR NOT NEAR",
        "Looseleaf* (foo -bar) ^9",
        "[[Architecture]] @#$%",
    ] {
        let RpcData::SearchHits(_) = expect_ok(engine.dispatch(RpcRequest::Search {
            workspace_id: ws_id.clone(),
            query: SearchQuery {
                query: tricky.to_owned(),
                ..SearchQuery::default()
            },
        })) else {
            panic!("expected SearchHits for '{tricky}'");
        };
    }

    // Mode + tag filter
    let RpcData::SearchHits(edgeless_hits) = expect_ok(engine.dispatch(RpcRequest::Search {
        workspace_id: ws_id.clone(),
        query: SearchQuery {
            query: "Architecture".to_owned(),
            tag_ids: vec!["architecture".to_owned()],
            mode: Some(DocMode::Edgeless),
            include_trashed: false,
            limit: Some(10),
            offset: Some(0),
        },
    })) else {
        panic!("expected hits");
    };
    assert!(!edgeless_hits.is_empty());
    assert!(edgeless_hits
        .iter()
        .all(|h| h.title == "Architecture Whiteboard" && h.primary_mode == DocMode::Edgeless));

    // Verify Collection upsert with empty name fails ValidationFailed
    let now = Utc::now();
    expect_err(
        engine.dispatch(RpcRequest::UpsertCollection {
            workspace_id: ws_id,
            collection: Box::new(Collection {
                id: String::new(),
                workspace_id: String::new(),
                name: "  ".to_owned(),
                icon: None,
                allow_list: Vec::new(),
                rules: Vec::new(),
                match_all: true,
                group_by: None,
                order_by: None,
                created_at: now,
                updated_at: now,
            }),
        }),
        ErrorCode::ValidationFailed,
    );
    let _ = HashMap::<String, DbCellValue>::new();
}
