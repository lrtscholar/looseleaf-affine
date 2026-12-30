//! 3-tier local Agent intent router, destructive Confirmation Gate, database verifier,
//! pencil margin reviewer, and offline transformation planners.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use chrono::{NaiveDate, Utc};
use la_model::{
    AgentActionHint, AiConfig, AiFeedbackEvent, BlockKind, Collection, CollectionRule,
    DatabaseModel, DbCellValue, DbColumnType, DetectedProvider, Doc, DocMode, ElementKind,
    FeedbackRating, FilterMethod, FilterValue, FollowUpChip, LocalComment, RuleField,
    StickyColor, VerificationSeverity, VerificationWarning, new_id,
};
use la_search::{
    cosine_int8, embed_and_quantize_local, extract_block_text, extract_spans_text,
    normalize_title_key, tokenize_terms,
};
use regex::Regex;

use crate::providers::{chat_completion_openai_compat, resolve_active_provider, run_async};

static DESTRUCTIVE_VERB_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(delete|trash|remove|clear|purge|empty|wipe|erase|destroy|drop)\b")
        .expect("valid destructive verb regex")
});

static DESTRUCTIVE_SCOPE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(all|every|everything|entire|workspace|docs|documents|notes|blocks|elements|trash|database|rows|pages|cards)\b",
    )
    .expect("valid destructive scope regex")
});

static DATE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(\d{4}-\d{2}-\d{2})\b").expect("valid date regex"));

static QUOTED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"["']([^"']{2,60})["']"#).expect("valid quoted regex"));

static LAST_DAYS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\blast\s+(\d+)\s+days?\b").expect("valid last N days regex")
});

static NUMBER_UNIT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(budget|cost|deadline|limit|target|max|min)\s*[:=is]*\s*\$?(\d+(?:\.\d+)?)")
        .expect("valid numeric claim regex")
});

/// A planned slide deck frame derived from document headings/blocks or prompt outline lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideDraft {
    pub title: String,
    pub body_lines: Vec<String>,
}

/// Grouping bucket used for sticky-to-kanban and sticky-to-frame organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickyBucket {
    pub key: String,
    pub label: String,
    pub status_id: String,
    pub element_ids: Vec<String>,
    pub texts: Vec<String>,
}

/// Check the destructive/bulk action Confirmation Gate before executing any agent mutation.
///
/// Returns `Some((reason, planned_actions))` if the prompt requests destructive bulk deletion
/// or clearing and `confirmed` is not `Some(true)`.
#[must_use]
pub fn check_destructive_gate(
    prompt: &str,
    confirmed: Option<bool>,
) -> Option<(String, Vec<String>)> {
    if confirmed == Some(true) {
        return None;
    }
    let trimmed = prompt.trim();
    let lower = trimmed.to_lowercase();
    let unconditional_purge =
        lower.contains("purge") || lower.contains("wipe") || lower.contains("empty trash");
    if unconditional_purge
        || (DESTRUCTIVE_VERB_RE.is_match(trimmed) && DESTRUCTIVE_SCOPE_RE.is_match(trimmed))
    {
        let reason = "This request performs a destructive or bulk delete/clear action. Confirm before Looseleaf modifies your workspace.".to_owned();
        let planned = vec![
            format!("Review target scope for: \"{trimmed}\""),
            "Apply bulk delete/clear only after explicit confirmation".to_owned(),
            "Keep document changes recoverable via Undo where supported".to_owned(),
        ];
        return Some((reason, planned));
    }
    None
}

/// 3-tier intent router:
/// 1. Explicit non-`Auto` `action_hint` wins immediately.
/// 2. Tier-0 deterministic keyword/regex rules handle all 8 workflows offline.
/// 3. Optional Tier-2 local LLM refinement when `Auto` is ambiguous and an OpenAI-compat endpoint is live.
#[must_use]
pub fn classify_intent(
    prompt: &str,
    hint: Option<AgentActionHint>,
    config: &AiConfig,
    providers: &[DetectedProvider],
) -> AgentActionHint {
    if let Some(h) = hint
        && h != AgentActionHint::Auto
    {
        return h;
    }

    if let Some(tier0) = classify_intent_deterministic(prompt) {
        return tier0;
    }

    if let Some((_, endpoint, model)) = resolve_active_provider(config, providers) {
        let ep = endpoint;
        let mdl = model;
        let pr = prompt.to_owned();
        let sys = "Classify the user request into exactly one token from: \
outlineToMindmap, outlineToSlides, stickiesToKanban, stickiesToFrames, \
nlToCollection, autoTagAndLink, verifyDatabase, marginReview.";
        if let Ok(reply) = run_async(async move {
            chat_completion_openai_compat(&ep, &mdl, sys, &pr, 0.0).await
        }) {
            let norm = reply.trim().to_lowercase();
            if norm.contains("outlinetomindmap") {
                return AgentActionHint::OutlineToMindmap;
            } else if norm.contains("outlinetoslides") {
                return AgentActionHint::OutlineToSlides;
            } else if norm.contains("stickiestokanban") {
                return AgentActionHint::StickiesToKanban;
            } else if norm.contains("stickiestoframes") {
                return AgentActionHint::StickiesToFrames;
            } else if norm.contains("nltocollection") {
                return AgentActionHint::NlToCollection;
            } else if norm.contains("autotagandlink") {
                return AgentActionHint::AutoTagAndLink;
            } else if norm.contains("verifydatabase") {
                return AgentActionHint::VerifyDatabase;
            } else if norm.contains("marginreview") {
                return AgentActionHint::MarginReview;
            }
        }
    }

    AgentActionHint::MarginReview
}

