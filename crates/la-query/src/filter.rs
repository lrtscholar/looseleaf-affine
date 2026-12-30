//! Unified predicate evaluation engine shared by smart Collections and Database views.
//!
//! Handles all 29 [`FilterMethod`] operators from `la-model`, including all 11 date
//! comparison and rolling calendar presets, set membership operators, equality/emptiness
//! predicates, and numeric/string comparisons.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use la_model::{FilterMethod, FilterValue};

/// Epsilon used for floating-point equality comparisons in numeric filters.
const FLOAT_EPSILON: f64 = 1e-9;

/// Parsed date value distinguishing calendar-day granularity from full UTC timestamps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParsedDate {
    /// Calendar date (`YYYY-MM-DD`) representing the full UTC day.
    DateOnly(NaiveDate),
    /// Exact instant in UTC.
    DateTime(DateTime<Utc>),
}

impl ParsedDate {
    /// Extract the calendar date in UTC.
    #[must_use]
    pub fn date_naive(self) -> NaiveDate {
        match self {
            Self::DateOnly(d) => d,
            Self::DateTime(dt) => dt.date_naive(),
        }
    }

    /// Lower bound instant (start of day `00:00:00Z` for `DateOnly`).
    #[must_use]
    pub fn start_utc(self) -> DateTime<Utc> {
        match self {
            Self::DateOnly(d) => d.and_time(NaiveTime::MIN).and_utc(),
            Self::DateTime(dt) => dt,
        }
    }

    /// Upper bound instant (end of day `23:59:59.999999999Z` for `DateOnly`).
    #[must_use]
    pub fn end_utc(self) -> DateTime<Utc> {
        match self {
            Self::DateOnly(d) => {
                let end_time =
                    NaiveTime::from_hms_nano_opt(23, 59, 59, 999_999_999).unwrap_or(NaiveTime::MIN);
                d.and_time(end_time).and_utc()
            }
            Self::DateTime(dt) => dt,
        }
    }
}

/// Parse an ISO 8601 date (`YYYY-MM-DD`), RFC 3339 timestamp, or naive ISO datetime string.
#[must_use]
pub fn parse_date(raw: &str) -> Option<ParsedDate> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        return Some(ParsedDate::DateOnly(date));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(ParsedDate::DateTime(dt.with_timezone(&Utc)));
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M",
    ] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            return Some(ParsedDate::DateTime(ndt.and_utc()));
        }
    }
    None
}

/// Compute the start calendar date of the week containing `date`, given `first_day_of_week`
/// (`0` = Sunday, `1` = Monday, ..., `6` = Saturday).
#[must_use]
pub fn week_start_date(date: NaiveDate, first_day_of_week: u8) -> NaiveDate {
    let dow = i64::from(date.weekday().num_days_from_sunday());
    let start_dow = i64::from(first_day_of_week % 7);
    let offset = (dow - start_dow + 7) % 7;
    date - Duration::days(offset)
}

/// Normalized typed value extracted from either a `Doc` field or a `DbRow` cell.
#[derive(Debug, Clone, PartialEq)]
pub enum EvalValue {
    Empty,
    Text(String),
    /// Single-select / enum value carrying its canonical ID and optional display label.
    Select {
        id: String,
        label: Option<String>,
    },
    Number(f64),
    Bool(bool),
    Date(ParsedDate),
    /// Multi-valued tag or multi-select set carrying `(id, optional label)` pairs.
    Set(Vec<(String, Option<String>)>),
}

impl EvalValue {
    /// Returns `true` if this value should be considered empty for `IsEmpty` / `IsNotEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Empty => true,
            Self::Text(s) => s.trim().is_empty(),
            Self::Select { id, .. } => id.trim().is_empty(),
            Self::Set(items) => items.is_empty(),
            Self::Number(_) | Self::Bool(_) | Self::Date(_) => false,
        }
    }

    fn as_date(&self) -> Option<ParsedDate> {
        match self {
            Self::Date(d) => Some(*d),
            Self::Text(s) => parse_date(s),
            _ => None,
        }
    }

    fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            Self::Text(s) => s.trim().parse::<f64>().ok(),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::Text(s) => parse_bool_str(s),
            _ => None,
        }
    }

    fn as_text_candidates(&self) -> Vec<String> {
        match self {
            Self::Empty => Vec::new(),
            Self::Text(s) => vec![s.clone()],
            Self::Select { id, label } => {
                let mut out = vec![id.clone()];
                if let Some(lbl) = label
                    && !lbl.is_empty()
                {
                    out.push(lbl.clone());
                }
                out
            }
            Self::Number(n) => vec![n.to_string()],
            Self::Bool(b) => vec![b.to_string()],
            Self::Date(d) => match d {
                ParsedDate::DateOnly(nd) => vec![nd.format("%Y-%m-%d").to_string()],
                ParsedDate::DateTime(dt) => {
                    vec![dt.to_rfc3339(), dt.date_naive().format("%Y-%m-%d").to_string()]
                }
            },
            Self::Set(items) => {
                let mut out = Vec::with_capacity(items.len());
                for (id, label) in items {
                    out.push(id.clone());
                    if let Some(lbl) = label
                        && !lbl.is_empty()
                    {
                        out.push(lbl.clone());
                    }
                }
                out
            }
        }
    }
}

