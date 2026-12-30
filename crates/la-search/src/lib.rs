//! Local SQLite FTS5 full-text indexing, BM25 quick-switcher search, and bidirectional link graph.

pub mod error;
pub mod extract;
pub mod index;
pub mod links;
pub mod vectors;

pub use error::{Result, SearchError};
pub use extract::{
    escape_fts5_query, extract_block_text, extract_database_text, extract_doc_meta_text,
    extract_element_text, extract_mindmap_text, extract_spans_text,
};
pub use index::{SearchIndex, init, reindex_doc, reindex_workspace, remove_doc, search, search_with_query};
pub use la_model;
pub use la_storage;
pub use links::{
    ExtractedLink, LinkGraphReport, OutgoingLinkItem, build_link_graph, build_link_graph_from_docs,
    build_link_graph_report, extract_bundle_links, extract_doc_links, extract_wiki_targets,
    get_backlinks, get_backlinks_from_docs, get_outgoing_links, get_outgoing_links_from_docs,
    is_orphan_node, normalize_title_key, orphan_doc_ids,
};
pub use vectors::{
    EMBED_DIMS, cosine_int8, embed_and_quantize_local, embed_text_local, hybrid_search,
    quantize_mrl_int8, reindex_doc_vectors, reindex_workspace_vectors, stem_token, tokenize_terms,
};

