//! Unit and deterministic property-style tests for `LamportClock`, `OpId`, fractional keys,
//! `DocOpLog`, merge semilattice laws, cycle-free block trees, and snapshot compaction equivalence.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{DateTime, Duration as ChronoDuration, TimeZone, Utc};
use la_crdt::{
    CrdtError, CrdtOp, DbViewMetaPatch, DocOpLog, LamportClock, MaterializedState, OpId, OpPayload,
    initial_key, is_valid_position_key, key_after, key_before, key_between, keys_between,
};
use la_model::{
    BlockKind, CustomPropertyValue, DbCellValue, DbColumn, DbColumnType, DbFilter, DbGroupBy,
    DbSort, DbView, DbViewKind, DocMode, EdgelessElement, ElementKind, FilterMethod, FilterValue,
    NumberFormat, PaperStock, RichTextSpan, SelectOption, SortDirection, StickyColor, Viewport,
    XYWH,
};

/// Simple deterministic SplitMix64 PRNG so property tests are 100% reproducible.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9E37_79B9_7F4A_7C15))
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, upper: usize) -> usize {
        usize::try_from(self.next_u64() % (upper as u64)).expect("fits usize")
    }

    fn bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }

    fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.range(i + 1);
            slice.swap(i, j);
        }
    }
}

fn ts(secs: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(1_700_000_000 + secs, 0)
        .single()
        .expect("valid timestamp")
}

fn assert_tree_invariants(state: &MaterializedState) {
    let doc = &state.doc;
    let mut visited = BTreeSet::new();
    let mut stack: Vec<(Option<String>, String)> = doc
        .root_block_ids
        .iter()
        .map(|id| (None, id.clone()))
        .collect();

    while let Some((expected_parent, id)) = stack.pop() {
        assert!(
            visited.insert(id.clone()),
            "duplicate or cyclic visit of block {id}"
        );
        let block = doc
            .blocks
            .get(&id)
            .unwrap_or_else(|| panic!("missing block {id} referenced in tree"));
        assert_eq!(
            block.parent_id, expected_parent,
            "parent_id mismatch for block {id}"
        );
        for child_id in &block.children {
            stack.push((Some(id.clone()), child_id.clone()));
        }
    }

    assert_eq!(
        visited.len(),
        doc.blocks.len(),
        "unreachable orphan blocks present in doc.blocks"
    );
}

// =============================================================================
// 1. LamportClock & OpId Total Order
// =============================================================================

#[test]
fn op_id_total_ordering_and_lamport_clock_laws() {
    let a = OpId::new(1, "alice", 1);
    let b = OpId::new(1, "bob", 1);
    let c = OpId::new(2, "alice", 1);
    let d = OpId::new(2, "alice", 2);
    assert!(a < b);
    assert!(b < c);
    assert!(c < d);
    assert_eq!(a.to_string(), "1:alice:1");

    let mut c1 = LamportClock::new();
    let mut c2 = LamportClock::new();
    let mut c3 = LamportClock::new();

    let id1 = c1.tick("alice");
    assert_eq!(id1, OpId::new(1, "alice", 1));
    let id2 = c2.tick("bob");
    let id3 = c2.tick("bob");
    assert_eq!(id2, OpId::new(1, "bob", 1));
    assert_eq!(id3, OpId::new(2, "bob", 2));

    c1.observe(&id3);
    assert_eq!(c1.time(), 2);
    assert_eq!(c1.actor_seq("bob"), 2);
    let id4 = c1.tick("alice");
    assert_eq!(id4, OpId::new(3, "alice", 2));

    c3.tick("carol");

    // Commutativity, associativity, idempotency of LamportClock::merge
    let mut ab = c1.clone();
    ab.merge(&c2);
    let mut ba = c2.clone();
    ba.merge(&c1);
    assert_eq!(ab, ba);

    let mut ab_c = ab.clone();
    ab_c.merge(&c3);
    let mut bc = c2.clone();
    bc.merge(&c3);
    let mut a_bc = c1.clone();
    a_bc.merge(&bc);
    assert_eq!(ab_c, a_bc);

    let mut idem = ab_c.clone();
    idem.merge(&ab_c);
    assert_eq!(idem, ab_c);
}

// =============================================================================
// 2. Fractional Positional Keys
// =============================================================================

#[test]
fn fractional_keys_strict_ordering_and_validation() {
    let mid = initial_key();
    assert!(is_valid_position_key(&mid));
    assert!(!is_valid_position_key(""));
    assert!(!is_valid_position_key("a0"));
    assert!(!is_valid_position_key("a-b"));

    assert!(matches!(
        key_between(Some("b"), Some("a")),
        Err(CrdtError::InvalidPositionOrder { .. })
    ));
    assert!(matches!(
        key_between(Some("a"), Some("a")),
        Err(CrdtError::InvalidPositionOrder { .. })
    ));
    assert!(matches!(
        key_between(Some("a0"), None),
        Err(CrdtError::InvalidPositionKey(_))
    ));

    // Stress left-biased, right-biased, and alternating subdivisions (600 steps total).
    let mut left = key_before(&mid).expect("key_before");
    let mut right = key_after(&mid).expect("key_after");
    assert!(left < mid && mid < right);

    for i in 0..200 {
        let next = key_between(Some(&left), Some(&right)).expect("midpoint");
        assert!(is_valid_position_key(&next));
        assert!(left < next && next < right);
        if i % 2 == 0 {
            left = next;
        } else {
            right = next;
        }
    }

    let mut edge_left = "1".to_string();
    for _ in 0..100 {
        let before = key_before(&edge_left).expect("before");
        assert!(is_valid_position_key(&before));
        assert!(before < edge_left);
        edge_left = before;
    }

    let mut edge_right = "z".to_string();
    for _ in 0..100 {
        let after = key_after(&edge_right).expect("after");
        assert!(is_valid_position_key(&after));
        assert!(edge_right < after);
        edge_right = after;
    }

    let batch = keys_between(None, None, 128).expect("batch");
    assert_eq!(batch.len(), 128);
    for w in batch.windows(2) {
        assert!(w[0] < w[1]);
        assert!(is_valid_position_key(&w[0]));
        assert!(is_valid_position_key(&w[1]));
    }
}

// =============================================================================
// 3. Domain Coverage: Metadata, Blocks, Canvas, Databases
// =============================================================================

#[test]
fn doc_metadata_concurrent_non_conflicting_and_conflicting_merge() {
    let mut a = DocOpLog::with_created_at("ws-1", "doc-1", ts(0));
    let mut b = DocOpLog::with_created_at("ws-1", "doc-1", ts(0));

    a.record_local_at(
        "alice",
        ts(10),
        OpPayload::SetDocTitle {
            title: "Alice Title".into(),
        },
    );
    a.record_local_at(
        "alice",
        ts(11),
        OpPayload::SetDocMode {
            mode: DocMode::Edgeless,
        },
    );
    a.record_local_at(
        "alice",
        ts(12),
        OpPayload::SetDocPaperStock {
            paper_stock: Some(PaperStock::DotGrid),
        },
    );
    a.record_local_at("alice", ts(13), OpPayload::AddDocTag { tag: "rust".into() });
    a.record_local_at(
        "alice",
        ts(14),
        OpPayload::SetDocCustomProperty {
            property_id: "priority".into(),
            value: Some(CustomPropertyValue::Number(1.0)),
        },
    );
    a.record_local_at("alice", ts(15), OpPayload::SetDocFavorite { favorite: true });

    // Bob concurrently edits title (at clock 1, actor "bob" > "alice"), icon, cover, tags, template, trash
    b.record_local_at(
        "bob",
        ts(10),
        OpPayload::SetDocTitle {
            title: "Bob Title".into(),
        },
    );
    b.record_local_at(
        "bob",
        ts(11),
        OpPayload::SetDocIcon {
            icon: Some("notebook".into()),
        },
    );
    b.record_local_at(
        "bob",
        ts(12),
        OpPayload::SetDocCover {
            cover_blob_hash: Some("deadbeef".into()),
        },
    );
    b.record_local_at("bob", ts(13), OpPayload::AddDocTag { tag: "crdt".into() });
    b.record_local_at(
        "bob",
        ts(14),
        OpPayload::SetDocTemplate { is_template: true },
    );
    b.record_local_at(
        "bob",
        ts(15),
        OpPayload::SetDocTrash {
            trashed: true,
            trashed_at: Some(ts(15)),
        },
    );
    b.record_local_at(
        "bob",
        ts(16),
        OpPayload::SetDocCustomProperty {
            property_id: "owner".into(),
            value: Some(CustomPropertyValue::Text("Bob".into())),
        },
    );

    let mut ab = a.clone();
    ab.merge(&b);
    let mut ba = b.clone();
    ba.merge(&a);

    let doc_ab = ab.materialize_doc();
    let doc_ba = ba.materialize_doc();
    assert_eq!(doc_ab, doc_ba);

    // At clock=1, "bob" > "alice" deterministically wins title
    assert_eq!(doc_ab.meta.title, "Bob Title");
    // Non-conflicting fields from both actors survive
    assert_eq!(doc_ab.meta.primary_mode, DocMode::Edgeless);
    assert_eq!(doc_ab.meta.paper_stock, Some(PaperStock::DotGrid));
    assert_eq!(doc_ab.meta.icon.as_deref(), Some("notebook"));
    assert_eq!(doc_ab.meta.cover_blob_hash.as_deref(), Some("deadbeef"));
    assert_eq!(doc_ab.meta.tags, vec!["crdt".to_string(), "rust".to_string()]);
    assert!(doc_ab.meta.favorite);
    assert!(doc_ab.meta.is_template);
    assert!(doc_ab.meta.trashed);
    assert_eq!(doc_ab.meta.trashed_at, Some(ts(15)));
    assert_eq!(doc_ab.meta.properties.len(), 2);
}

