//! Smart Collection rules evaluator, All-Docs sorter, and grouper.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, Utc};
use la_model::{
    BlockKind, Collection, CollectionRule, CustomPropertyValue, Doc, DocGroup, DocId, DocMode,
    DocSummary, EvaluatedCollection, FilterValue, GroupByParams, OrderByParams, PaperStock,
    RuleField, SortDirection,
};

use crate::filter::{EvalValue, ParsedDate, matches_value, parse_date};

/// Evaluation context carrying corpus-derived metadata and calendar preferences.
#[derive(Debug, Clone)]
pub struct RuleEvalContext {
    /// Set of `DocId`s that have at least one inbound `@doc` or `EmbedDoc` link from another doc.
    pub backlinked_doc_ids: HashSet<DocId>,
    /// Calendar week start (`0` = Sunday, `1` = Monday, ..., `6` = Saturday).
    /// Defaults to `1` (ISO 8601 Monday) for `ThisWeek` rules.
    pub first_day_of_week: u8,
}

impl Default for RuleEvalContext {
    fn default() -> Self {
        Self {
            backlinked_doc_ids: HashSet::new(),
            first_day_of_week: 1,
        }
    }
}

impl RuleEvalContext {
    /// Build context from a slice of workspace documents by indexing inbound backlinks.
    #[must_use]
    pub fn from_docs(docs: &[Doc]) -> Self {
        let mut backlinked = HashSet::new();
        for doc in docs {
            if doc.meta.trashed {
                continue;
            }
            for block in doc.blocks.values() {
                if let BlockKind::EmbedDoc { target_doc_id, .. } = &block.kind
                    && target_doc_id != &doc.id
                {
                    backlinked.insert(target_doc_id.clone());
                }
                for span in &block.content {
                    if let Some(target_doc_id) = &span.marks.doc_ref
                        && target_doc_id != &doc.id
                    {
                        backlinked.insert(target_doc_id.clone());
                    }
                }
            }
        }
        Self {
            backlinked_doc_ids: backlinked,
            first_day_of_week: 1,
        }
    }

    /// Override `first_day_of_week` (`0` = Sunday .. `6` = Saturday).
    #[must_use]
    pub const fn with_first_day_of_week(mut self, first_day_of_week: u8) -> Self {
        self.first_day_of_week = first_day_of_week % 7;
        self
    }

    /// Returns `true` if `doc_id` has at least one incoming link in this context.
    #[must_use]
    pub fn has_backlinks(&self, doc_id: &str) -> bool {
        self.backlinked_doc_ids.contains(doc_id)
    }
}

/// A grouped slice of borrowed [`Doc`] references returned by [`group_docs`].
#[derive(Debug, Clone, PartialEq)]
pub struct DocRefGroup<'a> {
    pub key: String,
    pub label: String,
    pub docs: Vec<&'a Doc>,
}

fn doc_mode_str(mode: DocMode) -> &'static str {
    match mode {
        DocMode::Page => "page",
        DocMode::Edgeless => "edgeless",
    }
}

fn paper_stock_str(stock: PaperStock) -> &'static str {
    match stock {
        PaperStock::Paper => "paper",
        PaperStock::Card => "card",
        PaperStock::Slip => "slip",
        PaperStock::IndexCard => "index-card",
        PaperStock::Graph => "graph",
        PaperStock::DotGrid => "dot-grid",
        PaperStock::Check => "check",
        PaperStock::Ledger => "ledger",
        PaperStock::Pad => "pad",
        PaperStock::Kraft => "kraft",
        PaperStock::Napkin => "napkin",
        PaperStock::StickyYellow => "sticky-yellow",
        PaperStock::StickyGreen => "sticky-green",
        PaperStock::StickyOrange => "sticky-orange",
        PaperStock::StickyPink => "sticky-pink",
        PaperStock::StickyBlue => "sticky-blue",
        PaperStock::Photo => "photo",
        PaperStock::Parchment => "parchment",
        PaperStock::Receipt => "receipt",
    }
}

