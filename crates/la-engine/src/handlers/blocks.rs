//! RPC handlers for Page-mode block trees and block ↔ database conversions.

use std::collections::{BTreeMap, HashSet};

use chrono::Utc;
use la_crdt::{OpPayload, initial_key};
use la_model::{
    Block, BlockId, BlockKind, DatabaseId, DatabaseModel, Doc, DocId, RichTextSpan, RpcData,
    WorkspaceId, new_id,
};

use crate::error::{EngineError, EngineResult};
use crate::state::EngineInner;

fn is_descendant(doc: &Doc, ancestor_id: &str, candidate_id: &str) -> bool {
    let mut visited = HashSet::new();
    let mut current = Some(candidate_id);
    while let Some(id) = current {
        if id == ancestor_id {
            return true;
        }
        if !visited.insert(id) {
            break;
        }
        current = doc
            .blocks
            .get(id)
            .and_then(|b| b.parent_id.as_deref());
    }
    false
}

fn collect_subtree(doc: &Doc, block_id: &str, out: &mut Vec<BlockId>, visited: &mut HashSet<String>) {
    if !visited.insert(block_id.to_owned()) {
        return;
    }
    out.push(block_id.to_owned());
    if let Some(block) = doc.blocks.get(block_id) {
        let children = block.children.clone();
        for child_id in children {
            collect_subtree(doc, &child_id, out, visited);
        }
    }
}

pub(crate) fn insert_block(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    parent_id: Option<BlockId>,
    after_block_id: Option<BlockId>,
    kind: BlockKind,
    content: Vec<RichTextSpan>,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    if let Some(ref pid) = parent_id
        && !doc.blocks.contains_key(pid)
    {
        return Err(EngineError::NotFound(format!(
            "parent block '{pid}' not found in document '{doc_id}'"
        )));
    }

    let before = doc.clone();
    let now = Utc::now();
    let block = Block {
        id: new_id(),
        parent_id: parent_id.clone(),
        kind,
        content,
        children: Vec::new(),
        created_at: now,
        updated_at: now,
    };

    let siblings = match &parent_id {
        Some(pid) => &mut doc
            .blocks
            .get_mut(pid)
            .expect("parent block verified above")
            .children,
        None => &mut doc.root_block_ids,
    };

    if let Some(ref after_id) = after_block_id
        && let Some(pos) = siblings.iter().position(|id| id == after_id)
    {
        siblings.insert(pos + 1, block.id.clone());
    } else {
        siblings.push(block.id.clone());
    }

    doc.blocks.insert(block.id.clone(), block.clone());
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    let op = OpPayload::InsertBlock {
        block_id: block.id.clone(),
        parent_id,
        position: initial_key(),
        kind: Box::new(block.kind.clone()),
        content: block.content.clone(),
    };
    inner.commit_doc_change(before, &doc, "Insert block", vec![op])?;
    Ok(RpcData::Block(Box::new(block)))
}

pub(crate) fn update_block(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    block_id: &BlockId,
    kind: Option<BlockKind>,
    content: Option<Vec<RichTextSpan>>,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    if !doc.blocks.contains_key(block_id) {
        return Err(EngineError::NotFound(format!(
            "block '{block_id}' not found in document '{doc_id}'"
        )));
    }

    let before = doc.clone();
    let now = Utc::now();
    let mut ops = Vec::new();

    let updated = {
        let block = doc
            .blocks
            .get_mut(block_id)
            .expect("block verified above");
        if let Some(new_kind) = kind {
            block.kind = new_kind.clone();
            ops.push(OpPayload::UpdateBlockKind {
                block_id: block_id.clone(),
                kind: Box::new(new_kind),
            });
        }
        if let Some(new_content) = content {
            block.content = new_content.clone();
            ops.push(OpPayload::UpdateBlockContent {
                block_id: block_id.clone(),
                content: new_content,
            });
        }
        block.updated_at = now;
        block.clone()
    };

    if !ops.is_empty() {
        doc.meta.updated_at = now;
        doc.revision = doc.revision.saturating_add(1);
        inner.commit_doc_change(before, &doc, "Update block", ops)?;
    }

    Ok(RpcData::Block(Box::new(updated)))
}

