use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Write};

use chrono::{DateTime, TimeZone, Utc};
use la_model::{
    BlobData, BlobMeta, Block, BlockKind, Collection, CollectionRule, CommentReply,
    CustomPropertyDef, CustomPropertyType, CustomPropertyValue, DatabaseModel, DbCellValue,
    DbColumn, DbColumnType, DbRow, DbView, DbViewKind, Doc, DocMeta, DocMode, EdgelessElement,
    ElementKind, FavoriteItem, FavoriteTarget, FilterMethod, FilterValue, FolderNode, LocalComment,
    MindmapLayout, MindmapNode, MindmapStyle, NumberFormat, PaperStock, RichTextSpan, RuleField,
    SelectOption, StickyColor, Tag, TextAlign, TextMarks, Theme, Viewport, Workspace,
    WorkspaceMeta, WorkspaceSettings, XYWH,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::{
    IoError, WorkspaceBackupBundle, WorkspaceBlob, blocks_to_doc_tree, blocks_to_markdown,
    export_doc_html, export_doc_snapshot, export_workspace_zip, import_doc_snapshot,
    import_outline_to_mindmap, import_workspace_zip, import_xmind_zip_to_mindmap,
    markdown_to_blocks,
};

fn utc(year: i32, month: u32, day: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, 12, 0, 0)
        .single()
        .expect("valid utc date")
}

fn sample_database(now: DateTime<Utc>) -> DatabaseModel {
    DatabaseModel {
        id: "db-tasks".into(),
        workspace_id: "ws-1".into(),
        doc_id: "doc-1".into(),
        title: "Project Tasks".into(),
        columns: vec![
            DbColumn {
                id: "c-title".into(),
                name: "Task".into(),
                column_type: DbColumnType::Title,
                width: 240.0,
            },
            DbColumn {
                id: "c-status".into(),
                name: "Status".into(),
                column_type: DbColumnType::Select {
                    options: vec![
                        SelectOption {
                            id: "todo".into(),
                            label: "To Do".into(),
                            color: "sky".into(),
                        },
                        SelectOption {
                            id: "done".into(),
                            label: "Done".into(),
                            color: "grass".into(),
                        },
                    ],
                },
                width: 140.0,
            },
            DbColumn {
                id: "c-done".into(),
                name: "Done".into(),
                column_type: DbColumnType::Checkbox,
                width: 80.0,
            },
            DbColumn {
                id: "c-budget".into(),
                name: "Budget".into(),
                column_type: DbColumnType::Number {
                    format: NumberFormat::Currency("USD".into()),
                },
                width: 120.0,
            },
        ],
        rows: vec![
            DbRow {
                id: "r1".into(),
                doc_id: None,
                cells: HashMap::from([
                    ("c-title".into(), DbCellValue::Text("Draft Spec".into())),
                    ("c-status".into(), DbCellValue::Select(Some("done".into()))),
                    ("c-done".into(), DbCellValue::Checkbox(true)),
                    ("c-budget".into(), DbCellValue::Number(150.0)),
                ]),
                order: 0,
                created_at: now,
                updated_at: now,
            },
            DbRow {
                id: "r2".into(),
                doc_id: None,
                cells: HashMap::from([
                    ("c-title".into(), DbCellValue::Text("Build ZIP | Backup".into())),
                    ("c-status".into(), DbCellValue::Select(Some("todo".into()))),
                    ("c-done".into(), DbCellValue::Checkbox(false)),
                    ("c-budget".into(), DbCellValue::Number(250.5)),
                ]),
                order: 1,
                created_at: now,
                updated_at: now,
            },
        ],
        views: vec![DbView {
            id: "v1".into(),
            name: "Table".into(),
            kind: DbViewKind::Table,
            filters: Vec::new(),
            sorts: Vec::new(),
            group_by: None,
            hidden_column_ids: Vec::new(),
            column_widths: BTreeMap::new(),
            date_column_id: None,
            cover_column_id: None,
        }],
        active_view_id: "v1".into(),
        created_at: now,
        updated_at: now,
    }
}

