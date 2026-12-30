//! Rich starter Looseleaf workspace seeder (`"My Looseleaf Studio"`).
//!
//! Automatically invoked when opening an empty local database so users immediately land in a
//! tactile, interconnected dual-mode notebook showcasing Page mode, Edgeless whiteboards,
//! multi-view Databases, Journals, Templates, Smart Collections, Folders, Tags, and Backlinks.

use std::collections::{BTreeMap, HashMap};

use chrono::{Duration, Utc};
use la_model::{
    Block, BlockKind, CodePreviewMode, Collection, CollectionRule, CommentReply, ConnectorEndpoint,
    ConnectorMode, CustomPropertyDef, CustomPropertyType, CustomPropertyValue, DatabaseModel,
    DbCellValue, DbColumn, DbColumnType, DbGroupBy, DbRow, DbSort, DbView, DbViewKind, Doc,
    DocMeta, DocMode, EdgelessBackground, EdgelessElement, ElementKind, FavoriteItem,
    FavoriteTarget, FilterMethod, FilterValue, FolderNode, FramePreset, LocalComment,
    MindmapLayout, MindmapNode, MindmapStyle, NumberFormat, OrderByParams, PaperStock, PointStyle,
    RichTextSpan, RuleField, SelectOption, ShapeStyle, ShapeType, SortDirection, StickyColor, Tag,
    TextAlign, TextMarks, Viewport, Workspace, WorkspaceMeta, WorkspaceSettings, XYWH, new_id,
};
use la_storage::DocBundle;

use crate::error::EngineResult;
use crate::state::EngineInner;

fn make_block(
    id: impl Into<String>,
    parent_id: Option<String>,
    kind: BlockKind,
    content: Vec<RichTextSpan>,
    children: Vec<String>,
    now: chrono::DateTime<Utc>,
) -> Block {
    Block {
        id: id.into(),
        parent_id,
        kind,
        content,
        children,
        created_at: now,
        updated_at: now,
    }
}

fn push_root_block(
    doc: &mut Doc,
    kind: BlockKind,
    content: Vec<RichTextSpan>,
    now: chrono::DateTime<Utc>,
) -> String {
    let id = new_id();
    doc.root_block_ids.push(id.clone());
    doc.blocks.insert(
        id.clone(),
        make_block(id.clone(), None, kind, content, Vec::new(), now),
    );
    id
}

fn make_element(
    id: impl Into<String>,
    xywh: XYWH,
    z_index: i64,
    frame_id: Option<String>,
    kind: ElementKind,
    now: chrono::DateTime<Utc>,
) -> EdgelessElement {
    EdgelessElement {
        id: id.into(),
        xywh,
        rotate: 0.0,
        z_index,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id,
        kind,
        created_at: now,
        updated_at: now,
    }
}

fn mm_node(text: &str, color: Option<&str>, children: Vec<MindmapNode>) -> MindmapNode {
    MindmapNode {
        id: new_id(),
        text: text.to_owned(),
        collapsed: false,
        color: color.map(str::to_owned),
        children,
    }
}

