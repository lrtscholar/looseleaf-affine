//! Transactional per-document undo/redo history manager with rapid-typing coalescing.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use chrono::{DateTime, Utc};
use la_model::{Doc, DocId, UndoRedoResult};
use serde::{Deserialize, Serialize};

/// Default maximum number of undo entries retained per document.
pub const DEFAULT_MAX_HISTORY: usize = 200;

/// Suggested default coalescing window for rapid consecutive typing (milliseconds).
pub const DEFAULT_COALESCE_WINDOW_MS: u64 = 750;

/// A single reversible document transition stored on the undo or redo stack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoEntry {
    pub before: Doc,
    pub after: Doc,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coalesce_key: Option<String>,
    pub timestamp: DateTime<Utc>,
    #[serde(default)]
    sealed: bool,
}

/// Snapshot and stack-availability payload returned by [`UndoManager::undo`] and [`UndoManager::redo`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoStep {
    pub doc: Doc,
    pub label: String,
    pub can_undo: bool,
    pub can_redo: bool,
}

impl UndoStep {
    /// Convert this applied step directly into the wire [`UndoRedoResult`] envelope.
    #[must_use]
    pub fn into_rpc_result(self) -> UndoRedoResult {
        UndoRedoResult {
            doc: self.doc,
            applied: true,
            can_undo: self.can_undo,
            can_redo: self.can_redo,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActiveTransaction {
    label: String,
    depth: usize,
    initial_before: Option<Doc>,
    latest_after: Option<Doc>,
    started_at: DateTime<Utc>,
    last_updated_at: DateTime<Utc>,
}

/// Per-document transactional undo/redo history stack.
///
/// Supports:
/// - Explicit transactions via [`UndoManager::begin_tx`] / [`UndoManager::commit_tx`] / [`UndoManager::abort_tx`]
///   (including nested transactions, collapsing all inner mutations into one atomic undo step)
/// - Direct change recording via [`UndoManager::push_change`] / [`UndoManager::push_change_at`]
/// - Optional rapid-typing coalescing window (collapsing consecutive same-label/key edits within the window)
/// - Automatic redo-stack invalidation whenever a new change is recorded
/// - Bounded history depth (default [`DEFAULT_MAX_HISTORY`] = 200 entries)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoManager {
    max_depth: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    coalesce_window_ms: Option<u64>,
    #[serde(default)]
    undo_stack: VecDeque<UndoEntry>,
    #[serde(default)]
    redo_stack: Vec<UndoEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_tx: Option<ActiveTransaction>,
}

impl Default for UndoManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UndoManager {
    /// Create a new [`UndoManager`] with [`DEFAULT_MAX_HISTORY`] (200) depth and coalescing disabled.
    #[must_use]
    pub fn new() -> Self {
        Self {
            max_depth: DEFAULT_MAX_HISTORY,
            coalesce_window_ms: None,
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            active_tx: None,
        }
    }

    /// Builder method configuring the maximum retained undo history depth.
    #[must_use]
    pub fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.set_max_depth(max_depth);
        self
    }

    /// Builder method enabling rapid-typing coalescing for consecutive edits within `window`.
    #[must_use]
    pub fn with_coalesce_window(mut self, window: Duration) -> Self {
        self.set_coalesce_window(Some(window));
        self
    }

    /// Update the maximum retained history depth, evicting oldest entries if needed.
    pub fn set_max_depth(&mut self, max_depth: usize) {
        self.max_depth = max_depth;
        while self.undo_stack.len() > self.max_depth {
            self.undo_stack.pop_front();
        }
    }

    /// Configured maximum undo stack depth.
    #[must_use]
    pub const fn max_depth(&self) -> usize {
        self.max_depth
    }

    /// Configure or disable the rapid-typing coalescing window.
    pub fn set_coalesce_window(&mut self, window: Option<Duration>) {
        self.coalesce_window_ms = window.map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    }

    /// Current rapid-typing coalescing window, if enabled.
    #[must_use]
    pub fn coalesce_window(&self) -> Option<Duration> {
        self.coalesce_window_ms.map(Duration::from_millis)
    }

    /// Returns `true` if there is at least one entry available to undo (and no active transaction).
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.active_tx.is_none() && !self.undo_stack.is_empty()
    }

