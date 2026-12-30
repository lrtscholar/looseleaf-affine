//! Programmable Database multi-view query engine and Page Block ↔ Database converters.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use chrono::{DateTime, Duration, NaiveDate, Utc};
use la_model::{
    Block, BlockKind, DatabaseId, DatabaseModel, DatabaseRowGroup, DbCellValue, DbColumn,
    DbColumnType, DbGroupBy, DbRow, DbSort, DbView, DbViewKind, NumberFormat, QueriedDatabaseView,
    RichTextSpan, SelectOption, SortDirection, TextMarks, new_id,
};
use serde::{Deserialize, Serialize};

use crate::filter::{EvalValue, ParsedDate, matches_value, parse_date, week_start_date};

/// Execution options for [`query_database_view_with_options`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DatabaseQueryOptions {
    /// Calendar week start (`0` = Sunday, `1` = Monday, ..., `6` = Saturday).
    pub first_day_of_week: u8,
}

/// A 7-day calendar week row computed for [`DbViewKind::Calendar`] queries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarWeek {
    /// ISO date (`YYYY-MM-DD`) of the first day in this week (respecting `first_day_of_week`).
    pub week_start: String,
    /// Seven ordered ISO dates (`YYYY-MM-DD`) from `week_start` through `week_start + 6 days`.
    pub days: Vec<String>,
}

/// Rich result returned by [`query_database_view`] and [`query_database_view_with_options`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseQueryResult {
    pub database_id: DatabaseId,
    pub view_id: String,
    pub view_kind: DbViewKind,
    /// Column IDs visible in this view (in schema order, excluding `hidden_column_ids`).
    pub visible_column_ids: Vec<String>,
    /// Grouped row buckets (Kanban lanes, Calendar day buckets, or Table/Gallery/List sections).
    pub groups: Vec<DatabaseRowGroup>,
    /// Calendar week grid rows populated when `view_kind == DbViewKind::Calendar`.
    pub calendar_weeks: Vec<CalendarWeek>,
    /// Total number of unique rows matching filters and free-text search.
    pub total_rows: usize,
}

impl From<DatabaseQueryResult> for QueriedDatabaseView {
    fn from(value: DatabaseQueryResult) -> Self {
        Self {
            database_id: value.database_id,
            view_id: value.view_id,
            groups: value.groups,
            total_rows: value.total_rows,
        }
    }
}

fn column_options(column: &DbColumn) -> Option<&[SelectOption]> {
    match &column.column_type {
        DbColumnType::Select { options } | DbColumnType::MultiSelect { options } => Some(options),
        _ => None,
    }
}

fn option_label(column: &DbColumn, option_id: &str) -> Option<String> {
    column_options(column)?
        .iter()
        .find(|o| o.id == option_id || o.label.eq_ignore_ascii_case(option_id))
        .map(|o| o.label.clone())
}

fn effective_cell(row: &DbRow, column: &DbColumn) -> DbCellValue {
    match row.cells.get(&column.id) {
        Some(DbCellValue::Empty) | None => match column.column_type {
            DbColumnType::CreatedTime => DbCellValue::Timestamp(row.created_at),
            DbColumnType::UpdatedTime => DbCellValue::Timestamp(row.updated_at),
            _ => DbCellValue::Empty,
        },
        Some(val) => val.clone(),
    }
}

fn spans_to_text(spans: &[RichTextSpan]) -> String {
    let mut out = String::new();
    for s in spans {
        out.push_str(&s.text);
    }
    out
}

fn cell_to_eval_value(cell: &DbCellValue, column: Option<&DbColumn>) -> EvalValue {
    match cell {
        DbCellValue::Empty => EvalValue::Empty,
        DbCellValue::Text(s) => EvalValue::Text(s.clone()),
        DbCellValue::RichText(spans) => EvalValue::Text(spans_to_text(spans)),
        DbCellValue::Number(n) => EvalValue::Number(*n),
        DbCellValue::Select(opt) => match opt {
            Some(id) if !id.trim().is_empty() => EvalValue::Select {
                id: id.clone(),
                label: column.and_then(|c| option_label(c, id)),
            },
            _ => EvalValue::Empty,
        },
        DbCellValue::MultiSelect(ids) => EvalValue::Set(
            ids.iter()
                .map(|id| (id.clone(), column.and_then(|c| option_label(c, id))))
                .collect(),
        ),
        DbCellValue::Checkbox(b) => EvalValue::Bool(*b),
        DbCellValue::Date { start, .. } => {
            if start.trim().is_empty() {
                EvalValue::Empty
            } else {
                parse_date(start).map_or_else(|| EvalValue::Text(start.clone()), EvalValue::Date)
            }
        }
        DbCellValue::Progress(p) => EvalValue::Number(f64::from(*p)),
        DbCellValue::Link { url, title } => {
            if url.trim().is_empty() && title.as_deref().is_none_or(|t| t.trim().is_empty()) {
                EvalValue::Empty
            } else {
                let mut combined = url.clone();
                if let Some(t) = title
                    && !t.trim().is_empty()
                {
                    combined.push(' ');
                    combined.push_str(t);
                }
                EvalValue::Text(combined)
            }
        }
        DbCellValue::Timestamp(dt) => EvalValue::Date(ParsedDate::DateTime(*dt)),
        DbCellValue::Image { blob_hash, alt } => {
            if blob_hash.trim().is_empty() && alt.trim().is_empty() {
                EvalValue::Empty
            } else if alt.trim().is_empty() {
                EvalValue::Text(blob_hash.clone())
            } else {
                EvalValue::Text(alt.clone())
            }
        }
    }
}

