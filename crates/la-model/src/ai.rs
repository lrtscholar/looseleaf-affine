//! Local AI, Hybrid GraphRAG, undoable Agent, verification, and feedback wire types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::block::BlockId;
use crate::doc::{DocId, LocalComment};
use crate::workspace::WorkspaceId;

/// Embedding dimensionality used by Looseleaf's built-in INT8 MRL vector index.
pub const LOCAL_EMBED_DIMS: usize = 256;

/// Configured local AI provider selection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiProviderKind {
    #[default]
    Auto,
    LocalBuiltin,
    OpenaiCompat,
}

fn default_temperature() -> f32 {
    0.2
}

fn default_max_rag_chunks() -> usize {
    8
}

fn default_true() -> bool {
    true
}

/// Per-workspace local AI configuration persisted in SQLite `ai_config`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    #[serde(default)]
    pub provider_kind: AiProviderKind,
    #[serde(default)]
    pub endpoint_url: String,
    #[serde(default)]
    pub model_name: String,
    #[serde(default)]
    pub embed_model_name: String,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default = "default_max_rag_chunks")]
    pub max_rag_chunks: usize,
    #[serde(default = "default_true")]
    pub enable_link_graph_boost: bool,
    #[serde(default = "default_true")]
    pub enable_feedback_memory: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider_kind: AiProviderKind::Auto,
            endpoint_url: String::new(),
            model_name: String::new(),
            embed_model_name: String::new(),
            temperature: default_temperature(),
            max_rag_chunks: default_max_rag_chunks(),
            enable_link_graph_boost: true,
            enable_feedback_memory: true,
        }
    }
}

/// Detected host hardware capabilities and commercial-safe Late-2026 model recommendations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareProfile {
    pub os: String,
    pub arch: String,
    pub cpu_cores: usize,
    pub total_ram_gb: f64,
    pub recommended_tier: String,
    pub recommended_llm: String,
    pub recommended_embedder: String,
    pub recommended_reranker: String,
}

/// Discovered local inference provider endpoint (Ollama, LM Studio, llama-server, or built-in).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedProvider {
    pub id: String,
    pub name: String,
    pub kind: AiProviderKind,
    pub endpoint_url: String,
    pub available: bool,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
}

/// Aggregate AI subsystem status returned to the client UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub hardware_profile: HardwareProfile,
    pub providers: Vec<DetectedProvider>,
    pub active_config: AiConfig,
    pub indexed_chunks: usize,
    pub indexed_vectors: usize,
    pub feedback_count: usize,
    pub mcp_command: String,
}

/// Summary returned after rebuilding workspace INT8 embeddings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReindexStats {
    pub docs_indexed: usize,
    pub chunks_indexed: usize,
    pub vectors_stored: usize,
    pub dims: usize,
}

/// Numbered source citation attached to a grounded RAG answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RagCitation {
    pub index: usize,
    pub doc_id: DocId,
    pub doc_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<BlockId>,
    pub snippet: String,
    pub score: f64,
    pub source_kind: String,
}

/// Single hybrid retrieval hit combining FTS5 BM25, 256-d INT8 vector cosine, and LinkGraph boost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HybridHit {
    pub chunk_id: String,
    pub doc_id: DocId,
    pub doc_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<BlockId>,
    pub source_kind: String,
    pub snippet: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fts_rank: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vec_score: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_boost: Option<f64>,
    pub rrf_score: f64,
    pub rerank_score: f64,
}

/// Grounded answer returned by `hybridRagQuery`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RagAnswer {
    pub interaction_id: String,
    pub answer_markdown: String,
    #[serde(default)]
    pub citations: Vec<RagCitation>,
    #[serde(default)]
    pub retrieval_hits: Vec<HybridHit>,
    pub provider_used: String,
    pub model_used: String,
    pub latency_ms: u64,
    pub grounded: bool,
}

/// Explicit or routed intent hint for the local workspace agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentActionHint {
    #[default]
    Auto,
    OutlineToMindmap,
    OutlineToSlides,
    StickiesToKanban,
    StickiesToFrames,
    NlToCollection,
    AutoTagAndLink,
    VerifyDatabase,
    MarginReview,
}

/// Execution status returned by `runAgentAction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentExecutionStatus {
    Executed,
    NeedsConfirmation,
}

/// Individual entity mutation performed by an undoable agent action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentChangeItem {
    pub kind: String,
    pub target_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_id: Option<DocId>,
    pub label: String,
    pub detail: String,
}

/// Suggested next-step prompt chip rendered after an agent run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpChip {
    pub label: String,
    pub prompt: String,
    pub action_hint: AgentActionHint,
}

/// Severity classification for deterministic database and margin-review warnings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VerificationSeverity {
    Info,
    Warning,
    Error,
}

/// Actionable diagnostic warning produced by database verification or margin review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationWarning {
    pub id: String,
    pub severity: VerificationSeverity,
    pub target_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_fix: Option<String>,
}

/// Outcome returned by `runAgentAction`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentExecutionResult {
    pub interaction_id: String,
    pub status: AgentExecutionStatus,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmation_reason: Option<String>,
    #[serde(default)]
    pub planned_actions: Vec<String>,
    #[serde(default)]
    pub changes: Vec<AgentChangeItem>,
    #[serde(default)]
    pub verification_warnings: Vec<VerificationWarning>,
    #[serde(default)]
    pub follow_up_chips: Vec<FollowUpChip>,
    #[serde(default)]
    pub undo_doc_ids: Vec<DocId>,
    pub provider_used: String,
    pub latency_ms: u64,
}

/// Result of running automated pencil-margin review on a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarginReviewResult {
    pub interaction_id: String,
    #[serde(default)]
    pub comments_created: Vec<LocalComment>,
    #[serde(default)]
    pub warnings: Vec<VerificationWarning>,
    pub summary: String,
}

/// Result of deterministic schema/bounds verification on a database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseVerificationResult {
    pub checked_rows: usize,
    #[serde(default)]
    pub warnings: Vec<VerificationWarning>,
    pub summary: String,
}

/// User feedback polarity for RAG and agent interactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FeedbackRating {
    Up,
    Down,
}

/// Persisted thumbs-up/down feedback record fueling local feedback memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiFeedbackEvent {
    pub id: String,
    pub workspace_id: WorkspaceId,
    pub interaction_id: String,
    pub rating: FeedbackRating,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub prompt: String,
    pub output_summary: String,
    pub created_at: DateTime<Utc>,
}
