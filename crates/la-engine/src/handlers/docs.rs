//! RPC handlers for documents, journals, templates, trash, duplication, and deep cloning.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, NaiveDate, Utc};
use la_crdt::OpPayload;
use la_model::{
    Block, BlockKind, ConnectorEndpoint, DatabaseModel, DefaultDocMode, Doc, DocId, DocMeta,
    DocMode, EdgelessElement, ElementKind, FavoriteTarget, RpcData, Viewport, WorkspaceId, new_id,
};
use la_storage::{DocBundle, DocListFilter};

use crate::error::{EngineError, EngineResult};
use crate::state::EngineInner;

fn format_date_title(now: DateTime<Utc>, format_pattern: &str) -> String {
    let pattern = if format_pattern.trim().is_empty() {
        "YYYY-MM-DD"
    } else {
        format_pattern
    };
    pattern
        .replace("YYYY", &now.format("%Y").to_string())
        .replace("MM", &now.format("%m").to_string())
        .replace("DD", &now.format("%d").to_string())
}

fn default_mode_for_workspace(mode: DefaultDocMode) -> DocMode {
    match mode {
        DefaultDocMode::Edgeless => DocMode::Edgeless,
        DefaultDocMode::Page | DefaultDocMode::Ask => DocMode::Page,
    }
}

/// Deep-clone a [`DocBundle`] (document, block tree, canvas elements, and embedded databases)
/// with fresh UUIDs and all internal references consistently remapped.
pub(crate) fn clone_doc_bundle_with_fresh_ids(
    source: &DocBundle,
    target_workspace_id: &WorkspaceId,
    now: DateTime<Utc>,
) -> DocBundle {
    let new_doc_id = new_id();

    let mut block_id_map: HashMap<String, String> = HashMap::with_capacity(source.doc.blocks.len());
    for old_id in source.doc.blocks.keys() {
        block_id_map.insert(old_id.clone(), new_id());
    }

    let mut elem_id_map: HashMap<String, String> =
        HashMap::with_capacity(source.doc.elements.len());
    for old_id in source.doc.elements.keys() {
        elem_id_map.insert(old_id.clone(), new_id());
    }

    let mut db_id_map: HashMap<String, String> = HashMap::with_capacity(source.databases.len());
    for db in &source.databases {
        db_id_map.insert(db.id.clone(), new_id());
    }

    let root_block_ids: Vec<String> = source
        .doc
        .root_block_ids
        .iter()
        .filter_map(|old| block_id_map.get(old).cloned())
        .collect();

    let mut blocks: BTreeMap<String, Block> = BTreeMap::new();
    for (old_id, blk) in &source.doc.blocks {
        let mapped_id = block_id_map
            .get(old_id)
            .cloned()
            .unwrap_or_else(new_id);
        let mapped_parent = blk
            .parent_id
            .as_ref()
            .and_then(|p| block_id_map.get(p).cloned());
        let mapped_children = blk
            .children
            .iter()
            .filter_map(|c| block_id_map.get(c).cloned())
            .collect();
        let mapped_kind = match &blk.kind {
            BlockKind::Database { database_id } => BlockKind::Database {
                database_id: db_id_map
                    .get(database_id)
                    .cloned()
                    .unwrap_or_else(|| database_id.clone()),
            },
            BlockKind::SurfaceRef {
                target_element_id,
                caption,
            } => BlockKind::SurfaceRef {
                target_element_id: elem_id_map
                    .get(target_element_id)
                    .cloned()
                    .unwrap_or_else(|| target_element_id.clone()),
                caption: caption.clone(),
            },
            other => other.clone(),
        };

        blocks.insert(
            mapped_id.clone(),
            Block {
                id: mapped_id,
                parent_id: mapped_parent,
                kind: mapped_kind,
                content: blk.content.clone(),
                children: mapped_children,
                created_at: now,
                updated_at: now,
            },
        );
    }

    let mut elements: BTreeMap<String, EdgelessElement> = BTreeMap::new();
    for (old_id, el) in &source.doc.elements {
        let mapped_id = elem_id_map
            .get(old_id)
            .cloned()
            .unwrap_or_else(new_id);
        let mapped_group = el
            .group_id
            .as_ref()
            .and_then(|g| elem_id_map.get(g).cloned());
        let mapped_frame = el
            .frame_id
            .as_ref()
            .and_then(|f| elem_id_map.get(f).cloned());

        let mapped_kind = match &el.kind {
            ElementKind::NoteCard {
                block_id,
                stock,
                show_in_page,
                collapsed,
            } => ElementKind::NoteCard {
                block_id: block_id_map
                    .get(block_id)
                    .cloned()
                    .unwrap_or_else(|| block_id.clone()),
                stock: *stock,
                show_in_page: *show_in_page,
                collapsed: *collapsed,
            },
            ElementKind::MediaEmbed { block_id } => ElementKind::MediaEmbed {
                block_id: block_id_map
                    .get(block_id)
                    .cloned()
                    .unwrap_or_else(|| block_id.clone()),
            },
            ElementKind::Group { title, child_ids } => ElementKind::Group {
                title: title.clone(),
                child_ids: child_ids
                    .iter()
                    .filter_map(|cid| elem_id_map.get(cid).cloned())
                    .collect(),
            },
            ElementKind::Connector {
                mode,
                source: src_ep,
                target: dst_ep,
                front_style,
                rear_style,
                stroke,
                stroke_width,
                dashed,
                label,
                waypoints,
            } => ElementKind::Connector {
                mode: *mode,
                source: remap_endpoint(src_ep, &elem_id_map),
                target: remap_endpoint(dst_ep, &elem_id_map),
                front_style: *front_style,
                rear_style: *rear_style,
                stroke: stroke.clone(),
                stroke_width: *stroke_width,
                dashed: *dashed,
                label: label.clone(),
                waypoints: waypoints.clone(),
            },
            other => other.clone(),
        };

        elements.insert(
            mapped_id.clone(),
            EdgelessElement {
                id: mapped_id,
                xywh: el.xywh,
                rotate: el.rotate,
                z_index: el.z_index,
                locked: el.locked,
                opacity: el.opacity,
                group_id: mapped_group,
                frame_id: mapped_frame,
                kind: mapped_kind,
                created_at: now,
                updated_at: now,
            },
        );
    }

    let mut databases: Vec<DatabaseModel> = Vec::with_capacity(source.databases.len());
    for db in &source.databases {
        let mut cloned = db.clone();
        cloned.id = db_id_map
            .get(&db.id)
            .cloned()
            .unwrap_or_else(new_id);
        cloned.doc_id = new_doc_id.clone();
        cloned.workspace_id = target_workspace_id.clone();
        cloned.created_at = now;
        cloned.updated_at = now;
        for row in &mut cloned.rows {
            row.id = new_id();
            row.doc_id = None;
            row.created_at = now;
            row.updated_at = now;
        }
        databases.push(cloned);
    }

    let mut meta = source.doc.meta.clone();
    meta.created_at = now;
    meta.updated_at = now;

    let doc = Doc {
        id: new_doc_id,
        workspace_id: target_workspace_id.clone(),
        meta,
        root_block_ids,
        blocks,
        elements,
        viewport: source.doc.viewport,
        comments: Vec::new(),
        revision: 1,
    };

    DocBundle::new(doc, databases)
}

