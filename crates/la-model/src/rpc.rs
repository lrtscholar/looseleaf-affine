//! Unified JSON RPC wire protocol shared by `la-engine`, `la-server`, `src-tauri`, and `apps/web`.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ai::{
    AgentActionHint, AgentExecutionResult, AiConfig, AiFeedbackEvent, AiStatus,
    DatabaseVerificationResult, DetectedProvider, FeedbackRating, MarginReviewResult, RagAnswer,
    ReindexStats,
};
use crate::block::{Block, BlockId, BlockKind, RichTextSpan};
use crate::canvas::{CanvasAlignment, EdgelessElement, ElementId, Viewport, ZOrderAction};
use crate::database::{
    DatabaseId, DatabaseModel, DbCellValue, DbColumn, DbView, QueriedDatabaseView,
};
use crate::doc::{
    BlobMeta, CustomPropertyDef, Doc, DocId, DocMeta, DocMode, DocSnapshot, DocSnapshotMeta,
    DocSummary, LocalComment,
};
use crate::organize::{
    BacklinkItem, Collection, EvaluatedCollection, FavoriteItem, FolderNode, LinkGraph, SearchHit,
    SearchQuery, Tag,
};
use crate::workspace::{Workspace, WorkspaceId, WorkspaceMeta, WorkspaceSettings};

/// Supported document export formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Markdown,
    Html,
    Json,
    Svg,
}

/// Supported document import formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportFormat {
    Markdown,
    Html,
    Json,
}

/// Exported document payload returned to the client for download or clipboard copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedFile {
    pub filename: String,
    pub mime: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_utf8: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_base64: Option<String>,
}

/// Result of importing an external Markdown, HTML, or JSON file as a new document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedDocResult {
    pub doc: Doc,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// Exported `.la-archive.zip` workspace backup payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedWorkspaceZip {
    pub filename: String,
    pub size_bytes: u64,
    pub archive_base64: String,
}

/// Summary returned after restoring or importing a workspace ZIP archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedWorkspaceResult {
    pub workspace: Workspace,
    pub doc_count: usize,
    pub database_count: usize,
    pub blob_count: usize,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// Updated document and undo/redo stack availability returned by `Undo` / `Redo`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoRedoResult {
    pub doc: Doc,
    pub applied: bool,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Local engine liveness and build metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthInfo {
    pub version: String,
    pub engine: String,
    pub local_only: bool,
}

/// Machine-readable RPC error classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    InvalidRequest,
    NotFound,
    Conflict,
    ValidationFailed,
    StorageError,
    IoError,
    InternalError,
}

