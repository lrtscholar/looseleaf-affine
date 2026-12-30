use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, TimeZone, Utc};
use la_model::{
    Block, BlockKind, Collection, CollectionRule, CustomPropertyValue, DatabaseModel, DbCellValue,
    DbColumn, DbColumnType, DbFilter, DbGroupBy, DbRow, DbSort, DbView, DbViewKind, Doc, DocMeta,
    DocMode, FilterMethod, FilterValue, GroupByParams, NumberFormat, OrderByParams, PaperStock,
    QueriedDatabaseView, RichTextSpan, RuleField, SelectOption, SortDirection, TextMarks, Viewport,
};

use crate::{
    DatabaseQueryOptions, QueryError, blocks_to_database, database_to_blocks, evaluate_collection,
    evaluate_collection_view, group_docs, matches_rule, query_database_view,
    query_database_view_with_options, sort_docs, try_query_database_view,
};

fn utc(year: i32, month: u32, day: u32, hour: u32, min: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, hour, min, 0)
        .single()
        .expect("valid utc timestamp")
}

fn make_doc(id: &str, title: &str, created_at: DateTime<Utc>, updated_at: DateTime<Utc>) -> Doc {
    Doc {
        id: id.to_string(),
        workspace_id: "ws-1".to_string(),
        meta: DocMeta {
            title: title.to_string(),
            icon: None,
            cover_blob_hash: None,
            primary_mode: DocMode::Page,
            paper_stock: Some(PaperStock::Paper),
            full_width: Some(false),
            tags: Vec::new(),
            folder_id: None,
            favorite: false,
            is_template: false,
            is_journal: false,
            journal_date: None,
            trashed: false,
            trashed_at: None,
            properties: BTreeMap::new(),
            created_at,
            updated_at,
        },
        root_block_ids: Vec::new(),
        blocks: BTreeMap::new(),
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: 1,
    }
}

fn make_collection(id: &str, rules: Vec<CollectionRule>) -> Collection {
    let now = utc(2026, 6, 15, 12, 0);
    Collection {
        id: id.to_string(),
        workspace_id: "ws-1".to_string(),
        name: "Test Collection".to_string(),
        icon: None,
        allow_list: Vec::new(),
        rules,
        match_all: true,
        group_by: None,
        order_by: None,
        created_at: now,
        updated_at: now,
    }
}