#[test]
fn block_tree_cycle_freedom_ancestor_inversion_and_tombstones() {
    // Part A: Concurrent cross-reparenting cycle (A -> B vs B -> A)
    let mut base = DocOpLog::with_created_at("ws-1", "doc-tree", ts(0));
    base.record_local_at(
        "init",
        ts(1),
        OpPayload::InsertBlock {
            block_id: "A".into(),
            parent_id: None,
            position: "M".into(),
            kind: Box::new(BlockKind::Paragraph),
            content: vec![RichTextSpan::plain("Block A")],
        },
    );
    base.record_local_at(
        "init",
        ts(2),
        OpPayload::InsertBlock {
            block_id: "B".into(),
            parent_id: None,
            position: "V".into(),
            kind: Box::new(BlockKind::Paragraph),
            content: vec![RichTextSpan::plain("Block B")],
        },
    );

    let mut r1 = base.clone();
    let mut r2 = base.clone();

    // r1 moves A under B; r2 concurrently moves B under A
    r1.record_local_at(
        "alice",
        ts(3),
        OpPayload::MoveBlock {
            block_id: "A".into(),
            new_parent_id: Some("B".into()),
            position: "V".into(),
        },
    );
    r2.record_local_at(
        "bob",
        ts(3),
        OpPayload::MoveBlock {
            block_id: "B".into(),
            new_parent_id: Some("A".into()),
            position: "V".into(),
        },
    );

    let mut m12 = r1.clone();
    m12.merge(&r2);
    let mut m21 = r2.clone();
    m21.merge(&r1);

    let s12 = m12.materialize();
    let s21 = m21.materialize();
    assert_eq!(s12, s21);
    assert_tree_invariants(&s12);
    assert_eq!(s12.doc.blocks.len(), 2);
    // alice's op (clock 3, "alice") applies first -> A under B; bob's cycle move is safely ignored.
    assert_eq!(s12.doc.root_block_ids, vec!["B".to_string()]);
    assert_eq!(s12.doc.blocks["B"].children, vec!["A".to_string()]);

    // Part B: Ancestor inversion followed by reorder & compaction!
    // Insert(A, root), Insert(B, A), Move(B, root), Move(A, B), Move(B, root, "z")
    let mut inv = DocOpLog::with_created_at("ws-1", "doc-inv", ts(0));
    inv.record_local_at(
        "a",
        ts(1),
        OpPayload::InsertBlock {
            block_id: "A".into(),
            parent_id: None,
            position: "a".into(),
            kind: Box::new(BlockKind::Paragraph),
            content: vec![RichTextSpan::plain("A")],
        },
    );
    inv.record_local_at(
        "a",
        ts(2),
        OpPayload::InsertBlock {
            block_id: "B".into(),
            parent_id: Some("A".into()),
            position: "a".into(),
            kind: Box::new(BlockKind::Paragraph),
            content: vec![RichTextSpan::plain("B")],
        },
    );
    inv.record_local_at(
        "a",
        ts(3),
        OpPayload::MoveBlock {
            block_id: "B".into(),
            new_parent_id: None,
            position: "b".into(),
        },
    );
    inv.record_local_at(
        "a",
        ts(4),
        OpPayload::MoveBlock {
            block_id: "A".into(),
            new_parent_id: Some("B".into()),
            position: "a".into(),
        },
    );
    inv.record_local_at(
        "a",
        ts(5),
        OpPayload::MoveBlock {
            block_id: "B".into(),
            new_parent_id: None,
            position: "z".into(),
        },
    );

    let before = inv.materialize();
    assert_tree_invariants(&before);
    assert_eq!(before.doc.root_block_ids, vec!["B".to_string()]);
    assert_eq!(before.doc.blocks["B"].children, vec!["A".to_string()]);

    inv.compact();
    let after = inv.materialize();
    assert_tree_invariants(&after);
    assert_eq!(before, after);

    // Part C: Deleting parent hides non-rescued children, while rescuing a child to root keeps it alive.
    let mut del_a = inv.clone();
    let mut del_b = inv.clone();
    del_a.record_local_at(
        "alice",
        ts(10),
        OpPayload::DeleteBlock {
            block_id: "B".into(),
        },
    );
    // Without rescuing A, A is hidden under tombstoned B.
    let hidden = del_a.materialize();
    assert_tree_invariants(&hidden);
    assert!(hidden.doc.blocks.is_empty());

    // Concurrently Bob moves A to root!
    del_b.record_local_at(
        "bob",
        ts(10),
        OpPayload::MoveBlock {
            block_id: "A".into(),
            new_parent_id: None,
            position: "M".into(),
        },
    );
    del_a.merge(&del_b);
    let rescued = del_a.materialize();
    assert_tree_invariants(&rescued);
    assert_eq!(rescued.doc.root_block_ids, vec!["A".to_string()]);
    assert!(!rescued.doc.blocks.contains_key("B"));
}

