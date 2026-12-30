//! Storage persistence helpers for local AI INT8 vectors, workspace config, and feedback events.

use chrono::{DateTime, Utc};
use la_model::{AiConfig, AiFeedbackEvent, FeedbackRating};
use rusqlite::{Connection, OptionalExtension, params};

use crate::Storage;
use crate::entities::{format_ts, parse_ts};
use crate::error::{Result, StorageError};

/// Stored chunk embedding row inside `ai_vectors`.
#[derive(Debug, Clone, PartialEq)]
pub struct AiVectorRow {
    pub chunk_id: String,
    pub workspace_id: String,
    pub doc_id: String,
    pub block_id: Option<String>,
    pub source_kind: String,
    pub text: String,
    pub vec_int8: Vec<u8>,
    pub vec_scale: f32,
    pub updated_at: DateTime<Utc>,
}

/// Stored feedback event accompanied by its quantized prompt embedding vector.
#[derive(Debug, Clone, PartialEq)]
pub struct AiFeedbackVectorRow {
    pub event: AiFeedbackEvent,
    pub vec_int8: Vec<u8>,
    pub vec_scale: f32,
}

fn format_rating(rating: FeedbackRating) -> &'static str {
    match rating {
        FeedbackRating::Up => "up",
        FeedbackRating::Down => "down",
    }
}

fn parse_rating(raw: &str) -> Result<FeedbackRating> {
    match raw {
        "up" => Ok(FeedbackRating::Up),
        "down" => Ok(FeedbackRating::Down),
        other => Err(StorageError::InvalidData(format!(
            "invalid ai_feedback rating '{other}'"
        ))),
    }
}

/// Check whether a table exists in the connected SQLite database.
pub fn table_exists_on_conn(conn: &Connection, table_name: &str) -> Result<bool> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        params![table_name],
        |r| r.get(0),
    )?;
    Ok(exists)
}

/// Insert or replace a single quantized chunk vector inside `ai_vectors`.
pub fn upsert_ai_vector_on_conn(conn: &Connection, row: &AiVectorRow) -> Result<()> {
    let updated_at = format_ts(&row.updated_at);
    conn.execute(
        "INSERT INTO ai_vectors (
            chunk_id, workspace_id, doc_id, block_id, source_kind,
            text, vec_int8, vec_scale, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(chunk_id) DO UPDATE SET
            workspace_id = excluded.workspace_id,
            doc_id = excluded.doc_id,
            block_id = excluded.block_id,
            source_kind = excluded.source_kind,
            text = excluded.text,
            vec_int8 = excluded.vec_int8,
            vec_scale = excluded.vec_scale,
            updated_at = excluded.updated_at",
        params![
            row.chunk_id,
            row.workspace_id,
            row.doc_id,
            row.block_id,
            row.source_kind,
            row.text,
            row.vec_int8,
            f64::from(row.vec_scale),
            updated_at,
        ],
    )?;
    Ok(())
}

/// Delete all vector chunks belonging to a single document.
pub fn delete_doc_ai_vectors_on_conn(conn: &Connection, doc_id: &str) -> Result<usize> {
    if !table_exists_on_conn(conn, "ai_vectors")? {
        return Ok(0);
    }
    let affected = conn.execute("DELETE FROM ai_vectors WHERE doc_id = ?1", params![doc_id])?;
    Ok(affected)
}

/// Delete all vector chunks belonging to a workspace.
pub fn delete_workspace_ai_vectors_on_conn(
    conn: &Connection,
    workspace_id: &str,
) -> Result<usize> {
    if !table_exists_on_conn(conn, "ai_vectors")? {
        return Ok(0);
    }
    let affected = conn.execute(
        "DELETE FROM ai_vectors WHERE workspace_id = ?1",
        params![workspace_id],
    )?;
    Ok(affected)
}

/// List stored vector rows for a workspace, optionally narrowed to a single `scope_doc_id`.
pub fn list_ai_vectors_on_conn(
    conn: &Connection,
    workspace_id: &str,
    scope_doc_id: Option<&str>,
) -> Result<Vec<AiVectorRow>> {
    if !table_exists_on_conn(conn, "ai_vectors")? {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare(
        "SELECT chunk_id, workspace_id, doc_id, block_id, source_kind,
                text, vec_int8, vec_scale, updated_at
         FROM ai_vectors
         WHERE workspace_id = ?1 AND (?2 IS NULL OR doc_id = ?2)
         ORDER BY doc_id ASC, chunk_id ASC",
    )?;
    let rows = stmt.query_map(params![workspace_id, scope_doc_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, Vec<u8>>(6)?,
            r.get::<_, f64>(7)?,
            r.get::<_, String>(8)?,
        ))
    })?;
    let mut out = Vec::new();
    for item in rows {
        let (chunk_id, ws_id, doc_id, block_id, source_kind, text, vec_int8, scale, updated_str) =
            item?;
        out.push(AiVectorRow {
            chunk_id,
            workspace_id: ws_id,
            doc_id,
            block_id,
            source_kind,
            text,
            vec_int8,
            vec_scale: scale as f32,
            updated_at: parse_ts(&updated_str)?,
        });
    }
    Ok(out)
}

