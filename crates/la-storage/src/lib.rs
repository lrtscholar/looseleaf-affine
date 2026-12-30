//! Local SQLite persistence and content-addressed SHA-256 blob storage.

pub mod ai;
pub mod blobs;
pub mod entities;
pub mod error;
pub mod migrations;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use chrono::Utc;
use la_model::{
    BlobData, BlobMeta, Block, Collection, CustomPropertyDef, DatabaseModel, Doc, DocMeta,
    DocSnapshot, DocSnapshotMeta, DocSummary, EdgelessElement, FavoriteItem, FolderNode,
    LocalComment, Tag, Viewport, Workspace, WorkspaceMeta, WorkspaceSettings,
};
use rusqlite::{Connection, OptionalExtension, params};

pub use ai::{
    AiFeedbackVectorRow, AiVectorRow, count_ai_feedback_on_conn, count_ai_vectors_on_conn,
    delete_doc_ai_vectors_on_conn, delete_workspace_ai_vectors_on_conn, get_ai_config_on_conn,
    insert_ai_feedback_on_conn, list_ai_feedback_on_conn, list_ai_feedback_with_vectors_on_conn,
    list_ai_vectors_on_conn, table_exists_on_conn, upsert_ai_config_on_conn,
    upsert_ai_vector_on_conn,
};
pub use blobs::{sha256_hex, validate_hash};
pub use entities::{
    DocBundle, DocListFilter, OpLogEntry, list_doc_bundles_from_conn, list_docs_from_conn,
    load_doc_bundle_from_conn, load_doc_from_conn, summarize_doc,
};
pub use error::{Result, StorageError};
pub use la_model;
pub use migrations::{LATEST_SCHEMA_VERSION, MIGRATIONS, Migration};

use blobs::BlobBackend;
use entities::{
    Savepoint, compute_block_order_map, format_doc_mode, format_paper_stock, format_ts,
    load_blocks_tree_from_conn, load_canvas_elements_from_conn, load_comments_from_conn,
    load_databases_for_doc_from_conn, parse_ts,
};

/// Crate identifier constant.
pub const CRATE_NAME: &str = "la-storage";

/// Primary local persistence handle backed by SQLite + content-addressed SHA-256 blobs.
#[derive(Debug)]
pub struct Storage {
    conn: Connection,
    data_dir: Option<PathBuf>,
    blobs: BlobBackend,
}

impl Storage {
    /// Open (or initialize) a disk-backed SQLite database and blob store inside `data_dir`.
    ///
    /// Creates `<data_dir>/looseleaf.db` and `<data_dir>/blobs/<first2>/<sha256>`.
    pub fn open(data_dir: impl AsRef<Path>) -> Result<Self> {
        let data_dir = data_dir.as_ref().to_path_buf();
        fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("looseleaf.db");
        let mut conn = Connection::open(&db_path)?;
        configure_connection(&conn)?;
        migrations::run_migrations(&mut conn)?;
        let blobs = BlobBackend::open_disk(&data_dir)?;
        Ok(Self {
            conn,
            data_dir: Some(data_dir),
            blobs,
        })
    }