#[test]
fn markdown_parse_all_constructs_and_round_trip() {
    let md = r#"# Top Heading

## Sub Heading

### Level 3

###### Level 6

A paragraph with **bold**, *italic*, ~~strike~~, `inline_code`, [Looseleaf](https://looseleaf.local), [[design-doc]], [[api-doc|API Reference]], and $E = mc^2$.

- Bullet root
  - Nested bullet
    - Deep bullet
- Second root

1. First step
2. Second step

- [x] Done task
  - [ ] Nested subtask

> Simple quote line.

> [!NOTE]
> Remember to keep everything 100% local-first.

> [!WARNING]
> Do not delete unbacked blobs!

> [!INFO]
> Custom Obsidian-style info callout.

```rust
fn main() {
    println!("hello");
}
```

$$
\int_0^1 x^2 \, dx = \frac{1}{3}
$$

---

![Paper texture](blob-sha256-abc)

| Column A | Centered | Amount |
| --- | :---: | ---: |
| **Bold cell** | Middle | 42 |
| Plain | Center | 99 |
"#;

    let blocks = markdown_to_blocks(md, "doc-md");

    // Headings H1, H2, H3, H6
    assert!(matches!(blocks[0].kind, BlockKind::Heading { level: 1, .. }));
    assert!(matches!(blocks[1].kind, BlockKind::Heading { level: 2, .. }));
    assert!(matches!(blocks[2].kind, BlockKind::Heading { level: 3, .. }));
    assert!(matches!(blocks[3].kind, BlockKind::Heading { level: 6, .. }));

    // Rich inline paragraph
    let para = &blocks[4];
    assert!(matches!(para.kind, BlockKind::Paragraph));
    assert!(para.content.iter().any(|s| s.marks.bold && s.text == "bold"));
    assert!(para.content.iter().any(|s| s.marks.italic && s.text == "italic"));
    assert!(para.content.iter().any(|s| s.marks.strike && s.text == "strike"));
    assert!(para.content.iter().any(|s| s.marks.code && s.text == "inline_code"));
    assert!(
        para.content
            .iter()
            .any(|s| s.marks.link.as_deref() == Some("https://looseleaf.local"))
    );
    assert!(
        para.content
            .iter()
            .any(|s| s.marks.doc_ref.as_deref() == Some("design-doc") && s.text == "design-doc")
    );
    assert!(
        para.content
            .iter()
            .any(|s| s.marks.doc_ref.as_deref() == Some("api-doc") && s.text == "API Reference")
    );
    assert!(
        para.content
            .iter()
            .any(|s| s.marks.inline_latex.as_deref() == Some("E = mc^2"))
    );

    // Nested bullet hierarchy (parent_id and children)
    let bullet_root = blocks
        .iter()
        .find(|b| b.content.first().is_some_and(|s| s.text == "Bullet root"))
        .expect("bullet root");
    assert!(matches!(bullet_root.kind, BlockKind::BulletedList { .. }));
    assert!(bullet_root.parent_id.is_none());
    assert_eq!(bullet_root.children.len(), 1);
    let nested = blocks
        .iter()
        .find(|b| b.id == bullet_root.children[0])
        .expect("nested bullet");
    assert_eq!(nested.parent_id.as_deref(), Some(bullet_root.id.as_str()));
    assert_eq!(nested.children.len(), 1);

    // Numbered list
    assert_eq!(
        blocks
            .iter()
            .filter(|b| matches!(b.kind, BlockKind::NumberedList { .. }))
            .count(),
        2
    );

    // Nested Todo list
    let done_todo = blocks
        .iter()
        .find(|b| matches!(b.kind, BlockKind::TodoList { checked: true, .. }))
        .expect("done todo");
    assert_eq!(done_todo.children.len(), 1);
    let child_todo = blocks
        .iter()
        .find(|b| b.id == done_todo.children[0])
        .expect("child todo");
    assert!(matches!(
        child_todo.kind,
        BlockKind::TodoList { checked: false, .. }
    ));

    // Quote + 3 Callouts (NOTE, WARNING, INFO)
    assert!(blocks.iter().any(|b| matches!(b.kind, BlockKind::Quote)));
    assert!(blocks.iter().any(|b| matches!(
        &b.kind,
        BlockKind::Callout { tone, .. } if tone == "note"
    )));
    assert!(blocks.iter().any(|b| matches!(
        &b.kind,
        BlockKind::Callout { tone, .. } if tone == "warning"
    )));
    assert!(blocks.iter().any(|b| matches!(
        &b.kind,
        BlockKind::Callout { tone, .. } if tone == "info"
    )));

    // Fenced code block preserving language
    let code = blocks
        .iter()
        .find(|b| matches!(&b.kind, BlockKind::Code { language, .. } if language == "rust"))
        .expect("rust code block");
    assert!(code.content[0].text.contains("println!(\"hello\")"));

    // Display math block
    let math = blocks
        .iter()
        .find(|b| matches!(&b.kind, BlockKind::Latex { .. }))
        .expect("display latex block");
    if let BlockKind::Latex { equation } = &math.kind {
        assert!(equation.contains("\\int_0^1"));
    }

    // Divider & Image
    assert!(blocks.iter().any(|b| matches!(b.kind, BlockKind::Divider)));
    assert!(blocks.iter().any(|b| matches!(
        &b.kind,
        BlockKind::Image { blob_hash, caption, .. }
            if blob_hash == "blob-sha256-abc" && caption == "Paper texture"
    )));

    // GFM Table -> SimpleTable
    let table = blocks
        .iter()
        .find(|b| matches!(b.kind, BlockKind::SimpleTable { .. }))
        .expect("simple table");
    if let BlockKind::SimpleTable {
        headers,
        rows,
        alignments,
    } = &table.kind
    {
        assert!(*headers);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            alignments,
            &vec![TextAlign::Left, TextAlign::Center, TextAlign::Right]
        );
        assert!(rows[1][0].iter().any(|s| s.marks.bold && s.text == "Bold cell"));
    }

    // Round-trip export to Markdown and re-parse!
    let exported = blocks_to_markdown("", &blocks, &[]);
    assert!(exported.contains("[[design-doc]]"));
    assert!(exported.contains("[[api-doc|API Reference]]"));
    assert!(exported.contains("$E = mc^2$"));
    assert!(exported.contains("> [!WARNING]"));
    assert!(exported.contains("```rust"));
    assert!(exported.contains("| --- | :---: | ---: |"));

    let reparsed = markdown_to_blocks(&exported, "doc-md-2");
    assert_eq!(
        reparsed
            .iter()
            .filter(|b| matches!(b.kind, BlockKind::Heading { .. }))
            .count(),
        4
    );
    assert!(reparsed.iter().any(|b| matches!(b.kind, BlockKind::SimpleTable { .. })));
    assert!(reparsed.iter().any(|b| matches!(b.kind, BlockKind::Latex { .. })));
}

