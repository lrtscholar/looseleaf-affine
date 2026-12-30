//! CRDT operations and fine-grained domain payloads for dual-mode documents and databases.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use la_model::{
    BlockId, BlockKind, CustomPropertyValue, DatabaseId, DbCellValue, DbColumn, DbFilter,
    DbGroupBy, DbSort, DbView, DbViewKind, DocId, DocMode, EdgelessElement, ElementId, ElementKind,
    PaperStock, RichTextSpan, Viewport, XYWH,
};
use serde::{Deserialize, Serialize};

use crate::clock::OpId;

/// A single causally identified CRDT operation recorded in a [`crate::DocOpLog`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrdtOp {
    pub id: OpId,
    pub doc_id: DocId,
    pub timestamp: DateTime<Utc>,
    pub payload: OpPayload,
}

/// Metadata update fields for a [`DbView`], kept boxed inside [`OpPayload::UpdateDbViewMeta`]
/// to maintain compact enum size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbViewMetaPatch {
    pub name: String,
    pub kind: DbViewKind,
    #[serde(default)]
    pub hidden_column_ids: Vec<String>,
    #[serde(default)]
    pub column_widths: BTreeMap<String, f64>,
    #[serde(default)]
    pub date_column_id: Option<String>,
    #[serde(default)]
    pub cover_column_id: Option<String>,
}