#[test]
fn all_11_date_filter_methods_work_accurately() {
    // Reference "now": Wednesday, 2026-05-20 12:00:00 UTC (Q2, May, ISO week Mon May 18..Sun May 24)
    let now = utc(2026, 5, 20, 12, 0);

    let d_today = make_doc("d0", "Today", utc(2026, 5, 20, 9, 0), now);
    let d_2d = make_doc("d2", "2d ago", utc(2026, 5, 18, 15, 0), now);
    let d_5d = make_doc("d5", "5d ago", utc(2026, 5, 15, 12, 0), now);
    let d_10d = make_doc("d10", "10d ago", utc(2026, 5, 10, 12, 0), now);
    let d_25d = make_doc("d25", "25d ago", utc(2026, 4, 25, 12, 0), now);
    let d_q1 = make_doc("dq1", "Q1", utc(2026, 2, 10, 12, 0), now);
    let d_prev_yr = make_doc("dy", "PrevYear", utc(2025, 12, 31, 23, 0), now);
    let d_future = make_doc("df", "Future", utc(2026, 6, 1, 12, 0), now);

    // 1. After
    let r_after = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::After,
        value: Some(FilterValue::Date("2026-05-15".into())),
    };
    assert!(matches_rule(&d_today, &r_after, now));
    assert!(matches_rule(&d_2d, &r_after, now));
    assert!(!matches_rule(&d_5d, &r_after, now)); // same day is NOT strictly after

    // 2. Before
    let r_before = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::Before,
        value: Some(FilterValue::Date("2026-05-15".into())),
    };
    assert!(matches_rule(&d_10d, &r_before, now));
    assert!(!matches_rule(&d_5d, &r_before, now)); // same day is NOT strictly before
    assert!(!matches_rule(&d_2d, &r_before, now));

    // 3. Between
    let r_between = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::Between,
        value: Some(FilterValue::DateRange {
            start: "2026-05-10".into(),
            end: "2026-05-18".into(),
        }),
    };
    assert!(matches_rule(&d_10d, &r_between, now));
    assert!(matches_rule(&d_5d, &r_between, now));
    assert!(matches_rule(&d_2d, &r_between, now));
    assert!(!matches_rule(&d_today, &r_between, now));
    assert!(!matches_rule(&d_25d, &r_between, now));

    // 4. Last3Days
    let r_3d = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::Last3Days,
        value: None,
    };
    assert!(matches_rule(&d_today, &r_3d, now));
    assert!(matches_rule(&d_2d, &r_3d, now));
    assert!(!matches_rule(&d_5d, &r_3d, now));
    assert!(!matches_rule(&d_future, &r_3d, now));

    // 5. Last7Days
    let r_7d = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::Last7Days,
        value: None,
    };
    assert!(matches_rule(&d_5d, &r_7d, now));
    assert!(!matches_rule(&d_10d, &r_7d, now));

    // 6. Last15Days
    let r_15d = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::Last15Days,
        value: None,
    };
    assert!(matches_rule(&d_10d, &r_15d, now));
    assert!(!matches_rule(&d_25d, &r_15d, now));

    // 7. Last30Days
    let r_30d = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::Last30Days,
        value: None,
    };
    assert!(matches_rule(&d_25d, &r_30d, now));
    assert!(!matches_rule(&d_q1, &r_30d, now));

    // 8. ThisWeek (ISO Mon May 18 .. Sun May 24)
    let r_week = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::ThisWeek,
        value: None,
    };
    assert!(matches_rule(&d_today, &r_week, now));
    assert!(matches_rule(&d_2d, &r_week, now)); // Mon May 18
    assert!(!matches_rule(&d_5d, &r_week, now)); // Fri May 15 (prev week)

    // 9. ThisMonth (May 2026)
    let r_month = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::ThisMonth,
        value: None,
    };
    assert!(matches_rule(&d_10d, &r_month, now));
    assert!(!matches_rule(&d_25d, &r_month, now)); // April 25

    // 10. ThisQuarter (Q2: Apr–Jun 2026)
    let r_quarter = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::ThisQuarter,
        value: None,
    };
    assert!(matches_rule(&d_25d, &r_quarter, now)); // April is Q2
    assert!(matches_rule(&d_future, &r_quarter, now)); // June is Q2
    assert!(!matches_rule(&d_q1, &r_quarter, now)); // Feb is Q1

    // 11. ThisYear (2026)
    let r_year = CollectionRule {
        field: RuleField::CreatedAt,
        method: FilterMethod::ThisYear,
        value: None,
    };
    assert!(matches_rule(&d_q1, &r_year, now));
    assert!(!matches_rule(&d_prev_yr, &r_year, now));
}

