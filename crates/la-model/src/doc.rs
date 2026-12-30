//! Document containers, metadata, custom properties, local comments, snapshots, and blobs.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::block::{Block, BlockId};
use crate::canvas::{EdgelessElement, ElementId, Viewport};
use crate::workspace::{PaperStock, WorkspaceId};

/// Unique document identifier (UUID string).
pub type DocId = String;

/// Active editing view mode for a dual-mode document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DocMode {
    /// Structured vertical block document on Looseleaf stationery.
    #[default]
    Page,
    /// Infinite 2D whiteboard / drafting desk.
    Edgeless,
}

/// Data type for workspace-defined custom document properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CustomPropertyType {
    Text,
    Number,
    Checkbox,
    Date,
    Tags,
}

/// Schema definition for a workspace custom property attached to documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomPropertyDef {
    pub id: String,
    pub name: String,
    pub property_type: CustomPropertyType,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub order: i64,
}

/// Typed value stored for a custom property on a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum CustomPropertyValue {
    Text(String),
    Number(f64),
    Checkbox(bool),
    /// ISO 8601 date (`YYYY-MM-DD`) or RFC 3339 timestamp string.
    Date(String),
    Tags(Vec<String>),
}

/// A threaded reply inside a local document comment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentReply {
    pub id: String,
    pub author: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

/// Local-only margin annotation or review comment anchored to a document or block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalComment {
    pub id: String,
    pub doc_id: DocId,
    #[serde(default)]
    pub block_id: Option<BlockId>,
    #[serde(default)]
    pub anchor_quote: Option<String>,
    pub author: String,
    pub body: String,
    #[serde(default)]
    pub resolved: bool,
    #[serde(default)]
    pub replies: Vec<CommentReply>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Metadata header of a document (indexed by collections, search, and sidebar trees).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocMeta {
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub cover_blob_hash: Option<String>,
    #[serde(default)]
    pub primary_mode: DocMode,
    #[serde(default)]
    pub paper_stock: Option<PaperStock>,
    #[serde(default)]
    pub full_width: Option<bool>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub is_template: bool,
    #[serde(default)]
    pub is_journal: bool,
    /// ISO date string (`YYYY-MM-DD`) when `is_journal == true`.
    #[serde(default)]
    pub journal_date: Option<String>,
    #[serde(default)]
    pub trashed: bool,
    #[serde(default)]
    pub trashed_at: Option<DateTime<Utc>>,
    /// Map of `CustomPropertyDef.id` -> value.
    #[serde(default)]
    pub properties: BTreeMap<String, CustomPropertyValue>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Full dual-mode document containing both Page blocks and Edgeless canvas elements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Doc {
    pub id: DocId,
    pub workspace_id: WorkspaceId,
    pub meta: DocMeta,
    #[serde(default)]
    pub root_block_ids: Vec<BlockId>,
    #[serde(default)]
    pub blocks: BTreeMap<BlockId, Block>,
    #[serde(default)]
    pub elements: BTreeMap<ElementId, EdgelessElement>,
    #[serde(default)]
    pub viewport: Viewport,
    #[serde(default)]
    pub comments: Vec<LocalComment>,
    #[serde(default)]
    pub revision: u64,
}

/// Lightweight document summary for lists, collections, folders, and trash views.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocSummary {
    pub id: DocId,
    pub workspace_id: WorkspaceId,
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub primary_mode: DocMode,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub is_template: bool,
    #[serde(default)]
    pub is_journal: bool,
    #[serde(default)]
    pub journal_date: Option<String>,
    #[serde(default)]
    pub trashed: bool,
    #[serde(default)]
    pub trashed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub excerpt: String,
    #[serde(default)]
    pub word_count: u32,
    #[serde(default)]
    pub block_count: u32,
    #[serde(default)]
    pub element_count: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Summary header of a saved local document history snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocSnapshotMeta {
    pub id: String,
    pub doc_id: DocId,
    pub workspace_id: WorkspaceId,
    #[serde(default)]
    pub label: Option<String>,
    pub revision: u64,
    pub created_at: DateTime<Utc>,
}

/// Full local document history snapshot for point-in-time preview and restore.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocSnapshot {
    pub meta: DocSnapshotMeta,
    pub doc: Doc,
}

/// Metadata for a content-addressed SHA-256 local binary blob (images, attachments, covers).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlobMeta {
    pub hash: String,
    pub workspace_id: WorkspaceId,
    pub filename: String,
    pub mime: String,
    pub size_bytes: u64,
    pub created_at: DateTime<Utc>,
}

/// Binary blob payload encoded in base64 for Tauri IPC or archive transport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlobData {
    pub meta: BlobMeta,
    pub data_base64: String,
}