    /// Returns `true` if there is at least one entry available to redo (and no active transaction).
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.active_tx.is_none() && !self.redo_stack.is_empty()
    }

    /// Number of entries currently on the undo stack.
    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    /// Number of entries currently on the redo stack.
    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    /// Returns `true` while an explicit transaction started by [`UndoManager::begin_tx`] is open.
    #[must_use]
    pub const fn in_transaction(&self) -> bool {
        self.active_tx.is_some()
    }

    /// Seal the current top undo entry so the next [`UndoManager::push_change`] will never
    /// coalesce into it, even within the coalescing window.
    pub fn break_coalescing(&mut self) {
        if let Some(last) = self.undo_stack.back_mut() {
            last.sealed = true;
        }
    }

    /// Clear both undo and redo stacks and discard any in-progress transaction.
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.active_tx = None;
    }

    /// Begin a transaction grouping all subsequent [`UndoManager::push_change`] calls into a
    /// single atomic undo entry until the matching [`UndoManager::commit_tx`].
    ///
    /// Nested `begin_tx` calls are reference-counted; the outermost label wins.
    pub fn begin_tx(&mut self, label: impl Into<String>) {
        self.begin_tx_at(label, Utc::now());
    }

    /// Begin a transaction with an explicit deterministic timestamp.
    pub fn begin_tx_at(&mut self, label: impl Into<String>, timestamp: DateTime<Utc>) {
        if let Some(tx) = self.active_tx.as_mut() {
            tx.depth = tx.depth.saturating_add(1);
            return;
        }
        self.active_tx = Some(ActiveTransaction {
            label: label.into(),
            depth: 1,
            initial_before: None,
            latest_after: None,
            started_at: timestamp,
            last_updated_at: timestamp,
        });
    }

    /// Commit the current transaction.
    ///
    /// If nested, decrements nesting depth and returns `false`. On the outermost commit, pushes
    /// one consolidated entry (invalidating redo) and returns `true` when the net state changed,
    /// or `false` if the transaction was a no-op or no transaction was open.
    pub fn commit_tx(&mut self) -> bool {
        let Some(tx) = self.active_tx.as_mut() else {
            return false;
        };
        if tx.depth > 1 {
            tx.depth -= 1;
            return false;
        }
        let tx = self.active_tx.take().expect("active_tx verified above");
        let (Some(before), Some(after)) = (tx.initial_before, tx.latest_after) else {
            return false;
        };
        if before == after {
            return false;
        }
        self.push_entry_raw(UndoEntry {
            before,
            after,
            label: tx.label,
            coalesce_key: None,
            timestamp: tx.last_updated_at,
            // Explicit transactions form an atomic history boundary.
            sealed: true,
        });
        true
    }

    /// Abort the active transaction (clearing all nesting levels) without modifying history.
    ///
    /// Returns the transaction's initial `before` snapshot, if any change had been recorded,
    /// allowing callers to roll back the document state.
    pub fn abort_tx(&mut self) -> Option<Doc> {
        self.active_tx.take().and_then(|tx| tx.initial_before)
    }

    /// Record a document state transition stamped with `Utc::now()`.
    ///
    /// If a transaction is active, folds the change into the transaction. Otherwise records it
    /// directly onto the undo stack (coalescing when configured and eligible) and clears redo.
    /// No-op changes where `before_snapshot == after_snapshot` are ignored.
    pub fn push_change(
        &mut self,
        before_snapshot: Doc,
        after_snapshot: Doc,
        label: impl Into<String>,
    ) {
        self.push_change_with_key_at(before_snapshot, after_snapshot, label, None, Utc::now());
    }

    /// Record a document state transition with an explicit deterministic timestamp.
    pub fn push_change_at(
        &mut self,
        before_snapshot: Doc,
        after_snapshot: Doc,
        label: impl Into<String>,
        timestamp: DateTime<Utc>,
    ) {
        self.push_change_with_key_at(before_snapshot, after_snapshot, label, None, timestamp);
    }

    /// Record a change with an optional explicit `coalesce_key` (for example a `BlockId`)
    /// and deterministic timestamp.
    pub fn push_change_with_key_at(
        &mut self,
        before_snapshot: Doc,
        after_snapshot: Doc,
        label: impl Into<String>,
        coalesce_key: Option<String>,
        timestamp: DateTime<Utc>,
    ) {
        if before_snapshot == after_snapshot {
            return;
        }

        if let Some(tx) = self.active_tx.as_mut() {
            if tx.initial_before.is_none() {
                tx.initial_before = Some(before_snapshot);
            }
            tx.latest_after = Some(after_snapshot);
            tx.last_updated_at = timestamp;
            return;
        }

        let label = label.into();
        if self.try_coalesce(
            &before_snapshot,
            &after_snapshot,
            &label,
            coalesce_key.as_deref(),
            timestamp,
        ) {
            return;
        }

        self.push_entry_raw(UndoEntry {
            before: before_snapshot,
            after: after_snapshot,
            label,
            coalesce_key,
            timestamp,
            sealed: false,
        });
    }

    /// Step backward by one history entry, returning the restored `before` snapshot.
    ///
    /// Returns `None` if the undo stack is empty or a transaction is currently active.
    pub fn undo(&mut self) -> Option<UndoStep> {
        if self.active_tx.is_some() {
            return None;
        }
        let mut entry = self.undo_stack.pop_back()?;
        entry.sealed = true;
        let restored = entry.before.clone();
        let label = entry.label.clone();
        self.redo_stack.push(entry);
        self.break_coalescing();
        Some(UndoStep {
            doc: restored,
            label,
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
        })
    }

    /// Step forward by one previously undone entry, returning the restored `after` snapshot.
    ///
    /// Returns `None` if the redo stack is empty or a transaction is currently active.
    pub fn redo(&mut self) -> Option<UndoStep> {
        if self.active_tx.is_some() {
            return None;
        }
        let mut entry = self.redo_stack.pop()?;
        entry.sealed = true;
        let restored = entry.after.clone();
        let label = entry.label.clone();
        if self.max_depth > 0 {
            self.undo_stack.push_back(entry);
            while self.undo_stack.len() > self.max_depth {
                self.undo_stack.pop_front();
            }
        }
        Some(UndoStep {
            doc: restored,
            label,
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
        })
    }

    /// Peek at the label of the next entry to be undone.
    #[must_use]
    pub fn peek_undo_label(&self) -> Option<&str> {
        self.undo_stack.back().map(|e| e.label.as_str())
    }

    /// Peek at the label of the next entry to be redone.
    #[must_use]
    pub fn peek_redo_label(&self) -> Option<&str> {
        self.redo_stack.last().map(|e| e.label.as_str())
    }

    fn try_coalesce(
        &mut self,
        before: &Doc,
        after: &Doc,
        label: &str,
        coalesce_key: Option<&str>,
        timestamp: DateTime<Utc>,
    ) -> bool {
        let Some(window_ms) = self.coalesce_window_ms else {
            return false;
        };
        let Some(last) = self.undo_stack.back_mut() else {
            return false;
        };
        if last.sealed || last.label != label || last.coalesce_key.as_deref() != coalesce_key {
            return false;
        }
        if last.after != *before {
            return false;
        }
        let elapsed = timestamp.signed_duration_since(last.timestamp);
        let Ok(elapsed_ms) = u64::try_from(elapsed.num_milliseconds()) else {
            return false;
        };
        if elapsed_ms > window_ms {
            return false;
        }

        // Coalesce into the top entry and invalidate redo.
        last.after = after.clone();
        last.timestamp = timestamp;
        self.redo_stack.clear();

        // If coalescing returned the document to its original `before` snapshot, drop the net no-op.
        if last.before == last.after {
            self.undo_stack.pop_back();
        }
        true
    }

    fn push_entry_raw(&mut self, entry: UndoEntry) {
        self.redo_stack.clear();
        if self.max_depth == 0 {
            return;
        }
        self.undo_stack.push_back(entry);
        while self.undo_stack.len() > self.max_depth {
            self.undo_stack.pop_front();
        }
    }
}

