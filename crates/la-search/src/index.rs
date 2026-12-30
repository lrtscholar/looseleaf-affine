//! SQLite FTS5 full-text index lifecycle, incremental reindexing, and BM25 ranked search.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, Utc};
use la_model::{BlockKind, DocMode, SearchHit, SearchQuery};
use la_storage::{DocBundle, list_doc_bundles_from_conn};
use rusqlite::{Connection, params};

use crate::error::{Result, SearchError};
use crate::extract::{
    escape_fts5_query, extract_block_text, extract_database_text, extract_doc_meta_text,
    extract_element_text,
};
use crate::links::{extract_bundle_links, format_edge_kind, parse_mode};

static SEARCH_SP_COUNTER: AtomicU64 = AtomicU64::new(1);

const DEFAULT_SEARCH_LIMIT: usize = 50;

/// Namespace / entry point for managing the SQLite FTS5 full-text and link search index.
#[derive(Debug, Default, Clone, Copy)]
pub struct SearchIndex;

impl SearchIndex {
    /// Initialize the SQLite FTS5 virtual table `search_fts` and companion metadata/link tables.
    pub fn init(conn: &Connection) -> Result<()> {
        init(conn)
    }

    /// Incrementally reindex a single [`DocBundle`] (title, tags, blocks, databases, canvas elements, and links).
    pub fn reindex_doc(conn: &Connection, bundle: &DocBundle) -> Result<()> {
        reindex_doc(conn, bundle)
    }

    /// Remove all FTS5 rows, metadata, and outgoing links for `doc_id`.
    pub fn remove_doc(conn: &Connection, doc_id: &str) -> Result<()> {
        remove_doc(conn, doc_id)
    }

    /// Rebuild the search and link index for every document in `workspace_id` from `la-storage` tables.
    pub fn reindex_workspace(conn: &Connection, workspace_id: &str) -> Result<usize> {
        reindex_workspace(conn, workspace_id)
    }

    /// Execute a safe BM25-ranked FTS5 full-text search across active (non-trashed) docs in `workspace_id`.
    pub fn search(
        conn: &Connection,
        workspace_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        search(conn, workspace_id, query, limit)
    }

    /// Execute a filtered BM25-ranked FTS5 full-text search using a structured [`SearchQuery`].
    pub fn search_with_query(
        conn: &Connection,
        workspace_id: &str,
        query: &SearchQuery,
    ) -> Result<Vec<SearchHit>> {
        search_with_query(conn, workspace_id, query)
    }
}

/// Create the FTS5 virtual table `search_fts` and companion metadata/link tables if absent.
pub fn init(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS search_fts USING fts5(
            workspace_id UNINDEXED,
            doc_id UNINDEXED,
            target_id UNINDEXED,
            kind UNINDEXED,
            title,
            body,
            tokenize='unicode61'
        );

        CREATE TABLE IF NOT EXISTS search_doc_meta (
            doc_id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL,
            title TEXT NOT NULL,
            icon TEXT,
            primary_mode TEXT NOT NULL,
            tags_json TEXT NOT NULL DEFAULT '[]',
            is_journal INTEGER NOT NULL DEFAULT 0,
            is_trashed INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_search_doc_meta_ws
            ON search_doc_meta(workspace_id, is_trashed);

        CREATE TABLE IF NOT EXISTS search_links (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            workspace_id TEXT NOT NULL,
            source_doc_id TEXT NOT NULL,
            target_doc_id TEXT,
            raw_target TEXT NOT NULL,
            block_id TEXT,
            snippet TEXT NOT NULL,
            kind TEXT NOT NULL,
            is_wiki_link INTEGER NOT NULL DEFAULT 0
        );

        CREATE INDEX IF NOT EXISTS idx_search_links_ws_source
            ON search_links(workspace_id, source_doc_id);
        CREATE INDEX IF NOT EXISTS idx_search_links_ws_target
            ON search_links(workspace_id, target_doc_id);",
    )?;
    Ok(())
}

/// Atomically reindex a single [`DocBundle`] in `search_fts`, `search_doc_meta`, and `search_links`.
pub fn reindex_doc(conn: &Connection, bundle: &DocBundle) -> Result<()> {
    let sp = SearchSavepoint::begin(conn)?;
    reindex_doc_inner(conn, bundle)?;
    sp.commit()
}

/// Atomically remove a document from `search_fts`, `search_doc_meta`, and `search_links`.
pub fn remove_doc(conn: &Connection, doc_id: &str) -> Result<()> {
    let sp = SearchSavepoint::begin(conn)?;
    remove_doc_inner(conn, doc_id)?;
    sp.commit()
}

