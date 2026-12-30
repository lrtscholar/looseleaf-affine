//! Comprehensive JSON serde round-trip and wire-contract tests for `la-model`.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, TimeZone, Utc};
use la_model::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

fn fixed_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 30, 0, 30, 0).unwrap()
}

fn assert_roundtrip<T>(value: &T) -> Value
where
    T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json_val = serde_json::to_value(value).expect("serialize to Value");
    let json_str = serde_json::to_string(value).expect("serialize to String");
    let decoded: T = serde_json::from_str(&json_str).expect("deserialize from String");
    assert_eq!(value, &decoded, "round-trip mismatch for JSON: {json_str}");
    json_val
}

/// Recursively verifies no object keys contain underscores (except map keys inside `blocks`,
/// `elements`, `properties`, `cells`, `columnWidths` which hold user/UUID IDs).
fn assert_camel_case_keys(val: &Value, path: &str) {
    match val {
        Value::Object(map) => {
            let is_dynamic_map = path.ends_with(".blocks")
                || path.ends_with(".elements")
                || path.ends_with(".properties")
                || path.ends_with(".cells")
                || path.ends_with(".columnWidths");
            for (k, v) in map {
                if !is_dynamic_map {
                    assert!(
                        !k.contains('_'),
                        "snake_case key `{k}` found at `{path}.{k}`"
                    );
                }
                assert_camel_case_keys(v, &format!("{path}.{k}"));
            }
        }
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                assert_camel_case_keys(item, &format!("{path}[{idx}]"));
            }
        }
        _ => {}
    }
}

fn sample_workspace() -> Workspace {
    let now = fixed_time();
    Workspace {
        id: "ws-1".into(),
        meta: WorkspaceMeta {
            name: "Personal Notebook".into(),
            icon: Some("notebook".into()),
            description: "Local-first research desk".into(),
            avatar_blob_hash: Some("deadbeef".into()),
        },
        settings: WorkspaceSettings {
            theme: Theme::DarkChalkboard,
            paper_stock: PaperStock::IndexCard,
            density: Density::Calm,
            reduced_motion: ReducedMotion::Reduce,
            font_family: FontFamily::Hand,
            font_size: 17,
            default_doc_mode: DefaultDocMode::Ask,
            full_width_default: true,
            display_doc_info: true,
            display_backlinks: true,
            code_line_numbers: true,
            auto_title_with_date: true,
            date_title_format: "YYYY-MM-DD".into(),
            default_doc_template_id: Some("tpl-doc".into()),
            default_journal_template_id: Some("tpl-journal".into()),
            calendar_first_day_of_week: 1,
            edgeless_background: EdgelessBackground::Graph,
            spellcheck: true,
            auto_snapshot_interval_mins: 10,
        },
        custom_properties: vec![
            CustomPropertyDef {
                id: "prop-status".into(),
                name: "Status".into(),
                property_type: CustomPropertyType::Text,
                icon: Some("tag".into()),
                order: 0,
            },
            CustomPropertyDef {
                id: "prop-priority".into(),
                name: "Priority".into(),
                property_type: CustomPropertyType::Number,
                icon: None,
                order: 1,
            },
        ],
        created_at: now,
        updated_at: now,
    }
}

fn sample_rich_span_full() -> RichTextSpan {
    RichTextSpan {
        text: "Euler identity".into(),
        marks: TextMarks {
            bold: true,
            italic: true,
            underline: true,
            strike: true,
            code: true,
            color: Some("#2c4f9e".into()),
            highlight: Some("#f8dc4c".into()),
            link: Some("https://example.org".into()),
            inline_latex: Some("e^{i\\pi} + 1 = 0".into()),
            doc_ref: Some("doc-math".into()),
            date_ref: Some("2026-12-30".into()),
            comment_id: Some("cmt-1".into()),
        },
    }
}

fn sample_doc() -> Doc {
    let now = fixed_time();
    let mut props = BTreeMap::new();
    props.insert(
        "prop-status".into(),
        CustomPropertyValue::Text("Active".into()),
    );
    props.insert("prop-priority".into(), CustomPropertyValue::Number(1.5));
    props.insert("prop-done".into(), CustomPropertyValue::Checkbox(true));
    props.insert(
        "prop-due".into(),
        CustomPropertyValue::Date("2026-12-31".into()),
    );
    props.insert(
        "prop-tags".into(),
        CustomPropertyValue::Tags(vec!["rust".into(), "offline".into()]),
    );

    let blk = Block {
        id: "blk-1".into(),
        parent_id: None,
        kind: BlockKind::Heading {
            level: 1,
            collapsed: false,
        },
        content: vec![RichTextSpan::plain("Welcome"), sample_rich_span_full()],
        children: vec![],
        created_at: now,
        updated_at: now,
    };
    let mut blocks = BTreeMap::new();
    blocks.insert(blk.id.clone(), blk);

    let elem = EdgelessElement {
        id: "el-1".into(),
        xywh: XYWH::new(10.0, 20.0, 240.0, 180.0),
        rotate: -1.5,
        z_index: 5,
        locked: false,
        opacity: 0.95,
        group_id: None,
        frame_id: None,
        kind: ElementKind::StickyNote {
            text: "Sketch layout".into(),
            color: StickyColor::Yellow,
            tilted: true,
        },
        created_at: now,
        updated_at: now,
    };
    let mut elements = BTreeMap::new();
    elements.insert(elem.id.clone(), elem);

    Doc {
        id: "doc-1".into(),
        workspace_id: "ws-1".into(),
        meta: DocMeta {
            title: "Architecture Desk".into(),
            icon: Some("page".into()),
            cover_blob_hash: Some("cafebabe".into()),
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::DotGrid),
            full_width: Some(false),
            tags: vec!["tag-1".into()],
            folder_id: Some("fld-1".into()),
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
        root_block_ids: vec!["blk-1".into()],
        blocks,
        elements,
        viewport: Viewport {
            x: 120.0,
            y: -45.0,
            zoom: 1.25,
        },
        comments: vec![LocalComment {
            id: "cmt-1".into(),
            doc_id: "doc-1".into(),
            block_id: Some("blk-1".into()),
            anchor_quote: Some("Euler identity".into()),
            author: "You".into(),
            body: "Check KaTeX rendering.".into(),
            resolved: false,
            replies: vec![CommentReply {
                id: "rep-1".into(),
                author: "You".into(),
                body: "Verified locally.".into(),
                created_at: now,
            }],
            created_at: now,
            updated_at: now,
        }],
        revision: 7,
    }
}

fn sample_doc_summary() -> DocSummary {
    let now = fixed_time();
    DocSummary {
        id: "doc-1".into(),
        workspace_id: "ws-1".into(),
        title: "Architecture Desk".into(),
        icon: Some("page".into()),
        primary_mode: DocMode::Edgeless,
        tags: vec!["tag-1".into()],
        folder_id: Some("fld-1".into()),
        favorite: true,
        is_template: false,
        is_journal: true,
        journal_date: Some("2026-12-30".into()),
        trashed: false,
        trashed_at: None,
        excerpt: "Welcome Euler identity".into(),
        word_count: 3,
        block_count: 1,
        element_count: 1,
        created_at: now,
        updated_at: now,
    }
}

