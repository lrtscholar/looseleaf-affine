//! Internal mutable engine state: SQLite storage, FTS5 search index sync,
//! CRDT op-log persistence, and lockstep per-document Undo/Redo stacks.

use std::collections::{HashMap, VecDeque};

use la_crdt::{DEFAULT_MAX_HISTORY, DocOpLog, OpPayload, UndoRegistry, UndoStep};
use la_model::{DatabaseModel, Doc, DocId, Workspace};
use la_storage::{DocBundle, Storage};

use crate::error::{EngineError, EngineResult};

/// Synchronized database snapshots matching each entry in a document's [`la_crdt::UndoManager`].
#[derive(Debug, Default)]
pub(crate) struct DbUndoStacks {
    undo: VecDeque<(Vec<DatabaseModel>, Vec<DatabaseModel>)>,
    redo: Vec<(Vec<DatabaseModel>, Vec<DatabaseModel>)>,
}

impl DbUndoStacks {
    fn push(&mut self, before: Vec<DatabaseModel>, after: Vec<DatabaseModel>, max_depth: usize) {
        self.redo.clear();
        if max_depth == 0 {
            return;
        }
        self.undo.push_back((before, after));
        while self.undo.len() > max_depth {
            self.undo.pop_front();
        }
    }

    fn undo(&mut self) -> Option<Vec<DatabaseModel>> {
        let entry = self.undo.pop_back()?;
        let restored = entry.0.clone();
        self.redo.push(entry);
        Some(restored)
    }

    fn redo(&mut self, max_depth: usize) -> Option<Vec<DatabaseModel>> {
        let entry = self.redo.pop()?;
        let restored = entry.1.clone();
        if max_depth > 0 {
            self.undo.push_back(entry);
            while self.undo.len() > max_depth {
                self.undo.pop_front();
            }
        }
        Some(restored)
    }
}

/// Interior engine state protected by `Arc<parking_lot::Mutex<EngineInner>>`.
#[derive(Debug)]
pub(crate) struct EngineInner {
    pub(crate) storage: Storage,
    pub(crate) undo: UndoRegistry,
    pub(crate) db_undo: HashMap<DocId, DbUndoStacks>,
    pub(crate) op_logs: HashMap<DocId, DocOpLog>,
    pub(crate) actor_id: String,
}

impl EngineInner {
    pub(crate) fn new(storage: Storage) -> EngineResult<Self> {
        la_search::init(storage.conn())?;
        Ok(Self {
            storage,
            undo: UndoRegistry::new(),
            db_undo: HashMap::new(),
            op_logs: HashMap::new(),
            actor_id: "local-engine".to_owned(),
        })
    }

    pub(crate) fn require_workspace(&self, workspace_id: &str) -> EngineResult<Workspace> {
        self.storage
            .get_workspace(workspace_id)?
            .ok_or_else(|| EngineError::NotFound(format!("workspace '{workspace_id}' not found")))
    }

    pub(crate) fn require_doc(&self, workspace_id: &str, doc_id: &str) -> EngineResult<Doc> {
        let doc = self
            .storage
            .load_doc(doc_id)?
            .ok_or_else(|| EngineError::NotFound(format!("document '{doc_id}' not found")))?;
        if doc.workspace_id != workspace_id {
            return Err(EngineError::NotFound(format!(
                "document '{doc_id}' not found in workspace '{workspace_id}'"
            )));
        }
        Ok(doc)
    }

    pub(crate) fn require_doc_bundle(
        &self,
        workspace_id: &str,
        doc_id: &str,
    ) -> EngineResult<DocBundle> {
        let bundle = self
            .storage
            .load_doc_bundle(doc_id)?
            .ok_or_else(|| EngineError::NotFound(format!("document '{doc_id}' not found")))?;
        if bundle.doc.workspace_id != workspace_id {
            return Err(EngineError::NotFound(format!(
                "document '{doc_id}' not found in workspace '{workspace_id}'"
            )));
        }
        Ok(bundle)
    }

