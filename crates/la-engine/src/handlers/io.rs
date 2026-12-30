//! RPC handlers for blobs, Markdown/HTML/JSON/SVG doc export & import,
//! `.la-archive.zip` workspace backup & restore, and Outline/XMind mindmap import.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use chrono::Utc;
use la_io::{WorkspaceBackupBundle, WorkspaceBlob};
use la_model::{
    Block, BlockKind, CodePreviewMode, Collection, ConnectorEndpoint, Doc, DocId, DocMeta, DocMode,
    EdgelessElement, ElementKind, ExportFormat, ExportedFile, ExportedWorkspaceZip, FavoriteTarget,
    FilterValue, ImportFormat, ImportedDocResult, ImportedWorkspaceResult, MindmapLayout,
    MindmapStyle, RichTextSpan, RpcData, RuleField, Theme, Viewport, WorkspaceId, new_id,
};
use la_storage::DocBundle;
use regex::Regex;

use crate::error::{EngineError, EngineResult};
use crate::handlers::canvas::{edgeless_background_str, slugify_filename};
use crate::handlers::docs::clone_doc_bundle_with_fresh_ids;
use crate::state::EngineInner;

static SCRIPT_STYLE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(script|style|noscript)\b[^>]*>.*?</(script|style|noscript)>")
        .expect("valid script/style regex")
});
static TITLE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<title\b[^>]*>(.*?)</title>").expect("valid title regex"));
static HTML_BLOCK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(h[1-6]|p|li|blockquote|pre|hr)\b[^>]*(?:/>|>(.*?)</(?:h[1-6]|p|li|blockquote|pre)>)")
        .expect("valid html block regex")
});
static HTML_TAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<[^>]+>").expect("valid html tag regex"));

fn flatten_doc_blocks(doc: &Doc) -> Vec<Block> {
    let mut out = Vec::with_capacity(doc.blocks.len());
    let mut visited = HashSet::new();

    fn visit(
        id: &str,
        blocks: &BTreeMap<String, Block>,
        visited: &mut HashSet<String>,
        out: &mut Vec<Block>,
    ) {
        if !visited.insert(id.to_owned()) {
            return;
        }
        if let Some(blk) = blocks.get(id) {
            out.push(blk.clone());
            for cid in &blk.children {
                visit(cid, blocks, visited, out);
            }
        }
    }

    for rid in &doc.root_block_ids {
        visit(rid, &doc.blocks, &mut visited, &mut out);
    }
    for id in doc.blocks.keys() {
        if !visited.contains(id) {
            visit(id, &doc.blocks, &mut visited, &mut out);
        }
    }
    out
}

fn title_from_filename(filename: &str) -> String {
    let base = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(filename)
        .trim();
    let stripped = base
        .strip_suffix(".leafdoc.json")
        .or_else(|| base.strip_suffix(".markdown"))
        .or_else(|| base.strip_suffix(".md"))
        .or_else(|| base.strip_suffix(".html"))
        .or_else(|| base.strip_suffix(".htm"))
        .or_else(|| base.strip_suffix(".json"))
        .or_else(|| base.strip_suffix(".xmind"))
        .unwrap_or(base)
        .trim();
    if stripped.is_empty() {
        "Imported Document".to_owned()
    } else {
        stripped.replace(['_', '-'], " ")
    }
}