#[test]
fn blocks_to_markdown_renders_embedded_database_as_table() {
    let now = utc(2026, 5, 20);
    let db = sample_database(now);
    let blocks = vec![
        Block {
            id: "b1".into(),
            parent_id: None,
            kind: BlockKind::Paragraph,
            content: vec![RichTextSpan::plain("Sprint tracker below:")],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
        Block {
            id: "b2".into(),
            parent_id: None,
            kind: BlockKind::Database {
                database_id: db.id.clone(),
            },
            content: Vec::new(),
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
    ];

    let md = blocks_to_markdown("Roadmap", &blocks, &[db]);
    assert!(md.starts_with("# Roadmap\n\n"));
    assert!(md.contains("### Project Tasks"));
    assert!(md.contains("| Task | Status | Done | Budget |"));
    assert!(md.contains("| Draft Spec | Done | [x] | USD 150 |"));
    assert!(md.contains(r"| Build ZIP \| Backup | To Do | [ ] | USD 250.50 |"));
}

#[test]
fn export_doc_html_uses_looseleaf_palette_print_css_and_escapes_xss() {
    let now = utc(2026, 5, 20);
    let db = sample_database(now);

    let blocks = vec![
        Block {
            id: "b1".into(),
            parent_id: None,
            kind: BlockKind::Paragraph,
            content: vec![
                RichTextSpan::plain("Watch out for <script>alert('xss')</script> & "),
                RichTextSpan {
                    text: "evil link".into(),
                    marks: TextMarks {
                        link: Some("javascript:alert(1)".into()),
                        ..TextMarks::default()
                    },
                },
            ],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
        Block {
            id: "b2".into(),
            parent_id: None,
            kind: BlockKind::Callout {
                icon: "⚠️".into(),
                tone: "warning".into(),
            },
            content: vec![RichTextSpan::plain("Check paper stock")],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
        Block {
            id: "b3".into(),
            parent_id: None,
            kind: BlockKind::Database {
                database_id: db.id.clone(),
            },
            content: Vec::new(),
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
    ];

    let (root_ids, block_map) = blocks_to_doc_tree(blocks.clone());
    let doc = Doc {
        id: "doc-html".into(),
        workspace_id: "ws-1".into(),
        meta: DocMeta {
            title: "Design <Note> & \"Specs\"".into(),
            icon: None,
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Paper),
            full_width: Some(false),
            tags: vec!["looseleaf".into(), "print<tag>".into()],
            folder_id: None,
            favorite: true,
            is_template: false,
            is_journal: false,
            journal_date: None,
            trashed: false,
            trashed_at: None,
            properties: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        },
        root_block_ids: root_ids,
        blocks: block_map,
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    };

    let html = export_doc_html(&doc, &blocks, &[db]);
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("#f8f5ee"));
    assert!(html.contains("#2a2420"));
    assert!(html.contains("#2c4f9e"));
    assert!(html.contains("@media print"));
    // XSS neutralized
    assert!(!html.contains("<script>alert"));
    assert!(html.contains("&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;"));
    assert!(!html.contains("javascript:alert(1)"));
    assert!(html.contains("href=\"#\""));
    assert!(html.contains("Design &lt;Note&gt; &amp; &quot;Specs&quot;"));
    // Embedded database rendered
    assert!(html.contains("Project Tasks"));
    assert!(html.contains("USD 150"));
}

#[test]
fn doc_snapshot_json_round_trip_preserves_metadata_blocks_canvas_and_databases() {
    let now = utc(2026, 5, 20);
    let db = sample_database(now);
    let blocks = markdown_to_blocks("# Canvas + Page\n\n- [x] Synced", "doc-snap");
    let (root_ids, block_map) = blocks_to_doc_tree(blocks);

    let mut elements = BTreeMap::new();
    elements.insert(
        "el-sticky".into(),
        EdgelessElement {
            id: "el-sticky".into(),
            xywh: XYWH::new(120.0, 80.0, 220.0, 180.0),
            rotate: -2.5,
            z_index: 1,
            locked: false,
            opacity: 1.0,
            group_id: None,
            frame_id: None,
            kind: ElementKind::StickyNote {
                text: "Pin on corkboard".into(),
                color: StickyColor::Yellow,
                tilted: true,
            },
            created_at: now,
            updated_at: now,
        },
    );
    elements.insert(
        "el-mm".into(),
        EdgelessElement {
            id: "el-mm".into(),
            xywh: XYWH::new(400.0, 100.0, 500.0, 300.0),
            rotate: 0.0,
            z_index: 2,
            locked: false,
            opacity: 1.0,
            group_id: None,
            frame_id: None,
            kind: ElementKind::Mindmap {
                layout: MindmapLayout::Balanced,
                style: MindmapStyle::Two,
                root: Box::new(MindmapNode {
                    id: "mm-root".into(),
                    text: "Core".into(),
                    collapsed: false,
                    color: None,
                    children: Vec::new(),
                }),
            },
            created_at: now,
            updated_at: now,
        },
    );

    let mut props = BTreeMap::new();
    props.insert("sprint".into(), CustomPropertyValue::Number(7.0));

    let doc = Doc {
        id: "doc-snap".into(),
        workspace_id: "ws-1".into(),
        meta: DocMeta {
            title: "Hybrid Sheet".into(),
            icon: Some("📄".into()),
            cover_blob_hash: Some("deadbeef".into()),
            primary_mode: DocMode::Edgeless,
            paper_stock: Some(PaperStock::DotGrid),
            full_width: Some(true),
            tags: vec!["canvas".into()],
            folder_id: Some("folder-1".into()),
            favorite: true,
            is_template: false,
            is_journal: false,
            journal_date: None,
            trashed: false,
            trashed_at: None,
            properties: props,
            created_at: now,
            updated_at: now,
        },
        root_block_ids: root_ids,
        blocks: block_map,
        elements,
        viewport: Viewport {
            x: -50.0,
            y: 25.0,
            zoom: 1.25,
        },
        comments: vec![LocalComment {
            id: "cm-1".into(),
            doc_id: "doc-snap".into(),
            block_id: None,
            anchor_quote: Some("Synced".into()),
            author: "Local User".into(),
            body: "Looks good!".into(),
            resolved: false,
            replies: vec![CommentReply {
                id: "rp-1".into(),
                author: "Local User".into(),
                body: "Confirmed.".into(),
                created_at: now,
            }],
            created_at: now,
            updated_at: now,
        }],
        revision: 4,
    };

    let json = export_doc_snapshot(&doc, std::slice::from_ref(&db)).expect("export snapshot");
    let imported = import_doc_snapshot(&json).expect("import snapshot");
    assert_eq!(imported.doc, doc);
    assert_eq!(imported.databases, vec![db]);

    // Reject unsupported format
    let bad = r#"{"format":"other","version":1,"exportedAt":"2026-05-20T12:00:00Z","doc":{}}"#;
    assert!(import_doc_snapshot(bad).is_err());
}

#[test]
fn workspace_zip_backup_and_restore_round_trip_with_binary_blobs() {
    let now = utc(2026, 5, 20);
    let workspace = Workspace {
        id: "ws-main".into(),
        meta: WorkspaceMeta {
            name: "Looseleaf Desk".into(),
            icon: Some("📓".into()),
            description: "Local stationery workspace".into(),
            avatar_blob_hash: Some("blob1234".into()),
        },
        settings: WorkspaceSettings {
            theme: Theme::Forest,
            paper_stock: PaperStock::Ledger,
            calendar_first_day_of_week: 1,
            ..WorkspaceSettings::default()
        },
        custom_properties: vec![CustomPropertyDef {
            id: "prop-owner".into(),
            name: "Owner".into(),
            property_type: CustomPropertyType::Text,
            icon: None,
            order: 0,
        }],
        created_at: now,
        updated_at: now,
    };

    let blocks = markdown_to_blocks("# Welcome\n\nNotes here.", "doc-1");
    let (root_ids, block_map) = blocks_to_doc_tree(blocks);
    let doc = Doc {
        id: "doc-1".into(),
        workspace_id: "ws-main".into(),
        meta: DocMeta {
            title: "Welcome".into(),
            icon: None,
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Paper),
            full_width: None,
            tags: vec!["tag-1".into()],
            folder_id: Some("fold-1".into()),
            favorite: true,
            is_template: false,
            is_journal: false,
            journal_date: None,
            trashed: false,
            trashed_at: None,
            properties: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        },
        root_block_ids: root_ids,
        blocks: block_map,
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    };

    let png_bytes: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0xFF, 0x42];
    let blob = WorkspaceBlob {
        meta: BlobMeta {
            hash: "blob1234".into(),
            workspace_id: "ws-main".into(),
            filename: "cover.png".into(),
            mime: "image/png".into(),
            size_bytes: png_bytes.len() as u64,
            created_at: now,
        },
        bytes: png_bytes.clone(),
    };
    // Verify BlobData base64 conversion round-trip too
    let blob_data: BlobData = blob.to_blob_data();
    assert_eq!(WorkspaceBlob::from_blob_data(&blob_data).expect("b64"), blob);

    let bundle = WorkspaceBackupBundle {
        workspace,
        docs: vec![doc],
        databases: vec![sample_database(now)],
        collections: vec![Collection {
            id: "col-1".into(),
            workspace_id: "ws-main".into(),
            name: "Pinned".into(),
            icon: None,
            allow_list: vec!["doc-1".into()],
            rules: vec![CollectionRule {
                field: RuleField::Favorite,
                method: FilterMethod::Is,
                value: Some(FilterValue::Bool(true)),
            }],
            match_all: true,
            group_by: None,
            order_by: None,
            created_at: now,
            updated_at: now,
        }],
        tags: vec![Tag {
            id: "tag-1".into(),
            workspace_id: "ws-main".into(),
            name: "Design".into(),
            color: "sky".into(),
            created_at: now,
        }],
        folders: vec![FolderNode {
            id: "fold-1".into(),
            workspace_id: "ws-main".into(),
            parent_id: None,
            name: "Projects".into(),
            icon: None,
            order: 0,
            created_at: now,
            updated_at: now,
        }],
        favorites: vec![FavoriteItem {
            id: "fav-1".into(),
            workspace_id: "ws-main".into(),
            target: FavoriteTarget::Doc {
                doc_id: "doc-1".into(),
            },
            order: 0,
            created_at: now,
        }],
        comments: vec![LocalComment {
            id: "c-ws-1".into(),
            doc_id: "doc-1".into(),
            block_id: None,
            anchor_quote: None,
            author: "User".into(),
            body: "Margin note".into(),
            resolved: false,
            replies: Vec::new(),
            created_at: now,
            updated_at: now,
        }],
        blobs: vec![blob],
        exported_at: now,
    };

    let zip_bytes = export_workspace_zip(&bundle).expect("export workspace zip");
    assert!(zip_bytes.len() > 64);

    let restored = import_workspace_zip(&zip_bytes).expect("import workspace zip");
    assert_eq!(restored, bundle);
    assert_eq!(restored.blobs[0].bytes, png_bytes);
}

#[test]
fn outline_to_mindmap_handles_indented_bullets_headings_and_multiple_roots() {
    let outline = r#"
- Looseleaf AFFiNE
  - Backend
    - la-query
    - la-io
  - Frontend
    - Page Editor
    - Edgeless Canvas
"#;
    let root = import_outline_to_mindmap(outline);
    assert_eq!(root.text, "Looseleaf AFFiNE");
    assert_eq!(root.children.len(), 2);
    assert_eq!(root.children[0].text, "Backend");
    assert_eq!(root.children[0].children.len(), 2);
    assert_eq!(root.children[0].children[0].text, "la-query");
    assert_eq!(root.children[0].children[1].text, "la-io");
    assert_eq!(root.children[1].text, "Frontend");
    assert_eq!(root.children[1].children.len(), 2);

    // Mixed headings + nested bullets
    let heading_outline = "# Strategy\n## Q1\n- Ship MVP\n  - Write tests\n## Q2\n1. Polish UX\n";
    let h_root = import_outline_to_mindmap(heading_outline);
    assert_eq!(h_root.text, "Strategy");
    assert_eq!(h_root.children.len(), 2);
    assert_eq!(h_root.children[0].text, "Q1");
    assert_eq!(h_root.children[0].children[0].text, "Ship MVP");
    assert_eq!(h_root.children[0].children[0].children[0].text, "Write tests");
    assert_eq!(h_root.children[1].text, "Q2");
    assert_eq!(h_root.children[1].children[0].text, "Polish UX");

    // Multiple top-level roots get wrapped under synthetic "Mindmap" root
    let multi = "- Branch A\n- Branch B\n";
    let m_root = import_outline_to_mindmap(multi);
    assert_eq!(m_root.text, "Mindmap");
    assert_eq!(m_root.children.len(), 2);

    // Empty input
    let empty = import_outline_to_mindmap("   \n\n  ");
    assert_eq!(empty.text, "Mindmap");
    assert!(empty.children.is_empty());
}

#[test]
fn xmind_zip_to_mindmap_parses_content_json_recursively() {
    let content_json = r##"[
      {
        "id": "sheet-1",
        "title": "Main Sheet",
        "rootTopic": {
          "id": "topic-root",
          "title": "Product Roadmap",
          "style": { "properties": { "svg:fill": "#f8f5ee" } },
          "children": {
            "attached": [
              {
                "id": "t-1",
                "title": "Core Engine",
                "branch": "folded",
                "children": {
                  "attached": [
                    { "id": "t-1-1", "title": "Query Evaluator" },
                    { "id": "t-1-2", "title": "I/O Converters" }
                  ]
                }
              },
              {
                "id": "t-2",
                "title": "Desktop Shell"
              }
            ]
          }
        }
      }
    ]"##;

    let cursor = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(cursor);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer
        .start_file("content.json", opts)
        .expect("start content.json");
    writer
        .write_all(content_json.as_bytes())
        .expect("write content.json");
    let xmind_bytes = writer.finish().expect("finish zip").into_inner();

    let tree = import_xmind_zip_to_mindmap(&xmind_bytes).expect("import xmind");
    assert_eq!(tree.id, "topic-root");
    assert_eq!(tree.text, "Product Roadmap");
    assert_eq!(tree.color.as_deref(), Some("#f8f5ee"));
    assert!(!tree.collapsed);
    assert_eq!(tree.children.len(), 2);
    assert_eq!(tree.children[0].id, "t-1");
    assert_eq!(tree.children[0].text, "Core Engine");
    assert!(tree.children[0].collapsed);
    assert_eq!(tree.children[0].children.len(), 2);
    assert_eq!(tree.children[0].children[0].text, "Query Evaluator");
    assert_eq!(tree.children[0].children[1].text, "I/O Converters");
    assert_eq!(tree.children[1].text, "Desktop Shell");

    // Missing content.json returns MissingEntry error
    let cursor2 = Cursor::new(Vec::new());
    let mut writer2 = ZipWriter::new(cursor2);
    writer2.start_file("other.txt", opts).expect("start");
    writer2.write_all(b"hi").expect("write");
    let bad_zip = writer2.finish().expect("finish").into_inner();
    assert!(matches!(
        import_xmind_zip_to_mindmap(&bad_zip),
        Err(IoError::MissingEntry(name)) if name == "content.json"
    ));
}

