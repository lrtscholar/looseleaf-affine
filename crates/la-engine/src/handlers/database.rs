//! RPC handlers for structured inline Databases, columns, rows, cells, views, and queries.

use std::collections::{BTreeMap, HashMap};

use chrono::Utc;
use la_crdt::{OpPayload, initial_key};
use la_model::{
    DatabaseId, DatabaseModel, DbCellValue, DbColumn, DbColumnType, DbGroupBy, DbRow, DbView,
    DbViewKind, Doc, DocId, DocMeta, DocMode, QueriedDatabaseView, RpcData, SelectOption,
    SortDirection, Viewport, WorkspaceId, new_id,
};
use la_query::DatabaseQueryOptions;
use la_storage::DocBundle;

use crate::error::{EngineError, EngineResult};
use crate::state::EngineInner;

fn extract_row_title(db: &DatabaseModel, cells: &HashMap<String, DbCellValue>) -> String {
    let title_col_id = db
        .columns
        .iter()
        .find(|c| matches!(c.column_type, DbColumnType::Title))
        .map(|c| c.id.as_str());

    if let Some(cid) = title_col_id
        && let Some(val) = cells.get(cid)
    {
        match val {
            DbCellValue::Text(s) if !s.trim().is_empty() => return s.trim().to_owned(),
            DbCellValue::RichText(spans) => {
                let text: String = spans.iter().map(|s| s.text.as_str()).collect();
                if !text.trim().is_empty() {
                    return text.trim().to_owned();
                }
            }
            _ => {}
        }
    }
    "Untitled".to_owned()
}