fn unescape_html_entities(input: &str) -> String {
    input
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn strip_html_tags(input: &str) -> String {
    let stripped = HTML_TAG_RE.replace_all(input, "");
    unescape_html_entities(&stripped)
}

fn parse_html_to_blocks(html: &str) -> (Option<String>, Vec<Block>) {
    let cleaned = SCRIPT_STYLE_RE.replace_all(html, "");
    let extracted_title = TITLE_RE
        .captures(&cleaned)
        .and_then(|c| c.get(1))
        .map(|m| strip_html_tags(m.as_str()).trim().to_owned())
        .filter(|t| !t.is_empty());

    let now = Utc::now();
    let mut blocks = Vec::new();
    for caps in HTML_BLOCK_RE.captures_iter(&cleaned) {
        let tag = caps
            .get(1)
            .map_or("", |m| m.as_str())
            .to_ascii_lowercase();
        let inner_raw = caps.get(2).map_or("", |m| m.as_str());

        if tag == "hr" {
            blocks.push(Block {
                id: new_id(),
                parent_id: None,
                kind: BlockKind::Divider,
                content: Vec::new(),
                children: Vec::new(),
                created_at: now,
                updated_at: now,
            });
            continue;
        }

        let text = if tag == "pre" {
            strip_html_tags(inner_raw).trim_matches('\n').to_owned()
        } else {
            strip_html_tags(inner_raw)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        if text.is_empty() {
            continue;
        }

        let kind = match tag.as_str() {
            "h1" => BlockKind::Heading {
                level: 1,
                collapsed: false,
            },
            "h2" => BlockKind::Heading {
                level: 2,
                collapsed: false,
            },
            "h3" => BlockKind::Heading {
                level: 3,
                collapsed: false,
            },
            "h4" => BlockKind::Heading {
                level: 4,
                collapsed: false,
            },
            "h5" => BlockKind::Heading {
                level: 5,
                collapsed: false,
            },
            "h6" => BlockKind::Heading {
                level: 6,
                collapsed: false,
            },
            "li" => BlockKind::BulletedList { collapsed: false },
            "blockquote" => BlockKind::Quote,
            "pre" => BlockKind::Code {
                language: String::new(),
                caption: String::new(),
                line_numbers: true,
                wrap: false,
                preview_mode: CodePreviewMode::Code,
            },
            _ => BlockKind::Paragraph,
        };

        blocks.push(Block {
            id: new_id(),
            parent_id: None,
            kind,
            content: vec![RichTextSpan::plain(text)],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        });
    }

    if blocks.is_empty() {
        let plain = strip_html_tags(&cleaned);
        for line in plain.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                blocks.push(Block {
                    id: new_id(),
                    parent_id: None,
                    kind: BlockKind::Paragraph,
                    content: vec![RichTextSpan::plain(trimmed)],
                    children: Vec::new(),
                    created_at: now,
                    updated_at: now,
                });
            }
        }
    }

    (extracted_title, blocks)
}

// =============================================================================
// Blobs
// =============================================================================

pub(crate) fn list_blobs(inner: &EngineInner, workspace_id: &WorkspaceId) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let blobs = inner.storage.list_blobs(workspace_id)?;
    Ok(RpcData::Blobs(blobs))
}

pub(crate) fn delete_blob(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    hash: &str,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let deleted = inner.storage.delete_blob(workspace_id, hash)?;
    if !deleted {
        return Err(EngineError::NotFound(format!(
            "blob '{hash}' not found in workspace '{workspace_id}'"
        )));
    }
    Ok(RpcData::Ack)
}

// =============================================================================
// Single-Document Export / Import
// =============================================================================

pub(crate) fn export_doc(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    format: ExportFormat,
) -> EngineResult<RpcData> {
    let ws = inner.require_workspace(workspace_id)?;
    let bundle = inner.require_doc_bundle(workspace_id, doc_id)?;
    let ordered_blocks = flatten_doc_blocks(&bundle.doc);
    let stem = slugify_filename(&bundle.doc.meta.title, "document");

    let file = match format {
        ExportFormat::Markdown => {
            let md = la_io::blocks_to_markdown(&bundle.doc.meta.title, &ordered_blocks, &bundle.databases);
            ExportedFile {
                filename: format!("{stem}.md"),
                mime: "text/markdown; charset=utf-8".to_owned(),
                content_utf8: Some(md),
                content_base64: None,
            }
        }
        ExportFormat::Html => {
            let html = la_io::export_doc_html(&bundle.doc, &ordered_blocks, &bundle.databases);
            ExportedFile {
                filename: format!("{stem}.html"),
                mime: "text/html; charset=utf-8".to_owned(),
                content_utf8: Some(html),
                content_base64: None,
            }
        }
        ExportFormat::Json => {
            let json = la_io::export_doc_snapshot(&bundle.doc, &bundle.databases)?;
            ExportedFile {
                filename: format!("{stem}.leafdoc.json"),
                mime: "application/json".to_owned(),
                content_utf8: Some(json),
                content_base64: None,
            }
        }
        ExportFormat::Svg => {
            let all_elems: Vec<EdgelessElement> = bundle.doc.elements.values().cloned().collect();
            let bg = edgeless_background_str(ws.settings.edgeless_background);
            let dark_mode = matches!(ws.settings.theme, Theme::DarkChalkboard);
            let svg = la_canvas::export_canvas_svg(&all_elems, bg, dark_mode);
            ExportedFile {
                filename: format!("{stem}.svg"),
                mime: "image/svg+xml".to_owned(),
                content_utf8: Some(svg),
                content_base64: None,
            }
        }
    };

    Ok(RpcData::ExportedFile(file))
}

