//! Unit tests for transactional per-document `UndoManager` and `UndoRegistry`.

use std::collections::BTreeMap;
use std::time::Duration;

use chrono::{DateTime, Duration as ChronoDuration, TimeZone, Utc};
use la_crdt::{DEFAULT_COALESCE_WINDOW_MS, DEFAULT_MAX_HISTORY, UndoManager, UndoRegistry};
use la_model::{Block, BlockKind, Doc, DocMeta, DocMode, RichTextSpan, Viewport};

fn ts(ms: i64) -> DateTime<Utc> {
    Utc.timestamp_millis_opt(1_700_000_000_000 + ms)
        .single()
        .expect("valid timestamp")
}

fn make_doc(title: &str, body: &str, rev: u64) -> Doc {
    let created = ts(0);
    let mut blocks = BTreeMap::new();
    blocks.insert(
        "b-1".to_string(),
        Block {
            id: "b-1".to_string(),
            parent_id: None,
            kind: BlockKind::Paragraph,
            content: vec![RichTextSpan::plain(body)],
            children: Vec::new(),
            created_at: created,
            updated_at: ts(rev as i64 * 1000),
        },
    );
    Doc {
        id: "doc-1".to_string(),
        workspace_id: "ws-1".to_string(),
        meta: DocMeta {
            title: title.to_string(),
            icon: None,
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
            created_at: created,
            updated_at: ts(rev as i64 * 1000),
        },
        root_block_ids: vec!["b-1".to_string()],
        blocks,
        elements: BTreeMap::new(),
        viewport: Viewport::default(),
        comments: Vec::new(),
        revision: rev,
    }
}

#[test]
fn empty_undo_manager_reports_unavailable() {
    let mut mgr = UndoManager::new();
    assert_eq!(mgr.max_depth(), DEFAULT_MAX_HISTORY);
    assert!(!mgr.can_undo());
    assert!(!mgr.can_redo());
    assert_eq!(mgr.undo_len(), 0);
    assert_eq!(mgr.redo_len(), 0);
    assert!(mgr.undo().is_none());
    assert!(mgr.redo().is_none());
}

#[test]
fn multi_step_undo_redo_and_rpc_conversion() {
    let mut mgr = UndoManager::new();
    let d0 = make_doc("Doc", "v0", 0);
    let d1 = make_doc("Doc", "v1", 1);
    let d2 = make_doc("Doc", "v2", 2);
    let d3 = make_doc("Doc", "v3", 3);

    mgr.push_change(d0.clone(), d1.clone(), "edit 1");
    mgr.push_change(d1.clone(), d2.clone(), "edit 2");
    mgr.push_change(d2.clone(), d3.clone(), "edit 3");

    assert!(mgr.can_undo());
    assert!(!mgr.can_redo());
    assert_eq!(mgr.undo_len(), 3);
    assert_eq!(mgr.peek_undo_label(), Some("edit 3"));

    let u1 = mgr.undo().expect("undo 3");
    assert_eq!(u1.doc, d2);
    assert_eq!(u1.label, "edit 3");
    assert!(u1.can_undo);
    assert!(u1.can_redo);

    let rpc = u1.into_rpc_result();
    assert!(rpc.applied);
    assert_eq!(rpc.doc, d2);
    assert!(rpc.can_undo);
    assert!(rpc.can_redo);

    let u2 = mgr.undo().expect("undo 2");
    assert_eq!(u2.doc, d1);
    assert_eq!(u2.label, "edit 2");

    let u3 = mgr.undo().expect("undo 1");
    assert_eq!(u3.doc, d0);
    assert_eq!(u3.label, "edit 1");
    assert!(!u3.can_undo);
    assert!(u3.can_redo);
    assert!(mgr.undo().is_none());

    // Now redo all three back to d3
    let r1 = mgr.redo().expect("redo 1");
    assert_eq!(r1.doc, d1);
    assert_eq!(r1.label, "edit 1");
    assert!(r1.can_undo);
    assert!(r1.can_redo);

    let r2 = mgr.redo().expect("redo 2");
    assert_eq!(r2.doc, d2);

    let r3 = mgr.redo().expect("redo 3");
    assert_eq!(r3.doc, d3);
    assert!(r3.can_undo);
    assert!(!r3.can_redo);
    assert!(mgr.redo().is_none());
}

