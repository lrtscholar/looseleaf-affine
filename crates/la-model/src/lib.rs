//! Core domain types and unified RPC wire protocol for Looseleaf AFFiNE.
//!
//! All structs and enum variants serialize to `camelCase` JSON (with [`PaperStock`] using
//! `kebab-case` to match Looseleaf's CSS/TS stock identifiers) and form the single source of truth
//! shared by `la-crdt`, `la-storage`, `la-search`, `la-query`, `la-canvas`, `la-io`, `la-engine`,
//! `la-server`, `src-tauri`, and `apps/web`.

pub mod ai;
pub mod block;
pub mod canvas;
pub mod database;
pub mod doc;
pub mod organize;
pub mod rpc;
pub mod workspace;

pub use ai::{
    AgentActionHint, AgentChangeItem, AgentExecutionResult, AgentExecutionStatus, AiConfig,
    AiFeedbackEvent, AiProviderKind, AiStatus, DatabaseVerificationResult, DetectedProvider,
    FeedbackRating, FollowUpChip, HardwareProfile, HybridHit, LOCAL_EMBED_DIMS, MarginReviewResult,
    RagAnswer, RagCitation, ReindexStats, VerificationSeverity, VerificationWarning,
};
pub use block::{
    Block, BlockId, BlockKind, CodePreviewMode, EmbedDocStyle, RichTextSpan, TextAlign, TextMarks,
    WebEmbedProvider,
};
pub use canvas::{
    CanvasAlignment, ConnectorEndpoint, ConnectorMode, EdgelessElement, ElementId, ElementKind,
    FramePreset, MindmapLayout, MindmapNode, MindmapStyle, PenKind, PointStyle, ShapeStyle,
    ShapeType, StickyColor, Viewport, XYWH, ZOrderAction,
};
pub use database::{
    DatabaseId, DatabaseModel, DatabaseRowGroup, DbCellValue, DbColumn, DbColumnType, DbFilter,
    DbGroupBy, DbRow, DbSort, DbView, DbViewKind, NumberFormat, QueriedDatabaseView, SelectOption,
};
pub use doc::{
    BlobData, BlobMeta, CommentReply, CustomPropertyDef, CustomPropertyType, CustomPropertyValue,
    Doc, DocId, DocMeta, DocMode, DocSnapshot, DocSnapshotMeta, DocSummary, LocalComment,
};
pub use organize::{
    BacklinkItem, Collection, CollectionRule, DocGroup, EvaluatedCollection, FavoriteItem,
    FavoriteTarget, FilterMethod, FilterValue, FolderNode, GroupByParams, LinkEdgeKind, LinkGraph,
    LinkGraphEdge, LinkGraphNode, OrderByParams, RuleField, SearchHit, SearchQuery, SortDirection,
    Tag,
};
pub use rpc::{
    ErrorCode, ExportFormat, ExportedFile, ExportedWorkspaceZip, HealthInfo, ImportFormat,
    ImportedDocResult, ImportedWorkspaceResult, ModelError, RpcData, RpcRequest, RpcResponse,
    UndoRedoResult,
};
pub use workspace::{
    DefaultDocMode, Density, EdgelessBackground, FontFamily, PaperStock, ReducedMotion, Theme,
    Workspace, WorkspaceId, WorkspaceMeta, WorkspaceSettings,
};

/// Generate a new random UUID v4 identifier string.
#[must_use]
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