pub(crate) fn import_doc(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    format: ImportFormat,
    filename: String,
    content: String,
    folder_id: Option<String>,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let now = Utc::now();
    let mut warnings = Vec::new();

    let bundle = match format {
        ImportFormat::Markdown => {
            let doc_id = new_id();
            let blocks = la_io::markdown_to_blocks(&content, &doc_id);
            let heading_title = blocks.first().and_then(|b| match b.kind {
                BlockKind::Heading { level: 1, .. } => {
                    let t: String = b.content.iter().map(|s| s.text.as_str()).collect();
                    let trimmed = t.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_owned())
                    }
                }
                _ => None,
            });
            let title = heading_title.unwrap_or_else(|| title_from_filename(&filename));
            let (root_block_ids, blocks_map) = la_io::blocks_to_doc_tree(blocks);
            let doc = Doc {
                id: doc_id,
                workspace_id: workspace_id.clone(),
                meta: DocMeta {
                    title,
                    icon: None,
                    cover_blob_hash: None,
                    primary_mode: DocMode::Page,
                    paper_stock: None,
                    full_width: None,
                    tags: Vec::new(),
                    folder_id,
                    favorite: false,
                    is_template: false,
                    is_journal: false,
                    journal_date: None,
                    trashed: false,
                    trashed_at: None,
                    properties: BTreeMap::new(),
                    created_at: now,
                    updated_at: now,
                },
                root_block_ids,
                blocks: blocks_map,
                elements: BTreeMap::new(),
                viewport: Viewport::default(),
                comments: Vec::new(),
                revision: 1,
            };
            DocBundle::from_doc(doc)
        }
        ImportFormat::Html => {
            let (extracted_title, blocks) = parse_html_to_blocks(&content);
            if blocks.is_empty() {
                warnings.push("HTML document contained no extractable text blocks".to_owned());
            }
            let title = extracted_title.unwrap_or_else(|| title_from_filename(&filename));
            let (root_block_ids, blocks_map) = la_io::blocks_to_doc_tree(blocks);
            let doc = Doc {
                id: new_id(),
                workspace_id: workspace_id.clone(),
                meta: DocMeta {
                    title,
                    icon: None,
                    cover_blob_hash: None,
                    primary_mode: DocMode::Page,
                    paper_stock: None,
                    full_width: None,
                    tags: Vec::new(),
                    folder_id,
                    favorite: false,
                    is_template: false,
                    is_journal: false,
                    journal_date: None,
                    trashed: false,
                    trashed_at: None,
                    properties: BTreeMap::new(),
                    created_at: now,
                    updated_at: now,
                },
                root_block_ids,
                blocks: blocks_map,
                elements: BTreeMap::new(),
                viewport: Viewport::default(),
                comments: Vec::new(),
                revision: 1,
            };
            DocBundle::from_doc(doc)
        }
        ImportFormat::Json => {
            let snapshot = la_io::import_doc_snapshot(&content)?;
            let source_bundle = DocBundle::new(snapshot.doc, snapshot.databases);
            let mut cloned = clone_doc_bundle_with_fresh_ids(&source_bundle, workspace_id, now);
            if folder_id.is_some() {
                cloned.doc.meta.folder_id = folder_id;
            }
            cloned.doc.meta.trashed = false;
            cloned.doc.meta.trashed_at = None;
            cloned
        }
    };

    inner.storage.save_doc_bundle(&bundle)?;
    la_search::reindex_doc(inner.storage.conn(), &bundle)?;

    Ok(RpcData::ImportedDoc(Box::new(ImportedDocResult {
        doc: bundle.doc,
        warnings,
    })))
}