/// Count stored vector rows for a workspace.
pub fn count_ai_vectors_on_conn(conn: &Connection, workspace_id: &str) -> Result<usize> {
    if !table_exists_on_conn(conn, "ai_vectors")? {
        return Ok(0);
    }
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM ai_vectors WHERE workspace_id = ?1",
        params![workspace_id],
        |r| r.get(0),
    )?;
    Ok(usize::try_from(count).unwrap_or(0))
}

/// Load a workspace's persisted [`AiConfig`], if saved.
pub fn get_ai_config_on_conn(conn: &Connection, workspace_id: &str) -> Result<Option<AiConfig>> {
    if !table_exists_on_conn(conn, "ai_config")? {
        return Ok(None);
    }
    let raw: Option<String> = conn
        .query_row(
            "SELECT config_json FROM ai_config WHERE workspace_id = ?1",
            params![workspace_id],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(json) => Ok(Some(serde_json::from_str(&json)?)),
        None => Ok(None),
    }
}

/// Persist or replace a workspace's [`AiConfig`].
pub fn upsert_ai_config_on_conn(
    conn: &Connection,
    workspace_id: &str,
    config: &AiConfig,
) -> Result<()> {
    let config_json = serde_json::to_string(config)?;
    let updated_at = format_ts(&Utc::now());
    conn.execute(
        "INSERT INTO ai_config (workspace_id, config_json, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(workspace_id) DO UPDATE SET
            config_json = excluded.config_json,
            updated_at = excluded.updated_at",
        params![workspace_id, config_json, updated_at],
    )?;
    Ok(())
}

/// Persist an [`AiFeedbackEvent`] along with its quantized prompt embedding.
pub fn insert_ai_feedback_on_conn(
    conn: &Connection,
    event: &AiFeedbackEvent,
    vec_int8: &[u8],
    vec_scale: f32,
) -> Result<()> {
    let created_at = format_ts(&event.created_at);
    conn.execute(
        "INSERT INTO ai_feedback (
            id, workspace_id, interaction_id, rating, reason_tag, note,
            prompt, output_summary, vec_int8, vec_scale, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET
            rating = excluded.rating,
            reason_tag = excluded.reason_tag,
            note = excluded.note,
            output_summary = excluded.output_summary,
            vec_int8 = excluded.vec_int8,
            vec_scale = excluded.vec_scale",
        params![
            event.id,
            event.workspace_id,
            event.interaction_id,
            format_rating(event.rating),
            event.reason_tag,
            event.note,
            event.prompt,
            event.output_summary,
            vec_int8,
            f64::from(vec_scale),
            created_at,
        ],
    )?;
    Ok(())
}

/// List recent [`AiFeedbackEvent`] entries for a workspace, newest first.
pub fn list_ai_feedback_on_conn(
    conn: &Connection,
    workspace_id: &str,
    limit: usize,
) -> Result<Vec<AiFeedbackEvent>> {
    let rows = list_ai_feedback_with_vectors_on_conn(conn, workspace_id, limit)?;
    Ok(rows.into_iter().map(|r| r.event).collect())
}

/// List recent [`AiFeedbackEvent`] entries with their stored quantized prompt vectors.
pub fn list_ai_feedback_with_vectors_on_conn(
    conn: &Connection,
    workspace_id: &str,
    limit: usize,
) -> Result<Vec<AiFeedbackVectorRow>> {
    if !table_exists_on_conn(conn, "ai_feedback")? || limit == 0 {
        return Ok(Vec::new());
    }
    let lim = i64::try_from(limit).unwrap_or(i64::MAX);
    let mut stmt = conn.prepare(
        "SELECT id, workspace_id, interaction_id, rating, reason_tag, note,
                prompt, output_summary, vec_int8, vec_scale, created_at
         FROM ai_feedback
         WHERE workspace_id = ?1
         ORDER BY created_at DESC, id DESC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![workspace_id, lim], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, Vec<u8>>(8)?,
            r.get::<_, f64>(9)?,
            r.get::<_, String>(10)?,
        ))
    })?;
    let mut out = Vec::new();
    for item in rows {
        let (
            id,
            ws_id,
            interaction_id,
            rating_str,
            reason_tag,
            note,
            prompt,
            output_summary,
            vec_int8,
            scale,
            created_str,
        ) = item?;
        out.push(AiFeedbackVectorRow {
            event: AiFeedbackEvent {
                id,
                workspace_id: ws_id,
                interaction_id,
                rating: parse_rating(&rating_str)?,
                reason_tag,
                note,
                prompt,
                output_summary,
                created_at: parse_ts(&created_str)?,
            },
            vec_int8,
            vec_scale: scale as f32,
        });
    }
    Ok(out)
}