#[test]
fn all_remaining_18_filter_methods_on_tags_text_numbers_booleans() {
    let now = utc(2026, 5, 20, 12, 0);
    let mut doc = make_doc("d1", "Looseleaf Architecture Guide", now, now);
    doc.meta.tags = vec!["rust".into(), "design".into(), "local-first".into()];
    doc.meta.favorite = true;
    doc.meta
        .properties
        .insert("score".into(), CustomPropertyValue::Number(42.5));
    doc.meta
        .properties
        .insert("owner".into(), CustomPropertyValue::Text("Alice".into()));
    doc.meta
        .properties
        .insert("empty_note".into(), CustomPropertyValue::Text("   ".into()));

    // Set membership (4)
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Tags,
            method: FilterMethod::IncludeAll,
            value: Some(FilterValue::Strings(vec!["rust".into(), "design".into()])),
        },
        now,
    ));
    assert!(!matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Tags,
            method: FilterMethod::IncludeAll,
            value: Some(FilterValue::Strings(vec!["rust".into(), "cloud".into()])),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Tags,
            method: FilterMethod::IncludeAnyOf,
            value: Some(FilterValue::Strings(vec!["cloud".into(), "rust".into()])),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Tags,
            method: FilterMethod::NotIncludeAll,
            value: Some(FilterValue::Strings(vec!["rust".into(), "cloud".into()])),
        },
        now,
    ));
    assert!(!matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Tags,
            method: FilterMethod::NotIncludeAll,
            value: Some(FilterValue::Strings(vec!["rust".into(), "design".into()])),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Tags,
            method: FilterMethod::NotIncludeAnyOf,
            value: Some(FilterValue::Strings(vec!["cloud".into(), "saas".into()])),
        },
        now,
    ));
    assert!(!matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Tags,
            method: FilterMethod::NotIncludeAnyOf,
            value: Some(FilterValue::Strings(vec!["rust".into(), "saas".into()])),
        },
        now,
    ));

    // Equality & emptiness (4)
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Favorite,
            method: FilterMethod::Is,
            value: Some(FilterValue::Bool(true)),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Favorite,
            method: FilterMethod::IsNot,
            value: Some(FilterValue::Bool(false)),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::CustomProperty {
                property_id: "empty_note".into(),
            },
            method: FilterMethod::IsEmpty,
            value: None,
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::CustomProperty {
                property_id: "owner".into(),
            },
            method: FilterMethod::IsNotEmpty,
            value: None,
        },
        now,
    ));

    // Numeric comparisons (6)
    let score_field = RuleField::CustomProperty {
        property_id: "score".into(),
    };
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: score_field.clone(),
            method: FilterMethod::Eq,
            value: Some(FilterValue::Number(42.5)),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: score_field.clone(),
            method: FilterMethod::Neq,
            value: Some(FilterValue::Number(10.0)),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: score_field.clone(),
            method: FilterMethod::Gt,
            value: Some(FilterValue::Number(42.0)),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: score_field.clone(),
            method: FilterMethod::Lt,
            value: Some(FilterValue::Number(50.0)),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: score_field.clone(),
            method: FilterMethod::Gte,
            value: Some(FilterValue::Number(42.5)),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: score_field,
            method: FilterMethod::Lte,
            value: Some(FilterValue::Number(42.5)),
        },
        now,
    ));

    // String comparisons (4)
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Title,
            method: FilterMethod::Contains,
            value: Some(FilterValue::String("architecture".into())),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Title,
            method: FilterMethod::NotContains,
            value: Some(FilterValue::String("deprecated".into())),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Title,
            method: FilterMethod::StartsWith,
            value: Some(FilterValue::String("looseleaf".into())),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::Title,
            method: FilterMethod::EndsWith,
            value: Some(FilterValue::String("guide".into())),
        },
        now,
    ));
}

#[test]
fn system_fields_and_aliases_including_trash_template_pagewidth_edgelesstheme() {
    let now = utc(2026, 5, 20, 12, 0);
    let mut doc = make_doc("d1", "Canvas Template", now, now);
    doc.meta.primary_mode = DocMode::Edgeless;
    doc.meta.is_template = true;
    doc.meta.is_journal = true;
    doc.meta.journal_date = Some("2026-05-20".into());
    doc.meta.full_width = Some(true);
    doc.meta.paper_stock = Some(PaperStock::DotGrid);

    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::PrimaryMode,
            method: FilterMethod::Is,
            value: Some(FilterValue::String("edgeless".into())),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::CustomProperty {
                property_id: "template".into(),
            },
            method: FilterMethod::Is,
            value: Some(FilterValue::Bool(true)),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::CustomProperty {
                property_id: "pageWidth".into(),
            },
            method: FilterMethod::Is,
            value: Some(FilterValue::String("full".into())),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::CustomProperty {
                property_id: "edgelessTheme".into(),
            },
            method: FilterMethod::Is,
            value: Some(FilterValue::String("dot-grid".into())),
        },
        now,
    ));
    assert!(matches_rule(
        &doc,
        &CollectionRule {
            field: RuleField::JournalDate,
            method: FilterMethod::Last3Days,
            value: None,
        },
        now,
    ));
}