// =============================================================================
// Workspace ZIP Backup & Restore
// =============================================================================

pub(crate) fn export_workspace_zip(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let workspace = inner.require_workspace(workspace_id)?;
    let docs = inner.storage.list_docs(workspace_id, true)?;
    let databases = inner.storage.list_databases_for_workspace(workspace_id)?;
    let collections = inner.storage.list_collections(workspace_id)?;
    let tags = inner.storage.list_tags(workspace_id)?;
    let folders = inner.storage.list_folders(workspace_id)?;
    let favorites = inner.storage.list_favorites(workspace_id)?;

    let mut comments = Vec::new();
    for doc in &docs {
        comments.extend(doc.comments.iter().cloned());
    }

    let blob_metas = inner.storage.list_blobs(workspace_id)?;
    let mut blobs = Vec::with_capacity(blob_metas.len());
    for meta in blob_metas {
        if let Some(bytes) = inner.storage.get_blob_bytes(&meta.hash)? {
            blobs.push(WorkspaceBlob { meta, bytes });
        }
    }

    let bundle = WorkspaceBackupBundle {
        workspace: workspace.clone(),
        docs,
        databases,
        collections,
        tags,
        folders,
        favorites,
        comments,
        blobs,
        exported_at: Utc::now(),
    };

    let zip_bytes = la_io::export_workspace_zip(&bundle)?;
    let size_bytes = zip_bytes.len() as u64;
    let archive_base64 = BASE64_STANDARD.encode(&zip_bytes);
    let filename = format!("{}.la-archive.zip", slugify_filename(&workspace.meta.name, "workspace"));

    Ok(RpcData::ExportedWorkspaceZip(ExportedWorkspaceZip {
        filename,
        size_bytes,
        archive_base64,
    }))
}

fn remap_filter_value(val: &mut Option<FilterValue>, id_map: &HashMap<String, String>) {
    match val {
        Some(FilterValue::String(s)) => {
            if let Some(mapped) = id_map.get(s) {
                *s = mapped.clone();
            }
        }
        Some(FilterValue::Strings(list)) => {
            for item in list.iter_mut() {
                if let Some(mapped) = id_map.get(item) {
                    *item = mapped.clone();
                }
            }
        }
        _ => {}
    }
}