#[test]
fn new_edit_invalidates_redo_stack_while_noop_preserves_it() {
    let mut mgr = UndoManager::new();
    let d0 = make_doc("Doc", "v0", 0);
    let d1 = make_doc("Doc", "v1", 1);
    let d2 = make_doc("Doc", "v2", 2);
    let d_branch = make_doc("Doc", "branch", 3);

    mgr.push_change(d0.clone(), d1.clone(), "step 1");
    mgr.push_change(d1.clone(), d2.clone(), "step 2");

    let u = mgr.undo().expect("undo to d1");
    assert_eq!(u.doc, d1);
    assert!(mgr.can_redo());
    assert_eq!(mgr.peek_redo_label(), Some("step 2"));

    // No-op push must NOT clear redo
    mgr.push_change(d1.clone(), d1.clone(), "noop");
    assert!(mgr.can_redo());
    assert_eq!(mgr.redo_len(), 1);

    // Divergent new edit clears redo stack completely
    mgr.push_change(d1.clone(), d_branch.clone(), "branch edit");
    assert!(!mgr.can_redo());
    assert_eq!(mgr.redo_len(), 0);
    assert_eq!(mgr.undo_len(), 2);

    let u_branch = mgr.undo().expect("undo branch");
    assert_eq!(u_branch.doc, d1);
    let u_root = mgr.undo().expect("undo step 1");
    assert_eq!(u_root.doc, d0);
}

#[test]
fn bounded_history_depth_evicts_oldest_entries() {
    // Default depth = 200
    let mut mgr = UndoManager::new();
    assert_eq!(mgr.max_depth(), 200);
    let mut prev = make_doc("Doc", "0", 0);
    for i in 1..=250_u64 {
        let next = make_doc("Doc", &i.to_string(), i);
        mgr.push_change(prev, next.clone(), format!("edit {i}"));
        prev = next;
    }
    assert_eq!(mgr.undo_len(), 200);

    let mut count = 0;
    let mut earliest = None;
    while let Some(step) = mgr.undo() {
        count += 1;
        earliest = Some(step.doc);
    }
    assert_eq!(count, 200);
    // Oldest retained transition is 50 -> 51, so undoing all 200 steps lands on rev 50.
    assert_eq!(earliest.expect("earliest").revision, 50);

    // Custom depth & live shrinking via set_max_depth
    let mut small = UndoManager::new().with_max_depth(4);
    let docs: Vec<Doc> = (0..=5).map(|i| make_doc("D", &i.to_string(), i)).collect();
    for i in 0..5 {
        small.push_change(docs[i].clone(), docs[i + 1].clone(), format!("e{i}"));
    }
    assert_eq!(small.undo_len(), 4);
    small.set_max_depth(2);
    assert_eq!(small.undo_len(), 2);
    assert_eq!(small.undo().expect("u1").doc, docs[4]);
    assert_eq!(small.undo().expect("u2").doc, docs[3]);
    assert!(small.undo().is_none());

    // Zero depth disables history recording
    let mut disabled = UndoManager::new().with_max_depth(0);
    disabled.push_change(docs[0].clone(), docs[1].clone(), "ignored");
    assert!(!disabled.can_undo());
}

