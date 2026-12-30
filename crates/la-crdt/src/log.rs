//! Causal operation log ([`DocOpLog`]), deterministic LWW/tree materialization, merge, and compaction.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use la_model::{
    Block, BlockId, BlockKind, CustomPropertyValue, DatabaseId, DatabaseModel, DbCellValue,
    DbColumn, DbFilter, DbGroupBy, DbRow, DbSort, DbView, Doc, DocId, DocMeta, DocMode,
    EdgelessElement, ElementId, ElementKind, PaperStock, RichTextSpan, Viewport, WorkspaceId, XYWH,
};
use serde::{Deserialize, Serialize};

use crate::clock::{LamportClock, OpId, keys_between};
use crate::error::CrdtError;
use crate::op::{CrdtOp, DbViewMetaPatch, OpPayload};

/// Complete materialized state produced by replaying a [`DocOpLog`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterializedState {
    pub doc: Doc,
    #[serde(default)]
    pub databases: BTreeMap<DatabaseId, DatabaseModel>,
}

/// Summary statistics returned by [`DocOpLog::compact_with_stats`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionStats {
    pub ops_before: usize,
    pub ops_after: usize,
    pub ops_removed: usize,
}

/// Causal CRDT operation log for a single dual-mode document and its inline databases.
///
/// Operations are indexed by their totally ordered [`OpId`] in a [`BTreeMap`], ensuring:
/// - **Idempotent deduplication** on [`DocOpLog::apply_remote`]
/// - **Commutative, associative, idempotent merge** on [`DocOpLog::merge`]
/// - **Deterministic materialization** independent of network delivery order
/// - **State-equivalent compaction** on [`DocOpLog::compact`]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocOpLog {
    pub doc_id: DocId,
    pub workspace_id: WorkspaceId,
    pub created_at: DateTime<Utc>,
    clock: LamportClock,
    #[serde(default, with = "ops_as_vec")]
    ops: BTreeMap<OpId, CrdtOp>,
}

mod ops_as_vec {
    use std::collections::BTreeMap;

    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::clock::OpId;
    use crate::op::CrdtOp;

    pub fn serialize<S>(ops: &BTreeMap<OpId, CrdtOp>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(ops.len()))?;
        for op in ops.values() {
            seq.serialize_element(op)?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<BTreeMap<OpId, CrdtOp>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let list = Vec::<CrdtOp>::deserialize(deserializer)?;
        let mut map = BTreeMap::new();
        for op in list {
            map.entry(op.id.clone()).or_insert(op);
        }
        Ok(map)
    }
}

impl DocOpLog {
    /// Create an empty operation log for a document, stamped with `Utc::now()`.
    #[must_use]
    pub fn new(workspace_id: impl Into<WorkspaceId>, doc_id: impl Into<DocId>) -> Self {
        Self::with_created_at(workspace_id, doc_id, Utc::now())
    }

