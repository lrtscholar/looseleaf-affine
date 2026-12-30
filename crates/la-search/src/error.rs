//! Error types for SQLite FTS5 indexing, full-text search, and link graph queries.

use thiserror::Error;

/// Unified result alias for `la-search` operations.
pub type Result<T> = std::result::Result<T, SearchError>;

/// Errors returned by [`crate::SearchIndex`] and link-graph functions.
#[derive(Debug, Error)]
pub enum SearchError {
    /// Underlying SQLite / FTS5 error.
    #[error("sqlite search error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Storage error encountered while loading workspace documents for reindexing.
    #[error("storage error: {0}")]
    Storage(#[from] la_storage::StorageError),

    /// JSON serialization or deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Invalid metadata found in the search index tables.
    #[error("invalid search index data: {0}")]
    InvalidData(String),
}