/// Workspace-level registry holding an isolated [`UndoManager`] per [`DocId`].
#[derive(Debug, Clone)]
pub struct UndoRegistry {
    default_max_depth: usize,
    default_coalesce_window: Option<Duration>,
    managers: BTreeMap<DocId, UndoManager>,
}

impl Default for UndoRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl UndoRegistry {
    /// Create a registry where each per-document [`UndoManager`] uses [`DEFAULT_MAX_HISTORY`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            default_max_depth: DEFAULT_MAX_HISTORY,
            default_coalesce_window: None,
            managers: BTreeMap::new(),
        }
    }

    /// Configure defaults applied to newly created per-document managers.
    #[must_use]
    pub const fn with_defaults(
        mut self,
        max_depth: usize,
        coalesce_window: Option<Duration>,
    ) -> Self {
        self.default_max_depth = max_depth;
        self.default_coalesce_window = coalesce_window;
        self
    }

    /// Borrow an existing [`UndoManager`] for `doc_id`, if any history exists.
    #[must_use]
    pub fn get(&self, doc_id: &str) -> Option<&UndoManager> {
        self.managers.get(doc_id)
    }

    /// Get or lazily initialize the [`UndoManager`] for `doc_id`.
    pub fn get_or_create(&mut self, doc_id: impl Into<DocId>) -> &mut UndoManager {
        let doc_id = doc_id.into();
        let max_depth = self.default_max_depth;
        let coalesce = self.default_coalesce_window;
        self.managers.entry(doc_id).or_insert_with(|| {
            let mut mgr = UndoManager::new().with_max_depth(max_depth);
            mgr.set_coalesce_window(coalesce);
            mgr
        })
    }

    /// Remove and discard undo/redo history for a deleted document.
    pub fn remove(&mut self, doc_id: &str) -> Option<UndoManager> {
        self.managers.remove(doc_id)
    }
}