    pub(crate) fn require_database(
        &self,
        workspace_id: &str,
        database_id: &str,
    ) -> EngineResult<DatabaseModel> {
        let db = self
            .storage
            .get_database(database_id)?
            .ok_or_else(|| EngineError::NotFound(format!("database '{database_id}' not found")))?;
        if db.workspace_id != workspace_id {
            return Err(EngineError::NotFound(format!(
                "database '{database_id}' not found in workspace '{workspace_id}'"
            )));
        }
        Ok(db)
    }

    /// Append CRDT operations to the in-memory `DocOpLog` and persist them to SQLite `op_logs`.
    pub(crate) fn record_crdt_ops(&mut self, doc: &Doc, payloads: Vec<OpPayload>) -> EngineResult<()> {
        if payloads.is_empty() {
            return Ok(());
        }
        let log = self.op_logs.entry(doc.id.clone()).or_insert_with(|| {
            DocOpLog::with_created_at(&doc.workspace_id, &doc.id, doc.meta.created_at)
        });
        for payload in payloads {
            let op = log.record_local(&self.actor_id, payload);
            let json = serde_json::to_string(&op)?;
            self.storage.append_op_log_auto(&doc.id, &json)?;
        }
        Ok(())
    }

    /// Reindex a document and its attached databases in SQLite FTS5, link graph, and 256-d INT8 vectors.
    pub(crate) fn reindex_doc(&self, doc_id: &str) -> EngineResult<()> {
        if let Some(bundle) = self.storage.load_doc_bundle(doc_id)? {
            la_search::reindex_doc(self.storage.conn(), &bundle)?;
            la_search::reindex_doc_vectors(self.storage.conn(), &bundle)?;
        }
        Ok(())
    }

    /// Record a document mutation into the undo stack, persist `after`, log CRDT ops, and reindex FTS5 + vectors.
    pub(crate) fn commit_doc_change(
        &mut self,
        before: Doc,
        after: &Doc,
        label: &str,
        ops: Vec<OpPayload>,
    ) -> EngineResult<()> {
        let current_dbs = self.storage.list_databases_for_doc(&after.id)?;
        self.push_undo_pair(
            before,
            after.clone(),
            current_dbs.clone(),
            current_dbs,
            label,
        );
        self.storage.save_doc(after)?;
        self.record_crdt_ops(after, ops)?;
        self.reindex_doc(&after.id)?;
        Ok(())
    }

    /// Record a document+database bundle mutation into the undo stack, persist atomically, log CRDT ops,
    /// and reindex FTS5 + vectors.
    pub(crate) fn commit_bundle_change(
        &mut self,
        before_doc: Doc,
        after_doc: &Doc,
        before_dbs: Vec<DatabaseModel>,
        after_dbs: Vec<DatabaseModel>,
        label: &str,
        ops: Vec<OpPayload>,
    ) -> EngineResult<()> {
        self.push_undo_pair(
            before_doc,
            after_doc.clone(),
            before_dbs,
            after_dbs.clone(),
            label,
        );
        let bundle = DocBundle::new(after_doc.clone(), after_dbs);
        self.storage.save_doc_bundle(&bundle)?;
        self.record_crdt_ops(after_doc, ops)?;
        la_search::reindex_doc(self.storage.conn(), &bundle)?;
        la_search::reindex_doc_vectors(self.storage.conn(), &bundle)?;
        Ok(())
    }

    fn push_undo_pair(
        &mut self,
        before_doc: Doc,
        after_doc: Doc,
        before_dbs: Vec<DatabaseModel>,
        after_dbs: Vec<DatabaseModel>,
        label: &str,
    ) {
        if before_doc == after_doc {
            return;
        }
        let doc_id = after_doc.id.clone();
        let mgr = self.undo.get_or_create(&doc_id);
        let max_depth = mgr.max_depth();
        mgr.push_change(before_doc, after_doc, label);
        self.db_undo
            .entry(doc_id)
            .or_default()
            .push(before_dbs, after_dbs, max_depth);
    }

