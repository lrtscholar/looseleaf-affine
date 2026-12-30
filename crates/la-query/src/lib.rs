//! Deterministic query evaluator for smart Collections and programmable Database multi-views.
//!
//! # Capabilities
//! - **Smart Collections**: evaluates manual `allow_list` + dynamic [`la_model::CollectionRule`]s
//!   (AND/OR) across all 29 [`la_model::FilterMethod`] operators (including all 11 date predicates
//!   and rolling calendar windows), system document fields, and custom workspace properties.
//! - **All Docs Sorting & Grouping**: deterministic multi-field sorting and grouping via
//!   [`sort_docs`] and [`group_docs`].
//! - **Database Multi-View Engine**: evaluates `Table`, `Kanban`, `Calendar`, `Gallery`, and `List`
//!   views with filtering, multi-token free-text search, multi-key sorting, Kanban lanes (including
//!   `"No Status"`), and Calendar date bucketing respecting `first_day_of_week`.
//! - **Block ↔ Database Conversion**: bidirectional [`blocks_to_database`] and
//!   [`database_to_blocks`].

pub mod collection;
pub mod database;
pub mod filter;

#[cfg(test)]
mod tests;

pub use la_model;
use thiserror::Error;

pub use collection::{
    DocRefGroup, RuleEvalContext, doc_to_summary, evaluate_collection,
    evaluate_collection_view, evaluate_collection_with_context, group_docs,
    group_docs_with_context, matches_rule, matches_rule_with_context, sort_docs,
    sort_docs_with_context,
};
pub use database::{
    CalendarWeek, DatabaseQueryOptions, DatabaseQueryResult, blocks_to_database,
    database_to_blocks, query_database_view, query_database_view_with_options,
};
pub use filter::{EvalValue, ParsedDate, matches_value, parse_date, week_start_date};

/// Crate identifier.
pub const CRATE_NAME: &str = "la-query";

/// Errors returned by strict query helpers.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum QueryError {
    /// Requested view ID does not exist in the target database.
    #[error("database view not found: {0}")]
    ViewNotFound(String),
}

/// Strict variant of [`query_database_view_with_options`] that returns [`QueryError::ViewNotFound`]
/// if `view_id` is not present in `db.views`.
pub fn try_query_database_view(
    db: &la_model::DatabaseModel,
    view_id: &str,
    search_text: Option<&str>,
    now: chrono::DateTime<chrono::Utc>,
    options: &DatabaseQueryOptions,
) -> Result<DatabaseQueryResult, QueryError> {
    if !db.views.iter().any(|v| v.id == view_id) {
        return Err(QueryError::ViewNotFound(view_id.to_string()));
    }
    Ok(query_database_view_with_options(
        db,
        view_id,
        search_text,
        now,
        options,
    ))
}