fn custom_prop_to_eval(value: &CustomPropertyValue) -> EvalValue {
    match value {
        CustomPropertyValue::Text(s) => EvalValue::Text(s.clone()),
        CustomPropertyValue::Number(n) => EvalValue::Number(*n),
        CustomPropertyValue::Checkbox(b) => EvalValue::Bool(*b),
        CustomPropertyValue::Date(s) => {
            parse_date(s).map_or_else(|| EvalValue::Text(s.clone()), EvalValue::Date)
        }
        CustomPropertyValue::Tags(tags) => {
            EvalValue::Set(tags.iter().map(|t| (t.clone(), None)).collect())
        }
    }
}

fn extract_system_alias(
    doc: &Doc,
    property_id: &str,
    operand: Option<&FilterValue>,
    ctx: &RuleEvalContext,
) -> Option<EvalValue> {
    match property_id {
        "title" => Some(EvalValue::Text(doc.meta.title.clone())),
        "tags" => Some(EvalValue::Set(
            doc.meta.tags.iter().map(|t| (t.clone(), None)).collect(),
        )),
        "docPrimaryMode" | "primaryMode" | "mode" => Some(EvalValue::Select {
            id: doc_mode_str(doc.meta.primary_mode).to_string(),
            label: Some(match doc.meta.primary_mode {
                DocMode::Page => "Page".to_string(),
                DocMode::Edgeless => "Edgeless".to_string(),
            }),
        }),
        "journal" | "isJournal" => Some(EvalValue::Bool(doc.meta.is_journal)),
        "journalDate" => Some(match &doc.meta.journal_date {
            Some(raw) => parse_date(raw).map_or_else(|| EvalValue::Text(raw.clone()), EvalValue::Date),
            None => EvalValue::Empty,
        }),
        "template" | "isTemplate" => Some(EvalValue::Bool(doc.meta.is_template)),
        "favorite" => Some(EvalValue::Bool(doc.meta.favorite)),
        "trash" | "trashed" => Some(EvalValue::Bool(doc.meta.trashed)),
        "createdAt" => Some(EvalValue::Date(ParsedDate::DateTime(doc.meta.created_at))),
        "updatedAt" => Some(EvalValue::Date(ParsedDate::DateTime(doc.meta.updated_at))),
        "folderId" => Some(match &doc.meta.folder_id {
            Some(id) if !id.is_empty() => EvalValue::Select {
                id: id.clone(),
                label: None,
            },
            _ => EvalValue::Empty,
        }),
        "fullWidth" => Some(EvalValue::Bool(doc.meta.full_width.unwrap_or(false))),
        "pageWidth" => {
            let is_full = doc.meta.full_width.unwrap_or(false);
            if matches!(operand, Some(FilterValue::Bool(_))) {
                Some(EvalValue::Bool(is_full))
            } else {
                Some(EvalValue::Select {
                    id: if is_full {
                        "fullWidth".to_string()
                    } else {
                        "standard".to_string()
                    },
                    label: Some(if is_full {
                        "full".to_string()
                    } else {
                        "normal".to_string()
                    }),
                })
            }
        }
        "paperStock" | "edgelessTheme" => Some(match doc.meta.paper_stock {
            Some(stock) => EvalValue::Select {
                id: paper_stock_str(stock).to_string(),
                label: None,
            },
            None => EvalValue::Empty,
        }),
        "hasBacklinks" => Some(EvalValue::Bool(ctx.has_backlinks(&doc.id))),
        _ => None,
    }
}