/// Crate identifier constant.
pub const CRATE_NAME: &str = "la-search";

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashMap};

    use chrono::Utc;
    use la_model::{
        Block, BlockKind, CodePreviewMode, ConnectorEndpoint, ConnectorMode, DatabaseModel,
        DbCellValue, DbColumn, DbColumnType, DbRow, DbView, DbViewKind, Doc, DocMeta, DocMode,
        EdgelessElement, ElementKind, EmbedDocStyle, FontFamily, FramePreset, LinkEdgeKind,
        MindmapLayout, MindmapNode, MindmapStyle, PointStyle, RichTextSpan, SearchQuery,
        SelectOption, ShapeStyle, ShapeType, StickyColor, TextAlign, TextMarks, Viewport,
        Workspace, WorkspaceMeta, WorkspaceSettings, XYWH,
    };
    use la_storage::{DocBundle, Storage};

    fn make_workspace(id: &str) -> Workspace {
        let now = Utc::now();
        Workspace {
            id: id.to_owned(),
            meta: WorkspaceMeta {
                name: "Research Desk".to_owned(),
                icon: None,
                description: String::new(),
                avatar_blob_hash: None,
            },
            settings: WorkspaceSettings::default(),
            custom_properties: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    fn empty_doc(ws_id: &str, doc_id: &str, title: &str) -> Doc {
        let now = Utc::now();
        Doc {
            id: doc_id.to_owned(),
            workspace_id: ws_id.to_owned(),
            meta: DocMeta {
                title: title.to_owned(),
                icon: Some("note".to_owned()),
                cover_blob_hash: None,
                primary_mode: DocMode::Page,
                paper_stock: None,
                full_width: None,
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
            root_block_ids: Vec::new(),
            blocks: BTreeMap::new(),
            elements: BTreeMap::new(),
            viewport: Viewport::default(),
            comments: Vec::new(),
            revision: 1,
        }
    }

    fn add_block(doc: &mut Doc, id: &str, kind: BlockKind, content: Vec<RichTextSpan>) {
        let now = Utc::now();
        doc.root_block_ids.push(id.to_owned());
        doc.blocks.insert(
            id.to_owned(),
            Block {
                id: id.to_owned(),
                parent_id: None,
                kind,
                content,
                children: Vec::new(),
                created_at: now,
                updated_at: now,
            },
        );
    }

    fn add_element(doc: &mut Doc, id: &str, kind: ElementKind) {
        let now = Utc::now();
        doc.elements.insert(
            id.to_owned(),
            EdgelessElement {
                id: id.to_owned(),
                xywh: XYWH::new(0.0, 0.0, 200.0, 120.0),
                rotate: 0.0,
                z_index: 1,
                locked: false,
                opacity: 1.0,
                group_id: None,
                frame_id: None,
                kind,
                created_at: now,
                updated_at: now,
            },
        );
    }

    #[test]
    fn fts5_indexes_all_block_database_and_edgeless_variants() {
        let storage = Storage::open_in_memory().expect("open storage");
        storage.upsert_workspace(&make_workspace("ws-1")).expect("ws");
        SearchIndex::init(storage.conn()).expect("init search");

        let mut doc = empty_doc("ws-1", "doc-rich", "Comprehensive Notebook");
        doc.meta.tags = vec!["botanical".to_owned(), "architecture".to_owned()];

        add_block(
            &mut doc,
            "b-callout",
            BlockKind::Callout {
                icon: "info".to_owned(),
                tone: "amber".to_owned(),
            },
            vec![RichTextSpan::plain("Important callout reminder about chlorophyll")],
        );
        add_block(
            &mut doc,
            "b-code",
            BlockKind::Code {
                language: "rust".to_owned(),
                caption: "Deterministic CRDT merge routine".to_owned(),
                line_numbers: true,
                wrap: false,
                preview_mode: CodePreviewMode::Code,
            },
            vec![RichTextSpan::plain("fn merge_lamport() {}")],
        );
        add_block(
            &mut doc,
            "b-latex",
            BlockKind::Latex {
                equation: r"\int_0^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2} gaussian_integral"
                    .to_owned(),
            },
            Vec::new(),
        );
        add_block(
            &mut doc,
            "b-bookmark",
            BlockKind::Bookmark {
                url: "https://example.local/stationery".to_owned(),
                title: "Risograph Ink Reference".to_owned(),
                description: "Halftone color separation guide".to_owned(),
                icon_url: None,
            },
            Vec::new(),
        );
        add_block(
            &mut doc,
            "b-table",
            BlockKind::SimpleTable {
                headers: true,
                rows: vec![
                    vec![
                        vec![RichTextSpan::plain("Paper Stock")],
                        vec![RichTextSpan::plain("Weight")],
                    ],
                    vec![
                        vec![RichTextSpan::plain("Parchment Vellum")],
                        vec![RichTextSpan::plain("120gsm")],
                    ],
                ],
                alignments: vec![TextAlign::Left, TextAlign::Right],
            },
            Vec::new(),
        );
        add_block(
            &mut doc,
            "b-db",
            BlockKind::Database {
                database_id: "db-1".to_owned(),
            },
            Vec::new(),
        );

        // Edgeless canvas elements covering every text-bearing ElementKind including recursive Mindmap
        add_element(
            &mut doc,
            "el-sticky",
            ElementKind::StickyNote {
                text: "Sticky brainstorming tangerine".to_owned(),
                color: StickyColor::Orange,
                tilted: true,
            },
        );
        add_element(
            &mut doc,
            "el-text",
            ElementKind::EdgelessText {
                spans: vec![RichTextSpan::plain("Floating typographic headline")],
                font_size: 24.0,
                font_family: FontFamily::Hand,
                color: "#111".to_owned(),
                align: TextAlign::Left,
            },
        );
        add_element(
            &mut doc,
            "el-shape",
            ElementKind::Shape {
                shape_type: ShapeType::Diamond,
                style: ShapeStyle::Scribbled,
                fill: None,
                stroke: "#000".to_owned(),
                stroke_width: 2.0,
                dashed: false,
                text: "Decision Gateway".to_owned(),
                font_size: 16.0,
                radius: 0.0,
            },
        );
        add_element(
            &mut doc,
            "el-conn",
            ElementKind::Connector {
                mode: ConnectorMode::Orthogonal,
                source: ConnectorEndpoint::Point { x: 0.0, y: 0.0 },
                target: ConnectorEndpoint::Point { x: 100.0, y: 100.0 },
                front_style: PointStyle::None,
                rear_style: PointStyle::Arrow,
                stroke: "#000".to_owned(),
                stroke_width: 2.0,
                dashed: false,
                label: Some("synchronizes asynchronously".to_owned()),
                waypoints: Vec::new(),
            },
        );
        add_element(
            &mut doc,
            "el-frame",
            ElementKind::Frame {
                title: "Keynote Architecture Slide".to_owned(),
                background: None,
                preset: FramePreset::Presentation16x9,
                order: 0,
            },
        );
        add_element(
            &mut doc,
            "el-mindmap",
            ElementKind::Mindmap {
                layout: MindmapLayout::Balanced,
                style: MindmapStyle::One,
                root: Box::new(MindmapNode {
                    id: "mm-root".to_owned(),
                    text: "Central Thesis".to_owned(),
                    collapsed: false,
                    color: None,
                    children: vec![MindmapNode {
                        id: "mm-child".to_owned(),
                        text: "Branch Alpha".to_owned(),
                        collapsed: false,
                        color: None,
                        children: vec![MindmapNode {
                            id: "mm-leaf".to_owned(),
                            text: "Deeply Nested Leaf Xylophone".to_owned(),
                            collapsed: false,
                            color: None,
                            children: Vec::new(),
                        }],
                    }],
                }),
            },
        );

        let now = Utc::now();
        let mut cells = HashMap::new();
        cells.insert(
            "c-title".to_owned(),
            DbCellValue::Text("Deliver FTS5 Search".to_owned()),
        );
        cells.insert(
            "c-status".to_owned(),
            DbCellValue::Select(Some("opt-shipped".to_owned())),
        );
        let db = DatabaseModel {
            id: "db-1".to_owned(),
            workspace_id: "ws-1".to_owned(),
            doc_id: "doc-rich".to_owned(),
            title: "Engineering Milestones".to_owned(),
            columns: vec![
                DbColumn {
                    id: "c-title".to_owned(),
                    name: "Milestone".to_owned(),
                    column_type: DbColumnType::Title,
                    width: 220.0,
                },
                DbColumn {
                    id: "c-status".to_owned(),
                    name: "Stage".to_owned(),
                    column_type: DbColumnType::Select {
                        options: vec![SelectOption {
                            id: "opt-shipped".to_owned(),
                            label: "ProductionReady".to_owned(),
                            color: "#16a34a".to_owned(),
                        }],
                    },
                    width: 140.0,
                },
            ],
            rows: vec![DbRow {
                id: "r-1".to_owned(),
                doc_id: None,
                cells,
                order: 0,
                created_at: now,
                updated_at: now,
            }],
            views: vec![DbView {
                id: "v-1".to_owned(),
                name: "Table".to_owned(),
                kind: DbViewKind::Table,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            }],
            active_view_id: "v-1".to_owned(),
            created_at: now,
            updated_at: now,
        };

        let bundle = DocBundle::new(doc, vec![db]);
        storage.save_doc_bundle(&bundle).expect("save bundle");
        assert_eq!(
            reindex_workspace(storage.conn(), "ws-1").expect("reindex workspace"),
            1
        );

        // Verify every single indexed surface finds the exact target + highlighted snippet
        let cases: &[(&str, Option<&str>, Option<&str>)] = &[
            ("botanical", None, None),                       // doc tag
            ("chlorophyll", Some("b-callout"), None),        // callout
            ("Deterministic", Some("b-code"), None),         // code caption
            ("gaussian_integral", Some("b-latex"), None),    // latex equation
            ("Halftone", Some("b-bookmark"), None),          // bookmark description
            ("Parchment Vellum", Some("b-table"), None),     // simple table cell
            ("ProductionReady", Some("b-db"), None),         // database resolved select option
            ("Engineering Milestones", Some("b-db"), None),  // database title
            ("tangerine", None, Some("el-sticky")),          // sticky note
            ("typographic", None, Some("el-text")),          // edgeless text
            ("Decision Gateway", None, Some("el-shape")),    // shape text
            ("asynchronously", None, Some("el-conn")),       // connector label
            ("Keynote Architecture", None, Some("el-frame")), // frame title
            ("Xylophone", None, Some("el-mindmap")),         // recursive mindmap leaf
        ];

        for &(term, expected_block, expected_elem) in cases {
            let hits = search(storage.conn(), "ws-1", term, 10)
                .unwrap_or_else(|e| panic!("search failed for '{term}': {e}"));
            assert!(
                !hits.is_empty(),
                "expected at least one hit for '{term}'"
            );
            let top = &hits[0];
            assert_eq!(top.doc_id, "doc-rich", "term '{term}'");
            assert_eq!(
                top.block_id.as_deref(),
                expected_block,
                "block_id mismatch for term '{term}'"
            );
            assert_eq!(
                top.element_id.as_deref(),
                expected_elem,
                "element_id mismatch for term '{term}'"
            );
            assert!(
                top.snippet.contains("<mark>"),
                "expected highlighted <mark> snippet for '{term}', got '{}'",
                top.snippet
            );
            assert!(top.score > 0.0, "positive BM25 score expected for '{term}'");
        }
    }

    #[test]
    fn bm25_ranking_prefers_title_match_over_body_match_and_handles_special_chars() {
        let storage = Storage::open_in_memory().expect("open storage");
        storage.upsert_workspace(&make_workspace("ws-1")).expect("ws");
        SearchIndex::init(storage.conn()).expect("init");

        let mut body_doc = empty_doc("ws-1", "doc-body", "Weekly Meeting Notes");
        add_block(
            &mut body_doc,
            "b-1",
            BlockKind::Paragraph,
            vec![RichTextSpan::plain(
                "We briefly discussed quartz architecture during standup.",
            )],
        );

        let mut title_doc = empty_doc("ws-1", "doc-title", "Quartz Engine Specification");
        add_block(
            &mut title_doc,
            "b-2",
            BlockKind::Paragraph,
            vec![RichTextSpan::plain("Overview of local storage internals.")],
        );

        let mut filler_doc = empty_doc("ws-1", "doc-filler", "Unrelated Gardening Journal");
        add_block(
            &mut filler_doc,
            "b-3",
            BlockKind::Paragraph,
            vec![RichTextSpan::plain("Planted rosemary and thyme in the patio boxes.")],
        );

        reindex_doc(storage.conn(), &DocBundle::from_doc(body_doc)).expect("index body");
        reindex_doc(storage.conn(), &DocBundle::from_doc(title_doc)).expect("index title");
        reindex_doc(storage.conn(), &DocBundle::from_doc(filler_doc)).expect("index filler");

        let hits = search(storage.conn(), "ws-1", "quartz", 10).expect("search quartz");
        assert_eq!(hits.len(), 2);
        assert_eq!(
            hits[0].doc_id, "doc-title",
            "title match must outrank body match via BM25 title weight"
        );
        assert_eq!(hits[1].doc_id, "doc-body");
        assert!(hits[0].score > hits[1].score);

        // Special characters & malicious FTS5 syntax must NEVER error!
        let tricky_queries = [
            "",
            "   ",
            "\"unclosed quote",
            "\"\"\"",
            "AND OR NOT NEAR",
            "title:quartz OR body:secret",
            "quartz* AND (foo -bar) ^10",
            "[[Quartz]] @#$%^&*()+={}[]|\\;:'<>,.?/~`!",
            "---",
            "foo NOT",
        ];
        for q in tricky_queries {
            let res = search(storage.conn(), "ws-1", q, 10);
            assert!(res.is_ok(), "FTS5 query '{q}' must not error: {res:?}");
        }

        // Incremental update & remove_doc immediately reflect changes
        let mut updated_title = empty_doc("ws-1", "doc-title", "Obsidian Engine Specification");
        add_block(
            &mut updated_title,
            "b-2",
            BlockKind::Paragraph,
            vec![RichTextSpan::plain("Renamed away from previous codename.")],
        );
        reindex_doc(storage.conn(), &DocBundle::from_doc(updated_title)).expect("reindex updated");

        let after_update = search(storage.conn(), "ws-1", "quartz", 10).expect("search after update");
        assert_eq!(after_update.len(), 1);
        assert_eq!(after_update[0].doc_id, "doc-body");

        remove_doc(storage.conn(), "doc-body").expect("remove doc-body");
        let after_remove = search(storage.conn(), "ws-1", "quartz", 10).expect("search after remove");
        assert!(after_remove.is_empty());
    }

    #[test]
    fn filtered_search_query_respects_tags_mode_trash_and_pagination() {
        let storage = Storage::open_in_memory().expect("open storage");
        storage.upsert_workspace(&make_workspace("ws-1")).expect("ws");
        SearchIndex::init(storage.conn()).expect("init");

        let mut d1 = empty_doc("ws-1", "d1", "Canvas Sketchbook");
        d1.meta.primary_mode = DocMode::Edgeless;
        d1.meta.tags = vec!["design".to_owned(), "v1".to_owned()];

        let mut d2 = empty_doc("ws-1", "d2", "Canvas Architecture");
        d2.meta.primary_mode = DocMode::Page;
        d2.meta.tags = vec!["design".to_owned()];

        let mut d3 = empty_doc("ws-1", "d3", "Canvas Old Trash");
        d3.meta.trashed = true;
        d3.meta.tags = vec!["design".to_owned()];

        for d in [d1, d2, d3] {
            reindex_doc(storage.conn(), &DocBundle::from_doc(d)).expect("reindex");
        }

        // Default excludes trashed
        let active = search(storage.conn(), "ws-1", "Canvas", 10).expect("active");
        assert_eq!(active.len(), 2);

        // Mode + tag filter
        let edgeless_only = search_with_query(
            storage.conn(),
            "ws-1",
            &SearchQuery {
                query: "Canvas".to_owned(),
                tag_ids: vec!["design".to_owned(), "v1".to_owned()],
                mode: Some(DocMode::Edgeless),
                include_trashed: false,
                limit: Some(10),
                offset: Some(0),
            },
        )
        .expect("filtered");
        assert_eq!(edgeless_only.len(), 1);
        assert_eq!(edgeless_only[0].doc_id, "d1");

        // Including trashed returns all 3
        let with_trash = search_with_query(
            storage.conn(),
            "ws-1",
            &SearchQuery {
                query: "Canvas".to_owned(),
                include_trashed: true,
                limit: Some(10),
                ..SearchQuery::default()
            },
        )
        .expect("with trash");
        assert_eq!(with_trash.len(), 3);
    }

    #[test]
    fn bidirectional_links_backlinks_outgoing_and_link_graph_with_orphans() {
        let storage = Storage::open_in_memory().expect("open storage");
        storage.upsert_workspace(&make_workspace("ws-1")).expect("ws");
        SearchIndex::init(storage.conn()).expect("init");

        // Doc A: links to Doc B via RichTextSpan.marks.doc_ref, to Doc C via EmbedDoc,
        // and to Doc D via [[Wiki Target|Custom Label]] (plus a self-link that should be ignored).
        let mut doc_a = empty_doc("ws-1", "doc-a", "Hub Index");
        add_block(
            &mut doc_a,
            "a-b1",
            BlockKind::Paragraph,
            vec![
                RichTextSpan::plain("See "),
                RichTextSpan {
                    text: "@Architecture".to_owned(),
                    marks: TextMarks {
                        doc_ref: Some("doc-b".to_owned()),
                        ..TextMarks::default()
                    },
                },
                RichTextSpan::plain(" and [[Wiki Target|custom alias]] and [[Hub Index]]"),
            ],
        );
        add_block(
            &mut doc_a,
            "a-b2",
            BlockKind::EmbedDoc {
                target_doc_id: "doc-c".to_owned(),
                style: EmbedDocStyle::Card,
            },
            Vec::new(),
        );

        // Doc B: links back to Doc A via [[Hub Index]] inside a StickyNote on the Edgeless canvas!
        let mut doc_b = empty_doc("ws-1", "doc-b", "Architecture");
        add_element(
            &mut doc_b,
            "b-sticky",
            ElementKind::StickyNote {
                text: "Back to [[Hub Index]]".to_owned(),
                color: StickyColor::Yellow,
                tilted: false,
            },
        );

        // Doc C: embedded by Doc A, has no outgoing links
        let doc_c = empty_doc("ws-1", "doc-c", "Embedded Spec");

        // Doc D: target of [[Wiki Target]] from Doc A (indexed AFTER Doc A to verify dynamic resolution!)
        let doc_d = empty_doc("ws-1", "doc-d", "Wiki Target");

        // Doc E: completely disconnected orphan document
        let doc_e = empty_doc("ws-1", "doc-e", "Lonely Island");

        // Direct extraction unit check
        let mut titles = HashMap::new();
        titles.insert(normalize_title_key("Wiki Target"), "doc-d".to_owned());
        titles.insert(normalize_title_key("Hub Index"), "doc-a".to_owned());
        let extracted_a = extract_doc_links(&doc_a, &titles);
        assert!(extracted_a.iter().any(|l| l.target_doc_id.as_deref() == Some("doc-b") && l.kind == LinkEdgeKind::DocRef));
        assert!(extracted_a.iter().any(|l| l.target_doc_id.as_deref() == Some("doc-c") && l.kind == LinkEdgeKind::EmbedDoc));
        assert!(extracted_a.iter().any(|l| l.target_doc_id.as_deref() == Some("doc-d") && l.is_wiki_link));

        for d in [doc_a, doc_b, doc_c, doc_d, doc_e] {
            let bundle = DocBundle::from_doc(d);
            storage.save_doc_bundle(&bundle).expect("save doc");
            reindex_doc(storage.conn(), &bundle).expect("reindex doc");
        }

        // Outgoing links from Doc A -> B, C, D (self-link excluded!)
        let outgoing_a =
            get_outgoing_links(storage.conn(), "ws-1", "doc-a").expect("outgoing doc-a");
        assert_eq!(outgoing_a.len(), 3);
        let target_ids: Vec<&str> = outgoing_a
            .iter()
            .map(|o| o.target_doc_id.as_str())
            .collect();
        assert!(target_ids.contains(&"doc-b"));
        assert!(target_ids.contains(&"doc-c"));
        assert!(target_ids.contains(&"doc-d"));

        // Backlinks to Doc D (resolved dynamically via [[Wiki Target]])
        let backlinks_d = get_backlinks(storage.conn(), "ws-1", "doc-d").expect("backlinks doc-d");
        assert_eq!(backlinks_d.len(), 1);
        assert_eq!(backlinks_d[0].source_doc_id, "doc-a");
        assert_eq!(backlinks_d[0].source_title, "Hub Index");
        assert_eq!(backlinks_d[0].block_id.as_deref(), Some("a-b1"));
        assert_eq!(backlinks_d[0].kind, LinkEdgeKind::DocRef);

        // Backlinks to Doc C (via EmbedDoc)
        let backlinks_c = get_backlinks(storage.conn(), "ws-1", "doc-c").expect("backlinks doc-c");
        assert_eq!(backlinks_c.len(), 1);
        assert_eq!(backlinks_c[0].kind, LinkEdgeKind::EmbedDoc);

        // Backlinks to Doc A (via Edgeless sticky note in Doc B)
        let backlinks_a = get_backlinks(storage.conn(), "ws-1", "doc-a").expect("backlinks doc-a");
        assert_eq!(backlinks_a.len(), 1);
        assert_eq!(backlinks_a[0].source_doc_id, "doc-b");
        assert_eq!(backlinks_a[0].block_id, None);

        // Full LinkGraph & orphan detection
        let report =
            build_link_graph_report(storage.conn(), "ws-1").expect("build link graph report");
        assert_eq!(report.graph.nodes.len(), 5);
        assert_eq!(report.graph.edges.len(), 4);
        assert_eq!(report.orphan_doc_ids, vec!["doc-e".to_owned()]);

        let node_by_id: HashMap<&str, _> = report
            .graph
            .nodes
            .iter()
            .map(|n| (n.doc_id.as_str(), n))
            .collect();
        assert_eq!((node_by_id["doc-a"].in_degree, node_by_id["doc-a"].out_degree), (1, 3));
        assert_eq!((node_by_id["doc-b"].in_degree, node_by_id["doc-b"].out_degree), (1, 1));
        assert_eq!((node_by_id["doc-c"].in_degree, node_by_id["doc-c"].out_degree), (1, 0));
        assert_eq!((node_by_id["doc-d"].in_degree, node_by_id["doc-d"].out_degree), (1, 0));
        assert_eq!((node_by_id["doc-e"].in_degree, node_by_id["doc-e"].out_degree), (0, 0));
        assert!(is_orphan_node(node_by_id["doc-e"]));
        assert!(!is_orphan_node(node_by_id["doc-a"]));

        // Graph degree sum invariant: sum(in) == sum(out) == edges.len()
        let sum_in: u32 = report.graph.nodes.iter().map(|n| n.in_degree).sum();
        let sum_out: u32 = report.graph.nodes.iter().map(|n| n.out_degree).sum();
        assert_eq!(sum_in as usize, report.graph.edges.len());
        assert_eq!(sum_out as usize, report.graph.edges.len());

        // Removing Doc A immediately clears its outgoing links & Doc D's backlink
        remove_doc(storage.conn(), "doc-a").expect("remove doc-a");
        assert!(
            get_backlinks(storage.conn(), "ws-1", "doc-d")
                .expect("backlinks d after del")
                .is_empty()
        );
        let graph_after = build_link_graph(storage.conn(), "ws-1").expect("graph after del");
        assert_eq!(graph_after.nodes.len(), 4);
        assert_eq!(graph_after.edges.len(), 0);
        assert_eq!(orphan_doc_ids(&graph_after).len(), 4);
    }

    #[test]
    fn cross_workspace_isolation_and_pagination() {
        let storage = Storage::open_in_memory().expect("open");
        storage.upsert_workspace(&make_workspace("ws-1")).expect("ws-1");
        storage.upsert_workspace(&make_workspace("ws-2")).expect("ws-2");
        SearchIndex::init(storage.conn()).expect("init");

        let d1a = empty_doc("ws-1", "w1-a", "Nebula Guide One");
        let d1b = empty_doc("ws-1", "w1-b", "Nebula Guide Two");
        let d1c = empty_doc("ws-1", "w1-c", "Nebula Guide Three");
        let d2a = empty_doc("ws-2", "w2-a", "Nebula Secret Other Workspace");

        for d in [d1a, d1b, d1c, d2a] {
            reindex_doc(storage.conn(), &DocBundle::from_doc(d)).expect("reindex");
        }

        let ws1_hits = search(storage.conn(), "ws-1", "Nebula", 10).expect("ws-1 search");
        assert_eq!(ws1_hits.len(), 3);
        assert!(ws1_hits.iter().all(|h| h.doc_id.starts_with("w1-")));

        let ws2_hits = search(storage.conn(), "ws-2", "Nebula", 10).expect("ws-2 search");
        assert_eq!(ws2_hits.len(), 1);
        assert_eq!(ws2_hits[0].doc_id, "w2-a");

        // Pagination via offset + limit
        let page2 = search_with_query(
            storage.conn(),
            "ws-1",
            &SearchQuery {
                query: "Nebula".to_owned(),
                limit: Some(1),
                offset: Some(1),
                ..SearchQuery::default()
            },
        )
        .expect("page 2");
        assert_eq!(page2.len(), 1);
        assert_eq!(page2[0].doc_id, ws1_hits[1].doc_id);
    }

    #[test]
    fn links_work_from_storage_fallback_and_rich_sources_table_mindmap_database() {
        let storage = Storage::open_in_memory().expect("open");
        storage.upsert_workspace(&make_workspace("ws-1")).expect("ws-1");
        SearchIndex::init(storage.conn()).expect("init");

        let mut src = empty_doc("ws-1", "doc-src", "Source Hub");
        add_block(
            &mut src,
            "b-table",
            BlockKind::SimpleTable {
                headers: false,
                rows: vec![vec![vec![RichTextSpan::plain("Links to [[Target Table]]")]]],
                alignments: vec![TextAlign::Left],
            },
            Vec::new(),
        );
        add_element(
            &mut src,
            "el-mm",
            ElementKind::Mindmap {
                layout: MindmapLayout::Right,
                style: MindmapStyle::Two,
                root: Box::new(MindmapNode {
                    id: "r".to_owned(),
                    text: "Root".to_owned(),
                    collapsed: false,
                    color: None,
                    children: vec![MindmapNode {
                        id: "c1".to_owned(),
                        text: "Jump to [[Target Mindmap]]".to_owned(),
                        collapsed: false,
                        color: None,
                        children: Vec::new(),
                    }],
                }),
            },
        );
        add_block(
            &mut src,
            "b-db",
            BlockKind::Database {
                database_id: "db-links".to_owned(),
            },
            Vec::new(),
        );

        let now = Utc::now();
        let mut cells = HashMap::new();
        cells.insert(
            "c1".to_owned(),
            DbCellValue::Text("Reference [[Target Database]]".to_owned()),
        );
        let db = DatabaseModel {
            id: "db-links".to_owned(),
            workspace_id: "ws-1".to_owned(),
            doc_id: "doc-src".to_owned(),
            title: "Links DB".to_owned(),
            columns: vec![DbColumn {
                id: "c1".to_owned(),
                name: "Ref".to_owned(),
                column_type: DbColumnType::Text,
                width: 180.0,
            }],
            rows: vec![DbRow {
                id: "r1".to_owned(),
                doc_id: None,
                cells,
                order: 0,
                created_at: now,
                updated_at: now,
            }],
            views: Vec::new(),
            active_view_id: String::new(),
            created_at: now,
            updated_at: now,
        };

        let t_table = empty_doc("ws-1", "doc-t-table", "Target Table");
        let t_mm = empty_doc("ws-1", "doc-t-mm", "Target Mindmap");
        let t_db = empty_doc("ws-1", "doc-t-db", "Target Database");
        let mut trashed = empty_doc("ws-1", "doc-trashed", "Trashed Target");
        trashed.meta.trashed = true;

        // Save directly to `la-storage` WITHOUT calling `reindex_doc` / `reindex_workspace`!
        storage
            .save_doc_bundle(&DocBundle::new(src.clone(), vec![db]))
            .expect("save src");
        for d in [&t_table, &t_mm, &t_db, &trashed] {
            storage.save_doc(d).expect("save target");
        }

        let outgoing = get_outgoing_links(storage.conn(), "ws-1", "doc-src").expect("fallback out");
        assert_eq!(outgoing.len(), 3);
        let targets: Vec<&str> = outgoing.iter().map(|o| o.target_doc_id.as_str()).collect();
        assert!(targets.contains(&"doc-t-table"));
        assert!(targets.contains(&"doc-t-mm"));
        assert!(targets.contains(&"doc-t-db"));

        // Trashed doc is excluded from LinkGraph
        let graph = build_link_graph(storage.conn(), "ws-1").expect("fallback graph");
        assert_eq!(graph.nodes.len(), 4);
        assert_eq!(graph.edges.len(), 3);
        assert!(!graph.nodes.iter().any(|n| n.doc_id == "doc-trashed"));

        // Pure in-memory helpers also agree
        let mem_graph = build_link_graph_from_docs(&[src, t_table, t_mm, trashed]);
        assert_eq!(mem_graph.nodes.len(), 3);
        assert_eq!(mem_graph.edges.len(), 2);
    }
}