#[test]
fn markdown_fenced_code_with_embedded_backticks_round_trips_and_preserves_brackets() {
    let now = utc(2026, 5, 20);
    let blocks = vec![Block {
        id: "b-code".into(),
        parent_id: None,
        kind: BlockKind::Code {
            language: "markdown".into(),
            caption: String::new(),
            line_numbers: true,
            wrap: false,
            preview_mode: la_model::CodePreviewMode::Code,
        },
        content: vec![RichTextSpan::plain(
            "Example:\n```rust\nlet x = arr[[0]];\n```",
        )],
        children: Vec::new(),
        created_at: now,
        updated_at: now,
    }];

    let md = blocks_to_markdown("", &blocks, &[]);
    assert!(md.starts_with("````markdown\n"));

    let reparsed = markdown_to_blocks(&md, "doc-code");
    assert_eq!(reparsed.len(), 1);
    assert!(matches!(
        &reparsed[0].kind,
        BlockKind::Code { language, .. } if language == "markdown"
    ));
    // Double brackets inside code block must NOT be converted into wikilinks
    assert!(reparsed[0].content.iter().all(|s| s.marks.doc_ref.is_none()));
    assert!(reparsed[0].content[0].text.contains("arr[[0]]"));
}

#[test]
fn workspace_zip_rejects_path_traversal_and_missing_manifest() {
    // Missing manifest.json
    let cursor = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(cursor);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer.start_file("workspace.json", opts).expect("start");
    writer.write_all(b"{}").expect("write");
    let no_manifest = writer.finish().expect("finish").into_inner();
    assert!(matches!(
        import_workspace_zip(&no_manifest),
        Err(IoError::MissingEntry(name)) if name == "manifest.json"
    ));

    // Path traversal entry inside archive
    let cursor2 = Cursor::new(Vec::new());
    let mut writer2 = ZipWriter::new(cursor2);
    let manifest_json = r#"{
      "format": "looseleaf-affine-workspace",
      "version": 1,
      "exportedAt": "2026-05-20T12:00:00Z",
      "workspaceId": "ws-1",
      "workspaceName": "Test",
      "docCount": 0,
      "databaseCount": 0,
      "collectionCount": 0,
      "tagCount": 0,
      "folderCount": 0,
      "favoriteCount": 0,
      "commentCount": 0,
      "blobCount": 0
    }"#;
    let ws_json = serde_json::to_string(&Workspace {
        id: "ws-1".into(),
        meta: WorkspaceMeta {
            name: "Test".into(),
            icon: None,
            description: String::new(),
            avatar_blob_hash: None,
        },
        settings: WorkspaceSettings::default(),
        custom_properties: Vec::new(),
        created_at: utc(2026, 5, 20),
        updated_at: utc(2026, 5, 20),
    })
    .expect("ws json");
    writer2.start_file("manifest.json", opts).expect("m");
    writer2.write_all(manifest_json.as_bytes()).expect("mw");
    writer2.start_file("workspace.json", opts).expect("w");
    writer2.write_all(ws_json.as_bytes()).expect("ww");
    writer2.start_file("../escape.json", opts).expect("e");
    writer2.write_all(b"{}").expect("ew");
    let traversal_zip = writer2.finish().expect("finish").into_inner();
    assert!(matches!(
        import_workspace_zip(&traversal_zip),
        Err(IoError::InvalidFormat(_))
    ));
}