fn sample_database() -> DatabaseModel {
    let now = fixed_time();
    let mut cells = HashMap::new();
    cells.insert("col-title".into(), DbCellValue::Text("Ship Wave 1A".into()));
    cells.insert("col-num".into(), DbCellValue::Number(99.5));
    cells.insert("col-prog".into(), DbCellValue::Progress(80));
    cells.insert("col-check".into(), DbCellValue::Checkbox(true));
    cells.insert(
        "col-date".into(),
        DbCellValue::Date {
            start: "2026-12-30".into(),
            end: Some("2026-12-31".into()),
            include_time: false,
        },
    );

    let mut column_widths = BTreeMap::new();
    column_widths.insert("col-title".into(), 260.0);

    DatabaseModel {
        id: "db-1".into(),
        workspace_id: "ws-1".into(),
        doc_id: "doc-1".into(),
        title: "Roadmap".into(),
        columns: vec![
            DbColumn {
                id: "col-title".into(),
                name: "Task".into(),
                column_type: DbColumnType::Title,
                width: 240.0,
            },
            DbColumn {
                id: "col-budget".into(),
                name: "Budget".into(),
                column_type: DbColumnType::Number {
                    format: NumberFormat::Currency("USD".into()),
                },
                width: 140.0,
            },
            DbColumn {
                id: "col-stage".into(),
                name: "Stage".into(),
                column_type: DbColumnType::Select {
                    options: vec![SelectOption {
                        id: "opt-1".into(),
                        label: "In Progress".into(),
                        color: "tangerine".into(),
                    }],
                },
                width: 160.0,
            },
        ],
        rows: vec![DbRow {
            id: "row-1".into(),
            doc_id: Some("doc-1".into()),
            cells,
            order: 0,
            created_at: now,
            updated_at: now,
        }],
        views: vec![DbView {
            id: "view-1".into(),
            name: "Board".into(),
            kind: DbViewKind::Kanban,
            filters: vec![DbFilter {
                column_id: "col-check".into(),
                method: FilterMethod::Is,
                value: Some(FilterValue::Bool(true)),
            }],
            sorts: vec![DbSort {
                column_id: "col-title".into(),
                direction: SortDirection::Asc,
            }],
            group_by: Some(DbGroupBy {
                column_id: "col-stage".into(),
                direction: SortDirection::Asc,
                hide_empty: false,
            }),
            hidden_column_ids: vec![],
            column_widths,
            date_column_id: Some("col-date".into()),
            cover_column_id: None,
        }],
        active_view_id: "view-1".into(),
        created_at: now,
        updated_at: now,
    }
}

fn sample_collection() -> Collection {
    let now = fixed_time();
    Collection {
        id: "col-1".into(),
        workspace_id: "ws-1".into(),
        name: "Recent Notes".into(),
        icon: Some("folder".into()),
        allow_list: vec!["doc-1".into()],
        rules: vec![CollectionRule {
            field: RuleField::UpdatedAt,
            method: FilterMethod::Last7Days,
            value: None,
        }],
        match_all: true,
        group_by: Some(GroupByParams {
            field: RuleField::PrimaryMode,
            direction: SortDirection::Asc,
        }),
        order_by: Some(OrderByParams {
            field: RuleField::UpdatedAt,
            direction: SortDirection::Desc,
        }),
        created_at: now,
        updated_at: now,
    }
}

#[test]
fn workspace_and_settings_roundtrip() {
    let themes = [
        (Theme::LightDesk, "lightDesk"),
        (Theme::DarkChalkboard, "darkChalkboard"),
        (Theme::Forest, "forest"),
        (Theme::Zine, "zine"),
    ];
    for (theme, wire) in themes {
        assert_eq!(assert_roundtrip(&theme), json!(wire));
    }

    let stocks = [
        (PaperStock::Paper, "paper"),
        (PaperStock::Card, "card"),
        (PaperStock::Slip, "slip"),
        (PaperStock::IndexCard, "index-card"),
        (PaperStock::Graph, "graph"),
        (PaperStock::DotGrid, "dot-grid"),
        (PaperStock::Check, "check"),
        (PaperStock::Ledger, "ledger"),
        (PaperStock::Pad, "pad"),
        (PaperStock::Kraft, "kraft"),
        (PaperStock::Napkin, "napkin"),
        (PaperStock::StickyYellow, "sticky-yellow"),
        (PaperStock::StickyGreen, "sticky-green"),
        (PaperStock::StickyOrange, "sticky-orange"),
        (PaperStock::StickyPink, "sticky-pink"),
        (PaperStock::StickyBlue, "sticky-blue"),
        (PaperStock::Photo, "photo"),
        (PaperStock::Parchment, "parchment"),
        (PaperStock::Receipt, "receipt"),
    ];
    for (stock, wire) in stocks {
        assert_eq!(assert_roundtrip(&stock), json!(wire));
    }

    for density in [Density::Comfortable, Density::Compact, Density::Calm] {
        assert_roundtrip(&density);
    }
    for rm in [
        ReducedMotion::System,
        ReducedMotion::Reduce,
        ReducedMotion::Full,
    ] {
        assert_roundtrip(&rm);
    }
    for font in [
        FontFamily::Hand,
        FontFamily::Script,
        FontFamily::Type,
        FontFamily::Mono,
        FontFamily::Sans,
        FontFamily::Serif,
    ] {
        assert_roundtrip(&font);
    }
    for mode in [
        DefaultDocMode::Page,
        DefaultDocMode::Edgeless,
        DefaultDocMode::Ask,
    ] {
        assert_roundtrip(&mode);
    }
    for bg in [
        EdgelessBackground::DotGrid,
        EdgelessBackground::Graph,
        EdgelessBackground::Blank,
        EdgelessBackground::Desk,
    ] {
        assert_roundtrip(&bg);
    }

    assert_roundtrip(&WorkspaceSettings::default());
    let ws_val = assert_roundtrip(&sample_workspace());
    assert_camel_case_keys(&ws_val, "workspace");
}

#[test]
fn doc_custom_properties_comments_snapshots_and_blobs_roundtrip() {
    for mode in [DocMode::Page, DocMode::Edgeless] {
        assert_roundtrip(&mode);
    }
    for pt in [
        CustomPropertyType::Text,
        CustomPropertyType::Number,
        CustomPropertyType::Checkbox,
        CustomPropertyType::Date,
        CustomPropertyType::Tags,
    ] {
        assert_roundtrip(&pt);
    }
    for pv in [
        CustomPropertyValue::Text("alpha".into()),
        CustomPropertyValue::Number(42.25),
        CustomPropertyValue::Checkbox(false),
        CustomPropertyValue::Date("2026-12-30".into()),
        CustomPropertyValue::Tags(vec!["a".into(), "b".into()]),
    ] {
        let v = assert_roundtrip(&pv);
        assert_camel_case_keys(&v, "customPropertyValue");
    }

    let doc = sample_doc();
    let doc_val = assert_roundtrip(&doc);
    assert_camel_case_keys(&doc_val, "doc");

    let summary_val = assert_roundtrip(&sample_doc_summary());
    assert_camel_case_keys(&summary_val, "docSummary");

    let snap = DocSnapshot {
        meta: DocSnapshotMeta {
            id: "snap-1".into(),
            doc_id: doc.id.clone(),
            workspace_id: doc.workspace_id.clone(),
            label: Some("Before refactor".into()),
            revision: doc.revision,
            created_at: fixed_time(),
        },
        doc,
    };
    let snap_val = assert_roundtrip(&snap);
    assert_camel_case_keys(&snap_val, "docSnapshot");

    let blob_data = BlobData {
        meta: BlobMeta {
            hash: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into(),
            workspace_id: "ws-1".into(),
            filename: "sketch.png".into(),
            mime: "image/png".into(),
            size_bytes: 1024,
            created_at: fixed_time(),
        },
        data_base64: "iVBORw0KGgo=".into(),
    };
    let blob_val = assert_roundtrip(&blob_data);
    assert_camel_case_keys(&blob_val, "blobData");
}