pub(crate) fn move_block(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    block_id: &BlockId,
    new_parent_id: Option<BlockId>,
    index: usize,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    if !doc.blocks.contains_key(block_id) {
        return Err(EngineError::NotFound(format!(
            "block '{block_id}' not found in document '{doc_id}'"
        )));
    }
    if let Some(ref np) = new_parent_id {
        if !doc.blocks.contains_key(np) {
            return Err(EngineError::NotFound(format!(
                "target parent block '{np}' not found in document '{doc_id}'"
            )));
        }
        if is_descendant(&doc, block_id, np) {
            return Err(EngineError::ValidationFailed(format!(
                "cannot move block '{block_id}' into itself or its descendant '{np}'"
            )));
        }
    }

    let before = doc.clone();
    let now = Utc::now();

    let old_parent_id = doc
        .blocks
        .get(block_id)
        .and_then(|b| b.parent_id.clone());

    match old_parent_id {
        Some(ref pid) => {
            if let Some(parent) = doc.blocks.get_mut(pid) {
                parent.children.retain(|id| id != block_id);
            }
        }
        None => {
            doc.root_block_ids.retain(|id| id != block_id);
        }
    }

    let target_siblings = match &new_parent_id {
        Some(pid) => &mut doc
            .blocks
            .get_mut(pid)
            .expect("target parent verified above")
            .children,
        None => &mut doc.root_block_ids,
    };
    let insert_at = index.min(target_siblings.len());
    target_siblings.insert(insert_at, block_id.clone());

    if let Some(blk) = doc.blocks.get_mut(block_id) {
        blk.parent_id = new_parent_id.clone();
        blk.updated_at = now;
    }

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    inner.commit_doc_change(
        before,
        &doc,
        "Move block",
        vec![OpPayload::MoveBlock {
            block_id: block_id.clone(),
            new_parent_id,
            position: initial_key(),
        }],
    )?;
    Ok(RpcData::Doc(Box::new(doc)))
}

pub(crate) fn delete_block(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    block_id: &BlockId,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    if !doc.blocks.contains_key(block_id) {
        return Err(EngineError::NotFound(format!(
            "block '{block_id}' not found in document '{doc_id}'"
        )));
    }

    let before = doc.clone();
    let now = Utc::now();

    let parent_id = doc
        .blocks
        .get(block_id)
        .and_then(|b| b.parent_id.clone());
    match parent_id {
        Some(ref pid) => {
            if let Some(parent) = doc.blocks.get_mut(pid) {
                parent.children.retain(|id| id != block_id);
            }
        }
        None => {
            doc.root_block_ids.retain(|id| id != block_id);
        }
    }

    let mut to_remove = Vec::new();
    let mut visited = HashSet::new();
    collect_subtree(&doc, block_id, &mut to_remove, &mut visited);

    let mut ops = Vec::with_capacity(to_remove.len());
    for id in &to_remove {
        doc.blocks.remove(id);
        ops.push(OpPayload::DeleteBlock {
            block_id: id.clone(),
        });
    }

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Delete block", ops)?;
    Ok(RpcData::Doc(Box::new(doc)))
}

pub(crate) fn replace_doc_blocks(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    root_block_ids: Vec<BlockId>,
    blocks: BTreeMap<BlockId, Block>,
) -> EngineResult<RpcData> {
    for rid in &root_block_ids {
        if !blocks.contains_key(rid) {
            return Err(EngineError::ValidationFailed(format!(
                "rootBlockId '{rid}' is missing from blocks map"
            )));
        }
    }
    for (id, blk) in &blocks {
        if blk.id != *id {
            return Err(EngineError::ValidationFailed(format!(
                "block map key '{id}' does not match block.id '{}'",
                blk.id
            )));
        }
        for cid in &blk.children {
            if !blocks.contains_key(cid) {
                return Err(EngineError::ValidationFailed(format!(
                    "child block '{cid}' referenced by '{id}' is missing from blocks map"
                )));
            }
        }
    }

    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();

    let mut ops = Vec::new();
    for old_id in before.blocks.keys() {
        if !blocks.contains_key(old_id) {
            ops.push(OpPayload::DeleteBlock {
                block_id: old_id.clone(),
            });
        }
    }
    for blk in blocks.values() {
        ops.push(OpPayload::InsertBlock {
            block_id: blk.id.clone(),
            parent_id: blk.parent_id.clone(),
            position: initial_key(),
            kind: Box::new(blk.kind.clone()),
            content: blk.content.clone(),
        });
    }

    doc.root_block_ids = root_block_ids;
    doc.blocks = blocks;
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    inner.commit_doc_change(before, &doc, "Replace document blocks", ops)?;
    Ok(RpcData::Doc(Box::new(doc)))
}