/// Rebuild the entire search & link index for `workspace_id` by reading all [`DocBundle`]s from
/// `la-storage`'s SQLite tables on `conn`. Returns the number of indexed documents.
pub fn reindex_workspace(conn: &Connection, workspace_id: &str) -> Result<usize> {
    init(conn)?;
    let bundles = list_doc_bundles_from_conn(conn, workspace_id, true)?;
    let sp = SearchSavepoint::begin(conn)?;

    conn.execute(
        "DELETE FROM search_fts WHERE workspace_id = ?1",
        params![workspace_id],
    )?;
    conn.execute(
        "DELETE FROM search_doc_meta WHERE workspace_id = ?1",
        params![workspace_id],
    )?;
    conn.execute(
        "DELETE FROM search_links WHERE workspace_id = ?1",
        params![workspace_id],
    )?;

    for bundle in &bundles {
        reindex_doc_inner(conn, bundle)?;
    }

    sp.commit()?;
    Ok(bundles.len())
}

/// Run a safe BM25-ranked FTS5 full-text search over active (non-trashed) documents in `workspace_id`.
pub fn search(
    conn: &Connection,
    workspace_id: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<SearchHit>> {
    let sq = SearchQuery {
        query: query.to_owned(),
        tag_ids: Vec::new(),
        mode: None,
        include_trashed: false,
        limit: Some(limit as u32),
        offset: Some(0),
    };
    search_with_query(conn, workspace_id, &sq)
}

/// Run a filtered BM25-ranked FTS5 full-text search using [`SearchQuery`] parameters
/// (`tag_ids`, `mode`, `include_trashed`, `limit`, `offset`).
pub fn search_with_query(
    conn: &Connection,
    workspace_id: &str,
    query: &SearchQuery,
) -> Result<Vec<SearchHit>> {
    let Some(fts_query) = escape_fts5_query(&query.query) else {
        return Ok(Vec::new());
    };

    let limit = query
        .limit
        .map(|l| l as usize)
        .unwrap_or(DEFAULT_SEARCH_LIMIT);
    if limit == 0 {
        return Ok(Vec::new());
    }
    let offset = query.offset.unwrap_or(0) as usize;
    let mode_filter = query.mode.map(format_mode);

    // Column weights align 1:1 with the 6 columns of `search_fts`:
    // (workspace_id, doc_id, target_id, kind, title, body).
    // Giving `title` 10x weight ensures doc/database/frame title matches outrank body matches.
    let mut stmt = conn.prepare(
        "SELECT f.doc_id, f.target_id, f.kind,
                m.title, m.icon, m.primary_mode, m.tags_json, m.updated_at,
                snippet(search_fts, -1, '<mark>', '</mark>', '...', 16) AS snip,
                bm25(search_fts, 0.0, 0.0, 0.0, 0.0, 10.0, 1.0) AS rank
         FROM search_fts AS f
         INNER JOIN search_doc_meta AS m ON m.doc_id = f.doc_id
         WHERE search_fts MATCH ?1
           AND f.workspace_id = ?2
           AND (?3 = 1 OR m.is_trashed = 0)
           AND (?4 IS NULL OR m.primary_mode = ?4)
         ORDER BY rank ASC, m.updated_at DESC, f.doc_id ASC, f.target_id ASC",
    )?;

    let include_trashed_flag = i64::from(query.include_trashed);
    let rows = stmt.query_map(
        params![fts_query, workspace_id, include_trashed_flag, mode_filter],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, f64>(9)?,
            ))
        },
    )?;

    let mut hits = Vec::new();
    let mut skipped = 0usize;

    for row_res in rows {
        let (
            doc_id,
            target_id,
            kind,
            title,
            icon,
            mode_str,
            tags_json,
            updated_at_str,
            snippet,
            raw_bm25,
        ) = row_res?;

        if !query.tag_ids.is_empty() {
            let doc_tags: Vec<String> = serde_json::from_str(&tags_json)?;
            if !query
                .tag_ids
                .iter()
                .all(|req| doc_tags.iter().any(|t| t == req))
            {
                continue;
            }
        }

        if skipped < offset {
            skipped += 1;
            continue;
        }

        let primary_mode = parse_mode(&mode_str)?;
        let updated_at = DateTime::parse_from_rfc3339(&updated_at_str)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|e| {
                SearchError::InvalidData(format!("invalid updated_at '{updated_at_str}': {e}"))
            })?;

        let (block_id, element_id) = match kind.as_str() {
            "block" | "database" => (Some(target_id), None),
            "element" => (None, Some(target_id)),
            _ => (None, None),
        };

        // SQLite FTS5 `bm25()` returns negative numbers where more negative == better match.
        // Invert to a positive higher-is-better score while preserving exact ranking order.
        let score = -raw_bm25;

        hits.push(SearchHit {
            doc_id,
            title,
            icon,
            primary_mode,
            block_id,
            element_id,
            snippet,
            score,
            updated_at,
        });

        if hits.len() >= limit {
            break;
        }
    }

    Ok(hits)
}

fn remove_doc_inner(conn: &Connection, doc_id: &str) -> Result<()> {
    conn.execute("DELETE FROM search_fts WHERE doc_id = ?1", params![doc_id])?;
    conn.execute(
        "DELETE FROM search_doc_meta WHERE doc_id = ?1",
        params![doc_id],
    )?;
    conn.execute(
        "DELETE FROM search_links WHERE source_doc_id = ?1",
        params![doc_id],
    )?;
    la_storage::delete_doc_ai_vectors_on_conn(conn, doc_id)?;
    Ok(())
}