#[test]
fn all_19_block_kinds_and_rich_text_marks_roundtrip() {
    let plain = RichTextSpan::plain("plain");
    let plain_val = assert_roundtrip(&plain);
    assert_eq!(plain_val, json!({ "text": "plain", "marks": {} }));

    let rich_val = assert_roundtrip(&sample_rich_span_full());
    assert_camel_case_keys(&rich_val, "richTextSpan");

    for align in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
        assert_roundtrip(&align);
    }
    for preview in [
        CodePreviewMode::Code,
        CodePreviewMode::Preview,
        CodePreviewMode::Split,
    ] {
        assert_roundtrip(&preview);
    }
    for style in [
        EmbedDocStyle::Card,
        EmbedDocStyle::SyncedBlock,
        EmbedDocStyle::Link,
    ] {
        assert_roundtrip(&style);
    }
    for provider in [
        WebEmbedProvider::Generic,
        WebEmbedProvider::Youtube,
        WebEmbedProvider::Vimeo,
        WebEmbedProvider::Figma,
        WebEmbedProvider::Github,
        WebEmbedProvider::Loom,
        WebEmbedProvider::Excalidraw,
        WebEmbedProvider::Pdf,
    ] {
        assert_roundtrip(&provider);
    }

    let kinds = vec![
        BlockKind::Paragraph,
        BlockKind::Heading {
            level: 3,
            collapsed: true,
        },
        BlockKind::BulletedList { collapsed: false },
        BlockKind::NumberedList { collapsed: true },
        BlockKind::TodoList {
            checked: true,
            collapsed: false,
        },
        BlockKind::Quote,
        BlockKind::Callout {
            icon: "lightbulb".into(),
            tone: "warm".into(),
        },
        BlockKind::Code {
            language: "mermaid".into(),
            caption: "System Flow".into(),
            line_numbers: true,
            wrap: true,
            preview_mode: CodePreviewMode::Split,
        },
        BlockKind::Latex {
            equation: "\\int_0^1 x^2 dx = \\frac{1}{3}".into(),
        },
        BlockKind::Divider,
        BlockKind::Image {
            blob_hash: "abc123".into(),
            caption: "Desk photo".into(),
            width: Some(640.0),
            height: Some(480.0),
            rotation: 90.0,
        },
        BlockKind::Attachment {
            blob_hash: "def456".into(),
            filename: "paper.pdf".into(),
            mime: "application/pdf".into(),
            size_bytes: 204_800,
        },
        BlockKind::Bookmark {
            url: "https://example.org".into(),
            title: "Example".into(),
            description: "Reference link".into(),
            icon_url: Some("https://example.org/favicon.ico".into()),
        },
        BlockKind::SimpleTable {
            headers: true,
            rows: vec![
                vec![
                    vec![RichTextSpan::plain("Key")],
                    vec![RichTextSpan::plain("Value")],
                ],
                vec![vec![RichTextSpan::plain("A")], vec![sample_rich_span_full()]],
            ],
            alignments: vec![TextAlign::Left, TextAlign::Right],
        },
        BlockKind::Database {
            database_id: "db-1".into(),
        },
        BlockKind::EmbedDoc {
            target_doc_id: "doc-2".into(),
            style: EmbedDocStyle::SyncedBlock,
        },
        BlockKind::SurfaceRef {
            target_element_id: "frame-1".into(),
            caption: "Slide 1".into(),
        },
        BlockKind::EmbedWeb {
            url: "https://github.com/example/repo".into(),
            provider: WebEmbedProvider::Github,
            title: "Repo".into(),
        },
        BlockKind::NoteContainer {
            title: Some("Canvas Note".into()),
            paper_stock: Some(PaperStock::Parchment),
            show_in_page: true,
        },
    ];
    assert_eq!(kinds.len(), 19);

    let now = fixed_time();
    for (idx, kind) in kinds.into_iter().enumerate() {
        let block = Block {
            id: format!("blk-{idx}"),
            parent_id: None,
            kind,
            content: vec![RichTextSpan::plain("sample")],
            children: vec![],
            created_at: now,
            updated_at: now,
        };
        let val = assert_roundtrip(&block);
        assert_camel_case_keys(&val, &format!("block[{idx}]"));
    }
}