/// Seed the `"My Looseleaf Studio"` starter workspace into an empty database and index it in FTS5.
pub(crate) fn seed_starter_workspace(inner: &mut EngineInner) -> EngineResult<Workspace> {
    let now = Utc::now();
    let today = now.date_naive();
    let today_iso = today.format("%Y-%m-%d").to_string();

    let ws_id = new_id();
    let welcome_doc_id = new_id();
    let arch_doc_id = new_id();
    let roadmap_doc_id = new_id();
    let journal_doc_id = new_id();
    let cornell_tpl_id = new_id();
    let sprint_tpl_id = new_id();

    let slide1_frame_id = new_id();
    let slide2_frame_id = new_id();

    // -------------------------------------------------------------------------
    // 1. Workspace & Custom Properties
    // -------------------------------------------------------------------------
    let workspace = Workspace {
        id: ws_id.clone(),
        meta: WorkspaceMeta {
            name: "My Looseleaf Studio".to_owned(),
            icon: Some("book".to_owned()),
            description: "Local-first notebook, infinite edgeless desk, and relational studio."
                .to_owned(),
            avatar_blob_hash: None,
        },
        settings: WorkspaceSettings {
            edgeless_background: EdgelessBackground::DotGrid,
            ..WorkspaceSettings::default()
        },
        custom_properties: vec![
            CustomPropertyDef {
                id: "prop-stage".to_owned(),
                name: "Stage".to_owned(),
                property_type: CustomPropertyType::Text,
                icon: Some("compass".to_owned()),
                order: 0,
            },
            CustomPropertyDef {
                id: "prop-reviewed".to_owned(),
                name: "Reviewed".to_owned(),
                property_type: CustomPropertyType::Checkbox,
                icon: Some("check".to_owned()),
                order: 1,
            },
        ],
        created_at: now,
        updated_at: now,
    };
    inner.storage.upsert_workspace(&workspace)?;

    // -------------------------------------------------------------------------
    // 2. Tags ("design", "architecture", "tasks", "journal", "guide")
    // -------------------------------------------------------------------------
    let seeded_tags = [
        ("design", "#df6b3c"),
        ("architecture", "#2c4f9e"),
        ("tasks", "#3b7a4b"),
        ("journal", "#8f6fd6"),
        ("guide", "#c58b2b"),
    ];
    for (name, color) in seeded_tags {
        inner.storage.upsert_tag(&Tag {
            id: name.to_owned(),
            workspace_id: ws_id.clone(),
            name: name.to_owned(),
            color: color.to_owned(),
            created_at: now,
        })?;
    }

    // -------------------------------------------------------------------------
    // 3. Nested Folders ("Projects" -> "Specs", and "Study Notes")
    // -------------------------------------------------------------------------
    let projects_folder_id = new_id();
    let specs_subfolder_id = new_id();
    let study_folder_id = new_id();

    for folder in [
        FolderNode {
            id: projects_folder_id.clone(),
            workspace_id: ws_id.clone(),
            parent_id: None,
            name: "Projects".to_owned(),
            icon: Some("folder".to_owned()),
            order: 0,
            created_at: now,
            updated_at: now,
        },
        FolderNode {
            id: specs_subfolder_id.clone(),
            workspace_id: ws_id.clone(),
            parent_id: Some(projects_folder_id.clone()),
            name: "Architecture Specs".to_owned(),
            icon: Some("compass".to_owned()),
            order: 0,
            created_at: now,
            updated_at: now,
        },
        FolderNode {
            id: study_folder_id.clone(),
            workspace_id: ws_id.clone(),
            parent_id: None,
            name: "Study Notes".to_owned(),
            icon: Some("book".to_owned()),
            order: 1,
            created_at: now,
            updated_at: now,
        },
    ] {
        inner.storage.upsert_folder(&folder)?;
    }

    // -------------------------------------------------------------------------
    // 4. Doc 1: "Welcome to Looseleaf AFFiNE" (Page Mode)
    // -------------------------------------------------------------------------
    let mut welcome_props = BTreeMap::new();
    welcome_props.insert(
        "prop-stage".to_owned(),
        CustomPropertyValue::Text("Evergreen".to_owned()),
    );
    welcome_props.insert(
        "prop-reviewed".to_owned(),
        CustomPropertyValue::Checkbox(true),
    );

    let mut welcome_doc = Doc {
        id: welcome_doc_id.clone(),
        workspace_id: ws_id.clone(),
        meta: DocMeta {
            title: "Welcome to Looseleaf AFFiNE".to_owned(),
            icon: Some("book".to_owned()),
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Paper),
            full_width: Some(false),
            tags: vec!["design".to_owned(), "guide".to_owned()],
            folder_id: Some(projects_folder_id.clone()),
            favorite: true,
            is_template: false,
            is_journal: false,
            journal_date: None,
            trashed: false,
            trashed_at: None,
            properties: welcome_props,
            created_at: now,
            updated_at: now,
        },
        root_block_ids: Vec::new(),
        blocks: BTreeMap::new(),
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    };

    push_root_block(
        &mut welcome_doc,
        BlockKind::Heading {
            level: 1,
            collapsed: false,
        },
        vec![RichTextSpan::plain("Welcome to Looseleaf AFFiNE")],
        now,
    );

    let intro_block_id = push_root_block(
        &mut welcome_doc,
        BlockKind::Callout {
            icon: "sparkles".to_owned(),
            tone: "info".to_owned(),
        },
        vec![
            RichTextSpan {
                text: "100% local-first workspace: ".to_owned(),
                marks: TextMarks {
                    bold: true,
                    ..TextMarks::default()
                },
            },
            RichTextSpan::plain(
                "Every document, whiteboard sketch, database row, and SHA-256 attachment lives right on your disk in SQLite with instant FTS5 search.",
            ),
        ],
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::Heading {
            level: 2,
            collapsed: false,
        },
        vec![RichTextSpan::plain("Explore Your Starter Studio")],
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::Paragraph,
        vec![
            RichTextSpan::plain("Jump straight into the interactive "),
            RichTextSpan::plain("[[Architecture Whiteboard]]"),
            RichTextSpan::plain(" to explore scribbled diagrams and mindmaps, or track milestones in "),
            RichTextSpan::plain("[[Project Roadmap & Tasks]]"),
            RichTextSpan::plain("."),
        ],
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::TodoList {
            checked: true,
            collapsed: false,
        },
        vec![RichTextSpan::plain(
            "Open the Looseleaf studio desk and inspect local SQLite + FTS5 indexing",
        )],
        now,
    );
    push_root_block(
        &mut welcome_doc,
        BlockKind::TodoList {
            checked: false,
            collapsed: false,
        },
        vec![RichTextSpan::plain(
            "Switch any document between Page Mode and Edgeless Whiteboard Mode",
        )],
        now,
    );
    push_root_block(
        &mut welcome_doc,
        BlockKind::TodoList {
            checked: false,
            collapsed: false,
        },
        vec![RichTextSpan::plain(
            "Filter and switch between Table, Kanban, Calendar, and Gallery database views",
        )],
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::Heading {
            level: 2,
            collapsed: false,
        },
        vec![RichTextSpan::plain("Local-First Data Flow (Mermaid)")],
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::Code {
            language: "mermaid".to_owned(),
            caption: "Dual-mode editor flowing through la-engine into SQLite and FTS5".to_owned(),
            line_numbers: true,
            wrap: false,
            preview_mode: CodePreviewMode::Split,
        },
        vec![RichTextSpan::plain(
            "flowchart LR\n  UI[Looseleaf Web / Tauri] -->|RPC| ENG[la-engine]\n  ENG --> CRDT[la-crdt OpLog & Undo]\n  ENG --> DB[(SQLite + SHA-256 Blobs)]\n  ENG --> FTS[SQLite FTS5 & LinkGraph]\n  ENG --> CVS[la-canvas Geometry & SVG]",
        )],
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::Heading {
            level: 2,
            collapsed: false,
        },
        vec![RichTextSpan::plain("Equations, Tables & Surface Portals")],
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::Latex {
            equation: r"\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6} \quad \text{and} \quad \mathrm{BM25}(q, d) = \sum_{t \in q} \mathrm{IDF}(t) \cdot \frac{f(t, d)(k_1 + 1)}{f(t, d) + k_1(1 - b + b \frac{|d|}{\overline{|d|}})}"
                .to_owned(),
        },
        Vec::new(),
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::SimpleTable {
            headers: true,
            rows: vec![
                vec![
                    vec![RichTextSpan::plain("Surface")],
                    vec![RichTextSpan::plain("Best For")],
                    vec![RichTextSpan::plain("Export Format")],
                ],
                vec![
                    vec![RichTextSpan::plain("Page Mode")],
                    vec![RichTextSpan::plain("Long-form writing, tables, equations")],
                    vec![RichTextSpan::plain("Markdown / Print HTML")],
                ],
                vec![
                    vec![RichTextSpan::plain("Edgeless Canvas")],
                    vec![RichTextSpan::plain("Whiteboards, mindmaps, slide frames")],
                    vec![RichTextSpan::plain("Standalone Looseleaf SVG")],
                ],
                vec![
                    vec![RichTextSpan::plain("Inline Databases")],
                    vec![RichTextSpan::plain("Tasks, sprints, calendars, galleries")],
                    vec![RichTextSpan::plain("JSON / ZIP Workspace Archive")],
                ],
            ],
            alignments: vec![TextAlign::Left, TextAlign::Left, TextAlign::Left],
        },
        Vec::new(),
        now,
    );

    push_root_block(
        &mut welcome_doc,
        BlockKind::SurfaceRef {
            target_element_id: slide1_frame_id.clone(),
            caption: "Portal -> Slide 1: Core Architecture (Architecture Whiteboard)".to_owned(),
        },
        Vec::new(),
        now,
    );

    welcome_doc.comments.push(LocalComment {
        id: new_id(),
        doc_id: welcome_doc_id.clone(),
        block_id: Some(intro_block_id),
        anchor_quote: Some("100% local-first workspace".to_owned()),
        author: "Studio Guide".to_owned(),
        body: "Tip: Use Cmd/Ctrl+K for instant FTS5 search across Page blocks, Sticky Notes, Mindmaps, and Database rows.".to_owned(),
        resolved: false,
        replies: vec![CommentReply {
            id: new_id(),
            author: "Local Author".to_owned(),
            body: "Bookmarks, tags, and bidirectional [[wiki links]] stay synced automatically."
                .to_owned(),
            created_at: now,
        }],
        created_at: now,
        updated_at: now,
    });

    // -------------------------------------------------------------------------
    // 5. Doc 2: "Architecture Whiteboard" (Edgeless Mode, DotGrid)
    // -------------------------------------------------------------------------
    let mut arch_doc = Doc {
        id: arch_doc_id.clone(),
        workspace_id: ws_id.clone(),
        meta: DocMeta {
            title: "Architecture Whiteboard".to_owned(),
            icon: Some("compass".to_owned()),
            cover_blob_hash: None,
            primary_mode: DocMode::Edgeless,
            paper_stock: Some(PaperStock::DotGrid),
            full_width: Some(true),
            tags: vec!["architecture".to_owned(), "design".to_owned()],
            folder_id: Some(specs_subfolder_id.clone()),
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
        root_block_ids: Vec::new(),
        blocks: BTreeMap::new(),
        elements: BTreeMap::new(),
        viewport: Viewport {
            x: -40.0,
            y: -20.0,
            zoom: 0.85,
        },
        comments: Vec::new(),
        revision: 1,
    };

    // Backing NoteContainer block for the Edgeless Note Card
    let note_container_id = new_id();
    let note_child_id = new_id();
    arch_doc.root_block_ids.push(note_container_id.clone());
    arch_doc.blocks.insert(
        note_container_id.clone(),
        make_block(
            note_container_id.clone(),
            None,
            BlockKind::NoteContainer {
                title: Some("Local Engine Principles".to_owned()),
                paper_stock: Some(PaperStock::IndexCard),
                show_in_page: true,
            },
            vec![RichTextSpan::plain("Local Engine Principles")],
            vec![note_child_id.clone()],
            now,
        ),
    );
    arch_doc.blocks.insert(
        note_child_id.clone(),
        make_block(
            note_child_id,
            Some(note_container_id.clone()),
            BlockKind::Paragraph,
            vec![RichTextSpan::plain(
                "Zero cloud lock-in: CRDT logs, SQLite WAL storage, FTS5 search, and SVG rendering all run locally. See [[Welcome to Looseleaf AFFiNE]].",
            )],
            Vec::new(),
            now,
        ),
    );

    // Slide 1 Frame: Core Architecture
    let slide1_frame = make_element(
        slide1_frame_id.clone(),
        XYWH::new(40.0, 40.0, 960.0, 540.0),
        1,
        None,
        ElementKind::Frame {
            title: "Slide 1: Core Architecture".to_owned(),
            background: Some("#f8f5ee".to_owned()),
            preset: FramePreset::Presentation16x9,
            order: 0,
        },
        now,
    );

    // Slide 2 Frame: Crate Mindmap (wide horizontal gap from Slide 1 so zero bleed into Presentation mode)
    let slide2_frame = make_element(
        slide2_frame_id.clone(),
        XYWH::new(1280.0, 40.0, 1160.0, 540.0),
        2,
        None,
        ElementKind::Frame {
            title: "Slide 2: Crate Mindmap".to_owned(),
            background: Some("#f4f7ef".to_owned()),
            preset: FramePreset::Presentation16x9,
            order: 1,
        },
        now,
    );

    // Note Card inside Slide 1
    let note_card_el = make_element(
        new_id(),
        XYWH::new(72.0, 82.0, 285.0, 210.0),
        10,
        Some(slide1_frame_id.clone()),
        ElementKind::NoteCard {
            block_id: note_container_id,
            stock: PaperStock::IndexCard,
            show_in_page: true,
            collapsed: false,
        },
        now,
    );

    // 3 Scribbled Shapes inside Slide 1
    let shape_ui_id = new_id();
    let shape_engine_id = new_id();
    let shape_storage_id = new_id();

    let shape_ui = make_element(
        shape_ui_id.clone(),
        XYWH::new(405.0, 96.0, 190.0, 84.0),
        11,
        Some(slide1_frame_id.clone()),
        ElementKind::Shape {
            shape_type: ShapeType::RoundedRect,
            style: ShapeStyle::Scribbled,
            fill: Some("#fbf6e9".to_owned()),
            stroke: "#2a2420".to_owned(),
            stroke_width: 2.0,
            dashed: false,
            text: "React UI & Tauri Shell".to_owned(),
            font_size: 15.0,
            radius: 12.0,
        },
        now,
    );

    let shape_engine = make_element(
        shape_engine_id.clone(),
        XYWH::new(705.0, 96.0, 200.0, 84.0),
        12,
        Some(slide1_frame_id.clone()),
        ElementKind::Shape {
            shape_type: ShapeType::RoundedRect,
            style: ShapeStyle::Scribbled,
            fill: Some("#dfe9d8".to_owned()),
            stroke: "#2c4f9e".to_owned(),
            stroke_width: 2.2,
            dashed: false,
            text: "la-engine RPC Hub".to_owned(),
            font_size: 15.0,
            radius: 12.0,
        },
        now,
    );

    let shape_storage = make_element(
        shape_storage_id.clone(),
        XYWH::new(682.0, 272.0, 246.0, 122.0),
        13,
        Some(slide1_frame_id.clone()),
        ElementKind::Shape {
            shape_type: ShapeType::Diamond,
            style: ShapeStyle::Scribbled,
            fill: Some("#f8f2de".to_owned()),
            stroke: "#df6b3c".to_owned(),
            stroke_width: 2.0,
            dashed: false,
            text: "SQLite + FTS5\n+ Blobs".to_owned(),
            font_size: 14.0,
            radius: 0.0,
        },
        now,
    );

    // 3 Looseleaf Sticky Notes in Yellow / Green / Pink inside Slide 1
    let sticky_yellow = make_element(
        new_id(),
        XYWH::new(76.0, 340.0, 188.0, 174.0),
        20,
        Some(slide1_frame_id.clone()),
        ElementKind::StickyNote {
            text: "Offline first: works cleanly on airplanes with zero network calls.".to_owned(),
            color: StickyColor::Yellow,
            tilted: true,
        },
        now,
    );
    let sticky_green = make_element(
        new_id(),
        XYWH::new(284.0, 354.0, 188.0, 174.0),
        21,
        Some(slide1_frame_id.clone()),
        ElementKind::StickyNote {
            text: "Track sprint items in [[Project Roadmap & Tasks]].".to_owned(),
            color: StickyColor::Green,
            tilted: true,
        },
        now,
    );
    let sticky_pink = make_element(
        new_id(),
        XYWH::new(492.0, 338.0, 184.0, 174.0),
        22,
        Some(slide1_frame_id.clone()),
        ElementKind::StickyNote {
            text: "Export any frame to crisp SVG or whole workspace to ZIP!".to_owned(),
            color: StickyColor::Pink,
            tilted: true,
        },
        now,
    );

    // Curved and Orthogonal Smart Connectors connecting the scribbled shapes
    let mut conn_curved = make_element(
        new_id(),
        XYWH::new(595.0, 138.0, 110.0, 10.0),
        15,
        Some(slide1_frame_id.clone()),
        ElementKind::Connector {
            mode: ConnectorMode::Curve,
            source: ConnectorEndpoint::Element {
                element_id: shape_ui_id.clone(),
                anchor: [1.0, 0.5],
            },
            target: ConnectorEndpoint::Element {
                element_id: shape_engine_id.clone(),
                anchor: [0.0, 0.5],
            },
            front_style: PointStyle::Circle,
            rear_style: PointStyle::Arrow,
            stroke: "#2c4f9e".to_owned(),
            stroke_width: 2.0,
            dashed: false,
            label: Some("83 Typed RPCs".to_owned()),
            waypoints: Vec::new(),
        },
        now,
    );

    let mut conn_ortho = make_element(
        new_id(),
        XYWH::new(805.0, 180.0, 10.0, 92.0),
        16,
        Some(slide1_frame_id.clone()),
        ElementKind::Connector {
            mode: ConnectorMode::Orthogonal,
            source: ConnectorEndpoint::Element {
                element_id: shape_engine_id.clone(),
                anchor: [0.5, 1.0],
            },
            target: ConnectorEndpoint::Element {
                element_id: shape_storage_id.clone(),
                anchor: [0.5, 0.0],
            },
            front_style: PointStyle::None,
            rear_style: PointStyle::Triangle,
            stroke: "#df6b3c".to_owned(),
            stroke_width: 2.0,
            dashed: false,
            label: Some("WAL + FTS5".to_owned()),
            waypoints: Vec::new(),
        },
        now,
    );

    // Balanced Mindmap of the Rust crates cleanly centered inside Slide 2
    let crates_root = mm_node(
        "Looseleaf Crates",
        Some("#df6b3c"),
        vec![
            mm_node(
                "Core Data",
                Some("#2c4f9e"),
                vec![
                    mm_node("la-model (Wire)", None, Vec::new()),
                    mm_node("la-crdt (OpLog)", None, Vec::new()),
                    mm_node("la-storage (WAL)", None, Vec::new()),
                ],
            ),
            mm_node(
                "Search & Canvas",
                Some("#3b7a4b"),
                vec![
                    mm_node("la-search (FTS5)", None, Vec::new()),
                    mm_node("la-query (Views)", None, Vec::new()),
                    mm_node("la-canvas (SVG)", None, Vec::new()),
                ],
            ),
            mm_node(
                "Runtime & IO",
                Some("#8f6fd6"),
                vec![
                    mm_node("la-io (MD / ZIP)", None, Vec::new()),
                    mm_node("la-engine (RPC)", None, Vec::new()),
                    mm_node("la-server / Tauri", None, Vec::new()),
                ],
            ),
        ],
    );
    let probe_mm = la_canvas::layout_mindmap(
        &crates_root,
        [0.0, 0.0],
        MindmapLayout::Balanced,
        MindmapStyle::One,
    );
    let target_min_x = slide2_frame.xywh.x + (slide2_frame.xywh.w - probe_mm.bounds.w) * 0.5;
    let target_min_y = slide2_frame.xywh.y + (slide2_frame.xywh.h - probe_mm.bounds.h) * 0.5;
    let laid_mm = la_canvas::layout_mindmap(
        &crates_root,
        [
            target_min_x - probe_mm.bounds.x,
            target_min_y - probe_mm.bounds.y,
        ],
        MindmapLayout::Balanced,
        MindmapStyle::One,
    );
    let mindmap_el = make_element(
        new_id(),
        laid_mm.bounds,
        30,
        Some(slide2_frame_id.clone()),
        ElementKind::Mindmap {
            layout: MindmapLayout::Balanced,
            style: MindmapStyle::One,
            root: Box::new(crates_root),
        },
        now,
    );

    // Route both connectors against all elements so waypoints are precomputed.
    let mut arch_elements = vec![
        slide1_frame,
        slide2_frame,
        note_card_el,
        shape_ui,
        shape_engine,
        shape_storage,
        sticky_yellow,
        sticky_green,
        sticky_pink,
        mindmap_el,
    ];
    let routed_curved = la_canvas::route_connector(&conn_curved, &arch_elements);
    if let ElementKind::Connector { waypoints, .. } = &mut conn_curved.kind {
        *waypoints = routed_curved.waypoints;
    }
    let routed_ortho = la_canvas::route_connector(&conn_ortho, &arch_elements);
    if let ElementKind::Connector { waypoints, .. } = &mut conn_ortho.kind {
        *waypoints = routed_ortho.waypoints;
    }
    arch_elements.push(conn_curved);
    arch_elements.push(conn_ortho);

    for el in arch_elements {
        arch_doc.elements.insert(el.id.clone(), el);
    }

    // -------------------------------------------------------------------------
    // 6. Doc 3: "Project Roadmap & Tasks" (Page Mode + Multi-View Database)
    // -------------------------------------------------------------------------
    let mut roadmap_doc = Doc {
        id: roadmap_doc_id.clone(),
        workspace_id: ws_id.clone(),
        meta: DocMeta {
            title: "Project Roadmap & Tasks".to_owned(),
            icon: Some("table".to_owned()),
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Ledger),
            full_width: Some(true),
            tags: vec!["tasks".to_owned(), "architecture".to_owned()],
            folder_id: Some(projects_folder_id.clone()),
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
        root_block_ids: Vec::new(),
        blocks: BTreeMap::new(),
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    };

    let roadmap_db_id = new_id();
    push_root_block(
        &mut roadmap_doc,
        BlockKind::Heading {
            level: 1,
            collapsed: false,
        },
        vec![RichTextSpan::plain("Project Roadmap & Tasks")],
        now,
    );
    push_root_block(
        &mut roadmap_doc,
        BlockKind::Paragraph,
        vec![
            RichTextSpan::plain(
                "Switch between Table, Kanban Board, Calendar, and Gallery views below. Cross-reference architectural decisions in ",
            ),
            RichTextSpan::plain("[[Architecture Whiteboard]]"),
            RichTextSpan::plain(" and onboarding steps in "),
            RichTextSpan::plain("[[Welcome to Looseleaf AFFiNE]]"),
            RichTextSpan::plain("."),
        ],
        now,
    );
    push_root_block(
        &mut roadmap_doc,
        BlockKind::Database {
            database_id: roadmap_db_id.clone(),
        },
        Vec::new(),
        now,
    );

    let col_task = "col-task".to_owned();
    let col_status = "col-status".to_owned();
    let col_priority = "col-priority".to_owned();
    let col_progress = "col-progress".to_owned();
    let col_due = "col-due".to_owned();
    let col_done = "col-done".to_owned();
    let col_budget = "col-budget".to_owned();

    let view_table_id = new_id();
    let view_kanban_id = new_id();
    let view_calendar_id = new_id();
    let view_gallery_id = new_id();

    let task_rows_spec = [
        (
            "Ship SQLite WAL & SHA-256 blob storage",
            "done",
            "high",
            100u8,
            -3i64,
            true,
            1200.0,
        ),
        (
            "Wire SQLite FTS5 BM25 search & backlink graph",
            "done",
            "high",
            100u8,
            -1i64,
            true,
            950.0,
        ),
        (
            "Build Edgeless smart connector routing & SVG export",
            "review",
            "high",
            85u8,
            1i64,
            false,
            1800.0,
        ),
        (
            "Connect Axum local HTTP & Tauri v2 IPC runtime",
            "in-progress",
            "medium",
            65u8,
            3i64,
            false,
            1500.0,
        ),
        (
            "Polish Kanban, Calendar & Gallery database views",
            "in-progress",
            "medium",
            45u8,
            6i64,
            false,
            1100.0,
        ),
        (
            "Package offline desktop installers & ZIP workspace backups",
            "todo",
            "low",
            10u8,
            12i64,
            false,
            850.0,
        ),
    ];

    let rows: Vec<DbRow> = task_rows_spec
        .into_iter()
        .enumerate()
        .map(|(idx, (title, status, priority, progress, day_offset, done, budget))| {
            let due_iso = (today + Duration::days(day_offset))
                .format("%Y-%m-%d")
                .to_string();
            let mut cells = HashMap::new();
            cells.insert(col_task.clone(), DbCellValue::Text(title.to_owned()));
            cells.insert(
                col_status.clone(),
                DbCellValue::Select(Some(status.to_owned())),
            );
            cells.insert(
                col_priority.clone(),
                DbCellValue::Select(Some(priority.to_owned())),
            );
            cells.insert(col_progress.clone(), DbCellValue::Progress(progress));
            cells.insert(
                col_due.clone(),
                DbCellValue::Date {
                    start: due_iso,
                    end: None,
                    include_time: false,
                },
            );
            cells.insert(col_done.clone(), DbCellValue::Checkbox(done));
            cells.insert(col_budget.clone(), DbCellValue::Number(budget));
            DbRow {
                id: new_id(),
                doc_id: None,
                cells,
                order: idx as i64,
                created_at: now,
                updated_at: now,
            }
        })
        .collect();

    let roadmap_db = DatabaseModel {
        id: roadmap_db_id,
        workspace_id: ws_id.clone(),
        doc_id: roadmap_doc_id.clone(),
        title: "Studio Delivery Tracker".to_owned(),
        columns: vec![
            DbColumn {
                id: col_task.clone(),
                name: "Task".to_owned(),
                column_type: DbColumnType::Title,
                width: 280.0,
            },
            DbColumn {
                id: col_status.clone(),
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
                            id: "review".to_owned(),
                            label: "In Review".to_owned(),
                            color: "#df6b3c".to_owned(),
                        },
                        SelectOption {
                            id: "done".to_owned(),
                            label: "Done".to_owned(),
                            color: "#3b7a4b".to_owned(),
                        },
                    ],
                },
                width: 140.0,
            },
            DbColumn {
                id: col_priority.clone(),
                name: "Priority".to_owned(),
                column_type: DbColumnType::Select {
                    options: vec![
                        SelectOption {
                            id: "high".to_owned(),
                            label: "High".to_owned(),
                            color: "#c2412d".to_owned(),
                        },
                        SelectOption {
                            id: "medium".to_owned(),
                            label: "Medium".to_owned(),
                            color: "#c58b2b".to_owned(),
                        },
                        SelectOption {
                            id: "low".to_owned(),
                            label: "Low".to_owned(),
                            color: "#5b7a68".to_owned(),
                        },
                    ],
                },
                width: 120.0,
            },
            DbColumn {
                id: col_progress.clone(),
                name: "Progress".to_owned(),
                column_type: DbColumnType::Progress,
                width: 130.0,
            },
            DbColumn {
                id: col_due.clone(),
                name: "Due Date".to_owned(),
                column_type: DbColumnType::Date,
                width: 135.0,
            },
            DbColumn {
                id: col_done.clone(),
                name: "Done".to_owned(),
                column_type: DbColumnType::Checkbox,
                width: 85.0,
            },
            DbColumn {
                id: col_budget.clone(),
                name: "Budget".to_owned(),
                column_type: DbColumnType::Number {
                    format: NumberFormat::Currency("USD".to_owned()),
                },
                width: 130.0,
            },
        ],
        rows,
        views: vec![
            DbView {
                id: view_table_id.clone(),
                name: "All Tasks".to_owned(),
                kind: DbViewKind::Table,
                filters: Vec::new(),
                sorts: vec![DbSort {
                    column_id: col_due.clone(),
                    direction: SortDirection::Asc,
                }],
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            },
            DbView {
                id: view_kanban_id,
                name: "Status Board".to_owned(),
                kind: DbViewKind::Kanban,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: Some(DbGroupBy {
                    column_id: col_status.clone(),
                    direction: SortDirection::Asc,
                    hide_empty: false,
                }),
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            },
            DbView {
                id: view_calendar_id,
                name: "Milestone Calendar".to_owned(),
                kind: DbViewKind::Calendar,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: Some(col_due),
                cover_column_id: None,
            },
            DbView {
                id: view_gallery_id,
                name: "Deliverable Cards".to_owned(),
                kind: DbViewKind::Gallery,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            },
        ],
        active_view_id: view_table_id,
        created_at: now,
        updated_at: now,
    };

    // -------------------------------------------------------------------------
    // 7. Doc 4: Today's Journal (YYYY-MM-DD, tagged "journal")
    // -------------------------------------------------------------------------
    let mut journal_doc = Doc {
        id: journal_doc_id.clone(),
        workspace_id: ws_id.clone(),
        meta: DocMeta {
            title: today_iso.clone(),
            icon: Some("calendar".to_owned()),
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Pad),
            full_width: Some(false),
            tags: vec!["journal".to_owned()],
            folder_id: None,
            favorite: false,
            is_template: false,
            is_journal: true,
            journal_date: Some(today_iso.clone()),
            trashed: false,
            trashed_at: None,
            properties: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        },
        root_block_ids: Vec::new(),
        blocks: BTreeMap::new(),
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    };

    push_root_block(
        &mut journal_doc,
        BlockKind::Heading {
            level: 2,
            collapsed: false,
        },
        vec![RichTextSpan::plain(format!("Daily Desk — {today_iso}"))],
        now,
    );
    push_root_block(
        &mut journal_doc,
        BlockKind::TodoList {
            checked: false,
            collapsed: false,
        },
        vec![RichTextSpan::plain(
            "Review active items in [[Project Roadmap & Tasks]]",
        )],
        now,
    );
    push_root_block(
        &mut journal_doc,
        BlockKind::Paragraph,
        vec![RichTextSpan::plain(
            "Capture meeting sketches, quick calculations, and evening reflections here.",
        )],
        now,
    );

    // -------------------------------------------------------------------------
    // 8. Starter Templates ("Cornell Study Notes" & "Weekly Sprint Board")
    // -------------------------------------------------------------------------
    let mut cornell_tpl = Doc {
        id: cornell_tpl_id,
        workspace_id: ws_id.clone(),
        meta: DocMeta {
            title: "Cornell Study Notes".to_owned(),
            icon: Some("book".to_owned()),
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Ledger),
            full_width: Some(false),
            tags: vec!["guide".to_owned()],
            folder_id: Some(study_folder_id.clone()),
            favorite: false,
            is_template: true,
            is_journal: false,
            journal_date: None,
            trashed: false,
            trashed_at: None,
            properties: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        },
        root_block_ids: Vec::new(),
        blocks: BTreeMap::new(),
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    };

    push_root_block(
        &mut cornell_tpl,
        BlockKind::Heading {
            level: 1,
            collapsed: false,
        },
        vec![RichTextSpan::plain("Topic Title")],
        now,
    );
    push_root_block(
        &mut cornell_tpl,
        BlockKind::SimpleTable {
            headers: true,
            rows: vec![
                vec![
                    vec![RichTextSpan::plain("Cues & Questions")],
                    vec![RichTextSpan::plain("Detailed Notes")],
                ],
                vec![
                    vec![RichTextSpan::plain("Key concept 1?")],
                    vec![RichTextSpan::plain("Capture definitions, examples, and diagrams.")],
                ],
                vec![
                    vec![RichTextSpan::plain("Open questions")],
                    vec![RichTextSpan::plain("Follow-up readings or experiments to test.")],
                ],
            ],
            alignments: vec![TextAlign::Left, TextAlign::Left],
        },
        Vec::new(),
        now,
    );
    push_root_block(
        &mut cornell_tpl,
        BlockKind::Callout {
            icon: "pencil".to_owned(),
            tone: "note".to_owned(),
        },
        vec![RichTextSpan::plain(
            "Summary: Distill the core takeaway in 2–3 sentences after reviewing your cues.",
        )],
        now,
    );

    let sprint_db_id = new_id();
    let mut sprint_tpl = Doc {
        id: sprint_tpl_id.clone(),
        workspace_id: ws_id.clone(),
        meta: DocMeta {
            title: "Weekly Sprint Board".to_owned(),
            icon: Some("kanban".to_owned()),
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Paper),
            full_width: Some(true),
            tags: vec!["tasks".to_owned()],
            folder_id: Some(projects_folder_id.clone()),
            favorite: false,
            is_template: true,
            is_journal: false,
            journal_date: None,
            trashed: false,
            trashed_at: None,
            properties: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        },
        root_block_ids: Vec::new(),
        blocks: BTreeMap::new(),
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    };

    push_root_block(
        &mut sprint_tpl,
        BlockKind::Heading {
            level: 1,
            collapsed: false,
        },
        vec![RichTextSpan::plain("Weekly Sprint Board")],
        now,
    );
    push_root_block(
        &mut sprint_tpl,
        BlockKind::TodoList {
            checked: false,
            collapsed: false,
        },
        vec![RichTextSpan::plain("Define top 3 sprint outcomes")],
        now,
    );
    push_root_block(
        &mut sprint_tpl,
        BlockKind::Database {
            database_id: sprint_db_id.clone(),
        },
        Vec::new(),
        now,
    );

    let sprint_col_title = "sprint-title".to_owned();
    let sprint_col_stage = "sprint-stage".to_owned();
    let sprint_view_board = new_id();
    let sprint_view_table = new_id();
    let mut sprint_sample_cells = HashMap::new();
    sprint_sample_cells.insert(
        sprint_col_title.clone(),
        DbCellValue::Text("Kick off weekly goals".to_owned()),
    );
    sprint_sample_cells.insert(
        sprint_col_stage.clone(),
        DbCellValue::Select(Some("planned".to_owned())),
    );
    let sprint_db = DatabaseModel {
        id: sprint_db_id,
        workspace_id: ws_id.clone(),
        doc_id: sprint_tpl_id,
        title: "Sprint Items".to_owned(),
        columns: vec![
            DbColumn {
                id: sprint_col_title,
                name: "Item".to_owned(),
                column_type: DbColumnType::Title,
                width: 240.0,
            },
            DbColumn {
                id: sprint_col_stage.clone(),
                name: "Stage".to_owned(),
                column_type: DbColumnType::Select {
                    options: vec![
                        SelectOption {
                            id: "planned".to_owned(),
                            label: "Planned".to_owned(),
                            color: "#8e887f".to_owned(),
                        },
                        SelectOption {
                            id: "doing".to_owned(),
                            label: "Doing".to_owned(),
                            color: "#2c4f9e".to_owned(),
                        },
                        SelectOption {
                            id: "shipped".to_owned(),
                            label: "Shipped".to_owned(),
                            color: "#3b7a4b".to_owned(),
                        },
                    ],
                },
                width: 140.0,
            },
        ],
        rows: vec![DbRow {
            id: new_id(),
            doc_id: None,
            cells: sprint_sample_cells,
            order: 0,
            created_at: now,
            updated_at: now,
        }],
        views: vec![
            DbView {
                id: sprint_view_board.clone(),
                name: "Board".to_owned(),
                kind: DbViewKind::Kanban,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: Some(DbGroupBy {
                    column_id: sprint_col_stage,
                    direction: SortDirection::Asc,
                    hide_empty: false,
                }),
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            },
            DbView {
                id: sprint_view_table,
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
        active_view_id: sprint_view_board,
        created_at: now,
        updated_at: now,
    };

    // Persist all 6 seeded documents & their embedded databases
    inner
        .storage
        .save_doc_bundle(&DocBundle::from_doc(welcome_doc))?;
    inner
        .storage
        .save_doc_bundle(&DocBundle::from_doc(arch_doc))?;
    inner
        .storage
        .save_doc_bundle(&DocBundle::new(roadmap_doc, vec![roadmap_db]))?;
    inner
        .storage
        .save_doc_bundle(&DocBundle::from_doc(journal_doc))?;
    inner
        .storage
        .save_doc_bundle(&DocBundle::from_doc(cornell_tpl))?;
    inner
        .storage
        .save_doc_bundle(&DocBundle::new(sprint_tpl, vec![sprint_db]))?;

    // -------------------------------------------------------------------------
    // 9. Smart Collections ("Active Work" & "Whiteboards")
    // -------------------------------------------------------------------------
    let active_work_col_id = new_id();
    let whiteboards_col_id = new_id();

    inner.storage.upsert_collection(&Collection {
        id: active_work_col_id.clone(),
        workspace_id: ws_id.clone(),
        name: "Active Work".to_owned(),
        icon: Some("sparkles".to_owned()),
        allow_list: Vec::new(),
        rules: vec![
            CollectionRule {
                field: RuleField::Tags,
                method: FilterMethod::IncludeAnyOf,
                value: Some(FilterValue::Strings(vec![
                    "tasks".to_owned(),
                    "architecture".to_owned(),
                    "design".to_owned(),
                ])),
            },
            CollectionRule {
                field: RuleField::CustomProperty {
                    property_id: "isTemplate".to_owned(),
                },
                method: FilterMethod::Is,
                value: Some(FilterValue::Bool(false)),
            },
        ],
        match_all: true,
        group_by: None,
        order_by: Some(OrderByParams {
            field: RuleField::UpdatedAt,
            direction: SortDirection::Desc,
        }),
        created_at: now,
        updated_at: now,
    })?;

    inner.storage.upsert_collection(&Collection {
        id: whiteboards_col_id,
        workspace_id: ws_id.clone(),
        name: "Whiteboards".to_owned(),
        icon: Some("compass".to_owned()),
        allow_list: Vec::new(),
        rules: vec![CollectionRule {
            field: RuleField::PrimaryMode,
            method: FilterMethod::Is,
            value: Some(FilterValue::String("edgeless".to_owned())),
        }],
        match_all: true,
        group_by: None,
        order_by: Some(OrderByParams {
            field: RuleField::Title,
            direction: SortDirection::Asc,
        }),
        created_at: now,
        updated_at: now,
    })?;

    // -------------------------------------------------------------------------
    // 10. Favorites
    // -------------------------------------------------------------------------
    let fav_targets = [
        FavoriteTarget::Doc {
            doc_id: welcome_doc_id,
        },
        FavoriteTarget::Doc {
            doc_id: arch_doc_id,
        },
        FavoriteTarget::Doc {
            doc_id: roadmap_doc_id,
        },
        FavoriteTarget::Collection {
            collection_id: active_work_col_id,
        },
    ];
    for (idx, target) in fav_targets.into_iter().enumerate() {
        inner.storage.upsert_favorite(&FavoriteItem {
            id: new_id(),
            workspace_id: ws_id.clone(),
            target,
            order: idx as i64,
            created_at: now,
        })?;
    }

    // -------------------------------------------------------------------------
    // 11. Build SQLite FTS5 Full-Text & Bidirectional Link Graph Index
    // -------------------------------------------------------------------------
    la_search::reindex_workspace(inner.storage.conn(), &ws_id)?;
    la_search::reindex_workspace_vectors(inner.storage.conn(), &ws_id)?;

    Ok(workspace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;
    use la_model::{RpcData, RpcRequest, RpcResponse};

    #[test]
    fn seeded_slide2_mindmap_fits_inside_frame_with_margin_and_no_slide1_bleed() {
        let engine = Engine::open_in_memory_seeded().expect("open seeded in-memory engine");
        let ws_id = match engine.dispatch(RpcRequest::ListWorkspaces) {
            RpcResponse::Ok {
                data: RpcData::Workspaces(ws),
            } => ws[0].id.clone(),
            other => panic!("unexpected list_workspaces response: {other:?}"),
        };
        let docs = match engine.dispatch(RpcRequest::ListDocs {
            workspace_id: ws_id.clone(),
            include_trashed: true,
            folder_id: None,
            tag_id: None,
            templates_only: false,
            journals_only: false,
        }) {
            RpcResponse::Ok {
                data: RpcData::Docs(docs),
            } => docs,
            other => panic!("unexpected list_docs response: {other:?}"),
        };
        let arch = docs
            .iter()
            .find(|d| d.title == "Architecture Whiteboard")
            .expect("Architecture Whiteboard doc");
        let doc = match engine.dispatch(RpcRequest::GetDoc {
            workspace_id: ws_id,
            doc_id: arch.id.clone(),
        }) {
            RpcResponse::Ok {
                data: RpcData::Doc(doc),
            } => doc,
            other => panic!("unexpected get_doc response: {other:?}"),
        };

        let mut slide1 = None;
        let mut slide2 = None;
        let mut mindmap = None;
        for el in doc.elements.values() {
            match &el.kind {
                ElementKind::Frame { order: 0, .. } => slide1 = Some(el),
                ElementKind::Frame { order: 1, .. } => slide2 = Some(el),
                ElementKind::Mindmap { .. } => mindmap = Some(el),
                _ => {}
            }
        }
        let s1 = slide1.expect("slide 1 frame");
        let s2 = slide2.expect("slide 2 frame");
        let mm = mindmap.expect("mindmap element");

        assert!(
            s2.xywh.x - s1.xywh.right() >= 260.0,
            "expected >= 260px horizontal gap between Slide 1 and Slide 2, got {}",
            s2.xywh.x - s1.xywh.right()
        );

        let left_margin = mm.xywh.x - s2.xywh.x;
        let right_margin = s2.xywh.right() - mm.xywh.right();
        let top_margin = mm.xywh.y - s2.xywh.y;
        let bottom_margin = s2.xywh.bottom() - mm.xywh.bottom();
        assert!(left_margin >= 36.0, "left margin {left_margin} < 36");
        assert!(right_margin >= 36.0, "right margin {right_margin} < 36");
        assert!(top_margin >= 36.0, "top margin {top_margin} < 36");
        assert!(bottom_margin >= 36.0, "bottom margin {bottom_margin} < 36");
    }
}
