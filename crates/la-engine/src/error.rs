//! Structured error classification for `la-engine` mapping domain/storage/IO failures
//! cleanly onto wire [`la_model::ErrorCode`] and [`la_model::RpcResponse::Error`].

use la_canvas::CanvasError;
use la_io::IoError;
use la_model::{ErrorCode, ModelError, RpcResponse};
use la_query::QueryError;
use la_search::SearchError;
use la_storage::StorageError;
use thiserror::Error;

/// Result alias used throughout `la-engine` handlers.
pub type EngineResult<T> = Result<T, EngineError>;

/// Unified error type returned by internal `la-engine` handlers.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("{0}")]
    InvalidRequest(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    #[error("{0}")]
    ValidationFailed(String),

    #[error("storage error: {0}")]
    Storage(#[from] StorageError),

    #[error("search error: {0}")]
    Search(#[from] SearchError),

    #[error("io error: {0}")]
    Io(#[from] IoError),

    #[error("query error: {0}")]
    Query(#[from] QueryError),

    #[error("canvas error: {0}")]
    Canvas(#[from] CanvasError),

    #[error("model error: {0}")]
    Model(#[from] ModelError),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),

    #[error("internal error: {0}")]
    Internal(String),
}

impl EngineError {
    /// Classify this error into the canonical wire [`ErrorCode`].
    #[must_use]
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::InvalidRequest(_) | Self::Serialization(_) => ErrorCode::InvalidRequest,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Conflict(_) => ErrorCode::Conflict,
            Self::ValidationFailed(_) | Self::Base64(_) => ErrorCode::ValidationFailed,
            Self::Storage(err) => match err {
                StorageError::InvalidHash(_) | StorageError::InvalidData(_) => {
                    ErrorCode::ValidationFailed
                }
                StorageError::Io(_) => ErrorCode::IoError,
                StorageError::Sqlite(_)
                | StorageError::Serialization(_)
                | StorageError::LockPoisoned(_) => ErrorCode::StorageError,
            },
            Self::Search(_) => ErrorCode::StorageError,
            Self::Io(err) => match err {
                IoError::InvalidFormat(_)
                | IoError::UnsupportedVersion(_)
                | IoError::MissingEntry(_)
                | IoError::Base64(_)
                | IoError::Json(_) => ErrorCode::ValidationFailed,
                IoError::Zip(_) | IoError::Io(_) => ErrorCode::IoError,
            },
            Self::Query(err) => match err {
                QueryError::ViewNotFound(_) => ErrorCode::NotFound,
            },
            Self::Canvas(err) => match err {
                CanvasError::ElementNotFound(_) | CanvasError::MindmapNodeNotFound(_) => {
                    ErrorCode::NotFound
                }
                CanvasError::InvalidElementKind { .. } | CanvasError::InvalidMindmapOperation(_) => {
                    ErrorCode::ValidationFailed
                }
            },
            Self::Model(err) => match err {
                ModelError::NotFound(_) => ErrorCode::NotFound,
                ModelError::Validation(_) => ErrorCode::ValidationFailed,
                ModelError::Conflict(_) => ErrorCode::Conflict,
                ModelError::Serialization(_) => ErrorCode::InvalidRequest,
            },
            Self::Internal(_) => ErrorCode::InternalError,
        }
    }

    /// Convert this error into a wire [`RpcResponse::Error`].
    #[must_use]
    pub fn into_rpc_response(self) -> RpcResponse {
        RpcResponse::err(self.code(), self.to_string())
    }
}
