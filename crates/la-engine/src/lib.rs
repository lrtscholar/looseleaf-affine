//! Unified local-first engine dispatching all 83 [`la_model::RpcRequest`] operations
//! across SQLite persistence, CRDT op logs, Undo/Redo, FTS5 search, smart queries,
//! Edgeless canvas geometry, and portable import/export.

pub mod error;
mod handlers;
pub mod seed;
mod state;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use la_model::{
    BlobData, BlobMeta, Block, BlockId, Collection, CollectionRule, DatabaseId, DatabaseModel, Doc,
    DocId, EdgelessElement, ElementId, ErrorCode, GroupByParams, HealthInfo, MindmapLayout,
    MindmapStyle, OrderByParams, RpcRequest, RpcResponse, WorkspaceId,
};
use la_storage::Storage;
use parking_lot::Mutex;

pub use error::{EngineError, EngineResult};
pub use handlers::canvas::MindmapMutation;
pub use la_ai;
pub use la_canvas;
pub use la_crdt;
pub use la_io;
pub use la_model;
pub use la_query;
pub use la_search;
pub use la_storage;

use state::EngineInner;

/// Crate identifier constant.
pub const CRATE_NAME: &str = "la-engine";

/// Thread-safe, cheaply cloneable local-first Looseleaf AFFiNE engine shared by
/// `la-server` (Axum HTTP) and `src-tauri` (Tauri v2 IPC).
#[derive(Debug, Clone)]
pub struct Engine {
    inner: Arc<Mutex<EngineInner>>,
}

