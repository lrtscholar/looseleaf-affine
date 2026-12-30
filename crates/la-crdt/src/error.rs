//! Error types for `la-crdt`.

use thiserror::Error;

/// Errors produced by CRDT positioning, operation ingestion, or serialization.
#[derive(Debug, Error)]
pub enum CrdtError {
    /// A fractional position key was empty, ended in `'0'`, or contained non-base62 bytes.
    #[error("invalid position key: {0}")]
    InvalidPositionKey(String),
    /// A requested interval `(left, right)` did not satisfy `left < right`.
    #[error("invalid position order: left '{left}' must be strictly less than right '{right}'")]
    InvalidPositionOrder { left: String, right: String },
    /// An incoming operation or log targets a different document than this [`crate::DocOpLog`].
    #[error("document id mismatch: expected '{expected}', got '{actual}'")]
    DocIdMismatch { expected: String, actual: String },
    /// JSON serialization or deserialization failed.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