#[test]
fn rapid_typing_coalescing_window_and_boundaries() {
    let window = Duration::from_millis(DEFAULT_COALESCE_WINDOW_MS);
    let mut mgr = UndoManager::new().with_coalesce_window(window);
    assert_eq!(mgr.coalesce_window(), Some(window));

    let d0 = make_doc("Doc", "", 0);
    let d1 = make_doc("Doc", "h", 1);
    let d2 = make_doc("Doc", "he", 2);
    let d3 = make_doc("Doc", "hel", 3);
    let d4 = make_doc("Doc", "hell", 4);
    let d5 = make_doc("Doc", "hello", 5);
    let d6 = make_doc("Doc", "hello!", 6);
    let d7 = make_doc("Doc", "hello! world", 7);

    let t0 = ts(0);
    // Rapid typing within 750ms window coalesces into a single entry
    mgr.push_change_with_key_at(d0.clone(), d1.clone(), "typing", Some("b-1".into()), t0);
    mgr.push_change_with_key_at(
        d1.clone(),
        d2.clone(),
        "typing",
        Some("b-1".into()),
        t0 + ChronoDuration::milliseconds(150),
    );
    mgr.push_change_with_key_at(
        d2.clone(),
        d3.clone(),
        "typing",
        Some("b-1".into()),
        t0 + ChronoDuration::milliseconds(300),
    );
    assert_eq!(mgr.undo_len(), 1);

    // Different coalesce_key (different block) breaks coalescing even inside window
    mgr.push_change_with_key_at(
        d3.clone(),
        d4.clone(),
        "typing",
        Some("b-2".into()),
        t0 + ChronoDuration::milliseconds(350),
    );
    assert_eq!(mgr.undo_len(), 2);

    // Different label breaks coalescing even with same key inside window
    mgr.push_change_with_key_at(
        d4.clone(),
        d5.clone(),
        "format",
        Some("b-2".into()),
        t0 + ChronoDuration::milliseconds(400),
    );
    assert_eq!(mgr.undo_len(), 3);

    // Pause longer than window (> 750ms) starts a new entry
    mgr.push_change_with_key_at(
        d5.clone(),
        d6.clone(),
        "format",
        Some("b-2".into()),
        t0 + ChronoDuration::milliseconds(1_500),
    );
    assert_eq!(mgr.undo_len(), 4);

    // Explicit break_coalescing() prevents coalescing inside window
    mgr.break_coalescing();
    mgr.push_change_with_key_at(
        d6.clone(),
        d7.clone(),
        "format",
        Some("b-2".into()),
        t0 + ChronoDuration::milliseconds(1_600),
    );
    assert_eq!(mgr.undo_len(), 5);

    // Undo all the way back through coalesced first step
    assert_eq!(mgr.undo().expect("5").doc, d6);
    assert_eq!(mgr.undo().expect("4").doc, d5);
    assert_eq!(mgr.undo().expect("3").doc, d4);
    assert_eq!(mgr.undo().expect("2").doc, d3);
    assert_eq!(mgr.undo().expect("1").doc, d0);
    assert!(mgr.undo().is_none());

    // Redo first step jumps straight from d0 -> d3
    assert_eq!(mgr.redo().expect("redo coalesced").doc, d3);

    // Coalescing back to exact initial `before` drops the net no-op entry
    let mut back = UndoManager::new().with_coalesce_window(Duration::from_millis(500));
    back.push_change_at(d0.clone(), d1.clone(), "type", t0);
    back.push_change_at(
        d1,
        d0,
        "type",
        t0 + ChronoDuration::milliseconds(100),
    );
    assert!(!back.can_undo());
    assert_eq!(back.undo_len(), 0);
}