/// Discriminated union of all document, block-tree, Edgeless canvas, and database CRDT mutations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OpPayload {
    // -------------------------------------------------------------------------
    // Document Metadata & Viewport
    // -------------------------------------------------------------------------
    SetDocTitle {
        title: String,
    },
    SetDocMode {
        mode: DocMode,
    },
    SetDocIcon {
        icon: Option<String>,
    },
    SetDocCover {
        cover_blob_hash: Option<String>,
    },
    SetDocPaperStock {
        paper_stock: Option<PaperStock>,
    },
    SetDocFullWidth {
        full_width: Option<bool>,
    },
    SetDocFolder {
        folder_id: Option<String>,
    },
    AddDocTag {
        tag: String,
    },
    RemoveDocTag {
        tag: String,
    },
    SetDocTags {
        tags: Vec<String>,
    },
    SetDocCustomProperty {
        property_id: String,
        value: Option<CustomPropertyValue>,
    },
    SetDocFavorite {
        favorite: bool,
    },
    SetDocTemplate {
        is_template: bool,
    },
    SetDocJournal {
        is_journal: bool,
        journal_date: Option<String>,
    },
    SetDocTrash {
        trashed: bool,
        trashed_at: Option<DateTime<Utc>>,
    },
    SetDocViewport {
        viewport: Viewport,
    },

    // -------------------------------------------------------------------------
    // Page Block Tree
    // -------------------------------------------------------------------------
    InsertBlock {
        block_id: BlockId,
        parent_id: Option<BlockId>,
        position: String,
        kind: Box<BlockKind>,
        #[serde(default)]
        content: Vec<RichTextSpan>,
    },
    UpdateBlockContent {
        block_id: BlockId,
        content: Vec<RichTextSpan>,
    },
    UpdateBlockKind {
        block_id: BlockId,
        kind: Box<BlockKind>,
    },
    MoveBlock {
        block_id: BlockId,
        new_parent_id: Option<BlockId>,
        position: String,
    },
    DeleteBlock {
        block_id: BlockId,
    },

    // -------------------------------------------------------------------------
    // Edgeless Canvas Elements
    // -------------------------------------------------------------------------
    AddElement {
        element_id: ElementId,
        xywh: XYWH,
        #[serde(default)]
        rotate: f64,
        #[serde(default)]
        z_index: i64,
        #[serde(default)]
        locked: bool,
        #[serde(default = "default_opacity")]
        opacity: f64,
        #[serde(default)]
        group_id: Option<ElementId>,
        #[serde(default)]
        frame_id: Option<ElementId>,
        kind: Box<ElementKind>,
    },
    UpdateElementGeometry {
        element_id: ElementId,
        xywh: XYWH,
        #[serde(default)]
        rotate: f64,
    },
    UpdateElementKind {
        element_id: ElementId,
        kind: Box<ElementKind>,
    },
    UpdateElementZIndex {
        element_id: ElementId,
        z_index: i64,
    },
    UpdateElementLocked {
        element_id: ElementId,
        locked: bool,
    },
    UpdateElementOpacity {
        element_id: ElementId,
        opacity: f64,
    },
    UpdateElementContainer {
        element_id: ElementId,
        group_id: Option<ElementId>,
        frame_id: Option<ElementId>,
    },
    DeleteElement {
        element_id: ElementId,
    },

    // -------------------------------------------------------------------------
    // Inline Databases (Schema, Rows, Cells, Views, Filters, Sorts, Groups)
    // -------------------------------------------------------------------------
    CreateDatabase {
        database_id: DatabaseId,
        title: String,
        active_view_id: String,
    },
    UpdateDatabaseTitle {
        database_id: DatabaseId,
        title: String,
    },
    SetDatabaseActiveView {
        database_id: DatabaseId,
        view_id: String,
    },
    DeleteDatabase {
        database_id: DatabaseId,
    },
    CreateDbColumn {
        database_id: DatabaseId,
        column: Box<DbColumn>,
        position: String,
    },
    UpdateDbColumn {
        database_id: DatabaseId,
        column: Box<DbColumn>,
    },
    MoveDbColumn {
        database_id: DatabaseId,
        column_id: String,
        position: String,
    },
    DeleteDbColumn {
        database_id: DatabaseId,
        column_id: String,
    },
    CreateDbRow {
        database_id: DatabaseId,
        row_id: String,
        #[serde(default)]
        doc_id: Option<DocId>,
        #[serde(default)]
        order: i64,
        #[serde(default)]
        cells: BTreeMap<String, DbCellValue>,
    },
    UpdateDbRowOrder {
        database_id: DatabaseId,
        row_id: String,
        order: i64,
    },
    UpdateDbRowDoc {
        database_id: DatabaseId,
        row_id: String,
        doc_id: Option<DocId>,
    },
    DeleteDbRow {
        database_id: DatabaseId,
        row_id: String,
    },
    SetDbCell {
        database_id: DatabaseId,
        row_id: String,
        column_id: String,
        value: DbCellValue,
    },
    DeleteDbCell {
        database_id: DatabaseId,
        row_id: String,
        column_id: String,
    },
    CreateDbView {
        database_id: DatabaseId,
        view: Box<DbView>,
        position: String,
    },
    UpdateDbView {
        database_id: DatabaseId,
        view: Box<DbView>,
    },
    UpdateDbViewMeta {
        database_id: DatabaseId,
        view_id: String,
        meta: Box<DbViewMetaPatch>,
    },
    MoveDbView {
        database_id: DatabaseId,
        view_id: String,
        position: String,
    },
    SetDbViewFilters {
        database_id: DatabaseId,
        view_id: String,
        filters: Vec<DbFilter>,
    },
    SetDbViewSorts {
        database_id: DatabaseId,
        view_id: String,
        sorts: Vec<DbSort>,
    },
    SetDbViewGroupBy {
        database_id: DatabaseId,
        view_id: String,
        group_by: Option<DbGroupBy>,
    },
    DeleteDbView {
        database_id: DatabaseId,
        view_id: String,
    },
}

fn default_opacity() -> f64 {
    1.0
}

impl OpPayload {
    /// Convenience builder creating [`OpPayload::AddElement`] from an existing [`EdgelessElement`].
    #[must_use]
    pub fn from_element(element: &EdgelessElement) -> Self {
        Self::AddElement {
            element_id: element.id.clone(),
            xywh: element.xywh,
            rotate: element.rotate,
            z_index: element.z_index,
            locked: element.locked,
            opacity: element.opacity,
            group_id: element.group_id.clone(),
            frame_id: element.frame_id.clone(),
            kind: Box::new(element.kind.clone()),
        }
    }
}