#[test]
fn edgeless_canvas_and_database_concurrent_granular_merges() {
    let mut a = DocOpLog::with_created_at("ws-1", "doc-full", ts(0));

    // Seed an element and a database
    let sticky = EdgelessElement {
        id: "el-1".into(),
        xywh: XYWH::new(10.0, 20.0, 200.0, 160.0),
        rotate: 0.0,
        z_index: 1,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::StickyNote {
            text: "Initial".into(),
            color: StickyColor::Yellow,
            tilted: true,
        },
        created_at: ts(1),
        updated_at: ts(1),
    };
    a.record_local_at("init", ts(1), OpPayload::from_element(&sticky));

    a.record_local_at(
        "init",
        ts(2),
        OpPayload::CreateDatabase {
            database_id: "db-1".into(),
            title: "Tasks".into(),
            active_view_id: "view-1".into(),
        },
    );
    a.record_local_at(
        "init",
        ts(3),
        OpPayload::CreateDbColumn {
            database_id: "db-1".into(),
            column: Box::new(DbColumn {
                id: "col-title".into(),
                name: "Task".into(),
                column_type: DbColumnType::Title,
                width: 240.0,
            }),
            position: "M".into(),
        },
    );
    a.record_local_at(
        "init",
        ts(4),
        OpPayload::CreateDbColumn {
            database_id: "db-1".into(),
            column: Box::new(DbColumn {
                id: "col-status".into(),
                name: "Status".into(),
                column_type: DbColumnType::Select {
                    options: vec![SelectOption {
                        id: "opt-done".into(),
                        label: "Done".into(),
                        color: "green".into(),
                    }],
                },
                width: 160.0,
            }),
            position: "V".into(),
        },
    );
    a.record_local_at(
        "init",
        ts(5),
        OpPayload::CreateDbRow {
            database_id: "db-1".into(),
            row_id: "row-1".into(),
            doc_id: None,
            order: 0,
            cells: BTreeMap::from([(
                "col-title".into(),
                DbCellValue::Text("Ship CRDT".into()),
            )]),
        },
    );
    a.record_local_at(
        "init",
        ts(6),
        OpPayload::CreateDbView {
            database_id: "db-1".into(),
            view: Box::new(DbView {
                id: "view-1".into(),
                name: "All Tasks".into(),
                kind: DbViewKind::Table,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            }),
            position: "V".into(),
        },
    );

    let mut b = a.clone();

    // Actor A: moves element, sets z_index, updates filters, updates row cell col-status
    a.record_local_at(
        "alice",
        ts(10),
        OpPayload::UpdateElementGeometry {
            element_id: "el-1".into(),
            xywh: XYWH::new(100.0, 200.0, 220.0, 180.0),
            rotate: 5.0,
        },
    );
    a.record_local_at(
        "alice",
        ts(11),
        OpPayload::UpdateElementZIndex {
            element_id: "el-1".into(),
            z_index: 42,
        },
    );
    a.record_local_at(
        "alice",
        ts(12),
        OpPayload::SetDbViewFilters {
            database_id: "db-1".into(),
            view_id: "view-1".into(),
            filters: vec![DbFilter {
                column_id: "col-status".into(),
                method: FilterMethod::Is,
                value: Some(FilterValue::String("opt-done".into())),
            }],
        },
    );
    a.record_local_at(
        "alice",
        ts(13),
        OpPayload::SetDbCell {
            database_id: "db-1".into(),
            row_id: "row-1".into(),
            column_id: "col-status".into(),
            value: DbCellValue::Select(Some("opt-done".into())),
        },
    );

    // Actor B concurrently: updates sticky props, locks element, sets sorts & group_by, renames db
    b.record_local_at(
        "bob",
        ts(10),
        OpPayload::UpdateElementKind {
            element_id: "el-1".into(),
            kind: Box::new(ElementKind::StickyNote {
                text: "Updated by Bob".into(),
                color: StickyColor::Pink,
                tilted: false,
            }),
        },
    );
    b.record_local_at(
        "bob",
        ts(11),
        OpPayload::UpdateElementLocked {
            element_id: "el-1".into(),
            locked: true,
        },
    );
    b.record_local_at(
        "bob",
        ts(12),
        OpPayload::SetDbViewSorts {
            database_id: "db-1".into(),
            view_id: "view-1".into(),
            sorts: vec![DbSort {
                column_id: "col-title".into(),
                direction: SortDirection::Desc,
            }],
        },
    );
    b.record_local_at(
        "bob",
        ts(13),
        OpPayload::SetDbViewGroupBy {
            database_id: "db-1".into(),
            view_id: "view-1".into(),
            group_by: Some(DbGroupBy {
                column_id: "col-status".into(),
                direction: SortDirection::Asc,
                hide_empty: true,
            }),
        },
    );
    b.record_local_at(
        "bob",
        ts(14),
        OpPayload::UpdateDatabaseTitle {
            database_id: "db-1".into(),
            title: "Sprint Board".into(),
        },
    );

    let mut ab = a.clone();
    ab.merge(&b);
    let mut ba = b.clone();
    ba.merge(&a);

    let state = ab.materialize();
    assert_eq!(state, ba.materialize());

    // Canvas element preserved ALL concurrent independent register edits!
    let el = &state.doc.elements["el-1"];
    assert_eq!(el.xywh, XYWH::new(100.0, 200.0, 220.0, 180.0));
    assert_eq!(el.rotate, 5.0);
    assert_eq!(el.z_index, 42);
    assert!(el.locked);
    assert_eq!(
        el.kind,
        ElementKind::StickyNote {
            text: "Updated by Bob".into(),
            color: StickyColor::Pink,
            tilted: false,
        }
    );

    // Database preserved ALL concurrent independent register edits!
    let db = &state.databases["db-1"];
    assert_eq!(db.title, "Sprint Board");
    assert_eq!(db.columns.len(), 2);
    assert_eq!(db.rows.len(), 1);
    assert_eq!(
        db.rows[0].cells.get("col-status"),
        Some(&DbCellValue::Select(Some("opt-done".into())))
    );
    assert_eq!(db.views[0].filters.len(), 1);
    assert_eq!(db.views[0].sorts.len(), 1);
    assert!(db.views[0].group_by.is_some());
}

#[test]
fn apply_remote_deduplication_doc_mismatch_and_ops_since() {
    let mut a = DocOpLog::with_created_at("ws-1", "doc-a", ts(0));
    let mut b = DocOpLog::with_created_at("ws-1", "doc-a", ts(0));
    let mut wrong = DocOpLog::with_created_at("ws-1", "doc-other", ts(0));

    let op1 = a.record_local_at("alice", ts(1), OpPayload::SetDocTitle { title: "v1".into() });
    let op2 = a.record_local_at("alice", ts(2), OpPayload::SetDocTitle { title: "v2".into() });
    let op_wrong = wrong.record_local_at("x", ts(3), OpPayload::SetDocTitle { title: "bad".into() });

    assert!(b.apply_remote(op1.clone()));
    assert!(!b.apply_remote(op1.clone())); // idempotent deduplication
    assert!(b.contains_op(&op1.id));
    assert!(!b.apply_remote(op_wrong.clone()));
    assert!(matches!(
        b.try_apply_remote(op_wrong),
        Err(CrdtError::DocIdMismatch { .. })
    ));
    assert!(matches!(
        b.try_merge(&wrong),
        Err(CrdtError::DocIdMismatch { .. })
    ));

    let delta = a.ops_since(&op1.id);
    assert_eq!(delta, vec![op2.clone()]);
    assert!(b.apply_remote(op2));
    assert_eq!(a.materialize(), b.materialize());
}

// =============================================================================
// 4. Snapshot Compaction Reduction & Equivalence
// =============================================================================

#[test]
fn compaction_collapses_superseded_updates_and_preserves_exact_state() {
    let mut log = DocOpLog::with_created_at("ws-1", "doc-compact", ts(0));

    // 100 title updates
    for i in 0..100 {
        log.record_local_at(
            "alice",
            ts(i + 1),
            OpPayload::SetDocTitle {
                title: format!("Title #{i}"),
            },
        );
    }

    // 1 live block edited 100 times + 1 block created, edited 50 times, then deleted
    log.record_local_at(
        "alice",
        ts(200),
        OpPayload::InsertBlock {
            block_id: "b-live".into(),
            parent_id: None,
            position: "M".into(),
            kind: Box::new(BlockKind::Paragraph),
            content: vec![RichTextSpan::plain("init")],
        },
    );
    for i in 0..100 {
        log.record_local_at(
            "alice",
            ts(201 + i),
            OpPayload::UpdateBlockContent {
                block_id: "b-live".into(),
                content: vec![RichTextSpan::plain(format!("revision {i}"))],
            },
        );
    }
    log.record_local_at(
        "alice",
        ts(350),
        OpPayload::InsertBlock {
            block_id: "b-dead".into(),
            parent_id: None,
            position: "V".into(),
            kind: Box::new(BlockKind::Quote),
            content: vec![RichTextSpan::plain("ephemeral")],
        },
    );
    for i in 0..50 {
        log.record_local_at(
            "alice",
            ts(351 + i),
            OpPayload::UpdateBlockContent {
                block_id: "b-dead".into(),
                content: vec![RichTextSpan::plain(format!("dead {i}"))],
            },
        );
    }
    log.record_local_at(
        "alice",
        ts(410),
        OpPayload::DeleteBlock {
            block_id: "b-dead".into(),
        },
    );

    // 1 canvas element dragged 100 times + 1 deleted element
    log.record_local_at(
        "alice",
        ts(500),
        OpPayload::AddElement {
            element_id: "el-live".into(),
            xywh: XYWH::new(0.0, 0.0, 100.0, 100.0),
            rotate: 0.0,
            z_index: 1,
            locked: false,
            opacity: 1.0,
            group_id: None,
            frame_id: None,
            kind: Box::new(ElementKind::StickyNote {
                text: "drag me".into(),
                color: StickyColor::Green,
                tilted: true,
            }),
        },
    );
    for i in 1..=100 {
        log.record_local_at(
            "alice",
            ts(500 + i),
            OpPayload::UpdateElementGeometry {
                element_id: "el-live".into(),
                xywh: XYWH::new(i as f64, (i * 2) as f64, 100.0, 100.0),
                rotate: 0.0,
            },
        );
    }

    // 1 database cell updated 100 times
    log.record_local_at(
        "alice",
        ts(700),
        OpPayload::CreateDatabase {
            database_id: "db-1".into(),
            title: "Metrics".into(),
            active_view_id: "v-1".into(),
        },
    );
    log.record_local_at(
        "alice",
        ts(701),
        OpPayload::CreateDbColumn {
            database_id: "db-1".into(),
            column: Box::new(DbColumn {
                id: "c-num".into(),
                name: "Count".into(),
                column_type: DbColumnType::Number {
                    format: NumberFormat::Plain,
                },
                width: 120.0,
            }),
            position: "V".into(),
        },
    );
    log.record_local_at(
        "alice",
        ts(702),
        OpPayload::CreateDbRow {
            database_id: "db-1".into(),
            row_id: "r-1".into(),
            doc_id: None,
            order: 0,
            cells: BTreeMap::new(),
        },
    );
    for i in 0..100 {
        log.record_local_at(
            "alice",
            ts(703 + i),
            OpPayload::SetDbCell {
                database_id: "db-1".into(),
                row_id: "r-1".into(),
                column_id: "c-num".into(),
                value: DbCellValue::Number(i as f64),
            },
        );
    }

    let before = log.materialize();
    let count_before = log.len();
    assert_eq!(count_before, 457);

    let stats = log.compact_with_stats();
    assert_eq!(stats.ops_before, 457);
    assert!(
        stats.ops_after <= 12,
        "expected drastic compaction, got {} ops",
        stats.ops_after
    );
    assert_eq!(stats.ops_removed, stats.ops_before - stats.ops_after);

    let after = log.materialize();
    assert_eq!(before, after);

    // Compaction is idempotent
    let stats_second = log.compact_with_stats();
    assert_eq!(stats_second.ops_removed, 0);
    assert_eq!(log.materialize(), before);
}

