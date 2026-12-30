//! Pure-Rust local AI orchestration for Looseleaf AFFiNE.
//!
//! Zero native C/C++ ML dependencies, zero OpenSSL, zero external vector extensions —
//! compiles cleanly on Linux, macOS, Windows, and Android NDK (`aarch64`/`x86_64`).
//!
//! Modules:
//! - [`hardware`]: OS/arch/CPU/RAM detection and Apache 2.0 / MIT Late-2026 model recommendations.
//! - [`providers`]: Pure-Rust `tokio::net::TcpStream` HTTP/1.1 client and 400ms localhost discovery.
//! - [`rag`]: Grounded NotebookLM-style answer synthesizer with numbered `[1]`, `[2]` citations.
//! - [`agent`]: 3-tier intent router, destructive confirmation gate, verification, and margin review.

pub mod agent;
pub mod hardware;
pub mod providers;
pub mod rag;

pub use agent::{
    SlideDraft, StickyBucket, analyze_doc_for_margin_review, build_follow_up_chips,
    build_outline_from_doc_or_prompt, build_slides_from_doc_or_prompt, check_destructive_gate,
    classify_intent, cluster_stickies_for_frames, cluster_stickies_for_kanban,
    extract_collection_spec_from_nl, extract_feedback_hints, suggest_tags_and_links,
    verify_database_model,
};
pub use hardware::{detect_hardware_profile, recommend_models_for_ram};
pub use providers::{
    BUILTIN_MODEL_NAME, BUILTIN_PROVIDER_ID, LLAMA_SERVER_ENDPOINT, LM_STUDIO_ENDPOINT,
    OLLAMA_ENDPOINT, PROBE_TIMEOUT_MS, builtin_provider, chat_completion_openai_compat,
    discover_local_providers, discover_local_providers_sync, embed_openai_compat,
    resolve_active_provider, run_async,
};
pub use rag::{RagSynthesisOutput, synthesize_rag_answer, synthesize_rag_answer_sync};

use thiserror::Error;

/// Crate identifier constant.
pub const CRATE_NAME: &str = "la-ai";

/// Structured error returned by `la-ai` network probes or local model calls.
#[derive(Debug, Error)]
pub enum AiError {
    #[error("unsupported endpoint URL '{0}': only http:// endpoints are supported without TLS")]
    UnsupportedScheme(String),
    #[error("invalid endpoint URL '{0}': {1}")]
    InvalidUrl(String, String),
    #[error("connection or request timed out after {0}ms")]
    Timeout(u64),
    #[error("HTTP error {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid provider response: {0}")]
    InvalidResponse(String),
}

/// Convenience result alias for `la-ai`.
pub type AiResult<T> = Result<T, AiError>;