pub(crate) fn import_workspace_zip(
    inner: &mut EngineInner,
    archive_base64: &str,
    workspace_name: Option<String>,
) -> EngineResult<RpcData> {
    let zip_bytes = BASE64_STANDARD.decode(archive_base64.trim())?;
    let mut bundle = la_io::import_workspace_zip(&zip_bytes)?;
    let now = Utc::now();
    let warnings = Vec::new();

    // Generate collision-free IDs for every entity so restoring into the same DB always succeeds.
    let new_ws_id = new_id();
    let doc_id_map: HashMap<String, String> = bundle
        .docs
        .iter()
        .map(|d| (d.id.clone(), new_id()))
        .collect();
    let db_id_map: HashMap<String, String> = bundle
        .databases
        .iter()
        .map(|db| (db.id.clone(), new_id()))
        .collect();
    let folder_id_map: HashMap<String, String> = bundle
        .folders
        .iter()
        .map(|f| (f.id.clone(), new_id()))
        .collect();
    let col_id_map: HashMap<String, String> = bundle
        .collections
        .iter()
        .map(|c| (c.id.clone(), new_id()))
        .collect();
    let tag_id_map: HashMap<String, String> = bundle
        .tags
        .iter()
        .map(|t| (t.id.clone(), new_id()))
        .collect();

    // Remap workspace header & template references.
    bundle.workspace.id = new_ws_id.clone();
    if let Some(name) = workspace_name.filter(|n| !n.trim().is_empty()) {
        bundle.workspace.meta.name = name;
    }
    bundle.workspace.settings.default_doc_template_id = bundle
        .workspace
        .settings
        .default_doc_template_id
        .as_ref()
        .and_then(|id| doc_id_map.get(id).cloned());
    bundle.workspace.settings.default_journal_template_id = bundle
        .workspace
        .settings
        .default_journal_template_id
        .as_ref()
        .and_then(|id| doc_id_map.get(id).cloned());
    bundle.workspace.updated_at = now;
    inner.storage.upsert_workspace(&bundle.workspace)?;

    // Remap folders.
    for mut folder in bundle.folders {
        folder.id = folder_id_map
            .get(&folder.id)
            .cloned()
            .unwrap_or_else(new_id);
        folder.workspace_id = new_ws_id.clone();
        folder.parent_id = folder
            .parent_id
            .as_ref()
            .and_then(|pid| folder_id_map.get(pid).cloned());
        inner.storage.upsert_folder(&folder)?;
    }

    // Remap tags (avoiding PK collision with existing tags in other workspaces).
    for mut tag in bundle.tags {
        tag.id = tag_id_map
            .get(&tag.id)
            .cloned()
            .unwrap_or_else(new_id);
        tag.workspace_id = new_ws_id.clone();
        inner.storage.upsert_tag(&tag)?;
    }

    // Remap collections.
    for mut col in bundle.collections {
        col.id = col_id_map.get(&col.id).cloned().unwrap_or_else(new_id);
        col.workspace_id = new_ws_id.clone();
        col.allow_list = col
            .allow_list
            .iter()
            .filter_map(|did| doc_id_map.get(did).cloned())
            .collect();
        for rule in &mut col.rules {
            match rule.field {
                RuleField::FolderId => remap_filter_value(&mut rule.value, &folder_id_map),
                RuleField::Tags => remap_filter_value(&mut rule.value, &tag_id_map),
                _ => {}
            }
        }
        inner.storage.upsert_collection(&col)?;
    }

    // Remap documents (including fresh block/element/comment IDs and internal references).
    let mut doc_count = 0usize;
    let mut all_elem_id_map: HashMap<String, String> = HashMap::new();
    for doc in &bundle.docs {
        for eid in doc.elements.keys() {
            all_elem_id_map.insert(eid.clone(), new_id());
        }
    }

    for doc in bundle.docs {
        let mapped_doc_id = doc_id_map
            .get(&doc.id)
            .cloned()
            .unwrap_or_else(new_id);
        let block_id_map: HashMap<String, String> = doc
            .blocks
            .keys()
            .map(|bid| (bid.clone(), new_id()))
            .collect();

        let root_block_ids = doc
            .root_block_ids
            .iter()
            .filter_map(|id| block_id_map.get(id).cloned())
            .collect();

        let mut blocks = BTreeMap::new();
        for (old_bid, mut blk) in doc.blocks {
            let new_bid = block_id_map
                .get(&old_bid)
                .cloned()
                .unwrap_or_else(new_id);
            blk.id = new_bid.clone();
            blk.parent_id = blk
                .parent_id
                .as_ref()
                .and_then(|p| block_id_map.get(p).cloned());
            blk.children = blk
                .children
                .iter()
                .filter_map(|c| block_id_map.get(c).cloned())
                .collect();
            for span in &mut blk.content {
                if let Some(ref target) = span.marks.doc_ref
                    && let Some(mapped) = doc_id_map.get(target)
                {
                    span.marks.doc_ref = Some(mapped.clone());
                }
            }
            blk.kind = match blk.kind {
                BlockKind::Database { database_id } => BlockKind::Database {
                    database_id: db_id_map
                        .get(&database_id)
                        .cloned()
                        .unwrap_or(database_id),
                },
                BlockKind::EmbedDoc {
                    target_doc_id,
                    style,
                } => BlockKind::EmbedDoc {
                    target_doc_id: doc_id_map
                        .get(&target_doc_id)
                        .cloned()
                        .unwrap_or(target_doc_id),
                    style,
                },
                BlockKind::SurfaceRef {
                    target_element_id,
                    caption,
                } => BlockKind::SurfaceRef {
                    target_element_id: all_elem_id_map
                        .get(&target_element_id)
                        .cloned()
                        .unwrap_or(target_element_id),
                    caption,
                },
                other => other,
            };
            blocks.insert(new_bid, blk);
        }

        let mut elements = BTreeMap::new();
        for (old_eid, mut el) in doc.elements {
            let new_eid = all_elem_id_map
                .get(&old_eid)
                .cloned()
                .unwrap_or_else(new_id);
            el.id = new_eid.clone();
            el.group_id = el
                .group_id
                .as_ref()
                .and_then(|g| all_elem_id_map.get(g).cloned());
            el.frame_id = el
                .frame_id
                .as_ref()
                .and_then(|f| all_elem_id_map.get(f).cloned());
            el.kind = match el.kind {
                ElementKind::NoteCard {
                    block_id,
                    stock,
                    show_in_page,
                    collapsed,
                } => ElementKind::NoteCard {
                    block_id: block_id_map.get(&block_id).cloned().unwrap_or(block_id),
                    stock,
                    show_in_page,
                    collapsed,
                },
                ElementKind::MediaEmbed { block_id } => ElementKind::MediaEmbed {
                    block_id: block_id_map.get(&block_id).cloned().unwrap_or(block_id),
                },
                ElementKind::Group { title, child_ids } => ElementKind::Group {
                    title,
                    child_ids: child_ids
                        .iter()
                        .filter_map(|cid| all_elem_id_map.get(cid).cloned())
                        .collect(),
                },
                ElementKind::Connector {
                    mode,
                    source,
                    target,
                    front_style,
                    rear_style,
                    stroke,
                    stroke_width,
                    dashed,
                    label,
                    waypoints,
                } => ElementKind::Connector {
                    mode,
                    source: remap_conn_endpoint(source, &all_elem_id_map),
                    target: remap_conn_endpoint(target, &all_elem_id_map),
                    front_style,
                    rear_style,
                    stroke,
                    stroke_width,
                    dashed,
                    label,
                    waypoints,
                },
                other => other,
            };
            elements.insert(new_eid, el);
        }

        let comments = doc
            .comments
            .into_iter()
            .map(|mut c| {
                c.id = new_id();
                c.doc_id = mapped_doc_id.clone();
                c.block_id = c
                    .block_id
                    .as_ref()
                    .and_then(|bid| block_id_map.get(bid).cloned());
                c
            })
            .collect();

        let mut meta = doc.meta;
        meta.folder_id = meta
            .folder_id
            .as_ref()
            .and_then(|fid| folder_id_map.get(fid).cloned());
        meta.tags = meta
            .tags
            .into_iter()
            .map(|t| tag_id_map.get(&t).cloned().unwrap_or(t))
            .collect();

        let remapped_doc = Doc {
            id: mapped_doc_id,
            workspace_id: new_ws_id.clone(),
            meta,
            root_block_ids,
            blocks,
            elements,
            viewport: doc.viewport,
            comments,
            revision: doc.revision,
        };
        inner.storage.save_doc(&remapped_doc)?;
        doc_count += 1;
    }

    // Remap databases.
    let mut database_count = 0usize;
    for mut db in bundle.databases {
        let Some(mapped_doc_id) = doc_id_map.get(&db.doc_id).cloned() else {
            continue;
        };
        db.id = db_id_map.get(&db.id).cloned().unwrap_or_else(new_id);
        db.doc_id = mapped_doc_id;
        db.workspace_id = new_ws_id.clone();
        for row in &mut db.rows {
            row.doc_id = row
                .doc_id
                .as_ref()
                .and_then(|did| doc_id_map.get(did).cloned());
        }
        inner.storage.upsert_database(&db)?;
        database_count += 1;
    }

    // Remap favorites.
    for mut fav in bundle.favorites {
        fav.id = new_id();
        fav.workspace_id = new_ws_id.clone();
        fav.target = match fav.target {
            FavoriteTarget::Doc { doc_id } => FavoriteTarget::Doc {
                doc_id: doc_id_map.get(&doc_id).cloned().unwrap_or(doc_id),
            },
            FavoriteTarget::Collection { collection_id } => FavoriteTarget::Collection {
                collection_id: col_id_map
                    .get(&collection_id)
                    .cloned()
                    .unwrap_or(collection_id),
            },
            FavoriteTarget::Folder { folder_id } => FavoriteTarget::Folder {
                folder_id: folder_id_map
                    .get(&folder_id)
                    .cloned()
                    .unwrap_or(folder_id),
            },
            FavoriteTarget::Tag { tag_id } => FavoriteTarget::Tag {
                tag_id: tag_id_map.get(&tag_id).cloned().unwrap_or(tag_id),
            },
        };
        inner.storage.upsert_favorite(&fav)?;
    }

    // Restore blobs.
    let mut blob_count = 0usize;
    for blob in bundle.blobs {
        inner.storage.put_blob(
            &new_ws_id,
            &blob.meta.filename,
            &blob.meta.mime,
            &blob.bytes,
        )?;
        blob_count += 1;
    }

    la_search::reindex_workspace(inner.storage.conn(), &new_ws_id)?;

    Ok(RpcData::ImportedWorkspace(Box::new(
        ImportedWorkspaceResult {
            workspace: bundle.workspace,
            doc_count,
            database_count,
            blob_count,
            warnings,
        },
    )))
}