// =============================================================================
// 5. Randomized Property-Style Tests (Semilattice Laws & Compaction Safety)
// =============================================================================

fn generate_random_op(
    rng: &mut Rng,
    block_ids: &[&str],
    elem_ids: &[&str],
    col_ids: &[&str],
    row_ids: &[&str],
    view_ids: &[&str],
    step: usize,
) -> OpPayload {
    let pos_pool = ["5", "A", "H", "M", "V", "b", "k", "r", "y"];
    match rng.range(28) {
        0 => OpPayload::SetDocTitle {
            title: format!("Title-{step}-{}", rng.range(10)),
        },
        1 => OpPayload::SetDocMode {
            mode: if rng.bool() {
                DocMode::Page
            } else {
                DocMode::Edgeless
            },
        },
        2 => OpPayload::SetDocIcon {
            icon: if rng.bool() {
                Some(format!("icon-{}", rng.range(4)))
            } else {
                None
            },
        },
        3 => OpPayload::SetDocPaperStock {
            paper_stock: Some(match rng.range(4) {
                0 => PaperStock::Paper,
                1 => PaperStock::Graph,
                2 => PaperStock::DotGrid,
                _ => PaperStock::Kraft,
            }),
        },
        4 => OpPayload::AddDocTag {
            tag: format!("tag-{}", rng.range(5)),
        },
        5 => OpPayload::RemoveDocTag {
            tag: format!("tag-{}", rng.range(5)),
        },
        6 => OpPayload::SetDocTags {
            tags: (0..rng.range(4))
                .map(|_| format!("tag-{}", rng.range(5)))
                .collect(),
        },
        7 => OpPayload::SetDocCustomProperty {
            property_id: format!("prop-{}", rng.range(3)),
            value: if rng.bool() {
                Some(CustomPropertyValue::Text(format!("val-{step}")))
            } else {
                None
            },
        },
        8 => OpPayload::SetDocFavorite {
            favorite: rng.bool(),
        },
        9 => OpPayload::SetDocTrash {
            trashed: rng.bool(),
            trashed_at: if rng.bool() {
                Some(ts(step as i64))
            } else {
                None
            },
        },
        10 => OpPayload::SetDocViewport {
            viewport: Viewport {
                x: (rng.range(500) as f64) - 250.0,
                y: (rng.range(500) as f64) - 250.0,
                zoom: 0.5 + (rng.range(20) as f64) * 0.1,
            },
        },
        11 => {
            let b = block_ids[rng.range(block_ids.len())];
            let parent = if rng.bool() {
                Some(block_ids[rng.range(block_ids.len())].to_string())
            } else {
                None
            };
            OpPayload::InsertBlock {
                block_id: b.to_string(),
                parent_id: parent,
                position: pos_pool[rng.range(pos_pool.len())].to_string(),
                kind: Box::new(if rng.bool() {
                    BlockKind::Paragraph
                } else {
                    BlockKind::TodoList {
                        checked: rng.bool(),
                        collapsed: false,
                    }
                }),
                content: vec![RichTextSpan::plain(format!("init-{b}-{step}"))],
            }
        }
        12 => OpPayload::UpdateBlockContent {
            block_id: block_ids[rng.range(block_ids.len())].to_string(),
            content: vec![RichTextSpan::plain(format!("edit-{step}"))],
        },
        13 => OpPayload::UpdateBlockKind {
            block_id: block_ids[rng.range(block_ids.len())].to_string(),
            kind: Box::new(BlockKind::Heading {
                level: (rng.range(3) + 1) as u8,
                collapsed: rng.bool(),
            }),
        },
        14 | 15 => {
            // Higher frequency of MoveBlock to stress cycle-freedom and ancestor inversions!
            let b = block_ids[rng.range(block_ids.len())];
            let new_parent = if rng.range(3) == 0 {
                None
            } else {
                Some(block_ids[rng.range(block_ids.len())].to_string())
            };
            OpPayload::MoveBlock {
                block_id: b.to_string(),
                new_parent_id: new_parent,
                position: pos_pool[rng.range(pos_pool.len())].to_string(),
            }
        }
        16 => OpPayload::DeleteBlock {
            block_id: block_ids[rng.range(block_ids.len())].to_string(),
        },
        17 => OpPayload::AddElement {
            element_id: elem_ids[rng.range(elem_ids.len())].to_string(),
            xywh: XYWH::new(
                rng.range(400) as f64,
                rng.range(400) as f64,
                160.0,
                120.0,
            ),
            rotate: 0.0,
            z_index: rng.range(20) as i64,
            locked: rng.bool(),
            opacity: 1.0,
            group_id: None,
            frame_id: None,
            kind: Box::new(ElementKind::StickyNote {
                text: format!("sticky-{step}"),
                color: StickyColor::Blue,
                tilted: true,
            }),
        },
        18 => OpPayload::UpdateElementGeometry {
            element_id: elem_ids[rng.range(elem_ids.len())].to_string(),
            xywh: XYWH::new(rng.range(600) as f64, rng.range(600) as f64, 180.0, 90.0),
            rotate: (rng.range(360)) as f64,
        },
        19 => OpPayload::UpdateElementZIndex {
            element_id: elem_ids[rng.range(elem_ids.len())].to_string(),
            z_index: (rng.range(100) as i64) - 50,
        },
        20 => OpPayload::UpdateElementLocked {
            element_id: elem_ids[rng.range(elem_ids.len())].to_string(),
            locked: rng.bool(),
        },
        21 => OpPayload::DeleteElement {
            element_id: elem_ids[rng.range(elem_ids.len())].to_string(),
        },
        22 => OpPayload::CreateDbColumn {
            database_id: "db-main".into(),
            column: Box::new(DbColumn {
                id: col_ids[rng.range(col_ids.len())].to_string(),
                name: format!("Col-{step}"),
                column_type: DbColumnType::Text,
                width: 150.0 + (rng.range(100) as f64),
            }),
            position: pos_pool[rng.range(pos_pool.len())].to_string(),
        },
        23 => OpPayload::DeleteDbColumn {
            database_id: "db-main".into(),
            column_id: col_ids[rng.range(col_ids.len())].to_string(),
        },
        24 => OpPayload::CreateDbRow {
            database_id: "db-main".into(),
            row_id: row_ids[rng.range(row_ids.len())].to_string(),
            doc_id: None,
            order: (rng.range(20) as i64) - 10,
            cells: BTreeMap::from([(
                col_ids[rng.range(col_ids.len())].to_string(),
                DbCellValue::Text(format!("seed-{step}")),
            )]),
        },
        25 => OpPayload::SetDbCell {
            database_id: "db-main".into(),
            row_id: row_ids[rng.range(row_ids.len())].to_string(),
            column_id: col_ids[rng.range(col_ids.len())].to_string(),
            value: DbCellValue::Text(format!("cell-{step}")),
        },
        26 => OpPayload::SetDbViewFilters {
            database_id: "db-main".into(),
            view_id: view_ids[rng.range(view_ids.len())].to_string(),
            filters: vec![DbFilter {
                column_id: col_ids[rng.range(col_ids.len())].to_string(),
                method: FilterMethod::Contains,
                value: Some(FilterValue::String(format!("q-{step}"))),
            }],
        },
        _ => OpPayload::SetDbViewSorts {
            database_id: "db-main".into(),
            view_id: view_ids[rng.range(view_ids.len())].to_string(),
            sorts: vec![DbSort {
                column_id: col_ids[rng.range(col_ids.len())].to_string(),
                direction: if rng.bool() {
                    SortDirection::Asc
                } else {
                    SortDirection::Desc
                },
            }],
        },
    }
}