fn cell_searchable_text(cell: &DbCellValue, column: Option<&DbColumn>) -> String {
    match cell {
        DbCellValue::Empty => String::new(),
        DbCellValue::Text(s) => s.clone(),
        DbCellValue::RichText(spans) => spans_to_text(spans),
        DbCellValue::Number(n) => n.to_string(),
        DbCellValue::Select(Some(id)) => {
            let mut s = id.clone();
            if let Some(lbl) = column.and_then(|c| option_label(c, id)) {
                s.push(' ');
                s.push_str(&lbl);
            }
            s
        }
        DbCellValue::Select(None) => String::new(),
        DbCellValue::MultiSelect(ids) => {
            let mut parts = Vec::with_capacity(ids.len() * 2);
            for id in ids {
                parts.push(id.clone());
                if let Some(lbl) = column.and_then(|c| option_label(c, id)) {
                    parts.push(lbl);
                }
            }
            parts.join(" ")
        }
        DbCellValue::Checkbox(b) => if *b { "true checked" } else { "false unchecked" }.to_string(),
        DbCellValue::Date { start, end, .. } => match end {
            Some(e) if !e.is_empty() => format!("{start} {e}"),
            _ => start.clone(),
        },
        DbCellValue::Progress(p) => format!("{p}% {p}"),
        DbCellValue::Link { url, title } => match title {
            Some(t) if !t.is_empty() => format!("{t} {url}"),
            _ => url.clone(),
        },
        DbCellValue::Timestamp(dt) => dt.to_rfc3339(),
        DbCellValue::Image { blob_hash, alt } => format!("{alt} {blob_hash}"),
    }
}

fn row_matches_search(row: &DbRow, columns: &[DbColumn], search_text: &str) -> bool {
    let trimmed = search_text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let tokens: Vec<String> = trimmed
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    if tokens.is_empty() {
        return true;
    }

    let mut combined = String::new();
    let mut visited_cols = HashSet::new();
    for col in columns {
        visited_cols.insert(col.id.as_str());
        let cell = effective_cell(row, col);
        let text = cell_searchable_text(&cell, Some(col));
        if !text.is_empty() {
            if !combined.is_empty() {
                combined.push(' ');
            }
            combined.push_str(&text);
        }
    }
    // Also search any ad-hoc cells not present in `columns`
    for (col_id, cell) in &row.cells {
        if !visited_cols.contains(col_id.as_str()) {
            let text = cell_searchable_text(cell, None);
            if !text.is_empty() {
                if !combined.is_empty() {
                    combined.push(' ');
                }
                combined.push_str(&text);
            }
        }
    }

    let haystack = combined.to_lowercase();
    tokens.iter().all(|tok| haystack.contains(tok))
}

#[derive(Debug, Clone)]
enum CellSortKey {
    Empty,
    Bool(bool),
    Number(f64),
    OptionRank(usize, String),
    Timestamp(DateTime<Utc>),
    Text(String),
}

fn cell_sort_key(row: &DbRow, column: Option<&DbColumn>, column_id: &str) -> CellSortKey {
    let cell = match column {
        Some(col) => effective_cell(row, col),
        None => row.cells.get(column_id).cloned().unwrap_or_default(),
    };
    match cell {
        DbCellValue::Empty => CellSortKey::Empty,
        DbCellValue::Text(s) => {
            if s.trim().is_empty() {
                CellSortKey::Empty
            } else {
                CellSortKey::Text(s.to_lowercase())
            }
        }
        DbCellValue::RichText(spans) => {
            let s = spans_to_text(&spans);
            if s.trim().is_empty() {
                CellSortKey::Empty
            } else {
                CellSortKey::Text(s.to_lowercase())
            }
        }
        DbCellValue::Number(n) => CellSortKey::Number(n),
        DbCellValue::Progress(p) => CellSortKey::Number(f64::from(p)),
        DbCellValue::Checkbox(b) => CellSortKey::Bool(b),
        DbCellValue::Select(opt) => match opt {
            Some(id) if !id.trim().is_empty() => {
                if let Some(options) = column.and_then(column_options)
                    && let Some(pos) = options
                        .iter()
                        .position(|o| o.id == id || o.label.eq_ignore_ascii_case(&id))
                {
                    return CellSortKey::OptionRank(pos, options[pos].label.to_lowercase());
                }
                CellSortKey::Text(id.to_lowercase())
            }
            _ => CellSortKey::Empty,
        },
        DbCellValue::MultiSelect(ids) => {
            if ids.is_empty() {
                CellSortKey::Empty
            } else {
                let mut labels: Vec<String> = ids
                    .iter()
                    .map(|id| {
                        column
                            .and_then(|c| option_label(c, id))
                            .unwrap_or_else(|| id.clone())
                            .to_lowercase()
                    })
                    .collect();
                labels.sort();
                CellSortKey::Text(labels.join(","))
            }
        }
        DbCellValue::Date { start, .. } => {
            if start.trim().is_empty() {
                CellSortKey::Empty
            } else if let Some(d) = parse_date(&start) {
                CellSortKey::Timestamp(d.start_utc())
            } else {
                CellSortKey::Text(start.to_lowercase())
            }
        }
        DbCellValue::Timestamp(dt) => CellSortKey::Timestamp(dt),
        DbCellValue::Link { url, title } => {
            let label = title.filter(|t| !t.trim().is_empty()).unwrap_or(url);
            if label.trim().is_empty() {
                CellSortKey::Empty
            } else {
                CellSortKey::Text(label.to_lowercase())
            }
        }
        DbCellValue::Image { blob_hash, alt } => {
            let label = if alt.trim().is_empty() {
                blob_hash
            } else {
                alt
            };
            if label.trim().is_empty() {
                CellSortKey::Empty
            } else {
                CellSortKey::Text(label.to_lowercase())
            }
        }
    }
}