fn remap_conn_endpoint(
    ep: ConnectorEndpoint,
    elem_id_map: &HashMap<String, String>,
) -> ConnectorEndpoint {
    match ep {
        ConnectorEndpoint::Element { element_id, anchor } => ConnectorEndpoint::Element {
            element_id: elem_id_map
                .get(&element_id)
                .cloned()
                .unwrap_or(element_id),
            anchor,
        },
        other => other,
    }
}

// =============================================================================
// Outline & XMind → Mindmap Import Helpers
// =============================================================================

pub(crate) fn import_outline_mindmap(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    outline_text: &str,
    origin: [f64; 2],
    layout: MindmapLayout,
    style: MindmapStyle,
) -> EngineResult<EdgelessElement> {
    let root = la_io::import_outline_to_mindmap(outline_text);
    insert_mindmap_element(inner, workspace_id, doc_id, root, origin, layout, style)
}

pub(crate) fn import_xmind_mindmap(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    xmind_zip_bytes: &[u8],
    origin: [f64; 2],
    layout: MindmapLayout,
    style: MindmapStyle,
) -> EngineResult<EdgelessElement> {
    let root = la_io::import_xmind_zip_to_mindmap(xmind_zip_bytes)?;
    insert_mindmap_element(inner, workspace_id, doc_id, root, origin, layout, style)
}