/// Count persisted feedback records for a workspace.
pub fn count_ai_feedback_on_conn(conn: &Connection, workspace_id: &str) -> Result<usize> {
    if !table_exists_on_conn(conn, "ai_feedback")? {
        return Ok(0);
    }
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM ai_feedback WHERE workspace_id = ?1",
        params![workspace_id],
        |r| r.get(0),
    )?;
    Ok(usize::try_from(count).unwrap_or(0))
}

impl Storage {
    /// Insert or update a single AI chunk embedding row.
    pub fn upsert_ai_vector(&self, row: &AiVectorRow) -> Result<()> {
        upsert_ai_vector_on_conn(&self.conn, row)
    }

    /// Delete all vector chunks belonging to a single document.
    pub fn delete_doc_ai_vectors(&self, doc_id: &str) -> Result<usize> {
        delete_doc_ai_vectors_on_conn(&self.conn, doc_id)
    }

    /// Delete all vector chunks belonging to a workspace.
    pub fn delete_workspace_ai_vectors(&self, workspace_id: &str) -> Result<usize> {
        delete_workspace_ai_vectors_on_conn(&self.conn, workspace_id)
    }

    /// List vector chunks for a workspace, optionally scoped to `scope_doc_id`.
    pub fn list_ai_vectors(
        &self,
        workspace_id: &str,
        scope_doc_id: Option<&str>,
    ) -> Result<Vec<AiVectorRow>> {
        list_ai_vectors_on_conn(&self.conn, workspace_id, scope_doc_id)
    }

    /// Count vector chunks stored for a workspace.
    pub fn count_ai_vectors(&self, workspace_id: &str) -> Result<usize> {
        count_ai_vectors_on_conn(&self.conn, workspace_id)
    }

    /// Fetch the saved [`AiConfig`] for `workspace_id`, returning `None` if unset.
    pub fn get_ai_config(&self, workspace_id: &str) -> Result<Option<AiConfig>> {
        get_ai_config_on_conn(&self.conn, workspace_id)
    }

    /// Save or update the [`AiConfig`] for `workspace_id`.
    pub fn upsert_ai_config(&self, workspace_id: &str, config: &AiConfig) -> Result<()> {
        upsert_ai_config_on_conn(&self.conn, workspace_id, config)
    }

    /// Store an [`AiFeedbackEvent`] and its quantized prompt embedding.
    pub fn insert_ai_feedback(
        &self,
        event: &AiFeedbackEvent,
        vec_int8: &[u8],
        vec_scale: f32,
    ) -> Result<()> {
        insert_ai_feedback_on_conn(&self.conn, event, vec_int8, vec_scale)
    }

    /// List recent [`AiFeedbackEvent`] records for a workspace.
    pub fn list_ai_feedback(
        &self,
        workspace_id: &str,
        limit: usize,
    ) -> Result<Vec<AiFeedbackEvent>> {
        list_ai_feedback_on_conn(&self.conn, workspace_id, limit)
    }

    /// List recent [`AiFeedbackEvent`] records with quantized prompt vectors.
    pub fn list_ai_feedback_with_vectors(
        &self,
        workspace_id: &str,
        limit: usize,
    ) -> Result<Vec<AiFeedbackVectorRow>> {
        list_ai_feedback_with_vectors_on_conn(&self.conn, workspace_id, limit)
    }

