//! RPC handlers for Undo/Redo, document history snapshots, and local comments.

use chrono::Utc;
use la_model::{
    BlockId, CommentReply, DocId, DocSnapshot, DocSnapshotMeta, LocalComment, RpcData,
    UndoRedoResult, WorkspaceId, new_id,
};

use crate::error::{EngineError, EngineResult};
use crate::state::EngineInner;

pub(crate) fn undo(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let current = inner.require_doc(workspace_id, doc_id)?;
    if let Some(step) = inner.apply_undo(doc_id)? {
        Ok(RpcData::UndoRedo(Box::new(step.into_rpc_result())))
    } else {
        let mgr = inner.undo.get_or_create(doc_id);
        Ok(RpcData::UndoRedo(Box::new(UndoRedoResult {
            doc: current,
            applied: false,
            can_undo: mgr.can_undo(),
            can_redo: mgr.can_redo(),
        })))
    }
}

pub(crate) fn redo(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let current = inner.require_doc(workspace_id, doc_id)?;
    if let Some(step) = inner.apply_redo(doc_id)? {
        Ok(RpcData::UndoRedo(Box::new(step.into_rpc_result())))
    } else {
        let mgr = inner.undo.get_or_create(doc_id);
        Ok(RpcData::UndoRedo(Box::new(UndoRedoResult {
            doc: current,
            applied: false,
            can_undo: mgr.can_undo(),
            can_redo: mgr.can_redo(),
        })))
    }
}

pub(crate) fn create_snapshot(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    label: Option<String>,
) -> EngineResult<RpcData> {
    let doc = inner.require_doc(workspace_id, doc_id)?;
    let meta = DocSnapshotMeta {
        id: new_id(),
        doc_id: doc.id.clone(),
        workspace_id: workspace_id.clone(),
        label,
        revision: doc.revision,
        created_at: Utc::now(),
    };
    let snapshot = DocSnapshot {
        meta: meta.clone(),
        doc,
    };
    inner.storage.save_snapshot(&snapshot)?;
    Ok(RpcData::SnapshotMeta(meta))
}

pub(crate) fn list_snapshots(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let _doc = inner.require_doc(workspace_id, doc_id)?;
    let snaps = inner.storage.list_snapshots(doc_id)?;
    Ok(RpcData::SnapshotMetas(snaps))
}

pub(crate) fn get_snapshot(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    snapshot_id: &str,
) -> EngineResult<RpcData> {
    let snap = inner
        .storage
        .get_snapshot(snapshot_id)?
        .ok_or_else(|| EngineError::NotFound(format!("snapshot '{snapshot_id}' not found")))?;
    if snap.meta.workspace_id != *workspace_id {
        return Err(EngineError::NotFound(format!(
            "snapshot '{snapshot_id}' not found in workspace '{workspace_id}'"
        )));
    }
    Ok(RpcData::Snapshot(Box::new(snap)))
}

pub(crate) fn restore_snapshot(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    snapshot_id: &str,
) -> EngineResult<RpcData> {
    let current = inner.require_doc(workspace_id, doc_id)?;
    let snap = inner
        .storage
        .get_snapshot(snapshot_id)?
        .ok_or_else(|| EngineError::NotFound(format!("snapshot '{snapshot_id}' not found")))?;
    if snap.meta.workspace_id != *workspace_id || snap.meta.doc_id != *doc_id {
        return Err(EngineError::NotFound(format!(
            "snapshot '{snapshot_id}' does not belong to document '{doc_id}'"
        )));
    }

    let now = Utc::now();
    let mut restored = snap.doc;
    restored.id = current.id.clone();
    restored.workspace_id = workspace_id.clone();
    restored.revision = current.revision.saturating_add(1);
    restored.meta.updated_at = now;

    inner.commit_doc_change(current, &restored, "Restore snapshot", Vec::new())?;
    Ok(RpcData::Doc(Box::new(restored)))
}

pub(crate) fn add_comment(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    block_id: Option<BlockId>,
    anchor_quote: Option<String>,
    author: String,
    body: String,
) -> EngineResult<RpcData> {
    if body.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "comment body must not be empty".to_owned(),
        ));
    }
    let doc = inner.require_doc(workspace_id, doc_id)?;
    if let Some(ref bid) = block_id
        && !doc.blocks.contains_key(bid)
    {
        return Err(EngineError::NotFound(format!(
            "anchor block '{bid}' not found in document '{doc_id}'"
        )));
    }

    let now = Utc::now();
    let comment = LocalComment {
        id: new_id(),
        doc_id: doc_id.clone(),
        block_id,
        anchor_quote,
        author: if author.trim().is_empty() {
            "Local Author".to_owned()
        } else {
            author
        },
        body,
        resolved: false,
        replies: Vec::new(),
        created_at: now,
        updated_at: now,
    };

    inner.storage.upsert_comment(&comment)?;
    Ok(RpcData::Comment(comment))
}

pub(crate) fn reply_comment(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    comment_id: &str,
    author: String,
    body: String,
) -> EngineResult<RpcData> {
    if body.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "reply body must not be empty".to_owned(),
        ));
    }
    let _doc = inner.require_doc(workspace_id, doc_id)?;
    let mut comment = inner
        .storage
        .get_comment(comment_id)?
        .ok_or_else(|| EngineError::NotFound(format!("comment '{comment_id}' not found")))?;
    if comment.doc_id != *doc_id {
        return Err(EngineError::NotFound(format!(
            "comment '{comment_id}' not found in document '{doc_id}'"
        )));
    }

    let now = Utc::now();
    comment.replies.push(CommentReply {
        id: new_id(),
        author: if author.trim().is_empty() {
            "Local Author".to_owned()
        } else {
            author
        },
        body,
        created_at: now,
    });
    comment.updated_at = now;
    inner.storage.upsert_comment(&comment)?;
    Ok(RpcData::Comment(comment))
}

pub(crate) fn resolve_comment(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    comment_id: &str,
    resolved: bool,
) -> EngineResult<RpcData> {
    let _doc = inner.require_doc(workspace_id, doc_id)?;
    let mut comment = inner
        .storage
        .get_comment(comment_id)?
        .ok_or_else(|| EngineError::NotFound(format!("comment '{comment_id}' not found")))?;
    if comment.doc_id != *doc_id {
        return Err(EngineError::NotFound(format!(
            "comment '{comment_id}' not found in document '{doc_id}'"
        )));
    }

    comment.resolved = resolved;
    comment.updated_at = Utc::now();
    inner.storage.upsert_comment(&comment)?;
    Ok(RpcData::Comment(comment))
}

pub(crate) fn delete_comment(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    comment_id: &str,
) -> EngineResult<RpcData> {
    let _doc = inner.require_doc(workspace_id, doc_id)?;
    let comment = inner
        .storage
        .get_comment(comment_id)?
        .ok_or_else(|| EngineError::NotFound(format!("comment '{comment_id}' not found")))?;
    if comment.doc_id != *doc_id {
        return Err(EngineError::NotFound(format!(
            "comment '{comment_id}' not found in document '{doc_id}'"
        )));
    }

    inner.storage.delete_comment(comment_id)?;
    Ok(RpcData::Ack)
}
