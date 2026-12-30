//! RPC handlers for Collections, Tags, Folders, Favorites, FTS5 Search, Backlinks, and LinkGraph.

use std::collections::{HashMap, HashSet};

use chrono::Utc;
use la_model::{
    Collection, DocGroup, DocId, EvaluatedCollection, FavoriteItem, FavoriteTarget, FolderNode,
    RpcData, SearchQuery, Tag, WorkspaceId, new_id,
};
use la_query::RuleEvalContext;

use crate::error::{EngineError, EngineResult};
use crate::state::EngineInner;

// =============================================================================
// Smart Collections
// =============================================================================

pub(crate) fn list_collections(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let cols = inner.storage.list_collections(workspace_id)?;
    Ok(RpcData::Collections(cols))
}

pub(crate) fn upsert_collection(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    mut collection: Collection,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    if collection.name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "collection name must not be empty".to_owned(),
        ));
    }
    let now = Utc::now();
    if collection.id.trim().is_empty() {
        collection.id = new_id();
        collection.created_at = now;
    }
    collection.workspace_id = workspace_id.clone();
    collection.updated_at = now;

    inner.storage.upsert_collection(&collection)?;
    Ok(RpcData::Collection(Box::new(collection)))
}

pub(crate) fn delete_collection(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    collection_id: &str,
) -> EngineResult<RpcData> {
    let existing = inner
        .storage
        .get_collection(collection_id)?
        .ok_or_else(|| {
            EngineError::NotFound(format!("collection '{collection_id}' not found"))
        })?;
    if existing.workspace_id != *workspace_id {
        return Err(EngineError::NotFound(format!(
            "collection '{collection_id}' not found in workspace '{workspace_id}'"
        )));
    }

    // Clean up any favorites pointing to this collection.
    for fav in inner.storage.list_favorites(workspace_id)? {
        if matches!(fav.target, FavoriteTarget::Collection { collection_id: ref cid } if cid == collection_id)
        {
            let _ = inner.storage.delete_favorite(&fav.id)?;
        }
    }

    inner.storage.delete_collection(collection_id)?;
    Ok(RpcData::Ack)
}

pub(crate) fn evaluate_collection(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    collection_id: &str,
) -> EngineResult<RpcData> {
    let ws = inner.require_workspace(workspace_id)?;
    let collection = inner
        .storage
        .get_collection(collection_id)?
        .ok_or_else(|| {
            EngineError::NotFound(format!("collection '{collection_id}' not found"))
        })?;
    if collection.workspace_id != *workspace_id {
        return Err(EngineError::NotFound(format!(
            "collection '{collection_id}' not found in workspace '{workspace_id}'"
        )));
    }

    let docs = inner.storage.list_docs(workspace_id, true)?;
    let mut ctx = RuleEvalContext::from_docs(&docs)
        .with_first_day_of_week(ws.settings.calendar_first_day_of_week);

    // Enrich backlinks from la-search link graph so [[Wiki Links]] also satisfy HasBacklinks.
    if let Ok(graph) = la_search::build_link_graph(inner.storage.conn(), workspace_id) {
        for node in graph.nodes {
            if node.in_degree > 0 {
                ctx.backlinked_doc_ids.insert(node.doc_id);
            }
        }
    }

    let now = Utc::now();
    let matched = la_query::evaluate_collection_with_context(&docs, &collection, now, &ctx);
    let total_docs = matched.len();
    let groups = if let Some(ref group_by) = collection.group_by {
        la_query::group_docs_with_context(&matched, group_by, &ctx)
            .into_iter()
            .map(|g| DocGroup {
                key: g.key,
                label: g.label,
                docs: g.docs.into_iter().map(la_query::doc_to_summary).collect(),
            })
            .collect()
    } else {
        vec![DocGroup {
            key: "all".to_owned(),
            label: "All".to_owned(),
            docs: matched.into_iter().map(la_query::doc_to_summary).collect(),
        }]
    };

    Ok(RpcData::EvaluatedCollection(EvaluatedCollection {
        collection_id: collection.id,
        groups,
        total_docs,
    }))
}

// =============================================================================
// Tags
// =============================================================================

