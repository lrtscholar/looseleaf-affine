//! Bidirectional link extraction, backlinks, outgoing links, and workspace [`LinkGraph`] builder.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use la_model::{
    BacklinkItem, BlockId, BlockKind, DatabaseModel, DbCellValue, Doc, DocId, DocMode, ElementKind,
    LinkEdgeKind, LinkGraph, LinkGraphEdge, LinkGraphNode, MindmapNode, RichTextSpan,
};
use la_storage::{DocBundle, list_doc_bundles_from_conn};
use regex::Regex;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::{Result, SearchError};
use crate::extract::{extract_block_text, extract_element_text, extract_spans_text};

static WIKI_LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[\[([^\]\|]+?)(?:\|[^\]]+)?\]\]").expect("valid wiki-link regex")
});

/// Raw or resolved directed link extracted from a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedLink {
    pub source_doc_id: DocId,
    /// Resolved target [`DocId`] when directly specified (`doc_ref` / `EmbedDoc`) or matched via `title_to_id`.
    pub target_doc_id: Option<DocId>,
    /// Raw target identifier (for direct links) or wiki-link target title (`[[Doc Title]]`).
    pub raw_target: String,
    pub block_id: Option<BlockId>,
    pub snippet: String,
    pub kind: LinkEdgeKind,
    pub is_wiki_link: bool,
}

/// Outgoing link reference from a document, symmetrical with [`BacklinkItem`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingLinkItem {
    pub target_doc_id: DocId,
    pub target_title: String,
    #[serde(default)]
    pub target_icon: Option<String>,
    #[serde(default)]
    pub block_id: Option<BlockId>,
    #[serde(default)]
    pub snippet: String,
    pub kind: LinkEdgeKind,
}

/// Workspace [`LinkGraph`] paired with its explicit list of orphan document IDs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkGraphReport {
    pub graph: LinkGraph,
    pub orphan_doc_ids: Vec<DocId>,
}

/// Returns `true` if a [`LinkGraphNode`] has neither incoming nor outgoing links.
#[must_use]
pub const fn is_orphan_node(node: &LinkGraphNode) -> bool {
    node.in_degree == 0 && node.out_degree == 0
}

/// Return all orphan [`DocId`]s (`in_degree == 0 && out_degree == 0`) from a [`LinkGraph`].
#[must_use]
pub fn orphan_doc_ids(graph: &LinkGraph) -> Vec<DocId> {
    graph
        .nodes
        .iter()
        .filter(|node| is_orphan_node(node))
        .map(|node| node.doc_id.clone())
        .collect()
}

/// Normalize a document title for case-insensitive `[[Doc Title]]` wiki-link resolution.
#[must_use]
pub fn normalize_title_key(title: &str) -> String {
    title.trim().to_lowercase()
}