    /// Create an empty operation log with an explicit deterministic `created_at` timestamp.
    #[must_use]
    pub fn with_created_at(
        workspace_id: impl Into<WorkspaceId>,
        doc_id: impl Into<DocId>,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            doc_id: doc_id.into(),
            workspace_id: workspace_id.into(),
            created_at,
            clock: LamportClock::new(),
            ops: BTreeMap::new(),
        }
    }

    /// Seed a [`DocOpLog`] from an existing [`Doc`] and its associated [`DatabaseModel`]s.
    #[must_use]
    pub fn from_doc(doc: &Doc, databases: &[DatabaseModel], actor: impl Into<String>) -> Self {
        let actor = actor.into();
        let mut log = Self::with_created_at(&doc.workspace_id, &doc.id, doc.meta.created_at);
        let meta_ts = doc.meta.updated_at;

        log.record_local_at(
            &actor,
            meta_ts,
            OpPayload::SetDocTitle {
                title: doc.meta.title.clone(),
            },
        );
        log.record_local_at(
            &actor,
            meta_ts,
            OpPayload::SetDocMode {
                mode: doc.meta.primary_mode,
            },
        );
        if doc.meta.icon.is_some() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocIcon {
                    icon: doc.meta.icon.clone(),
                },
            );
        }
        if doc.meta.cover_blob_hash.is_some() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocCover {
                    cover_blob_hash: doc.meta.cover_blob_hash.clone(),
                },
            );
        }
        if doc.meta.paper_stock.is_some() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocPaperStock {
                    paper_stock: doc.meta.paper_stock,
                },
            );
        }
        if doc.meta.full_width.is_some() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocFullWidth {
                    full_width: doc.meta.full_width,
                },
            );
        }
        if doc.meta.folder_id.is_some() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocFolder {
                    folder_id: doc.meta.folder_id.clone(),
                },
            );
        }
        if !doc.meta.tags.is_empty() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocTags {
                    tags: doc.meta.tags.clone(),
                },
            );
        }
        for (property_id, value) in &doc.meta.properties {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocCustomProperty {
                    property_id: property_id.clone(),
                    value: Some(value.clone()),
                },
            );
        }
        if doc.meta.favorite {
            log.record_local_at(&actor, meta_ts, OpPayload::SetDocFavorite { favorite: true });
        }
        if doc.meta.is_template {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocTemplate { is_template: true },
            );
        }
        if doc.meta.is_journal || doc.meta.journal_date.is_some() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocJournal {
                    is_journal: doc.meta.is_journal,
                    journal_date: doc.meta.journal_date.clone(),
                },
            );
        }
        if doc.meta.trashed || doc.meta.trashed_at.is_some() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocTrash {
                    trashed: doc.meta.trashed,
                    trashed_at: doc.meta.trashed_at,
                },
            );
        }
        if doc.viewport != Viewport::default() {
            log.record_local_at(
                &actor,
                meta_ts,
                OpPayload::SetDocViewport {
                    viewport: doc.viewport,
                },
            );
        }

        // Seed block tree top-down with balanced fractional keys.
        let mut visited = BTreeSet::new();
        seed_block_siblings(
            &mut log,
            &actor,
            doc,
            None,
            &doc.root_block_ids,
            &mut visited,
        );

        // Seed Edgeless canvas elements.
        for element in doc.elements.values() {
            log.record_local_at(&actor, element.created_at, OpPayload::from_element(element));
            if element.updated_at > element.created_at {
                log.record_local_at(
                    &actor,
                    element.updated_at,
                    OpPayload::UpdateElementGeometry {
                        element_id: element.id.clone(),
                        xywh: element.xywh,
                        rotate: element.rotate,
                    },
                );
            }
        }

        // Seed inline databases.
        for db in databases {
            log.record_local_at(
                &actor,
                db.created_at,
                OpPayload::CreateDatabase {
                    database_id: db.id.clone(),
                    title: db.title.clone(),
                    active_view_id: db.active_view_id.clone(),
                },
            );
            let col_keys = keys_between(None, None, db.columns.len()).unwrap_or_default();
            for (col, pos) in db.columns.iter().zip(col_keys) {
                log.record_local_at(
                    &actor,
                    db.created_at,
                    OpPayload::CreateDbColumn {
                        database_id: db.id.clone(),
                        column: Box::new(col.clone()),
                        position: pos,
                    },
                );
            }
            for row in &db.rows {
                let cells: BTreeMap<String, DbCellValue> = row
                    .cells
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                log.record_local_at(
                    &actor,
                    row.created_at,
                    OpPayload::CreateDbRow {
                        database_id: db.id.clone(),
                        row_id: row.id.clone(),
                        doc_id: row.doc_id.clone(),
                        order: row.order,
                        cells,
                    },
                );
                if row.updated_at > row.created_at {
                    log.record_local_at(
                        &actor,
                        row.updated_at,
                        OpPayload::UpdateDbRowOrder {
                            database_id: db.id.clone(),
                            row_id: row.id.clone(),
                            order: row.order,
                        },
                    );
                }
            }
            let view_keys = keys_between(None, None, db.views.len()).unwrap_or_default();
            for (view, pos) in db.views.iter().zip(view_keys) {
                log.record_local_at(
                    &actor,
                    db.created_at,
                    OpPayload::CreateDbView {
                        database_id: db.id.clone(),
                        view: Box::new(view.clone()),
                        position: pos,
                    },
                );
            }
            if db.updated_at > db.created_at {
                log.record_local_at(
                    &actor,
                    db.updated_at,
                    OpPayload::UpdateDatabaseTitle {
                        database_id: db.id.clone(),
                        title: db.title.clone(),
                    },
                );
            }
        }

        log.clock.observe_clock(doc.revision);
        log
    }

    /// Borrow the underlying [`LamportClock`].
    #[must_use]
    pub const fn clock(&self) -> &LamportClock {
        &self.clock
    }

    /// Current logical revision counter (equal to the Lamport clock time).
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.clock.time()
    }

    /// Number of operations currently retained in this log.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ops.len()
    }

    /// Returns `true` if the log contains no operations.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// Returns `true` if an operation with `id` is already present in the log.
    #[must_use]
    pub fn contains_op(&self, id: &OpId) -> bool {
        self.ops.contains_key(id)
    }

    /// Iterate over all retained operations in canonical ascending [`OpId`] order.
    pub fn ops(&self) -> impl Iterator<Item = &CrdtOp> {
        self.ops.values()
    }

    /// Return all operations strictly newer than `after` in canonical [`OpId`] order.
    #[must_use]
    pub fn ops_since(&self, after: &OpId) -> Vec<CrdtOp> {
        use std::ops::Bound;
        self.ops
            .range((Bound::Excluded(after), Bound::Unbounded))
            .map(|(_, op)| op.clone())
            .collect()
    }

    /// Record a new local operation stamped with `Utc::now()`.
    pub fn record_local(&mut self, actor: impl Into<String>, payload: OpPayload) -> CrdtOp {
        self.record_local_at(actor, Utc::now(), payload)
    }

    /// Record a new local operation with an explicit deterministic timestamp.
    pub fn record_local_at(
        &mut self,
        actor: impl Into<String>,
        timestamp: DateTime<Utc>,
        payload: OpPayload,
    ) -> CrdtOp {
        let id = self.clock.tick(actor);
        let op = CrdtOp {
            id: id.clone(),
            doc_id: self.doc_id.clone(),
            timestamp,
            payload,
        };
        self.ops.insert(id, op.clone());
        op
    }

    /// Apply a remote operation idempotently, deduplicating by [`OpId`].
    ///
    /// Returns `true` if the operation was newly inserted, or `false` if it was already
    /// present or targeted a different document.
    pub fn apply_remote(&mut self, op: CrdtOp) -> bool {
        if op.doc_id != self.doc_id {
            return false;
        }
        self.clock.observe(&op.id);
        if self.ops.contains_key(&op.id) {
            return false;
        }
        self.ops.insert(op.id.clone(), op);
        true
    }

    /// Strict variant of [`DocOpLog::apply_remote`] returning [`CrdtError::DocIdMismatch`]
    /// if the operation targets another document.
    pub fn try_apply_remote(&mut self, op: CrdtOp) -> Result<bool, CrdtError> {
        if op.doc_id != self.doc_id {
            return Err(CrdtError::DocIdMismatch {
                expected: self.doc_id.clone(),
                actual: op.doc_id,
            });
        }
        Ok(self.apply_remote(op))
    }

    /// Merge another replica's [`DocOpLog`] into `self`.
    ///
    /// This operation is deterministic, commutative, associative, and idempotent.
    /// Operations targeting a different `doc_id` are ignored.
    pub fn merge(&mut self, other: &Self) {
        if other.doc_id != self.doc_id {
            return;
        }
        self.created_at = self.created_at.min(other.created_at);
        self.clock.merge(&other.clock);
        for (id, op) in &other.ops {
            if op.doc_id == self.doc_id {
                self.ops.entry(id.clone()).or_insert_with(|| op.clone());
            }
        }
    }

    /// Strict variant of [`DocOpLog::merge`] returning the count of newly imported operations.
    pub fn try_merge(&mut self, other: &Self) -> Result<usize, CrdtError> {
        if other.doc_id != self.doc_id {
            return Err(CrdtError::DocIdMismatch {
                expected: self.doc_id.clone(),
                actual: other.doc_id.clone(),
            });
        }
        let before = self.ops.len();
        self.merge(other);
        Ok(self.ops.len().saturating_sub(before))
    }

    /// Collapse superseded updates into a minimal compacted log while preserving identical
    /// materialized state and future merge semantics.
    pub fn compact(&mut self) {
        let _ = self.compact_with_stats();
    }

    /// Compact the operation log and return before/after operation counts.
    pub fn compact_with_stats(&mut self) -> CompactionStats {
        let ops_before = self.ops.len();
        let reduced = self.reduce();
        let mut keep = reduced.winning_op_ids();

        // Ensure block-tree replay of `keep` preserves all cycle-breaking move predecessors
        // so that immutable ops replay identically without any spurious cycle rejection.
        loop {
            let missing_predecessors = find_missing_move_predecessors(&self.ops, &reduced, &keep);
            if missing_predecessors.is_empty() {
                break;
            }
            let prev_len = keep.len();
            keep.extend(missing_predecessors);
            if keep.len() == prev_len {
                break;
            }
        }

        self.ops.retain(|id, _| keep.contains(id));
        let ops_after = self.ops.len();
        CompactionStats {
            ops_before,
            ops_after,
            ops_removed: ops_before.saturating_sub(ops_after),
        }
    }

    /// Materialize both the dual-mode [`Doc`] and all inline [`DatabaseModel`]s from this log.
    #[must_use]
    pub fn materialize(&self) -> MaterializedState {
        let reduced = self.reduce();
        reduced.into_materialized(&self.workspace_id, &self.doc_id, self.created_at, self.revision())
    }

    /// Materialize only the [`Doc`] view of this log.
    #[must_use]
    pub fn materialize_doc(&self) -> Doc {
        self.materialize().doc
    }

    /// Materialize only the inline [`DatabaseModel`]s tracked in this log.
    #[must_use]
    pub fn materialize_databases(&self) -> BTreeMap<DatabaseId, DatabaseModel> {
        self.materialize().databases
    }

    /// Serialize this operation log to JSON.
    pub fn to_json(&self) -> Result<String, CrdtError> {
        Ok(serde_json::to_string(self)?)
    }

    /// Deserialize an operation log from JSON.
    pub fn from_json(json: &str) -> Result<Self, CrdtError> {
        Ok(serde_json::from_str(json)?)
    }

    fn reduce(&self) -> ReducedState {
        let mut state = ReducedState::default();
        for op in self.ops.values() {
            state.apply(op);
        }
        state
    }
}