fn remap_endpoint(
    ep: &ConnectorEndpoint,
    elem_id_map: &HashMap<String, String>,
) -> ConnectorEndpoint {
    match ep {
        ConnectorEndpoint::Element { element_id, anchor } => ConnectorEndpoint::Element {
            element_id: elem_id_map
                .get(element_id)
                .cloned()
                .unwrap_or_else(|| element_id.clone()),
            anchor: *anchor,
        },
        ConnectorEndpoint::Point { x, y } => ConnectorEndpoint::Point { x: *x, y: *y },
    }
}

pub(crate) fn list_docs(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    include_trashed: bool,
    folder_id: Option<String>,
    tag_id: Option<String>,
    templates_only: bool,
    journals_only: bool,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let filter = DocListFilter {
        include_trashed,
        folder_id,
        tag_id,
        templates_only,
        journals_only,
    };
    let docs = inner.storage.list_doc_summaries(workspace_id, &filter)?;
    Ok(RpcData::Docs(docs))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn create_doc(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    title: Option<String>,
    mode: Option<DocMode>,
    folder_id: Option<String>,
    template_id: Option<DocId>,
    tags: Vec<String>,
    is_template: bool,
) -> EngineResult<RpcData> {
    let ws = inner.require_workspace(workspace_id)?;
    let now = Utc::now();

    // Resolve template bundle: explicit template_id errors if missing; default_doc_template_id
    // is applied best-effort when creating a non-template document.
    let template_bundle = if let Some(ref tid) = template_id {
        Some(inner.require_doc_bundle(workspace_id, tid)?)
    } else if !is_template {
        if let Some(ref default_tid) = ws.settings.default_doc_template_id {
            inner
                .storage
                .load_doc_bundle(default_tid)?
                .filter(|b| b.doc.workspace_id == *workspace_id && !b.doc.meta.trashed)
        } else {
            None
        }
    } else {
        None
    };

    let bundle = if let Some(tpl) = template_bundle {
        let mut cloned = clone_doc_bundle_with_fresh_ids(&tpl, workspace_id, now);
        let resolved_title = match title {
            Some(t) => t,
            None if ws.settings.auto_title_with_date && !is_template => {
                format_date_title(now, &ws.settings.date_title_format)
            }
            None if !tpl.doc.meta.title.trim().is_empty() => tpl.doc.meta.title.clone(),
            None => "Untitled".to_owned(),
        };
        cloned.doc.meta.title = resolved_title;
        if let Some(m) = mode {
            cloned.doc.meta.primary_mode = m;
        }
        if folder_id.is_some() {
            cloned.doc.meta.folder_id = folder_id;
        }
        for tag in tags {
            if !cloned.doc.meta.tags.contains(&tag) {
                cloned.doc.meta.tags.push(tag);
            }
        }
        cloned.doc.meta.is_template = is_template;
        cloned.doc.meta.is_journal = false;
        cloned.doc.meta.journal_date = None;
        cloned.doc.meta.trashed = false;
        cloned.doc.meta.trashed_at = None;
        cloned.doc.meta.favorite = false;
        cloned
    } else {
        let resolved_title = match title {
            Some(t) => t,
            None if ws.settings.auto_title_with_date && !is_template => {
                format_date_title(now, &ws.settings.date_title_format)
            }
            None => "Untitled".to_owned(),
        };
        let resolved_mode =
            mode.unwrap_or_else(|| default_mode_for_workspace(ws.settings.default_doc_mode));
        let doc = Doc {
            id: new_id(),
            workspace_id: workspace_id.clone(),
            meta: DocMeta {
                title: resolved_title,
                icon: None,
                cover_blob_hash: None,
                primary_mode: resolved_mode,
                paper_stock: None,
                full_width: None,
                tags,
                folder_id,
                favorite: false,
                is_template,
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
        };
        DocBundle::from_doc(doc)
    };

    inner.storage.save_doc_bundle(&bundle)?;
    inner.record_crdt_ops(
        &bundle.doc,
        vec![
            OpPayload::SetDocTitle {
                title: bundle.doc.meta.title.clone(),
            },
            OpPayload::SetDocMode {
                mode: bundle.doc.meta.primary_mode,
            },
        ],
    )?;
    la_search::reindex_doc(inner.storage.conn(), &bundle)?;
    Ok(RpcData::Doc(Box::new(bundle.doc)))
}

pub(crate) fn get_doc(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let doc = inner.require_doc(workspace_id, doc_id)?;
    Ok(RpcData::Doc(Box::new(doc)))
}

pub(crate) fn update_doc_meta(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    mut meta: DocMeta,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();

    meta.created_at = before.meta.created_at;
    meta.updated_at = now;

    let mut ops = Vec::new();
    if meta.title != before.meta.title {
        ops.push(OpPayload::SetDocTitle {
            title: meta.title.clone(),
        });
    }
    if meta.primary_mode != before.meta.primary_mode {
        ops.push(OpPayload::SetDocMode {
            mode: meta.primary_mode,
        });
    }
    if meta.icon != before.meta.icon {
        ops.push(OpPayload::SetDocIcon {
            icon: meta.icon.clone(),
        });
    }
    if meta.cover_blob_hash != before.meta.cover_blob_hash {
        ops.push(OpPayload::SetDocCover {
            cover_blob_hash: meta.cover_blob_hash.clone(),
        });
    }
    if meta.paper_stock != before.meta.paper_stock {
        ops.push(OpPayload::SetDocPaperStock {
            paper_stock: meta.paper_stock,
        });
    }
    if meta.full_width != before.meta.full_width {
        ops.push(OpPayload::SetDocFullWidth {
            full_width: meta.full_width,
        });
    }
    if meta.folder_id != before.meta.folder_id {
        ops.push(OpPayload::SetDocFolder {
            folder_id: meta.folder_id.clone(),
        });
    }
    if meta.tags != before.meta.tags {
        ops.push(OpPayload::SetDocTags {
            tags: meta.tags.clone(),
        });
    }
    if meta.favorite != before.meta.favorite {
        ops.push(OpPayload::SetDocFavorite {
            favorite: meta.favorite,
        });
    }
    if meta.is_template != before.meta.is_template {
        ops.push(OpPayload::SetDocTemplate {
            is_template: meta.is_template,
        });
    }
    if meta.is_journal != before.meta.is_journal || meta.journal_date != before.meta.journal_date {
        ops.push(OpPayload::SetDocJournal {
            is_journal: meta.is_journal,
            journal_date: meta.journal_date.clone(),
        });
    }
    if meta.trashed != before.meta.trashed || meta.trashed_at != before.meta.trashed_at {
        ops.push(OpPayload::SetDocTrash {
            trashed: meta.trashed,
            trashed_at: meta.trashed_at,
        });
    }
    if meta.properties != before.meta.properties {
        for (k, v) in &meta.properties {
            if before.meta.properties.get(k) != Some(v) {
                ops.push(OpPayload::SetDocCustomProperty {
                    property_id: k.clone(),
                    value: Some(v.clone()),
                });
            }
        }
        for k in before.meta.properties.keys() {
            if !meta.properties.contains_key(k) {
                ops.push(OpPayload::SetDocCustomProperty {
                    property_id: k.clone(),
                    value: None,
                });
            }
        }
    }

    doc.meta = meta;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Update document metadata", ops)?;
    Ok(RpcData::Doc(Box::new(doc)))
}

pub(crate) fn duplicate_doc(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let source = inner.require_doc_bundle(workspace_id, doc_id)?;
    let now = Utc::now();
    let mut cloned = clone_doc_bundle_with_fresh_ids(&source, workspace_id, now);
    cloned.doc.meta.title = format!("{} (Copy)", source.doc.meta.title);
    cloned.doc.meta.is_template = false;
    cloned.doc.meta.is_journal = false;
    cloned.doc.meta.journal_date = None;
    cloned.doc.meta.trashed = false;
    cloned.doc.meta.trashed_at = None;
    cloned.doc.meta.favorite = false;

    inner.storage.save_doc_bundle(&cloned)?;
    inner.record_crdt_ops(
        &cloned.doc,
        vec![OpPayload::SetDocTitle {
            title: cloned.doc.meta.title.clone(),
        }],
    )?;
    la_search::reindex_doc(inner.storage.conn(), &cloned)?;
    Ok(RpcData::Doc(Box::new(cloned.doc)))
}

pub(crate) fn trash_doc(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();
    doc.meta.trashed = true;
    doc.meta.trashed_at = Some(now);
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    inner.commit_doc_change(
        before,
        &doc,
        "Move document to trash",
        vec![OpPayload::SetDocTrash {
            trashed: true,
            trashed_at: Some(now),
        }],
    )?;
    Ok(RpcData::Doc(Box::new(doc)))
}

pub(crate) fn restore_doc(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();
    doc.meta.trashed = false;
    doc.meta.trashed_at = None;
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    inner.commit_doc_change(
        before,
        &doc,
        "Restore document from trash",
        vec![OpPayload::SetDocTrash {
            trashed: false,
            trashed_at: None,
        }],
    )?;
    Ok(RpcData::Doc(Box::new(doc)))
}

pub(crate) fn delete_doc_permanently(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<RpcData> {
    let _doc = inner.require_doc(workspace_id, doc_id)?;
    inner.purge_doc_ephemeral(doc_id)?;

    // Clean up any favorites pointing to the deleted document.
    let favorites = inner.storage.list_favorites(workspace_id)?;
    for fav in favorites {
        if matches!(fav.target, FavoriteTarget::Doc { doc_id: ref did } if did == doc_id) {
            let _ = inner.storage.delete_favorite(&fav.id)?;
        }
    }

    inner.storage.delete_doc(doc_id)?;
    Ok(RpcData::Ack)
}

pub(crate) fn empty_trash(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let all_docs = inner.storage.list_docs(workspace_id, true)?;
    let trashed_ids: Vec<String> = all_docs
        .into_iter()
        .filter(|d| d.meta.trashed)
        .map(|d| d.id)
        .collect();

    for doc_id in &trashed_ids {
        inner.purge_doc_ephemeral(doc_id)?;
    }

    let favorites = inner.storage.list_favorites(workspace_id)?;
    for fav in favorites {
        if let FavoriteTarget::Doc { ref doc_id } = fav.target
            && trashed_ids.contains(doc_id)
        {
            let _ = inner.storage.delete_favorite(&fav.id)?;
        }
    }

    let count = inner.storage.empty_trash(workspace_id)?;
    Ok(RpcData::Count(count))
}

pub(crate) fn get_or_create_journal(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    date: String,
) -> EngineResult<RpcData> {
    let ws = inner.require_workspace(workspace_id)?;
    let trimmed = date.trim();
    if trimmed.len() != 10 || NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").is_err() {
        return Err(EngineError::ValidationFailed(format!(
            "invalid journal date '{date}': expected ISO YYYY-MM-DD"
        )));
    }

    if let Some(existing) = inner.storage.get_journal_doc(workspace_id, trimmed)? {
        return Ok(RpcData::Doc(Box::new(existing)));
    }

    let now = Utc::now();
    let template_bundle = if let Some(ref tpl_id) = ws.settings.default_journal_template_id {
        inner
            .storage
            .load_doc_bundle(tpl_id)?
            .filter(|b| b.doc.workspace_id == *workspace_id && !b.doc.meta.trashed)
    } else {
        None
    };

    let mut bundle = if let Some(tpl) = template_bundle {
        let mut cloned = clone_doc_bundle_with_fresh_ids(&tpl, workspace_id, now);
        if cloned.doc.meta.title.contains("{{date}}") {
            cloned.doc.meta.title = cloned.doc.meta.title.replace("{{date}}", trimmed);
        } else {
            cloned.doc.meta.title = trimmed.to_owned();
        }
        cloned
    } else {
        DocBundle::from_doc(Doc {
            id: new_id(),
            workspace_id: workspace_id.clone(),
            meta: DocMeta {
                title: trimmed.to_owned(),
                icon: Some("calendar".to_owned()),
                cover_blob_hash: None,
                primary_mode: DocMode::Page,
                paper_stock: None,
                full_width: None,
                tags: vec!["journal".to_owned()],
                folder_id: None,
                favorite: false,
                is_template: false,
                is_journal: true,
                journal_date: Some(trimmed.to_owned()),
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
        })
    };

    bundle.doc.meta.is_journal = true;
    bundle.doc.meta.journal_date = Some(trimmed.to_owned());
    bundle.doc.meta.is_template = false;
    bundle.doc.meta.trashed = false;
    bundle.doc.meta.trashed_at = None;
    bundle.doc.meta.favorite = false;
    if bundle.doc.meta.icon.is_none() {
        bundle.doc.meta.icon = Some("calendar".to_owned());
    }
    if !bundle.doc.meta.tags.iter().any(|t| t == "journal") {
        bundle.doc.meta.tags.push("journal".to_owned());
    }

    inner.storage.save_doc_bundle(&bundle)?;
    inner.record_crdt_ops(
        &bundle.doc,
        vec![
            OpPayload::SetDocTitle {
                title: bundle.doc.meta.title.clone(),
            },
            OpPayload::SetDocJournal {
                is_journal: true,
                journal_date: Some(trimmed.to_owned()),
            },
        ],
    )?;
    la_search::reindex_doc(inner.storage.conn(), &bundle)?;
    Ok(RpcData::Doc(Box::new(bundle.doc)))
}

pub(crate) fn list_journals_by_month(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    year: i32,
    month: u32,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    if !(1..=12).contains(&month) {
        return Err(EngineError::ValidationFailed(format!(
            "month must be in 1..=12, got {month}"
        )));
    }
    let summaries = inner
        .storage
        .list_journals_by_month(workspace_id, year, month)?;
    Ok(RpcData::Docs(summaries))
}

pub(crate) fn save_doc_as_template(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    title: Option<String>,
) -> EngineResult<RpcData> {
    let source = inner.require_doc_bundle(workspace_id, doc_id)?;
    let now = Utc::now();
    let mut cloned = clone_doc_bundle_with_fresh_ids(&source, workspace_id, now);
    cloned.doc.meta.title = title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| format!("{} Template", source.doc.meta.title));
    cloned.doc.meta.is_template = true;
    cloned.doc.meta.is_journal = false;
    cloned.doc.meta.journal_date = None;
    cloned.doc.meta.trashed = false;
    cloned.doc.meta.trashed_at = None;
    cloned.doc.meta.favorite = false;

    inner.storage.save_doc_bundle(&cloned)?;
    inner.record_crdt_ops(
        &cloned.doc,
        vec![
            OpPayload::SetDocTitle {
                title: cloned.doc.meta.title.clone(),
            },
            OpPayload::SetDocTemplate { is_template: true },
        ],
    )?;
    la_search::reindex_doc(inner.storage.conn(), &cloned)?;
    Ok(RpcData::Doc(Box::new(cloned.doc)))
}
