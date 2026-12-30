//! Storage bundle types, filter structs, and `&rusqlite::Connection` row mappers.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, Utc};
use la_model::{
    Block, BlockId, BlockKind, DatabaseModel, Doc, DocId, DocMeta, DocMode, DocSummary,
    EdgelessElement, ElementId, ElementKind, LocalComment, PaperStock, RichTextSpan, Viewport,
    WorkspaceId, XYWH,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::error::{Result, StorageError};

static SAVEPOINT_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Full document aggregate bundle: the [`Doc`] plus all attached [`DatabaseModel`] records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocBundle {
    pub doc: Doc,
    #[serde(default)]
    pub databases: Vec<DatabaseModel>,
}

impl DocBundle {
    /// Create a bundle from a document and its attached databases.
    #[must_use]
    pub const fn new(doc: Doc, databases: Vec<DatabaseModel>) -> Self {
        Self { doc, databases }
    }

    /// Create a bundle from a document with no attached databases.
    #[must_use]
    pub const fn from_doc(doc: Doc) -> Self {
        Self {
            doc,
            databases: Vec::new(),
        }
    }
}

/// Filter parameters for listing document summaries in a workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocListFilter {
    pub include_trashed: bool,
    pub folder_id: Option<String>,
    pub tag_id: Option<String>,
    pub templates_only: bool,
    pub journals_only: bool,
}

/// Persisted CRDT operation log entry for a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpLogEntry {
    pub doc_id: DocId,
    pub seq: i64,
    pub op_json: String,
}

/// Nestable RAII SQLite savepoint guard that works on `&Connection`.
pub(crate) struct Savepoint<'conn> {
    conn: &'conn Connection,
    name: String,
    committed: bool,
}

impl<'conn> Savepoint<'conn> {
    pub(crate) fn begin(conn: &'conn Connection) -> Result<Self> {
        let id = SAVEPOINT_COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("la_sp_{id}");
        conn.execute_batch(&format!("SAVEPOINT {name};"))?;
        Ok(Self {
            conn,
            name,
            committed: false,
        })
    }

    pub(crate) fn commit(mut self) -> Result<()> {
        self.conn
            .execute_batch(&format!("RELEASE SAVEPOINT {};", self.name))?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for Savepoint<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.conn.execute_batch(&format!(
                "ROLLBACK TO SAVEPOINT {name}; RELEASE SAVEPOINT {name};",
                name = self.name
            ));
        }
    }
}

pub(crate) fn format_ts(dt: &DateTime<Utc>) -> String {
    dt.to_rfc3339()
}

pub(crate) fn parse_ts(raw: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| StorageError::InvalidData(format!("invalid RFC 3339 timestamp '{raw}': {e}")))
}

pub(crate) fn format_doc_mode(mode: DocMode) -> &'static str {
    match mode {
        DocMode::Page => "page",
        DocMode::Edgeless => "edgeless",
    }
}

pub(crate) fn parse_doc_mode(raw: &str) -> Result<DocMode> {
    match raw {
        "page" => Ok(DocMode::Page),
        "edgeless" => Ok(DocMode::Edgeless),
        other => Err(StorageError::InvalidData(format!(
            "invalid doc mode '{other}'"
        ))),
    }
}

pub(crate) fn format_paper_stock(stock: PaperStock) -> Result<String> {
    match serde_json::to_value(stock)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(StorageError::InvalidData(format!(
            "unexpected PaperStock JSON representation: {other}"
        ))),
    }
}

pub(crate) fn parse_paper_stock(raw: &str) -> Result<PaperStock> {
    serde_json::from_value(serde_json::Value::String(raw.to_owned())).map_err(|e| {
        StorageError::InvalidData(format!("invalid paper stock '{raw}': {e}"))
    })
}