#[test]
fn evaluate_collection_combines_allow_list_rules_backlinks_and_excludes_trash() {
    let now = utc(2026, 5, 20, 12, 0);

    let mut d1 = make_doc("d1", "Pinned Doc", now, now);
    d1.meta.tags = vec!["other".into()];

    let mut d2 = make_doc("d2", "Rust Design", now, now);
    d2.meta.tags = vec!["rust".into()];
    // Add an outbound link from d2 -> d1 so d1 has a backlink
    d2.blocks.insert(
        "b1".into(),
        Block {
            id: "b1".into(),
            parent_id: None,
            kind: BlockKind::Paragraph,
            content: vec![RichTextSpan {
                text: "See Pinned".into(),
                marks: TextMarks {
                    doc_ref: Some("d1".into()),
                    ..TextMarks::default()
                },
            }],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
    );
    d2.root_block_ids.push("b1".into());

    let mut d3_trashed = make_doc("d3", "Deleted Rust", now, now);
    d3_trashed.meta.tags = vec!["rust".into()];
    d3_trashed.meta.trashed = true;

    let docs = vec![d1, d2, d3_trashed];

    // Standard collection: excludes trashed d3, includes pinned d1 + rule-matched d2
    let mut col = make_collection(
        "c1",
        vec![CollectionRule {
            field: RuleField::Tags,
            method: FilterMethod::IncludeAnyOf,
            value: Some(FilterValue::Strings(vec!["rust".into()])),
        }],
    );
    col.allow_list = vec!["d1".into()];

    let matched = evaluate_collection(&docs, &col, now);
    let ids: Vec<&str> = matched.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, vec!["d1", "d2"]);

    // Explicit trash collection includes trashed d3
    let trash_col = make_collection(
        "c-trash",
        vec![CollectionRule {
            field: RuleField::CustomProperty {
                property_id: "trash".into(),
            },
            method: FilterMethod::Is,
            value: Some(FilterValue::Bool(true)),
        }],
    );
    let trashed_only = evaluate_collection(&docs, &trash_col, now);
    assert_eq!(trashed_only.len(), 1);
    assert_eq!(trashed_only[0].id, "d3");

    // Backlinks rule matches d1 (linked from d2)
    let bl_col = make_collection(
        "c-bl",
        vec![CollectionRule {
            field: RuleField::HasBacklinks,
            method: FilterMethod::Is,
            value: Some(FilterValue::Bool(true)),
        }],
    );
    let linked = evaluate_collection(&docs, &bl_col, now);
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].id, "d1");

    // Evaluate grouped wire view
    let mut grouped_col = col.clone();
    grouped_col.group_by = Some(GroupByParams {
        field: RuleField::PrimaryMode,
        direction: SortDirection::Asc,
    });
    let view = evaluate_collection_view(&docs, &grouped_col, now);
    assert_eq!(view.total_docs, 2);
    assert_eq!(view.groups.len(), 1);
    assert_eq!(view.groups[0].key, "page");
}

#[test]
fn sort_and_group_docs_for_all_docs_view() {
    let mut d1 = make_doc("d1", "Zebra", utc(2026, 3, 1, 0, 0), utc(2026, 5, 1, 0, 0));
    d1.meta.tags = vec!["beta".into(), "alpha".into()];
    d1.meta.primary_mode = DocMode::Edgeless;

    let mut d2 = make_doc("d2", "Alpha", utc(2026, 5, 1, 0, 0), utc(2026, 5, 2, 0, 0));
    d2.meta.tags = vec!["alpha".into()];

    let d3 = make_doc("d3", "Middle", utc(2026, 4, 1, 0, 0), utc(2026, 5, 3, 0, 0));

    let refs = vec![&d1, &d2, &d3];

    let by_title = sort_docs(
        &refs,
        &OrderByParams {
            field: RuleField::Title,
            direction: SortDirection::Asc,
        },
    );
    assert_eq!(
        by_title.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
        vec!["d2", "d3", "d1"]
    );

    let by_created_desc = sort_docs(
        &refs,
        &OrderByParams {
            field: RuleField::CreatedAt,
            direction: SortDirection::Desc,
        },
    );
    assert_eq!(
        by_created_desc
            .iter()
            .map(|d| d.id.as_str())
            .collect::<Vec<_>>(),
        vec!["d2", "d3", "d1"]
    );

    // Group by tags fans out multi-tag docs and puts untagged last
    let by_tags = group_docs(
        &refs,
        &GroupByParams {
            field: RuleField::Tags,
            direction: SortDirection::Asc,
        },
    );
    assert_eq!(by_tags.len(), 3);
    assert_eq!(by_tags[0].key, "alpha");
    assert_eq!(by_tags[0].docs.len(), 2);
    assert_eq!(by_tags[1].key, "beta");
    assert_eq!(by_tags[1].docs.len(), 1);
    assert_eq!(by_tags[2].key, "__untagged__");
    assert_eq!(by_tags[2].label, "Untagged");
    assert_eq!(by_tags[2].docs.len(), 1);
}