fn seed_block_siblings(
    log: &mut DocOpLog,
    actor: &str,
    doc: &Doc,
    parent_id: Option<&BlockId>,
    sibling_ids: &[BlockId],
    visited: &mut BTreeSet<BlockId>,
) {
    let valid_ids: Vec<&BlockId> = sibling_ids
        .iter()
        .filter(|id| doc.blocks.contains_key(*id) && !visited.contains(*id))
        .collect();
    let positions = keys_between(None, None, valid_ids.len()).unwrap_or_default();

    for (block_id, pos) in valid_ids.into_iter().zip(positions) {
        if !visited.insert(block_id.clone()) {
            continue;
        }
        if let Some(block) = doc.blocks.get(block_id) {
            log.record_local_at(
                actor,
                block.created_at,
                OpPayload::InsertBlock {
                    block_id: block.id.clone(),
                    parent_id: parent_id.cloned(),
                    position: pos,
                    kind: Box::new(block.kind.clone()),
                    content: block.content.clone(),
                },
            );
            if block.updated_at > block.created_at {
                log.record_local_at(
                    actor,
                    block.updated_at,
                    OpPayload::UpdateBlockContent {
                        block_id: block.id.clone(),
                        content: block.content.clone(),
                    },
                );
            }
            seed_block_siblings(log, actor, doc, Some(&block.id), &block.children, visited);
        }
    }
}

// -----------------------------------------------------------------------------
// Internal LWW / Causal Reducer
// -----------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct LwwReg<T> {
    op_id: OpId,
    timestamp: DateTime<Utc>,
    value: T,
}

fn set_lww<T>(slot: &mut Option<LwwReg<T>>, op: &CrdtOp, value: T) {
    if slot.as_ref().is_none_or(|cur| op.id > cur.op_id) {
        *slot = Some(LwwReg {
            op_id: op.id.clone(),
            timestamp: op.timestamp,
            value,
        });
    }
}

#[derive(Debug, Default)]
struct BlockState {
    created: Option<(OpId, DateTime<Utc>)>,
    tombstone: Option<(OpId, DateTime<Utc>)>,
    placement: Option<LwwReg<(Option<BlockId>, String)>>,
    kind: Option<LwwReg<BlockKind>>,
    content: Option<LwwReg<Vec<RichTextSpan>>>,
}

#[derive(Debug, Default)]
struct ElementState {
    created: Option<(OpId, DateTime<Utc>)>,
    tombstone: Option<(OpId, DateTime<Utc>)>,
    geometry: Option<LwwReg<(XYWH, f64)>>,
    kind: Option<LwwReg<ElementKind>>,
    z_index: Option<LwwReg<i64>>,
    locked: Option<LwwReg<bool>>,
    opacity: Option<LwwReg<f64>>,
    container: Option<LwwReg<(Option<ElementId>, Option<ElementId>)>>,
}

#[derive(Debug, Default)]
struct DbColumnState {
    created: Option<(OpId, DateTime<Utc>)>,
    tombstone: Option<(OpId, DateTime<Utc>)>,
    column: Option<LwwReg<DbColumn>>,
    position: Option<LwwReg<String>>,
}

#[derive(Debug, Default)]
struct DbRowState {
    created: Option<(OpId, DateTime<Utc>)>,
    tombstone: Option<(OpId, DateTime<Utc>)>,
    doc_id: Option<LwwReg<Option<DocId>>>,
    order: Option<LwwReg<i64>>,
    cells: BTreeMap<String, Option<LwwReg<Option<DbCellValue>>>>,
}

#[derive(Debug, Default)]
struct DbViewState {
    created: Option<(OpId, DateTime<Utc>)>,
    tombstone: Option<(OpId, DateTime<Utc>)>,
    position: Option<LwwReg<String>>,
    meta: Option<LwwReg<DbViewMetaPatch>>,
    filters: Option<LwwReg<Vec<DbFilter>>>,
    sorts: Option<LwwReg<Vec<DbSort>>>,
    group_by: Option<LwwReg<Option<DbGroupBy>>>,
}

#[derive(Debug, Default)]
struct DatabaseState {
    created: Option<(OpId, DateTime<Utc>)>,
    tombstone: Option<(OpId, DateTime<Utc>)>,
    title: Option<LwwReg<String>>,
    active_view_id: Option<LwwReg<String>>,
    columns: BTreeMap<String, DbColumnState>,
    rows: BTreeMap<String, DbRowState>,
    views: BTreeMap<String, DbViewState>,
}

#[derive(Debug, Default)]
struct ReducedState {
    // Doc metadata registers
    title: Option<LwwReg<String>>,
    mode: Option<LwwReg<DocMode>>,
    icon: Option<LwwReg<Option<String>>>,
    cover_blob_hash: Option<LwwReg<Option<String>>>,
    paper_stock: Option<LwwReg<Option<PaperStock>>>,
    full_width: Option<LwwReg<Option<bool>>>,
    folder_id: Option<LwwReg<Option<String>>>,
    tags_reset: Option<LwwReg<()>>,
    tags: BTreeMap<String, Option<LwwReg<bool>>>,
    properties: BTreeMap<String, Option<LwwReg<Option<CustomPropertyValue>>>>,
    favorite: Option<LwwReg<bool>>,
    is_template: Option<LwwReg<bool>>,
    journal: Option<LwwReg<(bool, Option<String>)>>,
    trash: Option<LwwReg<(bool, Option<DateTime<Utc>>)>>,
    viewport: Option<LwwReg<Viewport>>,

    // Entities
    blocks: BTreeMap<BlockId, BlockState>,
    /// History of accepted block placement changes (from `InsertBlock` / `MoveBlock`),
    /// used solely during compaction to preserve any cycle-breaking move predecessors.
    accepted_block_placements: BTreeMap<BlockId, Vec<(OpId, Option<BlockId>)>>,
    elements: BTreeMap<ElementId, ElementState>,
    databases: BTreeMap<DatabaseId, DatabaseState>,
}

