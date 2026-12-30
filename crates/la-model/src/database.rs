//! Structured inline database models: columns, typed cells, rows, and multi-views.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::block::RichTextSpan;
use crate::doc::DocId;
use crate::organize::{FilterMethod, FilterValue, SortDirection};
use crate::workspace::WorkspaceId;

/// Unique database identifier (UUID string).
pub type DatabaseId = String;

/// Display format for numeric database columns (plain, percent, or ISO 4217 currency code).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "type", content = "code", rename_all = "camelCase")]
pub enum NumberFormat {
    #[default]
    Plain,
    Percent,
    /// ISO 4217 currency code such as `"USD"`, `"EUR"`, `"GBP"`, `"JPY"`, `"ILS"`.
    Currency(String),
}

/// Option tag inside a `Select` or `MultiSelect` database column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectOption {
    pub id: String,
    pub label: String,
    pub color: String,
}

/// Schema type of a database column (12 AFFiNE local column types).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DbColumnType {
    Title,
    Text,
    Number {
        #[serde(default)]
        format: NumberFormat,
    },
    Select {
        #[serde(default)]
        options: Vec<SelectOption>,
    },
    MultiSelect {
        #[serde(default)]
        options: Vec<SelectOption>,
    },
    Checkbox,
    Date,
    Progress,
    Link,
    CreatedTime,
    UpdatedTime,
    Image,
}

/// Definition of a single column in a [`DatabaseModel`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbColumn {
    pub id: String,
    pub name: String,
    pub column_type: DbColumnType,
    #[serde(default = "default_column_width")]
    pub width: f64,
}

fn default_column_width() -> f64 {
    180.0
}

/// Typed cell value stored in a [`DbRow`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DbCellValue {
    #[default]
    Empty,
    Text(String),
    RichText(Vec<RichTextSpan>),
    Number(f64),
    Select(Option<String>),
    MultiSelect(Vec<String>),
    Checkbox(bool),
    Date {
        start: String,
        #[serde(default)]
        end: Option<String>,
        #[serde(default)]
        include_time: bool,
    },
    /// Percentage progress value in `0..=100`.
    Progress(u8),
    Link {
        url: String,
        #[serde(default)]
        title: Option<String>,
    },
    Timestamp(DateTime<Utc>),
    Image {
        blob_hash: String,
        #[serde(default)]
        alt: String,
    },
}

/// A single record row inside a [`DatabaseModel`], optionally linked to a backing [`DocId`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbRow {
    pub id: String,
    #[serde(default)]
    pub doc_id: Option<DocId>,
    #[serde(default)]
    pub cells: HashMap<String, DbCellValue>,
    #[serde(default)]
    pub order: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Filter predicate targeting a database column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbFilter {
    pub column_id: String,
    pub method: FilterMethod,
    #[serde(default)]
    pub value: Option<FilterValue>,
}

/// Sort clause targeting a database column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbSort {
    pub column_id: String,
    #[serde(default)]
    pub direction: SortDirection,
}

/// Grouping specification for Table, Kanban, Gallery, or List views.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbGroupBy {
    pub column_id: String,
    #[serde(default)]
    pub direction: SortDirection,
    #[serde(default)]
    pub hide_empty: bool,
}

/// Visual layout mode for a database view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DbViewKind {
    #[default]
    Table,
    Kanban,
    Calendar,
    Gallery,
    List,
}

/// Saved view configuration over a [`DatabaseModel`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbView {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: DbViewKind,
    #[serde(default)]
    pub filters: Vec<DbFilter>,
    #[serde(default)]
    pub sorts: Vec<DbSort>,
    #[serde(default)]
    pub group_by: Option<DbGroupBy>,
    #[serde(default)]
    pub hidden_column_ids: Vec<String>,
    #[serde(default)]
    pub column_widths: BTreeMap<String, f64>,
    /// Date column used when `kind == DbViewKind::Calendar`.
    #[serde(default)]
    pub date_column_id: Option<String>,
    /// Image column used as card cover when `kind == DbViewKind::Gallery`.
    #[serde(default)]
    pub cover_column_id: Option<String>,
}

/// Complete structured database attached to a document block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseModel {
    pub id: DatabaseId,
    pub workspace_id: WorkspaceId,
    pub doc_id: DocId,
    pub title: String,
    #[serde(default)]
    pub columns: Vec<DbColumn>,
    #[serde(default)]
    pub rows: Vec<DbRow>,
    #[serde(default)]
    pub views: Vec<DbView>,
    pub active_view_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A single evaluated row bucket returned by [`QueriedDatabaseView`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseRowGroup {
    pub key: String,
    pub label: String,
    pub rows: Vec<DbRow>,
}

/// Result of evaluating a database view's filters, sorts, and grouping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueriedDatabaseView {
    pub database_id: DatabaseId,
    pub view_id: String,
    pub groups: Vec<DatabaseRowGroup>,
    pub total_rows: usize,
}