/// Extract `[[Doc Title]]` (or `[[Doc Title|Display Alias]]`) target titles from arbitrary text.
#[must_use]
pub fn extract_wiki_targets(text: &str) -> Vec<String> {
    let mut targets = Vec::new();
    for caps in WIKI_LINK_RE.captures_iter(text) {
        if let Some(m) = caps.get(1) {
            let trimmed = m.as_str().trim();
            if !trimmed.is_empty() {
                targets.push(trimmed.to_owned());
            }
        }
    }
    targets
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct LinkDedupKey {
    target_doc_id: Option<String>,
    normalized_raw_target: String,
    block_id: Option<String>,
    kind: LinkEdgeKind,
    is_wiki_link: bool,
}

impl LinkDedupKey {
    fn from_link(link: &ExtractedLink) -> Self {
        Self {
            target_doc_id: link.target_doc_id.clone(),
            normalized_raw_target: normalize_title_key(&link.raw_target),
            block_id: link.block_id.clone(),
            kind: link.kind,
            is_wiki_link: link.is_wiki_link,
        }
    }
}

/// Extract all outgoing links from a [`Doc`] (`RichTextSpan.marks.doc_ref`, `BlockKind::EmbedDoc`,
/// and `[[Doc Title]]` wiki-links across blocks and canvas elements).
///
/// Pass a lowercase-title -> `DocId` map in `title_to_id` to resolve `[[Doc Title]]` links
/// immediately; unresolved wiki-links are still returned with `target_doc_id: None` and
/// `is_wiki_link: true`.
#[must_use]
pub fn extract_doc_links(doc: &Doc, title_to_id: &HashMap<String, DocId>) -> Vec<ExtractedLink> {
    let mut out = Vec::new();
    let mut seen: HashSet<LinkDedupKey> = HashSet::new();

    // 1. Page blocks (spans, EmbedDoc, SimpleTable cells, wiki-links)
    for block in doc.blocks.values() {
        let block_snippet = make_snippet(&extract_block_text(block));
        let block_id = Some(block.id.clone());

        if let BlockKind::EmbedDoc { target_doc_id, .. } = &block.kind
            && !target_doc_id.trim().is_empty()
        {
            push_unique(
                &mut out,
                &mut seen,
                ExtractedLink {
                    source_doc_id: doc.id.clone(),
                    target_doc_id: Some(target_doc_id.clone()),
                    raw_target: target_doc_id.clone(),
                    block_id: block_id.clone(),
                    snippet: block_snippet.clone(),
                    kind: LinkEdgeKind::EmbedDoc,
                    is_wiki_link: false,
                },
            );
        }

        extract_links_from_spans(
            &doc.id,
            &block.content,
            &block_id,
            &block_snippet,
            title_to_id,
            &mut out,
            &mut seen,
        );

        if let BlockKind::SimpleTable { rows, .. } = &block.kind {
            for row in rows {
                for cell in row {
                    let cell_snippet = make_snippet(&extract_spans_text(cell));
                    extract_links_from_spans(
                        &doc.id,
                        cell,
                        &block_id,
                        if cell_snippet.is_empty() {
                            &block_snippet
                        } else {
                            &cell_snippet
                        },
                        title_to_id,
                        &mut out,
                        &mut seen,
                    );
                }
            }
        }
    }

    // 2. Edgeless canvas elements (EdgelessText spans + wiki-links in sticky/shape/connector/mindmap)
    for elem in doc.elements.values() {
        let (et, eb) = extract_element_text(elem);
        let elem_snippet = make_snippet(if eb.is_empty() { &et } else { &eb });

        match &elem.kind {
            ElementKind::EdgelessText { spans, .. } => {
                extract_links_from_spans(
                    &doc.id,
                    spans,
                    &None,
                    &elem_snippet,
                    title_to_id,
                    &mut out,
                    &mut seen,
                );
            }
            ElementKind::StickyNote { text, .. } | ElementKind::Shape { text, .. } => {
                extract_wiki_links_from_text(
                    &doc.id,
                    text,
                    &None,
                    &elem_snippet,
                    title_to_id,
                    &mut out,
                    &mut seen,
                );
            }
            ElementKind::Connector {
                label: Some(label), ..
            } => {
                extract_wiki_links_from_text(
                    &doc.id,
                    label,
                    &None,
                    &elem_snippet,
                    title_to_id,
                    &mut out,
                    &mut seen,
                );
            }
            ElementKind::Mindmap { root, .. } => {
                extract_mindmap_wiki_links(
                    &doc.id,
                    root,
                    &elem_snippet,
                    title_to_id,
                    &mut out,
                    &mut seen,
                );
            }
            _ => {}
        }
    }

    out
}

/// Extract all outgoing links from a full [`DocBundle`] (the [`Doc`] plus attached [`DatabaseModel`] cells).
#[must_use]
pub fn extract_bundle_links(
    bundle: &DocBundle,
    title_to_id: &HashMap<String, DocId>,
) -> Vec<ExtractedLink> {
    let mut out = extract_doc_links(&bundle.doc, title_to_id);
    let mut seen: HashSet<LinkDedupKey> = out.iter().map(LinkDedupKey::from_link).collect();

    // Map database_id -> containing BlockKind::Database block_id if present.
    let mut db_block_ids: HashMap<&str, BlockId> = HashMap::new();
    for block in bundle.doc.blocks.values() {
        if let BlockKind::Database { database_id } = &block.kind {
            db_block_ids.insert(database_id.as_str(), block.id.clone());
        }
    }

    for db in &bundle.databases {
        let block_id = db_block_ids.get(db.id.as_str()).cloned();
        extract_database_links(
            &bundle.doc.id,
            db,
            &block_id,
            title_to_id,
            &mut out,
            &mut seen,
        );
    }

    out
}

fn extract_database_links(
    source_doc_id: &str,
    db: &DatabaseModel,
    block_id: &Option<BlockId>,
    title_to_id: &HashMap<String, DocId>,
    out: &mut Vec<ExtractedLink>,
    seen: &mut HashSet<LinkDedupKey>,
) {
    for row in &db.rows {
        let mut keys: Vec<_> = row.cells.keys().collect();
        keys.sort();
        for key in keys {
            match &row.cells[key] {
                DbCellValue::Text(s) => {
                    let snippet = make_snippet(s);
                    extract_wiki_links_from_text(
                        source_doc_id,
                        s,
                        block_id,
                        &snippet,
                        title_to_id,
                        out,
                        seen,
                    );
                }
                DbCellValue::RichText(spans) => {
                    let snippet = make_snippet(&extract_spans_text(spans));
                    extract_links_from_spans(
                        source_doc_id,
                        spans,
                        block_id,
                        &snippet,
                        title_to_id,
                        out,
                        seen,
                    );
                }
                _ => {}
            }
        }
    }
}

fn extract_links_from_spans(
    source_doc_id: &str,
    spans: &[RichTextSpan],
    block_id: &Option<BlockId>,
    snippet: &str,
    title_to_id: &HashMap<String, DocId>,
    out: &mut Vec<ExtractedLink>,
    seen: &mut HashSet<LinkDedupKey>,
) {
    let mut joined = String::new();
    for span in spans {
        joined.push_str(&span.text);
        if let Some(ref target_doc_id) = span.marks.doc_ref
            && !target_doc_id.trim().is_empty()
        {
            push_unique(
                out,
                seen,
                ExtractedLink {
                    source_doc_id: source_doc_id.to_owned(),
                    target_doc_id: Some(target_doc_id.clone()),
                    raw_target: target_doc_id.clone(),
                    block_id: block_id.clone(),
                    snippet: snippet.to_owned(),
                    kind: LinkEdgeKind::DocRef,
                    is_wiki_link: false,
                },
            );
        }
    }

    extract_wiki_links_from_text(
        source_doc_id,
        &joined,
        block_id,
        snippet,
        title_to_id,
        out,
        seen,
    );
}

fn extract_wiki_links_from_text(
    source_doc_id: &str,
    text: &str,
    block_id: &Option<BlockId>,
    snippet: &str,
    title_to_id: &HashMap<String, DocId>,
    out: &mut Vec<ExtractedLink>,
    seen: &mut HashSet<LinkDedupKey>,
) {
    for raw_target in extract_wiki_targets(text) {
        let key = normalize_title_key(&raw_target);
        let resolved = title_to_id.get(&key).cloned();
        push_unique(
            out,
            seen,
            ExtractedLink {
                source_doc_id: source_doc_id.to_owned(),
                target_doc_id: resolved,
                raw_target,
                block_id: block_id.clone(),
                snippet: snippet.to_owned(),
                kind: LinkEdgeKind::DocRef,
                is_wiki_link: true,
            },
        );
    }
}

fn extract_mindmap_wiki_links(
    source_doc_id: &str,
    node: &MindmapNode,
    snippet: &str,
    title_to_id: &HashMap<String, DocId>,
    out: &mut Vec<ExtractedLink>,
    seen: &mut HashSet<LinkDedupKey>,
) {
    extract_wiki_links_from_text(
        source_doc_id,
        &node.text,
        &None,
        snippet,
        title_to_id,
        out,
        seen,
    );
    for child in &node.children {
        extract_mindmap_wiki_links(source_doc_id, child, snippet, title_to_id, out, seen);
    }
}

fn push_unique(
    out: &mut Vec<ExtractedLink>,
    seen: &mut HashSet<LinkDedupKey>,
    link: ExtractedLink,
) {
    if seen.insert(LinkDedupKey::from_link(&link)) {
        out.push(link);
    }
}

fn make_snippet(text: &str) -> String {
    let trimmed = text.trim();
    let mut chars = trimmed.chars();
    let head: String = chars.by_ref().take(160).collect();
    if chars.next().is_some() {
        format!("{head}...")
    } else {
        head
    }
}

// =============================================================================
// SQLite-backed Queries (using `search_doc_meta` + `search_links` with fallback
// to `la-storage` tables if the workspace has not been indexed yet).
// =============================================================================

#[derive(Debug, Clone)]
struct DocNodeMeta {
    doc_id: DocId,
    title: String,
    icon: Option<String>,
    primary_mode: DocMode,
    tags: Vec<String>,
    is_journal: bool,
}

#[derive(Debug, Clone)]
struct StoredLinkRow {
    source_doc_id: DocId,
    target_doc_id: Option<DocId>,
    raw_target: String,
    block_id: Option<BlockId>,
    snippet: String,
    kind: LinkEdgeKind,
    is_wiki_link: bool,
}

/// Load inbound backlinks pointing to `doc_id` within `workspace_id`.
pub fn get_backlinks(
    conn: &Connection,
    workspace_id: &str,
    doc_id: &str,
) -> Result<Vec<BacklinkItem>> {
    let (nodes, links) = load_workspace_graph_inputs(conn, workspace_id)?;
    Ok(compute_backlinks(&nodes, &links, doc_id))
}

/// Load resolved outgoing links originating from `doc_id` within `workspace_id`.
pub fn get_outgoing_links(
    conn: &Connection,
    workspace_id: &str,
    doc_id: &str,
) -> Result<Vec<OutgoingLinkItem>> {
    let (nodes, links) = load_workspace_graph_inputs(conn, workspace_id)?;
    Ok(compute_outgoing_links(&nodes, &links, doc_id))
}

/// Build the complete bidirectional [`LinkGraph`] (nodes with `in_degree`/`out_degree` and
/// directed edges) for all non-trashed documents in `workspace_id`.
pub fn build_link_graph(conn: &Connection, workspace_id: &str) -> Result<LinkGraph> {
    let (nodes, links) = load_workspace_graph_inputs(conn, workspace_id)?;
    Ok(compute_link_graph(&nodes, &links))
}

/// Build both the workspace [`LinkGraph`] and the explicit list of orphan document IDs.
pub fn build_link_graph_report(conn: &Connection, workspace_id: &str) -> Result<LinkGraphReport> {
    let graph = build_link_graph(conn, workspace_id)?;
    let orphan_doc_ids = orphan_doc_ids(&graph);
    Ok(LinkGraphReport {
        graph,
        orphan_doc_ids,
    })
}

/// Pure in-memory [`LinkGraph`] builder over a slice of [`Doc`]s (excludes trashed docs).
#[must_use]
pub fn build_link_graph_from_docs(docs: &[Doc]) -> LinkGraph {
    let (nodes, links) = inputs_from_docs(docs);
    compute_link_graph(&nodes, &links)
}

/// Pure in-memory backlinks computation over a slice of [`Doc`]s (excludes trashed docs).
#[must_use]
pub fn get_backlinks_from_docs(docs: &[Doc], target_doc_id: &str) -> Vec<BacklinkItem> {
    let (nodes, links) = inputs_from_docs(docs);
    compute_backlinks(&nodes, &links, target_doc_id)
}

/// Pure in-memory outgoing links computation over a slice of [`Doc`]s (excludes trashed docs).
#[must_use]
pub fn get_outgoing_links_from_docs(docs: &[Doc], source_doc_id: &str) -> Vec<OutgoingLinkItem> {
    let (nodes, links) = inputs_from_docs(docs);
    compute_outgoing_links(&nodes, &links, source_doc_id)
}

fn inputs_from_docs(docs: &[Doc]) -> (BTreeMap<DocId, DocNodeMeta>, Vec<StoredLinkRow>) {
    let mut nodes: BTreeMap<DocId, DocNodeMeta> = BTreeMap::new();
    let empty_titles = HashMap::new();
    let mut links = Vec::new();

    for doc in docs {
        if doc.meta.trashed {
            continue;
        }
        nodes.insert(
            doc.id.clone(),
            DocNodeMeta {
                doc_id: doc.id.clone(),
                title: doc.meta.title.clone(),
                icon: doc.meta.icon.clone(),
                primary_mode: doc.meta.primary_mode,
                tags: doc.meta.tags.clone(),
                is_journal: doc.meta.is_journal,
            },
        );
        for extracted in extract_doc_links(doc, &empty_titles) {
            links.push(StoredLinkRow {
                source_doc_id: extracted.source_doc_id,
                target_doc_id: extracted.target_doc_id,
                raw_target: extracted.raw_target,
                block_id: extracted.block_id,
                snippet: extracted.snippet,
                kind: extracted.kind,
                is_wiki_link: extracted.is_wiki_link,
            });
        }
    }

    (nodes, links)
}

fn table_exists(conn: &Connection, table_name: &str) -> Result<bool> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        params![table_name],
        |r| r.get(0),
    )?;
    Ok(exists)
}