/// Reconstruct a [`DocSummary`] from a full [`Doc`].
#[must_use]
pub fn summarize_doc(doc: &Doc) -> DocSummary {
    let text = extract_doc_preview_text(doc);
    let word_count = text.split_whitespace().count() as u32;
    let excerpt = truncate_chars(&text, 200);

    DocSummary {
        id: doc.id.clone(),
        workspace_id: doc.workspace_id.clone(),
        title: doc.meta.title.clone(),
        icon: doc.meta.icon.clone(),
        primary_mode: doc.meta.primary_mode,
        tags: doc.meta.tags.clone(),
        folder_id: doc.meta.folder_id.clone(),
        favorite: doc.meta.favorite,
        is_template: doc.meta.is_template,
        is_journal: doc.meta.is_journal,
        journal_date: doc.meta.journal_date.clone(),
        trashed: doc.meta.trashed,
        trashed_at: doc.meta.trashed_at,
        excerpt,
        word_count,
        block_count: doc.blocks.len() as u32,
        element_count: doc.elements.len() as u32,
        created_at: doc.meta.created_at,
        updated_at: doc.meta.updated_at,
    }
}

fn extract_doc_preview_text(doc: &Doc) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut visited: HashSet<&str> = HashSet::new();

    for root_id in &doc.root_block_ids {
        collect_block_preview(doc, root_id, &mut visited, &mut parts);
    }
    for block_id in doc.blocks.keys() {
        if !visited.contains(block_id.as_str()) {
            collect_block_preview(doc, block_id, &mut visited, &mut parts);
        }
    }

    if parts.is_empty() {
        for elem in doc.elements.values() {
            match &elem.kind {
                ElementKind::StickyNote { text, .. } | ElementKind::Shape { text, .. }
                    if !text.trim().is_empty() =>
                {
                    parts.push(text.trim().to_owned());
                }
                ElementKind::EdgelessText { spans, .. } => {
                    let t = spans_plain_text(spans);
                    if !t.is_empty() {
                        parts.push(t);
                    }
                }
                ElementKind::Frame { title, .. } if !title.trim().is_empty() => {
                    parts.push(title.trim().to_owned());
                }
                ElementKind::Mindmap { root, .. } if !root.text.trim().is_empty() => {
                    parts.push(root.text.trim().to_owned());
                }
                _ => {}
            }
        }
    }

    parts.join(" ")
}

fn collect_block_preview<'a>(
    doc: &'a Doc,
    block_id: &'a str,
    visited: &mut HashSet<&'a str>,
    out: &mut Vec<String>,
) {
    if !visited.insert(block_id) {
        return;
    }
    let Some(block) = doc.blocks.get(block_id) else {
        return;
    };
    let span_text = spans_plain_text(&block.content);
    if !span_text.is_empty() {
        out.push(span_text);
    } else {
        match &block.kind {
            BlockKind::Latex { equation } if !equation.trim().is_empty() => {
                out.push(equation.trim().to_owned());
            }
            BlockKind::Bookmark {
                title, description, ..
            } => {
                if !title.trim().is_empty() {
                    out.push(title.trim().to_owned());
                } else if !description.trim().is_empty() {
                    out.push(description.trim().to_owned());
                }
            }
            BlockKind::Code { caption, .. } | BlockKind::Image { caption, .. }
                if !caption.trim().is_empty() =>
            {
                out.push(caption.trim().to_owned());
            }
            _ => {}
        }
    }
    for child_id in &block.children {
        collect_block_preview(doc, child_id, visited, out);
    }
}