impl Engine {
    /// Open (or create) a persistent local engine rooted at `data_dir`.
    ///
    /// Initializes SQLite WAL storage (`<data_dir>/looseleaf.db`), content-addressed SHA-256
    /// blobs (`<data_dir>/blobs/`), SQLite FTS5 search tables, and automatically seeds the
    /// `"My Looseleaf Studio"` starter workspace when zero workspaces exist.
    pub fn open(data_dir: impl AsRef<Path>) -> anyhow::Result<Self> {
        let storage = Storage::open(data_dir).context("failed to open la-storage")?;
        let mut inner = EngineInner::new(storage).context("failed to initialize la-search")?;
        if inner.storage.list_workspaces()?.is_empty() {
            seed::seed_starter_workspace(&mut inner)
                .context("failed to seed starter Looseleaf workspace")?;
        } else {
            inner
                .ensure_search_index_populated()
                .context("failed to verify FTS5 search index")?;
        }
        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
        })
    }

    /// Open a clean, unseeded in-memory engine ideal for isolated unit and integration tests.
    pub fn open_in_memory() -> anyhow::Result<Self> {
        let storage = Storage::open_in_memory().context("failed to open in-memory storage")?;
        let inner = EngineInner::new(storage).context("failed to initialize in-memory search")?;
        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
        })
    }

    /// Open an in-memory engine pre-populated with the `"My Looseleaf Studio"` starter workspace.
    pub fn open_in_memory_seeded() -> anyhow::Result<Self> {
        let storage = Storage::open_in_memory().context("failed to open in-memory storage")?;
        let mut inner = EngineInner::new(storage).context("failed to initialize in-memory search")?;
        seed::seed_starter_workspace(&mut inner)
            .context("failed to seed starter Looseleaf workspace")?;
        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
        })
    }

    /// Return local engine build and health metadata.
    #[must_use]
    pub fn health(&self) -> HealthInfo {
        handlers::workspace::health_info()
    }

    /// Dispatch any of the 83 [`RpcRequest`] operations synchronously.
    ///
    /// Never panics: domain, storage, validation, and unexpected failures are converted into
    /// structured [`RpcResponse::Error`] envelopes.
    #[must_use]
    pub fn dispatch(&self, req: RpcRequest) -> RpcResponse {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut guard = self.inner.lock();
            handlers::dispatch_inner(&mut guard, req)
        }));

        match result {
            Ok(Ok(data)) => RpcResponse::ok(data),
            Ok(Err(err)) => err.into_rpc_response(),
            Err(_) => RpcResponse::err(
                ErrorCode::InternalError,
                "unexpected internal panic while dispatching RPC request",
            ),
        }
    }

    /// Upload and SHA-256 deduplicate binary blob bytes inside `workspace_id`.
    pub fn upload_blob(
        &self,
        workspace_id: &str,
        filename: &str,
        mime: &str,
        bytes: &[u8],
    ) -> anyhow::Result<BlobMeta> {
        let guard = self.inner.lock();
        let _ws = guard.require_workspace(workspace_id)?;
        let clean_name = if filename.trim().is_empty() {
            "blob"
        } else {
            filename.trim()
        };
        let clean_mime = if mime.trim().is_empty() {
            "application/octet-stream"
        } else {
            mime.trim()
        };
        let meta = guard
            .storage
            .put_blob(workspace_id, clean_name, clean_mime, bytes)?;
        Ok(meta)
    }

    /// Fetch a binary blob's metadata and raw bytes by SHA-256 content `hash`.
    pub fn get_blob(&self, hash: &str) -> anyhow::Result<(BlobMeta, Vec<u8>)> {
        let guard = self.inner.lock();
        let meta = guard
            .storage
            .get_blob_meta_by_hash(hash)?
            .ok_or_else(|| EngineError::NotFound(format!("blob '{hash}' not found")))?;
        let bytes = guard
            .storage
            .get_blob_bytes(hash)?
            .ok_or_else(|| EngineError::NotFound(format!("blob bytes for '{hash}' not found")))?;
        Ok((meta, bytes))
    }

    /// Fetch a binary blob's metadata and raw bytes scoped to a specific `workspace_id`.
    pub fn get_blob_for_workspace(
        &self,
        workspace_id: &str,
        hash: &str,
    ) -> anyhow::Result<(BlobMeta, Vec<u8>)> {
        let guard = self.inner.lock();
        let found = guard
            .storage
            .get_blob(workspace_id, hash)?
            .ok_or_else(|| {
                EngineError::NotFound(format!(
                    "blob '{hash}' not found in workspace '{workspace_id}'"
                ))
            })?;
        Ok(found)
    }

    /// Fetch a base64-encoded [`BlobData`] payload scoped to `(workspace_id, hash)`.
    pub fn get_blob_data(&self, workspace_id: &str, hash: &str) -> anyhow::Result<BlobData> {
        let guard = self.inner.lock();
        let found = guard
            .storage
            .get_blob_data(workspace_id, hash)?
            .ok_or_else(|| {
                EngineError::NotFound(format!(
                    "blob '{hash}' not found in workspace '{workspace_id}'"
                ))
            })?;
        Ok(found)
    }

    // -------------------------------------------------------------------------
    // Extended Domain Helpers (Mindmap Mutations, Frame Slides, Conversions, Imports)
    // -------------------------------------------------------------------------

    /// Apply a structured mindmap tree mutation (add child/sibling, delete, reparent, toggle
    /// collapse, update text, or change layout/style) and auto-layout its bounds.
    pub fn mutate_mindmap(
        &self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
        element_id: &ElementId,
        mutation: MindmapMutation,
    ) -> EngineResult<(EdgelessElement, Option<String>)> {
        let mut guard = self.inner.lock();
        handlers::canvas::mutate_mindmap(&mut guard, workspace_id, doc_id, element_id, mutation)
    }

    /// Capture elements spatially inside `frame_id`, updating their `frame_id` references.
    pub fn capture_frame_elements(
        &self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
        frame_id: &ElementId,
    ) -> EngineResult<Vec<ElementId>> {
        let mut guard = self.inner.lock();
        handlers::canvas::capture_frame_elements(&mut guard, workspace_id, doc_id, frame_id)
    }

    /// List presentation frames in canonical slide order (`order`, then `y`, `x`, `id`).
    pub fn ordered_presentation_frames(
        &self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
    ) -> EngineResult<Vec<EdgelessElement>> {
        let guard = self.inner.lock();
        handlers::canvas::presentation_frames(&guard, workspace_id, doc_id)
    }

    /// Reorder presentation slides by assigning ascending `Frame.order` indices.
    pub fn reorder_presentation_frames(
        &self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
        ordered_frame_ids: &[ElementId],
    ) -> EngineResult<Vec<EdgelessElement>> {
        let mut guard = self.inner.lock();
        handlers::canvas::reorder_presentation_frames(
            &mut guard,
            workspace_id,
            doc_id,
            ordered_frame_ids,
        )
    }

    /// Convert selected Page blocks into an inline [`DatabaseModel`] via `la-query`.
    pub fn convert_blocks_to_database(
        &self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
        block_ids: &[BlockId],
        title: &str,
    ) -> EngineResult<(Doc, DatabaseModel)> {
        let mut guard = self.inner.lock();
        handlers::blocks::convert_blocks_to_database(
            &mut guard,
            workspace_id,
            doc_id,
            block_ids,
            title,
        )
    }

    /// Convert an inline [`DatabaseModel`] back into Page [`Block`]s via `la-query`.
    pub fn convert_database_to_blocks(
        &self,
        workspace_id: &WorkspaceId,
        database_id: &DatabaseId,
    ) -> EngineResult<(Doc, Vec<Block>)> {
        let mut guard = self.inner.lock();
        handlers::blocks::convert_database_to_blocks(&mut guard, workspace_id, database_id)
    }

    /// Import an indented Markdown / bullet outline directly onto a document's Edgeless canvas
    /// as an auto-laid-out Mindmap element.
    pub fn import_outline_mindmap(
        &self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
        outline_text: &str,
        origin: [f64; 2],
        layout: MindmapLayout,
        style: MindmapStyle,
    ) -> EngineResult<EdgelessElement> {
        let mut guard = self.inner.lock();
        handlers::io::import_outline_mindmap(
            &mut guard,
            workspace_id,
            doc_id,
            outline_text,
            origin,
            layout,
            style,
        )
    }

    /// Import an `.xmind` ZIP archive directly onto a document's Edgeless canvas as a Mindmap.
    pub fn import_xmind_mindmap(
        &self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
        xmind_zip_bytes: &[u8],
        origin: [f64; 2],
        layout: MindmapLayout,
        style: MindmapStyle,
    ) -> EngineResult<EdgelessElement> {
        let mut guard = self.inner.lock();
        handlers::io::import_xmind_mindmap(
            &mut guard,
            workspace_id,
            doc_id,
            xmind_zip_bytes,
            origin,
            layout,
            style,
        )
    }

    /// Save ad-hoc filter rules directly as a persistent smart [`Collection`].
    #[allow(clippy::too_many_arguments)]
    pub fn save_filters_as_collection(
        &self,
        workspace_id: &WorkspaceId,
        name: String,
        icon: Option<String>,
        rules: Vec<CollectionRule>,
        match_all: bool,
        group_by: Option<GroupByParams>,
        order_by: Option<OrderByParams>,
    ) -> EngineResult<Collection> {
        let mut guard = self.inner.lock();
        handlers::io::save_filters_as_collection(
            &mut guard,
            workspace_id,
            name,
            icon,
            rules,
            match_all,
            group_by,
            order_by,
        )
    }

    /// Query outgoing document links for `doc_id` from `la-search`.
    pub fn get_outgoing_links(
        &self,
        workspace_id: &WorkspaceId,
        doc_id: &DocId,
    ) -> EngineResult<Vec<la_search::OutgoingLinkItem>> {
        let guard = self.inner.lock();
        let _doc = guard.require_doc(workspace_id, doc_id)?;
        Ok(la_search::get_outgoing_links(
            guard.storage.conn(),
            workspace_id,
            doc_id,
        )?)
    }

    /// Run 3-signal Hybrid GraphRAG retrieval directly without LLM synthesis (used by `la-mcp`).
    pub fn hybrid_search_only(
        &self,
        workspace_id: &WorkspaceId,
        query: &str,
        scope_doc_id: Option<&str>,
        limit: usize,
    ) -> EngineResult<Vec<la_model::HybridHit>> {
        let guard = self.inner.lock();
        handlers::ai::hybrid_search_only(&guard, workspace_id, query, scope_doc_id, limit)
    }

    /// Inspect persisted CRDT op-log entries for a document (useful for sync & diagnostics).
    pub fn list_op_logs(&self, doc_id: &DocId) -> EngineResult<Vec<la_storage::OpLogEntry>> {
        let guard = self.inner.lock();
        Ok(guard.storage.list_op_logs(doc_id, None)?)
    }
}