/// Convert a selection of document blocks into an inline [`DatabaseModel`], replacing those
/// blocks with a `BlockKind::Database` block inside an atomic undo step.
pub(crate) fn convert_blocks_to_database(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    block_ids: &[BlockId],
    title: &str,
) -> EngineResult<(Doc, DatabaseModel)> {
    let bundle = inner.require_doc_bundle(workspace_id, doc_id)?;
    let before_doc = bundle.doc.clone();
    let before_dbs = bundle.databases.clone();
    let mut doc = bundle.doc;
    let mut dbs = bundle.databases;

    let selected: Vec<Block> = block_ids
        .iter()
        .filter_map(|id| doc.blocks.get(id).cloned())
        .collect();
    if selected.is_empty() {
        return Err(EngineError::ValidationFailed(
            "no matching blocks provided to convert to database".to_owned(),
        ));
    }

    let mut db = la_query::blocks_to_database(&selected, title);
    db.workspace_id = workspace_id.clone();
    db.doc_id = doc_id.clone();
    let now = Utc::now();
    let db_block = Block {
        id: new_id(),
        parent_id: None,
        kind: BlockKind::Database {
            database_id: db.id.clone(),
        },
        content: Vec::new(),
        children: Vec::new(),
        created_at: now,
        updated_at: now,
    };

    // Determine insertion point at first selected root block (or end of root list).
    let insert_pos = doc
        .root_block_ids
        .iter()
        .position(|id| block_ids.contains(id))
        .unwrap_or(doc.root_block_ids.len());

    // Remove converted blocks from parent lists & map.
    let remove_set: HashSet<&str> = block_ids.iter().map(String::as_str).collect();
    doc.root_block_ids.retain(|id| !remove_set.contains(id.as_str()));
    for blk in doc.blocks.values_mut() {
        blk.children.retain(|id| !remove_set.contains(id.as_str()));
    }
    for id in block_ids {
        doc.blocks.remove(id);
    }

    let pos = insert_pos.min(doc.root_block_ids.len());
    doc.root_block_ids.insert(pos, db_block.id.clone());
    doc.blocks.insert(db_block.id.clone(), db_block);
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    dbs.push(db.clone());
    inner.commit_bundle_change(
        before_doc,
        &doc,
        before_dbs,
        dbs,
        "Convert blocks to database",
        vec![OpPayload::CreateDatabase {
            database_id: db.id.clone(),
            title: db.title.clone(),
            active_view_id: db.active_view_id.clone(),
        }],
    )?;

    Ok((doc, db))
}

/// Convert an inline [`DatabaseModel`] back into Page [`Block`]s (replacing its `BlockKind::Database`
/// reference if present) inside an atomic undo step.
pub(crate) fn convert_database_to_blocks(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
) -> EngineResult<(Doc, Vec<Block>)> {
    let db = inner.require_database(workspace_id, database_id)?;
    let bundle = inner.require_doc_bundle(workspace_id, &db.doc_id)?;
    let before_doc = bundle.doc.clone();
    let before_dbs = bundle.databases.clone();
    let mut doc = bundle.doc;
    let mut dbs = bundle.databases;

    let converted = la_query::database_to_blocks(&db);
    let now = Utc::now();

    // Find the BlockKind::Database block if present.
    let db_block_id = doc.blocks.values().find_map(|b| match &b.kind {
        BlockKind::Database { database_id: did } if did == database_id => Some(b.id.clone()),
        _ => None,
    });

    let insert_pos = db_block_id
        .as_ref()
        .and_then(|bid| doc.root_block_ids.iter().position(|id| id == bid))
        .unwrap_or(doc.root_block_ids.len());

    if let Some(ref bid) = db_block_id {
        doc.root_block_ids.retain(|id| id != bid);
        for blk in doc.blocks.values_mut() {
            blk.children.retain(|id| id != bid);
        }
        doc.blocks.remove(bid);
    }

    let mut pos = insert_pos.min(doc.root_block_ids.len());
    for blk in &converted {
        if blk.parent_id.is_none() {
            doc.root_block_ids.insert(pos, blk.id.clone());
            pos += 1;
        }
        doc.blocks.insert(blk.id.clone(), blk.clone());
    }

    dbs.retain(|d| d.id != *database_id);
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    inner.commit_bundle_change(
        before_doc,
        &doc,
        before_dbs,
        dbs,
        "Convert database to blocks",
        vec![OpPayload::DeleteDatabase {
            database_id: database_id.clone(),
        }],
    )?;

    Ok((doc, converted))
}