#[test]
fn all_11_canvas_element_kinds_and_geometry_roundtrip() {
    let rect = XYWH::new(10.0, 20.0, 100.0, 50.0);
    assert_eq!(rect.right(), 110.0);
    assert_eq!(rect.bottom(), 70.0);
    assert_eq!(rect.center(), [60.0, 45.0]);
    assert!(rect.contains_point(60.0, 45.0));
    assert!(!rect.contains_point(0.0, 0.0));
    assert!(rect.intersects(&XYWH::new(100.0, 60.0, 20.0, 20.0)));
    assert!(!rect.intersects(&XYWH::new(200.0, 200.0, 20.0, 20.0)));

    assert_roundtrip(&Viewport::default());
    for c in [
        StickyColor::Yellow,
        StickyColor::Green,
        StickyColor::Orange,
        StickyColor::Pink,
        StickyColor::Blue,
    ] {
        assert_roundtrip(&c);
    }
    for st in [
        ShapeType::Rect,
        ShapeType::RoundedRect,
        ShapeType::Ellipse,
        ShapeType::Diamond,
        ShapeType::Triangle,
    ] {
        assert_roundtrip(&st);
    }
    for ss in [ShapeStyle::Scribbled, ShapeStyle::General] {
        assert_roundtrip(&ss);
    }
    for cm in [
        ConnectorMode::Straight,
        ConnectorMode::Orthogonal,
        ConnectorMode::Curve,
    ] {
        assert_roundtrip(&cm);
    }
    for ps in [
        PointStyle::None,
        PointStyle::Arrow,
        PointStyle::Triangle,
        PointStyle::Circle,
        PointStyle::Diamond,
    ] {
        assert_roundtrip(&ps);
    }
    for pk in [PenKind::Felt, PenKind::Graphite, PenKind::Marker] {
        assert_roundtrip(&pk);
    }
    for ml in [
        MindmapLayout::Right,
        MindmapLayout::Left,
        MindmapLayout::Balanced,
    ] {
        assert_roundtrip(&ml);
    }
    for ms in [
        MindmapStyle::One,
        MindmapStyle::Two,
        MindmapStyle::Three,
        MindmapStyle::Four,
    ] {
        assert_roundtrip(&ms);
    }
    for fp in [
        FramePreset::Custom,
        FramePreset::Presentation16x9,
        FramePreset::Presentation4x3,
        FramePreset::A4Portrait,
        FramePreset::A4Landscape,
        FramePreset::Letter,
        FramePreset::Square,
    ] {
        assert_roundtrip(&fp);
    }
    for al in [
        CanvasAlignment::Left,
        CanvasAlignment::CenterH,
        CanvasAlignment::Right,
        CanvasAlignment::Top,
        CanvasAlignment::CenterV,
        CanvasAlignment::Bottom,
        CanvasAlignment::DistributeH,
        CanvasAlignment::DistributeV,
    ] {
        assert_roundtrip(&al);
    }
    for zo in [
        ZOrderAction::BringToFront,
        ZOrderAction::BringForward,
        ZOrderAction::SendBackward,
        ZOrderAction::SendToBack,
    ] {
        assert_roundtrip(&zo);
    }

    let kinds = vec![
        ElementKind::NoteCard {
            block_id: "blk-note".into(),
            stock: PaperStock::Pad,
            show_in_page: true,
            collapsed: false,
        },
        ElementKind::StickyNote {
            text: "Idea".into(),
            color: StickyColor::Pink,
            tilted: true,
        },
        ElementKind::EdgelessText {
            spans: vec![sample_rich_span_full()],
            font_size: 20.0,
            font_family: FontFamily::Script,
            color: "#2a2420".into(),
            align: TextAlign::Center,
        },
        ElementKind::Shape {
            shape_type: ShapeType::Diamond,
            style: ShapeStyle::Scribbled,
            fill: Some("#f7e38a".into()),
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: true,
            text: "Decision".into(),
            font_size: 16.0,
            radius: 8.0,
        },
        ElementKind::Connector {
            mode: ConnectorMode::Curve,
            source: ConnectorEndpoint::Element {
                element_id: "el-a".into(),
                anchor: [1.0, 0.5],
            },
            target: ConnectorEndpoint::Point { x: 420.0, y: 120.0 },
            front_style: PointStyle::Circle,
            rear_style: PointStyle::Arrow,
            stroke: "#2c4f9e".into(),
            stroke_width: 2.0,
            dashed: false,
            label: Some("flows to".into()),
            waypoints: vec![[200.0, 100.0], [300.0, 120.0]],
        },
        ElementKind::Brush {
            points: vec![[0.0, 0.0, 0.5], [12.5, 18.0, 0.8]],
            color: "#2a2420".into(),
            stroke_width: 3.0,
            pen_kind: PenKind::Graphite,
        },
        ElementKind::Highlighter {
            points: vec![[5.0, 5.0, 1.0], [100.0, 5.0, 1.0]],
            color: "#f8dc4c".into(),
            stroke_width: 14.0,
        },
        ElementKind::Mindmap {
            layout: MindmapLayout::Balanced,
            style: MindmapStyle::Three,
            root: Box::new(MindmapNode {
                id: "mm-root".into(),
                text: "Central Theme".into(),
                collapsed: false,
                color: Some("#df6b3c".into()),
                children: vec![MindmapNode {
                    id: "mm-1".into(),
                    text: "Branch A".into(),
                    collapsed: true,
                    color: None,
                    children: vec![],
                }],
            }),
        },
        ElementKind::Frame {
            title: "Slide 1".into(),
            background: Some("#f8f5ee".into()),
            preset: FramePreset::Presentation16x9,
            order: 1,
        },
        ElementKind::Group {
            title: "Header Cluster".into(),
            child_ids: vec!["el-1".into(), "el-2".into()],
        },
        ElementKind::MediaEmbed {
            block_id: "blk-img".into(),
        },
    ];
    assert_eq!(kinds.len(), 11);

    let now = fixed_time();
    for (idx, kind) in kinds.into_iter().enumerate() {
        let el = EdgelessElement {
            id: format!("el-{idx}"),
            xywh: XYWH::new(0.0, 0.0, 200.0, 120.0),
            rotate: 0.0,
            z_index: idx as i64,
            locked: false,
            opacity: 1.0,
            group_id: None,
            frame_id: None,
            kind,
            created_at: now,
            updated_at: now,
        };
        let val = assert_roundtrip(&el);
        assert_camel_case_keys(&val, &format!("element[{idx}]"));
    }
}

#[test]
fn all_database_types_views_formats_and_cells_roundtrip() {
    for fmt in [
        NumberFormat::Plain,
        NumberFormat::Percent,
        NumberFormat::Currency("USD".into()),
        NumberFormat::Currency("EUR".into()),
        NumberFormat::Currency("GBP".into()),
        NumberFormat::Currency("JPY".into()),
        NumberFormat::Currency("ILS".into()),
    ] {
        let v = assert_roundtrip(&fmt);
        assert_camel_case_keys(&v, "numberFormat");
    }
    assert_eq!(
        serde_json::to_value(NumberFormat::Currency("ILS".into())).unwrap(),
        json!({ "type": "currency", "code": "ILS" })
    );

    let opt = SelectOption {
        id: "o1".into(),
        label: "High".into(),
        color: "tomato".into(),
    };
    let col_types = vec![
        DbColumnType::Title,
        DbColumnType::Text,
        DbColumnType::Number {
            format: NumberFormat::Percent,
        },
        DbColumnType::Select {
            options: vec![opt.clone()],
        },
        DbColumnType::MultiSelect { options: vec![opt] },
        DbColumnType::Checkbox,
        DbColumnType::Date,
        DbColumnType::Progress,
        DbColumnType::Link,
        DbColumnType::CreatedTime,
        DbColumnType::UpdatedTime,
        DbColumnType::Image,
    ];
    assert_eq!(col_types.len(), 12);
    for ct in col_types {
        let v = assert_roundtrip(&ct);
        assert_camel_case_keys(&v, "dbColumnType");
    }

    let cell_values = vec![
        DbCellValue::Empty,
        DbCellValue::Text("hello".into()),
        DbCellValue::RichText(vec![sample_rich_span_full()]),
        DbCellValue::Number(12.75),
        DbCellValue::Select(Some("o1".into())),
        DbCellValue::MultiSelect(vec!["o1".into(), "o2".into()]),
        DbCellValue::Checkbox(true),
        DbCellValue::Date {
            start: "2026-12-30".into(),
            end: Some("2027-01-02".into()),
            include_time: true,
        },
        DbCellValue::Progress(75),
        DbCellValue::Link {
            url: "https://example.org".into(),
            title: Some("Example".into()),
        },
        DbCellValue::Timestamp(fixed_time()),
        DbCellValue::Image {
            blob_hash: "0123abcd".into(),
            alt: "Cover".into(),
        },
    ];
    assert_eq!(cell_values.len(), 12);
    for cv in cell_values {
        let v = assert_roundtrip(&cv);
        assert_camel_case_keys(&v, "dbCellValue");
    }

    for vk in [
        DbViewKind::Table,
        DbViewKind::Kanban,
        DbViewKind::Calendar,
        DbViewKind::Gallery,
        DbViewKind::List,
    ] {
        assert_roundtrip(&vk);
    }

    let db = sample_database();
    let db_val = assert_roundtrip(&db);
    assert_camel_case_keys(&db_val, "database");

    let queried = QueriedDatabaseView {
        database_id: db.id.clone(),
        view_id: db.active_view_id.clone(),
        groups: vec![DatabaseRowGroup {
            key: "opt-1".into(),
            label: "In Progress".into(),
            rows: db.rows,
        }],
        total_rows: 1,
    };
    let q_val = assert_roundtrip(&queried);
    assert_camel_case_keys(&q_val, "queriedDatabaseView");
}