#[test]
fn html_export_falls_back_to_doc_blocks_and_snapshot_validates_version() {
    let now = utc(2026, 5, 20);
    let blocks = markdown_to_blocks("## Section\n\n- [x] Shipped\n\n$$\na^2 + b^2 = c^2\n$$\n\n| K | V |\n| --- | ---: |\n| A | 1 |", "doc-fb");
    let (root_ids, block_map) = blocks_to_doc_tree(blocks);
    let doc = Doc {
        id: "doc-fb".into(),
        workspace_id: "ws-1".into(),
        meta: DocMeta {
            title: "Fallback HTML".into(),
            icon: None,
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Paper),
            full_width: Some(true),
            tags: Vec::new(),
            folder_id: None,
            favorite: false,
            is_template: false,
            is_journal: false,
            journal_date: None,
            trashed: false,
            trashed_at: None,
            properties: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        },
        root_block_ids: root_ids,
        blocks: block_map,
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    };

    // Pass empty `&[]` slice so export_doc_html traverses doc.root_block_ids + doc.blocks
    let html = export_doc_html(&doc, &[], &[]);
    assert!(html.contains("<h2>Section</h2>"));
    assert!(html.contains("checked"));
    assert!(html.contains("a^2 + b^2 = c^2"));
    assert!(html.contains("<table class=\"ll-table\">"));
    assert!(html.contains("1080px")); // full_width respected

    // Snapshot unsupported version returns UnsupportedVersion(99)
    let valid_json = export_doc_snapshot(&doc, &[]).expect("snap");
    let future_json = valid_json.replacen("\"version\": 1", "\"version\": 99", 1);
    assert!(matches!(
        import_doc_snapshot(&future_json),
        Err(IoError::UnsupportedVersion(99))
    ));
}