fn build_seeded_replicas(seed: u64) -> (DocOpLog, DocOpLog, DocOpLog, Rng) {
    let mut rng = Rng::new(seed);
    let mut base = DocOpLog::with_created_at("ws-prop", "doc-prop", ts(0));

    let block_ids = ["b0", "b1", "b2", "b3", "b4", "b5"];
    let elem_ids = ["e0", "e1", "e2"];
    let col_ids = ["c0", "c1", "c2"];
    let row_ids = ["r0", "r1", "r2"];
    let view_ids = ["v0", "v1"];

    // Seed initial blocks, db, and views so moves/edits/sorts collide heavily
    for (i, b) in block_ids.iter().enumerate() {
        base.record_local_at(
            "seed",
            ts(i as i64 + 1),
            OpPayload::InsertBlock {
                block_id: (*b).to_string(),
                parent_id: None,
                position: format!("{}", char::from(b'A' + (i as u8))),
                kind: Box::new(BlockKind::Paragraph),
                content: vec![RichTextSpan::plain(*b)],
            },
        );
    }
    base.record_local_at(
        "seed",
        ts(10),
        OpPayload::CreateDatabase {
            database_id: "db-main".into(),
            title: "Seed DB".into(),
            active_view_id: "v0".into(),
        },
    );
    for (i, v) in view_ids.iter().enumerate() {
        base.record_local_at(
            "seed",
            ts(11 + i as i64),
            OpPayload::CreateDbView {
                database_id: "db-main".into(),
                view: Box::new(DbView {
                    id: (*v).to_string(),
                    name: format!("View {i}"),
                    kind: DbViewKind::Table,
                    filters: Vec::new(),
                    sorts: Vec::new(),
                    group_by: None,
                    hidden_column_ids: Vec::new(),
                    column_widths: BTreeMap::new(),
                    date_column_id: None,
                    cover_column_id: None,
                }),
                position: format!("{}", char::from(b'M' + (i as u8))),
            },
        );
    }

    let mut a = base.clone();
    let mut b = base.clone();
    let mut c = base;

    for step in 0..35 {
        let p_a = generate_random_op(&mut rng, &block_ids, &elem_ids, &col_ids, &row_ids, &view_ids, step);
        let p_b = generate_random_op(&mut rng, &block_ids, &elem_ids, &col_ids, &row_ids, &view_ids, step + 100);
        let p_c = generate_random_op(&mut rng, &block_ids, &elem_ids, &col_ids, &row_ids, &view_ids, step + 200);
        // Deliberately introduce wall-clock skew across replicas to test timestamp determinism
        let ts_a = ts(50 + (rng.range(200) as i64));
        let ts_b = ts(50 + (rng.range(200) as i64));
        let ts_c = ts(50 + (rng.range(200) as i64));

        a.record_local_at("alice", ts_a, p_a);
        b.record_local_at("bob", ts_b, p_b);
        c.record_local_at("carol", ts_c, p_c);

        // Occasional partial sync mid-stream to create complex causal DAGs
        if step % 9 == 4 {
            let sync_op = a.ops().last().cloned();
            if let Some(op) = sync_op {
                b.apply_remote(op);
            }
        }
        if step % 11 == 5 {
            let sync_op = b.ops().last().cloned();
            if let Some(op) = sync_op {
                c.apply_remote(op);
            }
        }
    }

    (a, b, c, rng)
}

#[test]
fn prop_merge_commutativity_associativity_idempotency_and_permutation_invariance() {
    for seed in 1_u64..=60 {
        let (a, b, c, mut rng) = build_seeded_replicas(seed);

        // 1. Commutativity: merge(A, B) == merge(B, A)
        let mut ab = a.clone();
        ab.merge(&b);
        let mut ba = b.clone();
        ba.merge(&a);
        assert_eq!(ab, ba, "seed {seed}: merge(A,B) != merge(B,A)");
        let state_ab = ab.materialize();
        assert_eq!(state_ab, ba.materialize(), "seed {seed}: materialized AB != BA");
        assert_tree_invariants(&state_ab);

        // 2. Associativity: merge(merge(A, B), C) == merge(A, merge(B, C))
        let mut ab_c = ab.clone();
        ab_c.merge(&c);

        let mut bc = b.clone();
        bc.merge(&c);
        let mut a_bc = a.clone();
        a_bc.merge(&bc);

        assert_eq!(ab_c, a_bc, "seed {seed}: (A merge B) merge C != A merge (B merge C)");
        let final_state = ab_c.materialize();
        assert_eq!(final_state, a_bc.materialize());
        assert_tree_invariants(&final_state);

        // 3. Idempotency: merge(X, X) == X
        let mut idem = ab_c.clone();
        idem.merge(&ab_c);
        assert_eq!(idem, ab_c, "seed {seed}: merge not idempotent");

        // 4. Delivery-order permutation invariance via apply_remote
        let mut all_ops: Vec<CrdtOp> = ab_c.ops().cloned().collect();
        for _ in 0..3 {
            rng.shuffle(&mut all_ops);
            let mut permuted = DocOpLog::with_created_at("ws-prop", "doc-prop", ts(0));
            for op in &all_ops {
                permuted.apply_remote(op.clone());
            }
            assert_eq!(
                permuted.materialize(),
                final_state,
                "seed {seed}: shuffled apply_remote diverged"
            );
        }
    }
}

#[test]
fn prop_compaction_equivalence_idempotency_and_post_compaction_merge_safety() {
    for seed in 101_u64..=160 {
        let (a, b, c, _rng) = build_seeded_replicas(seed);

        let mut full = a.clone();
        full.merge(&b);
        full.merge(&c);
        let state_before = full.materialize();
        assert_tree_invariants(&state_before);

        // Compact full log -> exact state equivalence + idempotency
        let mut compacted_full = full.clone();
        compacted_full.compact();
        let state_after = compacted_full.materialize();
        assert_eq!(
            state_before, state_after,
            "seed {seed}: compaction altered materialized state"
        );
        assert_tree_invariants(&state_after);

        let compacted_once = compacted_full.clone();
        compacted_full.compact();
        assert_eq!(
            compacted_once, compacted_full,
            "seed {seed}: compact() not idempotent"
        );

        // Compact replica A BEFORE merging with uncompacted replica B!
        let mut ab_uncompacted = a.clone();
        ab_uncompacted.merge(&b);
        let expected_ab = ab_uncompacted.materialize();

        let mut a_compacted = a.clone();
        a_compacted.compact();
        assert_eq!(
            a.materialize(),
            a_compacted.materialize(),
            "seed {seed}: replica A compaction diverged"
        );

        let mut a_comp_then_b = a_compacted.clone();
        a_comp_then_b.merge(&b);
        assert_eq!(
            a_comp_then_b.materialize(),
            expected_ab,
            "seed {seed}: merge(compact(A), B) diverged"
        );

        let mut b_then_a_comp = b.clone();
        b_then_a_comp.merge(&a_compacted);
        assert_eq!(
            b_then_a_comp.materialize(),
            expected_ab,
            "seed {seed}: merge(B, compact(A)) diverged"
        );
    }
}

// =============================================================================
// 6. from_doc Seeding & Full JSON Round-Trip
// =============================================================================

