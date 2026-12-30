//! Atomic versioned SQLite schema migrations.

use chrono::Utc;
use rusqlite::{Connection, params};

use crate::error::Result;

/// A single idempotent, versioned SQL schema migration.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Ordered list of all schema migrations managed by `la-storage`.
pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "v1_initial_schema",
    sql: r#"
        CREATE TABLE workspaces (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            icon TEXT,
            description TEXT NOT NULL DEFAULT '',
            avatar_blob_hash TEXT,
            settings_json TEXT NOT NULL,
            custom_property_defs_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE docs (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            mode TEXT NOT NULL,
            icon TEXT,
            cover TEXT,
            paper_stock TEXT,
            full_width INTEGER,
            is_favorite INTEGER NOT NULL DEFAULT 0,
            is_template INTEGER NOT NULL DEFAULT 0,
            is_journal INTEGER NOT NULL DEFAULT 0,
            is_trashed INTEGER NOT NULL DEFAULT 0,
            trashed_at TEXT,
            journal_date TEXT,
            folder_id TEXT,
            tags_json TEXT NOT NULL DEFAULT '[]',
            custom_properties_json TEXT NOT NULL DEFAULT '{}',
            viewport_json TEXT NOT NULL DEFAULT '{"x":0.0,"y":0.0,"zoom":1.0}',
            revision INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX idx_docs_workspace ON docs(workspace_id);
        CREATE INDEX idx_docs_workspace_trashed ON docs(workspace_id, is_trashed);
        CREATE INDEX idx_docs_workspace_journal ON docs(workspace_id, journal_date);
        CREATE INDEX idx_docs_workspace_folder ON docs(workspace_id, folder_id);

        CREATE TABLE blocks (
            id TEXT PRIMARY KEY,
            doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
            parent_id TEXT,
            order_index INTEGER NOT NULL DEFAULT 0,
            kind_json TEXT NOT NULL,
            spans_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX idx_blocks_doc_parent ON blocks(doc_id, parent_id, order_index);

        CREATE TABLE canvas_elements (
            id TEXT PRIMARY KEY,
            doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
            z_index INTEGER NOT NULL DEFAULT 0,
            locked INTEGER NOT NULL DEFAULT 0,
            xywh_json TEXT NOT NULL,
            rotation REAL NOT NULL DEFAULT 0.0,
            opacity REAL NOT NULL DEFAULT 1.0,
            group_id TEXT,
            frame_id TEXT,
            kind_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX idx_canvas_elements_doc ON canvas_elements(doc_id, z_index);

        CREATE TABLE databases (
            id TEXT PRIMARY KEY,
            doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            data_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX idx_databases_doc ON databases(doc_id);
        CREATE INDEX idx_databases_workspace ON databases(workspace_id);

        CREATE TABLE collections (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            data_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX idx_collections_workspace ON collections(workspace_id);

        CREATE TABLE tags (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            color TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE INDEX idx_tags_workspace ON tags(workspace_id);

        CREATE TABLE folders (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            parent_id TEXT,
            order_index INTEGER NOT NULL DEFAULT 0,
            data_json TEXT NOT NULL
        );

        CREATE INDEX idx_folders_workspace ON folders(workspace_id, parent_id, order_index);

        CREATE TABLE favorites (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            order_index INTEGER NOT NULL DEFAULT 0,
            data_json TEXT NOT NULL
        );

        CREATE INDEX idx_favorites_workspace ON favorites(workspace_id, order_index);

        CREATE TABLE comments (
            id TEXT PRIMARY KEY,
            doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
            block_id TEXT,
            data_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            resolved INTEGER NOT NULL DEFAULT 0
        );

        CREATE INDEX idx_comments_doc ON comments(doc_id, created_at);

        CREATE TABLE op_logs (
            doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
            seq INTEGER NOT NULL,
            op_json TEXT NOT NULL,
            PRIMARY KEY (doc_id, seq)
        );

        CREATE TABLE snapshots (
            id TEXT PRIMARY KEY,
            doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            label TEXT,
            revision INTEGER NOT NULL,
            doc_json TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE INDEX idx_snapshots_doc ON snapshots(doc_id, created_at);

        CREATE TABLE blobs (
            hash TEXT NOT NULL,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            filename TEXT NOT NULL,
            mime TEXT NOT NULL,
            size_bytes INTEGER NOT NULL,
            created_at TEXT NOT NULL,
            PRIMARY KEY (workspace_id, hash)
        );

        CREATE INDEX idx_blobs_hash ON blobs(hash);
    "#,
},
Migration {
    version: 2,
    name: "v2_local_ai_and_feedback",
    sql: r#"
        CREATE TABLE ai_vectors (
            chunk_id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
            block_id TEXT,
            source_kind TEXT NOT NULL,
            text TEXT NOT NULL,
            vec_int8 BLOB NOT NULL,
            vec_scale REAL NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX idx_ai_vectors_workspace ON ai_vectors(workspace_id);
        CREATE INDEX idx_ai_vectors_doc ON ai_vectors(doc_id);

        CREATE TABLE ai_config (
            workspace_id TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
            config_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE ai_feedback (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            interaction_id TEXT NOT NULL,
            rating TEXT NOT NULL,
            reason_tag TEXT,
            note TEXT,
            prompt TEXT NOT NULL,
            output_summary TEXT NOT NULL,
            vec_int8 BLOB NOT NULL,
            vec_scale REAL NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE INDEX idx_ai_feedback_workspace ON ai_feedback(workspace_id, created_at DESC);
    "#,
}];

/// Highest schema version defined by [`MIGRATIONS`].
pub const LATEST_SCHEMA_VERSION: i64 = 2;

/// Apply all pending versioned migrations atomically.
pub fn run_migrations(conn: &mut Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )?;

    for migration in MIGRATIONS {
        let already_applied: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
            params![migration.version],
            |row| row.get(0),
        )?;

        if already_applied {
            continue;
        }

        let tx = conn.transaction()?;
        tx.execute_batch(migration.sql)?;
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
            params![migration.version, migration.name, now],
        )?;
        tx.commit()?;
    }

    Ok(())
}

/// Read the highest applied migration version (`0` if none).
pub fn current_schema_version(conn: &Connection) -> Result<i64> {
    let version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    Ok(version)
}
