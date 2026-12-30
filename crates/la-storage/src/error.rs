//! Error types for local SQLite and content-addressed blob storage.

use thiserror::Error;

/// Unified result alias for `la-storage` operations.
pub type Result<T> = std::result::Result<T, StorageError>;

/// Errors returned by [`crate::Storage`] and its helpers.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Underlying SQLite database error.
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Filesystem I/O error while reading/writing database files or blobs.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization or deserialization error for stored JSON columns.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Invalid or corrupted data encountered in SQLite rows.
    #[error("invalid stored data: {0}")]
    InvalidData(String),

    /// Invalid SHA-256 content hash supplied to blob operations.
    #[error("invalid blob hash: {0}")]
    InvalidHash(String),

    /// Internal lock poisoned on the in-memory blob backend.
    #[error("blob store lock poisoned: {0}")]
    LockPoisoned(String),
}