/// Structured model error convertible into [`RpcResponse::Error`].
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Every operation accepted by `la-engine`, `POST /api/rpc`, and Tauri `invoke("la_rpc", { request })`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "op",
    content = "params",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RpcRequest {
    // -------------------------------------------------------------------------
    // System
    // -------------------------------------------------------------------------
    Ping,

    // -------------------------------------------------------------------------
    // Workspaces & Settings
    // -------------------------------------------------------------------------
    ListWorkspaces,
    CreateWorkspace {
        name: String,
        #[serde(default)]
        icon: Option<String>,
        #[serde(default)]
        description: Option<String>,
    },
    GetWorkspace {
        workspace_id: WorkspaceId,
    },
    UpdateWorkspaceMeta {
        workspace_id: WorkspaceId,
        meta: Box<WorkspaceMeta>,
    },
    UpdateWorkspaceSettings {
        workspace_id: WorkspaceId,
        settings: Box<WorkspaceSettings>,
    },
    DeleteWorkspace {
        workspace_id: WorkspaceId,
    },
    UpsertCustomPropertyDef {
        workspace_id: WorkspaceId,
        def: CustomPropertyDef,
    },
    DeleteCustomPropertyDef {
        workspace_id: WorkspaceId,
        property_id: String,
    },

    // -------------------------------------------------------------------------
    // Docs, Journals & Templates
    // -------------------------------------------------------------------------
    ListDocs {
        workspace_id: WorkspaceId,
        #[serde(default)]
        include_trashed: bool,
        #[serde(default)]
        folder_id: Option<String>,
        #[serde(default)]
        tag_id: Option<String>,
        #[serde(default)]
        templates_only: bool,
        #[serde(default)]
        journals_only: bool,
    },
    CreateDoc {
        workspace_id: WorkspaceId,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        mode: Option<DocMode>,
        #[serde(default)]
        folder_id: Option<String>,
        #[serde(default)]
        template_id: Option<DocId>,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default)]
        is_template: bool,
    },
    GetDoc {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    UpdateDocMeta {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        meta: Box<DocMeta>,
    },
    DuplicateDoc {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    TrashDoc {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    RestoreDoc {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    DeleteDocPermanently {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    EmptyTrash {
        workspace_id: WorkspaceId,
    },
    GetOrCreateJournal {
        workspace_id: WorkspaceId,
        /// ISO date string `YYYY-MM-DD`.
        date: String,
    },
    ListJournalsByMonth {
        workspace_id: WorkspaceId,
        year: i32,
        /// 1..=12.
        month: u32,
    },
    SaveDocAsTemplate {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        #[serde(default)]
        title: Option<String>,
    },

    // -------------------------------------------------------------------------
    // Page Blocks
    // -------------------------------------------------------------------------
    InsertBlock {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        #[serde(default)]
        parent_id: Option<BlockId>,
        #[serde(default)]
        after_block_id: Option<BlockId>,
        kind: Box<BlockKind>,
        #[serde(default)]
        content: Vec<RichTextSpan>,
    },
    UpdateBlock {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        block_id: BlockId,
        #[serde(default)]
        kind: Option<Box<BlockKind>>,
        #[serde(default)]
        content: Option<Vec<RichTextSpan>>,
    },
    MoveBlock {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        block_id: BlockId,
        #[serde(default)]
        new_parent_id: Option<BlockId>,
        index: usize,
    },
    DeleteBlock {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        block_id: BlockId,
    },
    ReplaceDocBlocks {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        root_block_ids: Vec<BlockId>,
        blocks: BTreeMap<BlockId, Block>,
    },

    // -------------------------------------------------------------------------
    // Edgeless Canvas
    // -------------------------------------------------------------------------
    UpsertElement {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        element: Box<EdgelessElement>,
    },
    BatchUpsertElements {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        elements: Vec<EdgelessElement>,
    },
    DeleteElements {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        element_ids: Vec<ElementId>,
    },
    UpdateViewport {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        viewport: Viewport,
    },
    AlignElements {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        element_ids: Vec<ElementId>,
        alignment: CanvasAlignment,
    },
    ReorderElements {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        element_ids: Vec<ElementId>,
        action: ZOrderAction,
    },
    GroupElements {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        element_ids: Vec<ElementId>,
        #[serde(default)]
        title: Option<String>,
    },
    UngroupElement {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        group_id: ElementId,
    },
    AutoLayoutMindmap {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        element_id: ElementId,
    },
    RouteConnector {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        element_id: ElementId,
    },
    ExportCanvasSvg {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        #[serde(default)]
        frame_id: Option<ElementId>,
    },

    // -------------------------------------------------------------------------
    // Undo / Redo & Doc History Snapshots
    // -------------------------------------------------------------------------
    Undo {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    Redo {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    CreateSnapshot {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        #[serde(default)]
        label: Option<String>,
    },
    ListSnapshots {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    GetSnapshot {
        workspace_id: WorkspaceId,
        snapshot_id: String,
    },
    RestoreSnapshot {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        snapshot_id: String,
    },

    // -------------------------------------------------------------------------
    // Local Comments
    // -------------------------------------------------------------------------
    AddComment {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        #[serde(default)]
        block_id: Option<BlockId>,
        #[serde(default)]
        anchor_quote: Option<String>,
        author: String,
        body: String,
    },
    ReplyComment {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        comment_id: String,
        author: String,
        body: String,
    },
    ResolveComment {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        comment_id: String,
        resolved: bool,
    },
    DeleteComment {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        comment_id: String,
    },

    // -------------------------------------------------------------------------
    // Databases
    // -------------------------------------------------------------------------
    CreateDatabase {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        title: String,
    },
    GetDatabase {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
    },
    UpdateDatabase {
        workspace_id: WorkspaceId,
        database: Box<DatabaseModel>,
    },
    DeleteDatabase {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
    },
    AddDatabaseColumn {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        column: DbColumn,
    },
    UpdateDatabaseColumn {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        column: DbColumn,
    },
    DeleteDatabaseColumn {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        column_id: String,
    },
    AddDatabaseRow {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        #[serde(default)]
        cells: HashMap<String, DbCellValue>,
        #[serde(default)]
        create_doc: bool,
    },
    UpdateDatabaseCell {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        row_id: String,
        column_id: String,
        value: DbCellValue,
    },
    ReorderDatabaseRow {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        row_id: String,
        new_order: i64,
    },
    DeleteDatabaseRow {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        row_id: String,
    },
    UpsertDatabaseView {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        view: Box<DbView>,
    },
    DeleteDatabaseView {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        view_id: String,
    },
    QueryDatabaseView {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
        view_id: String,
    },

    // -------------------------------------------------------------------------
    // Organization: Collections, Tags, Folders, Favorites
    // -------------------------------------------------------------------------
    ListCollections {
        workspace_id: WorkspaceId,
    },
    UpsertCollection {
        workspace_id: WorkspaceId,
        collection: Box<Collection>,
    },
    DeleteCollection {
        workspace_id: WorkspaceId,
        collection_id: String,
    },
    EvaluateCollection {
        workspace_id: WorkspaceId,
        collection_id: String,
    },
    ListTags {
        workspace_id: WorkspaceId,
    },
    UpsertTag {
        workspace_id: WorkspaceId,
        tag: Tag,
    },
    DeleteTag {
        workspace_id: WorkspaceId,
        tag_id: String,
    },
    ListFolders {
        workspace_id: WorkspaceId,
    },
    UpsertFolder {
        workspace_id: WorkspaceId,
        folder: FolderNode,
    },
    DeleteFolder {
        workspace_id: WorkspaceId,
        folder_id: String,
    },
    ListFavorites {
        workspace_id: WorkspaceId,
    },
    UpsertFavorite {
        workspace_id: WorkspaceId,
        item: FavoriteItem,
    },
    DeleteFavorite {
        workspace_id: WorkspaceId,
        favorite_id: String,
    },

    // -------------------------------------------------------------------------
    // Search & Knowledge Graph
    // -------------------------------------------------------------------------
    Search {
        workspace_id: WorkspaceId,
        query: SearchQuery,
    },
    GetBacklinks {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    GetLinkGraph {
        workspace_id: WorkspaceId,
    },

    // -------------------------------------------------------------------------
    // Blobs & Import / Export
    // -------------------------------------------------------------------------
    ListBlobs {
        workspace_id: WorkspaceId,
    },
    DeleteBlob {
        workspace_id: WorkspaceId,
        hash: String,
    },
    ExportDoc {
        workspace_id: WorkspaceId,
        doc_id: DocId,
        format: ExportFormat,
    },
    ImportDoc {
        workspace_id: WorkspaceId,
        format: ImportFormat,
        filename: String,
        content: String,
        #[serde(default)]
        folder_id: Option<String>,
    },
    ExportWorkspaceZip {
        workspace_id: WorkspaceId,
    },
    ImportWorkspaceZip {
        archive_base64: String,
        #[serde(default)]
        workspace_name: Option<String>,
    },

    // -------------------------------------------------------------------------
    // Local AI, Hybrid GraphRAG, Agent, Verification & Feedback
    // -------------------------------------------------------------------------
    GetAiStatus {
        workspace_id: WorkspaceId,
    },
    UpdateAiConfig {
        workspace_id: WorkspaceId,
        config: Box<AiConfig>,
    },
    DiscoverLocalProviders {},
    ReindexEmbeddings {
        workspace_id: WorkspaceId,
    },
    HybridRagQuery {
        workspace_id: WorkspaceId,
        query: String,
        #[serde(default)]
        scope_doc_id: Option<DocId>,
        #[serde(default)]
        limit: Option<usize>,
    },
    RunAgentAction {
        workspace_id: WorkspaceId,
        #[serde(default)]
        doc_id: Option<DocId>,
        prompt: String,
        #[serde(default)]
        action_hint: Option<AgentActionHint>,
        #[serde(default)]
        confirmed: Option<bool>,
    },
    RunMarginReview {
        workspace_id: WorkspaceId,
        doc_id: DocId,
    },
    VerifyDatabase {
        workspace_id: WorkspaceId,
        database_id: DatabaseId,
    },
    SubmitAiFeedback {
        workspace_id: WorkspaceId,
        interaction_id: String,
        rating: FeedbackRating,
        #[serde(default)]
        reason_tag: Option<String>,
        #[serde(default)]
        note: Option<String>,
        prompt: String,
        output_summary: String,
    },
    ListAiFeedback {
        workspace_id: WorkspaceId,
        #[serde(default)]
        limit: Option<usize>,
    },
}

/// Discriminated success payload inside [`RpcResponse::Ok`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RpcData {
    Ack,
    Health(HealthInfo),
    Workspace(Box<Workspace>),
    Workspaces(Vec<Workspace>),
    Doc(Box<Doc>),
    Docs(Vec<DocSummary>),
    Block(Box<Block>),
    Element(Box<EdgelessElement>),
    Elements(Vec<EdgelessElement>),
    Viewport(Viewport),
    UndoRedo(Box<UndoRedoResult>),
    SnapshotMeta(DocSnapshotMeta),
    SnapshotMetas(Vec<DocSnapshotMeta>),
    Snapshot(Box<DocSnapshot>),
    Comment(LocalComment),
    Database(Box<DatabaseModel>),
    QueriedDatabaseView(QueriedDatabaseView),
    Collection(Box<Collection>),
    Collections(Vec<Collection>),
    EvaluatedCollection(EvaluatedCollection),
    Tag(Tag),
    Tags(Vec<Tag>),
    Folder(FolderNode),
    Folders(Vec<FolderNode>),
    Favorite(FavoriteItem),
    Favorites(Vec<FavoriteItem>),
    SearchHits(Vec<SearchHit>),
    Backlinks(Vec<BacklinkItem>),
    LinkGraph(LinkGraph),
    Blobs(Vec<BlobMeta>),
    ExportedFile(ExportedFile),
    ImportedDoc(Box<ImportedDocResult>),
    ExportedWorkspaceZip(ExportedWorkspaceZip),
    ImportedWorkspace(Box<ImportedWorkspaceResult>),
    Count(usize),
    AiStatus(Box<AiStatus>),
    AiConfig(Box<AiConfig>),
    DetectedProviders(Vec<DetectedProvider>),
    ReindexStats(ReindexStats),
    RagAnswer(Box<RagAnswer>),
    AgentExecutionResult(Box<AgentExecutionResult>),
    MarginReviewResult(Box<MarginReviewResult>),
    DatabaseVerificationResult(DatabaseVerificationResult),
    AiFeedbackEvent(AiFeedbackEvent),
    AiFeedbackList(Vec<AiFeedbackEvent>),
}

/// Standard JSON envelope returned by `la-engine`, `POST /api/rpc`, and Tauri `la_rpc`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RpcResponse {
    Ok {
        data: RpcData,
    },
    Error {
        code: ErrorCode,
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        details: Option<serde_json::Value>,
    },
}

impl RpcResponse {
    /// Construct a successful RPC response.
    #[must_use]
    pub const fn ok(data: RpcData) -> Self {
        Self::Ok { data }
    }

    /// Construct a typed error RPC response.
    #[must_use]
    pub fn err(code: ErrorCode, message: impl Into<String>) -> Self {
        Self::Error {
            code,
            message: message.into(),
            details: None,
        }
    }

    /// Construct a typed error RPC response with structured JSON details.
    #[must_use]
    pub fn err_with_details(
        code: ErrorCode,
        message: impl Into<String>,
        details: serde_json::Value,
    ) -> Self {
        Self::Error {
            code,
            message: message.into(),
            details: Some(details),
        }
    }
}

impl From<ModelError> for RpcResponse {
    fn from(value: ModelError) -> Self {
        match value {
            ModelError::NotFound(msg) => Self::err(ErrorCode::NotFound, msg),
            ModelError::Validation(msg) => Self::err(ErrorCode::ValidationFailed, msg),
            ModelError::Conflict(msg) => Self::err(ErrorCode::Conflict, msg),
            ModelError::Serialization(err) => Self::err(ErrorCode::InvalidRequest, err.to_string()),
        }
    }
}