#[test]
fn all_organize_filters_collections_graph_and_search_roundtrip() {
    let methods = [
        FilterMethod::After,
        FilterMethod::Before,
        FilterMethod::Between,
        FilterMethod::Last3Days,
        FilterMethod::Last7Days,
        FilterMethod::Last15Days,
        FilterMethod::Last30Days,
        FilterMethod::ThisWeek,
        FilterMethod::ThisMonth,
        FilterMethod::ThisQuarter,
        FilterMethod::ThisYear,
        FilterMethod::IncludeAll,
        FilterMethod::IncludeAnyOf,
        FilterMethod::NotIncludeAll,
        FilterMethod::NotIncludeAnyOf,
        FilterMethod::Is,
        FilterMethod::IsNot,
        FilterMethod::IsEmpty,
        FilterMethod::IsNotEmpty,
        FilterMethod::Eq,
        FilterMethod::Neq,
        FilterMethod::Gt,
        FilterMethod::Lt,
        FilterMethod::Gte,
        FilterMethod::Lte,
        FilterMethod::Contains,
        FilterMethod::NotContains,
        FilterMethod::StartsWith,
        FilterMethod::EndsWith,
    ];
    assert_eq!(methods.len(), 29);
    for m in methods {
        assert_roundtrip(&m);
    }

    for fv in [
        FilterValue::String("rust".into()),
        FilterValue::Strings(vec!["a".into(), "b".into()]),
        FilterValue::Number(10.0),
        FilterValue::Bool(true),
        FilterValue::Date("2026-12-30".into()),
        FilterValue::DateRange {
            start: "2026-12-01".into(),
            end: "2026-12-31".into(),
        },
    ] {
        let v = assert_roundtrip(&fv);
        assert_camel_case_keys(&v, "filterValue");
    }

    for rf in [
        RuleField::Title,
        RuleField::Tags,
        RuleField::PrimaryMode,
        RuleField::CreatedAt,
        RuleField::UpdatedAt,
        RuleField::Favorite,
        RuleField::FolderId,
        RuleField::IsJournal,
        RuleField::JournalDate,
        RuleField::HasBacklinks,
        RuleField::CustomProperty {
            property_id: "prop-1".into(),
        },
    ] {
        let v = assert_roundtrip(&rf);
        assert_camel_case_keys(&v, "ruleField");
    }

    let col_val = assert_roundtrip(&sample_collection());
    assert_camel_case_keys(&col_val, "collection");

    let eval_val = assert_roundtrip(&EvaluatedCollection {
        collection_id: "col-1".into(),
        groups: vec![DocGroup {
            key: "page".into(),
            label: "Page".into(),
            docs: vec![sample_doc_summary()],
        }],
        total_docs: 1,
    });
    assert_camel_case_keys(&eval_val, "evaluatedCollection");

    let now = fixed_time();
    assert_camel_case_keys(
        &assert_roundtrip(&Tag {
            id: "tag-1".into(),
            workspace_id: "ws-1".into(),
            name: "Architecture".into(),
            color: "teal".into(),
            created_at: now,
        }),
        "tag",
    );
    assert_camel_case_keys(
        &assert_roundtrip(&FolderNode {
            id: "fld-1".into(),
            workspace_id: "ws-1".into(),
            parent_id: None,
            name: "Projects".into(),
            icon: Some("folder".into()),
            order: 0,
            created_at: now,
            updated_at: now,
        }),
        "folderNode",
    );

    for target in [
        FavoriteTarget::Doc {
            doc_id: "doc-1".into(),
        },
        FavoriteTarget::Collection {
            collection_id: "col-1".into(),
        },
        FavoriteTarget::Folder {
            folder_id: "fld-1".into(),
        },
        FavoriteTarget::Tag {
            tag_id: "tag-1".into(),
        },
    ] {
        let fav = FavoriteItem {
            id: "fav-1".into(),
            workspace_id: "ws-1".into(),
            target,
            order: 0,
            created_at: now,
        };
        assert_camel_case_keys(&assert_roundtrip(&fav), "favoriteItem");
    }

    let graph = LinkGraph {
        nodes: vec![LinkGraphNode {
            doc_id: "doc-1".into(),
            title: "Architecture Desk".into(),
            icon: None,
            primary_mode: DocMode::Page,
            tags: vec!["tag-1".into()],
            is_journal: false,
            in_degree: 1,
            out_degree: 2,
        }],
        edges: vec![
            LinkGraphEdge {
                source_doc_id: "doc-1".into(),
                target_doc_id: "doc-2".into(),
                block_id: Some("blk-1".into()),
                kind: LinkEdgeKind::DocRef,
            },
            LinkGraphEdge {
                source_doc_id: "doc-2".into(),
                target_doc_id: "doc-1".into(),
                block_id: None,
                kind: LinkEdgeKind::EmbedDoc,
            },
        ],
    };
    assert_camel_case_keys(&assert_roundtrip(&graph), "linkGraph");

    let backlink = BacklinkItem {
        source_doc_id: "doc-2".into(),
        source_title: "Index".into(),
        source_icon: None,
        block_id: Some("blk-9".into()),
        snippet: "See Architecture Desk".into(),
        kind: LinkEdgeKind::DocRef,
    };
    assert_camel_case_keys(&assert_roundtrip(&backlink), "backlink");

    let sq = SearchQuery {
        query: "looseleaf".into(),
        tag_ids: vec!["tag-1".into()],
        mode: Some(DocMode::Page),
        include_trashed: false,
        limit: Some(25),
        offset: Some(0),
    };
    assert_camel_case_keys(&assert_roundtrip(&sq), "searchQuery");

    let hit = SearchHit {
        doc_id: "doc-1".into(),
        title: "Architecture Desk".into(),
        icon: None,
        primary_mode: DocMode::Page,
        block_id: Some("blk-1".into()),
        element_id: None,
        snippet: "Welcome <b>Euler</b> identity".into(),
        score: -1.42,
        updated_at: now,
    };
    assert_camel_case_keys(&assert_roundtrip(&hit), "searchHit");
}