fn classify_intent_deterministic(prompt: &str) -> Option<AgentActionHint> {
    let lower = prompt.to_lowercase();
    if lower.contains("mindmap") || lower.contains("mind map") || lower.contains("diagram") {
        return Some(AgentActionHint::OutlineToMindmap);
    }
    if lower.contains("slide") || lower.contains("deck") || lower.contains("presentation") {
        return Some(AgentActionHint::OutlineToSlides);
    }
    if (lower.contains("stick") || lower.contains("note"))
        && (lower.contains("kanban") || lower.contains("board") || lower.contains("database"))
    {
        return Some(AgentActionHint::StickiesToKanban);
    }
    if lower.contains("kanban") || lower.contains("sticky") && lower.contains("task") {
        return Some(AgentActionHint::StickiesToKanban);
    }
    if (lower.contains("stick") || lower.contains("group"))
        && (lower.contains("frame") || lower.contains("cluster") || lower.contains("organize"))
    {
        return Some(AgentActionHint::StickiesToFrames);
    }
    if lower.contains("collection")
        || lower.contains("smart filter")
        || lower.contains("filter docs")
        || lower.contains("collect all")
    {
        return Some(AgentActionHint::NlToCollection);
    }
    if lower.contains("auto-tag")
        || lower.contains("autotag")
        || lower.contains("auto tag")
        || (lower.contains("tag") && lower.contains("link"))
        || lower.contains("cross-link")
        || lower.contains("wiki link")
    {
        return Some(AgentActionHint::AutoTagAndLink);
    }
    if lower.contains("verify")
        || lower.contains("audit")
        || lower.contains("validate")
        || lower.contains("check database")
        || lower.contains("bounds")
    {
        return Some(AgentActionHint::VerifyDatabase);
    }
    if lower.contains("review")
        || lower.contains("margin")
        || lower.contains("critique")
        || lower.contains("contradiction")
        || lower.contains("proofread")
    {
        return Some(AgentActionHint::MarginReview);
    }
    None
}

/// Extract an indented Markdown outline from a document's blocks (falling back to lines in `prompt`).
#[must_use]
pub fn build_outline_from_doc_or_prompt(doc: &Doc, prompt: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let title = if doc.meta.title.trim().is_empty() {
        "Document Outline"
    } else {
        doc.meta.title.trim()
    };

    let mut visited = HashSet::new();
    fn visit(
        doc: &Doc,
        block_id: &str,
        depth: usize,
        visited: &mut HashSet<String>,
        out: &mut Vec<String>,
    ) {
        if !visited.insert(block_id.to_owned()) {
            return;
        }
        let Some(blk) = doc.blocks.get(block_id) else {
            return;
        };
        let text = extract_block_text(blk);
        if !text.is_empty() {
            let effective_depth = match blk.kind {
                BlockKind::Heading { level, .. } => usize::from(level.saturating_sub(1)),
                _ => depth.max(1),
            };
            let indent = "  ".repeat(effective_depth.min(4));
            out.push(format!("{indent}- {text}"));
        }
        let child_depth = match blk.kind {
            BlockKind::Heading { level, .. } => usize::from(level),
            _ => depth + 1,
        };
        for child in &blk.children {
            visit(doc, child, child_depth, visited, out);
        }
    }

    for root_id in &doc.root_block_ids {
        visit(doc, root_id, 0, &mut visited, &mut lines);
    }
    for bid in doc.blocks.keys() {
        if !visited.contains(bid) {
            visit(doc, bid, 1, &mut visited, &mut lines);
        }
    }

    if lines.is_empty() {
        for raw in prompt.lines() {
            let t = raw.trim();
            if t.starts_with('-') || t.starts_with('*') || t.starts_with('#') {
                lines.push(raw.to_owned());
            }
        }
    }

    if lines.is_empty() {
        format!("- {title}\n  - Key Concepts\n  - Next Steps")
    } else {
        format!("- {title}\n{}", lines.join("\n"))
    }
}

/// Convert a document's headings and body blocks into presentation [`SlideDraft`] items.
#[must_use]
pub fn build_slides_from_doc_or_prompt(doc: &Doc, prompt: &str) -> Vec<SlideDraft> {
    let mut slides: Vec<SlideDraft> = Vec::new();
    let mut cur_title = if doc.meta.title.trim().is_empty() {
        "Overview".to_owned()
    } else {
        doc.meta.title.trim().to_owned()
    };
    let mut cur_lines: Vec<String> = Vec::new();

    for bid in &doc.root_block_ids {
        let Some(blk) = doc.blocks.get(bid) else {
            continue;
        };
        let text = extract_block_text(blk);
        if text.is_empty() {
            continue;
        }
        if matches!(blk.kind, BlockKind::Heading { .. }) {
            if !cur_lines.is_empty() || !slides.is_empty() {
                slides.push(SlideDraft {
                    title: cur_title,
                    body_lines: std::mem::take(&mut cur_lines),
                });
            }
            cur_title = text;
        } else {
            cur_lines.push(text);
        }
    }
    if !cur_lines.is_empty() || slides.is_empty() {
        slides.push(SlideDraft {
            title: cur_title,
            body_lines: cur_lines,
        });
    }

    // If the doc had only a single empty slide, parse bullet lines from the prompt.
    if slides.len() == 1 && slides[0].body_lines.is_empty() {
        let bullets: Vec<String> = prompt
            .lines()
            .filter_map(|line| {
                let t = line.trim();
                t.strip_prefix("- ")
                    .or_else(|| t.strip_prefix("* "))
                    .or_else(|| t.strip_prefix("# "))
                    .map(|s| s.trim().to_owned())
            })
            .filter(|s| !s.is_empty())
            .collect();
        if !bullets.is_empty() {
            slides = bullets
                .into_iter()
                .map(|title| SlideDraft {
                    title,
                    body_lines: Vec::new(),
                })
                .collect();
        } else {
            slides[0]
                .body_lines
                .push("Key points & takeaways".to_owned());
        }
    }

    slides
}