fn sample_database() -> DatabaseModel {
    let now = utc(2026, 5, 20, 12, 0);
    let columns = vec![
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
                        id: "doing".into(),
                        label: "In Progress".into(),
                        color: "tangerine".into(),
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
            id: "c-points".into(),
            name: "Points".into(),
            column_type: DbColumnType::Number {
                format: NumberFormat::Plain,
            },
            width: 100.0,
        },
        DbColumn {
            id: "c-tags".into(),
            name: "Labels".into(),
            column_type: DbColumnType::MultiSelect {
                options: vec![
                    SelectOption {
                        id: "rust".into(),
                        label: "Rust".into(),
                        color: "tomato".into(),
                    },
                    SelectOption {
                        id: "ui".into(),
                        label: "UI".into(),
                        color: "grape".into(),
                    },
                ],
            },
            width: 160.0,
        },
        DbColumn {
            id: "c-due".into(),
            name: "Due".into(),
            column_type: DbColumnType::Date,
            width: 140.0,
        },
        DbColumn {
            id: "c-done".into(),
            name: "Done".into(),
            column_type: DbColumnType::Checkbox,
            width: 80.0,
        },
    ];

    let row = |id: &str,
               title: &str,
               status: Option<&str>,
               pts: f64,
               tags: Vec<&str>,
               due: Option<&str>,
               done: bool,
               order: i64| DbRow {
        id: id.into(),
        doc_id: None,
        cells: HashMap::from([
            ("c-title".into(), DbCellValue::Text(title.into())),
            (
                "c-status".into(),
                DbCellValue::Select(status.map(ToString::to_string)),
            ),
            ("c-points".into(), DbCellValue::Number(pts)),
            (
                "c-tags".into(),
                DbCellValue::MultiSelect(tags.into_iter().map(ToString::to_string).collect()),
            ),
            (
                "c-due".into(),
                match due {
                    Some(d) => DbCellValue::Date {
                        start: d.into(),
                        end: None,
                        include_time: false,
                    },
                    None => DbCellValue::Empty,
                },
            ),
            ("c-done".into(), DbCellValue::Checkbox(done)),
        ]),
        order,
        created_at: now,
        updated_at: now,
    };

    let rows = vec![
        row("r1", "Write query engine", Some("doing"), 8.0, vec!["rust"], Some("2026-05-20"), false, 0),
        row("r2", "Style paper cards", Some("todo"), 3.0, vec!["ui"], Some("2026-05-22"), false, 1),
        row("r3", "Ship markdown parser", Some("done"), 5.0, vec!["rust", "ui"], Some("2026-05-20"), true, 2),
        row("r4", "Unassigned backlog item", None, 2.0, vec![], None, false, 3),
    ];

    let views = vec![
        DbView {
            id: "v-table".into(),
            name: "All Tasks".into(),
            kind: DbViewKind::Table,
            filters: vec![DbFilter {
                column_id: "c-points".into(),
                method: FilterMethod::Gte,
                value: Some(FilterValue::Number(3.0)),
            }],
            sorts: vec![
                DbSort {
                    column_id: "c-status".into(),
                    direction: SortDirection::Asc,
                },
                DbSort {
                    column_id: "c-points".into(),
                    direction: SortDirection::Desc,
                },
            ],
            group_by: None,
            hidden_column_ids: vec!["c-done".into()],
            column_widths: BTreeMap::new(),
            date_column_id: None,
            cover_column_id: None,
        },
        DbView {
            id: "v-kanban".into(),
            name: "Board".into(),
            kind: DbViewKind::Kanban,
            filters: Vec::new(),
            sorts: vec![DbSort {
                column_id: "c-points".into(),
                direction: SortDirection::Desc,
            }],
            group_by: Some(DbGroupBy {
                column_id: "c-status".into(),
                direction: SortDirection::Asc,
                hide_empty: false,
            }),
            hidden_column_ids: Vec::new(),
            column_widths: BTreeMap::new(),
            date_column_id: None,
            cover_column_id: None,
        },
        DbView {
            id: "v-calendar".into(),
            name: "Schedule".into(),
            kind: DbViewKind::Calendar,
            filters: Vec::new(),
            sorts: Vec::new(),
            group_by: None,
            hidden_column_ids: Vec::new(),
            column_widths: BTreeMap::new(),
            date_column_id: Some("c-due".into()),
            cover_column_id: None,
        },
        DbView {
            id: "v-table-grouped".into(),
            name: "By Label".into(),
            kind: DbViewKind::Table,
            filters: Vec::new(),
            sorts: Vec::new(),
            group_by: Some(DbGroupBy {
                column_id: "c-tags".into(),
                direction: SortDirection::Asc,
                hide_empty: false,
            }),
            hidden_column_ids: Vec::new(),
            column_widths: BTreeMap::new(),
            date_column_id: None,
            cover_column_id: None,
        },
    ];

    DatabaseModel {
        id: "db-1".into(),
        workspace_id: "ws-1".into(),
        doc_id: "doc-1".into(),
        title: "Sprint Board".into(),
        columns,
        rows,
        views,
        active_view_id: "v-table".into(),
        created_at: now,
        updated_at: now,
    }
}