#[test]
fn all_rpc_requests_and_responses_roundtrip() {
    let ws = sample_workspace();
    let doc = sample_doc();
    let db = sample_database();
    let col = sample_collection();
    let now = fixed_time();
    let elem = doc.elements.values().next().unwrap().clone();
    let blk = doc.blocks.values().next().unwrap().clone();
    let tag = Tag {
        id: "tag-1".into(),
        workspace_id: ws.id.clone(),
        name: "Rust".into(),
        color: "tomato".into(),
        created_at: now,
    };
    let folder = FolderNode {
        id: "fld-1".into(),
        workspace_id: ws.id.clone(),
        parent_id: None,
        name: "Docs".into(),
        icon: None,
        order: 0,
        created_at: now,
        updated_at: now,
    };
    let favorite = FavoriteItem {
        id: "fav-1".into(),
        workspace_id: ws.id.clone(),
        target: FavoriteTarget::Doc {
            doc_id: doc.id.clone(),
        },
        order: 0,
        created_at: now,
    };

    let requests: Vec<RpcRequest> = vec![
        RpcRequest::Ping,
        RpcRequest::ListWorkspaces,
        RpcRequest::CreateWorkspace {
            name: "Desk".into(),
            icon: Some("notebook".into()),
            description: Some("My notes".into()),
        },
        RpcRequest::GetWorkspace {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::UpdateWorkspaceMeta {
            workspace_id: ws.id.clone(),
            meta: Box::new(ws.meta.clone()),
        },
        RpcRequest::UpdateWorkspaceSettings {
            workspace_id: ws.id.clone(),
            settings: Box::new(ws.settings.clone()),
        },
        RpcRequest::DeleteWorkspace {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::UpsertCustomPropertyDef {
            workspace_id: ws.id.clone(),
            def: ws.custom_properties[0].clone(),
        },
        RpcRequest::DeleteCustomPropertyDef {
            workspace_id: ws.id.clone(),
            property_id: "prop-status".into(),
        },
        RpcRequest::ListDocs {
            workspace_id: ws.id.clone(),
            include_trashed: false,
            folder_id: Some("fld-1".into()),
            tag_id: None,
            templates_only: false,
            journals_only: false,
        },
        RpcRequest::CreateDoc {
            workspace_id: ws.id.clone(),
            title: Some("Untitled".into()),
            mode: Some(DocMode::Page),
            folder_id: None,
            template_id: None,
            tags: vec!["tag-1".into()],
            is_template: false,
        },
        RpcRequest::GetDoc {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::UpdateDocMeta {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            meta: Box::new(doc.meta.clone()),
        },
        RpcRequest::DuplicateDoc {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::TrashDoc {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::RestoreDoc {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::DeleteDocPermanently {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::EmptyTrash {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::GetOrCreateJournal {
            workspace_id: ws.id.clone(),
            date: "2026-12-30".into(),
        },
        RpcRequest::ListJournalsByMonth {
            workspace_id: ws.id.clone(),
            year: 2026,
            month: 12,
        },
        RpcRequest::SaveDocAsTemplate {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            title: Some("Meeting Notes Template".into()),
        },
        RpcRequest::InsertBlock {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            parent_id: None,
            after_block_id: Some("blk-1".into()),
            kind: Box::new(BlockKind::Paragraph),
            content: vec![RichTextSpan::plain("Body")],
        },
        RpcRequest::UpdateBlock {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            block_id: "blk-1".into(),
            kind: Some(Box::new(BlockKind::Quote)),
            content: Some(vec![RichTextSpan::plain("Quoted")]),
        },
        RpcRequest::MoveBlock {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            block_id: "blk-1".into(),
            new_parent_id: None,
            index: 0,
        },
        RpcRequest::DeleteBlock {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            block_id: "blk-1".into(),
        },
        RpcRequest::ReplaceDocBlocks {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            root_block_ids: doc.root_block_ids.clone(),
            blocks: doc.blocks.clone(),
        },
        RpcRequest::UpsertElement {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            element: Box::new(elem.clone()),
        },
        RpcRequest::BatchUpsertElements {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            elements: vec![elem.clone()],
        },
        RpcRequest::DeleteElements {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            element_ids: vec![elem.id.clone()],
        },
        RpcRequest::UpdateViewport {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            viewport: doc.viewport,
        },
        RpcRequest::AlignElements {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            element_ids: vec!["el-1".into(), "el-2".into()],
            alignment: CanvasAlignment::CenterH,
        },
        RpcRequest::ReorderElements {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            element_ids: vec!["el-1".into()],
            action: ZOrderAction::BringToFront,
        },
        RpcRequest::GroupElements {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            element_ids: vec!["el-1".into(), "el-2".into()],
            title: Some("Cluster".into()),
        },
        RpcRequest::UngroupElement {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            group_id: "grp-1".into(),
        },
        RpcRequest::AutoLayoutMindmap {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            element_id: "mm-1".into(),
        },
        RpcRequest::RouteConnector {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            element_id: "conn-1".into(),
        },
        RpcRequest::ExportCanvasSvg {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            frame_id: Some("frame-1".into()),
        },
        RpcRequest::Undo {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::Redo {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::CreateSnapshot {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            label: Some("v1".into()),
        },
        RpcRequest::ListSnapshots {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::GetSnapshot {
            workspace_id: ws.id.clone(),
            snapshot_id: "snap-1".into(),
        },
        RpcRequest::RestoreSnapshot {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            snapshot_id: "snap-1".into(),
        },
        RpcRequest::AddComment {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            block_id: Some("blk-1".into()),
            anchor_quote: Some("Welcome".into()),
            author: "You".into(),
            body: "Looks sharp".into(),
        },
        RpcRequest::ReplyComment {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            comment_id: "cmt-1".into(),
            author: "You".into(),
            body: "Agreed".into(),
        },
        RpcRequest::ResolveComment {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            comment_id: "cmt-1".into(),
            resolved: true,
        },
        RpcRequest::DeleteComment {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            comment_id: "cmt-1".into(),
        },
        RpcRequest::CreateDatabase {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            title: "Tasks".into(),
        },
        RpcRequest::GetDatabase {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
        },
        RpcRequest::UpdateDatabase {
            workspace_id: ws.id.clone(),
            database: Box::new(db.clone()),
        },
        RpcRequest::DeleteDatabase {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
        },
        RpcRequest::AddDatabaseColumn {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            column: db.columns[0].clone(),
        },
        RpcRequest::UpdateDatabaseColumn {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            column: db.columns[0].clone(),
        },
        RpcRequest::DeleteDatabaseColumn {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            column_id: "col-title".into(),
        },
        RpcRequest::AddDatabaseRow {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            cells: db.rows[0].cells.clone(),
            create_doc: true,
        },
        RpcRequest::UpdateDatabaseCell {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            row_id: "row-1".into(),
            column_id: "col-title".into(),
            value: DbCellValue::Text("Updated".into()),
        },
        RpcRequest::ReorderDatabaseRow {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            row_id: "row-1".into(),
            new_order: 2,
        },
        RpcRequest::DeleteDatabaseRow {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            row_id: "row-1".into(),
        },
        RpcRequest::UpsertDatabaseView {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            view: Box::new(db.views[0].clone()),
        },
        RpcRequest::DeleteDatabaseView {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            view_id: "view-1".into(),
        },
        RpcRequest::QueryDatabaseView {
            workspace_id: ws.id.clone(),
            database_id: db.id.clone(),
            view_id: "view-1".into(),
        },
        RpcRequest::ListCollections {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::UpsertCollection {
            workspace_id: ws.id.clone(),
            collection: Box::new(col.clone()),
        },
        RpcRequest::DeleteCollection {
            workspace_id: ws.id.clone(),
            collection_id: col.id.clone(),
        },
        RpcRequest::EvaluateCollection {
            workspace_id: ws.id.clone(),
            collection_id: col.id.clone(),
        },
        RpcRequest::ListTags {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::UpsertTag {
            workspace_id: ws.id.clone(),
            tag: tag.clone(),
        },
        RpcRequest::DeleteTag {
            workspace_id: ws.id.clone(),
            tag_id: tag.id.clone(),
        },
        RpcRequest::ListFolders {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::UpsertFolder {
            workspace_id: ws.id.clone(),
            folder: folder.clone(),
        },
        RpcRequest::DeleteFolder {
            workspace_id: ws.id.clone(),
            folder_id: folder.id.clone(),
        },
        RpcRequest::ListFavorites {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::UpsertFavorite {
            workspace_id: ws.id.clone(),
            item: favorite.clone(),
        },
        RpcRequest::DeleteFavorite {
            workspace_id: ws.id.clone(),
            favorite_id: favorite.id.clone(),
        },
        RpcRequest::Search {
            workspace_id: ws.id.clone(),
            query: SearchQuery {
                query: "euler".into(),
                ..SearchQuery::default()
            },
        },
        RpcRequest::GetBacklinks {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
        },
        RpcRequest::GetLinkGraph {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::ListBlobs {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::DeleteBlob {
            workspace_id: ws.id.clone(),
            hash: "abc123".into(),
        },
        RpcRequest::ExportDoc {
            workspace_id: ws.id.clone(),
            doc_id: doc.id.clone(),
            format: ExportFormat::Markdown,
        },
        RpcRequest::ImportDoc {
            workspace_id: ws.id.clone(),
            format: ImportFormat::Markdown,
            filename: "notes.md".into(),
            content: "# Hello".into(),
            folder_id: None,
        },
        RpcRequest::ExportWorkspaceZip {
            workspace_id: ws.id.clone(),
        },
        RpcRequest::ImportWorkspaceZip {
            archive_base64: "UEsDBAo=".into(),
            workspace_name: Some("Restored".into()),
        },
    ];

    // Confirm unit op omits params
    assert_eq!(
        serde_json::to_value(&requests[0]).unwrap(),
        json!({ "op": "ping" })
    );
    assert_eq!(
        serde_json::to_value(&requests[1]).unwrap(),
        json!({ "op": "listWorkspaces" })
    );

    for (idx, req) in requests.iter().enumerate() {
        let val = assert_roundtrip(req);
        assert_camel_case_keys(&val, &format!("rpcRequest[{idx}]"));
    }

    for fmt in [
        ExportFormat::Markdown,
        ExportFormat::Html,
        ExportFormat::Json,
        ExportFormat::Svg,
    ] {
        assert_roundtrip(&fmt);
    }
    for fmt in [ImportFormat::Markdown, ImportFormat::Html, ImportFormat::Json] {
        assert_roundtrip(&fmt);
    }

    let snap_meta = DocSnapshotMeta {
        id: "snap-1".into(),
        doc_id: doc.id.clone(),
        workspace_id: ws.id.clone(),
        label: None,
        revision: 7,
        created_at: now,
    };

    let responses: Vec<RpcResponse> = vec![
        RpcResponse::ok(RpcData::Ack),
        RpcResponse::ok(RpcData::Health(HealthInfo {
            version: "0.1.0".into(),
            engine: "looseleaf-affine".into(),
            local_only: true,
        })),
        RpcResponse::ok(RpcData::Workspace(Box::new(ws.clone()))),
        RpcResponse::ok(RpcData::Workspaces(vec![ws.clone()])),
        RpcResponse::ok(RpcData::Doc(Box::new(doc.clone()))),
        RpcResponse::ok(RpcData::Docs(vec![sample_doc_summary()])),
        RpcResponse::ok(RpcData::Block(Box::new(blk))),
        RpcResponse::ok(RpcData::Element(Box::new(elem.clone()))),
        RpcResponse::ok(RpcData::Elements(vec![elem])),
        RpcResponse::ok(RpcData::Viewport(doc.viewport)),
        RpcResponse::ok(RpcData::UndoRedo(Box::new(UndoRedoResult {
            doc: doc.clone(),
            applied: true,
            can_undo: true,
            can_redo: false,
        }))),
        RpcResponse::ok(RpcData::SnapshotMeta(snap_meta.clone())),
        RpcResponse::ok(RpcData::SnapshotMetas(vec![snap_meta.clone()])),
        RpcResponse::ok(RpcData::Snapshot(Box::new(DocSnapshot {
            meta: snap_meta,
            doc: doc.clone(),
        }))),
        RpcResponse::ok(RpcData::Comment(doc.comments[0].clone())),
        RpcResponse::ok(RpcData::Database(Box::new(db.clone()))),
        RpcResponse::ok(RpcData::QueriedDatabaseView(QueriedDatabaseView {
            database_id: db.id.clone(),
            view_id: db.active_view_id.clone(),
            groups: vec![],
            total_rows: 0,
        })),
        RpcResponse::ok(RpcData::Collection(Box::new(col.clone()))),
        RpcResponse::ok(RpcData::Collections(vec![col.clone()])),
        RpcResponse::ok(RpcData::EvaluatedCollection(EvaluatedCollection {
            collection_id: col.id.clone(),
            groups: vec![],
            total_docs: 0,
        })),
        RpcResponse::ok(RpcData::Tag(tag.clone())),
        RpcResponse::ok(RpcData::Tags(vec![tag])),
        RpcResponse::ok(RpcData::Folder(folder.clone())),
        RpcResponse::ok(RpcData::Folders(vec![folder])),
        RpcResponse::ok(RpcData::Favorite(favorite.clone())),
        RpcResponse::ok(RpcData::Favorites(vec![favorite])),
        RpcResponse::ok(RpcData::SearchHits(vec![])),
        RpcResponse::ok(RpcData::Backlinks(vec![])),
        RpcResponse::ok(RpcData::LinkGraph(LinkGraph::default())),
        RpcResponse::ok(RpcData::Blobs(vec![])),
        RpcResponse::ok(RpcData::ExportedFile(ExportedFile {
            filename: "doc.md".into(),
            mime: "text/markdown".into(),
            content_utf8: Some("# Title".into()),
            content_base64: None,
        })),
        RpcResponse::ok(RpcData::ImportedDoc(Box::new(ImportedDocResult {
            doc: doc.clone(),
            warnings: vec![],
        }))),
        RpcResponse::ok(RpcData::ExportedWorkspaceZip(ExportedWorkspaceZip {
            filename: "backup.la-archive.zip".into(),
            size_bytes: 512,
            archive_base64: "UEsDBAo=".into(),
        })),
        RpcResponse::ok(RpcData::ImportedWorkspace(Box::new(
            ImportedWorkspaceResult {
                workspace: ws,
                doc_count: 1,
                database_count: 1,
                blob_count: 0,
                warnings: vec![],
            },
        ))),
        RpcResponse::ok(RpcData::Count(3)),
        RpcResponse::err(ErrorCode::NotFound, "missing doc"),
        RpcResponse::err_with_details(
            ErrorCode::ValidationFailed,
            "invalid heading level",
            json!({ "field": "level", "max": 6 }),
        ),
        RpcResponse::from(ModelError::Conflict("revision mismatch".into())),
        RpcResponse::from(ModelError::NotFound("ws-99".into())),
        RpcResponse::from(ModelError::Validation("empty name".into())),
    ];

    for (idx, resp) in responses.iter().enumerate() {
        let val = assert_roundtrip(resp);
        assert_camel_case_keys(&val, &format!("rpcResponse[{idx}]"));
    }

    for code in [
        ErrorCode::InvalidRequest,
        ErrorCode::NotFound,
        ErrorCode::Conflict,
        ErrorCode::ValidationFailed,
        ErrorCode::StorageError,
        ErrorCode::IoError,
        ErrorCode::InternalError,
    ] {
        assert_roundtrip(&code);
    }

    // Verify new_id produces valid distinct UUID v4 strings
    let id_a = new_id();
    let id_b = new_id();
    assert_ne!(id_a, id_b);
    assert_eq!(id_a.len(), 36);
}

#[test]
fn ai_rpc_roundtrip_and_camel_case() {
    let now = fixed_time();
    let cfg = AiConfig {
        provider_kind: AiProviderKind::Auto,
        endpoint_url: "http://127.0.0.1:11434".into(),
        model_name: "gemma4:e4b".into(),
        embed_model_name: "embeddinggemma2".into(),
        temperature: 0.25,
        max_rag_chunks: 6,
        enable_link_graph_boost: true,
        enable_feedback_memory: true,
    };
    let provider = DetectedProvider {
        id: "ollama".into(),
        name: "Ollama".into(),
        kind: AiProviderKind::OpenaiCompat,
        endpoint_url: "http://127.0.0.1:11434".into(),
        available: true,
        models: vec!["gemma4:e4b".into()],
        latency_ms: Some(12),
    };
    let hw = HardwareProfile {
        os: "linux".into(),
        arch: "x86_64".into(),
        cpu_cores: 8,
        total_ram_gb: 32.0,
        recommended_tier: "pro".into(),
        recommended_llm: "Qwen3.5-35B-A3B".into(),
        recommended_embedder: "Qwen3-Embedding-4B".into(),
        recommended_reranker: "Qwen3-Reranker-4B".into(),
    };
    let hit = HybridHit {
        chunk_id: "doc-1:blk:b-1".into(),
        doc_id: "doc-1".into(),
        doc_title: "Architecture".into(),
        block_id: Some("b-1".into()),
        source_kind: "block".into(),
        snippet: "CRDT local merge".into(),
        fts_rank: Some(1),
        vec_score: Some(0.84),
        graph_boost: Some(0.08),
        rrf_score: 0.032,
        rerank_score: 0.91,
    };
    let fb = AiFeedbackEvent {
        id: "fb-1".into(),
        workspace_id: "ws-1".into(),
        interaction_id: "ix-1".into(),
        rating: FeedbackRating::Up,
        reason_tag: Some("accurate".into()),
        note: Some("Great citations".into()),
        prompt: "How does sync work?".into(),
        output_summary: "Explained Lamport CRDT ops [1].".into(),
        created_at: now,
    };

    let requests = vec![
        RpcRequest::GetAiStatus {
            workspace_id: "ws-1".into(),
        },
        RpcRequest::UpdateAiConfig {
            workspace_id: "ws-1".into(),
            config: Box::new(cfg.clone()),
        },
        RpcRequest::DiscoverLocalProviders {},
        RpcRequest::ReindexEmbeddings {
            workspace_id: "ws-1".into(),
        },
        RpcRequest::HybridRagQuery {
            workspace_id: "ws-1".into(),
            query: "CRDT merge".into(),
            scope_doc_id: Some("doc-1".into()),
            limit: Some(5),
        },
        RpcRequest::RunAgentAction {
            workspace_id: "ws-1".into(),
            doc_id: Some("doc-1".into()),
            prompt: "Convert outline to mindmap".into(),
            action_hint: Some(AgentActionHint::OutlineToMindmap),
            confirmed: Some(false),
        },
        RpcRequest::RunMarginReview {
            workspace_id: "ws-1".into(),
            doc_id: "doc-1".into(),
        },
        RpcRequest::VerifyDatabase {
            workspace_id: "ws-1".into(),
            database_id: "db-1".into(),
        },
        RpcRequest::SubmitAiFeedback {
            workspace_id: "ws-1".into(),
            interaction_id: "ix-1".into(),
            rating: FeedbackRating::Down,
            reason_tag: Some("missing_source".into()),
            note: None,
            prompt: "p".into(),
            output_summary: "o".into(),
        },
        RpcRequest::ListAiFeedback {
            workspace_id: "ws-1".into(),
            limit: Some(20),
        },
    ];

    for (idx, req) in requests.iter().enumerate() {
        let val = assert_roundtrip(req);
        assert_camel_case_keys(&val, &format!("aiRequest[{idx}]"));
    }

    // Verify exact wire form for discoverLocalProviders {}
    let disc: RpcRequest =
        serde_json::from_value(json!({ "op": "discoverLocalProviders", "params": {} }))
            .expect("deserialize discoverLocalProviders {}");
    assert_eq!(disc, RpcRequest::DiscoverLocalProviders {});

    let responses = vec![
        RpcResponse::ok(RpcData::AiStatus(Box::new(AiStatus {
            hardware_profile: hw,
            providers: vec![provider.clone()],
            active_config: cfg.clone(),
            indexed_chunks: 12,
            indexed_vectors: 12,
            feedback_count: 1,
            mcp_command: "la-mcp --data-dir ./.la-data".into(),
        }))),
        RpcResponse::ok(RpcData::AiConfig(Box::new(cfg))),
        RpcResponse::ok(RpcData::DetectedProviders(vec![provider])),
        RpcResponse::ok(RpcData::ReindexStats(ReindexStats {
            docs_indexed: 3,
            chunks_indexed: 18,
            vectors_stored: 18,
            dims: LOCAL_EMBED_DIMS,
        })),
        RpcResponse::ok(RpcData::RagAnswer(Box::new(RagAnswer {
            interaction_id: "ix-1".into(),
            answer_markdown: "Uses Lamport CRDT [1].".into(),
            citations: vec![RagCitation {
                index: 1,
                doc_id: "doc-1".into(),
                doc_title: "Architecture".into(),
                block_id: Some("b-1".into()),
                snippet: "CRDT local merge".into(),
                score: 0.91,
                source_kind: "block".into(),
            }],
            retrieval_hits: vec![hit],
            provider_used: "builtin".into(),
            model_used: "looseleaf-deterministic-v1".into(),
            latency_ms: 4,
            grounded: true,
        }))),
        RpcResponse::ok(RpcData::AgentExecutionResult(Box::new(
            AgentExecutionResult {
                interaction_id: "ix-2".into(),
                status: AgentExecutionStatus::NeedsConfirmation,
                summary: "Needs confirmation".into(),
                confirmation_reason: Some("Bulk delete requested".into()),
                planned_actions: vec!["Delete all blocks".into()],
                changes: vec![AgentChangeItem {
                    kind: "mindmap".into(),
                    target_id: "el-1".into(),
                    doc_id: Some("doc-1".into()),
                    label: "Created mindmap".into(),
                    detail: "5 nodes".into(),
                }],
                verification_warnings: vec![VerificationWarning {
                    id: "w-1".into(),
                    severity: VerificationSeverity::Warning,
                    target_id: "r-1".into(),
                    field: Some("Progress".into()),
                    message: "Out of bounds".into(),
                    suggested_fix: Some("Clamp to 0..100".into()),
                }],
                follow_up_chips: vec![FollowUpChip {
                    label: "Run margin review".into(),
                    prompt: "Review this doc".into(),
                    action_hint: AgentActionHint::MarginReview,
                }],
                undo_doc_ids: vec!["doc-1".into()],
                provider_used: "builtin".into(),
                latency_ms: 7,
            },
        ))),
        RpcResponse::ok(RpcData::MarginReviewResult(Box::new(MarginReviewResult {
            interaction_id: "ix-3".into(),
            comments_created: Vec::new(),
            warnings: Vec::new(),
            summary: "Clean".into(),
        }))),
        RpcResponse::ok(RpcData::DatabaseVerificationResult(
            DatabaseVerificationResult {
                checked_rows: 4,
                warnings: Vec::new(),
                summary: "OK".into(),
            },
        )),
        RpcResponse::ok(RpcData::AiFeedbackEvent(fb.clone())),
        RpcResponse::ok(RpcData::AiFeedbackList(vec![fb])),
    ];

    for (idx, resp) in responses.iter().enumerate() {
        let val = assert_roundtrip(resp);
        assert_camel_case_keys(&val, &format!("aiResponse[{idx}]"));
    }
}