#[test]
fn from_doc_and_json_roundtrip_preserve_state() {
    let mut log = DocOpLog::with_created_at("ws-1", "doc-rt", ts(0));
    log.record_local_at(
        "alice",
        ts(1),
        OpPayload::SetDocTitle {
            title: "Roundtrip Doc".into(),
        },
    );
    log.record_local_at(
        "alice",
        ts(2),
        OpPayload::SetDocJournal {
            is_journal: true,
            journal_date: Some("2026-12-30".into()),
        },
    );
    log.record_local_at(
        "alice",
        ts(3),
        OpPayload::SetDocFullWidth {
            full_width: Some(true),
        },
    );
    log.record_local_at(
        "alice",
        ts(4),
        OpPayload::SetDocFolder {
            folder_id: Some("folder-1".into()),
        },
    );
    log.record_local_at(
        "alice",
        ts(5),
        OpPayload::InsertBlock {
            block_id: "b1".into(),
            parent_id: None,
            position: "M".into(),
            kind: Box::new(BlockKind::Heading {
                level: 1,
                collapsed: false,
            }),
            content: vec![RichTextSpan::plain("Heading")],
        },
    );
    log.record_local_at(
        "alice",
        ts(6),
        OpPayload::InsertBlock {
            block_id: "b2".into(),
            parent_id: Some("b1".into()),
            position: "V".into(),
            kind: Box::new(BlockKind::Paragraph),
            content: vec![RichTextSpan::plain("Child")],
        },
    );
    log.record_local_at(
        "alice",
        ts(7),
        OpPayload::AddElement {
            element_id: "e1".into(),
            xywh: XYWH::new(1.0, 2.0, 300.0, 200.0),
            rotate: 12.5,
            z_index: 3,
            locked: false,
            opacity: 0.9,
            group_id: None,
            frame_id: None,
            kind: Box::new(ElementKind::StickyNote {
                text: "Note".into(),
                color: StickyColor::Orange,
                tilted: true,
            }),
        },
    );
    log.record_local_at(
        "alice",
        ts(8),
        OpPayload::UpdateElementOpacity {
            element_id: "e1".into(),
            opacity: 0.75,
        },
    );
    log.record_local_at(
        "alice",
        ts(9),
        OpPayload::UpdateElementContainer {
            element_id: "e1".into(),
            group_id: Some("g1".into()),
            frame_id: Some("f1".into()),
        },
    );
    log.record_local_at(
        "alice",
        ts(10),
        OpPayload::CreateDatabase {
            database_id: "db1".into(),
            title: "DB".into(),
            active_view_id: "v1".into(),
        },
    );
    log.record_local_at(
        "alice",
        ts(11),
        OpPayload::CreateDbView {
            database_id: "db1".into(),
            view: Box::new(DbView {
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
            }),
            position: "V".into(),
        },
    );
    log.record_local_at(
        "alice",
        ts(12),
        OpPayload::UpdateDbViewMeta {
            database_id: "db1".into(),
            view_id: "v1".into(),
            meta: Box::new(DbViewMetaPatch {
                name: "Board".into(),
                kind: DbViewKind::Kanban,
                hidden_column_ids: vec!["c2".into()],
                column_widths: BTreeMap::from([("c1".into(), 220.0)]),
                date_column_id: None,
                cover_column_id: None,
            }),
        },
    );
    log.record_local_at(
        "alice",
        ts(13),
        OpPayload::CreateDbRow {
            database_id: "db1".into(),
            row_id: "r1".into(),
            doc_id: None,
            order: 5,
            cells: BTreeMap::from([("c1".into(), DbCellValue::Checkbox(true))]),
        },
    );
    log.record_local_at(
        "alice",
        ts(14),
        OpPayload::DeleteDbCell {
            database_id: "db1".into(),
            row_id: "r1".into(),
            column_id: "c1".into(),
        },
    );

    // JSON round-trip of entire log
    let json = log.to_json().expect("serialize log");
    let decoded = DocOpLog::from_json(&json).expect("deserialize log");
    assert_eq!(log, decoded);

    // Verify camelCase wire formatting in serialized op JSON
    assert!(json.contains("\"docId\""));
    assert!(json.contains("\"workspaceId\""));
    assert!(json.contains("\"setDocTitle\""));

    // Verify from_doc reproduces identical materialized Doc & databases (modulo revision)
    let state = log.materialize();
    let dbs: Vec<_> = state.databases.values().cloned().collect();
    let reseeded = DocOpLog::from_doc(&state.doc, &dbs, "reseed");
    let reseeded_state = reseeded.materialize();
    assert_eq!(reseeded_state.doc.meta, state.doc.meta);
    assert_eq!(reseeded_state.doc.root_block_ids, state.doc.root_block_ids);
    assert_eq!(reseeded_state.doc.blocks, state.doc.blocks);
    assert_eq!(reseeded_state.doc.elements, state.doc.elements);
    assert_eq!(reseeded_state.doc.viewport, state.doc.viewport);
    assert_eq!(reseeded_state.databases, state.databases);
    // Row cell c1 was deleted cleanly
    assert_eq!(
        reseeded_state.databases["db1"].rows[0].cells,
        HashMap::new()
    );
}