fn extract_field_value(
    doc: &Doc,
    field: &RuleField,
    operand: Option<&FilterValue>,
    ctx: &RuleEvalContext,
) -> EvalValue {
    match field {
        RuleField::Title => EvalValue::Text(doc.meta.title.clone()),
        RuleField::Tags => EvalValue::Set(doc.meta.tags.iter().map(|t| (t.clone(), None)).collect()),
        RuleField::PrimaryMode => EvalValue::Select {
            id: doc_mode_str(doc.meta.primary_mode).to_string(),
            label: Some(match doc.meta.primary_mode {
                DocMode::Page => "Page".to_string(),
                DocMode::Edgeless => "Edgeless".to_string(),
            }),
        },
        RuleField::CreatedAt => EvalValue::Date(ParsedDate::DateTime(doc.meta.created_at)),
        RuleField::UpdatedAt => EvalValue::Date(ParsedDate::DateTime(doc.meta.updated_at)),
        RuleField::Favorite => EvalValue::Bool(doc.meta.favorite),
        RuleField::FolderId => match &doc.meta.folder_id {
            Some(id) if !id.is_empty() => EvalValue::Select {
                id: id.clone(),
                label: None,
            },
            _ => EvalValue::Empty,
        },
        RuleField::IsJournal => EvalValue::Bool(doc.meta.is_journal),
        RuleField::JournalDate => match &doc.meta.journal_date {
            Some(raw) => {
                parse_date(raw).map_or_else(|| EvalValue::Text(raw.clone()), EvalValue::Date)
            }
            None => EvalValue::Empty,
        },
        RuleField::HasBacklinks => EvalValue::Bool(ctx.has_backlinks(&doc.id)),
        RuleField::CustomProperty { property_id } => {
            if let Some(prop) = doc.meta.properties.get(property_id) {
                custom_prop_to_eval(prop)
            } else if let Some(sys) = extract_system_alias(doc, property_id, operand, ctx) {
                sys
            } else {
                EvalValue::Empty
            }
        }
    }
}

fn rule_explicitly_filters_trash(rule: &CollectionRule) -> bool {
    matches!(
        &rule.field,
        RuleField::CustomProperty { property_id }
            if property_id == "trash" || property_id == "trashed"
    )
}

/// Evaluate a single [`CollectionRule`] against a [`Doc`] using default evaluation context.
#[must_use]
pub fn matches_rule(doc: &Doc, rule: &CollectionRule, now: DateTime<Utc>) -> bool {
    matches_rule_with_context(doc, rule, now, &RuleEvalContext::default())
}

/// Evaluate a single [`CollectionRule`] against a [`Doc`] with explicit corpus context.
#[must_use]
pub fn matches_rule_with_context(
    doc: &Doc,
    rule: &CollectionRule,
    now: DateTime<Utc>,
    ctx: &RuleEvalContext,
) -> bool {
    let val = extract_field_value(doc, &rule.field, rule.value.as_ref(), ctx);
    matches_value(
        &val,
        rule.method,
        rule.value.as_ref(),
        now,
        ctx.first_day_of_week,
    )
}

/// Evaluate a smart [`Collection`] against `docs`, returning references to matching documents.
///
/// Combines manually pinned `collection.allow_list` entries with documents matching
/// `collection.rules` (AND when `collection.match_all` is `true`, OR when `false`).
/// Trashed documents are excluded unless a rule explicitly filters on `"trash"` / `"trashed"`.
/// Applies `collection.order_by` when present.
#[must_use]
pub fn evaluate_collection<'a>(
    docs: &'a [Doc],
    collection: &Collection,
    now: DateTime<Utc>,
) -> Vec<&'a Doc> {
    let ctx = RuleEvalContext::from_docs(docs);
    evaluate_collection_with_context(docs, collection, now, &ctx)
}

/// Evaluate a smart [`Collection`] with an explicit [`RuleEvalContext`].
#[must_use]
pub fn evaluate_collection_with_context<'a>(
    docs: &'a [Doc],
    collection: &Collection,
    now: DateTime<Utc>,
    ctx: &RuleEvalContext,
) -> Vec<&'a Doc> {
    let allow_set: HashSet<&str> = collection.allow_list.iter().map(String::as_str).collect();
    let allows_trash = collection.rules.iter().any(rule_explicitly_filters_trash);

    let mut matched: Vec<&'a Doc> = docs
        .iter()
        .filter(|doc| {
            if doc.meta.trashed && !allows_trash {
                return false;
            }
            if allow_set.contains(doc.id.as_str()) {
                return true;
            }
            if collection.rules.is_empty() {
                return false;
            }
            if collection.match_all {
                collection
                    .rules
                    .iter()
                    .all(|rule| matches_rule_with_context(doc, rule, now, ctx))
            } else {
                collection
                    .rules
                    .iter()
                    .any(|rule| matches_rule_with_context(doc, rule, now, ctx))
            }
        })
        .collect();

    if let Some(order_by) = &collection.order_by {
        matched = sort_docs_with_context(&matched, order_by, ctx);
    }

    matched
}