#[test]
fn database_table_filter_search_multisort_and_hidden_columns() {
    let db = sample_database();
    let now = utc(2026, 5, 20, 12, 0);

    // Points >= 3 filters out r4 (2.0); sorted by Status option order (todo, doing, done)
    let res = query_database_view(&db, "v-table", None, now);
    assert_eq!(res.total_rows, 3);
    assert!(!res.visible_column_ids.contains(&"c-done".to_string()));
    assert_eq!(res.groups.len(), 1);
    let ids: Vec<&str> = res.groups[0].rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, vec!["r2", "r1", "r3"]);

    // Free-text search matches across cell text and resolved Select option label ("In Progress")
    let search_res = query_database_view(&db, "v-table", Some("query progress"), now);
    assert_eq!(search_res.total_rows, 1);
    assert_eq!(search_res.groups[0].rows[0].id, "r1");

    // Wire conversion into QueriedDatabaseView
    let wire: QueriedDatabaseView = search_res.into();
    assert_eq!(wire.database_id, "db-1");
    assert_eq!(wire.total_rows, 1);

    // Strict lookup errors on missing view
    let err = try_query_database_view(&db, "missing-view", None, now, &DatabaseQueryOptions::default());
    assert_eq!(err, Err(QueryError::ViewNotFound("missing-view".into())));
}

#[test]
fn database_kanban_lanes_include_no_status_and_multiselect_fanout() {
    let db = sample_database();
    let now = utc(2026, 5, 20, 12, 0);

    let kanban = query_database_view(&db, "v-kanban", None, now);
    assert_eq!(kanban.view_kind, DbViewKind::Kanban);
    assert_eq!(kanban.total_rows, 4);
    let keys: Vec<&str> = kanban.groups.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(keys, vec!["todo", "doing", "done", "__no_status__"]);
    assert_eq!(kanban.groups[3].label, "No Status");
    assert_eq!(kanban.groups[3].rows.len(), 1);
    assert_eq!(kanban.groups[3].rows[0].id, "r4");

    // Grouped Table by MultiSelect column fans out r3 into both "rust" and "ui"
    let grouped = query_database_view(&db, "v-table-grouped", None, now);
    assert_eq!(grouped.total_rows, 4);
    assert_eq!(grouped.groups[0].key, "rust");
    assert_eq!(grouped.groups[0].rows.len(), 2); // r1, r3
    assert_eq!(grouped.groups[1].key, "ui");
    assert_eq!(grouped.groups[1].rows.len(), 2); // r2, r3
    assert_eq!(grouped.groups[2].key, "__no_status__");
    assert_eq!(grouped.groups[2].rows.len(), 1); // r4
}

#[test]
fn database_calendar_bucketing_respects_first_day_of_week() {
    let db = sample_database();
    let now = utc(2026, 5, 20, 12, 0);

    // Sunday start (0): Wed 2026-05-20 belongs to week starting Sun 2026-05-17
    let cal_sun = query_database_view_with_options(
        &db,
        "v-calendar",
        None,
        now,
        &DatabaseQueryOptions {
            first_day_of_week: 0,
        },
    );
    assert_eq!(cal_sun.total_rows, 4);
    assert_eq!(cal_sun.groups.len(), 3); // 2026-05-20, 2026-05-22, __no_date__
    assert_eq!(cal_sun.groups[0].key, "2026-05-20");
    assert_eq!(cal_sun.groups[0].rows.len(), 2);
    assert_eq!(cal_sun.groups[1].key, "2026-05-22");
    assert_eq!(cal_sun.groups[2].key, "__no_date__");
    assert_eq!(cal_sun.calendar_weeks.len(), 1);
    assert_eq!(cal_sun.calendar_weeks[0].week_start, "2026-05-17");
    assert_eq!(cal_sun.calendar_weeks[0].days.len(), 7);
    assert_eq!(cal_sun.calendar_weeks[0].days[0], "2026-05-17");
    assert_eq!(cal_sun.calendar_weeks[0].days[6], "2026-05-23");

    // Monday start (1): Wed 2026-05-20 belongs to week starting Mon 2026-05-18
    let cal_mon = query_database_view_with_options(
        &db,
        "v-calendar",
        None,
        now,
        &DatabaseQueryOptions {
            first_day_of_week: 1,
        },
    );
    assert_eq!(cal_mon.calendar_weeks[0].week_start, "2026-05-18");
    assert_eq!(cal_mon.calendar_weeks[0].days[0], "2026-05-18");
    assert_eq!(cal_mon.calendar_weeks[0].days[6], "2026-05-24");
}