fn parse_bool_str(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Some(true),
        "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

fn operand_as_string(operand: Option<&FilterValue>) -> Option<String> {
    match operand? {
        FilterValue::String(s) | FilterValue::Date(s) => Some(s.clone()),
        FilterValue::Number(n) => Some(n.to_string()),
        FilterValue::Bool(b) => Some(b.to_string()),
        FilterValue::Strings(xs) => xs.first().cloned(),
        FilterValue::DateRange { start, .. } => Some(start.clone()),
    }
}

fn operand_as_strings(operand: Option<&FilterValue>) -> Vec<String> {
    match operand {
        Some(FilterValue::Strings(xs)) => xs.clone(),
        Some(FilterValue::String(s) | FilterValue::Date(s)) => vec![s.clone()],
        Some(FilterValue::Number(n)) => vec![n.to_string()],
        Some(FilterValue::Bool(b)) => vec![b.to_string()],
        Some(FilterValue::DateRange { start, end }) => vec![start.clone(), end.clone()],
        None => Vec::new(),
    }
}

fn operand_as_number(operand: Option<&FilterValue>) -> Option<f64> {
    match operand? {
        FilterValue::Number(n) => Some(*n),
        FilterValue::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn operand_as_bool(operand: Option<&FilterValue>) -> Option<bool> {
    match operand? {
        FilterValue::Bool(b) => Some(*b),
        FilterValue::String(s) => parse_bool_str(s),
        _ => None,
    }
}

fn operand_as_date(operand: Option<&FilterValue>) -> Option<ParsedDate> {
    match operand? {
        FilterValue::Date(s) | FilterValue::String(s) => parse_date(s),
        _ => None,
    }
}

fn operand_as_date_range(operand: Option<&FilterValue>) -> Option<(ParsedDate, ParsedDate)> {
    match operand? {
        FilterValue::DateRange { start, end } => Some((parse_date(start)?, parse_date(end)?)),
        FilterValue::Strings(xs) if xs.len() >= 2 => {
            Some((parse_date(&xs[0])?, parse_date(&xs[1])?))
        }
        _ => None,
    }
}

fn set_contains_item(val: &EvalValue, needle: &str) -> bool {
    match val {
        EvalValue::Set(items) => items.iter().any(|(id, label)| {
            id == needle
                || id.eq_ignore_ascii_case(needle)
                || label
                    .as_deref()
                    .is_some_and(|l| l == needle || l.eq_ignore_ascii_case(needle))
        }),
        EvalValue::Select { id, label } => {
            id == needle
                || id.eq_ignore_ascii_case(needle)
                || label
                    .as_deref()
                    .is_some_and(|l| l == needle || l.eq_ignore_ascii_case(needle))
        }
        EvalValue::Text(s) => s == needle || s.eq_ignore_ascii_case(needle),
        EvalValue::Empty | EvalValue::Number(_) | EvalValue::Bool(_) | EvalValue::Date(_) => false,
    }
}

fn eval_rolling_days(val: ParsedDate, now: DateTime<Utc>, days: i64) -> bool {
    match val {
        ParsedDate::DateTime(dt) => {
            let cutoff = now - Duration::days(days);
            dt >= cutoff && dt <= now
        }
        ParsedDate::DateOnly(d) => {
            let today = now.date_naive();
            d <= today && d > today - Duration::days(days)
        }
    }
}

fn eval_date_eq(val: ParsedDate, target: ParsedDate) -> bool {
    match (val, target) {
        (ParsedDate::DateOnly(a), ParsedDate::DateOnly(b)) => a == b,
        (ParsedDate::DateOnly(a), ParsedDate::DateTime(b)) => a == b.date_naive(),
        (ParsedDate::DateTime(a), ParsedDate::DateOnly(b)) => a.date_naive() == b,
        (ParsedDate::DateTime(a), ParsedDate::DateTime(b)) => a == b,
    }
}

fn eval_is(val: &EvalValue, operand: Option<&FilterValue>) -> bool {
    match val {
        EvalValue::Empty => match operand {
            None => true,
            Some(FilterValue::String(s)) => s.trim().is_empty(),
            Some(FilterValue::Strings(xs)) => xs.is_empty(),
            _ => false,
        },
        EvalValue::Bool(b) => operand_as_bool(operand).is_some_and(|expected| *b == expected),
        EvalValue::Number(n) => {
            operand_as_number(operand).is_some_and(|expected| (*n - expected).abs() < FLOAT_EPSILON)
        }
        EvalValue::Date(d) => {
            operand_as_date(operand).is_some_and(|target| eval_date_eq(*d, target))
        }
        EvalValue::Select { id, label } => operand_as_string(operand).is_some_and(|expected| {
            let exp_lower = expected.to_lowercase();
            id.to_lowercase() == exp_lower
                || label
                    .as_deref()
                    .is_some_and(|l| l.to_lowercase() == exp_lower)
        }),
        EvalValue::Text(s) => {
            operand_as_string(operand).is_some_and(|expected| s.to_lowercase() == expected.to_lowercase())
        }
        EvalValue::Set(items) => {
            let expected = operand_as_strings(operand);
            if expected.len() != items.len() {
                return false;
            }
            expected.iter().all(|e| set_contains_item(val, e))
        }
    }
}

fn eval_numeric_or_ordered<FNum, FDate, FStr>(
    val: &EvalValue,
    operand: Option<&FilterValue>,
    cmp_num: FNum,
    cmp_date: FDate,
    cmp_str: FStr,
) -> bool
where
    FNum: FnOnce(f64, f64) -> bool,
    FDate: FnOnce(ParsedDate, ParsedDate) -> bool,
    FStr: FnOnce(&str, &str) -> bool,
{
    if let (Some(a), Some(b)) = (val.as_number(), operand_as_number(operand)) {
        return cmp_num(a, b);
    }
    if let (Some(a), Some(b)) = (val.as_date(), operand_as_date(operand)) {
        return cmp_date(a, b);
    }
    if let (EvalValue::Text(a), Some(b)) = (val, operand_as_string(operand)) {
        return cmp_str(&a.to_lowercase(), &b.to_lowercase());
    }
    false
}

/// Evaluate a single [`FilterMethod`] predicate against a normalized [`EvalValue`].
///
/// `first_day_of_week` follows `0` = Sunday, `1` = Monday, ..., `6` = Saturday (used by
/// [`FilterMethod::ThisWeek`]).
#[must_use]
pub fn matches_value(
    val: &EvalValue,
    method: FilterMethod,
    operand: Option<&FilterValue>,
    now: DateTime<Utc>,
    first_day_of_week: u8,
) -> bool {
    match method {
        // ---------------------------------------------------------------------
        // Date comparisons & rolling presets (11)
        // ---------------------------------------------------------------------
        FilterMethod::After => {
            let (Some(v), Some(target)) = (val.as_date(), operand_as_date(operand)) else {
                return false;
            };
            match target {
                ParsedDate::DateOnly(td) => v.date_naive() > td,
                ParsedDate::DateTime(tdt) => v.start_utc() > tdt,
            }
        }
        FilterMethod::Before => {
            let (Some(v), Some(target)) = (val.as_date(), operand_as_date(operand)) else {
                return false;
            };
            match target {
                ParsedDate::DateOnly(td) => v.date_naive() < td,
                ParsedDate::DateTime(tdt) => v.end_utc() < tdt,
            }
        }
        FilterMethod::Between => {
            let (Some(v), Some((start, end))) = (val.as_date(), operand_as_date_range(operand))
            else {
                return false;
            };
            let lo = start.start_utc();
            let hi = end.end_utc();
            if lo > hi {
                return false;
            }
            match v {
                ParsedDate::DateTime(dt) => dt >= lo && dt <= hi,
                ParsedDate::DateOnly(d) => d >= start.date_naive() && d <= end.date_naive(),
            }
        }
        FilterMethod::Last3Days => val
            .as_date()
            .is_some_and(|v| eval_rolling_days(v, now, 3)),
        FilterMethod::Last7Days => val
            .as_date()
            .is_some_and(|v| eval_rolling_days(v, now, 7)),
        FilterMethod::Last15Days => val
            .as_date()
            .is_some_and(|v| eval_rolling_days(v, now, 15)),
        FilterMethod::Last30Days => val
            .as_date()
            .is_some_and(|v| eval_rolling_days(v, now, 30)),
        FilterMethod::ThisWeek => val.as_date().is_some_and(|v| {
            let start = week_start_date(now.date_naive(), first_day_of_week);
            let end = start + Duration::days(6);
            let d = v.date_naive();
            d >= start && d <= end
        }),
        FilterMethod::ThisMonth => val.as_date().is_some_and(|v| {
            let today = now.date_naive();
            let d = v.date_naive();
            d.year() == today.year() && d.month() == today.month()
        }),
        FilterMethod::ThisQuarter => val.as_date().is_some_and(|v| {
            let today = now.date_naive();
            let d = v.date_naive();
            d.year() == today.year() && (d.month() - 1) / 3 == (today.month() - 1) / 3
        }),
        FilterMethod::ThisYear => val.as_date().is_some_and(|v| {
            let today = now.date_naive();
            v.date_naive().year() == today.year()
        }),

        // ---------------------------------------------------------------------
        // Set / tag / multi-select membership (4)
        // ---------------------------------------------------------------------
        FilterMethod::IncludeAll => {
            let needles = operand_as_strings(operand);
            needles.iter().all(|n| set_contains_item(val, n))
        }
        FilterMethod::IncludeAnyOf => {
            let needles = operand_as_strings(operand);
            needles.iter().any(|n| set_contains_item(val, n))
        }
        FilterMethod::NotIncludeAll => {
            let needles = operand_as_strings(operand);
            !needles.iter().all(|n| set_contains_item(val, n))
        }
        FilterMethod::NotIncludeAnyOf => {
            let needles = operand_as_strings(operand);
            !needles.iter().any(|n| set_contains_item(val, n))
        }

        // ---------------------------------------------------------------------
        // Equality & emptiness (4)
        // ---------------------------------------------------------------------
        FilterMethod::Is => eval_is(val, operand),
        FilterMethod::IsNot => !eval_is(val, operand),
        FilterMethod::IsEmpty => val.is_empty(),
        FilterMethod::IsNotEmpty => !val.is_empty(),

        // ---------------------------------------------------------------------
        // Numeric & string comparisons (10)
        // ---------------------------------------------------------------------
        FilterMethod::Eq => {
            if let (Some(a), Some(b)) = (val.as_number(), operand_as_number(operand)) {
                (a - b).abs() < FLOAT_EPSILON
            } else if let (Some(a), Some(b)) = (val.as_date(), operand_as_date(operand)) {
                eval_date_eq(a, b)
            } else if let (Some(a), Some(b)) = (val.as_bool(), operand_as_bool(operand)) {
                a == b
            } else if !val.is_empty() {
                eval_is(val, operand)
            } else {
                false
            }
        }
        FilterMethod::Neq => {
            if let (Some(a), Some(b)) = (val.as_number(), operand_as_number(operand)) {
                (a - b).abs() >= FLOAT_EPSILON
            } else if let (Some(a), Some(b)) = (val.as_date(), operand_as_date(operand)) {
                !eval_date_eq(a, b)
            } else if let (Some(a), Some(b)) = (val.as_bool(), operand_as_bool(operand)) {
                a != b
            } else if !val.is_empty() {
                !eval_is(val, operand)
            } else {
                false
            }
        }
        FilterMethod::Gt => eval_numeric_or_ordered(
            val,
            operand,
            |a, b| a > b + FLOAT_EPSILON,
            |a, b| a.start_utc() > b.end_utc(),
            |a, b| a > b,
        ),
        FilterMethod::Lt => eval_numeric_or_ordered(
            val,
            operand,
            |a, b| a < b - FLOAT_EPSILON,
            |a, b| a.end_utc() < b.start_utc(),
            |a, b| a < b,
        ),
        FilterMethod::Gte => eval_numeric_or_ordered(
            val,
            operand,
            |a, b| a >= b - FLOAT_EPSILON,
            |a, b| a.end_utc() >= b.start_utc(),
            |a, b| a >= b,
        ),
        FilterMethod::Lte => eval_numeric_or_ordered(
            val,
            operand,
            |a, b| a <= b + FLOAT_EPSILON,
            |a, b| a.start_utc() <= b.end_utc(),
            |a, b| a <= b,
        ),
        FilterMethod::Contains => {
            let Some(needle) = operand_as_string(operand) else {
                return false;
            };
            let needle_lower = needle.to_lowercase();
            val.as_text_candidates()
                .iter()
                .any(|c| c.to_lowercase().contains(&needle_lower))
        }
        FilterMethod::NotContains => {
            let Some(needle) = operand_as_string(operand) else {
                return true;
            };
            let needle_lower = needle.to_lowercase();
            !val.as_text_candidates()
                .iter()
                .any(|c| c.to_lowercase().contains(&needle_lower))
        }
        FilterMethod::StartsWith => {
            let Some(prefix) = operand_as_string(operand) else {
                return false;
            };
            let prefix_lower = prefix.to_lowercase();
            val.as_text_candidates()
                .iter()
                .any(|c| c.to_lowercase().starts_with(&prefix_lower))
        }
        FilterMethod::EndsWith => {
            let Some(suffix) = operand_as_string(operand) else {
                return false;
            };
            let suffix_lower = suffix.to_lowercase();
            val.as_text_candidates()
                .iter()
                .any(|c| c.to_lowercase().ends_with(&suffix_lower))
        }
    }
}