fn reindex_doc_inner(conn: &Connection, bundle: &DocBundle) -> Result<()> {
    let doc = &bundle.doc;
    remove_doc_inner(conn, &doc.id)?;

    let tags_json = serde_json::to_string(&doc.meta.tags)?;
    let updated_at = doc.meta.updated_at.to_rfc3339();

    conn.execute(
        "INSERT INTO search_doc_meta (
            doc_id, workspace_id, title, icon, primary_mode, tags_json,
            is_journal, is_trashed, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            doc.id,
            doc.workspace_id,
            doc.meta.title,
            doc.meta.icon,
            format_mode(doc.meta.primary_mode),
            tags_json,
            i64::from(doc.meta.is_journal),
            i64::from(doc.meta.trashed),
            updated_at,
        ],
    )?;

    // 1. Doc title, tags & custom properties
    let (doc_title, doc_body) = extract_doc_meta_text(&doc.meta);
    if !doc_title.is_empty() || !doc_body.is_empty() {
        insert_fts_row(
            conn,
            &doc.workspace_id,
            &doc.id,
            &doc.id,
            "doc",
            &doc_title,
            &doc_body,
        )?;
    }

    // 2. Page blocks (also collect database_id -> block_id mapping for database search hits)
    let mut db_block_ids: HashMap<&str, &str> = HashMap::new();
    for block in doc.blocks.values() {
        if let BlockKind::Database { database_id } = &block.kind {
            db_block_ids.insert(database_id.as_str(), block.id.as_str());
        }
        let body = extract_block_text(block);
        if !body.is_empty() {
            insert_fts_row(
                conn,
                &doc.workspace_id,
                &doc.id,
                &block.id,
                "block",
                "",
                &body,
            )?;
        }
    }

    // 3. Inline databases (titles, column names, and cell values)
    for db in &bundle.databases {
        let (db_title, db_body) = extract_database_text(db);
        if !db_title.is_empty() || !db_body.is_empty() {
            let (kind, target_id) = match db_block_ids.get(db.id.as_str()) {
                Some(block_id) => ("database", *block_id),
                None => ("database_detached", db.id.as_str()),
            };
            insert_fts_row(
                conn,
                &doc.workspace_id,
                &doc.id,
                target_id,
                kind,
                &db_title,
                &db_body,
            )?;
        }
    }

    // 4. Edgeless canvas elements (sticky notes, edgeless text, shapes, connectors, frames, groups, mindmaps)
    for elem in doc.elements.values() {
        let (elem_title, elem_body) = extract_element_text(elem);
        if !elem_title.is_empty() || !elem_body.is_empty() {
            insert_fts_row(
                conn,
                &doc.workspace_id,
                &doc.id,
                &elem.id,
                "element",
                &elem_title,
                &elem_body,
            )?;
        }
    }

    // 5. Outgoing links (direct `doc_ref` / `EmbedDoc` plus raw `[[Doc Title]]` wiki-links)
    let empty_titles = HashMap::new();
    let extracted_links = extract_bundle_links(bundle, &empty_titles);
    for link in extracted_links {
        conn.execute(
            "INSERT INTO search_links (
                workspace_id, source_doc_id, target_doc_id, raw_target,
                block_id, snippet, kind, is_wiki_link
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                doc.workspace_id,
                link.source_doc_id,
                link.target_doc_id,
                link.raw_target,
                link.block_id,
                link.snippet,
                format_edge_kind(link.kind),
                i64::from(link.is_wiki_link),
            ],
        )?;
    }

    Ok(())
}

fn insert_fts_row(
    conn: &Connection,
    workspace_id: &str,
    doc_id: &str,
    target_id: &str,
    kind: &str,
    title: &str,
    body: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO search_fts (workspace_id, doc_id, target_id, kind, title, body)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![workspace_id, doc_id, target_id, kind, title, body],
    )?;
    Ok(())
}

fn format_mode(mode: DocMode) -> &'static str {
    match mode {
        DocMode::Page => "page",
        DocMode::Edgeless => "edgeless",
    }
}

struct SearchSavepoint<'conn> {
    conn: &'conn Connection,
    name: String,
    committed: bool,
}

impl<'conn> SearchSavepoint<'conn> {
    fn begin(conn: &'conn Connection) -> Result<Self> {
        let id = SEARCH_SP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("la_search_sp_{id}");
        conn.execute_batch(&format!("SAVEPOINT {name};"))?;
        Ok(Self {
            conn,
            name,
            committed: false,
        })
    }

    fn commit(mut self) -> Result<()> {
        self.conn
            .execute_batch(&format!("RELEASE SAVEPOINT {};", self.name))?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for SearchSavepoint<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.conn.execute_batch(&format!(
                "ROLLBACK TO SAVEPOINT {name}; RELEASE SAVEPOINT {name};",
                name = self.name
            ));
        }
    }
}
