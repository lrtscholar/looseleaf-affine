//! Clean-room Markdown, Looseleaf-styled HTML, `.leafdoc.json`, `.la-archive.zip`, and Mindmap I/O.

pub mod archive;
pub mod html;
pub mod markdown;
pub mod mindmap;
pub mod snapshot;

#[cfg(test)]
mod tests;

pub use la_model;
use thiserror::Error;

pub use archive::{
    WORKSPACE_ARCHIVE_FORMAT, WORKSPACE_ARCHIVE_VERSION, WorkspaceBackupBundle,
    WorkspaceBackupManifest, WorkspaceBlob, export_workspace_zip, import_workspace_zip,
};
pub use html::{escape_html, export_doc_html, sanitize_url};
pub use markdown::{blocks_to_doc_tree, blocks_to_markdown, markdown_to_blocks};
pub use mindmap::{import_outline_to_mindmap, import_xmind_zip_to_mindmap};
pub use snapshot::{
    LEAFDOC_FORMAT_NAME, LEAFDOC_FORMAT_VERSION, LeafDocSnapshot, export_doc_snapshot,
    import_doc_snapshot,
};

/// Crate identifier.
pub const CRATE_NAME: &str = "la-io";

/// Unified error type returned by `la-io` import/export operations.
#[derive(Debug, Error)]
pub enum IoError {
    #[error("JSON serialization/deserialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("ZIP archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),
    #[error("invalid archive or document format: {0}")]
    InvalidFormat(String),
    #[error("unsupported format version: {0}")]
    UnsupportedVersion(u32),
    #[error("missing required archive entry: {0}")]
    MissingEntry(String),
}

/// Convenience result alias for `la-io`.
pub type IoResult<T> = Result<T, IoError>;