/// Group sticky notes on `doc` into Kanban status buckets (`To Do`, `In Progress`, `Done`).
#[must_use]
pub fn cluster_stickies_for_kanban(doc: &Doc) -> Vec<StickyBucket> {
    let mut todo_ids = Vec::new();
    let mut todo_texts = Vec::new();
    let mut wip_ids = Vec::new();
    let mut wip_texts = Vec::new();
    let mut done_ids = Vec::new();
    let mut done_texts = Vec::new();

    for elem in doc.elements.values() {
        if let ElementKind::StickyNote { text, color, .. } = &elem.kind {
            let clean = text.trim();
            if clean.is_empty() {
                continue;
            }
            let lower = clean.to_lowercase();
            let status = if lower.starts_with("done:")
                || lower.starts_with("[x]")
                || lower.contains("completed")
                || matches!(color, StickyColor::Green)
            {
                "done"
            } else if lower.starts_with("wip:")
                || lower.starts_with("in progress:")
                || lower.starts_with("doing:")
                || matches!(color, StickyColor::Orange | StickyColor::Pink)
            {
                "in-progress"
            } else {
                "todo"
            };
            match status {
                "done" => {
                    done_ids.push(elem.id.clone());
                    done_texts.push(clean.to_owned());
                }
                "in-progress" => {
                    wip_ids.push(elem.id.clone());
                    wip_texts.push(clean.to_owned());
                }
                _ => {
                    todo_ids.push(elem.id.clone());
                    todo_texts.push(clean.to_owned());
                }
            }
        }
    }

    // Fall back to TodoList blocks if there are no stickies yet.
    if todo_ids.is_empty() && wip_ids.is_empty() && done_ids.is_empty() {
        for bid in &doc.root_block_ids {
            if let Some(blk) = doc.blocks.get(bid)
                && let BlockKind::TodoList { checked, .. } = blk.kind
            {
                let txt = extract_spans_text(&blk.content);
                if txt.is_empty() {
                    continue;
                }
                if checked {
                    done_ids.push(blk.id.clone());
                    done_texts.push(txt);
                } else {
                    todo_ids.push(blk.id.clone());
                    todo_texts.push(txt);
                }
            }
        }
    }

    vec![
        StickyBucket {
            key: "todo".to_owned(),
            label: "To Do".to_owned(),
            status_id: "todo".to_owned(),
            element_ids: todo_ids,
            texts: todo_texts,
        },
        StickyBucket {
            key: "in-progress".to_owned(),
            label: "In Progress".to_owned(),
            status_id: "in-progress".to_owned(),
            element_ids: wip_ids,
            texts: wip_texts,
        },
        StickyBucket {
            key: "done".to_owned(),
            label: "Done".to_owned(),
            status_id: "done".to_owned(),
            element_ids: done_ids,
            texts: done_texts,
        },
    ]
}

/// Group sticky notes on `doc` by [`StickyColor`] for frame clustering.
#[must_use]
pub fn cluster_stickies_for_frames(doc: &Doc) -> Vec<StickyBucket> {
    let mut by_color: BTreeMap<&'static str, StickyBucket> = BTreeMap::new();
    for elem in doc.elements.values() {
        if let ElementKind::StickyNote { text, color, .. } = &elem.kind {
            let (key, label) = match color {
                StickyColor::Yellow => ("yellow", "Ideas & Brainstorm"),
                StickyColor::Green => ("green", "Action Items"),
                StickyColor::Orange => ("orange", "Priorities & Risks"),
                StickyColor::Pink => ("pink", "Questions & Follow-ups"),
                StickyColor::Blue => ("blue", "Research & Notes"),
            };
            let entry = by_color.entry(key).or_insert_with(|| StickyBucket {
                key: key.to_owned(),
                label: label.to_owned(),
                status_id: key.to_owned(),
                element_ids: Vec::new(),
                texts: Vec::new(),
            });
            entry.element_ids.push(elem.id.clone());
            entry.texts.push(text.trim().to_owned());
        }
    }
    by_color.into_values().collect()
}

/// Parse a natural-language collection prompt into a persistent smart [`Collection`].
#[must_use]
pub fn extract_collection_spec_from_nl(
    workspace_id: &str,
    prompt: &str,
    known_tags: &[String],
) -> Collection {
    let now = Utc::now();
    let lower = prompt.to_lowercase();
    let mut rules: Vec<CollectionRule> = Vec::new();
    let mut match_all = true;

    if lower.contains(" or ") || lower.contains("any of") {
        match_all = false;
    }

    if lower.contains("edgeless") || lower.contains("whiteboard") || lower.contains("canvas") {
        rules.push(CollectionRule {
            field: RuleField::PrimaryMode,
            method: FilterMethod::Is,
            value: Some(FilterValue::String("edgeless".to_owned())),
        });
    } else if lower.contains("page mode") || lower.contains("pages only") {
        rules.push(CollectionRule {
            field: RuleField::PrimaryMode,
            method: FilterMethod::Is,
            value: Some(FilterValue::String("page".to_owned())),
        });
    }

    if lower.contains("journal") || lower.contains("daily note") {
        rules.push(CollectionRule {
            field: RuleField::IsJournal,
            method: FilterMethod::Is,
            value: Some(FilterValue::Bool(true)),
        });
    }

    if lower.contains("favorite") || lower.contains("starred") || lower.contains("pinned") {
        rules.push(CollectionRule {
            field: RuleField::Favorite,
            method: FilterMethod::Is,
            value: Some(FilterValue::Bool(true)),
        });
    }

    if lower.contains("backlink") || lower.contains("linked") {
        rules.push(CollectionRule {
            field: RuleField::HasBacklinks,
            method: FilterMethod::Is,
            value: Some(FilterValue::Bool(true)),
        });
    }

    if let Some(caps) = LAST_DAYS_RE.captures(prompt)
        && let Ok(days) = caps[1].parse::<u32>()
    {
        let method = if days <= 3 {
            FilterMethod::Last3Days
        } else if days <= 7 {
            FilterMethod::Last7Days
        } else if days <= 15 {
            FilterMethod::Last15Days
        } else {
            FilterMethod::Last30Days
        };
        rules.push(CollectionRule {
            field: RuleField::UpdatedAt,
            method,
            value: None,
        });
    } else if lower.contains("this week") {
        rules.push(CollectionRule {
            field: RuleField::UpdatedAt,
            method: FilterMethod::ThisWeek,
            value: None,
        });
    } else if lower.contains("this month") {
        rules.push(CollectionRule {
            field: RuleField::UpdatedAt,
            method: FilterMethod::ThisMonth,
            value: None,
        });
    }

    let mut matched_tags: Vec<String> = Vec::new();
    for tag in known_tags {
        let t_low = tag.to_lowercase();
        if !t_low.is_empty() && lower.contains(&t_low) && !matched_tags.contains(tag) {
            matched_tags.push(tag.clone());
        }
    }
    if !matched_tags.is_empty() {
        rules.push(CollectionRule {
            field: RuleField::Tags,
            method: if match_all {
                FilterMethod::IncludeAll
            } else {
                FilterMethod::IncludeAnyOf
            },
            value: Some(FilterValue::Strings(matched_tags)),
        });
    }

    if let Some(caps) = QUOTED_RE.captures(prompt) {
        let phrase = caps[1].trim().to_owned();
        if !phrase.is_empty() {
            rules.push(CollectionRule {
                field: RuleField::Title,
                method: FilterMethod::Contains,
                value: Some(FilterValue::String(phrase)),
            });
        }
    } else if rules.is_empty() {
        // Use the most specific content keyword as a title filter fallback.
        let keyword = tokenize_terms(prompt)
            .into_iter()
            .find(|t| {
                !matches!(
                    t.as_str(),
                    "create"
                        | "build"
                        | "make"
                        | "smart"
                        | "collection"
                        | "filter"
                        | "docs"
                        | "doc"
                        | "documents"
                        | "notes"
                        | "all"
                        | "with"
                        | "for"
                        | "from"
                        | "that"
                        | "containing"
                        | "titled"
                        | "about"
                        | "tagged"
                        | "called"
                        | "named"
                )
            });
        if let Some(kw) = keyword {
            rules.push(CollectionRule {
                field: RuleField::Title,
                method: FilterMethod::Contains,
                value: Some(FilterValue::String(kw)),
            });
        }
    }

    let name = if let Some(caps) = QUOTED_RE.captures(prompt) {
        format!("Smart: {}", caps[1].trim())
    } else {
        let clean = prompt.trim();
        let short: String = clean.chars().take(42).collect();
        if clean.chars().count() > 42 {
            format!("{short}...")
        } else if short.is_empty() {
            "AI Smart Collection".to_owned()
        } else {
            short
        }
    };

    Collection {
        id: new_id(),
        workspace_id: workspace_id.to_owned(),
        name,
        icon: Some("sparkles".to_owned()),
        allow_list: Vec::new(),
        rules,
        match_all,
        group_by: None,
        order_by: None,
        created_at: now,
        updated_at: now,
    }
}