    /// Open an isolated in-memory SQLite database with an in-memory SHA-256 blob map.
    pub fn open_in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        configure_connection(&conn)?;
        migrations::run_migrations(&mut conn)?;
        let blobs = BlobBackend::open_in_memory();
        Ok(Self {
            conn,
            data_dir: None,
            blobs,
        })
    }

    /// Borrow the underlying [`rusqlite::Connection`] (e.g. for sharing with `la-search`).
    #[must_use]
    pub const fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Mutably borrow the underlying [`rusqlite::Connection`].
    pub const fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Return the configured data directory path, or `None` for in-memory storage.
    #[must_use]
    pub fn data_dir(&self) -> Option<&Path> {
        self.data_dir.as_deref()
    }

    /// Return the highest applied SQLite migration version.
    pub fn schema_version(&self) -> Result<i64> {
        migrations::current_schema_version(&self.conn)
    }

    /// Verify that the bundled SQLite build has `ENABLE_FTS5` compiled in.
    pub fn has_fts5_support(&self) -> Result<bool> {
        let enabled: bool = self
            .conn
            .query_row("SELECT sqlite_compileoption_used('ENABLE_FTS5')", [], |r| {
                r.get(0)
            })?;
        Ok(enabled)
    }

    // =========================================================================
    // Workspaces
    // =========================================================================

    /// Insert or update a [`Workspace`] without cascading deletes to child entities.
    pub fn upsert_workspace(&self, workspace: &Workspace) -> Result<()> {
        let settings_json = serde_json::to_string(&workspace.settings)?;
        let custom_property_defs_json = serde_json::to_string(&workspace.custom_properties)?;
        let created_at = format_ts(&workspace.created_at);
        let updated_at = format_ts(&workspace.updated_at);

        self.conn.execute(
            "INSERT INTO workspaces (
                id, name, icon, description, avatar_blob_hash,
                settings_json, custom_property_defs_json, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                icon = excluded.icon,
                description = excluded.description,
                avatar_blob_hash = excluded.avatar_blob_hash,
                settings_json = excluded.settings_json,
                custom_property_defs_json = excluded.custom_property_defs_json,
                updated_at = excluded.updated_at",
            params![
                workspace.id,
                workspace.meta.name,
                workspace.meta.icon,
                workspace.meta.description,
                workspace.meta.avatar_blob_hash,
                settings_json,
                custom_property_defs_json,
                created_at,
                updated_at,
            ],
        )?;
        Ok(())
    }

    /// Fetch a single [`Workspace`] by ID.
    pub fn get_workspace(&self, workspace_id: &str) -> Result<Option<Workspace>> {
        let row = self
            .conn
            .query_row(
                "SELECT id, name, icon, description, avatar_blob_hash,
                        settings_json, custom_property_defs_json, created_at, updated_at
                 FROM workspaces WHERE id = ?1",
                params![workspace_id],
                parse_workspace_row,
            )
            .optional()?;
        row.transpose()
    }

    /// List all workspaces ordered by creation time ascending.
    pub fn list_workspaces(&self) -> Result<Vec<Workspace>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, icon, description, avatar_blob_hash,
                    settings_json, custom_property_defs_json, created_at, updated_at
             FROM workspaces ORDER BY created_at ASC, id ASC",
        )?;
        let rows = stmt.query_map([], parse_workspace_row)?;
        let mut out = Vec::new();
        for row_res in rows {
            out.push(row_res??);
        }
        Ok(out)
    }

    /// Delete a workspace and cascade-delete all of its docs, databases, org items, and unreferenced blobs.
    pub fn delete_workspace(&self, workspace_id: &str) -> Result<bool> {
        let candidate_hashes: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT DISTINCT hash FROM blobs WHERE workspace_id = ?1")?;
            let mapped = stmt.query_map(params![workspace_id], |r| r.get::<_, String>(0))?;
            mapped.collect::<std::result::Result<Vec<_>, _>>()?
        };

        let affected = self
            .conn
            .execute("DELETE FROM workspaces WHERE id = ?1", params![workspace_id])?;

        if affected > 0 {
            for hash in candidate_hashes {
                let remaining: i64 = self.conn.query_row(
                    "SELECT COUNT(*) FROM blobs WHERE hash = ?1",
                    params![hash],
                    |r| r.get(0),
                )?;
                if remaining == 0 {
                    let _ = self.blobs.remove_bytes(&hash);
                }
            }
        }

        Ok(affected > 0)
    }

    // =========================================================================
    // Docs & Full Doc Bundles
    // =========================================================================

    /// Atomically persist a full [`Doc`] (header, blocks, canvas elements, comments) while
    /// preserving any attached databases, op logs, and snapshots.
    pub fn save_doc(&self, doc: &Doc) -> Result<()> {
        let sp = Savepoint::begin(&self.conn)?;
        self.save_doc_inner(doc)?;
        sp.commit()
    }

    /// Atomically persist a [`DocBundle`] (the full [`Doc`] + all of its [`DatabaseModel`]s).
    pub fn save_doc_bundle(&self, bundle: &DocBundle) -> Result<()> {
        let sp = Savepoint::begin(&self.conn)?;
        self.save_doc_inner(&bundle.doc)?;

        self.conn.execute(
            "DELETE FROM databases WHERE doc_id = ?1",
            params![bundle.doc.id],
        )?;
        for db in &bundle.databases {
            self.upsert_database_inner(db)?;
        }

        sp.commit()
    }

    fn save_doc_inner(&self, doc: &Doc) -> Result<()> {
        let mode = format_doc_mode(doc.meta.primary_mode);
        let paper_stock = match doc.meta.paper_stock {
            Some(s) => Some(format_paper_stock(s)?),
            None => None,
        };
        let full_width = doc.meta.full_width.map(i64::from);
        let trashed_at = doc.meta.trashed_at.as_ref().map(format_ts);
        let tags_json = serde_json::to_string(&doc.meta.tags)?;
        let custom_properties_json = serde_json::to_string(&doc.meta.properties)?;
        let viewport_json = serde_json::to_string(&doc.viewport)?;
        let revision = i64::try_from(doc.revision).map_err(|_| {
            StorageError::InvalidData(format!("revision overflow for doc {}", doc.id))
        })?;
        let created_at = format_ts(&doc.meta.created_at);
        let updated_at = format_ts(&doc.meta.updated_at);

        self.conn.execute(
            "INSERT INTO docs (
                id, workspace_id, title, mode, icon, cover, paper_stock, full_width,
                is_favorite, is_template, is_journal, is_trashed, trashed_at, journal_date,
                folder_id, tags_json, custom_properties_json, viewport_json, revision,
                created_at, updated_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18, ?19,
                ?20, ?21
             )
             ON CONFLICT(id) DO UPDATE SET
                workspace_id = excluded.workspace_id,
                title = excluded.title,
                mode = excluded.mode,
                icon = excluded.icon,
                cover = excluded.cover,
                paper_stock = excluded.paper_stock,
                full_width = excluded.full_width,
                is_favorite = excluded.is_favorite,
                is_template = excluded.is_template,
                is_journal = excluded.is_journal,
                is_trashed = excluded.is_trashed,
                trashed_at = excluded.trashed_at,
                journal_date = excluded.journal_date,
                folder_id = excluded.folder_id,
                tags_json = excluded.tags_json,
                custom_properties_json = excluded.custom_properties_json,
                viewport_json = excluded.viewport_json,
                revision = excluded.revision,
                updated_at = excluded.updated_at",
            params![
                doc.id,
                doc.workspace_id,
                doc.meta.title,
                mode,
                doc.meta.icon,
                doc.meta.cover_blob_hash,
                paper_stock,
                full_width,
                i64::from(doc.meta.favorite),
                i64::from(doc.meta.is_template),
                i64::from(doc.meta.is_journal),
                i64::from(doc.meta.trashed),
                trashed_at,
                doc.meta.journal_date,
                doc.meta.folder_id,
                tags_json,
                custom_properties_json,
                viewport_json,
                revision,
                created_at,
                updated_at,
            ],
        )?;

        // Sync blocks with exact parent/sibling ordering.
        self.conn
            .execute("DELETE FROM blocks WHERE doc_id = ?1", params![doc.id])?;
        let order_map = compute_block_order_map(doc);
        for block in doc.blocks.values() {
            let (parent_id, order_index) = order_map
                .get(block.id.as_str())
                .copied()
                .unwrap_or((block.parent_id.as_deref(), 0));
            let kind_json = serde_json::to_string(&block.kind)?;
            let spans_json = serde_json::to_string(&block.content)?;
            let b_created = format_ts(&block.created_at);
            let b_updated = format_ts(&block.updated_at);
            self.conn.execute(
                "INSERT INTO blocks (
                    id, doc_id, parent_id, order_index, kind_json, spans_json, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    block.id,
                    doc.id,
                    parent_id,
                    order_index,
                    kind_json,
                    spans_json,
                    b_created,
                    b_updated,
                ],
            )?;
        }

        // Sync canvas elements.
        self.conn.execute(
            "DELETE FROM canvas_elements WHERE doc_id = ?1",
            params![doc.id],
        )?;
        for elem in doc.elements.values() {
            self.upsert_canvas_element_inner(&doc.id, elem)?;
        }

        // Sync comments.
        self.conn
            .execute("DELETE FROM comments WHERE doc_id = ?1", params![doc.id])?;
        for comment in &doc.comments {
            self.upsert_comment_inner(comment)?;
        }

        Ok(())
    }

    /// Load a complete [`Doc`] by ID.
    pub fn load_doc(&self, doc_id: &str) -> Result<Option<Doc>> {
        load_doc_from_conn(&self.conn, doc_id)
    }

    /// Load a complete [`DocBundle`] (the [`Doc`] plus all attached [`DatabaseModel`]s) by ID.
    pub fn load_doc_bundle(&self, doc_id: &str) -> Result<Option<DocBundle>> {
        load_doc_bundle_from_conn(&self.conn, doc_id)
    }

    /// Update only a document's [`DocMeta`] columns. Returns `true` if the document existed.
    pub fn update_doc_meta(&self, doc_id: &str, meta: &DocMeta) -> Result<bool> {
        let mode = format_doc_mode(meta.primary_mode);
        let paper_stock = match meta.paper_stock {
            Some(s) => Some(format_paper_stock(s)?),
            None => None,
        };
        let full_width = meta.full_width.map(i64::from);
        let trashed_at = meta.trashed_at.as_ref().map(format_ts);
        let tags_json = serde_json::to_string(&meta.tags)?;
        let custom_properties_json = serde_json::to_string(&meta.properties)?;
        let updated_at = format_ts(&meta.updated_at);

        let affected = self.conn.execute(
            "UPDATE docs SET
                title = ?2,
                mode = ?3,
                icon = ?4,
                cover = ?5,
                paper_stock = ?6,
                full_width = ?7,
                is_favorite = ?8,
                is_template = ?9,
                is_journal = ?10,
                is_trashed = ?11,
                trashed_at = ?12,
                journal_date = ?13,
                folder_id = ?14,
                tags_json = ?15,
                custom_properties_json = ?16,
                updated_at = ?17
             WHERE id = ?1",
            params![
                doc_id,
                meta.title,
                mode,
                meta.icon,
                meta.cover_blob_hash,
                paper_stock,
                full_width,
                i64::from(meta.favorite),
                i64::from(meta.is_template),
                i64::from(meta.is_journal),
                i64::from(meta.trashed),
                trashed_at,
                meta.journal_date,
                meta.folder_id,
                tags_json,
                custom_properties_json,
                updated_at,
            ],
        )?;
        Ok(affected > 0)
    }

    /// Update only a document's Edgeless [`Viewport`]. Returns `true` if the document existed.
    pub fn update_doc_viewport(&self, doc_id: &str, viewport: &Viewport) -> Result<bool> {
        let viewport_json = serde_json::to_string(viewport)?;
        let affected = self.conn.execute(
            "UPDATE docs SET viewport_json = ?2 WHERE id = ?1",
            params![doc_id, viewport_json],
        )?;
        Ok(affected > 0)
    }

    /// Load all full [`Doc`]s in a workspace.
    pub fn list_docs(&self, workspace_id: &str, include_trashed: bool) -> Result<Vec<Doc>> {
        list_docs_from_conn(&self.conn, workspace_id, include_trashed)
    }

    /// Load all [`DocBundle`]s in a workspace.
    pub fn list_doc_bundles(
        &self,
        workspace_id: &str,
        include_trashed: bool,
    ) -> Result<Vec<DocBundle>> {
        list_doc_bundles_from_conn(&self.conn, workspace_id, include_trashed)
    }

    /// List filtered [`DocSummary`] entries for a workspace.
    pub fn list_doc_summaries(
        &self,
        workspace_id: &str,
        filter: &DocListFilter,
    ) -> Result<Vec<DocSummary>> {
        let docs = self.list_docs(workspace_id, filter.include_trashed)?;
        let mut summaries = Vec::new();
        for doc in docs {
            if let Some(ref fid) = filter.folder_id
                && doc.meta.folder_id.as_deref() != Some(fid.as_str())
            {
                continue;
            }
            if let Some(ref tid) = filter.tag_id
                && !doc.meta.tags.iter().any(|t| t == tid)
            {
                continue;
            }
            if filter.templates_only && !doc.meta.is_template {
                continue;
            }
            if filter.journals_only && !doc.meta.is_journal {
                continue;
            }
            summaries.push(summarize_doc(&doc));
        }
        Ok(summaries)
    }

    /// Find the non-trashed journal document for a specific ISO `YYYY-MM-DD` date.
    pub fn get_journal_doc(&self, workspace_id: &str, date: &str) -> Result<Option<Doc>> {
        let doc_id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM docs
                 WHERE workspace_id = ?1 AND is_journal = 1 AND journal_date = ?2 AND is_trashed = 0
                 LIMIT 1",
                params![workspace_id, date],
                |r| r.get(0),
            )
            .optional()?;
        match doc_id {
            Some(id) => self.load_doc(&id),
            None => Ok(None),
        }
    }

    /// List non-trashed journal document summaries for a calendar month (`year`, `month` in `1..=12`).
    pub fn list_journals_by_month(
        &self,
        workspace_id: &str,
        year: i32,
        month: u32,
    ) -> Result<Vec<DocSummary>> {
        let prefix = format!("{year:04}-{month:02}-%");
        let mut stmt = self.conn.prepare(
            "SELECT id FROM docs
             WHERE workspace_id = ?1 AND is_journal = 1 AND is_trashed = 0 AND journal_date LIKE ?2
             ORDER BY journal_date ASC, id ASC",
        )?;
        let ids: Vec<String> = stmt
            .query_map(params![workspace_id, prefix], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(doc) = self.load_doc(&id)? {
                out.push(summarize_doc(&doc));
            }
        }
        Ok(out)
    }

    /// Permanently delete a document and cascade-delete its blocks, elements, databases, comments,
    /// op logs, and snapshots.
    pub fn delete_doc(&self, doc_id: &str) -> Result<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM docs WHERE id = ?1", params![doc_id])?;
        Ok(affected > 0)
    }

    /// Permanently delete all trashed documents in a workspace. Returns count deleted.
    pub fn empty_trash(&self, workspace_id: &str) -> Result<usize> {
        let affected = self.conn.execute(
            "DELETE FROM docs WHERE workspace_id = ?1 AND is_trashed = 1",
            params![workspace_id],
        )?;
        Ok(affected)
    }

    // =========================================================================
    // Blocks
    // =========================================================================

    /// Insert or update an individual [`Block`] with an explicit sibling `order_index`.
    pub fn upsert_block(&self, doc_id: &str, block: &Block, order_index: i64) -> Result<()> {
        let kind_json = serde_json::to_string(&block.kind)?;
        let spans_json = serde_json::to_string(&block.content)?;
        let created_at = format_ts(&block.created_at);
        let updated_at = format_ts(&block.updated_at);

        self.conn.execute(
            "INSERT INTO blocks (
                id, doc_id, parent_id, order_index, kind_json, spans_json, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                doc_id = excluded.doc_id,
                parent_id = excluded.parent_id,
                order_index = excluded.order_index,
                kind_json = excluded.kind_json,
                spans_json = excluded.spans_json,
                updated_at = excluded.updated_at",
            params![
                block.id,
                doc_id,
                block.parent_id,
                order_index,
                kind_json,
                spans_json,
                created_at,
                updated_at,
            ],
        )?;
        Ok(())
    }

    /// Fetch a single [`Block`] by ID, including its ordered `children` IDs.
    pub fn get_block(&self, block_id: &str) -> Result<Option<Block>> {
        let row = self
            .conn
            .query_row(
                "SELECT id, parent_id, kind_json, spans_json, created_at, updated_at
                 FROM blocks WHERE id = ?1",
                params![block_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()?;

        let Some((id, parent_id, kind_json, spans_json, created_at_str, updated_at_str)) = row
        else {
            return Ok(None);
        };

        let mut child_stmt = self.conn.prepare(
            "SELECT id FROM blocks WHERE parent_id = ?1 ORDER BY order_index ASC, id ASC",
        )?;
        let children: Vec<String> = child_stmt
            .query_map(params![id], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(Some(Block {
            id,
            parent_id,
            kind: serde_json::from_str(&kind_json)?,
            content: serde_json::from_str(&spans_json)?,
            children,
            created_at: parse_ts(&created_at_str)?,
            updated_at: parse_ts(&updated_at_str)?,
        }))
    }

    /// List all [`Block`]s belonging to `doc_id` with `children` populated.
    pub fn list_blocks(&self, doc_id: &str) -> Result<Vec<Block>> {
        let (roots, blocks) = load_blocks_tree_from_conn(&self.conn, doc_id)?;
        let mut out = Vec::with_capacity(blocks.len());
        let mut visited: HashSet<String> = HashSet::new();

        fn visit(
            id: &str,
            blocks: &std::collections::BTreeMap<String, Block>,
            visited: &mut HashSet<String>,
            out: &mut Vec<Block>,
        ) {
            if !visited.insert(id.to_owned()) {
                return;
            }
            if let Some(block) = blocks.get(id) {
                out.push(block.clone());
                for child in &block.children {
                    visit(child, blocks, visited, out);
                }
            }
        }

        for root in &roots {
            visit(root, &blocks, &mut visited, &mut out);
        }
        for id in blocks.keys() {
            if !visited.contains(id) {
                visit(id, &blocks, &mut visited, &mut out);
            }
        }
        Ok(out)
    }

    /// Delete a single block by ID. Returns `true` if a row was deleted.
    pub fn delete_block(&self, block_id: &str) -> Result<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM blocks WHERE id = ?1", params![block_id])?;
        Ok(affected > 0)
    }

    /// Delete all blocks for a document. Returns count deleted.
    pub fn delete_blocks_for_doc(&self, doc_id: &str) -> Result<usize> {
        let affected = self
            .conn
            .execute("DELETE FROM blocks WHERE doc_id = ?1", params![doc_id])?;
        Ok(affected)
    }

    // =========================================================================
    // Canvas Elements
    // =========================================================================

    /// Insert or update a single [`EdgelessElement`].
    pub fn upsert_canvas_element(&self, doc_id: &str, element: &EdgelessElement) -> Result<()> {
        self.upsert_canvas_element_inner(doc_id, element)
    }

    /// Atomically insert or update a batch of [`EdgelessElement`]s.
    pub fn batch_upsert_canvas_elements(
        &self,
        doc_id: &str,
        elements: &[EdgelessElement],
    ) -> Result<()> {
        let sp = Savepoint::begin(&self.conn)?;
        for element in elements {
            self.upsert_canvas_element_inner(doc_id, element)?;
        }
        sp.commit()
    }

    fn upsert_canvas_element_inner(&self, doc_id: &str, element: &EdgelessElement) -> Result<()> {
        let xywh_json = serde_json::to_string(&element.xywh)?;
        let kind_json = serde_json::to_string(&element.kind)?;
        let created_at = format_ts(&element.created_at);
        let updated_at = format_ts(&element.updated_at);

        self.conn.execute(
            "INSERT INTO canvas_elements (
                id, doc_id, z_index, locked, xywh_json, rotation, opacity,
                group_id, frame_id, kind_json, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                doc_id = excluded.doc_id,
                z_index = excluded.z_index,
                locked = excluded.locked,
                xywh_json = excluded.xywh_json,
                rotation = excluded.rotation,
                opacity = excluded.opacity,
                group_id = excluded.group_id,
                frame_id = excluded.frame_id,
                kind_json = excluded.kind_json,
                updated_at = excluded.updated_at",
            params![
                element.id,
                doc_id,
                element.z_index,
                i64::from(element.locked),
                xywh_json,
                element.rotate,
                element.opacity,
                element.group_id,
                element.frame_id,
                kind_json,
                created_at,
                updated_at,
            ],
        )?;
        Ok(())
    }

    /// Fetch a single [`EdgelessElement`] by ID.
    pub fn get_canvas_element(&self, element_id: &str) -> Result<Option<EdgelessElement>> {
        let row = self
            .conn
            .query_row(
                "SELECT id, z_index, locked, xywh_json, rotation, opacity, group_id, frame_id,
                        kind_json, created_at, updated_at
                 FROM canvas_elements WHERE id = ?1",
                params![element_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, f64>(4)?,
                        row.get::<_, f64>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, Option<String>>(7)?,
                        row.get::<_, String>(8)?,
                        row.get::<_, String>(9)?,
                        row.get::<_, String>(10)?,
                    ))
                },
            )
            .optional()?;

        let Some((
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
        )) = row
        else {
            return Ok(None);
        };

        Ok(Some(EdgelessElement {
            id,
            xywh: serde_json::from_str(&xywh_json)?,
            rotate: rotation,
            z_index,
            locked: locked != 0,
            opacity,
            group_id,
            frame_id,
            kind: serde_json::from_str(&kind_json)?,
            created_at: parse_ts(&created_at_str)?,
            updated_at: parse_ts(&updated_at_str)?,
        }))
    }

    /// List all [`EdgelessElement`]s for `doc_id`, ordered by `z_index ASC`.
    pub fn list_canvas_elements(&self, doc_id: &str) -> Result<Vec<EdgelessElement>> {
        load_canvas_elements_from_conn(&self.conn, doc_id)
    }

    /// Delete a single canvas element by ID. Returns `true` if deleted.
    pub fn delete_canvas_element(&self, element_id: &str) -> Result<bool> {
        let affected = self.conn.execute(
            "DELETE FROM canvas_elements WHERE id = ?1",
            params![element_id],
        )?;
        Ok(affected > 0)
    }

    /// Atomically delete multiple canvas elements scoped to `doc_id`. Returns count deleted.
    pub fn delete_canvas_elements(&self, doc_id: &str, element_ids: &[String]) -> Result<usize> {
        let sp = Savepoint::begin(&self.conn)?;
        let mut total = 0usize;
        for element_id in element_ids {
            total += self.conn.execute(
                "DELETE FROM canvas_elements WHERE doc_id = ?1 AND id = ?2",
                params![doc_id, element_id],
            )?;
        }
        sp.commit()?;
        Ok(total)
    }

    // =========================================================================
    // Databases
    // =========================================================================

    /// Insert or update a [`DatabaseModel`].
    pub fn upsert_database(&self, db: &DatabaseModel) -> Result<()> {
        self.upsert_database_inner(db)
    }

    fn upsert_database_inner(&self, db: &DatabaseModel) -> Result<()> {
        let data_json = serde_json::to_string(db)?;
        let updated_at = format_ts(&db.updated_at);
        self.conn.execute(
            "INSERT INTO databases (id, doc_id, workspace_id, data_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                doc_id = excluded.doc_id,
                workspace_id = excluded.workspace_id,
                data_json = excluded.data_json,
                updated_at = excluded.updated_at",
            params![db.id, db.doc_id, db.workspace_id, data_json, updated_at],
        )?;
        Ok(())
    }

    /// Fetch a single [`DatabaseModel`] by ID.
    pub fn get_database(&self, database_id: &str) -> Result<Option<DatabaseModel>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT data_json FROM databases WHERE id = ?1",
                params![database_id],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| serde_json::from_str(&s).map_err(StorageError::from))
            .transpose()
    }

    /// List all [`DatabaseModel`]s attached to a document.
    pub fn list_databases_for_doc(&self, doc_id: &str) -> Result<Vec<DatabaseModel>> {
        load_databases_for_doc_from_conn(&self.conn, doc_id)
    }

    /// List all [`DatabaseModel`]s belonging to a workspace.
    pub fn list_databases_for_workspace(&self, workspace_id: &str) -> Result<Vec<DatabaseModel>> {
        let mut stmt = self.conn.prepare(
            "SELECT data_json FROM databases
             WHERE workspace_id = ?1
             ORDER BY updated_at DESC, id ASC",
        )?;
        let rows = stmt.query_map(params![workspace_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row_res in rows {
            out.push(serde_json::from_str(&row_res?)?);
        }
        Ok(out)
    }

    /// Delete a database by ID. Returns `true` if deleted.
    pub fn delete_database(&self, database_id: &str) -> Result<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM databases WHERE id = ?1", params![database_id])?;
        Ok(affected > 0)
    }

    // =========================================================================
    // Collections
    // =========================================================================

    /// Insert or update a smart [`Collection`].
    pub fn upsert_collection(&self, collection: &Collection) -> Result<()> {
        let data_json = serde_json::to_string(collection)?;
        let updated_at = format_ts(&collection.updated_at);
        self.conn.execute(
            "INSERT INTO collections (id, workspace_id, data_json, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                workspace_id = excluded.workspace_id,
                data_json = excluded.data_json,
                updated_at = excluded.updated_at",
            params![collection.id, collection.workspace_id, data_json, updated_at],
        )?;
        Ok(())
    }

    /// Fetch a single [`Collection`] by ID.
    pub fn get_collection(&self, collection_id: &str) -> Result<Option<Collection>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT data_json FROM collections WHERE id = ?1",
                params![collection_id],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| serde_json::from_str(&s).map_err(StorageError::from))
            .transpose()
    }

    /// List all [`Collection`]s in a workspace.
    pub fn list_collections(&self, workspace_id: &str) -> Result<Vec<Collection>> {
        let mut stmt = self.conn.prepare(
            "SELECT data_json FROM collections
             WHERE workspace_id = ?1
             ORDER BY updated_at DESC, id ASC",
        )?;
        let rows = stmt.query_map(params![workspace_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row_res in rows {
            out.push(serde_json::from_str(&row_res?)?);
        }
        Ok(out)
    }

    /// Delete a collection by ID. Returns `true` if deleted.
    pub fn delete_collection(&self, collection_id: &str) -> Result<bool> {
        let affected = self.conn.execute(
            "DELETE FROM collections WHERE id = ?1",
            params![collection_id],
        )?;
        Ok(affected > 0)
    }

    // =========================================================================
    // Tags
    // =========================================================================

    /// Insert or update a workspace [`Tag`].
    pub fn upsert_tag(&self, tag: &Tag) -> Result<()> {
        let created_at = format_ts(&tag.created_at);
        self.conn.execute(
            "INSERT INTO tags (id, workspace_id, name, color, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                workspace_id = excluded.workspace_id,
                name = excluded.name,
                color = excluded.color",
            params![tag.id, tag.workspace_id, tag.name, tag.color, created_at],
        )?;
        Ok(())
    }

    /// Fetch a single [`Tag`] by ID.
    pub fn get_tag(&self, tag_id: &str) -> Result<Option<Tag>> {
        let row = self
            .conn
            .query_row(
                "SELECT id, workspace_id, name, color, created_at FROM tags WHERE id = ?1",
                params![tag_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, workspace_id, name, color, created_at_str)) = row else {
            return Ok(None);
        };
        Ok(Some(Tag {
            id,
            workspace_id,
            name,
            color,
            created_at: parse_ts(&created_at_str)?,
        }))
    }

    /// List all [`Tag`]s in a workspace ordered by name ascending.
    pub fn list_tags(&self, workspace_id: &str) -> Result<Vec<Tag>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, workspace_id, name, color, created_at
             FROM tags WHERE workspace_id = ?1 ORDER BY name ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![workspace_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row_res in rows {
            let (id, ws_id, name, color, created_at_str) = row_res?;
            out.push(Tag {
                id,
                workspace_id: ws_id,
                name,
                color,
                created_at: parse_ts(&created_at_str)?,
            });
        }
        Ok(out)
    }

    /// Delete a tag by ID. Returns `true` if deleted.
    pub fn delete_tag(&self, tag_id: &str) -> Result<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM tags WHERE id = ?1", params![tag_id])?;
        Ok(affected > 0)
    }

    // =========================================================================
    // Folders
    // =========================================================================

    /// Insert or update a sidebar [`FolderNode`].
    pub fn upsert_folder(&self, folder: &FolderNode) -> Result<()> {
        let data_json = serde_json::to_string(folder)?;
        self.conn.execute(
            "INSERT INTO folders (id, workspace_id, parent_id, order_index, data_json)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                workspace_id = excluded.workspace_id,
                parent_id = excluded.parent_id,
                order_index = excluded.order_index,
                data_json = excluded.data_json",
            params![
                folder.id,
                folder.workspace_id,
                folder.parent_id,
                folder.order,
                data_json
            ],
        )?;
        Ok(())
    }

    /// Fetch a single [`FolderNode`] by ID.
    pub fn get_folder(&self, folder_id: &str) -> Result<Option<FolderNode>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT data_json FROM folders WHERE id = ?1",
                params![folder_id],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| serde_json::from_str(&s).map_err(StorageError::from))
            .transpose()
    }

    /// List all [`FolderNode`]s in a workspace ordered by `order_index ASC`.
    pub fn list_folders(&self, workspace_id: &str) -> Result<Vec<FolderNode>> {
        let mut stmt = self.conn.prepare(
            "SELECT data_json FROM folders
             WHERE workspace_id = ?1
             ORDER BY order_index ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![workspace_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row_res in rows {
            out.push(serde_json::from_str(&row_res?)?);
        }
        Ok(out)
    }

    /// Delete a folder by ID. Returns `true` if deleted.
    pub fn delete_folder(&self, folder_id: &str) -> Result<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM folders WHERE id = ?1", params![folder_id])?;
        Ok(affected > 0)
    }

    // =========================================================================
    // Favorites
    // =========================================================================

    /// Insert or update a sidebar [`FavoriteItem`].
    pub fn upsert_favorite(&self, item: &FavoriteItem) -> Result<()> {
        let data_json = serde_json::to_string(item)?;
        self.conn.execute(
            "INSERT INTO favorites (id, workspace_id, order_index, data_json)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                workspace_id = excluded.workspace_id,
                order_index = excluded.order_index,
                data_json = excluded.data_json",
            params![item.id, item.workspace_id, item.order, data_json],
        )?;
        Ok(())
    }

    /// Fetch a single [`FavoriteItem`] by ID.
    pub fn get_favorite(&self, favorite_id: &str) -> Result<Option<FavoriteItem>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT data_json FROM favorites WHERE id = ?1",
                params![favorite_id],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| serde_json::from_str(&s).map_err(StorageError::from))
            .transpose()
    }

    /// List all [`FavoriteItem`]s in a workspace ordered by `order_index ASC`.
    pub fn list_favorites(&self, workspace_id: &str) -> Result<Vec<FavoriteItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT data_json FROM favorites
             WHERE workspace_id = ?1
             ORDER BY order_index ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![workspace_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row_res in rows {
            out.push(serde_json::from_str(&row_res?)?);
        }
        Ok(out)
    }

    /// Delete a favorite item by ID. Returns `true` if deleted.
    pub fn delete_favorite(&self, favorite_id: &str) -> Result<bool> {
        let affected = self.conn.execute(
            "DELETE FROM favorites WHERE id = ?1",
            params![favorite_id],
        )?;
        Ok(affected > 0)
    }

    // =========================================================================
    // Comments
    // =========================================================================

    /// Insert or update a [`LocalComment`].
    pub fn upsert_comment(&self, comment: &LocalComment) -> Result<()> {
        self.upsert_comment_inner(comment)
    }

    fn upsert_comment_inner(&self, comment: &LocalComment) -> Result<()> {
        let data_json = serde_json::to_string(comment)?;
        let created_at = format_ts(&comment.created_at);
        self.conn.execute(
            "INSERT INTO comments (id, doc_id, block_id, data_json, created_at, resolved)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                doc_id = excluded.doc_id,
                block_id = excluded.block_id,
                data_json = excluded.data_json,
                resolved = excluded.resolved",
            params![
                comment.id,
                comment.doc_id,
                comment.block_id,
                data_json,
                created_at,
                i64::from(comment.resolved),
            ],
        )?;
        Ok(())
    }

    /// Fetch a single [`LocalComment`] by ID.
    pub fn get_comment(&self, comment_id: &str) -> Result<Option<LocalComment>> {
        let row = self
            .conn
            .query_row(
                "SELECT data_json, resolved FROM comments WHERE id = ?1",
                params![comment_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()?;
        let Some((data_json, resolved)) = row else {
            return Ok(None);
        };
        let mut comment: LocalComment = serde_json::from_str(&data_json)?;
        comment.resolved = resolved != 0;
        Ok(Some(comment))
    }

    /// List all [`LocalComment`]s on a document ordered by `created_at ASC`.
    pub fn list_comments(&self, doc_id: &str) -> Result<Vec<LocalComment>> {
        load_comments_from_conn(&self.conn, doc_id)
    }

    /// Toggle the `resolved` flag on a comment. Returns `true` if the comment existed.
    pub fn set_comment_resolved(&self, comment_id: &str, resolved: bool) -> Result<bool> {
        let Some(mut comment) = self.get_comment(comment_id)? else {
            return Ok(false);
        };
        comment.resolved = resolved;
        comment.updated_at = Utc::now();
        self.upsert_comment(&comment)?;
        Ok(true)
    }

    /// Delete a comment by ID. Returns `true` if deleted.
    pub fn delete_comment(&self, comment_id: &str) -> Result<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM comments WHERE id = ?1", params![comment_id])?;
        Ok(affected > 0)
    }

    // =========================================================================
    // Op Logs
    // =========================================================================

    /// Append a CRDT operation entry with an explicit sequence number (idempotent upsert).
    pub fn append_op_log(&self, doc_id: &str, seq: i64, op_json: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO op_logs (doc_id, seq, op_json)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(doc_id, seq) DO UPDATE SET op_json = excluded.op_json",
            params![doc_id, seq, op_json],
        )?;
        Ok(())
    }

    /// Atomically assign the next monotonically increasing `seq` for `doc_id` and append `op_json`.
    pub fn append_op_log_auto(&self, doc_id: &str, op_json: &str) -> Result<i64> {
        let sp = Savepoint::begin(&self.conn)?;
        let next_seq: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM op_logs WHERE doc_id = ?1",
            params![doc_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO op_logs (doc_id, seq, op_json) VALUES (?1, ?2, ?3)",
            params![doc_id, next_seq, op_json],
        )?;
        sp.commit()?;
        Ok(next_seq)
    }

    /// List op log entries for `doc_id` in ascending `seq` order, optionally after `after_seq`.
    pub fn list_op_logs(&self, doc_id: &str, after_seq: Option<i64>) -> Result<Vec<OpLogEntry>> {
        let min_seq = after_seq.unwrap_or(i64::MIN);
        let mut stmt = self.conn.prepare(
            "SELECT doc_id, seq, op_json FROM op_logs
             WHERE doc_id = ?1 AND seq > ?2
             ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map(params![doc_id, min_seq], |r| {
            Ok(OpLogEntry {
                doc_id: r.get(0)?,
                seq: r.get(1)?,
                op_json: r.get(2)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Atomically replace all op log entries for `doc_id` (useful after CRDT compaction).
    pub fn replace_op_logs(&self, doc_id: &str, entries: &[(i64, String)]) -> Result<()> {
        let sp = Savepoint::begin(&self.conn)?;
        self.conn
            .execute("DELETE FROM op_logs WHERE doc_id = ?1", params![doc_id])?;
        for (seq, op_json) in entries {
            self.conn.execute(
                "INSERT INTO op_logs (doc_id, seq, op_json) VALUES (?1, ?2, ?3)",
                params![doc_id, seq, op_json],
            )?;
        }
        sp.commit()
    }

    /// Delete all op log entries for `doc_id`. Returns count deleted.
    pub fn delete_op_logs(&self, doc_id: &str) -> Result<usize> {
        let affected = self
            .conn
            .execute("DELETE FROM op_logs WHERE doc_id = ?1", params![doc_id])?;
        Ok(affected)
    }

    // =========================================================================
    // Document History Snapshots
    // =========================================================================

    /// Save a point-in-time [`DocSnapshot`].
    pub fn save_snapshot(&self, snapshot: &DocSnapshot) -> Result<()> {
        let doc_json = serde_json::to_string(&snapshot.doc)?;
        let created_at = format_ts(&snapshot.meta.created_at);
        let revision = i64::try_from(snapshot.meta.revision).map_err(|_| {
            StorageError::InvalidData(format!(
                "revision overflow for snapshot {}",
                snapshot.meta.id
            ))
        })?;
        self.conn.execute(
            "INSERT INTO snapshots (id, doc_id, workspace_id, label, revision, doc_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                label = excluded.label,
                revision = excluded.revision,
                doc_json = excluded.doc_json",
            params![
                snapshot.meta.id,
                snapshot.meta.doc_id,
                snapshot.meta.workspace_id,
                snapshot.meta.label,
                revision,
                doc_json,
                created_at,
            ],
        )?;
        Ok(())
    }

    /// List [`DocSnapshotMeta`] headers for a document, newest first.
    pub fn list_snapshots(&self, doc_id: &str) -> Result<Vec<DocSnapshotMeta>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, doc_id, workspace_id, label, revision, created_at
             FROM snapshots WHERE doc_id = ?1 ORDER BY created_at DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![doc_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row_res in rows {
            let (id, d_id, ws_id, label, rev_i64, created_str) = row_res?;
            let revision = u64::try_from(rev_i64).map_err(|_| {
                StorageError::InvalidData(format!("negative snapshot revision {rev_i64}"))
            })?;
            out.push(DocSnapshotMeta {
                id,
                doc_id: d_id,
                workspace_id: ws_id,
                label,
                revision,
                created_at: parse_ts(&created_str)?,
            });
        }
        Ok(out)
    }

    /// Load a full [`DocSnapshot`] by ID.
    pub fn get_snapshot(&self, snapshot_id: &str) -> Result<Option<DocSnapshot>> {
        let row = self
            .conn
            .query_row(
                "SELECT id, doc_id, workspace_id, label, revision, doc_json, created_at
                 FROM snapshots WHERE id = ?1",
                params![snapshot_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, doc_id, workspace_id, label, rev_i64, doc_json, created_str)) = row else {
            return Ok(None);
        };
        let revision = u64::try_from(rev_i64).map_err(|_| {
            StorageError::InvalidData(format!("negative snapshot revision {rev_i64}"))
        })?;
        let doc: Doc = serde_json::from_str(&doc_json)?;
        Ok(Some(DocSnapshot {
            meta: DocSnapshotMeta {
                id,
                doc_id,
                workspace_id,
                label,
                revision,
                created_at: parse_ts(&created_str)?,
            },
            doc,
        }))
    }

    /// Delete a snapshot by ID. Returns `true` if deleted.
    pub fn delete_snapshot(&self, snapshot_id: &str) -> Result<bool> {
        let affected = self.conn.execute(
            "DELETE FROM snapshots WHERE id = ?1",
            params![snapshot_id],
        )?;
        Ok(affected > 0)
    }

    // =========================================================================
    // Content-Addressed Blobs
    // =========================================================================

    /// Store raw bytes deduplicated by SHA-256 hash and record workspace blob metadata.
    ///
    /// If the exact hash already exists in `workspace_id`, the existing [`BlobMeta`] is returned
    /// without duplicating storage on disk or in memory.
    pub fn put_blob(
        &self,
        workspace_id: &str,
        filename: &str,
        mime: &str,
        bytes: &[u8],
    ) -> Result<BlobMeta> {
        let hash = sha256_hex(bytes);
        let size_bytes = bytes.len() as u64;
        let size_i64 = i64::try_from(size_bytes)
            .map_err(|_| StorageError::InvalidData("blob exceeds i64 size limit".to_owned()))?;

        let sp = Savepoint::begin(&self.conn)?;

        if let Some(existing) = self.get_blob_meta(workspace_id, &hash)? {
            // Ensure bytes exist in backend (no-op if already present).
            self.blobs.write_bytes(&hash, bytes)?;
            sp.commit()?;
            return Ok(existing);
        }

        let created_at = Utc::now();
        let created_str = format_ts(&created_at);
        self.conn.execute(
            "INSERT INTO blobs (hash, workspace_id, filename, mime, size_bytes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(workspace_id, hash) DO NOTHING",
            params![hash, workspace_id, filename, mime, size_i64, created_str],
        )?;

        // Write bytes only after FK check succeeds; rollback savepoint if I/O fails.
        self.blobs.write_bytes(&hash, bytes)?;
        sp.commit()?;

        Ok(BlobMeta {
            hash,
            workspace_id: workspace_id.to_owned(),
            filename: filename.to_owned(),
            mime: mime.to_owned(),
            size_bytes,
            created_at,
        })
    }

    /// Fetch [`BlobMeta`] for `(workspace_id, hash)`.
    pub fn get_blob_meta(&self, workspace_id: &str, hash: &str) -> Result<Option<BlobMeta>> {
        validate_hash(hash)?;
        let row = self
            .conn
            .query_row(
                "SELECT hash, workspace_id, filename, mime, size_bytes, created_at
                 FROM blobs WHERE workspace_id = ?1 AND hash = ?2",
                params![workspace_id, hash],
                parse_blob_row,
            )
            .optional()?;
        row.transpose()
    }

    /// Fetch [`BlobMeta`] by SHA-256 hash across any workspace (for `GET /blobs/:hash`).
    pub fn get_blob_meta_by_hash(&self, hash: &str) -> Result<Option<BlobMeta>> {
        validate_hash(hash)?;
        let row = self
            .conn
            .query_row(
                "SELECT hash, workspace_id, filename, mime, size_bytes, created_at
                 FROM blobs WHERE hash = ?1 LIMIT 1",
                params![hash],
                parse_blob_row,
            )
            .optional()?;
        row.transpose()
    }

    /// Read raw blob bytes by SHA-256 hash.
    pub fn get_blob_bytes(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        self.blobs.read_bytes(hash)
    }

    /// Fetch both [`BlobMeta`] and raw bytes for `(workspace_id, hash)`.
    pub fn get_blob(
        &self,
        workspace_id: &str,
        hash: &str,
    ) -> Result<Option<(BlobMeta, Vec<u8>)>> {
        let Some(meta) = self.get_blob_meta(workspace_id, hash)? else {
            return Ok(None);
        };
        let Some(bytes) = self.blobs.read_bytes(hash)? else {
            return Ok(None);
        };
        Ok(Some((meta, bytes)))
    }

    /// Fetch a base64-encoded [`BlobData`] payload for Tauri IPC / archive transport.
    pub fn get_blob_data(&self, workspace_id: &str, hash: &str) -> Result<Option<BlobData>> {
        let Some((meta, bytes)) = self.get_blob(workspace_id, hash)? else {
            return Ok(None);
        };
        Ok(Some(BlobData {
            meta,
            data_base64: BASE64_STANDARD.encode(&bytes),
        }))
    }

    /// List all [`BlobMeta`] entries in a workspace ordered newest first.
    pub fn list_blobs(&self, workspace_id: &str) -> Result<Vec<BlobMeta>> {
        let mut stmt = self.conn.prepare(
            "SELECT hash, workspace_id, filename, mime, size_bytes, created_at
             FROM blobs WHERE workspace_id = ?1 ORDER BY created_at DESC, hash ASC",
        )?;
        let rows = stmt.query_map(params![workspace_id], parse_blob_row)?;
        let mut out = Vec::new();
        for row_res in rows {
            out.push(row_res??);
        }
        Ok(out)
    }

    /// Delete a blob entry for `(workspace_id, hash)` and remove the underlying bytes only when
    /// no other workspace references the same SHA-256 hash.
    pub fn delete_blob(&self, workspace_id: &str, hash: &str) -> Result<bool> {
        validate_hash(hash)?;
        let affected = self.conn.execute(
            "DELETE FROM blobs WHERE workspace_id = ?1 AND hash = ?2",
            params![workspace_id, hash],
        )?;
        if affected == 0 {
            return Ok(false);
        }
        let remaining: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM blobs WHERE hash = ?1",
            params![hash],
            |r| r.get(0),
        )?;
        if remaining == 0 {
            let _ = self.blobs.remove_bytes(hash)?;
        }
        Ok(true)
    }

    /// Return the content-addressed disk path `<data_dir>/blobs/<first2>/<sha256>` when disk-backed.
    pub fn blob_disk_path(&self, hash: &str) -> Result<Option<PathBuf>> {
        self.blobs.disk_path(hash)
    }

    /// Sweep disk or in-memory blobs that are no longer referenced by any row in `blobs`.
    pub fn gc_orphaned_blobs(&self) -> Result<usize> {
        let mut stmt = self.conn.prepare("SELECT DISTINCT hash FROM blobs")?;
        let live: HashSet<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<HashSet<_>, _>>()?;
        self.blobs.gc_unreferenced(&live)
    }
}

fn configure_connection(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;
         PRAGMA synchronous = NORMAL;",
    )?;
    Ok(())
}

fn parse_workspace_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<Workspace>> {
    let id: String = row.get(0)?;
    let name: String = row.get(1)?;
    let icon: Option<String> = row.get(2)?;
    let description: String = row.get(3)?;
    let avatar_blob_hash: Option<String> = row.get(4)?;
    let settings_json: String = row.get(5)?;
    let custom_property_defs_json: String = row.get(6)?;
    let created_at_str: String = row.get(7)?;
    let updated_at_str: String = row.get(8)?;

    Ok((|| {
        let settings: WorkspaceSettings = serde_json::from_str(&settings_json)?;
        let custom_properties: Vec<CustomPropertyDef> =
            serde_json::from_str(&custom_property_defs_json)?;
        let created_at = parse_ts(&created_at_str)?;
        let updated_at = parse_ts(&updated_at_str)?;

        Ok(Workspace {
            id,
            meta: WorkspaceMeta {
                name,
                icon,
                description,
                avatar_blob_hash,
            },
            settings,
            custom_properties,
            created_at,
            updated_at,
        })
    })())
}

fn parse_blob_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<BlobMeta>> {
    let hash: String = row.get(0)?;
    let workspace_id: String = row.get(1)?;
    let filename: String = row.get(2)?;
    let mime: String = row.get(3)?;
    let size_i64: i64 = row.get(4)?;
    let created_at_str: String = row.get(5)?;

    Ok((|| {
        let size_bytes = u64::try_from(size_i64).map_err(|_| {
            StorageError::InvalidData(format!("negative blob size {size_i64} for {hash}"))
        })?;
        let created_at = parse_ts(&created_at_str)?;
        Ok(BlobMeta {
            hash,
            workspace_id,
            filename,
            mime,
            size_bytes,
            created_at,
        })
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashMap};

    use la_model::{
        BlockKind, Collection, CollectionRule, CommentReply, CustomPropertyType,
        CustomPropertyValue, DbCellValue, DbColumn, DbColumnType, DbRow, DbView, DbViewKind,
        DocMode, ElementKind, FavoriteTarget, FilterMethod, FilterValue, PaperStock, RichTextSpan,
        RuleField, StickyColor, TextMarks, Theme, XYWH,
    };

    fn assert_send<T: Send>() {}

    fn sample_workspace(id: &str) -> Workspace {
        let now = Utc::now();
        Workspace {
            id: id.to_owned(),
            meta: WorkspaceMeta {
                name: "Studio Notebook".to_owned(),
                icon: Some("notebook".to_owned()),
                description: "Local-first writing & canvas desk".to_owned(),
                avatar_blob_hash: None,
            },
            settings: WorkspaceSettings {
                theme: Theme::Forest,
                paper_stock: PaperStock::DotGrid,
                ..WorkspaceSettings::default()
            },
            custom_properties: vec![CustomPropertyDef {
                id: "prop-status".to_owned(),
                name: "Status".to_owned(),
                property_type: CustomPropertyType::Text,
                icon: Some("tag".to_owned()),
                order: 1,
            }],
            created_at: now,
            updated_at: now,
        }
    }

    fn sample_doc(ws_id: &str, doc_id: &str, title: &str) -> Doc {
        let now = Utc::now();
        let b1 = Block {
            id: format!("{doc_id}-b1"),
            parent_id: None,
            kind: BlockKind::Heading {
                level: 1,
                collapsed: false,
            },
            content: vec![RichTextSpan::plain("Architecture Overview")],
            children: vec![format!("{doc_id}-b2"), format!("{doc_id}-b3")],
            created_at: now,
            updated_at: now,
        };
        let b2 = Block {
            id: format!("{doc_id}-b2"),
            parent_id: Some(format!("{doc_id}-b1")),
            kind: BlockKind::Paragraph,
            content: vec![RichTextSpan {
                text: "First child paragraph".to_owned(),
                marks: TextMarks {
                    bold: true,
                    ..TextMarks::default()
                },
            }],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        let b3 = Block {
            id: format!("{doc_id}-b3"),
            parent_id: Some(format!("{doc_id}-b1")),
            kind: BlockKind::TodoList {
                checked: true,
                collapsed: false,
            },
            content: vec![RichTextSpan::plain("Second child todo")],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        };

        let mut blocks = BTreeMap::new();
        blocks.insert(b1.id.clone(), b1);
        blocks.insert(b2.id.clone(), b2);
        blocks.insert(b3.id.clone(), b3);

        let e1 = EdgelessElement {
            id: format!("{doc_id}-e1"),
            xywh: XYWH::new(10.0, 20.0, 240.0, 160.0),
            rotate: 3.5,
            z_index: 5,
            locked: true,
            opacity: 0.9,
            group_id: None,
            frame_id: None,
            kind: ElementKind::StickyNote {
                text: "Canvas reminder".to_owned(),
                color: StickyColor::Yellow,
                tilted: true,
            },
            created_at: now,
            updated_at: now,
        };
        let mut elements = BTreeMap::new();
        elements.insert(e1.id.clone(), e1);

        let comment = LocalComment {
            id: format!("{doc_id}-c1"),
            doc_id: doc_id.to_owned(),
            block_id: Some(format!("{doc_id}-b2")),
            anchor_quote: Some("First child".to_owned()),
            author: "Local Author".to_owned(),
            body: "Review phrasing".to_owned(),
            resolved: false,
            replies: vec![CommentReply {
                id: format!("{doc_id}-r1"),
                author: "Reviewer".to_owned(),
                body: "Looks good!".to_owned(),
                created_at: now,
            }],
            created_at: now,
            updated_at: now,
        };

        let mut properties = BTreeMap::new();
        properties.insert(
            "prop-status".to_owned(),
            CustomPropertyValue::Text("Draft".to_owned()),
        );

        Doc {
            id: doc_id.to_owned(),
            workspace_id: ws_id.to_owned(),
            meta: DocMeta {
                title: title.to_owned(),
                icon: Some("doc".to_owned()),
                cover_blob_hash: None,
                primary_mode: DocMode::Page,
                paper_stock: Some(PaperStock::IndexCard),
                full_width: Some(true),
                tags: vec!["tag-rust".to_owned(), "tag-local".to_owned()],
                folder_id: Some("folder-1".to_owned()),
                favorite: true,
                is_template: false,
                is_journal: false,
                journal_date: None,
                trashed: false,
                trashed_at: None,
                properties,
                created_at: now,
                updated_at: now,
            },
            root_block_ids: vec![format!("{doc_id}-b1")],
            blocks,
            elements,
            viewport: Viewport {
                x: -40.0,
                y: 85.0,
                zoom: 1.25,
            },
            comments: vec![comment],
            revision: 7,
        }
    }

    fn sample_database(ws_id: &str, doc_id: &str, db_id: &str) -> DatabaseModel {
        let now = Utc::now();
        let mut cells = HashMap::new();
        cells.insert(
            "col-title".to_owned(),
            DbCellValue::Text("Ship Wave 1B".to_owned()),
        );
        DatabaseModel {
            id: db_id.to_owned(),
            workspace_id: ws_id.to_owned(),
            doc_id: doc_id.to_owned(),
            title: "Roadmap Tracker".to_owned(),
            columns: vec![DbColumn {
                id: "col-title".to_owned(),
                name: "Task".to_owned(),
                column_type: DbColumnType::Title,
                width: 240.0,
            }],
            rows: vec![DbRow {
                id: "row-1".to_owned(),
                doc_id: None,
                cells,
                order: 0,
                created_at: now,
                updated_at: now,
            }],
            views: vec![DbView {
                id: "view-table".to_owned(),
                name: "All Tasks".to_owned(),
                kind: DbViewKind::Table,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            }],
            active_view_id: "view-table".to_owned(),
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn storage_is_send_and_fts5_compiled_in() {
        assert_send::<Storage>();
        let storage = Storage::open_in_memory().expect("open in-memory storage");
        assert_eq!(
            storage.schema_version().expect("schema version"),
            LATEST_SCHEMA_VERSION
        );
        assert!(
            storage.has_fts5_support().expect("check fts5"),
            "bundled SQLite must have FTS5 enabled"
        );

        let fk: i64 = storage
            .conn()
            .query_row("PRAGMA foreign_keys;", [], |r| r.get(0))
            .expect("foreign_keys pragma");
        assert_eq!(fk, 1);

        let timeout: i64 = storage
            .conn()
            .query_row("PRAGMA busy_timeout;", [], |r| r.get(0))
            .expect("busy_timeout pragma");
        assert_eq!(timeout, 5000);
    }

    #[test]
    fn migrations_are_idempotent_and_wal_enabled_on_disk() {
        let tmp = tempfile::tempdir().expect("tempdir");
        {
            let mut storage = Storage::open(tmp.path()).expect("open disk storage");
            let mode: String = storage
                .conn()
                .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
                .expect("journal_mode");
            assert_eq!(mode.to_lowercase(), "wal");
            assert_eq!(
                storage.schema_version().expect("version"),
                LATEST_SCHEMA_VERSION
            );

            // Re-running migrations must be a no-op.
            migrations::run_migrations(storage.conn_mut()).expect("idempotent migrations");
            let count: i64 = storage
                .conn()
                .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
                .expect("count migrations");
            assert_eq!(count, MIGRATIONS.len() as i64);
        }

        // Re-opening preserves schema version and WAL mode cleanly.
        let reopened = Storage::open(tmp.path()).expect("reopen storage");
        assert_eq!(
            reopened.schema_version().expect("version after reopen"),
            LATEST_SCHEMA_VERSION
        );
    }

    #[test]
    fn full_entity_crud_and_persistence_across_reopen() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let ws = sample_workspace("ws-1");
        let doc = sample_doc("ws-1", "doc-1", "Design Spec");
        let db = sample_database("ws-1", "doc-1", "db-1");
        let bundle = DocBundle::new(doc.clone(), vec![db.clone()]);

        let now = Utc::now();
        let collection = Collection {
            id: "col-1".to_owned(),
            workspace_id: "ws-1".to_owned(),
            name: "Rust Docs".to_owned(),
            icon: Some("sparkles".to_owned()),
            allow_list: vec!["doc-1".to_owned()],
            rules: vec![CollectionRule {
                field: RuleField::Tags,
                method: FilterMethod::IncludeAnyOf,
                value: Some(FilterValue::Strings(vec!["tag-rust".to_owned()])),
            }],
            match_all: true,
            group_by: None,
            order_by: None,
            created_at: now,
            updated_at: now,
        };
        let tag = Tag {
            id: "tag-rust".to_owned(),
            workspace_id: "ws-1".to_owned(),
            name: "Rust".to_owned(),
            color: "#d97706".to_owned(),
            created_at: now,
        };
        let folder = FolderNode {
            id: "folder-1".to_owned(),
            workspace_id: "ws-1".to_owned(),
            parent_id: None,
            name: "Specs".to_owned(),
            icon: Some("folder".to_owned()),
            order: 2,
            created_at: now,
            updated_at: now,
        };
        let favorite = FavoriteItem {
            id: "fav-1".to_owned(),
            workspace_id: "ws-1".to_owned(),
            target: FavoriteTarget::Doc {
                doc_id: "doc-1".to_owned(),
            },
            order: 0,
            created_at: now,
        };
        let snapshot = DocSnapshot {
            meta: DocSnapshotMeta {
                id: "snap-1".to_owned(),
                doc_id: "doc-1".to_owned(),
                workspace_id: "ws-1".to_owned(),
                label: Some("Initial milestone".to_owned()),
                revision: 7,
                created_at: now,
            },
            doc: doc.clone(),
        };

        {
            let storage = Storage::open(tmp.path()).expect("open");
            storage.upsert_workspace(&ws).expect("upsert ws");
            storage.save_doc_bundle(&bundle).expect("save bundle");
            storage.upsert_collection(&collection).expect("upsert col");
            storage.upsert_tag(&tag).expect("upsert tag");
            storage.upsert_folder(&folder).expect("upsert folder");
            storage.upsert_favorite(&favorite).expect("upsert fav");
            storage.save_snapshot(&snapshot).expect("save snapshot");

            let s1 = storage
                .append_op_log_auto("doc-1", r#"{"op":"init"}"#)
                .expect("append op 1");
            let s2 = storage
                .append_op_log_auto("doc-1", r#"{"op":"edit"}"#)
                .expect("append op 2");
            assert_eq!((s1, s2), (1, 2));

            // Updating doc via save_doc must NOT cascade-delete databases, op_logs, or snapshots!
            let mut updated_doc = doc.clone();
            updated_doc.meta.title = "Design Spec v2".to_owned();
            storage.save_doc(&updated_doc).expect("save_doc update");
            assert!(
                storage.get_database("db-1").expect("get db").is_some(),
                "save_doc must not cascade-delete databases"
            );
            assert_eq!(
                storage.list_op_logs("doc-1", None).expect("op logs").len(),
                2
            );
            assert_eq!(
                storage.list_snapshots("doc-1").expect("snaps").len(),
                1
            );
        }

        // Reopen from disk and verify every single entity persisted faithfully.
        let reopened = Storage::open(tmp.path()).expect("reopen");
        let loaded_ws = reopened
            .get_workspace("ws-1")
            .expect("get ws")
            .expect("ws exists");
        assert_eq!(loaded_ws, ws);

        let loaded_bundle = reopened
            .load_doc_bundle("doc-1")
            .expect("load bundle")
            .expect("bundle exists");
        assert_eq!(loaded_bundle.doc.meta.title, "Design Spec v2");
        assert_eq!(loaded_bundle.doc.root_block_ids, vec!["doc-1-b1"]);
        assert_eq!(
            loaded_bundle.doc.blocks["doc-1-b1"].children,
            vec!["doc-1-b2", "doc-1-b3"]
        );
        assert_eq!(loaded_bundle.doc.elements.len(), 1);
        assert_eq!(loaded_bundle.doc.comments.len(), 1);
        assert_eq!(loaded_bundle.doc.viewport, doc.viewport);
        assert_eq!(loaded_bundle.databases, vec![db]);

        assert_eq!(
            reopened.list_collections("ws-1").expect("cols"),
            vec![collection]
        );
        assert_eq!(reopened.list_tags("ws-1").expect("tags"), vec![tag]);
        assert_eq!(
            reopened.list_folders("ws-1").expect("folders"),
            vec![folder]
        );
        assert_eq!(
            reopened.list_favorites("ws-1").expect("favorites"),
            vec![favorite]
        );

        let ops = reopened.list_op_logs("doc-1", Some(1)).expect("ops > 1");
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].seq, 2);
        assert_eq!(ops[0].op_json, r#"{"op":"edit"}"#);

        let loaded_snap = reopened
            .get_snapshot("snap-1")
            .expect("get snap")
            .expect("snap exists");
        assert_eq!(loaded_snap.meta.label.as_deref(), Some("Initial milestone"));
        assert_eq!(loaded_snap.doc.meta.title, "Design Spec");
    }

    #[test]
    fn blob_sha256_dedup_on_disk_and_in_memory() {
        let payload = b"looseleaf-local-first-image-bytes";
        let expected_hash = sha256_hex(payload);

        // 1. Disk-backed storage + cross-workspace dedup + reopen persistence
        let tmp = tempfile::tempdir().expect("tempdir");
        {
            let storage = Storage::open(tmp.path()).expect("open disk");
            storage
                .upsert_workspace(&sample_workspace("ws-a"))
                .expect("ws-a");
            storage
                .upsert_workspace(&sample_workspace("ws-b"))
                .expect("ws-b");

            let meta1 = storage
                .put_blob("ws-a", "sketch.png", "image/png", payload)
                .expect("put blob 1");
            let meta2 = storage
                .put_blob("ws-a", "sketch-copy.png", "image/png", payload)
                .expect("put blob dup");
            assert_eq!(meta1.hash, expected_hash);
            assert_eq!(meta1, meta2, "same workspace + bytes must deduplicate");

            let disk_path = storage
                .blob_disk_path(&expected_hash)
                .expect("disk path")
                .expect("is disk-backed");
            let expected_path = tmp
                .path()
                .join("blobs")
                .join(&expected_hash[..2])
                .join(&expected_hash);
            assert_eq!(disk_path, expected_path);
            assert!(disk_path.exists());

            // Upload identical bytes into a second workspace: shares disk file.
            let meta_b = storage
                .put_blob("ws-b", "shared.png", "image/png", payload)
                .expect("put blob ws-b");
            assert_eq!(meta_b.hash, expected_hash);

            // Deleting from ws-a must keep the shared file on disk while ws-b references it.
            assert!(storage.delete_blob("ws-a", &expected_hash).expect("del a"));
            assert!(disk_path.exists(), "shared disk blob must remain for ws-b");
            assert!(
                storage
                    .get_blob_meta("ws-a", &expected_hash)
                    .expect("get a")
                    .is_none()
            );
            assert_eq!(
                storage
                    .get_blob_bytes(&expected_hash)
                    .expect("read bytes")
                    .as_deref(),
                Some(payload.as_slice())
            );

            // Deleting from ws-b removes the last reference and deletes the disk file.
            assert!(storage.delete_blob("ws-b", &expected_hash).expect("del b"));
            assert!(!disk_path.exists(), "unreferenced disk blob must be removed");
        }

        // 2. In-memory fallback map
        let mem = Storage::open_in_memory().expect("open mem");
        mem.upsert_workspace(&sample_workspace("ws-mem"))
            .expect("ws-mem");
        let meta = mem
            .put_blob("ws-mem", "note.txt", "text/plain", payload)
            .expect("put mem blob");
        assert_eq!(meta.hash, expected_hash);
        assert!(
            mem.blob_disk_path(&expected_hash)
                .expect("disk path")
                .is_none()
        );
        let blob_data = mem
            .get_blob_data("ws-mem", &expected_hash)
            .expect("get blob data")
            .expect("blob exists");
        assert_eq!(
            BASE64_STANDARD
                .decode(&blob_data.data_base64)
                .expect("decode b64"),
            payload
        );
        assert!(mem.delete_blob("ws-mem", &expected_hash).expect("del mem"));
        assert!(
            mem.get_blob_bytes(&expected_hash)
                .expect("read after del")
                .is_none()
        );
    }

    #[test]
    fn granular_block_element_comment_journal_and_trash_crud() {
        let storage = Storage::open_in_memory().expect("open mem");
        storage.upsert_workspace(&sample_workspace("ws-1")).expect("ws");

        let mut journal = sample_doc("ws-1", "doc-j1", "2026-12-30");
        journal.meta.is_journal = true;
        journal.meta.journal_date = Some("2026-12-30".to_owned());
        storage.save_doc(&journal).expect("save journal");

        let mut trashed = sample_doc("ws-1", "doc-t1", "Old Draft");
        trashed.meta.trashed = true;
        trashed.meta.trashed_at = Some(Utc::now());
        storage.save_doc(&trashed).expect("save trashed");

        // Journal lookup & monthly listing
        let found_j = storage
            .get_journal_doc("ws-1", "2026-12-30")
            .expect("get journal")
            .expect("journal exists");
        assert_eq!(found_j.id, "doc-j1");
        let dec = storage
            .list_journals_by_month("ws-1", 2026, 12)
            .expect("dec journals");
        assert_eq!(dec.len(), 1);
        assert_eq!(dec[0].id, "doc-j1");

        // Filtered summaries exclude trashed by default
        let active = storage
            .list_doc_summaries("ws-1", &DocListFilter::default())
            .expect("active summaries");
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, "doc-j1");
        assert!(active[0].word_count > 0);
        assert_eq!(active[0].block_count, 3);
        assert_eq!(active[0].element_count, 1);

        // Empty trash removes only trashed docs
        assert_eq!(storage.empty_trash("ws-1").expect("empty trash"), 1);
        assert!(storage.load_doc("doc-t1").expect("load trashed").is_none());
        assert!(storage.load_doc("doc-j1").expect("load journal").is_some());

        // Granular block upsert & delete
        let now = Utc::now();
        let extra_block = Block {
            id: "blk-extra".to_owned(),
            parent_id: None,
            kind: BlockKind::Quote,
            content: vec![RichTextSpan::plain("Standalone quote")],
            children: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        storage
            .upsert_block("doc-j1", &extra_block, 10)
            .expect("upsert block");
        let fetched_b = storage
            .get_block("blk-extra")
            .expect("get block")
            .expect("exists");
        assert_eq!(fetched_b.kind, BlockKind::Quote);
        assert!(storage.delete_block("blk-extra").expect("delete block"));

        // Granular comment resolution toggle
        assert!(
            storage
                .set_comment_resolved("doc-j1-c1", true)
                .expect("resolve")
        );
        let c = storage
            .get_comment("doc-j1-c1")
            .expect("get comment")
            .expect("exists");
        assert!(c.resolved);

        // Granular canvas element batch upsert & delete
        let elem = EdgelessElement {
            id: "el-extra".to_owned(),
            xywh: XYWH::new(0.0, 0.0, 100.0, 50.0),
            rotate: 0.0,
            z_index: 20,
            locked: false,
            opacity: 1.0,
            group_id: None,
            frame_id: None,
            kind: ElementKind::Frame {
                title: "Slide 1".to_owned(),
                background: None,
                preset: la_model::FramePreset::Presentation16x9,
                order: 0,
            },
            created_at: now,
            updated_at: now,
        };
        storage
            .batch_upsert_canvas_elements("doc-j1", &[elem])
            .expect("batch upsert");
        assert_eq!(
            storage.list_canvas_elements("doc-j1").expect("list elems").len(),
            2
        );
        assert_eq!(
            storage
                .delete_canvas_elements("doc-j1", &["el-extra".to_owned()])
                .expect("delete elems"),
            1
        );

        // Op log replace (compaction)
        storage
            .replace_op_logs("doc-j1", &[(1, r#"{"compacted":true}"#.to_owned())])
            .expect("replace ops");
        let ops = storage.list_op_logs("doc-j1", None).expect("list ops");
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].op_json, r#"{"compacted":true}"#);

        // Delete workspace cascades everything cleanly
        assert!(storage.delete_workspace("ws-1").expect("del ws"));
        assert!(storage.get_workspace("ws-1").expect("get ws").is_none());
        assert!(storage.load_doc("doc-j1").expect("load doc").is_none());
    }

    #[test]
    fn foreign_key_enforcement_invalid_hash_and_orphan_blob_gc() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let storage = Storage::open(tmp.path()).expect("open disk");

        // Saving a doc for a non-existent workspace must fail FK constraint.
        let orphan_doc = sample_doc("missing-ws", "doc-orphan", "Orphan");
        assert!(matches!(
            storage.save_doc(&orphan_doc),
            Err(StorageError::Sqlite(_))
        ));

        // put_blob for a non-existent workspace must fail FK and NOT leave a file on disk.
        let bytes = b"should-not-persist-without-workspace";
        let hash = sha256_hex(bytes);
        assert!(matches!(
            storage.put_blob("missing-ws", "bad.bin", "application/octet-stream", bytes),
            Err(StorageError::Sqlite(_))
        ));
        let disk_path = storage
            .blob_disk_path(&hash)
            .expect("valid hash")
            .expect("disk path");
        assert!(
            !disk_path.exists(),
            "failed FK put_blob must not leave orphaned file on disk"
        );

        // Path traversal / uppercase / short hashes must be rejected.
        for bad in [
            "../../etc/passwd",
            "ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
            "short",
        ] {
            assert!(matches!(
                storage.get_blob_bytes(bad),
                Err(StorageError::InvalidHash(_))
            ));
            assert!(matches!(
                storage.delete_blob("ws-1", bad),
                Err(StorageError::InvalidHash(_))
            ));
        }

        // Orphan GC removes stray unreferenced blobs while keeping live ones.
        storage
            .upsert_workspace(&sample_workspace("ws-1"))
            .expect("ws-1");
        let live_meta = storage
            .put_blob("ws-1", "live.txt", "text/plain", b"live-content")
            .expect("live blob");
        let stray_hash = sha256_hex(b"stray-unreferenced");
        let stray_dir = tmp.path().join("blobs").join(&stray_hash[..2]);
        std::fs::create_dir_all(&stray_dir).expect("mkdir stray");
        let stray_file = stray_dir.join(&stray_hash);
        std::fs::write(&stray_file, b"stray-unreferenced").expect("write stray");

        assert_eq!(storage.gc_orphaned_blobs().expect("gc"), 1);
        assert!(!stray_file.exists());
        assert_eq!(
            storage
                .get_blob_bytes(&live_meta.hash)
                .expect("read live")
                .as_deref(),
            Some(b"live-content".as_slice())
        );
    }

    #[test]
    fn nested_block_tree_preserves_non_alphabetical_order_across_three_levels() {
        let storage = Storage::open_in_memory().expect("open mem");
        storage
            .upsert_workspace(&sample_workspace("ws-1"))
            .expect("ws-1");

        let now = Utc::now();
        let make_blk = |id: &str, parent: Option<&str>, children: Vec<&str>| Block {
            id: id.to_owned(),
            parent_id: parent.map(str::to_owned),
            kind: BlockKind::Paragraph,
            content: vec![RichTextSpan::plain(id)],
            children: children.into_iter().map(str::to_owned).collect(),
            created_at: now,
            updated_at: now,
        };

        let mut blocks = BTreeMap::new();
        for b in [
            make_blk("z-root", None, vec!["z-child", "a-child"]),
            make_blk("a-root", None, vec![]),
            make_blk("z-child", Some("z-root"), vec!["grand-b", "grand-a"]),
            make_blk("a-child", Some("z-root"), vec![]),
            make_blk("grand-b", Some("z-child"), vec![]),
            make_blk("grand-a", Some("z-child"), vec![]),
        ] {
            blocks.insert(b.id.clone(), b);
        }

        let mut doc = sample_doc("ws-1", "doc-tree", "Nested Tree");
        doc.root_block_ids = vec!["z-root".to_owned(), "a-root".to_owned()];
        doc.blocks = blocks;
        doc.elements.clear();
        doc.comments.clear();

        storage.save_doc(&doc).expect("save tree");
        let loaded = storage
            .load_doc("doc-tree")
            .expect("load tree")
            .expect("exists");

        assert_eq!(loaded.root_block_ids, vec!["z-root", "a-root"]);
        assert_eq!(loaded.blocks["z-root"].children, vec!["z-child", "a-child"]);
        assert_eq!(
            loaded.blocks["z-child"].children,
            vec!["grand-b", "grand-a"]
        );

        let listed_ids: Vec<String> = storage
            .list_blocks("doc-tree")
            .expect("list blocks")
            .into_iter()
            .map(|b| b.id)
            .collect();
        assert_eq!(
            listed_ids,
            vec!["z-root", "z-child", "grand-b", "grand-a", "a-child", "a-root"]
        );
    }

    #[test]
    fn update_doc_meta_viewport_filters_and_cascade_delete() {
        let storage = Storage::open_in_memory().expect("open mem");
        storage
            .upsert_workspace(&sample_workspace("ws-1"))
            .expect("ws-1");

        let mut tpl = sample_doc("ws-1", "doc-tpl", "Meeting Template");
        tpl.meta.is_template = true;
        tpl.meta.folder_id = Some("folder-tpl".to_owned());
        tpl.meta.tags = vec!["tag-tpl".to_owned()];
        let db = sample_database("ws-1", "doc-tpl", "db-tpl");
        storage
            .save_doc_bundle(&DocBundle::new(tpl.clone(), vec![db]))
            .expect("save tpl");

        let mut updated_meta = tpl.meta.clone();
        updated_meta.title = "Standup Template".to_owned();
        assert!(
            storage
                .update_doc_meta("doc-tpl", &updated_meta)
                .expect("update meta")
        );
        let new_vp = Viewport {
            x: 120.0,
            y: -50.0,
            zoom: 2.0,
        };
        assert!(
            storage
                .update_doc_viewport("doc-tpl", &new_vp)
                .expect("update vp")
        );

        let loaded = storage.load_doc("doc-tpl").expect("load").expect("exists");
        assert_eq!(loaded.meta.title, "Standup Template");
        assert_eq!(loaded.viewport, new_vp);

        let tpls = storage
            .list_doc_summaries(
                "ws-1",
                &DocListFilter {
                    include_trashed: false,
                    folder_id: Some("folder-tpl".to_owned()),
                    tag_id: Some("tag-tpl".to_owned()),
                    templates_only: true,
                    journals_only: false,
                },
            )
            .expect("filtered templates");
        assert_eq!(tpls.len(), 1);
        assert_eq!(tpls[0].id, "doc-tpl");
        assert_eq!(
            storage
                .list_databases_for_workspace("ws-1")
                .expect("ws dbs")
                .len(),
            1
        );

        assert!(storage.delete_doc("doc-tpl").expect("delete doc"));
        assert!(
            storage
                .list_databases_for_workspace("ws-1")
                .expect("ws dbs after del")
                .is_empty()
        );
        assert!(
            storage
                .list_blocks("doc-tpl")
                .expect("blocks after del")
                .is_empty()
        );
    }
}