fn compare_cell_sort_keys(a: &CellSortKey, b: &CellSortKey, dir: SortDirection) -> Ordering {
    match (a, b) {
        (CellSortKey::Empty, CellSortKey::Empty) => Ordering::Equal,
        (CellSortKey::Empty, _) => Ordering::Greater,
        (_, CellSortKey::Empty) => Ordering::Less,
        _ => {
            let ord = match (a, b) {
                (CellSortKey::Bool(x), CellSortKey::Bool(y)) => x.cmp(y),
                (CellSortKey::Number(x), CellSortKey::Number(y)) => x.total_cmp(y),
                (CellSortKey::OptionRank(rx, lx), CellSortKey::OptionRank(ry, ly)) => {
                    rx.cmp(ry).then_with(|| lx.cmp(ly))
                }
                (CellSortKey::Timestamp(x), CellSortKey::Timestamp(y)) => x.cmp(y),
                (CellSortKey::Text(x), CellSortKey::Text(y)) => x.cmp(y),
                (CellSortKey::OptionRank(_, lx), CellSortKey::Text(ty)) => lx.cmp(ty),
                (CellSortKey::Text(tx), CellSortKey::OptionRank(_, ly)) => tx.cmp(ly),
                _ => Ordering::Equal,
            };
            match dir {
                SortDirection::Asc => ord,
                SortDirection::Desc => ord.reverse(),
            }
        }
    }
}