/// Evaluate a smart [`Collection`] into the wire-ready [`EvaluatedCollection`] payload
/// (applying rules, ordering, grouping, and converting documents into [`DocSummary`]).
#[must_use]
pub fn evaluate_collection_view(
    docs: &[Doc],
    collection: &Collection,
    now: DateTime<Utc>,
) -> EvaluatedCollection {
    let ctx = RuleEvalContext::from_docs(docs);
    let matched = evaluate_collection_with_context(docs, collection, now, &ctx);
    let total_docs = matched.len();

    let groups = if let Some(group_by) = &collection.group_by {
        group_docs_with_context(&matched, group_by, &ctx)
            .into_iter()
            .map(|g| DocGroup {
                key: g.key,
                label: g.label,
                docs: g.docs.into_iter().map(doc_to_summary).collect(),
            })
            .collect()
    } else {
        vec![DocGroup {
            key: "all".to_string(),
            label: "All".to_string(),
            docs: matched.into_iter().map(doc_to_summary).collect(),
        }]
    };

    EvaluatedCollection {
        collection_id: collection.id.clone(),
        groups,
        total_docs,
    }
}

/// Convert a full [`Doc`] into a lightweight [`DocSummary`] for sidebar, collection, and list views.
#[must_use]
pub fn doc_to_summary(doc: &Doc) -> DocSummary {
    let mut text_parts = Vec::new();
    let mut visited = HashSet::new();

    for root_id in &doc.root_block_ids {
        collect_block_text(doc, root_id, &mut text_parts, &mut visited);
    }
    if text_parts.is_empty() {
        for block in doc.blocks.values() {
            let line = spans_plain_text(&block.content);
            if !line.trim().is_empty() {
                text_parts.push(line);
            }
        }
    }

    let full_text = text_parts.join(" ");
    let word_count = full_text.split_whitespace().count() as u32;
    let excerpt = truncate_chars(&full_text, 160);

    DocSummary {
        id: doc.id.clone(),
        workspace_id: doc.workspace_id.clone(),
        title: doc.meta.title.clone(),
        icon: doc.meta.icon.clone(),
        primary_mode: doc.meta.primary_mode,
        tags: doc.meta.tags.clone(),
        folder_id: doc.meta.folder_id.clone(),
        favorite: doc.meta.favorite,
        is_template: doc.meta.is_template,
        is_journal: doc.meta.is_journal,
        journal_date: doc.meta.journal_date.clone(),
        trashed: doc.meta.trashed,
        trashed_at: doc.meta.trashed_at,
        excerpt,
        word_count,
        block_count: doc.blocks.len() as u32,
        element_count: doc.elements.len() as u32,
        created_at: doc.meta.created_at,
        updated_at: doc.meta.updated_at,
    }
}

fn collect_block_text(
    doc: &Doc,
    block_id: &str,
    out: &mut Vec<String>,
    visited: &mut HashSet<String>,
) {
    if !visited.insert(block_id.to_string()) {
        return;
    }
    if let Some(block) = doc.blocks.get(block_id) {
        let line = spans_plain_text(&block.content);
        if !line.trim().is_empty() {
            out.push(line);
        }
        for child_id in &block.children {
            collect_block_text(doc, child_id, out, visited);
        }
    }
}

fn spans_plain_text(spans: &[la_model::RichTextSpan]) -> String {
    let mut s = String::new();
    for span in spans {
        s.push_str(&span.text);
    }
    s
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{}…", prefix.trim_end())
}

#[derive(Debug, Clone)]
enum SortKey {
    Empty,
    Bool(bool),
    Number(f64),
    Timestamp(DateTime<Utc>),
    Text(String),
}

fn extract_sort_key(doc: &Doc, field: &RuleField, ctx: &RuleEvalContext) -> SortKey {
    match extract_field_value(doc, field, None, ctx) {
        EvalValue::Empty => SortKey::Empty,
        EvalValue::Bool(b) => SortKey::Bool(b),
        EvalValue::Number(n) => SortKey::Number(n),
        EvalValue::Date(d) => SortKey::Timestamp(d.start_utc()),
        EvalValue::Text(s) => {
            if s.trim().is_empty() {
                SortKey::Empty
            } else {
                SortKey::Text(s.to_lowercase())
            }
        }
        EvalValue::Select { id, .. } => {
            if id.trim().is_empty() {
                SortKey::Empty
            } else {
                SortKey::Text(id.to_lowercase())
            }
        }
        EvalValue::Set(items) => {
            if items.is_empty() {
                SortKey::Empty
            } else {
                let mut sorted: Vec<String> = items.into_iter().map(|(id, _)| id.to_lowercase()).collect();
                sorted.sort();
                SortKey::Text(sorted.join(","))
            }
        }
    }
}