#[test]
fn database_tombstone_and_column_delete_cleanup() {
    let mut log = DocOpLog::with_created_at("ws-1", "doc-db-del", ts(0));
    log.record_local_at(
        "a",
        ts(1),
        OpPayload::CreateDatabase {
            database_id: "db-1".into(),
            title: "DB1".into(),
            active_view_id: "v1".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(2),
        OpPayload::CreateDbColumn {
            database_id: "db-1".into(),
            column: Box::new(DbColumn {
                id: "c1".into(),
                name: "Name".into(),
                column_type: DbColumnType::Title,
                width: 200.0,
            }),
            position: "M".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(3),
        OpPayload::CreateDbColumn {
            database_id: "db-1".into(),
            column: Box::new(DbColumn {
                id: "c2".into(),
                name: "Temp".into(),
                column_type: DbColumnType::Text,
                width: 150.0,
            }),
            position: "V".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(4),
        OpPayload::CreateDbRow {
            database_id: "db-1".into(),
            row_id: "r1".into(),
            doc_id: None,
            order: 0,
            cells: BTreeMap::from([
                ("c1".into(), DbCellValue::Text("Keep".into())),
                ("c2".into(), DbCellValue::Text("Drop".into())),
            ]),
        },
    );
    log.record_local_at(
        "a",
        ts(5),
        OpPayload::DeleteDbColumn {
            database_id: "db-1".into(),
            column_id: "c2".into(),
        },
    );
    // Late cell write targeting tombstoned column must not reappear
    log.record_local_at(
        "a",
        ts(6),
        OpPayload::SetDbCell {
            database_id: "db-1".into(),
            row_id: "r1".into(),
            column_id: "c2".into(),
            value: DbCellValue::Text("Stale".into()),
        },
    );

    let before = log.materialize();
    let db = &before.databases["db-1"];
    assert_eq!(db.columns.len(), 1);
    assert_eq!(db.columns[0].id, "c1");
    assert_eq!(db.rows[0].cells.len(), 1);
    assert_eq!(
        db.rows[0].cells.get("c1"),
        Some(&DbCellValue::Text("Keep".into()))
    );

    log.compact();
    assert_eq!(before, log.materialize());

    // Now delete the whole database -> collapses to a single tombstone op
    log.record_local_at(
        "a",
        ts(10),
        OpPayload::DeleteDatabase {
            database_id: "db-1".into(),
        },
    );
    let after_del = log.materialize();
    assert!(after_del.databases.is_empty());
    log.compact();
    assert_eq!(log.len(), 1);
    assert_eq!(after_del, log.materialize());
}

#[test]
fn timestamps_monotonic_with_explicit_duration_offsets() {
    let base_ts = ts(0);
    let mut log = DocOpLog::with_created_at("ws-1", "doc-ts", base_ts);
    log.record_local_at(
        "alice",
        base_ts + ChronoDuration::seconds(5),
        OpPayload::SetDocTitle { title: "A".into() },
    );
    log.record_local_at(
        "alice",
        base_ts + ChronoDuration::seconds(12),
        OpPayload::SetDocTitle { title: "B".into() },
    );
    let doc = log.materialize_doc();
    assert_eq!(doc.meta.created_at, base_ts);
    assert_eq!(doc.meta.updated_at, base_ts + ChronoDuration::seconds(12));
    assert_eq!(doc.revision, 2);
}

#[test]
fn tags_set_add_remove_concurrency_and_compaction() {
    let mut a = DocOpLog::with_created_at("ws-1", "doc-tags", ts(0));
    let mut b = DocOpLog::with_created_at("ws-1", "doc-tags", ts(0));

    // Clock 1 (alice): add "old"
    a.record_local_at("alice", ts(1), OpPayload::AddDocTag { tag: "old".into() });
    // Clock 2 (alice): SetDocTags(["fresh"]) supersedes "old"
    a.record_local_at(
        "alice",
        ts(2),
        OpPayload::SetDocTags {
            tags: vec!["fresh".into()],
        },
    );

    // Concurrently bob at clock 1 adds "bob-early" (< SetDocTags clock 2)
    b.record_local_at(
        "bob",
        ts(1),
        OpPayload::AddDocTag {
            tag: "bob-early".into(),
        },
    );
    // And bob at clock 2 (actor "bob" > "alice") adds "bob-concurrent" (> SetDocTags 2:alice)
    b.record_local_at(
        "bob",
        ts(2),
        OpPayload::AddDocTag {
            tag: "bob-concurrent".into(),
        },
    );
    // And bob at clock 3 removes "fresh"
    b.record_local_at(
        "bob",
        ts(3),
        OpPayload::RemoveDocTag {
            tag: "fresh".into(),
        },
    );

    let mut ab = a.clone();
    ab.merge(&b);
    let mut ba = b.clone();
    ba.merge(&a);
    assert_eq!(ab.materialize(), ba.materialize());

    let doc = ab.materialize_doc();
    // "old" and "bob-early" had op_id < SetDocTags(2:alice:2), "fresh" was removed at 3:bob:3
    assert_eq!(doc.meta.tags, vec!["bob-concurrent".to_string()]);

    let before = ab.materialize();
    ab.compact();
    assert_eq!(before, ab.materialize());
}

#[test]
fn element_tombstone_prevents_resurrection_under_concurrent_edits() {
    let mut base = DocOpLog::with_created_at("ws-1", "doc-el", ts(0));
    base.record_local_at(
        "init",
        ts(1),
        OpPayload::AddElement {
            element_id: "el-1".into(),
            xywh: XYWH::new(0.0, 0.0, 100.0, 100.0),
            rotate: 0.0,
            z_index: 1,
            locked: false,
            opacity: 1.0,
            group_id: None,
            frame_id: None,
            kind: Box::new(ElementKind::StickyNote {
                text: "v1".into(),
                color: StickyColor::Yellow,
                tilted: true,
            }),
        },
    );

    let mut a = base.clone();
    let mut b = base;

    a.record_local_at(
        "alice",
        ts(2),
        OpPayload::DeleteElement {
            element_id: "el-1".into(),
        },
    );
    // Bob concurrently drags and edits the element with a higher clock
    b.record_local_at(
        "bob",
        ts(3),
        OpPayload::UpdateElementGeometry {
            element_id: "el-1".into(),
            xywh: XYWH::new(50.0, 60.0, 120.0, 120.0),
            rotate: 15.0,
        },
    );
    b.record_local_at(
        "bob",
        ts(4),
        OpPayload::UpdateElementKind {
            element_id: "el-1".into(),
            kind: Box::new(ElementKind::StickyNote {
                text: "resurrect?".into(),
                color: StickyColor::Pink,
                tilted: false,
            }),
        },
    );

    let mut ab = a.clone();
    ab.merge(&b);
    let mut ba = b.clone();
    ba.merge(&a);
    assert_eq!(ab.materialize(), ba.materialize());
    assert!(ab.materialize_doc().elements.is_empty());

    // Compaction reduces deleted element + stale updates to 1 tombstone op
    ab.compact();
    assert_eq!(ab.len(), 1);
    assert!(ab.materialize_doc().elements.is_empty());
}

#[test]
fn database_full_lifecycle_columns_rows_views_reorder_and_delete() {
    let mut log = DocOpLog::with_created_at("ws-1", "doc-db-life", ts(0));
    log.record_local_at(
        "a",
        ts(1),
        OpPayload::CreateDatabase {
            database_id: "db-1".into(),
            title: "Roadmap".into(),
            active_view_id: "v1".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(2),
        OpPayload::CreateDbColumn {
            database_id: "db-1".into(),
            column: Box::new(DbColumn {
                id: "c1".into(),
                name: "Title".into(),
                column_type: DbColumnType::Title,
                width: 200.0,
            }),
            position: "M".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(3),
        OpPayload::CreateDbColumn {
            database_id: "db-1".into(),
            column: Box::new(DbColumn {
                id: "c2".into(),
                name: "Score".into(),
                column_type: DbColumnType::Number {
                    format: NumberFormat::Percent,
                },
                width: 100.0,
            }),
            position: "V".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(4),
        OpPayload::UpdateDbColumn {
            database_id: "db-1".into(),
            column: Box::new(DbColumn {
                id: "c2".into(),
                name: "Priority %".into(),
                column_type: DbColumnType::Number {
                    format: NumberFormat::Percent,
                },
                width: 140.0,
            }),
        },
    );
    // Move c2 before c1
    log.record_local_at(
        "a",
        ts(5),
        OpPayload::MoveDbColumn {
            database_id: "db-1".into(),
            column_id: "c2".into(),
            position: "5".into(),
        },
    );

    // Rows: create two, reorder r2 ahead of r1, link doc_id, delete r1
    log.record_local_at(
        "a",
        ts(6),
        OpPayload::CreateDbRow {
            database_id: "db-1".into(),
            row_id: "r1".into(),
            doc_id: None,
            order: 10,
            cells: BTreeMap::new(),
        },
    );
    log.record_local_at(
        "a",
        ts(7),
        OpPayload::CreateDbRow {
            database_id: "db-1".into(),
            row_id: "r2".into(),
            doc_id: None,
            order: 20,
            cells: BTreeMap::new(),
        },
    );
    log.record_local_at(
        "a",
        ts(8),
        OpPayload::UpdateDbRowOrder {
            database_id: "db-1".into(),
            row_id: "r2".into(),
            order: 1,
        },
    );
    log.record_local_at(
        "a",
        ts(9),
        OpPayload::UpdateDbRowDoc {
            database_id: "db-1".into(),
            row_id: "r2".into(),
            doc_id: Some("linked-doc".into()),
        },
    );
    log.record_local_at(
        "a",
        ts(10),
        OpPayload::DeleteDbRow {
            database_id: "db-1".into(),
            row_id: "r1".into(),
        },
    );

    // Views: create two, UpdateDbView, MoveDbView, SetDatabaseActiveView, DeleteDbView
    log.record_local_at(
        "a",
        ts(11),
        OpPayload::CreateDbView {
            database_id: "db-1".into(),
            view: Box::new(DbView {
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
            }),
            position: "M".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(12),
        OpPayload::CreateDbView {
            database_id: "db-1".into(),
            view: Box::new(DbView {
                id: "v2".into(),
                name: "Gallery".into(),
                kind: DbViewKind::Gallery,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            }),
            position: "V".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(13),
        OpPayload::UpdateDbView {
            database_id: "db-1".into(),
            view: Box::new(DbView {
                id: "v2".into(),
                name: "Cards".into(),
                kind: DbViewKind::Gallery,
                filters: Vec::new(),
                sorts: vec![DbSort {
                    column_id: "c2".into(),
                    direction: SortDirection::Desc,
                }],
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: Some("c1".into()),
            }),
        },
    );
    log.record_local_at(
        "a",
        ts(14),
        OpPayload::MoveDbView {
            database_id: "db-1".into(),
            view_id: "v2".into(),
            position: "2".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(15),
        OpPayload::SetDatabaseActiveView {
            database_id: "db-1".into(),
            view_id: "v2".into(),
        },
    );
    log.record_local_at(
        "a",
        ts(16),
        OpPayload::DeleteDbView {
            database_id: "db-1".into(),
            view_id: "v1".into(),
        },
    );

    let before = log.materialize();
    let db = &before.databases["db-1"];
    assert_eq!(db.active_view_id, "v2");
    assert_eq!(db.columns.len(), 2);
    assert_eq!(db.columns[0].id, "c2");
    assert_eq!(db.columns[0].name, "Priority %");
    assert_eq!(db.columns[1].id, "c1");
    assert_eq!(db.rows.len(), 1);
    assert_eq!(db.rows[0].id, "r2");
    assert_eq!(db.rows[0].order, 1);
    assert_eq!(db.rows[0].doc_id.as_deref(), Some("linked-doc"));
    assert_eq!(db.views.len(), 1);
    assert_eq!(db.views[0].id, "v2");
    assert_eq!(db.views[0].name, "Cards");
    assert_eq!(db.views[0].sorts.len(), 1);

    log.compact();
    assert_eq!(before, log.materialize());
}

#[test]
fn three_way_cycle_and_multi_hop_ancestor_inversion_compaction() {
    // 3-node concurrent cycle: A -> B, B -> C, C -> A across 3 actors
    let mut base = DocOpLog::with_created_at("ws-1", "doc-3cyc", ts(0));
    for (i, id) in ["A", "B", "C"].iter().enumerate() {
        base.record_local_at(
            "init",
            ts(i as i64 + 1),
            OpPayload::InsertBlock {
                block_id: (*id).into(),
                parent_id: None,
                position: format!("{}", char::from(b'A' + i as u8)),
                kind: Box::new(BlockKind::Paragraph),
                content: vec![RichTextSpan::plain(*id)],
            },
        );
    }

    let mut r1 = base.clone();
    let mut r2 = base.clone();
    let mut r3 = base;
    r1.record_local_at(
        "a",
        ts(10),
        OpPayload::MoveBlock {
            block_id: "A".into(),
            new_parent_id: Some("B".into()),
            position: "V".into(),
        },
    );
    r2.record_local_at(
        "b",
        ts(10),
        OpPayload::MoveBlock {
            block_id: "B".into(),
            new_parent_id: Some("C".into()),
            position: "V".into(),
        },
    );
    r3.record_local_at(
        "c",
        ts(10),
        OpPayload::MoveBlock {
            block_id: "C".into(),
            new_parent_id: Some("A".into()),
            position: "V".into(),
        },
    );

    let mut m1 = r1.clone();
    m1.merge(&r2);
    m1.merge(&r3);
    let mut m2 = r3.clone();
    m2.merge(&r1);
    m2.merge(&r2);

    let s1 = m1.materialize();
    assert_eq!(s1, m2.materialize());
    assert_tree_invariants(&s1);
    assert_eq!(s1.doc.blocks.len(), 3);
    // C is root -> B -> A (c's move C->A was rejected as a 3-cycle)
    assert_eq!(s1.doc.root_block_ids, vec!["C".to_string()]);
    assert_eq!(s1.doc.blocks["C"].children, vec!["B".to_string()]);
    assert_eq!(s1.doc.blocks["B"].children, vec!["A".to_string()]);

    // Now invert the 3-node chain C -> B -> A completely into A -> B -> C and reorder A!
    m1.record_local_at(
        "x",
        ts(20),
        OpPayload::MoveBlock {
            block_id: "A".into(),
            new_parent_id: None,
            position: "M".into(),
        },
    );
    m1.record_local_at(
        "x",
        ts(21),
        OpPayload::MoveBlock {
            block_id: "B".into(),
            new_parent_id: Some("A".into()),
            position: "M".into(),
        },
    );
    m1.record_local_at(
        "x",
        ts(22),
        OpPayload::MoveBlock {
            block_id: "C".into(),
            new_parent_id: Some("B".into()),
            position: "M".into(),
        },
    );
    m1.record_local_at(
        "x",
        ts(23),
        OpPayload::MoveBlock {
            block_id: "A".into(),
            new_parent_id: None,
            position: "z".into(),
        },
    );

    let before = m1.materialize();
    assert_tree_invariants(&before);
    assert_eq!(before.doc.root_block_ids, vec!["A".to_string()]);
    assert_eq!(before.doc.blocks["A"].children, vec!["B".to_string()]);
    assert_eq!(before.doc.blocks["B"].children, vec!["C".to_string()]);

    m1.compact();
    let after = m1.materialize();
    assert_tree_invariants(&after);
    assert_eq!(before, after);
}

#[test]
fn all_op_payload_variants_serde_roundtrip_and_camelcase() {
    let col = DbColumn {
        id: "c1".into(),
        name: "Col".into(),
        column_type: DbColumnType::Text,
        width: 180.0,
    };
    let view = DbView {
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
    };

    let payloads: Vec<OpPayload> = vec![
        OpPayload::SetDocTitle { title: "T".into() },
        OpPayload::SetDocMode { mode: DocMode::Page },
        OpPayload::SetDocIcon { icon: Some("star".into()) },
        OpPayload::SetDocCover { cover_blob_hash: Some("abc".into()) },
        OpPayload::SetDocPaperStock { paper_stock: Some(PaperStock::IndexCard) },
        OpPayload::SetDocFullWidth { full_width: Some(true) },
        OpPayload::SetDocFolder { folder_id: Some("f1".into()) },
        OpPayload::AddDocTag { tag: "t1".into() },
        OpPayload::RemoveDocTag { tag: "t1".into() },
        OpPayload::SetDocTags { tags: vec!["t2".into()] },
        OpPayload::SetDocCustomProperty {
            property_id: "p1".into(),
            value: Some(CustomPropertyValue::Checkbox(true)),
        },
        OpPayload::SetDocFavorite { favorite: true },
        OpPayload::SetDocTemplate { is_template: false },
        OpPayload::SetDocJournal {
            is_journal: true,
            journal_date: Some("2026-12-30".into()),
        },
        OpPayload::SetDocTrash {
            trashed: false,
            trashed_at: None,
        },
        OpPayload::SetDocViewport {
            viewport: Viewport { x: 1.0, y: 2.0, zoom: 1.5 },
        },
        OpPayload::InsertBlock {
            block_id: "b1".into(),
            parent_id: None,
            position: "V".into(),
            kind: Box::new(BlockKind::Paragraph),
            content: vec![RichTextSpan::plain("hi")],
        },
        OpPayload::UpdateBlockContent {
            block_id: "b1".into(),
            content: vec![RichTextSpan::plain("hello")],
        },
        OpPayload::UpdateBlockKind {
            block_id: "b1".into(),
            kind: Box::new(BlockKind::Divider),
        },
        OpPayload::MoveBlock {
            block_id: "b1".into(),
            new_parent_id: None,
            position: "k".into(),
        },
        OpPayload::DeleteBlock { block_id: "b1".into() },
        OpPayload::AddElement {
            element_id: "e1".into(),
            xywh: XYWH::new(0.0, 0.0, 50.0, 50.0),
            rotate: 0.0,
            z_index: 1,
            locked: false,
            opacity: 1.0,
            group_id: None,
            frame_id: None,
            kind: Box::new(ElementKind::StickyNote {
                text: "s".into(),
                color: StickyColor::Yellow,
                tilted: true,
            }),
        },
        OpPayload::UpdateElementGeometry {
            element_id: "e1".into(),
            xywh: XYWH::new(1.0, 2.0, 3.0, 4.0),
            rotate: 90.0,
        },
        OpPayload::UpdateElementKind {
            element_id: "e1".into(),
            kind: Box::new(ElementKind::MediaEmbed { block_id: "b1".into() }),
        },
        OpPayload::UpdateElementZIndex { element_id: "e1".into(), z_index: 9 },
        OpPayload::UpdateElementLocked { element_id: "e1".into(), locked: true },
        OpPayload::UpdateElementOpacity { element_id: "e1".into(), opacity: 0.5 },
        OpPayload::UpdateElementContainer {
            element_id: "e1".into(),
            group_id: Some("g1".into()),
            frame_id: None,
        },
        OpPayload::DeleteElement { element_id: "e1".into() },
        OpPayload::CreateDatabase {
            database_id: "db1".into(),
            title: "DB".into(),
            active_view_id: "v1".into(),
        },
        OpPayload::UpdateDatabaseTitle { database_id: "db1".into(), title: "DB2".into() },
        OpPayload::SetDatabaseActiveView { database_id: "db1".into(), view_id: "v1".into() },
        OpPayload::DeleteDatabase { database_id: "db1".into() },
        OpPayload::CreateDbColumn {
            database_id: "db1".into(),
            column: Box::new(col.clone()),
            position: "V".into(),
        },
        OpPayload::UpdateDbColumn { database_id: "db1".into(), column: Box::new(col) },
        OpPayload::MoveDbColumn {
            database_id: "db1".into(),
            column_id: "c1".into(),
            position: "k".into(),
        },
        OpPayload::DeleteDbColumn { database_id: "db1".into(), column_id: "c1".into() },
        OpPayload::CreateDbRow {
            database_id: "db1".into(),
            row_id: "r1".into(),
            doc_id: None,
            order: 0,
            cells: BTreeMap::new(),
        },
        OpPayload::UpdateDbRowOrder { database_id: "db1".into(), row_id: "r1".into(), order: 2 },
        OpPayload::UpdateDbRowDoc {
            database_id: "db1".into(),
            row_id: "r1".into(),
            doc_id: Some("d2".into()),
        },
        OpPayload::DeleteDbRow { database_id: "db1".into(), row_id: "r1".into() },
        OpPayload::SetDbCell {
            database_id: "db1".into(),
            row_id: "r1".into(),
            column_id: "c1".into(),
            value: DbCellValue::Progress(75),
        },
        OpPayload::DeleteDbCell {
            database_id: "db1".into(),
            row_id: "r1".into(),
            column_id: "c1".into(),
        },
        OpPayload::CreateDbView {
            database_id: "db1".into(),
            view: Box::new(view.clone()),
            position: "V".into(),
        },
        OpPayload::UpdateDbView { database_id: "db1".into(), view: Box::new(view) },
        OpPayload::UpdateDbViewMeta {
            database_id: "db1".into(),
            view_id: "v1".into(),
            meta: Box::new(DbViewMetaPatch {
                name: "List".into(),
                kind: DbViewKind::List,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            }),
        },
        OpPayload::MoveDbView {
            database_id: "db1".into(),
            view_id: "v1".into(),
            position: "k".into(),
        },
        OpPayload::SetDbViewFilters {
            database_id: "db1".into(),
            view_id: "v1".into(),
            filters: Vec::new(),
        },
        OpPayload::SetDbViewSorts {
            database_id: "db1".into(),
            view_id: "v1".into(),
            sorts: Vec::new(),
        },
        OpPayload::SetDbViewGroupBy {
            database_id: "db1".into(),
            view_id: "v1".into(),
            group_by: None,
        },
        OpPayload::DeleteDbView { database_id: "db1".into(), view_id: "v1".into() },
    ];

    fn assert_no_snake_case_keys(val: &serde_json::Value) {
        match val {
            serde_json::Value::Object(map) => {
                for (k, v) in map {
                    assert!(!k.contains('_'), "snake_case JSON key found: {k}");
                    assert_no_snake_case_keys(v);
                }
            }
            serde_json::Value::Array(arr) => {
                for item in arr {
                    assert_no_snake_case_keys(item);
                }
            }
            _ => {}
        }
    }

    assert_eq!(payloads.len(), 51);
    for (idx, payload) in payloads.into_iter().enumerate() {
        let op = CrdtOp {
            id: OpId::new(idx as u64 + 1, "tester", idx as u64 + 1),
            doc_id: "doc-serde".into(),
            timestamp: ts(idx as i64),
            payload,
        };
        let json = serde_json::to_string(&op).expect("serialize CrdtOp");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("parse JSON");
        assert_no_snake_case_keys(&parsed);
        let decoded: CrdtOp = serde_json::from_str(&json).expect("deserialize CrdtOp");
        assert_eq!(op, decoded);
    }
}