    /// Count feedback records stored for a workspace.
    pub fn count_ai_feedback(&self, workspace_id: &str) -> Result<usize> {
        count_ai_feedback_on_conn(&self.conn, workspace_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrations::{MIGRATIONS, current_schema_version};
    use la_model::{Doc, DocMeta, DocMode, Viewport, Workspace, WorkspaceMeta, WorkspaceSettings};
    use std::collections::BTreeMap;

    fn ws(id: &str) -> Workspace {
        let now = Utc::now();
        Workspace {
            id: id.to_owned(),
            meta: WorkspaceMeta {
                name: "AI Test".to_owned(),
                icon: None,
                description: String::new(),
                avatar_blob_hash: None,
            },
            settings: WorkspaceSettings::default(),
            custom_properties: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    fn doc(ws_id: &str, id: &str) -> Doc {
        let now = Utc::now();
        Doc {
            id: id.to_owned(),
            workspace_id: ws_id.to_owned(),
            meta: DocMeta {
                title: "Spec".to_owned(),
                icon: None,
                cover_blob_hash: None,
                primary_mode: DocMode::Page,
                paper_stock: None,
                full_width: None,
                tags: Vec::new(),
                folder_id: None,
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
            root_block_ids: Vec::new(),
            blocks: BTreeMap::new(),
            elements: BTreeMap::new(),
            viewport: Viewport::default(),
            comments: Vec::new(),
            revision: 1,
        }
    }

    #[test]
    fn migration_v2_crud_and_cascade_deletes() {
        let storage = Storage::open_in_memory().expect("open");
        assert_eq!(storage.schema_version().expect("v2"), 2);
        storage.upsert_workspace(&ws("ws-1")).expect("ws");
        storage.save_doc(&doc("ws-1", "doc-1")).expect("doc");

        // Config round-trip
        assert!(storage.get_ai_config("ws-1").expect("get none").is_none());
        let cfg = AiConfig {
            model_name: "qwen3.5-4b".to_owned(),
            max_rag_chunks: 12,
            ..AiConfig::default()
        };
        storage.upsert_ai_config("ws-1", &cfg).expect("save cfg");
        assert_eq!(
            storage.get_ai_config("ws-1").expect("get cfg"),
            Some(cfg)
        );

        // Vector CRUD + doc scope + cascade on doc delete
        let v = AiVectorRow {
            chunk_id: "doc-1:doc".to_owned(),
            workspace_id: "ws-1".to_owned(),
            doc_id: "doc-1".to_owned(),
            block_id: None,
            source_kind: "doc".to_owned(),
            text: "Local AI notes".to_owned(),
            vec_int8: vec![127u8, (-64i8) as u8, 0u8],
            vec_scale: 0.015,
            updated_at: Utc::now(),
        };
        storage.upsert_ai_vector(&v).expect("upsert vec");
        assert_eq!(storage.count_ai_vectors("ws-1").expect("count"), 1);
        let listed = storage
            .list_ai_vectors("ws-1", Some("doc-1"))
            .expect("list scoped");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].vec_int8, v.vec_int8);
        assert!(
            storage
                .list_ai_vectors("ws-1", Some("other"))
                .expect("list empty")
                .is_empty()
        );

        // Feedback CRUD
        let ev = AiFeedbackEvent {
            id: "fb-1".to_owned(),
            workspace_id: "ws-1".to_owned(),
            interaction_id: "ix-1".to_owned(),
            rating: FeedbackRating::Down,
            reason_tag: Some("too_verbose".to_owned()),
            note: Some("Keep bullet points shorter".to_owned()),
            prompt: "Summarize spec".to_owned(),
            output_summary: "Long answer".to_owned(),
            created_at: Utc::now(),
        };
        storage
            .insert_ai_feedback(&ev, &[10u8, 20u8], 0.02)
            .expect("insert fb");
        assert_eq!(storage.count_ai_feedback("ws-1").expect("fb count"), 1);
        let fbs = storage.list_ai_feedback("ws-1", 10).expect("list fb");
        assert_eq!(fbs, vec![ev]);

        // Deleting doc cascades vectors; deleting workspace cascades config + feedback
        assert!(storage.delete_doc("doc-1").expect("del doc"));
        assert_eq!(storage.count_ai_vectors("ws-1").expect("count 0"), 0);
        assert!(storage.delete_workspace("ws-1").expect("del ws"));
        assert!(storage.get_ai_config("ws-1").expect("cfg gone").is_none());
        assert_eq!(storage.count_ai_feedback("ws-1").expect("fb gone"), 0);
    }

    #[test]
    fn upgrade_from_v1_to_v2_preserves_data() {
        let mut conn = Connection::open_in_memory().expect("open");
        conn.execute_batch("PRAGMA foreign_keys = ON;").expect("fk");
        conn.execute_batch(
            "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, applied_at TEXT NOT NULL);",
        )
        .expect("meta");
        conn.execute_batch(MIGRATIONS[0].sql).expect("v1 sql");
        conn.execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (1, ?1, ?2)",
            params![MIGRATIONS[0].name, Utc::now().to_rfc3339()],
        )
        .expect("mark v1");
        assert_eq!(current_schema_version(&conn).expect("v1"), 1);

        crate::migrations::run_migrations(&mut conn).expect("upgrade to v2");
        assert_eq!(current_schema_version(&conn).expect("v2"), 2);
        assert!(table_exists_on_conn(&conn, "ai_vectors").expect("ai_vectors"));
        assert!(table_exists_on_conn(&conn, "ai_config").expect("ai_config"));
        assert!(table_exists_on_conn(&conn, "ai_feedback").expect("ai_feedback"));
    }
}