/// Suggest new tags and unlinked workspace document cross-references for `doc`.
///
/// Returns `(suggested_tags, linked_docs)` where each entry in `linked_docs` is `(target_doc_id, title)`.
#[must_use]
pub fn suggest_tags_and_links(
    doc: &Doc,
    workspace_tags: &[String],
    other_docs: &[(String, String)],
) -> (Vec<String>, Vec<(String, String)>) {
    let mut corpus = doc.meta.title.clone();
    for blk in doc.blocks.values() {
        corpus.push(' ');
        corpus.push_str(&extract_block_text(blk));
    }
    let corpus_lower = corpus.to_lowercase();
    let existing_tags: HashSet<String> = doc.meta.tags.iter().map(|t| t.to_lowercase()).collect();

    let mut new_tags = Vec::new();
    for tag in workspace_tags {
        let tl = tag.to_lowercase();
        if !tl.is_empty() && !existing_tags.contains(&tl) && corpus_lower.contains(&tl) {
            new_tags.push(tag.clone());
        }
    }

    // Topical heuristic tags when no workspace tag matched.
    for (kw, tag_name) in [
        ("architecture", "architecture"),
        ("design", "design"),
        ("roadmap", "roadmap"),
        ("sprint", "tasks"),
        ("crdt", "architecture"),
        ("meeting", "journal"),
    ] {
        if corpus_lower.contains(kw)
            && !existing_tags.contains(tag_name)
            && !new_tags.iter().any(|t| t.eq_ignore_ascii_case(tag_name))
        {
            new_tags.push(tag_name.to_owned());
        }
    }

    // Collect doc IDs / wiki targets already linked in `doc`.
    let existing_links = la_search::extract_doc_links(doc, &HashMap::new());
    let mut linked_ids: HashSet<String> = HashSet::new();
    let mut linked_titles: HashSet<String> = HashSet::new();
    for l in existing_links {
        if let Some(tid) = l.target_doc_id {
            linked_ids.insert(tid);
        }
        linked_titles.insert(normalize_title_key(&l.raw_target));
    }

    let mut to_link = Vec::new();
    for (other_id, other_title) in other_docs {
        if *other_id == doc.id {
            continue;
        }
        let title_trim = other_title.trim();
        let key = normalize_title_key(title_trim);
        if title_trim.chars().count() < 4
            || linked_ids.contains(other_id)
            || linked_titles.contains(&key)
        {
            continue;
        }
        if corpus_lower.contains(&key) {
            to_link.push((other_id.clone(), title_trim.to_owned()));
        }
    }

    (new_tags, to_link)
}