impl ReducedState {
    fn apply(&mut self, op: &CrdtOp) {
        match &op.payload {
            // -----------------------------------------------------------------
            // Doc Metadata & Viewport
            // -----------------------------------------------------------------
            OpPayload::SetDocTitle { title } => set_lww(&mut self.title, op, title.clone()),
            OpPayload::SetDocMode { mode } => set_lww(&mut self.mode, op, *mode),
            OpPayload::SetDocIcon { icon } => set_lww(&mut self.icon, op, icon.clone()),
            OpPayload::SetDocCover { cover_blob_hash } => {
                set_lww(&mut self.cover_blob_hash, op, cover_blob_hash.clone());
            }
            OpPayload::SetDocPaperStock { paper_stock } => {
                set_lww(&mut self.paper_stock, op, *paper_stock);
            }
            OpPayload::SetDocFullWidth { full_width } => {
                set_lww(&mut self.full_width, op, *full_width);
            }
            OpPayload::SetDocFolder { folder_id } => {
                set_lww(&mut self.folder_id, op, folder_id.clone());
            }
            OpPayload::AddDocTag { tag } => {
                let slot = self.tags.entry(tag.clone()).or_default();
                set_lww(slot, op, true);
            }
            OpPayload::RemoveDocTag { tag } => {
                let slot = self.tags.entry(tag.clone()).or_default();
                set_lww(slot, op, false);
            }
            OpPayload::SetDocTags { tags } => {
                set_lww(&mut self.tags_reset, op, ());
                for tag in tags {
                    let slot = self.tags.entry(tag.clone()).or_default();
                    set_lww(slot, op, true);
                }
            }
            OpPayload::SetDocCustomProperty { property_id, value } => {
                let slot = self.properties.entry(property_id.clone()).or_default();
                set_lww(slot, op, value.clone());
            }
            OpPayload::SetDocFavorite { favorite } => set_lww(&mut self.favorite, op, *favorite),
            OpPayload::SetDocTemplate { is_template } => {
                set_lww(&mut self.is_template, op, *is_template);
            }
            OpPayload::SetDocJournal {
                is_journal,
                journal_date,
            } => set_lww(&mut self.journal, op, (*is_journal, journal_date.clone())),
            OpPayload::SetDocTrash {
                trashed,
                trashed_at,
            } => set_lww(&mut self.trash, op, (*trashed, *trashed_at)),
            OpPayload::SetDocViewport { viewport } => set_lww(&mut self.viewport, op, *viewport),

            // -----------------------------------------------------------------
            // Block Tree
            // -----------------------------------------------------------------
            OpPayload::InsertBlock {
                block_id,
                parent_id,
                position,
                kind,
                content,
            } => {
                let safe_parent = if would_create_block_cycle(
                    &self.blocks,
                    block_id,
                    parent_id.as_deref(),
                ) {
                    None
                } else {
                    parent_id.clone()
                };
                let block = self.blocks.entry(block_id.clone()).or_default();
                if block.created.is_none() {
                    block.created = Some((op.id.clone(), op.timestamp));
                }
                let prev_placement_op = block.placement.as_ref().map(|p| p.op_id.clone());
                set_lww(
                    &mut block.placement,
                    op,
                    (safe_parent.clone(), position.clone()),
                );
                if block.placement.as_ref().map(|p| &p.op_id) != prev_placement_op.as_ref() {
                    self.accepted_block_placements
                        .entry(block_id.clone())
                        .or_default()
                        .push((op.id.clone(), safe_parent));
                }
                set_lww(&mut block.kind, op, (**kind).clone());
                set_lww(&mut block.content, op, content.clone());
            }
            OpPayload::UpdateBlockContent { block_id, content } => {
                let block = self.blocks.entry(block_id.clone()).or_default();
                set_lww(&mut block.content, op, content.clone());
            }
            OpPayload::UpdateBlockKind { block_id, kind } => {
                let block = self.blocks.entry(block_id.clone()).or_default();
                set_lww(&mut block.kind, op, (**kind).clone());
            }
            OpPayload::MoveBlock {
                block_id,
                new_parent_id,
                position,
            } => {
                if !would_create_block_cycle(&self.blocks, block_id, new_parent_id.as_deref()) {
                    let block = self.blocks.entry(block_id.clone()).or_default();
                    let prev_placement_op = block.placement.as_ref().map(|p| p.op_id.clone());
                    set_lww(
                        &mut block.placement,
                        op,
                        (new_parent_id.clone(), position.clone()),
                    );
                    if block.placement.as_ref().map(|p| &p.op_id) != prev_placement_op.as_ref() {
                        self.accepted_block_placements
                            .entry(block_id.clone())
                            .or_default()
                            .push((op.id.clone(), new_parent_id.clone()));
                    }
                }
            }
            OpPayload::DeleteBlock { block_id } => {
                let block = self.blocks.entry(block_id.clone()).or_default();
                if block
                    .tombstone
                    .as_ref()
                    .is_none_or(|(cur_id, _)| op.id > *cur_id)
                {
                    block.tombstone = Some((op.id.clone(), op.timestamp));
                }
            }

            // -----------------------------------------------------------------
            // Edgeless Canvas Elements
            // -----------------------------------------------------------------
            OpPayload::AddElement {
                element_id,
                xywh,
                rotate,
                z_index,
                locked,
                opacity,
                group_id,
                frame_id,
                kind,
            } => {
                let elem = self.elements.entry(element_id.clone()).or_default();
                if elem.created.is_none() {
                    elem.created = Some((op.id.clone(), op.timestamp));
                }
                set_lww(&mut elem.geometry, op, (*xywh, *rotate));
                set_lww(&mut elem.kind, op, (**kind).clone());
                set_lww(&mut elem.z_index, op, *z_index);
                set_lww(&mut elem.locked, op, *locked);
                set_lww(&mut elem.opacity, op, *opacity);
                set_lww(&mut elem.container, op, (group_id.clone(), frame_id.clone()));
            }
            OpPayload::UpdateElementGeometry {
                element_id,
                xywh,
                rotate,
            } => {
                let elem = self.elements.entry(element_id.clone()).or_default();
                set_lww(&mut elem.geometry, op, (*xywh, *rotate));
            }
            OpPayload::UpdateElementKind { element_id, kind } => {
                let elem = self.elements.entry(element_id.clone()).or_default();
                set_lww(&mut elem.kind, op, (**kind).clone());
            }
            OpPayload::UpdateElementZIndex {
                element_id,
                z_index,
            } => {
                let elem = self.elements.entry(element_id.clone()).or_default();
                set_lww(&mut elem.z_index, op, *z_index);
            }
            OpPayload::UpdateElementLocked { element_id, locked } => {
                let elem = self.elements.entry(element_id.clone()).or_default();
                set_lww(&mut elem.locked, op, *locked);
            }
            OpPayload::UpdateElementOpacity {
                element_id,
                opacity,
            } => {
                let elem = self.elements.entry(element_id.clone()).or_default();
                set_lww(&mut elem.opacity, op, *opacity);
            }
            OpPayload::UpdateElementContainer {
                element_id,
                group_id,
                frame_id,
            } => {
                let elem = self.elements.entry(element_id.clone()).or_default();
                set_lww(&mut elem.container, op, (group_id.clone(), frame_id.clone()));
            }
            OpPayload::DeleteElement { element_id } => {
                let elem = self.elements.entry(element_id.clone()).or_default();
                if elem
                    .tombstone
                    .as_ref()
                    .is_none_or(|(cur_id, _)| op.id > *cur_id)
                {
                    elem.tombstone = Some((op.id.clone(), op.timestamp));
                }
            }

            // -----------------------------------------------------------------
            // Databases
            // -----------------------------------------------------------------
            OpPayload::CreateDatabase {
                database_id,
                title,
                active_view_id,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                if db.created.is_none() {
                    db.created = Some((op.id.clone(), op.timestamp));
                }
                set_lww(&mut db.title, op, title.clone());
                set_lww(&mut db.active_view_id, op, active_view_id.clone());
            }
            OpPayload::UpdateDatabaseTitle { database_id, title } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                set_lww(&mut db.title, op, title.clone());
            }
            OpPayload::SetDatabaseActiveView {
                database_id,
                view_id,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                set_lww(&mut db.active_view_id, op, view_id.clone());
            }
            OpPayload::DeleteDatabase { database_id } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                if db
                    .tombstone
                    .as_ref()
                    .is_none_or(|(cur_id, _)| op.id > *cur_id)
                {
                    db.tombstone = Some((op.id.clone(), op.timestamp));
                }
            }
            OpPayload::CreateDbColumn {
                database_id,
                column,
                position,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let col = db.columns.entry(column.id.clone()).or_default();
                if col.created.is_none() {
                    col.created = Some((op.id.clone(), op.timestamp));
                }
                set_lww(&mut col.column, op, (**column).clone());
                set_lww(&mut col.position, op, position.clone());
            }
            OpPayload::UpdateDbColumn {
                database_id,
                column,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let col = db.columns.entry(column.id.clone()).or_default();
                set_lww(&mut col.column, op, (**column).clone());
            }
            OpPayload::MoveDbColumn {
                database_id,
                column_id,
                position,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let col = db.columns.entry(column_id.clone()).or_default();
                set_lww(&mut col.position, op, position.clone());
            }
            OpPayload::DeleteDbColumn {
                database_id,
                column_id,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let col = db.columns.entry(column_id.clone()).or_default();
                if col
                    .tombstone
                    .as_ref()
                    .is_none_or(|(cur_id, _)| op.id > *cur_id)
                {
                    col.tombstone = Some((op.id.clone(), op.timestamp));
                }
            }
            OpPayload::CreateDbRow {
                database_id,
                row_id,
                doc_id,
                order,
                cells,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let row = db.rows.entry(row_id.clone()).or_default();
                if row.created.is_none() {
                    row.created = Some((op.id.clone(), op.timestamp));
                }
                set_lww(&mut row.doc_id, op, doc_id.clone());
                set_lww(&mut row.order, op, *order);
                for (col_id, val) in cells {
                    let slot = row.cells.entry(col_id.clone()).or_default();
                    set_lww(slot, op, Some(val.clone()));
                }
            }
            OpPayload::UpdateDbRowOrder {
                database_id,
                row_id,
                order,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let row = db.rows.entry(row_id.clone()).or_default();
                set_lww(&mut row.order, op, *order);
            }
            OpPayload::UpdateDbRowDoc {
                database_id,
                row_id,
                doc_id,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let row = db.rows.entry(row_id.clone()).or_default();
                set_lww(&mut row.doc_id, op, doc_id.clone());
            }
            OpPayload::DeleteDbRow {
                database_id,
                row_id,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let row = db.rows.entry(row_id.clone()).or_default();
                if row
                    .tombstone
                    .as_ref()
                    .is_none_or(|(cur_id, _)| op.id > *cur_id)
                {
                    row.tombstone = Some((op.id.clone(), op.timestamp));
                }
            }
            OpPayload::SetDbCell {
                database_id,
                row_id,
                column_id,
                value,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let row = db.rows.entry(row_id.clone()).or_default();
                let slot = row.cells.entry(column_id.clone()).or_default();
                set_lww(slot, op, Some(value.clone()));
            }
            OpPayload::DeleteDbCell {
                database_id,
                row_id,
                column_id,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let row = db.rows.entry(row_id.clone()).or_default();
                let slot = row.cells.entry(column_id.clone()).or_default();
                set_lww(slot, op, None);
            }
            OpPayload::CreateDbView {
                database_id,
                view,
                position,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let v = db.views.entry(view.id.clone()).or_default();
                if v.created.is_none() {
                    v.created = Some((op.id.clone(), op.timestamp));
                }
                set_lww(&mut v.position, op, position.clone());
                set_lww(&mut v.meta, op, view_to_meta_patch(view));
                set_lww(&mut v.filters, op, view.filters.clone());
                set_lww(&mut v.sorts, op, view.sorts.clone());
                set_lww(&mut v.group_by, op, view.group_by.clone());
            }
            OpPayload::UpdateDbView { database_id, view } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let v = db.views.entry(view.id.clone()).or_default();
                set_lww(&mut v.meta, op, view_to_meta_patch(view));
                set_lww(&mut v.filters, op, view.filters.clone());
                set_lww(&mut v.sorts, op, view.sorts.clone());
                set_lww(&mut v.group_by, op, view.group_by.clone());
            }
            OpPayload::UpdateDbViewMeta {
                database_id,
                view_id,
                meta,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let v = db.views.entry(view_id.clone()).or_default();
                set_lww(&mut v.meta, op, (**meta).clone());
            }
            OpPayload::MoveDbView {
                database_id,
                view_id,
                position,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let v = db.views.entry(view_id.clone()).or_default();
                set_lww(&mut v.position, op, position.clone());
            }
            OpPayload::SetDbViewFilters {
                database_id,
                view_id,
                filters,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let v = db.views.entry(view_id.clone()).or_default();
                set_lww(&mut v.filters, op, filters.clone());
            }
            OpPayload::SetDbViewSorts {
                database_id,
                view_id,
                sorts,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let v = db.views.entry(view_id.clone()).or_default();
                set_lww(&mut v.sorts, op, sorts.clone());
            }
            OpPayload::SetDbViewGroupBy {
                database_id,
                view_id,
                group_by,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let v = db.views.entry(view_id.clone()).or_default();
                set_lww(&mut v.group_by, op, group_by.clone());
            }
            OpPayload::DeleteDbView {
                database_id,
                view_id,
            } => {
                let db = self.databases.entry(database_id.clone()).or_default();
                let v = db.views.entry(view_id.clone()).or_default();
                if v.tombstone
                    .as_ref()
                    .is_none_or(|(cur_id, _)| op.id > *cur_id)
                {
                    v.tombstone = Some((op.id.clone(), op.timestamp));
                }
            }
        }
    }

    /// Visit every winning register, active creation, and active tombstone exactly once.
    fn visit_winning_registers(&self, mut visit: impl FnMut(&OpId, DateTime<Utc>)) {
        if let Some(r) = &self.title {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.mode {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.icon {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.cover_blob_hash {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.paper_stock {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.full_width {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.folder_id {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.tags_reset {
            visit(&r.op_id, r.timestamp);
        }
        for r in self.tags.values().flatten() {
            if self
                .tags_reset
                .as_ref()
                .is_none_or(|reset| r.op_id >= reset.op_id)
            {
                visit(&r.op_id, r.timestamp);
            }
        }
        for r in self.properties.values().flatten() {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.favorite {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.is_template {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.journal {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.trash {
            visit(&r.op_id, r.timestamp);
        }
        if let Some(r) = &self.viewport {
            visit(&r.op_id, r.timestamp);
        }

        // Blocks
        for block in self.blocks.values() {
            if let Some((tomb_id, ts)) = &block.tombstone {
                visit(tomb_id, *ts);
                continue;
            }
            if let Some((id, ts)) = &block.created {
                visit(id, *ts);
            }
            if let Some(r) = &block.placement {
                visit(&r.op_id, r.timestamp);
            }
            if let Some(r) = &block.kind {
                visit(&r.op_id, r.timestamp);
            }
            if let Some(r) = &block.content {
                visit(&r.op_id, r.timestamp);
            }
        }

        // Canvas elements
        for elem in self.elements.values() {
            if let Some((tomb_id, ts)) = &elem.tombstone {
                visit(tomb_id, *ts);
                continue;
            }
            if let Some((id, ts)) = &elem.created {
                visit(id, *ts);
            }
            if let Some(r) = &elem.geometry {
                visit(&r.op_id, r.timestamp);
            }
            if let Some(r) = &elem.kind {
                visit(&r.op_id, r.timestamp);
            }
            if let Some(r) = &elem.z_index {
                visit(&r.op_id, r.timestamp);
            }
            if let Some(r) = &elem.locked {
                visit(&r.op_id, r.timestamp);
            }
            if let Some(r) = &elem.opacity {
                visit(&r.op_id, r.timestamp);
            }
            if let Some(r) = &elem.container {
                visit(&r.op_id, r.timestamp);
            }
        }

        // Databases
        for db in self.databases.values() {
            if let Some((tomb_id, ts)) = &db.tombstone {
                visit(tomb_id, *ts);
                continue;
            }
            if let Some((id, ts)) = &db.created {
                visit(id, *ts);
            }
            if let Some(r) = &db.title {
                visit(&r.op_id, r.timestamp);
            }
            if let Some(r) = &db.active_view_id {
                visit(&r.op_id, r.timestamp);
            }

            let tombstoned_cols: BTreeSet<&str> = db
                .columns
                .iter()
                .filter_map(|(id, c)| c.tombstone.as_ref().map(|_| id.as_str()))
                .collect();

            for col in db.columns.values() {
                if let Some((tomb_id, ts)) = &col.tombstone {
                    visit(tomb_id, *ts);
                    continue;
                }
                if let Some((id, ts)) = &col.created {
                    visit(id, *ts);
                }
                if let Some(r) = &col.column {
                    visit(&r.op_id, r.timestamp);
                }
                if let Some(r) = &col.position {
                    visit(&r.op_id, r.timestamp);
                }
            }

            for row in db.rows.values() {
                if let Some((tomb_id, ts)) = &row.tombstone {
                    visit(tomb_id, *ts);
                    continue;
                }
                if let Some((id, ts)) = &row.created {
                    visit(id, *ts);
                }
                if let Some(r) = &row.doc_id {
                    visit(&r.op_id, r.timestamp);
                }
                if let Some(r) = &row.order {
                    visit(&r.op_id, r.timestamp);
                }
                for (col_id, cell_slot) in &row.cells {
                    if tombstoned_cols.contains(col_id.as_str()) {
                        continue;
                    }
                    if let Some(r) = cell_slot {
                        visit(&r.op_id, r.timestamp);
                    }
                }
            }

            for view in db.views.values() {
                if let Some((tomb_id, ts)) = &view.tombstone {
                    visit(tomb_id, *ts);
                    continue;
                }
                if let Some((id, ts)) = &view.created {
                    visit(id, *ts);
                }
                if let Some(r) = &view.position {
                    visit(&r.op_id, r.timestamp);
                }
                if let Some(r) = &view.meta {
                    visit(&r.op_id, r.timestamp);
                }
                if let Some(r) = &view.filters {
                    visit(&r.op_id, r.timestamp);
                }
                if let Some(r) = &view.sorts {
                    visit(&r.op_id, r.timestamp);
                }
                if let Some(r) = &view.group_by {
                    visit(&r.op_id, r.timestamp);
                }
            }
        }
    }

    /// Collect the minimal set of [`OpId`]s that win at least one register, creation, or active tombstone.
    fn winning_op_ids(&self) -> BTreeSet<OpId> {
        let mut keep = BTreeSet::new();
        self.visit_winning_registers(|id, _| {
            keep.insert(id.clone());
        });
        keep
    }

    fn doc_updated_at(&self, created_at: DateTime<Utc>) -> DateTime<Utc> {
        let mut latest = created_at;
        self.visit_winning_registers(|_, ts| {
            if ts > latest {
                latest = ts;
            }
        });
        latest
    }

    fn into_materialized(
        self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
        created_at: DateTime<Utc>,
        revision: u64,
    ) -> MaterializedState {
        let updated_at = self.doc_updated_at(created_at);

        // 1. Metadata
        let tags: Vec<String> = self
            .tags
            .iter()
            .filter_map(|(tag, slot)| {
                let reg = slot.as_ref()?;
                let after_reset = self
                    .tags_reset
                    .as_ref()
                    .is_none_or(|reset| reg.op_id >= reset.op_id);
                if reg.value && after_reset {
                    Some(tag.clone())
                } else {
                    None
                }
            })
            .collect();

        let properties: BTreeMap<String, CustomPropertyValue> = self
            .properties
            .iter()
            .filter_map(|(k, slot)| {
                let reg = slot.as_ref()?;
                reg.value.as_ref().map(|v| (k.clone(), v.clone()))
            })
            .collect();

        let (is_journal, journal_date) = self
            .journal
            .as_ref()
            .map_or((false, None), |r| r.value.clone());
        let (trashed, trashed_at) = self.trash.as_ref().map_or((false, None), |r| r.value);

        let meta = DocMeta {
            title: self
                .title
                .as_ref()
                .map_or_else(String::new, |r| r.value.clone()),
            icon: self.icon.as_ref().and_then(|r| r.value.clone()),
            cover_blob_hash: self.cover_blob_hash.as_ref().and_then(|r| r.value.clone()),
            primary_mode: self.mode.as_ref().map_or(DocMode::Page, |r| r.value),
            paper_stock: self.paper_stock.as_ref().and_then(|r| r.value),
            full_width: self.full_width.as_ref().and_then(|r| r.value),
            tags,
            folder_id: self.folder_id.as_ref().and_then(|r| r.value.clone()),
            favorite: self.favorite.as_ref().is_some_and(|r| r.value),
            is_template: self.is_template.as_ref().is_some_and(|r| r.value),
            is_journal,
            journal_date,
            trashed,
            trashed_at,
            properties,
            created_at,
            updated_at,
        };

        // 2. Block tree (strictly reachable, acyclic, sorted by (position, block_id))
        let directly_live: BTreeSet<&str> = self
            .blocks
            .iter()
            .filter_map(|(id, b)| {
                if b.created.is_some()
                    && b.tombstone.is_none()
                    && b.kind.is_some()
                    && b.placement.is_some()
                {
                    Some(id.as_str())
                } else {
                    None
                }
            })
            .collect();

        let reachable_live: BTreeSet<&str> = directly_live
            .iter()
            .copied()
            .filter(|&id| is_block_reachable_from_root(&self.blocks, &directly_live, id))
            .collect();

        let mut children_by_parent: BTreeMap<Option<BlockId>, Vec<(String, BlockId)>> =
            BTreeMap::new();
        for &id in &reachable_live {
            if let Some(placement) = self.blocks.get(id).and_then(|b| b.placement.as_ref()) {
                let (parent_id, pos) = &placement.value;
                children_by_parent
                    .entry(parent_id.clone())
                    .or_default()
                    .push((pos.clone(), id.to_string()));
            }
        }
        for siblings in children_by_parent.values_mut() {
            siblings.sort();
        }

        let root_block_ids: Vec<BlockId> = children_by_parent
            .get(&None)
            .map(|list| list.iter().map(|(_, id)| id.clone()).collect())
            .unwrap_or_default();

        let mut blocks = BTreeMap::new();
        for &id in &reachable_live {
            let state = &self.blocks[id];
            let (_, b_created) = state.created.as_ref().expect("live block has created");
            let placement = state.placement.as_ref().expect("live block has placement");
            let kind_reg = state.kind.as_ref().expect("live block has kind");

            let mut b_updated = (*b_created).max(placement.timestamp).max(kind_reg.timestamp);
            let content = if let Some(c) = &state.content {
                b_updated = b_updated.max(c.timestamp);
                c.value.clone()
            } else {
                Vec::new()
            };

            let children = children_by_parent
                .get(&Some(id.to_string()))
                .map(|list| list.iter().map(|(_, cid)| cid.clone()).collect())
                .unwrap_or_default();

            blocks.insert(
                id.to_string(),
                Block {
                    id: id.to_string(),
                    parent_id: placement.value.0.clone(),
                    kind: kind_reg.value.clone(),
                    content,
                    children,
                    created_at: *b_created,
                    updated_at: b_updated,
                },
            );
        }

        // 3. Edgeless elements
        let mut elements = BTreeMap::new();
        for (elem_id, state) in &self.elements {
            let Some((_, e_created)) = &state.created else {
                continue;
            };
            if state.tombstone.is_some() {
                continue;
            }
            let Some(kind_reg) = &state.kind else {
                continue;
            };

            let mut e_updated = (*e_created).max(kind_reg.timestamp);
            let (xywh, rotate) = if let Some(g) = &state.geometry {
                e_updated = e_updated.max(g.timestamp);
                g.value
            } else {
                (XYWH::default(), 0.0)
            };
            let z_index = if let Some(z) = &state.z_index {
                e_updated = e_updated.max(z.timestamp);
                z.value
            } else {
                0
            };
            let locked = if let Some(l) = &state.locked {
                e_updated = e_updated.max(l.timestamp);
                l.value
            } else {
                false
            };
            let opacity = if let Some(o) = &state.opacity {
                e_updated = e_updated.max(o.timestamp);
                o.value
            } else {
                1.0
            };
            let (group_id, frame_id) = if let Some(c) = &state.container {
                e_updated = e_updated.max(c.timestamp);
                c.value.clone()
            } else {
                (None, None)
            };

            elements.insert(
                elem_id.clone(),
                EdgelessElement {
                    id: elem_id.clone(),
                    xywh,
                    rotate,
                    z_index,
                    locked,
                    opacity,
                    group_id,
                    frame_id,
                    kind: kind_reg.value.clone(),
                    created_at: *e_created,
                    updated_at: e_updated,
                },
            );
        }

        // 4. Inline databases
        let mut databases = BTreeMap::new();
        for (db_id, db_state) in &self.databases {
            let Some((_, db_created)) = &db_state.created else {
                continue;
            };
            if db_state.tombstone.is_some() {
                continue;
            }

            let mut db_updated = *db_created;
            let title = if let Some(t) = &db_state.title {
                db_updated = db_updated.max(t.timestamp);
                t.value.clone()
            } else {
                String::new()
            };
            let active_view_id = if let Some(v) = &db_state.active_view_id {
                db_updated = db_updated.max(v.timestamp);
                v.value.clone()
            } else {
                String::new()
            };

            let tombstoned_cols: BTreeSet<&str> = db_state
                .columns
                .iter()
                .filter_map(|(id, c)| c.tombstone.as_ref().map(|_| id.as_str()))
                .collect();

            // Columns
            let mut ordered_cols: Vec<(String, String, DbColumn)> = Vec::new();
            for (col_id, col_state) in &db_state.columns {
                if let Some((_, ts)) = &col_state.tombstone {
                    db_updated = db_updated.max(*ts);
                    continue;
                }
                if let Some((_, ts)) = &col_state.created {
                    db_updated = db_updated.max(*ts);
                }
                if let Some(r) = &col_state.column {
                    db_updated = db_updated.max(r.timestamp);
                }
                if let Some(r) = &col_state.position {
                    db_updated = db_updated.max(r.timestamp);
                }
                if col_state.created.is_some()
                    && let Some(col_reg) = &col_state.column
                {
                    let pos = col_state
                        .position
                        .as_ref()
                        .map_or_else(String::new, |p| p.value.clone());
                    ordered_cols.push((pos, col_id.clone(), col_reg.value.clone()));
                }
            }
            ordered_cols.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            let columns: Vec<DbColumn> = ordered_cols.into_iter().map(|(_, _, c)| c).collect();

            // Rows
            let mut rows: Vec<DbRow> = Vec::new();
            for (row_id, row_state) in &db_state.rows {
                if let Some((_, ts)) = &row_state.tombstone {
                    db_updated = db_updated.max(*ts);
                    continue;
                }
                if let Some((_, ts)) = &row_state.created {
                    db_updated = db_updated.max(*ts);
                }
                if let Some(r) = &row_state.doc_id {
                    db_updated = db_updated.max(r.timestamp);
                }
                if let Some(r) = &row_state.order {
                    db_updated = db_updated.max(r.timestamp);
                }
                for (col_id, slot) in &row_state.cells {
                    if tombstoned_cols.contains(col_id.as_str()) {
                        continue;
                    }
                    if let Some(r) = slot {
                        db_updated = db_updated.max(r.timestamp);
                    }
                }

                let Some((_, r_created)) = &row_state.created else {
                    continue;
                };
                let mut r_updated = *r_created;
                let row_doc_id = if let Some(d) = &row_state.doc_id {
                    r_updated = r_updated.max(d.timestamp);
                    d.value.clone()
                } else {
                    None
                };
                let order = if let Some(o) = &row_state.order {
                    r_updated = r_updated.max(o.timestamp);
                    o.value
                } else {
                    0
                };
                let mut cells = HashMap::new();
                for (col_id, slot) in &row_state.cells {
                    if tombstoned_cols.contains(col_id.as_str()) {
                        continue;
                    }
                    if let Some(r) = slot {
                        r_updated = r_updated.max(r.timestamp);
                        if let Some(val) = &r.value {
                            cells.insert(col_id.clone(), val.clone());
                        }
                    }
                }
                rows.push(DbRow {
                    id: row_id.clone(),
                    doc_id: row_doc_id,
                    cells,
                    order,
                    created_at: *r_created,
                    updated_at: r_updated,
                });
            }
            rows.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));

            // Views
            let mut ordered_views: Vec<(String, String, DbView)> = Vec::new();
            for (view_id, view_state) in &db_state.views {
                if let Some((_, ts)) = &view_state.tombstone {
                    db_updated = db_updated.max(*ts);
                    continue;
                }
                if let Some((_, ts)) = &view_state.created {
                    db_updated = db_updated.max(*ts);
                }
                if let Some(r) = &view_state.position {
                    db_updated = db_updated.max(r.timestamp);
                }
                if let Some(r) = &view_state.meta {
                    db_updated = db_updated.max(r.timestamp);
                }
                if let Some(r) = &view_state.filters {
                    db_updated = db_updated.max(r.timestamp);
                }
                if let Some(r) = &view_state.sorts {
                    db_updated = db_updated.max(r.timestamp);
                }
                if let Some(r) = &view_state.group_by {
                    db_updated = db_updated.max(r.timestamp);
                }

                if view_state.created.is_some()
                    && let Some(meta_reg) = &view_state.meta
                {
                    let pos = view_state
                        .position
                        .as_ref()
                        .map_or_else(String::new, |p| p.value.clone());
                    let patch = &meta_reg.value;
                    let view = DbView {
                        id: view_id.clone(),
                        name: patch.name.clone(),
                        kind: patch.kind,
                        filters: view_state
                            .filters
                            .as_ref()
                            .map_or_else(Vec::new, |f| f.value.clone()),
                        sorts: view_state
                            .sorts
                            .as_ref()
                            .map_or_else(Vec::new, |s| s.value.clone()),
                        group_by: view_state.group_by.as_ref().and_then(|g| g.value.clone()),
                        hidden_column_ids: patch.hidden_column_ids.clone(),
                        column_widths: patch.column_widths.clone(),
                        date_column_id: patch.date_column_id.clone(),
                        cover_column_id: patch.cover_column_id.clone(),
                    };
                    ordered_views.push((pos, view_id.clone(), view));
                }
            }
            ordered_views.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            let views: Vec<DbView> = ordered_views.into_iter().map(|(_, _, v)| v).collect();

            databases.insert(
                db_id.clone(),
                DatabaseModel {
                    id: db_id.clone(),
                    workspace_id: workspace_id.clone(),
                    doc_id: doc_id.clone(),
                    title,
                    columns,
                    rows,
                    views,
                    active_view_id,
                    created_at: *db_created,
                    updated_at: db_updated,
                },
            );
        }

        let doc = Doc {
            id: doc_id.clone(),
            workspace_id: workspace_id.clone(),
            meta,
            root_block_ids,
            blocks,
            elements,
            viewport: self.viewport.as_ref().map_or_else(Viewport::default, |r| r.value),
            comments: Vec::new(),
            revision,
        };

        MaterializedState { doc, databases }
    }
}

fn view_to_meta_patch(view: &DbView) -> DbViewMetaPatch {
    DbViewMetaPatch {
        name: view.name.clone(),
        kind: view.kind,
        hidden_column_ids: view.hidden_column_ids.clone(),
        column_widths: view.column_widths.clone(),
        date_column_id: view.date_column_id.clone(),
        cover_column_id: view.cover_column_id.clone(),
    }
}

fn would_create_block_cycle(
    blocks: &BTreeMap<BlockId, BlockState>,
    block_id: &str,
    new_parent_id: Option<&str>,
) -> bool {
    let mut cursor = new_parent_id;
    let mut visited = BTreeSet::new();
    while let Some(curr) = cursor {
        if curr == block_id {
            return true;
        }
        if !visited.insert(curr) {
            return true;
        }
        cursor = blocks
            .get(curr)
            .and_then(|b| b.placement.as_ref())
            .and_then(|p| p.value.0.as_deref());
    }
    false
}

fn is_block_reachable_from_root(
    blocks: &BTreeMap<BlockId, BlockState>,
    directly_live: &BTreeSet<&str>,
    start_id: &str,
) -> bool {
    let mut cursor = Some(start_id);
    let mut visited = BTreeSet::new();
    while let Some(curr) = cursor {
        if !directly_live.contains(curr) || !visited.insert(curr) {
            return false;
        }
        cursor = blocks
            .get(curr)
            .and_then(|b| b.placement.as_ref())
            .and_then(|p| p.value.0.as_deref());
    }
    true
}

/// Simulate block-placement replay on `keep` and locate any predecessor placement ops from the
/// full log that must be retained so that immutable ops replay to the exact same block tree.
fn find_missing_move_predecessors(
    all_ops: &BTreeMap<OpId, CrdtOp>,
    full_reduced: &ReducedState,
    keep: &BTreeSet<OpId>,
) -> BTreeSet<OpId> {
    let mut sim_parents: BTreeMap<BlockId, Option<BlockId>> = BTreeMap::new();
    let mut needed = BTreeSet::new();

    for op_id in keep {
        let Some(op) = all_ops.get(op_id) else {
            continue;
        };
        match &op.payload {
            OpPayload::InsertBlock {
                block_id,
                parent_id,
                ..
            } => {
                let sim_parent = if would_cycle_in_map(&sim_parents, block_id, parent_id.as_deref())
                {
                    None
                } else {
                    parent_id.clone()
                };
                if let Some(full_parent) = full_reduced
                    .accepted_block_placements
                    .get(block_id)
                    .and_then(|hist| hist.iter().find(|(id, _)| id == op_id))
                    .map(|(_, p)| p)
                    && sim_parent != *full_parent
                {
                    collect_divergent_ancestors(
                        full_reduced,
                        &sim_parents,
                        op_id,
                        block_id,
                        parent_id.as_deref(),
                        &mut needed,
                    );
                }
                sim_parents.insert(block_id.clone(), sim_parent);
            }
            OpPayload::MoveBlock {
                block_id,
                new_parent_id,
                ..
            } => {
                let was_accepted = full_reduced
                    .accepted_block_placements
                    .get(block_id)
                    .is_some_and(|hist| hist.iter().any(|(id, _)| id == op_id));
                if !was_accepted {
                    continue;
                }
                if would_cycle_in_map(&sim_parents, block_id, new_parent_id.as_deref()) {
                    collect_divergent_ancestors(
                        full_reduced,
                        &sim_parents,
                        op_id,
                        block_id,
                        new_parent_id.as_deref(),
                        &mut needed,
                    );
                } else {
                    sim_parents.insert(block_id.clone(), new_parent_id.clone());
                }
            }
            _ => {}
        }
    }

    needed
}

fn collect_divergent_ancestors(
    full_reduced: &ReducedState,
    sim_parents: &BTreeMap<BlockId, Option<BlockId>>,
    op_id: &OpId,
    block_id: &str,
    start_parent: Option<&str>,
    needed: &mut BTreeSet<OpId>,
) {
    // Walk both simulated and full ancestor chains starting at `start_parent` up to `block_id`,
    // pulling in the most recent full-log placement prior to `op_id` for any divergent node.
    for walk_full in [false, true] {
        let mut cursor: Option<String> = start_parent.map(str::to_owned);
        let mut visited = BTreeSet::new();
        while let Some(node) = cursor {
            if !visited.insert(node.clone()) {
                break;
            }
            let full_entry = full_reduced
                .accepted_block_placements
                .get(&node)
                .and_then(|hist| hist.iter().rev().find(|(id, _)| id < op_id));
            let sim_parent = sim_parents.get(&node).and_then(Clone::clone);
            if let Some((pred_op_id, full_parent)) = full_entry
                && sim_parent != *full_parent
            {
                needed.insert(pred_op_id.clone());
            }
            if node == block_id {
                break;
            }
            cursor = if walk_full {
                full_entry.and_then(|(_, p)| p.clone())
            } else {
                sim_parent
            };
        }
    }
}

fn would_cycle_in_map(
    parents: &BTreeMap<BlockId, Option<BlockId>>,
    block_id: &str,
    new_parent_id: Option<&str>,
) -> bool {
    let mut cursor = new_parent_id;
    let mut visited = BTreeSet::new();
    while let Some(curr) = cursor {
        if curr == block_id {
            return true;
        }
        if !visited.insert(curr) {
            return true;
        }
        cursor = parents.get(curr).and_then(|p| p.as_deref());
    }
    false
}