pub(crate) fn list_tags(inner: &EngineInner, workspace_id: &WorkspaceId) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let tags = inner.storage.list_tags(workspace_id)?;
    Ok(RpcData::Tags(tags))
}

pub(crate) fn upsert_tag(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    mut tag: Tag,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    if tag.name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "tag name must not be empty".to_owned(),
        ));
    }
    if tag.id.trim().is_empty() {
        tag.id = new_id();
        tag.created_at = Utc::now();
    }
    tag.workspace_id = workspace_id.clone();

    inner.storage.upsert_tag(&tag)?;
    Ok(RpcData::Tag(tag))
}

pub(crate) fn delete_tag(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    tag_id: &str,
) -> EngineResult<RpcData> {
    let existing = inner
        .storage
        .get_tag(tag_id)?
        .ok_or_else(|| EngineError::NotFound(format!("tag '{tag_id}' not found")))?;
    if existing.workspace_id != *workspace_id {
        return Err(EngineError::NotFound(format!(
            "tag '{tag_id}' not found in workspace '{workspace_id}'"
        )));
    }

    // Clean up favorites targeting this tag.
    for fav in inner.storage.list_favorites(workspace_id)? {
        if matches!(fav.target, FavoriteTarget::Tag { tag_id: ref tid } if tid == tag_id) {
            let _ = inner.storage.delete_favorite(&fav.id)?;
        }
    }

    // Remove the deleted tag from documents in this workspace.
    let docs = inner.storage.list_docs(workspace_id, true)?;
    for mut doc in docs {
        let before_len = doc.meta.tags.len();
        doc.meta.tags.retain(|t| t != tag_id && t != &existing.name);
        if doc.meta.tags.len() != before_len {
            doc.meta.updated_at = Utc::now();
            inner.storage.update_doc_meta(&doc.id, &doc.meta)?;
            inner.reindex_doc(&doc.id)?;
        }
    }

    inner.storage.delete_tag(tag_id)?;
    Ok(RpcData::Ack)
}

// =============================================================================
// Nested Folders
// =============================================================================

pub(crate) fn list_folders(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let folders = inner.storage.list_folders(workspace_id)?;
    Ok(RpcData::Folders(folders))
}

pub(crate) fn upsert_folder(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    mut folder: FolderNode,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    if folder.name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "folder name must not be empty".to_owned(),
        ));
    }
    let now = Utc::now();
    if folder.id.trim().is_empty() {
        folder.id = new_id();
        folder.created_at = now;
    }
    folder.workspace_id = workspace_id.clone();
    folder.updated_at = now;

    if let Some(ref pid) = folder.parent_id {
        if pid == &folder.id {
            return Err(EngineError::ValidationFailed(
                "folder cannot be its own parent".to_owned(),
            ));
        }
        let existing_folders = inner.storage.list_folders(workspace_id)?;
        let parent_map: HashMap<&str, Option<&str>> = existing_folders
            .iter()
            .map(|f| (f.id.as_str(), f.parent_id.as_deref()))
            .collect();
        if !parent_map.contains_key(pid.as_str()) {
            return Err(EngineError::NotFound(format!(
                "parent folder '{pid}' not found in workspace '{workspace_id}'"
            )));
        }
        // Cycle detection walking upward from pid.
        let mut cursor = Some(pid.as_str());
        let mut visited = HashSet::new();
        while let Some(curr) = cursor {
            if curr == folder.id {
                return Err(EngineError::ValidationFailed(format!(
                    "moving folder '{}' under '{pid}' would create a cycle",
                    folder.id
                )));
            }
            if !visited.insert(curr) {
                break;
            }
            cursor = parent_map.get(curr).copied().flatten();
        }
    }

    inner.storage.upsert_folder(&folder)?;
    Ok(RpcData::Folder(folder))
}