#[test]
fn markdown_nested_ordered_list_round_trip_preserves_hierarchy_for_single_and_double_digit_markers()
{
    let now = utc(2026, 5, 20);
    let mut blocks = Vec::new();

    // Build 10 ordered items where item 1 has nested ordered + bullet + todo children,
    // and item 10 ("10. " = 4 chars) has a nested ordered child and nested bullet child.
    let mk = |id: &str, parent: Option<&str>, kind: BlockKind, text: &str, children: Vec<&str>| {
        Block {
            id: id.into(),
            parent_id: parent.map(ToString::to_string),
            kind,
            content: vec![RichTextSpan::plain(text)],
            children: children.into_iter().map(ToString::to_string).collect(),
            created_at: now,
            updated_at: now,
        }
    };

    blocks.push(mk(
        "o1",
        None,
        BlockKind::NumberedList { collapsed: false },
        "Step 1",
        vec!["o1-1", "o1-b"],
    ));
    blocks.push(mk(
        "o1-1",
        Some("o1"),
        BlockKind::NumberedList { collapsed: false },
        "Substep 1.1",
        vec!["o1-1-t"],
    ));
    blocks.push(mk(
        "o1-1-t",
        Some("o1-1"),
        BlockKind::TodoList {
            checked: true,
            collapsed: false,
        },
        "Deep checked todo",
        vec![],
    ));
    blocks.push(mk(
        "o1-b",
        Some("o1"),
        BlockKind::BulletedList { collapsed: false },
        "Bullet under Step 1",
        vec![],
    ));

    for i in 2..=9 {
        blocks.push(mk(
            &format!("o{i}"),
            None,
            BlockKind::NumberedList { collapsed: false },
            &format!("Step {i}"),
            vec![],
        ));
    }

    blocks.push(mk(
        "o10",
        None,
        BlockKind::NumberedList { collapsed: false },
        "Step 10",
        vec!["o10-1", "o10-b"],
    ));
    blocks.push(mk(
        "o10-1",
        Some("o10"),
        BlockKind::NumberedList { collapsed: false },
        "Substep 10.1",
        vec![],
    ));
    blocks.push(mk(
        "o10-b",
        Some("o10"),
        BlockKind::BulletedList { collapsed: false },
        "Bullet under Step 10",
        vec![],
    ));

    let md = blocks_to_markdown("", &blocks, &[]);
    assert!(md.contains("1. Step 1\n   1. Substep 1.1\n      - [x] Deep checked todo\n   - Bullet under Step 1"));
    assert!(md.contains("10. Step 10\n    1. Substep 10.1\n    - Bullet under Step 10"));

    // Round-trip back through pulldown-cmark and verify hierarchy did NOT flatten
    let reparsed = markdown_to_blocks(&md, "doc-ord");

    let step1 = reparsed
        .iter()
        .find(|b| b.content.first().is_some_and(|s| s.text == "Step 1"))
        .expect("Step 1");
    assert!(step1.parent_id.is_none());
    assert_eq!(step1.children.len(), 2);

    let sub1 = reparsed
        .iter()
        .find(|b| b.id == step1.children[0])
        .expect("Substep 1.1");
    assert_eq!(sub1.parent_id.as_deref(), Some(step1.id.as_str()));
    assert!(matches!(sub1.kind, BlockKind::NumberedList { .. }));
    assert_eq!(sub1.children.len(), 1);

    let deep_todo = reparsed
        .iter()
        .find(|b| b.id == sub1.children[0])
        .expect("Deep checked todo");
    assert_eq!(deep_todo.parent_id.as_deref(), Some(sub1.id.as_str()));
    assert!(matches!(
        deep_todo.kind,
        BlockKind::TodoList { checked: true, .. }
    ));

    let step1_bullet = reparsed
        .iter()
        .find(|b| b.id == step1.children[1])
        .expect("Bullet under Step 1");
    assert_eq!(step1_bullet.parent_id.as_deref(), Some(step1.id.as_str()));
    assert!(matches!(step1_bullet.kind, BlockKind::BulletedList { .. }));

    let step10 = reparsed
        .iter()
        .find(|b| b.content.first().is_some_and(|s| s.text == "Step 10"))
        .expect("Step 10");
    assert!(step10.parent_id.is_none());
    assert_eq!(step10.children.len(), 2);

    let sub10 = reparsed
        .iter()
        .find(|b| b.id == step10.children[0])
        .expect("Substep 10.1");
    assert_eq!(sub10.parent_id.as_deref(), Some(step10.id.as_str()));
    assert!(matches!(sub10.kind, BlockKind::NumberedList { .. }));

    let step10_bullet = reparsed
        .iter()
        .find(|b| b.id == step10.children[1])
        .expect("Bullet under Step 10");
    assert_eq!(step10_bullet.parent_id.as_deref(), Some(step10.id.as_str()));
    assert!(matches!(step10_bullet.kind, BlockKind::BulletedList { .. }));
}