fn compare_sort_keys(a: &SortKey, b: &SortKey, direction: SortDirection) -> Ordering {
    match (a, b) {
        (SortKey::Empty, SortKey::Empty) => Ordering::Equal,
        // Always place empty/missing values at the end for clean All Docs UX.
        (SortKey::Empty, _) => Ordering::Greater,
        (_, SortKey::Empty) => Ordering::Less,
        _ => {
            let ord = match (a, b) {
                (SortKey::Bool(x), SortKey::Bool(y)) => x.cmp(y),
                (SortKey::Number(x), SortKey::Number(y)) => x.total_cmp(y),
                (SortKey::Timestamp(x), SortKey::Timestamp(y)) => x.cmp(y),
                (SortKey::Text(x), SortKey::Text(y)) => x.cmp(y),
                _ => Ordering::Equal,
            };
            match direction {
                SortDirection::Asc => ord,
                SortDirection::Desc => ord.reverse(),
            }
        }
    }
}

/// Deterministically sort documents by [`OrderByParams`] for All Docs and Collection views.
#[must_use]
pub fn sort_docs<'a>(docs: &[&'a Doc], order_by: &OrderByParams) -> Vec<&'a Doc> {
    sort_docs_with_context(docs, order_by, &RuleEvalContext::default())
}