pub(crate) fn delete_folder(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    folder_id: &str,
) -> EngineResult<RpcData> {
    let existing = inner
        .storage
        .get_folder(folder_id)?
        .ok_or_else(|| EngineError::NotFound(format!("folder '{folder_id}' not found")))?;
    if existing.workspace_id != *workspace_id {
        return Err(EngineError::NotFound(format!(
            "folder '{folder_id}' not found in workspace '{workspace_id}'"
        )));
    }

    // Reparent child folders to this folder's parent so nested hierarchies never become orphaned.
    let folders = inner.storage.list_folders(workspace_id)?;
    for mut child in folders {
        if child.parent_id.as_deref() == Some(folder_id) {
            child.parent_id = existing.parent_id.clone();
            child.updated_at = Utc::now();
            inner.storage.upsert_folder(&child)?;
        }
    }

    // Move documents inside this folder to its parent folder (or root).
    let docs = inner.storage.list_docs(workspace_id, true)?;
    for mut doc in docs {
        if doc.meta.folder_id.as_deref() == Some(folder_id) {
            doc.meta.folder_id = existing.parent_id.clone();
            doc.meta.updated_at = Utc::now();
            inner.storage.update_doc_meta(&doc.id, &doc.meta)?;
        }
    }

    // Clean up any favorites pointing to this folder.
    for fav in inner.storage.list_favorites(workspace_id)? {
        if matches!(fav.target, FavoriteTarget::Folder { folder_id: ref fid } if fid == folder_id) {
            let _ = inner.storage.delete_favorite(&fav.id)?;
        }
    }

    inner.storage.delete_folder(folder_id)?;
    Ok(RpcData::Ack)
}

// =============================================================================
// Favorites
// =============================================================================

pub(crate) fn list_favorites(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let favorites = inner.storage.list_favorites(workspace_id)?;
    Ok(RpcData::Favorites(favorites))
}

pub(crate) fn upsert_favorite(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    mut item: FavoriteItem,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    if item.id.trim().is_empty() {
        item.id = new_id();
        item.created_at = Utc::now();
    }
    item.workspace_id = workspace_id.clone();

    inner.storage.upsert_favorite(&item)?;

    // Keep doc.meta.favorite in sync when pinning a document.
    if let FavoriteTarget::Doc { ref doc_id } = item.target
        && let Some(mut doc) = inner.storage.load_doc(doc_id)?
        && doc.workspace_id == *workspace_id
        && !doc.meta.favorite
    {
        doc.meta.favorite = true;
        doc.meta.updated_at = Utc::now();
        inner.storage.update_doc_meta(&doc.id, &doc.meta)?;
    }

    Ok(RpcData::Favorite(item))
}

pub(crate) fn delete_favorite(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    favorite_id: &str,
) -> EngineResult<RpcData> {
    let existing = inner
        .storage
        .get_favorite(favorite_id)?
        .ok_or_else(|| EngineError::NotFound(format!("favorite '{favorite_id}' not found")))?;
    if existing.workspace_id != *workspace_id {
        return Err(EngineError::NotFound(format!(
            "favorite '{favorite_id}' not found in workspace '{workspace_id}'"
        )));
    }

    inner.storage.delete_favorite(favorite_id)?;

    if let FavoriteTarget::Doc { ref doc_id } = existing.target {
        let still_pinned = inner.storage.list_favorites(workspace_id)?.iter().any(|f| {
            matches!(&f.target, FavoriteTarget::Doc { doc_id: d } if d == doc_id)
        });
        if !still_pinned
            && let Some(mut doc) = inner.storage.load_doc(doc_id)?
            && doc.workspace_id == *workspace_id
            && doc.meta.favorite
        {
            doc.meta.favorite = false;
            doc.meta.updated_at = Utc::now();
            inner.storage.update_doc_meta(&doc.id, &doc.meta)?;
        }
    }

    Ok(RpcData::Ack)
}

// =============================================================================
// Search & Knowledge Graph
// =============================================================================

pub(crate) fn search(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    query: SearchQuery,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let hits = la_search::search_with_query(inner.storage.conn(), workspace_id, &query)?;
    Ok(RpcData::SearchHits(hits))
}

pub(crate) fn get_backlinks(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let _doc = inner.require_doc(workspace_id, doc_id)?;
    let backlinks = la_search::get_backlinks(inner.storage.conn(), workspace_id, doc_id)?;
    Ok(RpcData::Backlinks(backlinks))
}

pub(crate) fn get_link_graph(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let graph = la_search::build_link_graph(inner.storage.conn(), workspace_id)?;
    Ok(RpcData::LinkGraph(graph))
}