fn sort_rows(rows: &mut [DbRow], sorts: &[DbSort], col_map: &HashMap<&str, &DbColumn>) {
    rows.sort_by(|a, b| {
        for sort in sorts {
            let col = col_map.get(sort.column_id.as_str()).copied();
            let ka = cell_sort_key(a, col, &sort.column_id);
            let kb = cell_sort_key(b, col, &sort.column_id);
            let ord = compare_cell_sort_keys(&ka, &kb, sort.direction);
            if ord != Ordering::Equal {
                return ord;
            }
        }
        a.order
            .cmp(&b.order)
            .then_with(|| a.created_at.cmp(&b.created_at))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn resolve_view(db: &DatabaseModel, view_id: &str) -> DbView {
    db.views
        .iter()
        .find(|v| v.id == view_id)
        .or_else(|| db.views.iter().find(|v| v.id == db.active_view_id))
        .or_else(|| db.views.first())
        .cloned()
        .unwrap_or_else(|| DbView {
            id: view_id.to_string(),
            name: "Table".to_string(),
            kind: DbViewKind::Table,
            filters: Vec::new(),
            sorts: Vec::new(),
            group_by: None,
            hidden_column_ids: Vec::new(),
            column_widths: BTreeMap::new(),
            date_column_id: None,
            cover_column_id: None,
        })
}

fn group_rows_by_column(
    rows: &[DbRow],
    column: &DbColumn,
    direction: SortDirection,
    hide_empty: bool,
    kanban_mode: bool,
) -> Vec<DatabaseRowGroup> {
    match &column.column_type {
        DbColumnType::Select { options } => {
            let mut lanes: Vec<DatabaseRowGroup> = options
                .iter()
                .map(|opt| DatabaseRowGroup {
                    key: opt.id.clone(),
                    label: opt.label.clone(),
                    rows: Vec::new(),
                })
                .collect();
            if direction == SortDirection::Desc {
                lanes.reverse();
            }
            let mut no_status_rows = Vec::new();
            let mut adhoc: BTreeMap<String, Vec<DbRow>> = BTreeMap::new();

            for row in rows {
                let cell = effective_cell(row, column);
                match cell {
                    DbCellValue::Select(Some(ref id)) if !id.trim().is_empty() => {
                        if let Some(lane) = lanes
                            .iter_mut()
                            .find(|l| l.key == *id || l.label.eq_ignore_ascii_case(id))
                        {
                            lane.rows.push(row.clone());
                        } else {
                            adhoc.entry(id.clone()).or_default().push(row.clone());
                        }
                    }
                    DbCellValue::Text(ref s) if !s.trim().is_empty() => {
                        if let Some(lane) = lanes
                            .iter_mut()
                            .find(|l| l.key == *s || l.label.eq_ignore_ascii_case(s))
                        {
                            lane.rows.push(row.clone());
                        } else {
                            adhoc.entry(s.clone()).or_default().push(row.clone());
                        }
                    }
                    _ => no_status_rows.push(row.clone()),
                }
            }

            for (key, adhoc_rows) in adhoc {
                lanes.push(DatabaseRowGroup {
                    label: key.clone(),
                    key,
                    rows: adhoc_rows,
                });
            }

            if !hide_empty {
                lanes.push(DatabaseRowGroup {
                    key: "__no_status__".to_string(),
                    label: "No Status".to_string(),
                    rows: no_status_rows,
                });
            } else {
                lanes.retain(|g| !g.rows.is_empty());
                if !no_status_rows.is_empty() {
                    lanes.push(DatabaseRowGroup {
                        key: "__no_status__".to_string(),
                        label: "No Status".to_string(),
                        rows: no_status_rows,
                    });
                }
            }

            lanes
        }
        DbColumnType::MultiSelect { options } => {
            let mut lanes: Vec<DatabaseRowGroup> = options
                .iter()
                .map(|opt| DatabaseRowGroup {
                    key: opt.id.clone(),
                    label: opt.label.clone(),
                    rows: Vec::new(),
                })
                .collect();
            if direction == SortDirection::Desc {
                lanes.reverse();
            }
            let mut no_status_rows = Vec::new();
            let mut adhoc: BTreeMap<String, Vec<DbRow>> = BTreeMap::new();

            for row in rows {
                let cell = effective_cell(row, column);
                match cell {
                    DbCellValue::MultiSelect(ref ids) if !ids.is_empty() => {
                        let mut seen = HashSet::new();
                        for id in ids {
                            if !seen.insert(id.as_str()) {
                                continue;
                            }
                            if let Some(lane) = lanes
                                .iter_mut()
                                .find(|l| l.key == *id || l.label.eq_ignore_ascii_case(id))
                            {
                                lane.rows.push(row.clone());
                            } else {
                                adhoc.entry(id.clone()).or_default().push(row.clone());
                            }
                        }
                    }
                    _ => no_status_rows.push(row.clone()),
                }
            }

            for (key, adhoc_rows) in adhoc {
                lanes.push(DatabaseRowGroup {
                    label: key.clone(),
                    key,
                    rows: adhoc_rows,
                });
            }

            if !hide_empty {
                lanes.push(DatabaseRowGroup {
                    key: "__no_status__".to_string(),
                    label: "No Status".to_string(),
                    rows: no_status_rows,
                });
            } else {
                lanes.retain(|g| !g.rows.is_empty());
                if !no_status_rows.is_empty() {
                    lanes.push(DatabaseRowGroup {
                        key: "__no_status__".to_string(),
                        label: "No Status".to_string(),
                        rows: no_status_rows,
                    });
                }
            }

            lanes
        }
        DbColumnType::Checkbox => {
            let mut unchecked = Vec::new();
            let mut checked = Vec::new();
            let mut empty = Vec::new();

            for row in rows {
                match effective_cell(row, column) {
                    DbCellValue::Checkbox(true) => checked.push(row.clone()),
                    DbCellValue::Checkbox(false) => unchecked.push(row.clone()),
                    _ => empty.push(row.clone()),
                }
            }

            let mut lanes = match direction {
                SortDirection::Asc => vec![
                    DatabaseRowGroup {
                        key: "false".to_string(),
                        label: "Unchecked".to_string(),
                        rows: unchecked,
                    },
                    DatabaseRowGroup {
                        key: "true".to_string(),
                        label: "Checked".to_string(),
                        rows: checked,
                    },
                ],
                SortDirection::Desc => vec![
                    DatabaseRowGroup {
                        key: "true".to_string(),
                        label: "Checked".to_string(),
                        rows: checked,
                    },
                    DatabaseRowGroup {
                        key: "false".to_string(),
                        label: "Unchecked".to_string(),
                        rows: unchecked,
                    },
                ],
            };

            if !empty.is_empty() || (kanban_mode && !hide_empty) {
                lanes.push(DatabaseRowGroup {
                    key: "__no_status__".to_string(),
                    label: "No Status".to_string(),
                    rows: empty,
                });
            }

            if hide_empty {
                lanes.retain(|g| !g.rows.is_empty());
            }

            lanes
        }
        _ => {
            let mut map: BTreeMap<String, (String, Vec<DbRow>)> = BTreeMap::new();
            let mut empty_rows = Vec::new();

            for row in rows {
                let cell = effective_cell(row, column);
                let bucket = match cell {
                    DbCellValue::Empty => None,
                    DbCellValue::Text(s) if !s.trim().is_empty() => Some((s.clone(), s)),
                    DbCellValue::RichText(spans) => {
                        let s = spans_to_text(&spans);
                        if s.trim().is_empty() {
                            None
                        } else {
                            Some((s.clone(), s))
                        }
                    }
                    DbCellValue::Number(n) => {
                        let s = format_number(n, &column.column_type);
                        Some((s.clone(), s))
                    }
                    DbCellValue::Progress(p) => {
                        let s = format!("{p}%");
                        Some((s.clone(), s))
                    }
                    DbCellValue::Date { start, .. } if !start.trim().is_empty() => {
                        let key = parse_date(&start)
                            .map(|d| d.date_naive().format("%Y-%m-%d").to_string())
                            .unwrap_or_else(|| start.trim().to_string());
                        Some((key.clone(), key))
                    }
                    DbCellValue::Timestamp(dt) => {
                        let key = dt.date_naive().format("%Y-%m-%d").to_string();
                        Some((key.clone(), key))
                    }
                    DbCellValue::Link { url, title } if !url.trim().is_empty() => {
                        let label = title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| url.clone());
                        Some((url, label))
                    }
                    DbCellValue::Image { blob_hash, alt } if !blob_hash.trim().is_empty() => {
                        let label = if alt.trim().is_empty() {
                            blob_hash.clone()
                        } else {
                            alt
                        };
                        Some((blob_hash, label))
                    }
                    _ => None,
                };

                if let Some((key, label)) = bucket {
                    map.entry(key)
                        .or_insert_with(|| (label, Vec::new()))
                        .1
                        .push(row.clone());
                } else {
                    empty_rows.push(row.clone());
                }
            }

            let mut groups: Vec<DatabaseRowGroup> = map
                .into_iter()
                .map(|(key, (label, rows))| DatabaseRowGroup { key, label, rows })
                .collect();

            if direction == SortDirection::Desc {
                groups.reverse();
            }

            if !empty_rows.is_empty() || (kanban_mode && !hide_empty) {
                groups.push(DatabaseRowGroup {
                    key: if kanban_mode {
                        "__no_status__".to_string()
                    } else {
                        "__empty__".to_string()
                    },
                    label: if kanban_mode {
                        "No Status".to_string()
                    } else {
                        "Empty".to_string()
                    },
                    rows: empty_rows,
                });
            }

            if hide_empty {
                groups.retain(|g| !g.rows.is_empty());
            }

            groups
        }
    }
}

fn build_calendar_groups(
    rows: &[DbRow],
    date_col: Option<&DbColumn>,
    direction: SortDirection,
    first_day_of_week: u8,
) -> (Vec<DatabaseRowGroup>, Vec<CalendarWeek>) {
    let mut dated: BTreeMap<NaiveDate, Vec<DbRow>> = BTreeMap::new();
    let mut undated: Vec<DbRow> = Vec::new();

    for row in rows {
        let parsed = date_col.and_then(|col| match effective_cell(row, col) {
            DbCellValue::Date { start, .. } => parse_date(&start).map(ParsedDate::date_naive),
            DbCellValue::Timestamp(dt) => Some(dt.date_naive()),
            DbCellValue::Text(s) => parse_date(&s).map(ParsedDate::date_naive),
            _ => None,
        });

        if let Some(day) = parsed {
            dated.entry(day).or_default().push(row.clone());
        } else {
            undated.push(row.clone());
        }
    }

    let mut week_starts: BTreeSet<NaiveDate> = BTreeSet::new();
    for day in dated.keys() {
        week_starts.insert(week_start_date(*day, first_day_of_week));
    }

    let mut calendar_weeks: Vec<CalendarWeek> = week_starts
        .into_iter()
        .map(|ws| CalendarWeek {
            week_start: ws.format("%Y-%m-%d").to_string(),
            days: (0..7)
                .map(|i| (ws + Duration::days(i)).format("%Y-%m-%d").to_string())
                .collect(),
        })
        .collect();

    let mut groups: Vec<DatabaseRowGroup> = dated
        .into_iter()
        .map(|(day, day_rows)| {
            let iso = day.format("%Y-%m-%d").to_string();
            DatabaseRowGroup {
                key: iso.clone(),
                label: iso,
                rows: day_rows,
            }
        })
        .collect();

    if direction == SortDirection::Desc {
        groups.reverse();
        calendar_weeks.reverse();
    }

    if !undated.is_empty() {
        groups.push(DatabaseRowGroup {
            key: "__no_date__".to_string(),
            label: "No Date".to_string(),
            rows: undated,
        });
    }

    (groups, calendar_weeks)
}

/// Evaluate a database view's filters, free-text search, multi-key sorts, and view grouping
/// (using Sunday `0` as the default `first_day_of_week`).
#[must_use]
pub fn query_database_view(
    db: &DatabaseModel,
    view_id: &str,
    search_text: Option<&str>,
    now: DateTime<Utc>,
) -> DatabaseQueryResult {
    query_database_view_with_options(db, view_id, search_text, now, &DatabaseQueryOptions::default())
}

/// Evaluate a database view with explicit [`DatabaseQueryOptions`] (such as `first_day_of_week`).
#[must_use]
pub fn query_database_view_with_options(
    db: &DatabaseModel,
    view_id: &str,
    search_text: Option<&str>,
    now: DateTime<Utc>,
    options: &DatabaseQueryOptions,
) -> DatabaseQueryResult {
    let view = resolve_view(db, view_id);
    let col_map: HashMap<&str, &DbColumn> =
        db.columns.iter().map(|c| (c.id.as_str(), c)).collect();
    let hidden: HashSet<&str> = view.hidden_column_ids.iter().map(String::as_str).collect();
    let visible_column_ids: Vec<String> = db
        .columns
        .iter()
        .filter(|c| !hidden.contains(c.id.as_str()))
        .map(|c| c.id.clone())
        .collect();

    let mut matched_rows: Vec<DbRow> = db
        .rows
        .iter()
        .filter(|row| {
            let filters_ok = view.filters.iter().all(|f| {
                let col = col_map.get(f.column_id.as_str()).copied();
                let cell = match col {
                    Some(c) => effective_cell(row, c),
                    None => row.cells.get(&f.column_id).cloned().unwrap_or_default(),
                };
                let eval_val = cell_to_eval_value(&cell, col);
                matches_value(
                    &eval_val,
                    f.method,
                    f.value.as_ref(),
                    now,
                    options.first_day_of_week,
                )
            });
            if !filters_ok {
                return false;
            }
            if let Some(q) = search_text {
                row_matches_search(row, &db.columns, q)
            } else {
                true
            }
        })
        .cloned()
        .collect();

    sort_rows(&mut matched_rows, &view.sorts, &col_map);
    let total_rows = matched_rows.len();

    let mut calendar_weeks = Vec::new();
    let groups = match view.kind {
        DbViewKind::Kanban => {
            let (group_col, dir, hide_empty) = if let Some(gb) = &view.group_by {
                (
                    col_map.get(gb.column_id.as_str()).copied(),
                    gb.direction,
                    gb.hide_empty,
                )
            } else {
                let fallback = db
                    .columns
                    .iter()
                    .find(|c| matches!(c.column_type, DbColumnType::Select { .. }))
                    .or_else(|| {
                        db.columns
                            .iter()
                            .find(|c| matches!(c.column_type, DbColumnType::Checkbox))
                    })
                    .or_else(|| {
                        db.columns
                            .iter()
                            .find(|c| matches!(c.column_type, DbColumnType::MultiSelect { .. }))
                    });
                (fallback, SortDirection::Asc, false)
            };

            if let Some(col) = group_col {
                group_rows_by_column(&matched_rows, col, dir, hide_empty, true)
            } else {
                vec![DatabaseRowGroup {
                    key: "all".to_string(),
                    label: "All".to_string(),
                    rows: matched_rows,
                }]
            }
        }
        DbViewKind::Calendar => {
            let date_col = view
                .date_column_id
                .as_deref()
                .and_then(|id| col_map.get(id).copied())
                .or_else(|| {
                    db.columns
                        .iter()
                        .find(|c| matches!(c.column_type, DbColumnType::Date))
                })
                .or_else(|| {
                    db.columns.iter().find(|c| {
                        matches!(
                            c.column_type,
                            DbColumnType::CreatedTime | DbColumnType::UpdatedTime
                        )
                    })
                });
            let dir = view
                .group_by
                .as_ref()
                .map_or(SortDirection::Asc, |g| g.direction);
            let (groups, weeks) =
                build_calendar_groups(&matched_rows, date_col, dir, options.first_day_of_week);
            calendar_weeks = weeks;
            groups
        }
        DbViewKind::Table | DbViewKind::Gallery | DbViewKind::List => {
            if let Some(gb) = &view.group_by
                && let Some(col) = col_map.get(gb.column_id.as_str()).copied()
            {
                group_rows_by_column(&matched_rows, col, gb.direction, gb.hide_empty, false)
            } else {
                vec![DatabaseRowGroup {
                    key: "all".to_string(),
                    label: "All".to_string(),
                    rows: matched_rows,
                }]
            }
        }
    };

    DatabaseQueryResult {
        database_id: db.id.clone(),
        view_id: view.id,
        view_kind: view.kind,
        visible_column_ids,
        groups,
        calendar_weeks,
        total_rows,
    }
}

fn format_number(n: f64, col_type: &DbColumnType) -> String {
    let base = if (n - n.trunc()).abs() < 1e-9 {
        format!("{:.0}", n)
    } else {
        format!("{n:.2}")
    };
    match col_type {
        DbColumnType::Number {
            format: NumberFormat::Percent,
        } => format!("{base}%"),
        DbColumnType::Number {
            format: NumberFormat::Currency(code),
        } => format!("{code} {base}"),
        _ => base,
    }
}

fn extract_block_title(block: &Block) -> Option<String> {
    match &block.kind {
        BlockKind::Divider => None,
        BlockKind::Latex { equation } => {
            let t = spans_to_text(&block.content);
            if !t.trim().is_empty() {
                Some(t.trim().to_string())
            } else if !equation.trim().is_empty() {
                Some(equation.trim().to_string())
            } else {
                None
            }
        }
        BlockKind::Image { caption, blob_hash, .. } => {
            if !caption.trim().is_empty() {
                Some(caption.trim().to_string())
            } else {
                Some(blob_hash.clone())
            }
        }
        BlockKind::Attachment { filename, .. } => Some(filename.clone()),
        BlockKind::Bookmark { title, url, .. } | BlockKind::EmbedWeb { title, url, .. } => {
            if !title.trim().is_empty() {
                Some(title.trim().to_string())
            } else {
                Some(url.clone())
            }
        }
        _ => {
            let text = spans_to_text(&block.content);
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
    }
}

fn detect_priority_hint(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    if lower.contains("[high]")
        || lower.contains("!high")
        || lower.contains("#high")
        || lower.contains("[p1]")
    {
        Some("high")
    } else if lower.contains("[medium]")
        || lower.contains("!medium")
        || lower.contains("#medium")
        || lower.contains("[p2]")
    {
        Some("medium")
    } else if lower.contains("[low]")
        || lower.contains("!low")
        || lower.contains("#low")
        || lower.contains("[p3]")
    {
        Some("low")
    } else {
        None
    }
}

/// Convert selected Page blocks (such as a Todo list, outline, or paragraphs) into a structured
/// [`DatabaseModel`] pre-configured with `Title`, `Status` (Select), `Done` (Checkbox),
/// `Priority` (Select), and `Due Date` (Date) columns plus `Table`, `Kanban`, and `Calendar` views.
#[must_use]
pub fn blocks_to_database(blocks: &[Block], title: &str) -> DatabaseModel {
    let now = Utc::now();
    let db_id = new_id();

    let title_col_id = "col-title".to_string();
    let status_col_id = "col-status".to_string();
    let done_col_id = "col-done".to_string();
    let priority_col_id = "col-priority".to_string();
    let due_date_col_id = "col-due-date".to_string();

    let columns = vec![
        DbColumn {
            id: title_col_id.clone(),
            name: "Title".to_string(),
            column_type: DbColumnType::Title,
            width: 280.0,
        },
        DbColumn {
            id: status_col_id.clone(),
            name: "Status".to_string(),
            column_type: DbColumnType::Select {
                options: vec![
                    SelectOption {
                        id: "todo".to_string(),
                        label: "To Do".to_string(),
                        color: "sky".to_string(),
                    },
                    SelectOption {
                        id: "in_progress".to_string(),
                        label: "In Progress".to_string(),
                        color: "tangerine".to_string(),
                    },
                    SelectOption {
                        id: "done".to_string(),
                        label: "Done".to_string(),
                        color: "grass".to_string(),
                    },
                ],
            },
            width: 150.0,
        },
        DbColumn {
            id: done_col_id.clone(),
            name: "Done".to_string(),
            column_type: DbColumnType::Checkbox,
            width: 90.0,
        },
        DbColumn {
            id: priority_col_id.clone(),
            name: "Priority".to_string(),
            column_type: DbColumnType::Select {
                options: vec![
                    SelectOption {
                        id: "high".to_string(),
                        label: "High".to_string(),
                        color: "tomato".to_string(),
                    },
                    SelectOption {
                        id: "medium".to_string(),
                        label: "Medium".to_string(),
                        color: "lemon".to_string(),
                    },
                    SelectOption {
                        id: "low".to_string(),
                        label: "Low".to_string(),
                        color: "teal".to_string(),
                    },
                ],
            },
            width: 130.0,
        },
        DbColumn {
            id: due_date_col_id.clone(),
            name: "Due Date".to_string(),
            column_type: DbColumnType::Date,
            width: 150.0,
        },
    ];

    let mut rows = Vec::new();
    for block in blocks {
        let Some(row_title) = extract_block_title(block) else {
            continue;
        };

        let checked = matches!(block.kind, BlockKind::TodoList { checked: true, .. });
        let status_opt = if checked { "done" } else { "todo" };
        let priority_opt = detect_priority_hint(&row_title).map(ToString::to_string);
        let date_ref = block
            .content
            .iter()
            .find_map(|s| s.marks.date_ref.clone());

        let mut cells = HashMap::new();
        cells.insert(title_col_id.clone(), DbCellValue::Text(row_title));
        cells.insert(
            status_col_id.clone(),
            DbCellValue::Select(Some(status_opt.to_string())),
        );
        cells.insert(done_col_id.clone(), DbCellValue::Checkbox(checked));
        cells.insert(priority_col_id.clone(), DbCellValue::Select(priority_opt));
        if let Some(date) = date_ref {
            cells.insert(
                due_date_col_id.clone(),
                DbCellValue::Date {
                    start: date,
                    end: None,
                    include_time: false,
                },
            );
        } else {
            cells.insert(due_date_col_id.clone(), DbCellValue::Empty);
        }

        rows.push(DbRow {
            id: new_id(),
            doc_id: None,
            cells,
            order: rows.len() as i64,
            created_at: block.created_at,
            updated_at: block.updated_at,
        });
    }

    let table_view_id = "view-table".to_string();
    let kanban_view_id = "view-kanban".to_string();
    let calendar_view_id = "view-calendar".to_string();

    let views = vec![
        DbView {
            id: table_view_id.clone(),
            name: "Table".to_string(),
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
            name: "Kanban".to_string(),
            kind: DbViewKind::Kanban,
            filters: Vec::new(),
            sorts: Vec::new(),
            group_by: Some(DbGroupBy {
                column_id: status_col_id,
                direction: SortDirection::Asc,
                hide_empty: false,
            }),
            hidden_column_ids: Vec::new(),
            column_widths: BTreeMap::new(),
            date_column_id: None,
            cover_column_id: None,
        },
        DbView {
            id: calendar_view_id,
            name: "Calendar".to_string(),
            kind: DbViewKind::Calendar,
            filters: Vec::new(),
            sorts: Vec::new(),
            group_by: None,
            hidden_column_ids: Vec::new(),
            column_widths: BTreeMap::new(),
            date_column_id: Some(due_date_col_id),
            cover_column_id: None,
        },
    ];

    DatabaseModel {
        id: db_id,
        workspace_id: String::new(),
        doc_id: String::new(),
        title: title.to_string(),
        columns,
        rows,
        views,
        active_view_id: table_view_id,
        created_at: now,
        updated_at: now,
    }
}

/// Convert a [`DatabaseModel`] back into structured Page [`Block`]s (an optional H2 heading for
/// the database title followed by `TodoList` or `BulletedList` items preserving row fields).
#[must_use]
pub fn database_to_blocks(db: &DatabaseModel) -> Vec<Block> {
    let mut blocks = Vec::new();

    if !db.title.trim().is_empty() {
        blocks.push(Block {
            id: new_id(),
            parent_id: None,
            kind: BlockKind::Heading {
                level: 2,
                collapsed: false,
            },
            content: vec![RichTextSpan::plain(db.title.trim())],
            children: Vec::new(),
            created_at: db.created_at,
            updated_at: db.updated_at,
        });
    }

    let title_col = db
        .columns
        .iter()
        .find(|c| matches!(c.column_type, DbColumnType::Title))
        .or_else(|| {
            db.columns
                .iter()
                .find(|c| matches!(c.column_type, DbColumnType::Text))
        });

    let checkbox_col = db
        .columns
        .iter()
        .find(|c| matches!(c.column_type, DbColumnType::Checkbox));

    let status_col = db.columns.iter().find(|c| {
        matches!(c.column_type, DbColumnType::Select { .. })
            && c.name.eq_ignore_ascii_case("status")
    });

    let mut ordered_rows = db.rows.clone();
    ordered_rows.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| a.created_at.cmp(&b.created_at))
            .then_with(|| a.id.cmp(&b.id))
    });

    for row in ordered_rows {
        let mut spans = Vec::new();

        let title_text = title_col
            .map(|c| match effective_cell(&row, c) {
                DbCellValue::Text(s) => s,
                DbCellValue::RichText(rs) => spans_to_text(&rs),
                other => cell_searchable_text(&other, Some(c)),
            })
            .unwrap_or_default();

        if !title_text.is_empty() {
            spans.push(RichTextSpan::plain(title_text));
        }

        // Determine whether this row should render as a TodoList or BulletedList
        let is_todo_db = checkbox_col.is_some() || status_col.is_some();
        let checked = if let Some(cb) = checkbox_col {
            matches!(effective_cell(&row, cb), DbCellValue::Checkbox(true))
        } else if let Some(st) = status_col {
            match effective_cell(&row, st) {
                DbCellValue::Select(Some(id)) => {
                    id.eq_ignore_ascii_case("done")
                        || option_label(st, &id)
                            .is_some_and(|l| l.eq_ignore_ascii_case("done"))
                }
                _ => false,
            }
        } else {
            false
        };

        // Append extra non-empty column metadata cleanly as rich text spans
        for col in &db.columns {
            if title_col.is_some_and(|t| t.id == col.id) {
                continue;
            }
            if checkbox_col.is_some_and(|c| c.id == col.id) {
                continue;
            }
            if matches!(
                col.column_type,
                DbColumnType::CreatedTime | DbColumnType::UpdatedTime
            ) {
                continue;
            }

            let cell = effective_cell(&row, col);
            match cell {
                DbCellValue::Empty => {}
                DbCellValue::Select(None) => {}
                DbCellValue::Select(Some(ref id)) => {
                    let lbl = option_label(col, id).unwrap_or_else(|| id.clone());
                    // Skip redundant default Status when implied by TodoList checkbox state
                    if status_col.is_some_and(|s| s.id == col.id)
                        && ((checked && lbl.eq_ignore_ascii_case("done"))
                            || (!checked && lbl.eq_ignore_ascii_case("to do")))
                    {
                        continue;
                    }
                    if !spans.is_empty() {
                        spans.push(RichTextSpan::plain(" "));
                    }
                    spans.push(RichTextSpan {
                        text: format!("[{}: {}]", col.name, lbl),
                        marks: TextMarks {
                            code: true,
                            ..TextMarks::default()
                        },
                    });
                }
                DbCellValue::MultiSelect(ref ids) if !ids.is_empty() => {
                    let labels: Vec<String> = ids
                        .iter()
                        .map(|id| option_label(col, id).unwrap_or_else(|| id.clone()))
                        .collect();
                    if !spans.is_empty() {
                        spans.push(RichTextSpan::plain(" "));
                    }
                    spans.push(RichTextSpan {
                        text: format!("[{}: {}]", col.name, labels.join(", ")),
                        marks: TextMarks {
                            code: true,
                            ..TextMarks::default()
                        },
                    });
                }
                DbCellValue::Date { ref start, .. } if !start.trim().is_empty() => {
                    if !spans.is_empty() {
                        spans.push(RichTextSpan::plain(" "));
                    }
                    spans.push(RichTextSpan {
                        text: format!("@{start}"),
                        marks: TextMarks {
                            date_ref: Some(start.clone()),
                            ..TextMarks::default()
                        },
                    });
                }
                DbCellValue::Number(n) => {
                    if !spans.is_empty() {
                        spans.push(RichTextSpan::plain(" "));
                    }
                    spans.push(RichTextSpan::plain(format!(
                        "({}: {})",
                        col.name,
                        format_number(n, &col.column_type)
                    )));
                }
                DbCellValue::Progress(p) => {
                    if !spans.is_empty() {
                        spans.push(RichTextSpan::plain(" "));
                    }
                    spans.push(RichTextSpan::plain(format!("({}: {p}%)", col.name)));
                }
                DbCellValue::Link { ref url, ref title } if !url.trim().is_empty() => {
                    if !spans.is_empty() {
                        spans.push(RichTextSpan::plain(" "));
                    }
                    let label = title
                        .as_deref()
                        .filter(|t| !t.trim().is_empty())
                        .unwrap_or(url);
                    spans.push(RichTextSpan {
                        text: label.to_string(),
                        marks: TextMarks {
                            link: Some(url.clone()),
                            ..TextMarks::default()
                        },
                    });
                }
                DbCellValue::Text(ref s) if !s.trim().is_empty() => {
                    if !spans.is_empty() {
                        spans.push(RichTextSpan::plain(" — "));
                    }
                    spans.push(RichTextSpan::plain(s.trim()));
                }
                DbCellValue::RichText(ref rs) if !rs.is_empty() => {
                    if !spans.is_empty() {
                        spans.push(RichTextSpan::plain(" — "));
                    }
                    spans.extend(rs.iter().cloned());
                }
                _ => {}
            }
        }

        let kind = if is_todo_db {
            BlockKind::TodoList {
                checked,
                collapsed: false,
            }
        } else {
            BlockKind::BulletedList { collapsed: false }
        };

        blocks.push(Block {
            id: new_id(),
            parent_id: None,
            kind,
            content: spans,
            children: Vec::new(),
            created_at: row.created_at,
            updated_at: row.updated_at,
        });
    }

    blocks
}