fn insert_mindmap_element(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    root: la_model::MindmapNode,
    origin: [f64; 2],
    layout: MindmapLayout,
    style: MindmapStyle,
) -> EngineResult<EdgelessElement> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();

    let laid = la_canvas::layout_mindmap(&root, origin, layout, style);
    let max_z = doc.elements.values().map(|e| e.z_index).max().unwrap_or(0);
    let el = EdgelessElement {
        id: new_id(),
        xywh: laid.bounds,
        rotate: 0.0,
        z_index: max_z.saturating_add(1),
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::Mindmap {
            layout,
            style,
            root: Box::new(root),
        },
        created_at: now,
        updated_at: now,
    };

    let op = la_crdt::OpPayload::from_element(&el);
    doc.elements.insert(el.id.clone(), el.clone());
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Import mindmap", vec![op])?;
    Ok(el)
}

/// Convenience helper for creating a smart Collection directly from ad-hoc filter rules.
#[allow(clippy::too_many_arguments)]
pub(crate) fn save_filters_as_collection(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    name: String,
    icon: Option<String>,
    rules: Vec<la_model::CollectionRule>,
    match_all: bool,
    group_by: Option<la_model::GroupByParams>,
    order_by: Option<la_model::OrderByParams>,
) -> EngineResult<Collection> {
    let _ws = inner.require_workspace(workspace_id)?;
    if name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "collection name must not be empty".to_owned(),
        ));
    }
    let now = Utc::now();
    let col = Collection {
        id: new_id(),
        workspace_id: workspace_id.clone(),
        name,
        icon,
        allow_list: Vec::new(),
        rules,
        match_all,
        group_by,
        order_by,
        created_at: now,
        updated_at: now,
    };
    inner.storage.upsert_collection(&col)?;
    Ok(col)
}