/// Deterministically sort documents by [`OrderByParams`] with corpus context (for `HasBacklinks`).
#[must_use]
pub fn sort_docs_with_context<'a>(
    docs: &[&'a Doc],
    order_by: &OrderByParams,
    ctx: &RuleEvalContext,
) -> Vec<&'a Doc> {
    let mut result = docs.to_vec();
    result.sort_by(|a, b| {
        let ka = extract_sort_key(a, &order_by.field, ctx);
        let kb = extract_sort_key(b, &order_by.field, ctx);
        compare_sort_keys(&ka, &kb, order_by.direction)
            .then_with(|| a.meta.title.to_lowercase().cmp(&b.meta.title.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    result
}

fn doc_group_buckets(doc: &Doc, field: &RuleField, ctx: &RuleEvalContext) -> Vec<(String, String)> {
    match field {
        RuleField::Title => {
            let first = doc
                .meta
                .title
                .trim()
                .chars()
                .next()
                .filter(|c| c.is_ascii_alphabetic())
                .map(|c| c.to_ascii_uppercase().to_string())
                .unwrap_or_else(|| "#".to_string());
            vec![(first.clone(), first)]
        }
        RuleField::Tags => {
            if doc.meta.tags.is_empty() {
                vec![("__untagged__".to_string(), "Untagged".to_string())]
            } else {
                let mut seen = HashSet::new();
                doc.meta
                    .tags
                    .iter()
                    .filter(|t| seen.insert((*t).clone()))
                    .map(|t| (t.clone(), t.clone()))
                    .collect()
            }
        }
        RuleField::PrimaryMode => match doc.meta.primary_mode {
            DocMode::Page => vec![("page".to_string(), "Page".to_string())],
            DocMode::Edgeless => vec![("edgeless".to_string(), "Edgeless".to_string())],
        },
        RuleField::CreatedAt => {
            let key = doc.meta.created_at.format("%Y-%m").to_string();
            vec![(key.clone(), key)]
        }
        RuleField::UpdatedAt => {
            let key = doc.meta.updated_at.format("%Y-%m").to_string();
            vec![(key.clone(), key)]
        }
        RuleField::Favorite => {
            if doc.meta.favorite {
                vec![("true".to_string(), "Favorites".to_string())]
            } else {
                vec![("false".to_string(), "Other".to_string())]
            }
        }
        RuleField::FolderId => match &doc.meta.folder_id {
            Some(id) if !id.is_empty() => vec![(id.clone(), id.clone())],
            _ => vec![("__none__".to_string(), "No Folder".to_string())],
        },
        RuleField::IsJournal => {
            if doc.meta.is_journal {
                vec![("true".to_string(), "Journals".to_string())]
            } else {
                vec![("false".to_string(), "Documents".to_string())]
            }
        }
        RuleField::JournalDate => match &doc.meta.journal_date {
            Some(raw) if !raw.trim().is_empty() => {
                let key = parse_date(raw)
                    .map(|d| d.date_naive().format("%Y-%m").to_string())
                    .unwrap_or_else(|| raw.trim().to_string());
                vec![(key.clone(), key)]
            }
            _ => vec![("__no_date__".to_string(), "No Date".to_string())],
        },
        RuleField::HasBacklinks => {
            if ctx.has_backlinks(&doc.id) {
                vec![("true".to_string(), "Linked".to_string())]
            } else {
                vec![("false".to_string(), "Unlinked".to_string())]
            }
        }
        RuleField::CustomProperty { property_id } => {
            match extract_field_value(doc, field, None, ctx) {
                EvalValue::Empty => vec![("__empty__".to_string(), "Empty".to_string())],
                EvalValue::Text(s) if s.trim().is_empty() => {
                    vec![("__empty__".to_string(), "Empty".to_string())]
                }
                EvalValue::Text(s) => vec![(s.clone(), s)],
                EvalValue::Select { id, label } => {
                    let lbl = label.unwrap_or_else(|| id.clone());
                    vec![(id, lbl)]
                }
                EvalValue::Number(n) => {
                    let s = n.to_string();
                    vec![(s.clone(), s)]
                }
                EvalValue::Bool(b) => {
                    if property_id == "template" || property_id == "isTemplate" {
                        if b {
                            vec![("true".to_string(), "Templates".to_string())]
                        } else {
                            vec![("false".to_string(), "Documents".to_string())]
                        }
                    } else if b {
                        vec![("true".to_string(), "True".to_string())]
                    } else {
                        vec![("false".to_string(), "False".to_string())]
                    }
                }
                EvalValue::Date(d) => {
                    let key = d.date_naive().format("%Y-%m").to_string();
                    vec![(key.clone(), key)]
                }
                EvalValue::Set(items) => {
                    if items.is_empty() {
                        vec![("__empty__".to_string(), "Empty".to_string())]
                    } else {
                        items
                            .into_iter()
                            .map(|(id, label)| (id.clone(), label.unwrap_or(id)))
                            .collect()
                    }
                }
            }
        }
    }
}

fn is_fallback_group_key(key: &str) -> bool {
    matches!(key, "__none__" | "__untagged__" | "__no_date__" | "__empty__")
}

/// Group documents by [`GroupByParams`] for All Docs and Collection views.
#[must_use]
pub fn group_docs<'a>(docs: &[&'a Doc], group_by: &GroupByParams) -> Vec<DocRefGroup<'a>> {
    group_docs_with_context(docs, group_by, &RuleEvalContext::default())
}

/// Group documents by [`GroupByParams`] with corpus context.
#[must_use]
pub fn group_docs_with_context<'a>(
    docs: &[&'a Doc],
    group_by: &GroupByParams,
    ctx: &RuleEvalContext,
) -> Vec<DocRefGroup<'a>> {
    let mut buckets: BTreeMap<String, (String, Vec<&'a Doc>)> = BTreeMap::new();

    for &doc in docs {
        for (key, label) in doc_group_buckets(doc, &group_by.field, ctx) {
            buckets
                .entry(key)
                .or_insert_with(|| (label, Vec::new()))
                .1
                .push(doc);
        }
    }

    let mut groups: Vec<DocRefGroup<'a>> = buckets
        .into_iter()
        .map(|(key, (label, docs))| DocRefGroup { key, label, docs })
        .collect();

    groups.sort_by(|a, b| {
        match (is_fallback_group_key(&a.key), is_fallback_group_key(&b.key)) {
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ => {
                let ord = a.key.to_lowercase().cmp(&b.key.to_lowercase());
                match group_by.direction {
                    SortDirection::Asc => ord,
                    SortDirection::Desc => ord.reverse(),
                }
            }
        }
    });

    groups
}