/// Deterministically verify a [`DatabaseModel`] for schema, bounds, overdue, and integrity issues.
#[must_use]
pub fn verify_database_model(db: &DatabaseModel, today: NaiveDate) -> Vec<VerificationWarning> {
    let mut warnings = Vec::new();
    let col_by_id: HashMap<&str, _> = db.columns.iter().map(|c| (c.id.as_str(), c)).collect();
    let title_col_id = db
        .columns
        .iter()
        .find(|c| matches!(c.column_type, DbColumnType::Title))
        .map(|c| c.id.as_str());
    let status_col_id = db
        .columns
        .iter()
        .find(|c| {
            let n = c.name.to_lowercase();
            n.contains("status") || n.contains("stage") || n.contains("state")
        })
        .map(|c| c.id.as_str());

    let mut seen_titles: HashMap<String, String> = HashMap::new();

    for row in &db.rows {
        let mut row_done = false;
        if let Some(scid) = status_col_id
            && let Some(val) = row.cells.get(scid)
        {
            match val {
                DbCellValue::Select(Some(opt_id)) => {
                    let label = col_by_id
                        .get(scid)
                        .and_then(|c| match &c.column_type {
                            DbColumnType::Select { options } => {
                                options.iter().find(|o| o.id == *opt_id).map(|o| o.label.as_str())
                            }
                            _ => None,
                        })
                        .unwrap_or(opt_id.as_str())
                        .to_lowercase();
                    if label.contains("done")
                        || label.contains("complete")
                        || label.contains("shipped")
                        || label.contains("closed")
                    {
                        row_done = true;
                    }
                }
                DbCellValue::Checkbox(true) => row_done = true,
                _ => {}
            }
        }
        // Also treat any checked checkbox column named "done" as completed.
        if !row_done {
            for col in &db.columns {
                if col.name.to_lowercase().contains("done")
                    && matches!(row.cells.get(&col.id), Some(DbCellValue::Checkbox(true)))
                {
                    row_done = true;
                }
            }
        }

        // 1. Empty or duplicate title check
        if let Some(tcid) = title_col_id {
            let title_text = match row.cells.get(tcid) {
                Some(DbCellValue::Text(s)) => s.trim().to_owned(),
                Some(DbCellValue::RichText(spans)) => extract_spans_text(spans),
                _ => String::new(),
            };
            if title_text.is_empty() {
                warnings.push(VerificationWarning {
                    id: new_id(),
                    severity: VerificationSeverity::Warning,
                    target_id: row.id.clone(),
                    field: col_by_id.get(tcid).map(|c| c.name.clone()),
                    message: format!("Row '{}' is missing a title.", row.id),
                    suggested_fix: Some("Enter a descriptive row title.".to_owned()),
                });
            } else {
                let norm = title_text.to_lowercase();
                if let Some(first_row) = seen_titles.get(&norm) {
                    warnings.push(VerificationWarning {
                        id: new_id(),
                        severity: VerificationSeverity::Info,
                        target_id: row.id.clone(),
                        field: col_by_id.get(tcid).map(|c| c.name.clone()),
                        message: format!(
                            "Duplicate title '{title_text}' (also in row '{first_row}')."
                        ),
                        suggested_fix: Some("Merge or rename duplicate rows.".to_owned()),
                    });
                } else {
                    seen_titles.insert(norm, row.id.clone());
                }
            }
        }

        // 2. Per-column bounds, option validity, negative budgets, and overdue checks
        for col in &db.columns {
            let Some(cell) = row.cells.get(&col.id) else {
                continue;
            };
            let col_lower = col.name.to_lowercase();
            match cell {
                DbCellValue::Progress(p) => {
                    if *p > 100 {
                        warnings.push(VerificationWarning {
                            id: new_id(),
                            severity: VerificationSeverity::Error,
                            target_id: row.id.clone(),
                            field: Some(col.name.clone()),
                            message: format!(
                                "Progress value {p}% is outside valid bounds (0–100%)."
                            ),
                            suggested_fix: Some("Clamp progress to 100%.".to_owned()),
                        });
                    }
                }
                DbCellValue::Number(n) => {
                    let non_neg_field = col_lower.contains("budget")
                        || col_lower.contains("cost")
                        || col_lower.contains("price")
                        || col_lower.contains("amount")
                        || col_lower.contains("estimate")
                        || col_lower.contains("hours")
                        || col_lower.contains("count")
                        || col_lower.contains("qty");
                    if non_neg_field && *n < 0.0 {
                        warnings.push(VerificationWarning {
                            id: new_id(),
                            severity: VerificationSeverity::Error,
                            target_id: row.id.clone(),
                            field: Some(col.name.clone()),
                            message: format!(
                                "Negative value ({n}) in '{}' is likely invalid.",
                                col.name
                            ),
                            suggested_fix: Some(format!("Use non-negative value ({}).", n.abs())),
                        });
                    }
                }
                DbCellValue::Select(Some(opt_id)) => {
                    if let DbColumnType::Select { options } = &col.column_type
                        && !options.iter().any(|o| o.id == *opt_id)
                    {
                        warnings.push(VerificationWarning {
                            id: new_id(),
                            severity: VerificationSeverity::Error,
                            target_id: row.id.clone(),
                            field: Some(col.name.clone()),
                            message: format!(
                                "Select option '{opt_id}' does not exist in '{}'.",
                                col.name
                            ),
                            suggested_fix: Some(
                                "Assign a valid option or add it to the column schema.".to_owned(),
                            ),
                        });
                    }
                }
                DbCellValue::MultiSelect(opt_ids) => {
                    if let DbColumnType::MultiSelect { options } = &col.column_type {
                        for opt_id in opt_ids {
                            if !options.iter().any(|o| o.id == *opt_id) {
                                warnings.push(VerificationWarning {
                                    id: new_id(),
                                    severity: VerificationSeverity::Error,
                                    target_id: row.id.clone(),
                                    field: Some(col.name.clone()),
                                    message: format!(
                                        "Multi-select option '{opt_id}' does not exist in '{}'.",
                                        col.name
                                    ),
                                    suggested_fix: Some(
                                        "Remove stale option ID or define it in the column."
                                            .to_owned(),
                                    ),
                                });
                            }
                        }
                    }
                }
                DbCellValue::Date { start, .. } => {
                    let is_due_col = col_lower.contains("due")
                        || col_lower.contains("deadline")
                        || col_lower.contains("target")
                        || col_lower.contains("date");
                    if is_due_col
                        && !row_done
                        && let Some(date_prefix) = start.get(..10)
                        && let Ok(due) = NaiveDate::parse_from_str(date_prefix, "%Y-%m-%d")
                        && due < today
                    {
                        warnings.push(VerificationWarning {
                            id: new_id(),
                            severity: VerificationSeverity::Warning,
                            target_id: row.id.clone(),
                            field: Some(col.name.clone()),
                            message: format!(
                                "Task is overdue (due {date_prefix}, today is {today})."
                            ),
                            suggested_fix: Some(
                                "Update status to Done or reschedule the due date.".to_owned(),
                            ),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    warnings
}

/// Analyze a document for pencil-margin review comments: unlinked doc mentions, missing
/// action-item owners/due dates, unresolved TODO/TBD placeholders, contradictions, and attached
/// database warnings.
#[must_use]
pub fn analyze_doc_for_margin_review(
    doc: &Doc,
    other_docs: &[(String, String)],
    attached_dbs: &[DatabaseModel],
    today: NaiveDate,
) -> (Vec<LocalComment>, Vec<VerificationWarning>) {
    let now = Utc::now();
    let mut comments = Vec::new();
    let mut warnings = Vec::new();
    let mut numeric_claims: HashMap<String, (String, String)> = HashMap::new();
    let mut polarity_offline = false;
    let mut polarity_cloud = false;
    let mut flagged_links: HashSet<String> = HashSet::new();

    let existing_links = la_search::extract_doc_links(doc, &HashMap::new());
    let mut linked_titles: HashSet<String> = HashSet::new();
    let mut linked_ids: HashSet<String> = HashSet::new();
    for l in existing_links {
        if let Some(tid) = l.target_doc_id {
            linked_ids.insert(tid);
        }
        linked_titles.insert(normalize_title_key(&l.raw_target));
    }

    let ordered_blocks: Vec<&str> = if doc.root_block_ids.is_empty() {
        doc.blocks.keys().map(String::as_str).collect()
    } else {
        doc.root_block_ids.iter().map(String::as_str).collect()
    };

    for bid in ordered_blocks {
        let Some(blk) = doc.blocks.get(bid) else {
            continue;
        };
        let text = extract_block_text(blk);
        if text.is_empty() {
            continue;
        }
        let lower = text.to_lowercase();
        let quote: String = text.chars().take(80).collect();

        // 1. Open action item missing owner or due date
        if matches!(blk.kind, BlockKind::TodoList { checked: false, .. }) {
            let has_owner = text.contains('@')
                || lower.contains("owner:")
                || lower.contains("assigned")
                || lower.contains("assignee");
            let has_date = DATE_RE.is_match(&text)
                || lower.contains("by ")
                || lower.contains("due ")
                || lower.contains("tomorrow")
                || lower.contains("friday")
                || lower.contains("monday");
            if !has_owner || !has_date {
                let missing = match (has_owner, has_date) {
                    (false, false) => "owner and due date",
                    (false, true) => "owner",
                    _ => "due date",
                };
                let body = format!("Open action item is missing an explicit {missing}.");
                comments.push(LocalComment {
                    id: new_id(),
                    doc_id: doc.id.clone(),
                    block_id: Some(blk.id.clone()),
                    anchor_quote: Some(quote.clone()),
                    author: "Margin Reviewer".to_owned(),
                    body: body.clone(),
                    resolved: false,
                    replies: Vec::new(),
                    created_at: now,
                    updated_at: now,
                });
                warnings.push(VerificationWarning {
                    id: new_id(),
                    severity: VerificationSeverity::Info,
                    target_id: blk.id.clone(),
                    field: Some("actionItem".to_owned()),
                    message: body,
                    suggested_fix: Some("Add an @owner and YYYY-MM-DD due date.".to_owned()),
                });
            }
        }

        // 2. Unresolved placeholder markers
        if lower.contains("tbd")
            || lower.contains("fixme")
            || lower.contains("todo:")
            || lower.contains("???")
        {
            let body = "Contains an unresolved placeholder (TBD / TODO / FIXME).".to_owned();
            comments.push(LocalComment {
                id: new_id(),
                doc_id: doc.id.clone(),
                block_id: Some(blk.id.clone()),
                anchor_quote: Some(quote.clone()),
                author: "Margin Reviewer".to_owned(),
                body: body.clone(),
                resolved: false,
                replies: Vec::new(),
                created_at: now,
                updated_at: now,
            });
            warnings.push(VerificationWarning {
                id: new_id(),
                severity: VerificationSeverity::Warning,
                target_id: blk.id.clone(),
                field: Some("placeholder".to_owned()),
                message: body,
                suggested_fix: Some("Replace the placeholder with a finalized decision.".to_owned()),
            });
        }

        // 3. Contradiction checks (offline-only vs cloud-required, conflicting numeric targets)
        if lower.contains("offline-only") || lower.contains("local-only") || lower.contains("no cloud")
        {
            polarity_offline = true;
        }
        if lower.contains("cloud-required")
            || lower.contains("requires cloud")
            || lower.contains("cloud only")
        {
            polarity_cloud = true;
        }
        if polarity_offline && polarity_cloud {
            polarity_cloud = false;
            let body =
                "Possible contradiction: this note mentions both local/offline-only and cloud-required requirements."
                    .to_owned();
            comments.push(LocalComment {
                id: new_id(),
                doc_id: doc.id.clone(),
                block_id: Some(blk.id.clone()),
                anchor_quote: Some(quote.clone()),
                author: "Margin Reviewer".to_owned(),
                body: body.clone(),
                resolved: false,
                replies: Vec::new(),
                created_at: now,
                updated_at: now,
            });
            warnings.push(VerificationWarning {
                id: new_id(),
                severity: VerificationSeverity::Warning,
                target_id: blk.id.clone(),
                field: Some("contradiction".to_owned()),
                message: body,
                suggested_fix: Some("Clarify which requirement is authoritative.".to_owned()),
            });
        }

        for caps in NUMBER_UNIT_RE.captures_iter(&text) {
            let key = caps[1].to_lowercase();
            let val = caps[2].to_owned();
            if let Some((prev_val, prev_bid)) = numeric_claims.get(&key)
                && prev_val != &val
            {
                let body = format!(
                    "Conflicting '{key}' figure: found {val} here vs {prev_val} in block '{prev_bid}'."
                );
                comments.push(LocalComment {
                    id: new_id(),
                    doc_id: doc.id.clone(),
                    block_id: Some(blk.id.clone()),
                    anchor_quote: Some(quote.clone()),
                    author: "Margin Reviewer".to_owned(),
                    body: body.clone(),
                    resolved: false,
                    replies: Vec::new(),
                    created_at: now,
                    updated_at: now,
                });
                warnings.push(VerificationWarning {
                    id: new_id(),
                    severity: VerificationSeverity::Warning,
                    target_id: blk.id.clone(),
                    field: Some(key.clone()),
                    message: body,
                    suggested_fix: Some(format!("Reconcile the '{key}' value across sections.")),
                });
            } else {
                numeric_claims.insert(key, (val, blk.id.clone()));
            }
        }

        // 4. Unlinked mentions of other workspace documents
        for (other_id, other_title) in other_docs {
            if *other_id == doc.id || linked_ids.contains(other_id) {
                continue;
            }
            let t_trim = other_title.trim();
            let key = normalize_title_key(t_trim);
            if t_trim.chars().count() < 4
                || linked_titles.contains(&key)
                || flagged_links.contains(&key)
            {
                continue;
            }
            if lower.contains(&key) {
                flagged_links.insert(key);
                let body = format!(
                    "Unlinked reference to \"{t_trim}\". Consider linking with [[{t_trim}]]."
                );
                comments.push(LocalComment {
                    id: new_id(),
                    doc_id: doc.id.clone(),
                    block_id: Some(blk.id.clone()),
                    anchor_quote: Some(t_trim.to_owned()),
                    author: "Margin Reviewer".to_owned(),
                    body: body.clone(),
                    resolved: false,
                    replies: Vec::new(),
                    created_at: now,
                    updated_at: now,
                });
                warnings.push(VerificationWarning {
                    id: new_id(),
                    severity: VerificationSeverity::Info,
                    target_id: blk.id.clone(),
                    field: Some("unlinkedMention".to_owned()),
                    message: body,
                    suggested_fix: Some(format!("Run Auto-Tag & Link to link [[{t_trim}]].")),
                });
            }
        }
    }

    // 5. Inline database verification warnings rolled into margin review
    for db in attached_dbs {
        let db_warnings = verify_database_model(db, today);
        if !db_warnings.is_empty() {
            let summary = format!(
                "Database '{}' has {} verification issue(s).",
                db.title,
                db_warnings.len()
            );
            comments.push(LocalComment {
                id: new_id(),
                doc_id: doc.id.clone(),
                block_id: None,
                anchor_quote: Some(db.title.clone()),
                author: "Margin Reviewer".to_owned(),
                body: summary,
                resolved: false,
                replies: Vec::new(),
                created_at: now,
                updated_at: now,
            });
            warnings.extend(db_warnings);
        }
    }

    // Always provide a helpful positive note if the doc is clean and has content.
    if comments.is_empty() && !doc.blocks.is_empty() {
        comments.push(LocalComment {
            id: new_id(),
            doc_id: doc.id.clone(),
            block_id: doc.root_block_ids.first().cloned(),
            anchor_quote: None,
            author: "Margin Reviewer".to_owned(),
            body: "No contradictions, missing action items, or unlinked doc mentions found."
                .to_owned(),
            resolved: false,
            replies: Vec::new(),
            created_at: now,
            updated_at: now,
        });
    }

    (comments, warnings)
}

/// Extract relevant prior thumbs-down/thumbs-up feedback hints matched via cosine similarity
/// against `query` over stored quantized feedback prompt vectors.
#[must_use]
pub fn extract_feedback_hints(
    query: &str,
    records: &[(AiFeedbackEvent, Vec<u8>, f32)],
) -> Vec<String> {
    if records.is_empty() {
        return Vec::new();
    }
    let (q_bytes, q_scale) = embed_and_quantize_local(query);
    let mut scored: Vec<(f32, &AiFeedbackEvent)> = records
        .iter()
        .filter(|(ev, _, _)| ev.rating == FeedbackRating::Down)
        .map(|(ev, vec, scale)| (cosine_int8(&q_bytes, q_scale, vec, *scale), ev))
        .filter(|(score, ev)| *score >= 0.15 || ev.note.as_deref().is_some_and(|n| !n.trim().is_empty()))
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut hints = Vec::new();
    for (_, ev) in scored.into_iter().take(3) {
        if let Some(ref note) = ev.note
            && !note.trim().is_empty()
        {
            hints.push(note.trim().to_owned());
        } else if let Some(ref tag) = ev.reason_tag
            && !tag.trim().is_empty()
        {
            hints.push(format!("Avoid issue tagged '{tag}'"));
        }
    }
    hints
}

/// Return contextual follow-up prompt chips tailored to the action that just executed.
#[must_use]
pub fn build_follow_up_chips(action: AgentActionHint, doc_mode: Option<DocMode>) -> Vec<FollowUpChip> {
    match action {
        AgentActionHint::OutlineToMindmap => vec![
            FollowUpChip {
                label: "Turn into Slides".to_owned(),
                prompt: "Convert this outline to presentation slides".to_owned(),
                action_hint: AgentActionHint::OutlineToSlides,
            },
            FollowUpChip {
                label: "Margin Review".to_owned(),
                prompt: "Review this doc for gaps and unlinked mentions".to_owned(),
                action_hint: AgentActionHint::MarginReview,
            },
        ],
        AgentActionHint::OutlineToSlides => vec![
            FollowUpChip {
                label: "Build Mindmap".to_owned(),
                prompt: "Convert this outline into a mindmap".to_owned(),
                action_hint: AgentActionHint::OutlineToMindmap,
            },
            FollowUpChip {
                label: "Auto-Tag & Link".to_owned(),
                prompt: "Auto-tag and cross-link this document".to_owned(),
                action_hint: AgentActionHint::AutoTagAndLink,
            },
        ],
        AgentActionHint::StickiesToKanban => vec![
            FollowUpChip {
                label: "Verify Database".to_owned(),
                prompt: "Verify database rows for bounds and overdue items".to_owned(),
                action_hint: AgentActionHint::VerifyDatabase,
            },
            FollowUpChip {
                label: "Group into Frames".to_owned(),
                prompt: "Cluster sticky notes into frames by color".to_owned(),
                action_hint: AgentActionHint::StickiesToFrames,
            },
        ],
        AgentActionHint::StickiesToFrames => vec![
            FollowUpChip {
                label: "Stickies → Kanban".to_owned(),
                prompt: "Convert sticky notes into a Kanban database".to_owned(),
                action_hint: AgentActionHint::StickiesToKanban,
            },
        ],
        AgentActionHint::NlToCollection => vec![FollowUpChip {
            label: "Auto-Tag & Link".to_owned(),
            prompt: "Auto-tag and link related docs".to_owned(),
            action_hint: AgentActionHint::AutoTagAndLink,
        }],
        AgentActionHint::AutoTagAndLink => vec![FollowUpChip {
            label: "Margin Review".to_owned(),
            prompt: "Run a margin review on this document".to_owned(),
            action_hint: AgentActionHint::MarginReview,
        }],
        AgentActionHint::VerifyDatabase => vec![FollowUpChip {
            label: "Margin Review".to_owned(),
            prompt: "Run margin review on the containing document".to_owned(),
            action_hint: AgentActionHint::MarginReview,
        }],
        AgentActionHint::MarginReview | AgentActionHint::Auto => {
            if doc_mode == Some(DocMode::Edgeless) {
                vec![
                    FollowUpChip {
                        label: "Stickies → Kanban".to_owned(),
                        prompt: "Convert sticky notes to a Kanban board".to_owned(),
                        action_hint: AgentActionHint::StickiesToKanban,
                    },
                    FollowUpChip {
                        label: "Cluster into Frames".to_owned(),
                        prompt: "Group sticky notes into labeled frames".to_owned(),
                        action_hint: AgentActionHint::StickiesToFrames,
                    },
                ]
            } else {
                vec![
                    FollowUpChip {
                        label: "Outline → Mindmap".to_owned(),
                        prompt: "Convert this outline to a mindmap".to_owned(),
                        action_hint: AgentActionHint::OutlineToMindmap,
                    },
                    FollowUpChip {
                        label: "Auto-Tag & Link".to_owned(),
                        prompt: "Auto-tag and link this note".to_owned(),
                        action_hint: AgentActionHint::AutoTagAndLink,
                    },
                ]
            }
        }
    }
}

/// Tests for agent intent router, destructive confirmation gate, DB verifier, and margin review.
#[cfg(test)]
mod tests {
    use super::*;
    use la_model::{
        Block, DbColumn, DbRow, DbView, DbViewKind, DocMeta, EdgelessElement, SelectOption,
        Viewport, XYWH,
    };

    #[test]
    fn confirmation_gate_blocks_bulk_destructive_unless_confirmed() {
        assert!(check_destructive_gate("Delete all docs in workspace", None).is_some());
        assert!(check_destructive_gate("purge trash", Some(false)).is_some());
        assert!(check_destructive_gate("clear all blocks", None).is_some());
        assert!(check_destructive_gate("Delete all docs in workspace", Some(true)).is_none());
        assert!(check_destructive_gate("Convert outline to mindmap", None).is_none());
    }

    #[test]
    fn verifies_database_bounds_negative_budget_overdue_empty_title_and_invalid_option() {
        let now = Utc::now();
        let today = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        let mut r1 = HashMap::new();
        r1.insert("c-title".to_owned(), DbCellValue::Text(String::new()));
        r1.insert("c-prog".to_owned(), DbCellValue::Progress(145));
        r1.insert("c-budget".to_owned(), DbCellValue::Number(-250.0));
        r1.insert(
            "c-status".to_owned(),
            DbCellValue::Select(Some("ghost-option".to_owned())),
        );
        r1.insert(
            "c-due".to_owned(),
            DbCellValue::Date {
                start: "2026-12-01".to_owned(),
                end: None,
                include_time: false,
            },
        );
        let db = DatabaseModel {
            id: "db-1".to_owned(),
            workspace_id: "ws-1".to_owned(),
            doc_id: "doc-1".to_owned(),
            title: "Project Budget".to_owned(),
            columns: vec![
                DbColumn {
                    id: "c-title".to_owned(),
                    name: "Task".to_owned(),
                    column_type: DbColumnType::Title,
                    width: 200.0,
                },
                DbColumn {
                    id: "c-prog".to_owned(),
                    name: "Progress".to_owned(),
                    column_type: DbColumnType::Progress,
                    width: 120.0,
                },
                DbColumn {
                    id: "c-budget".to_owned(),
                    name: "Budget".to_owned(),
                    column_type: DbColumnType::Number {
                        format: la_model::NumberFormat::Plain,
                    },
                    width: 120.0,
                },
                DbColumn {
                    id: "c-status".to_owned(),
                    name: "Status".to_owned(),
                    column_type: DbColumnType::Select {
                        options: vec![SelectOption {
                            id: "todo".to_owned(),
                            label: "To Do".to_owned(),
                            color: "#888".to_owned(),
                        }],
                    },
                    width: 140.0,
                },
                DbColumn {
                    id: "c-due".to_owned(),
                    name: "Due Date".to_owned(),
                    column_type: DbColumnType::Date,
                    width: 140.0,
                },
            ],
            rows: vec![DbRow {
                id: "r-1".to_owned(),
                doc_id: None,
                cells: r1,
                order: 0,
                created_at: now,
                updated_at: now,
            }],
            views: vec![DbView {
                id: "v-1".to_owned(),
                name: "Table".to_owned(),
                kind: DbViewKind::Table,
                filters: Vec::new(),
                sorts: Vec::new(),
                group_by: None,
                hidden_column_ids: Vec::new(),
                column_widths: BTreeMap::new(),
                date_column_id: None,
                cover_column_id: None,
            }],
            active_view_id: "v-1".to_owned(),
            created_at: now,
            updated_at: now,
        };
        let warnings = verify_database_model(&db, today);
        assert!(warnings.len() >= 5, "expected >=5 warnings, got {warnings:?}");
    }

    #[test]
    fn margin_review_catches_contradiction_todo_placeholder_and_unlinked_mention() {
        let now = Utc::now();
        let today = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        let mut blocks = BTreeMap::new();
        blocks.insert(
            "b1".to_owned(),
            Block {
                id: "b1".to_owned(),
                parent_id: None,
                kind: BlockKind::Paragraph,
                content: vec![la_model::RichTextSpan::plain(
                    "System is offline-only and references Architecture Spec with budget 1000.",
                )],
                children: Vec::new(),
                created_at: now,
                updated_at: now,
            },
        );
        blocks.insert(
            "b2".to_owned(),
            Block {
                id: "b2".to_owned(),
                parent_id: None,
                kind: BlockKind::Paragraph,
                content: vec![la_model::RichTextSpan::plain(
                    "Wait, cloud-required sync TBD and budget 2500.",
                )],
                children: Vec::new(),
                created_at: now,
                updated_at: now,
            },
        );
        blocks.insert(
            "b3".to_owned(),
            Block {
                id: "b3".to_owned(),
                parent_id: None,
                kind: BlockKind::TodoList {
                    checked: false,
                    collapsed: false,
                },
                content: vec![la_model::RichTextSpan::plain("Ship release notes")],
                children: Vec::new(),
                created_at: now,
                updated_at: now,
            },
        );
        let doc = Doc {
            id: "d1".to_owned(),
            workspace_id: "ws-1".to_owned(),
            meta: DocMeta {
                title: "Plan".to_owned(),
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
            root_block_ids: vec!["b1".to_owned(), "b2".to_owned(), "b3".to_owned()],
            blocks,
            elements: BTreeMap::from([(
                "s1".to_owned(),
                EdgelessElement {
                    id: "s1".to_owned(),
                    xywh: XYWH::new(0.0, 0.0, 180.0, 120.0),
                    rotate: 0.0,
                    z_index: 1,
                    locked: false,
                    opacity: 1.0,
                    group_id: None,
                    frame_id: None,
                    kind: ElementKind::StickyNote {
                        text: "WIP: finish test".to_owned(),
                        color: StickyColor::Orange,
                        tilted: false,
                    },
                    created_at: now,
                    updated_at: now,
                },
            )]),
            viewport: Viewport::default(),
            comments: Vec::new(),
            revision: 1,
        };
        let other = vec![("d2".to_owned(), "Architecture Spec".to_owned())];
        let (comments, warnings) = analyze_doc_for_margin_review(&doc, &other, &[], today);
        assert!(comments.len() >= 4, "comments: {comments:?}");
        assert!(warnings.iter().any(|w| w.field.as_deref() == Some("contradiction")));
        assert!(warnings.iter().any(|w| w.field.as_deref() == Some("budget")));
        assert!(warnings.iter().any(|w| w.field.as_deref() == Some("unlinkedMention")));
        assert!(warnings.iter().any(|w| w.field.as_deref() == Some("actionItem")));
        assert!(warnings.iter().any(|w| w.field.as_deref() == Some("placeholder")));
    }
}