#[test]
fn blocks_to_database_and_database_to_blocks_round_trip() {
    let now = utc(2026, 5, 20, 12, 0);
    let blocks = vec![
        Block {
            id: "b1".into(),
            parent_id: None,
            kind: BlockKind::TodoList {
                checked: false,
                collapsed: false,
            },
            content: vec![
                RichTextSpan::plain("Finish parser [high] "),
                RichTextSpan {
                    text: "@2026-05-25".into(),
                    marks: TextMarks {
                        date_ref: Some("2026-05-25".into()),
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
            kind: BlockKind::TodoList {
                checked: true,
                collapsed: false,
            },
            content: vec![RichTextSpan::plain("Review schema")],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
        Block {
            id: "b3".into(),
            parent_id: None,
            kind: BlockKind::Divider,
            content: Vec::new(),
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        },
    ];

    let db = blocks_to_database(&blocks, "Release Tasks");
    assert_eq!(db.title, "Release Tasks");
    assert_eq!(db.columns.len(), 5);
    assert_eq!(db.views.len(), 3);
    assert_eq!(db.rows.len(), 2); // Divider skipped

    // Verify all 3 generated views (Table, Kanban, Calendar) execute cleanly
    let table = query_database_view(&db, "view-table", None, now);
    assert_eq!(table.total_rows, 2);
    let kanban = query_database_view(&db, "view-kanban", None, now);
    assert_eq!(kanban.groups[0].key, "todo");
    assert_eq!(kanban.groups[0].rows.len(), 1);
    assert_eq!(kanban.groups[2].key, "done");
    assert_eq!(kanban.groups[2].rows.len(), 1);
    let calendar = query_database_view(&db, "view-calendar", None, now);
    assert_eq!(calendar.groups[0].key, "2026-05-25");
    assert_eq!(calendar.groups[0].rows.len(), 1);

    // Convert back to blocks
    let restored = database_to_blocks(&db);
    assert_eq!(restored.len(), 3); // Heading + 2 TodoList items
    assert!(matches!(
        restored[0].kind,
        BlockKind::Heading { level: 2, .. }
    ));
    assert_eq!(restored[0].content[0].text, "Release Tasks");
    assert!(matches!(
        restored[1].kind,
        BlockKind::TodoList { checked: false, .. }
    ));
    assert!(restored[1].content.iter().any(|s| s.marks.date_ref.as_deref() == Some("2026-05-25")));
    assert!(matches!(
        restored[2].kind,
        BlockKind::TodoList { checked: true, .. }
    ));
    assert_eq!(restored[2].content[0].text, "Review schema");
}

#[test]
fn collection_or_logic_empty_rules_and_custom_property_sorting() {
    let now = utc(2026, 5, 20, 12, 0);

    let mut d1 = make_doc("d1", "Doc One", now, now);
    d1.meta.favorite = true;
    d1.meta
        .properties
        .insert("priority".into(), CustomPropertyValue::Number(2.0));

    let mut d2 = make_doc("d2", "Doc Two", now, now);
    d2.meta.is_journal = true;
    d2.meta
        .properties
        .insert("priority".into(), CustomPropertyValue::Number(1.0));

    let d3 = make_doc("d3", "Doc Three", now, now); // missing priority

    let docs = vec![d1, d2, d3];

    // OR logic: favorite OR is_journal
    let mut or_col = make_collection(
        "c-or",
        vec![
            CollectionRule {
                field: RuleField::Favorite,
                method: FilterMethod::Is,
                value: Some(FilterValue::Bool(true)),
            },
            CollectionRule {
                field: RuleField::IsJournal,
                method: FilterMethod::Is,
                value: Some(FilterValue::Bool(true)),
            },
        ],
    );
    or_col.match_all = false;
    let or_res = evaluate_collection(&docs, &or_col, now);
    assert_eq!(
        or_res.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
        vec!["d1", "d2"]
    );

    // Empty rules & empty allow_list matches zero docs (manual-only collection)
    let empty_col = make_collection("c-empty", vec![]);
    assert!(evaluate_collection(&docs, &empty_col, now).is_empty());

    // Sorting by numeric custom property places missing values last in both Asc and Desc
    let refs: Vec<&Doc> = docs.iter().collect();
    let asc = sort_docs(
        &refs,
        &OrderByParams {
            field: RuleField::CustomProperty {
                property_id: "priority".into(),
            },
            direction: SortDirection::Asc,
        },
    );
    assert_eq!(
        asc.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
        vec!["d2", "d1", "d3"]
    );
    let desc = sort_docs(
        &refs,
        &OrderByParams {
            field: RuleField::CustomProperty {
                property_id: "priority".into(),
            },
            direction: SortDirection::Desc,
        },
    );
    assert_eq!(
        desc.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
        vec!["d1", "d2", "d3"]
    );
}

#[test]
fn database_kanban_by_checkbox_hide_empty_and_implicit_timestamp_progress_link_filters() {
    let now = utc(2026, 5, 20, 12, 0);
    let mut db = sample_database();
    db.columns.push(DbColumn {
        id: "c-progress".into(),
        name: "Progress".into(),
        column_type: DbColumnType::Progress,
        width: 110.0,
    });
    db.columns.push(DbColumn {
        id: "c-link".into(),
        name: "Spec".into(),
        column_type: DbColumnType::Link,
        width: 180.0,
    });
    db.columns.push(DbColumn {
        id: "c-created".into(),
        name: "Created".into(),
        column_type: DbColumnType::CreatedTime,
        width: 150.0,
    });

    db.rows[0]
        .cells
        .insert("c-progress".into(), DbCellValue::Progress(80));
    db.rows[0].cells.insert(
        "c-link".into(),
        DbCellValue::Link {
            url: "https://example.org/spec".into(),
            title: Some("Design Spec".into()),
        },
    );
    db.rows[1]
        .cells
        .insert("c-progress".into(), DbCellValue::Progress(20));

    db.views.push(DbView {
        id: "v-kanban-cb".into(),
        name: "By Done".into(),
        kind: DbViewKind::Kanban,
        filters: Vec::new(),
        sorts: Vec::new(),
        group_by: Some(DbGroupBy {
            column_id: "c-done".into(),
            direction: SortDirection::Desc,
            hide_empty: true,
        }),
        hidden_column_ids: Vec::new(),
        column_widths: BTreeMap::new(),
        date_column_id: None,
        cover_column_id: None,
    });
    db.views.push(DbView {
        id: "v-progress".into(),
        name: "High Progress".into(),
        kind: DbViewKind::List,
        filters: vec![
            DbFilter {
                column_id: "c-progress".into(),
                method: FilterMethod::Gte,
                value: Some(FilterValue::Number(50.0)),
            },
            DbFilter {
                column_id: "c-link".into(),
                method: FilterMethod::Contains,
                value: Some(FilterValue::String("spec".into())),
            },
            DbFilter {
                column_id: "c-created".into(),
                method: FilterMethod::ThisMonth,
                value: None,
            },
        ],
        sorts: Vec::new(),
        group_by: None,
        hidden_column_ids: Vec::new(),
        column_widths: BTreeMap::new(),
        date_column_id: None,
        cover_column_id: None,
    });

    let cb = query_database_view(&db, "v-kanban-cb", None, now);
    assert_eq!(cb.groups.len(), 2); // hide_empty drops empty No Status lane
    assert_eq!(cb.groups[0].key, "true");
    assert_eq!(cb.groups[0].rows.len(), 1);
    assert_eq!(cb.groups[1].key, "false");
    assert_eq!(cb.groups[1].rows.len(), 3);

    let prog = query_database_view(&db, "v-progress", None, now);
    assert_eq!(prog.total_rows, 1);
    assert_eq!(prog.groups[0].rows[0].id, "r1");
}