fn load_workspace_graph_inputs(
    conn: &Connection,
    workspace_id: &str,
) -> Result<(BTreeMap<DocId, DocNodeMeta>, Vec<StoredLinkRow>)> {
    let has_meta_table = table_exists(conn, "search_doc_meta")?;
    let mut meta_count: i64 = 0;

    if has_meta_table {
        meta_count = conn.query_row(
            "SELECT COUNT(*) FROM search_doc_meta WHERE workspace_id = ?1",
            params![workspace_id],
            |r| r.get(0),
        )?;
    }

    if has_meta_table && meta_count > 0 {
        let mut stmt = conn.prepare(
            "SELECT doc_id, title, icon, primary_mode, tags_json, is_journal
             FROM search_doc_meta
             WHERE workspace_id = ?1 AND is_trashed = 0
             ORDER BY doc_id ASC",
        )?;
        let rows = stmt.query_map(params![workspace_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?;

        let mut nodes = BTreeMap::new();
        for row_res in rows {
            let (doc_id, title, icon, mode_str, tags_json, is_journal) = row_res?;
            let primary_mode = parse_mode(&mode_str)?;
            let tags: Vec<String> = serde_json::from_str(&tags_json)?;
            nodes.insert(
                doc_id.clone(),
                DocNodeMeta {
                    doc_id,
                    title,
                    icon,
                    primary_mode,
                    tags,
                    is_journal: is_journal != 0,
                },
            );
        }

        let mut link_stmt = conn.prepare(
            "SELECT source_doc_id, target_doc_id, raw_target, block_id, snippet, kind, is_wiki_link
             FROM search_links
             WHERE workspace_id = ?1
             ORDER BY id ASC",
        )?;
        let link_rows = link_stmt.query_map(params![workspace_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?;

        let mut links = Vec::new();
        for row_res in link_rows {
            let (source_doc_id, target_doc_id, raw_target, block_id, snippet, kind_str, is_wiki) =
                row_res?;
            links.push(StoredLinkRow {
                source_doc_id,
                target_doc_id,
                raw_target,
                block_id,
                snippet,
                kind: parse_edge_kind(&kind_str)?,
                is_wiki_link: is_wiki != 0,
            });
        }

        return Ok((nodes, links));
    }

    // Fallback: if caller populated `la-storage` tables directly without calling `reindex_*` yet.
    if table_exists(conn, "docs")? {
        let bundles = list_doc_bundles_from_conn(conn, workspace_id, false)?;
        let empty_titles = HashMap::new();
        let mut nodes = BTreeMap::new();
        let mut links = Vec::new();
        for bundle in &bundles {
            nodes.insert(
                bundle.doc.id.clone(),
                DocNodeMeta {
                    doc_id: bundle.doc.id.clone(),
                    title: bundle.doc.meta.title.clone(),
                    icon: bundle.doc.meta.icon.clone(),
                    primary_mode: bundle.doc.meta.primary_mode,
                    tags: bundle.doc.meta.tags.clone(),
                    is_journal: bundle.doc.meta.is_journal,
                },
            );
            for extracted in extract_bundle_links(bundle, &empty_titles) {
                links.push(StoredLinkRow {
                    source_doc_id: extracted.source_doc_id,
                    target_doc_id: extracted.target_doc_id,
                    raw_target: extracted.raw_target,
                    block_id: extracted.block_id,
                    snippet: extracted.snippet,
                    kind: extracted.kind,
                    is_wiki_link: extracted.is_wiki_link,
                });
            }
        }
        return Ok((nodes, links));
    }

    Ok((BTreeMap::new(), Vec::new()))
}

fn build_title_index(nodes: &BTreeMap<DocId, DocNodeMeta>) -> HashMap<String, DocId> {
    let mut map = HashMap::with_capacity(nodes.len());
    for node in nodes.values() {
        let key = normalize_title_key(&node.title);
        if !key.is_empty() {
            map.entry(key).or_insert_with(|| node.doc_id.clone());
        }
    }
    map
}

fn resolve_target_doc_id(
    row: &StoredLinkRow,
    nodes: &BTreeMap<DocId, DocNodeMeta>,
    title_to_id: &HashMap<String, DocId>,
) -> Option<DocId> {
    if let Some(ref direct) = row.target_doc_id
        && nodes.contains_key(direct)
    {
        return Some(direct.clone());
    }
    if row.is_wiki_link {
        let key = normalize_title_key(&row.raw_target);
        if let Some(id) = title_to_id.get(&key) {
            return Some(id.clone());
        }
        if nodes.contains_key(&row.raw_target) {
            return Some(row.raw_target.clone());
        }
    }
    None
}

fn resolve_all_edges<'a>(
    nodes: &BTreeMap<DocId, DocNodeMeta>,
    links: &'a [StoredLinkRow],
) -> Vec<(String, String, Option<BlockId>, LinkEdgeKind, &'a str)> {
    let title_to_id = build_title_index(nodes);
    let mut resolved = Vec::new();
    let mut seen: HashSet<(String, String, Option<String>, LinkEdgeKind)> = HashSet::new();

    for row in links {
        if !nodes.contains_key(&row.source_doc_id) {
            continue;
        }
        let Some(target_id) = resolve_target_doc_id(row, nodes, &title_to_id) else {
            continue;
        };
        if target_id == row.source_doc_id {
            continue;
        }
        let dedup_key = (
            row.source_doc_id.clone(),
            target_id.clone(),
            row.block_id.clone(),
            row.kind,
        );
        if seen.insert(dedup_key) {
            resolved.push((
                row.source_doc_id.clone(),
                target_id,
                row.block_id.clone(),
                row.kind,
                row.snippet.as_str(),
            ));
        }
    }

    resolved
}

fn compute_backlinks(
    nodes: &BTreeMap<DocId, DocNodeMeta>,
    links: &[StoredLinkRow],
    target_doc_id: &str,
) -> Vec<BacklinkItem> {
    let edges = resolve_all_edges(nodes, links);
    let mut items = Vec::new();
    for (src_id, dst_id, block_id, kind, snippet) in edges {
        if dst_id != target_doc_id {
            continue;
        }
        if let Some(src) = nodes.get(&src_id) {
            items.push(BacklinkItem {
                source_doc_id: src.doc_id.clone(),
                source_title: src.title.clone(),
                source_icon: src.icon.clone(),
                block_id,
                snippet: snippet.to_owned(),
                kind,
            });
        }
    }
    items
}

fn compute_outgoing_links(
    nodes: &BTreeMap<DocId, DocNodeMeta>,
    links: &[StoredLinkRow],
    source_doc_id: &str,
) -> Vec<OutgoingLinkItem> {
    let edges = resolve_all_edges(nodes, links);
    let mut items = Vec::new();
    for (src_id, dst_id, block_id, kind, snippet) in edges {
        if src_id != source_doc_id {
            continue;
        }
        if let Some(dst) = nodes.get(&dst_id) {
            items.push(OutgoingLinkItem {
                target_doc_id: dst.doc_id.clone(),
                target_title: dst.title.clone(),
                target_icon: dst.icon.clone(),
                block_id,
                snippet: snippet.to_owned(),
                kind,
            });
        }
    }
    items
}

fn compute_link_graph(nodes: &BTreeMap<DocId, DocNodeMeta>, links: &[StoredLinkRow]) -> LinkGraph {
    let resolved = resolve_all_edges(nodes, links);
    let mut in_deg: HashMap<&str, u32> = HashMap::new();
    let mut out_deg: HashMap<&str, u32> = HashMap::new();

    let mut edges = Vec::with_capacity(resolved.len());
    for (src_id, dst_id, block_id, kind, _snippet) in &resolved {
        *out_deg.entry(src_id.as_str()).or_insert(0) += 1;
        *in_deg.entry(dst_id.as_str()).or_insert(0) += 1;
        edges.push(LinkGraphEdge {
            source_doc_id: src_id.clone(),
            target_doc_id: dst_id.clone(),
            block_id: block_id.clone(),
            kind: *kind,
        });
    }

    let graph_nodes = nodes
        .values()
        .map(|n| LinkGraphNode {
            doc_id: n.doc_id.clone(),
            title: n.title.clone(),
            icon: n.icon.clone(),
            primary_mode: n.primary_mode,
            tags: n.tags.clone(),
            is_journal: n.is_journal,
            in_degree: in_deg.get(n.doc_id.as_str()).copied().unwrap_or(0),
            out_degree: out_deg.get(n.doc_id.as_str()).copied().unwrap_or(0),
        })
        .collect();

    LinkGraph {
        nodes: graph_nodes,
        edges,
    }
}

pub(crate) fn format_edge_kind(kind: LinkEdgeKind) -> &'static str {
    match kind {
        LinkEdgeKind::DocRef => "docRef",
        LinkEdgeKind::EmbedDoc => "embedDoc",
    }
}

pub(crate) fn parse_edge_kind(raw: &str) -> Result<LinkEdgeKind> {
    match raw {
        "docRef" => Ok(LinkEdgeKind::DocRef),
        "embedDoc" => Ok(LinkEdgeKind::EmbedDoc),
        other => Err(SearchError::InvalidData(format!(
            "invalid LinkEdgeKind '{other}'"
        ))),
    }
}

pub(crate) fn parse_mode(raw: &str) -> Result<DocMode> {
    match raw {
        "page" => Ok(DocMode::Page),
        "edgeless" => Ok(DocMode::Edgeless),
        other => Err(SearchError::InvalidData(format!(
            "invalid DocMode '{other}'"
        ))),
    }
}