pub(crate) fn create_database(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    title: String,
) -> EngineResult<RpcData> {
    let bundle = inner.require_doc_bundle(workspace_id, doc_id)?;
    let before_doc = bundle.doc.clone();
    let before_dbs = bundle.databases.clone();
    let mut doc = bundle.doc;
    let mut dbs = bundle.databases;
    let now = Utc::now();

    let db_id = new_id();
    let col_title_id = new_id();
    let col_status_id = new_id();
    let table_view_id = new_id();
    let kanban_view_id = new_id();

    let db = DatabaseModel {
        id: db_id.clone(),
        workspace_id: workspace_id.clone(),
        doc_id: doc_id.clone(),
        title: if title.trim().is_empty() {
            "Untitled Database".to_owned()
        } else {
            title
        },
        columns: vec![
            DbColumn {
                id: col_title_id,
                name: "Title".to_owned(),
                column_type: DbColumnType::Title,
                width: 240.0,
            },
            DbColumn {
                id: col_status_id.clone(),
                name: "Status".to_owned(),
                column_type: DbColumnType::Select {
                    options: vec![
                        SelectOption {
                            id: "todo".to_owned(),
                            label: "To Do".to_owned(),
                            color: "#8e887f".to_owned(),
                        },
                        SelectOption {
                            id: "in-progress".to_owned(),
                            label: "In Progress".to_owned(),
                            color: "#2c4f9e".to_owned(),
                        },
                        SelectOption {
                            id: "done".to_owned(),
                            label: "Done".to_owned(),
                            color: "#3b7a4b".to_owned(),
                        },
                    ],
                },
                width: 150.0,
            },
        ],
        rows: Vec::new(),
        views: vec![
            DbView {
                id: table_view_id.clone(),
                name: "Table".to_owned(),
                kind: DbViewKind::Table,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            },
            DbView {
                id: kanban_view_id,
                name: "Board".to_owned(),
                kind: DbViewKind::Kanban,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: Some(DbGroupBy {
                    column_id: col_status_id,
                    direction: SortDirection::Asc,
                    hide_empty: false,
                }),
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            },
        ],
        active_view_id: table_view_id.clone(),
        created_at: now,
        updated_at: now,
    };

    dbs.push(db.clone());
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    inner.commit_bundle_change(
        before_doc,
        &doc,
        before_dbs,
        dbs,
        "Create database",
        vec![OpPayload::CreateDatabase {
            database_id: db_id,
            title: db.title.clone(),
            active_view_id: table_view_id,
        }],
    )?;

    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn get_database(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
) -> EngineResult<RpcData> {
    let db = inner.require_database(workspace_id, database_id)?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn update_database(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    mut database: DatabaseModel,
) -> EngineResult<RpcData> {
    let existing = inner.require_database(workspace_id, &database.id)?;
    let bundle = inner.require_doc_bundle(workspace_id, &existing.doc_id)?;
    let before_doc = bundle.doc.clone();
    let before_dbs = bundle.databases.clone();
    let mut doc = bundle.doc;
    let mut dbs = bundle.databases;
    let now = Utc::now();

    database.workspace_id = workspace_id.clone();
    database.doc_id = existing.doc_id.clone();
    database.created_at = existing.created_at;
    database.updated_at = now;

    if let Some(slot) = dbs.iter_mut().find(|d| d.id == database.id) {
        *slot = database.clone();
    } else {
        dbs.push(database.clone());
    }

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_bundle_change(
        before_doc,
        &doc,
        before_dbs,
        dbs,
        "Update database",
        vec![OpPayload::UpdateDatabaseTitle {
            database_id: database.id.clone(),
            title: database.title.clone(),
        }],
    )?;

    Ok(RpcData::Database(Box::new(database)))
}

pub(crate) fn delete_database(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
) -> EngineResult<RpcData> {
    let existing = inner.require_database(workspace_id, database_id)?;
    let bundle = inner.require_doc_bundle(workspace_id, &existing.doc_id)?;
    let before_doc = bundle.doc.clone();
    let before_dbs = bundle.databases.clone();
    let mut doc = bundle.doc;
    let mut dbs = bundle.databases;
    let now = Utc::now();

    dbs.retain(|d| d.id != *database_id);
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);

    inner.commit_bundle_change(
        before_doc,
        &doc,
        before_dbs,
        dbs,
        "Delete database",
        vec![OpPayload::DeleteDatabase {
            database_id: database_id.clone(),
        }],
    )?;

    Ok(RpcData::Ack)
}

fn mutate_database<F>(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    label: &str,
    f: F,
) -> EngineResult<DatabaseModel>
where
    F: FnOnce(&mut DatabaseModel, &mut Vec<OpPayload>) -> EngineResult<()>,
{
    let existing = inner.require_database(workspace_id, database_id)?;
    let bundle = inner.require_doc_bundle(workspace_id, &existing.doc_id)?;
    let before_doc = bundle.doc.clone();
    let before_dbs = bundle.databases.clone();
    let mut doc = bundle.doc;
    let mut dbs = bundle.databases;
    let now = Utc::now();

    let mut ops = Vec::new();
    let updated = {
        let target = dbs
            .iter_mut()
            .find(|d| d.id == *database_id)
            .ok_or_else(|| {
                EngineError::NotFound(format!("database '{database_id}' not found on document"))
            })?;
        f(target, &mut ops)?;
        target.updated_at = now;
        target.clone()
    };

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_bundle_change(before_doc, &doc, before_dbs, dbs, label, ops)?;
    Ok(updated)
}

pub(crate) fn add_database_column(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    mut column: DbColumn,
) -> EngineResult<RpcData> {
    if column.name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "database column name must not be empty".to_owned(),
        ));
    }
    if column.id.trim().is_empty() {
        column.id = new_id();
    }

    let db = mutate_database(inner, workspace_id, database_id, "Add database column", |db, ops| {
        if db.columns.iter().any(|c| c.id == column.id) {
            return Err(EngineError::Conflict(format!(
                "column '{}' already exists in database '{}'",
                column.id, db.id
            )));
        }
        ops.push(OpPayload::CreateDbColumn {
            database_id: db.id.clone(),
            column: Box::new(column.clone()),
            position: initial_key(),
        });
        db.columns.push(column);
        Ok(())
    })?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn update_database_column(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    column: DbColumn,
) -> EngineResult<RpcData> {
    if column.name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "database column name must not be empty".to_owned(),
        ));
    }
    let db = mutate_database(
        inner,
        workspace_id,
        database_id,
        "Update database column",
        |db, ops| {
            let slot = db
                .columns
                .iter_mut()
                .find(|c| c.id == column.id)
                .ok_or_else(|| {
                    EngineError::NotFound(format!(
                        "column '{}' not found in database '{}'",
                        column.id, db.id
                    ))
                })?;
            *slot = column.clone();
            ops.push(OpPayload::UpdateDbColumn {
                database_id: db.id.clone(),
                column: Box::new(column),
            });
            Ok(())
        },
    )?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn delete_database_column(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    column_id: &str,
) -> EngineResult<RpcData> {
    let db = mutate_database(
        inner,
        workspace_id,
        database_id,
        "Delete database column",
        |db, ops| {
            let prev = db.columns.len();
            db.columns.retain(|c| c.id != column_id);
            if db.columns.len() == prev {
                return Err(EngineError::NotFound(format!(
                    "column '{column_id}' not found in database '{}'",
                    db.id
                )));
            }
            for row in &mut db.rows {
                row.cells.remove(column_id);
            }
            for view in &mut db.views {
                view.filters.retain(|f| f.column_id != column_id);
                view.sorts.retain(|s| s.column_id != column_id);
                view.hidden_column_ids.retain(|id| id != column_id);
                view.column_widths.remove(column_id);
                if view
                    .group_by
                    .as_ref()
                    .is_some_and(|g| g.column_id == column_id)
                {
                    view.group_by = None;
                }
                if view.date_column_id.as_deref() == Some(column_id) {
                    view.date_column_id = None;
                }
                if view.cover_column_id.as_deref() == Some(column_id) {
                    view.cover_column_id = None;
                }
            }
            ops.push(OpPayload::DeleteDbColumn {
                database_id: db.id.clone(),
                column_id: column_id.to_owned(),
            });
            Ok(())
        },
    )?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn add_database_row(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    cells: HashMap<String, DbCellValue>,
    create_doc: bool,
) -> EngineResult<RpcData> {
    let existing = inner.require_database(workspace_id, database_id)?;
    let now = Utc::now();

    let backing_doc_id = if create_doc {
        let row_title = extract_row_title(&existing, &cells);
        let backing = Doc {
            id: new_id(),
            workspace_id: workspace_id.clone(),
            meta: DocMeta {
                title: row_title,
                icon: None,
                cover_blob_hash: None,
                primary_mode: DocMode::Page,
                paper_stock: None,
                full_width: None,
                tags: Vec::new(),
                folder_id: None,
                favorite: false,
                is_template: false,
                is_journal: false,
                journal_date: None,
                trashed: false,
                trashed_at: None,
                properties: BTreeMap::new(),
                created_at: now,
                updated_at: now,
            },
            root_block_ids: Vec::new(),
            blocks: BTreeMap::new(),
            elements: BTreeMap::new(),
            viewport: Viewport::default(),
            comments: Vec::new(),
            revision: 1,
        };
        let bundle = DocBundle::from_doc(backing.clone());
        inner.storage.save_doc_bundle(&bundle)?;
        la_search::reindex_doc(inner.storage.conn(), &bundle)?;
        Some(backing.id)
    } else {
        None
    };

    let db = mutate_database(inner, workspace_id, database_id, "Add database row", |db, ops| {
        let next_order = db
            .rows
            .iter()
            .map(|r| r.order)
            .max()
            .map_or(0, |m| m.saturating_add(1));
        let row_id = new_id();
        let btree_cells: BTreeMap<String, DbCellValue> = cells
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let row = DbRow {
            id: row_id.clone(),
            doc_id: backing_doc_id.clone(),
            cells,
            order: next_order,
            created_at: now,
            updated_at: now,
        };
        db.rows.push(row);
        ops.push(OpPayload::CreateDbRow {
            database_id: db.id.clone(),
            row_id,
            doc_id: backing_doc_id,
            order: next_order,
            cells: btree_cells,
        });
        Ok(())
    })?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn update_database_cell(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    row_id: &str,
    column_id: &str,
    value: DbCellValue,
) -> EngineResult<RpcData> {
    let now = Utc::now();
    let db = mutate_database(
        inner,
        workspace_id,
        database_id,
        "Update database cell",
        |db, ops| {
            if !db.columns.iter().any(|c| c.id == column_id) {
                return Err(EngineError::NotFound(format!(
                    "column '{column_id}' not found in database '{}'",
                    db.id
                )));
            }
            let row = db
                .rows
                .iter_mut()
                .find(|r| r.id == row_id)
                .ok_or_else(|| {
                    EngineError::NotFound(format!(
                        "row '{row_id}' not found in database '{}'",
                        db.id
                    ))
                })?;
            row.cells.insert(column_id.to_owned(), value.clone());
            row.updated_at = now;
            ops.push(OpPayload::SetDbCell {
                database_id: db.id.clone(),
                row_id: row_id.to_owned(),
                column_id: column_id.to_owned(),
                value,
            });
            Ok(())
        },
    )?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn reorder_database_row(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    row_id: &str,
    new_order: i64,
) -> EngineResult<RpcData> {
    let now = Utc::now();
    let db = mutate_database(
        inner,
        workspace_id,
        database_id,
        "Reorder database row",
        |db, ops| {
            let row = db
                .rows
                .iter_mut()
                .find(|r| r.id == row_id)
                .ok_or_else(|| {
                    EngineError::NotFound(format!(
                        "row '{row_id}' not found in database '{}'",
                        db.id
                    ))
                })?;
            row.order = new_order;
            row.updated_at = now;
            db.rows
                .sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
            ops.push(OpPayload::UpdateDbRowOrder {
                database_id: db.id.clone(),
                row_id: row_id.to_owned(),
                order: new_order,
            });
            Ok(())
        },
    )?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn delete_database_row(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    row_id: &str,
) -> EngineResult<RpcData> {
    let db = mutate_database(
        inner,
        workspace_id,
        database_id,
        "Delete database row",
        |db, ops| {
            let prev = db.rows.len();
            db.rows.retain(|r| r.id != row_id);
            if db.rows.len() == prev {
                return Err(EngineError::NotFound(format!(
                    "row '{row_id}' not found in database '{}'",
                    db.id
                )));
            }
            ops.push(OpPayload::DeleteDbRow {
                database_id: db.id.clone(),
                row_id: row_id.to_owned(),
            });
            Ok(())
        },
    )?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn upsert_database_view(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    mut view: DbView,
) -> EngineResult<RpcData> {
    if view.name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "database view name must not be empty".to_owned(),
        ));
    }
    if view.id.trim().is_empty() {
        view.id = new_id();
    }

    let db = mutate_database(
        inner,
        workspace_id,
        database_id,
        "Upsert database view",
        |db, ops| {
            if let Some(existing) = db.views.iter_mut().find(|v| v.id == view.id) {
                *existing = view.clone();
                ops.push(OpPayload::UpdateDbView {
                    database_id: db.id.clone(),
                    view: Box::new(view),
                });
            } else {
                let vid = view.id.clone();
                ops.push(OpPayload::CreateDbView {
                    database_id: db.id.clone(),
                    view: Box::new(view.clone()),
                    position: initial_key(),
                });
                db.views.push(view);
                if db.active_view_id.is_empty() {
                    db.active_view_id = vid;
                }
            }
            Ok(())
        },
    )?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn delete_database_view(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    view_id: &str,
) -> EngineResult<RpcData> {
    let db = mutate_database(
        inner,
        workspace_id,
        database_id,
        "Delete database view",
        |db, ops| {
            if !db.views.iter().any(|v| v.id == view_id) {
                return Err(EngineError::NotFound(format!(
                    "view '{view_id}' not found in database '{}'",
                    db.id
                )));
            }
            if db.views.len() <= 1 {
                return Err(EngineError::ValidationFailed(
                    "cannot delete the last remaining view of a database".to_owned(),
                ));
            }
            db.views.retain(|v| v.id != view_id);
            if db.active_view_id == view_id {
                db.active_view_id = db.views[0].id.clone();
            }
            ops.push(OpPayload::DeleteDbView {
                database_id: db.id.clone(),
                view_id: view_id.to_owned(),
            });
            Ok(())
        },
    )?;
    Ok(RpcData::Database(Box::new(db)))
}

pub(crate) fn query_database_view(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    database_id: &DatabaseId,
    view_id: &str,
) -> EngineResult<RpcData> {
    let ws = inner.require_workspace(workspace_id)?;
    let db = inner.require_database(workspace_id, database_id)?;
    let options = DatabaseQueryOptions {
        first_day_of_week: ws.settings.calendar_first_day_of_week,
    };
    let res = la_query::try_query_database_view(&db, view_id, None, Utc::now(), &options)?;
    let queried: QueriedDatabaseView = res.into();
    Ok(RpcData::QueriedDatabaseView(queried))
}
