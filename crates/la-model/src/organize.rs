//! Organization, smart collections, tags, folders, favorites, link graphs, and full-text search.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::block::BlockId;
use crate::canvas::ElementId;
use crate::doc::{DocId, DocMode, DocSummary};
use crate::workspace::WorkspaceId;

/// Complete AFFiNE-compatible filter predicate operator set for Collections and Databases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterMethod {
    // Date comparisons & rolling presets
    After,
    Before,
    Between,
    Last3Days,
    Last7Days,
    Last15Days,
    Last30Days,
    ThisWeek,
    ThisMonth,
    ThisQuarter,
    ThisYear,
    // Set / tag / multi-select membership
    IncludeAll,
    IncludeAnyOf,
    NotIncludeAll,
    NotIncludeAnyOf,
    // Equality & emptiness
    Is,
    IsNot,
    IsEmpty,
    IsNotEmpty,
    // Numeric & string comparisons
    Eq,
    Neq,
    Gt,
    Lt,
    Gte,
    Lte,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
}

/// Typed operand supplied to a [`CollectionRule`] or [`crate::database::DbFilter`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FilterValue {
    String(String),
    Strings(Vec<String>),
    Number(f64),
    Bool(bool),
    /// ISO 8601 date (`YYYY-MM-DD`) or RFC 3339 timestamp.
    Date(String),
    DateRange {
        start: String,
        end: String,
    },
}

/// Target document field evaluated by a collection rule, grouping, or ordering clause.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RuleField {
    Title,
    Tags,
    PrimaryMode,
    CreatedAt,
    UpdatedAt,
    Favorite,
    FolderId,
    IsJournal,
    JournalDate,
    HasBacklinks,
    CustomProperty { property_id: String },
}

/// A single dynamic filter predicate in a smart [`Collection`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRule {
    pub field: RuleField,
    pub method: FilterMethod,
    #[serde(default)]
    pub value: Option<FilterValue>,
}

/// Ascending or descending sort order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortDirection {
    #[default]
    Asc,
    Desc,
}

/// Grouping parameters for evaluated collections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupByParams {
    pub field: RuleField,
    #[serde(default)]
    pub direction: SortDirection,
}

/// Ordering parameters for evaluated collections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderByParams {
    pub field: RuleField,
    #[serde(default)]
    pub direction: SortDirection,
}

/// Smart collection combining pinned docs (`allow_list`) and dynamic filter `rules`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: String,
    pub workspace_id: WorkspaceId,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub allow_list: Vec<DocId>,
    #[serde(default)]
    pub rules: Vec<CollectionRule>,
    /// When `true`, all rules must match (AND); when `false`, any rule matches (OR).
    #[serde(default = "default_true")]
    pub match_all: bool,
    #[serde(default)]
    pub group_by: Option<GroupByParams>,
    #[serde(default)]
    pub order_by: Option<OrderByParams>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_true() -> bool {
    true
}

/// A grouped bucket of document summaries returned by [`EvaluatedCollection`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocGroup {
    pub key: String,
    pub label: String,
    pub docs: Vec<DocSummary>,
}

/// Evaluated membership and grouping of a [`Collection`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluatedCollection {
    pub collection_id: String,
    pub groups: Vec<DocGroup>,
    pub total_docs: usize,
}

/// Color-coded workspace tag applied to documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: String,
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub color: String,
    pub created_at: DateTime<Utc>,
}

/// Hierarchical sidebar folder node organizing documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderNode {
    pub id: String,
    pub workspace_id: WorkspaceId,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub order: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Target entity pinned into the sidebar Favorites section.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FavoriteTarget {
    Doc { doc_id: DocId },
    Collection { collection_id: String },
    Folder { folder_id: String },
    Tag { tag_id: String },
}

/// An ordered entry in the workspace Favorites list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteItem {
    pub id: String,
    pub workspace_id: WorkspaceId,
    pub target: FavoriteTarget,
    #[serde(default)]
    pub order: i64,
    pub created_at: DateTime<Utc>,
}

/// Origin of a directed link edge between two documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkEdgeKind {
    /// Inline `@doc` span mention (`TextMarks.doc_ref`).
    DocRef,
    /// Embedded document block (`BlockKind::EmbedDoc`).
    EmbedDoc,
}

/// Vertex in a workspace bidirectional knowledge graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkGraphNode {
    pub doc_id: DocId,
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub primary_mode: DocMode,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub is_journal: bool,
    #[serde(default)]
    pub in_degree: u32,
    #[serde(default)]
    pub out_degree: u32,
}

/// Directed edge in a workspace bidirectional knowledge graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkGraphEdge {
    pub source_doc_id: DocId,
    pub target_doc_id: DocId,
    #[serde(default)]
    pub block_id: Option<BlockId>,
    pub kind: LinkEdgeKind,
}

/// Full document link graph for a workspace.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkGraph {
    pub nodes: Vec<LinkGraphNode>,
    pub edges: Vec<LinkGraphEdge>,
}

/// Inbound backlink reference displayed in a document's Backlinks panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BacklinkItem {
    pub source_doc_id: DocId,
    pub source_title: String,
    #[serde(default)]
    pub source_icon: Option<String>,
    #[serde(default)]
    pub block_id: Option<BlockId>,
    #[serde(default)]
    pub snippet: String,
    pub kind: LinkEdgeKind,
}

/// Local full-text search query parameters.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub query: String,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    #[serde(default)]
    pub mode: Option<DocMode>,
    #[serde(default)]
    pub include_trashed: bool,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Ranked full-text search hit from SQLite FTS5.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub doc_id: DocId,
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub primary_mode: DocMode,
    #[serde(default)]
    pub block_id: Option<BlockId>,
    #[serde(default)]
    pub element_id: Option<ElementId>,
    pub snippet: String,
    pub score: f64,
    pub updated_at: DateTime<Utc>,
}