    /// Execute Undo for `doc_id`, restoring both the `Doc` and its attached `DatabaseModel`s
    /// and updating SQLite storage + FTS5/vector search indexes.
    pub(crate) fn apply_undo(&mut self, doc_id: &str) -> EngineResult<Option<UndoStep>> {
        let Some(step) = self.undo.get_or_create(doc_id).undo() else {
            return Ok(None);
        };
        let restored_dbs = self
            .db_undo
            .entry(doc_id.to_owned())
            .or_default()
            .undo();
        match restored_dbs {
            Some(dbs) => {
                let bundle = DocBundle::new(step.doc.clone(), dbs);
                self.storage.save_doc_bundle(&bundle)?;
                la_search::reindex_doc(self.storage.conn(), &bundle)?;
                la_search::reindex_doc_vectors(self.storage.conn(), &bundle)?;
            }
            None => {
                self.storage.save_doc(&step.doc)?;
                self.reindex_doc(doc_id)?;
            }
        }
        Ok(Some(step))
    }

    /// Execute Redo for `doc_id`, restoring both the `Doc` and its attached `DatabaseModel`s
    /// and updating SQLite storage + FTS5/vector search indexes.
    pub(crate) fn apply_redo(&mut self, doc_id: &str) -> EngineResult<Option<UndoStep>> {
        let max_depth = self.undo.get_or_create(doc_id).max_depth();
        let Some(step) = self.undo.get_or_create(doc_id).redo() else {
            return Ok(None);
        };
        let restored_dbs = self
            .db_undo
            .entry(doc_id.to_owned())
            .or_default()
            .redo(max_depth.max(DEFAULT_MAX_HISTORY));
        match restored_dbs {
            Some(dbs) => {
                let bundle = DocBundle::new(step.doc.clone(), dbs);
                self.storage.save_doc_bundle(&bundle)?;
                la_search::reindex_doc(self.storage.conn(), &bundle)?;
                la_search::reindex_doc_vectors(self.storage.conn(), &bundle)?;
            }
            None => {
                self.storage.save_doc(&step.doc)?;
                self.reindex_doc(doc_id)?;
            }
        }
        Ok(Some(step))
    }

    /// Clear all in-memory history, search, and vector entries for a permanently deleted document.
    pub(crate) fn purge_doc_ephemeral(&mut self, doc_id: &str) -> EngineResult<()> {
        la_search::remove_doc(self.storage.conn(), doc_id)?;
        la_storage::delete_doc_ai_vectors_on_conn(self.storage.conn(), doc_id)?;
        self.undo.remove(doc_id);
        self.db_undo.remove(doc_id);
        self.op_logs.remove(doc_id);
        Ok(())
    }

    /// Ensure existing workspaces have populated FTS5 and 256-d INT8 vector index rows.
    pub(crate) fn ensure_search_index_populated(&self) -> EngineResult<()> {
        let workspaces = self.storage.list_workspaces()?;
        for ws in &workspaces {
            let doc_count: i64 = self.storage.conn().query_row(
                "SELECT COUNT(*) FROM docs WHERE workspace_id = ?1",
                [&ws.id],
                |r| r.get(0),
            ).map_err(la_storage::StorageError::from)?;
            if doc_count == 0 {
                continue;
            }
            let indexed_count: i64 = self.storage.conn().query_row(
                "SELECT COUNT(*) FROM search_doc_meta WHERE workspace_id = ?1",
                [&ws.id],
                |r| r.get(0),
            ).map_err(la_storage::StorageError::from)?;
            if indexed_count == 0 {
                la_search::reindex_workspace(self.storage.conn(), &ws.id)?;
            }
            let active_doc_count: i64 = self.storage.conn().query_row(
                "SELECT COUNT(*) FROM docs WHERE workspace_id = ?1 AND is_trashed = 0",
                [&ws.id],
                |r| r.get(0),
            ).map_err(la_storage::StorageError::from)?;
            if active_doc_count > 0 && self.storage.count_ai_vectors(&ws.id)? == 0 {
                la_search::reindex_workspace_vectors(self.storage.conn(), &ws.id)?;
            }
        }
        Ok(())
    }
}