fn spans_plain_text(spans: &[RichTextSpan]) -> String {
    let mut s = String::new();
    for span in spans {
        s.push_str(&span.text);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

/// Load a complete [`Doc`] (meta, block tree, canvas elements, comments) directly from `&Connection`.
pub fn load_doc_from_conn(conn: &Connection, doc_id: &str) -> Result<Option<Doc>> {
    let header = conn
        .query_row(
            "SELECT id, workspace_id, title, mode, icon, cover, paper_stock, full_width,
                    is_favorite, is_template, is_journal, is_trashed, trashed_at, journal_date,
                    folder_id, tags_json, custom_properties_json, viewport_json, revision,
                    created_at, updated_at
             FROM docs WHERE id = ?1",
            params![doc_id],
            parse_doc_header_row,
        )
        .optional()?;

    let Some(header) = header else {
        return Ok(None);
    };
    let header = header?;

    let (root_block_ids, blocks) = load_blocks_tree_from_conn(conn, doc_id)?;
    let elements_vec = load_canvas_elements_from_conn(conn, doc_id)?;
    let mut elements: BTreeMap<ElementId, EdgelessElement> = BTreeMap::new();
    for elem in elements_vec {
        elements.insert(elem.id.clone(), elem);
    }
    let comments = load_comments_from_conn(conn, doc_id)?;

    Ok(Some(Doc {
        id: header.id,
        workspace_id: header.workspace_id,
        meta: header.meta,
        root_block_ids,
        blocks,
        elements,
        viewport: header.viewport,
        comments,
        revision: header.revision,
    }))
}

/// Load a complete [`DocBundle`] (the [`Doc`] + all attached [`DatabaseModel`]s) from `&Connection`.
pub fn load_doc_bundle_from_conn(conn: &Connection, doc_id: &str) -> Result<Option<DocBundle>> {
    let Some(doc) = load_doc_from_conn(conn, doc_id)? else {
        return Ok(None);
    };
    let databases = load_databases_for_doc_from_conn(conn, doc_id)?;
    Ok(Some(DocBundle { doc, databases }))
}

/// Load all [`DocBundle`]s in a workspace directly from `&Connection`.
pub fn list_doc_bundles_from_conn(
    conn: &Connection,
    workspace_id: &str,
    include_trashed: bool,
) -> Result<Vec<DocBundle>> {
    let sql = if include_trashed {
        "SELECT id FROM docs WHERE workspace_id = ?1 ORDER BY updated_at DESC, id ASC"
    } else {
        "SELECT id FROM docs WHERE workspace_id = ?1 AND is_trashed = 0 ORDER BY updated_at DESC, id ASC"
    };
    let mut stmt = conn.prepare(sql)?;
    let doc_ids: Vec<String> = stmt
        .query_map(params![workspace_id], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut bundles = Vec::with_capacity(doc_ids.len());
    for doc_id in doc_ids {
        if let Some(bundle) = load_doc_bundle_from_conn(conn, &doc_id)? {
            bundles.push(bundle);
        }
    }
    Ok(bundles)
}

/// Load all [`Doc`]s in a workspace directly from `&Connection`.
pub fn list_docs_from_conn(
    conn: &Connection,
    workspace_id: &str,
    include_trashed: bool,
) -> Result<Vec<Doc>> {
    let sql = if include_trashed {
        "SELECT id FROM docs WHERE workspace_id = ?1 ORDER BY updated_at DESC, id ASC"
    } else {
        "SELECT id FROM docs WHERE workspace_id = ?1 AND is_trashed = 0 ORDER BY updated_at DESC, id ASC"
    };
    let mut stmt = conn.prepare(sql)?;
    let doc_ids: Vec<String> = stmt
        .query_map(params![workspace_id], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut docs = Vec::with_capacity(doc_ids.len());
    for doc_id in doc_ids {
        if let Some(doc) = load_doc_from_conn(conn, &doc_id)? {
            docs.push(doc);
        }
    }
    Ok(docs)
}

pub(crate) struct DocHeaderRow {
    pub id: DocId,
    pub workspace_id: WorkspaceId,
    pub meta: DocMeta,
    pub viewport: Viewport,
    pub revision: u64,
}

pub(crate) fn parse_doc_header_row(row: &Row<'_>) -> rusqlite::Result<Result<DocHeaderRow>> {
    let id: String = row.get(0)?;
    let workspace_id: String = row.get(1)?;
    let title: String = row.get(2)?;
    let mode_str: String = row.get(3)?;
    let icon: Option<String> = row.get(4)?;
    let cover: Option<String> = row.get(5)?;
    let paper_stock_str: Option<String> = row.get(6)?;
    let full_width_int: Option<i64> = row.get(7)?;
    let is_favorite: i64 = row.get(8)?;
    let is_template: i64 = row.get(9)?;
    let is_journal: i64 = row.get(10)?;
    let is_trashed: i64 = row.get(11)?;
    let trashed_at_str: Option<String> = row.get(12)?;
    let journal_date: Option<String> = row.get(13)?;
    let folder_id: Option<String> = row.get(14)?;
    let tags_json: String = row.get(15)?;
    let custom_properties_json: String = row.get(16)?;
    let viewport_json: String = row.get(17)?;
    let revision_i64: i64 = row.get(18)?;
    let created_at_str: String = row.get(19)?;
    let updated_at_str: String = row.get(20)?;

    Ok((|| {
        let primary_mode = parse_doc_mode(&mode_str)?;
        let paper_stock = match paper_stock_str {
            Some(s) => Some(parse_paper_stock(&s)?),
            None => None,
        };
        let full_width = full_width_int.map(|v| v != 0);
        let trashed_at = match trashed_at_str {
            Some(s) => Some(parse_ts(&s)?),
            None => None,
        };
        let tags: Vec<String> = serde_json::from_str(&tags_json)?;
        let properties = serde_json::from_str(&custom_properties_json)?;
        let viewport: Viewport = serde_json::from_str(&viewport_json)?;
        let revision = u64::try_from(revision_i64).map_err(|_| {
            StorageError::InvalidData(format!("negative revision {revision_i64} for doc {id}"))
        })?;
        let created_at = parse_ts(&created_at_str)?;
        let updated_at = parse_ts(&updated_at_str)?;

        Ok(DocHeaderRow {
            id,
            workspace_id,
            meta: DocMeta {
                title,
                icon,
                cover_blob_hash: cover,
                primary_mode,
                paper_stock,
                full_width,
                tags,
                folder_id,
                favorite: is_favorite != 0,
                is_template: is_template != 0,
                is_journal: is_journal != 0,
                journal_date,
                trashed: is_trashed != 0,
                trashed_at,
                properties,
                created_at,
                updated_at,
            },
            viewport,
            revision,
        })
    })())
}

pub(crate) fn load_blocks_tree_from_conn(
    conn: &Connection,
    doc_id: &str,
) -> Result<(Vec<BlockId>, BTreeMap<BlockId, Block>)> {
    let mut stmt = conn.prepare(
        "SELECT id, parent_id, order_index, kind_json, spans_json, created_at, updated_at
         FROM blocks
         WHERE doc_id = ?1
         ORDER BY order_index ASC, id ASC",
    )?;

    let mut ordered_links: Vec<(Option<BlockId>, BlockId)> = Vec::new();
    let mut blocks: BTreeMap<BlockId, Block> = BTreeMap::new();

    let rows = stmt.query_map(params![doc_id], |row| {
        let id: String = row.get(0)?;
        let parent_id: Option<String> = row.get(1)?;
        let _order_index: i64 = row.get(2)?;
        let kind_json: String = row.get(3)?;
        let spans_json: String = row.get(4)?;
        let created_at_str: String = row.get(5)?;
        let updated_at_str: String = row.get(6)?;
        Ok((id, parent_id, kind_json, spans_json, created_at_str, updated_at_str))
    })?;

    for row_res in rows {
        let (id, parent_id, kind_json, spans_json, created_at_str, updated_at_str) = row_res?;
        let kind: BlockKind = serde_json::from_str(&kind_json)?;
        let content: Vec<RichTextSpan> = serde_json::from_str(&spans_json)?;
        let created_at = parse_ts(&created_at_str)?;
        let updated_at = parse_ts(&updated_at_str)?;

        ordered_links.push((parent_id.clone(), id.clone()));
        blocks.insert(
            id.clone(),
            Block {
                id,
                parent_id,
                kind,
                content,
                children: Vec::new(),
                created_at,
                updated_at,
            },
        );
    }

    let mut root_block_ids = Vec::new();
    for (parent_id, block_id) in ordered_links {
        match parent_id {
            None => root_block_ids.push(block_id),
            Some(pid) => {
                if let Some(parent) = blocks.get_mut(&pid) {
                    parent.children.push(block_id);
                }
            }
        }
    }

    Ok((root_block_ids, blocks))
}

pub(crate) fn compute_block_order_map(
    doc: &Doc,
) -> HashMap<&str, (Option<&str>, i64)> {
    let mut order_map: HashMap<&str, (Option<&str>, i64)> = HashMap::new();
    let mut next_order_by_parent: HashMap<Option<&str>, i64> = HashMap::new();

    for (idx, root_id) in doc.root_block_ids.iter().enumerate() {
        let order = idx as i64;
        order_map.insert(root_id.as_str(), (None, order));
        next_order_by_parent.insert(None, order + 1);
    }

    for block in doc.blocks.values() {
        for (idx, child_id) in block.children.iter().enumerate() {
            let order = idx as i64;
            order_map.insert(child_id.as_str(), (Some(block.id.as_str()), order));
            let entry = next_order_by_parent
                .entry(Some(block.id.as_str()))
                .or_insert(0);
            if order + 1 > *entry {
                *entry = order + 1;
            }
        }
    }

    for block in doc.blocks.values() {
        if !order_map.contains_key(block.id.as_str()) {
            let parent = block.parent_id.as_deref();
            let next = next_order_by_parent.entry(parent).or_insert(0);
            let order = *next;
            *next += 1;
            order_map.insert(block.id.as_str(), (parent, order));
        }
    }

    order_map
}

pub(crate) fn load_canvas_elements_from_conn(
    conn: &Connection,
    doc_id: &str,
) -> Result<Vec<EdgelessElement>> {
    let mut stmt = conn.prepare(
        "SELECT id, z_index, locked, xywh_json, rotation, opacity, group_id, frame_id,
                kind_json, created_at, updated_at
         FROM canvas_elements
         WHERE doc_id = ?1
         ORDER BY z_index ASC, id ASC",
    )?;

    let rows = stmt.query_map(params![doc_id], |row| {
        let id: String = row.get(0)?;
        let z_index: i64 = row.get(1)?;
        let locked: i64 = row.get(2)?;
        let xywh_json: String = row.get(3)?;
        let rotation: f64 = row.get(4)?;
        let opacity: f64 = row.get(5)?;
        let group_id: Option<String> = row.get(6)?;
        let frame_id: Option<String> = row.get(7)?;
        let kind_json: String = row.get(8)?;
        let created_at_str: String = row.get(9)?;
        let updated_at_str: String = row.get(10)?;
        Ok((
            id,
            z_index,
            locked,
            xywh_json,
            rotation,
            opacity,
            group_id,
            frame_id,
            kind_json,
            created_at_str,
            updated_at_str,
        ))
    })?;

    let mut elements = Vec::new();
    for row_res in rows {
        let (
            id,
            z_index,
            locked,
            xywh_json,
            rotation,
            opacity,
            group_id,
            frame_id,
            kind_json,
            created_at_str,
            updated_at_str,
        ) = row_res?;
        let xywh: XYWH = serde_json::from_str(&xywh_json)?;
        let kind: ElementKind = serde_json::from_str(&kind_json)?;
        let created_at = parse_ts(&created_at_str)?;
        let updated_at = parse_ts(&updated_at_str)?;
        elements.push(EdgelessElement {
            id,
            xywh,
            rotate: rotation,
            z_index,
            locked: locked != 0,
            opacity,
            group_id,
            frame_id,
            kind,
            created_at,
            updated_at,
        });
    }
    Ok(elements)
}

pub(crate) fn load_comments_from_conn(
    conn: &Connection,
    doc_id: &str,
) -> Result<Vec<LocalComment>> {
    let mut stmt = conn.prepare(
        "SELECT data_json, resolved
         FROM comments
         WHERE doc_id = ?1
         ORDER BY created_at ASC, id ASC",
    )?;
    let rows = stmt.query_map(params![doc_id], |row| {
        let data_json: String = row.get(0)?;
        let resolved: i64 = row.get(1)?;
        Ok((data_json, resolved))
    })?;

    let mut comments = Vec::new();
    for row_res in rows {
        let (data_json, resolved) = row_res?;
        let mut comment: LocalComment = serde_json::from_str(&data_json)?;
        comment.resolved = resolved != 0;
        comments.push(comment);
    }
    Ok(comments)
}

pub(crate) fn load_databases_for_doc_from_conn(
    conn: &Connection,
    doc_id: &str,
) -> Result<Vec<DatabaseModel>> {
    let mut stmt = conn.prepare(
        "SELECT data_json FROM databases WHERE doc_id = ?1 ORDER BY updated_at DESC, id ASC",
    )?;
    let rows = stmt.query_map(params![doc_id], |row| row.get::<_, String>(0))?;

    let mut dbs = Vec::new();
    for row_res in rows {
        let data_json = row_res?;
        let db: DatabaseModel = serde_json::from_str(&data_json)?;
        dbs.push(db);
    }
    Ok(dbs)
}