#[test]
fn transactions_nested_commit_abort_and_sealed_boundaries() {
    let mut mgr = UndoManager::new().with_coalesce_window(Duration::from_millis(1000));
    let d0 = make_doc("Doc", "0", 0);
    let d1 = make_doc("Doc", "1", 1);
    let d2 = make_doc("Doc", "2", 2);
    let d3 = make_doc("Doc", "3", 3);
    let d4 = make_doc("Doc", "4", 4);

    // Nested transaction collapses multiple disparate changes into one atomic entry
    mgr.begin_tx_at("Batch import", ts(0));
    assert!(mgr.in_transaction());
    mgr.push_change_at(d0.clone(), d1.clone(), "step a", ts(10));
    mgr.begin_tx_at("Inner sub-op", ts(20));
    mgr.push_change_at(d1.clone(), d2.clone(), "step b", ts(30));
    assert!(!mgr.commit_tx()); // inner commit only decrements depth
    assert!(mgr.in_transaction());
    assert!(!mgr.can_undo()); // cannot undo while tx is open
    assert!(mgr.undo().is_none());

    mgr.push_change_at(d2.clone(), d3.clone(), "step c", ts(40));
    assert!(mgr.commit_tx()); // outer commit publishes single entry
    assert!(!mgr.in_transaction());
    assert_eq!(mgr.undo_len(), 1);
    assert_eq!(mgr.peek_undo_label(), Some("Batch import"));

    // Committed transaction is sealed: even a same-label push_change inside window won't merge into it
    mgr.push_change_at(d3.clone(), d4.clone(), "Batch import", ts(50));
    assert_eq!(mgr.undo_len(), 2);

    // Empty / net-noop transaction returns false and preserves redo stack
    assert_eq!(mgr.undo().expect("undo d4").doc, d3);
    assert_eq!(mgr.redo_len(), 1);

    mgr.begin_tx("Empty tx");
    assert!(!mgr.commit_tx());
    assert_eq!(mgr.redo_len(), 1);

    mgr.begin_tx("Cancel-out tx");
    mgr.push_change(d3.clone(), d4.clone(), "up");
    mgr.push_change(d4.clone(), d3.clone(), "back");
    assert!(!mgr.commit_tx());
    assert_eq!(mgr.redo_len(), 1);

    // Aborted transaction returns initial_before snapshot and leaves stacks untouched
    mgr.begin_tx("Will abort");
    mgr.push_change(d3.clone(), d4, "draft");
    let rollback = mgr.abort_tx();
    assert_eq!(rollback, Some(d3.clone()));
    assert!(!mgr.in_transaction());
    assert_eq!(mgr.undo_len(), 1);
    assert_eq!(mgr.redo_len(), 1);

    // Undoing the committed batch transaction jumps directly back to d0
    let batch_undo = mgr.undo().expect("undo batch");
    assert_eq!(batch_undo.doc, d0);
    assert_eq!(batch_undo.label, "Batch import");
}

#[test]
fn undo_registry_isolates_documents_and_serializes() {
    let mut registry = UndoRegistry::new().with_defaults(50, Some(Duration::from_millis(500)));
    let a0 = make_doc("A", "0", 0);
    let a1 = make_doc("A", "1", 1);
    let b0 = make_doc("B", "0", 0);
    let b1 = make_doc("B", "1", 1);

    registry
        .get_or_create("doc-a")
        .push_change(a0.clone(), a1, "edit a");
    registry
        .get_or_create("doc-b")
        .push_change(b0.clone(), b1, "edit b");

    assert!(registry.get("doc-a").expect("doc-a").can_undo());
    assert!(registry.get("doc-b").expect("doc-b").can_undo());

    // Undo on doc-a does not affect doc-b
    let step_a = registry
        .get_or_create("doc-a")
        .undo()
        .expect("undo doc-a");
    assert_eq!(step_a.doc, a0);
    assert!(!registry.get("doc-a").expect("doc-a").can_undo());
    assert!(registry.get("doc-b").expect("doc-b").can_undo());

    // JSON serde round-trip on UndoManager
    let mgr_b = registry.get("doc-b").expect("doc-b");
    let json = serde_json::to_string(mgr_b).expect("serialize UndoManager");
    let restored: UndoManager = serde_json::from_str(&json).expect("deserialize UndoManager");
    assert_eq!(*mgr_b, restored);

    assert!(registry.remove("doc-b").is_some());
    assert!(registry.get("doc-b").is_none());
}

#[test]
fn undo_registry_default_uses_default_max_history() {
    let mut registry = UndoRegistry::default();
    let d0 = make_doc("Default", "before", 0);
    let d1 = make_doc("Default", "after", 1);

    let mgr = registry.get_or_create("doc-default");
    assert_eq!(mgr.max_depth(), DEFAULT_MAX_HISTORY);
    mgr.push_change(d0.clone(), d1, "edit");
    assert!(mgr.can_undo());
    assert_eq!(mgr.undo_len(), 1);

    let undone = mgr.undo().expect("default registry should retain undo history");
    assert_eq!(undone.doc, d0);
    assert!(undone.can_redo);
}

