//! Standalone Looseleaf-styled, print-ready HTML5 document exporter.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use la_model::{
    Block, BlockKind, DatabaseModel, DbCellValue, DbColumnType, Doc, RichTextSpan, TextAlign,
};

use crate::markdown::format_db_cell_text;

/// Escape HTML special characters (`&`, `<`, `>`, `"`, `'`) to prevent markup injection / XSS.
#[must_use]
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Sanitize a URL for `href` / `src` attributes, neutralizing dangerous schemes such as
/// `javascript:` or `vbscript:`.
#[must_use]
pub fn sanitize_url(url: &str) -> String {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:text/html")
    {
        return "#".to_string();
    }
    escape_html(trimmed)
}

fn render_spans_html(spans: &[RichTextSpan]) -> String {
    let mut out = String::new();
    for span in spans {
        if let Some(eq) = &span.marks.inline_latex {
            let _ = write!(
                out,
                "<span class=\"ll-inline-math\" data-latex=\"{}\">{}</span>",
                escape_html(eq),
                escape_html(eq)
            );
            continue;
        }

        let mut inner = escape_html(&span.text).replace('\n', "<br>");

        if let Some(doc_ref) = &span.marks.doc_ref {
            let label = if inner.is_empty() {
                escape_html(doc_ref)
            } else {
                inner
            };
            inner = format!(
                "<a class=\"ll-wikilink\" data-doc-ref=\"{}\" href=\"#doc-{}\">{}</a>",
                escape_html(doc_ref),
                escape_html(doc_ref),
                label
            );
        } else if let Some(date_ref) = &span.marks.date_ref {
            let label = if inner.is_empty() {
                escape_html(date_ref)
            } else {
                inner
            };
            inner = format!(
                "<time class=\"ll-date-chip\" datetime=\"{}\">{}</time>",
                escape_html(date_ref),
                label
            );
        }

        if span.marks.code {
            inner = format!("<code>{inner}</code>");
        }
        if span.marks.underline {
            inner = format!("<u>{inner}</u>");
        }
        if span.marks.strike {
            inner = format!("<del>{inner}</del>");
        }
        if span.marks.italic {
            inner = format!("<em>{inner}</em>");
        }
        if span.marks.bold {
            inner = format!("<strong>{inner}</strong>");
        }
        if let Some(url) = &span.marks.link {
            inner = format!(
                "<a href=\"{}\" rel=\"noopener noreferrer\">{}</a>",
                sanitize_url(url),
                inner
            );
        }

        let mut styles = Vec::new();
        if let Some(color) = &span.marks.color
            && is_safe_css_color(color)
        {
            styles.push(format!("color:{}", escape_html(color)));
        }
        if let Some(bg) = &span.marks.highlight
            && is_safe_css_color(bg)
        {
            styles.push(format!("background-color:{};padding:0 2px;border-radius:3px", escape_html(bg)));
        }
        if !styles.is_empty() {
            inner = format!("<span style=\"{}\">{}</span>", styles.join(";"), inner);
        }

        out.push_str(&inner);
    }
    out
}

fn is_safe_css_color(value: &str) -> bool {
    let v = value.trim();
    !v.is_empty()
        && v.len() <= 40
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '#' | '(' | ')' | ',' | '.' | '%' | ' ' | '-'))
}

fn align_css(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
    }
}

fn render_simple_table_html(
    headers: bool,
    rows: &[Vec<Vec<RichTextSpan>>],
    alignments: &[TextAlign],
) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut html = String::from("<div class=\"ll-table-wrap\"><table class=\"ll-table\">");
    let mut row_iter = rows.iter();

    if headers
        && let Some(header_row) = row_iter.next()
    {
        html.push_str("<thead><tr>");
        for (i, cell) in header_row.iter().enumerate() {
            let align = alignments.get(i).copied().unwrap_or(TextAlign::Left);
            let _ = write!(
                html,
                "<th style=\"text-align:{}\">{}</th>",
                align_css(align),
                render_spans_html(cell)
            );
        }
        html.push_str("</tr></thead>");
    }

    html.push_str("<tbody>");
    for row in row_iter {
        html.push_str("<tr>");
        for (i, cell) in row.iter().enumerate() {
            let align = alignments.get(i).copied().unwrap_or(TextAlign::Left);
            let _ = write!(
                html,
                "<td style=\"text-align:{}\">{}</td>",
                align_css(align),
                render_spans_html(cell)
            );
        }
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table></div>");
    html
}

fn render_database_html(db: &DatabaseModel) -> String {
    let mut html = String::from("<section class=\"ll-database\">");
    if !db.title.trim().is_empty() {
        let _ = write!(
            html,
            "<h3 class=\"ll-database-title\">{}</h3>",
            escape_html(db.title.trim())
        );
    }
    html.push_str("<div class=\"ll-table-wrap\"><table class=\"ll-table ll-ledger\"><thead><tr>");
    for col in &db.columns {
        let align = match col.column_type {
            DbColumnType::Number { .. } | DbColumnType::Progress => "right",
            DbColumnType::Checkbox => "center",
            _ => "left",
        };
        let _ = write!(
            html,
            "<th style=\"text-align:{align}\">{}</th>",
            escape_html(&col.name)
        );
    }
    html.push_str("</tr></thead><tbody>");

    let mut ordered_rows = db.rows.clone();
    ordered_rows.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));

    for row in &ordered_rows {
        html.push_str("<tr>");
        for col in &db.columns {
            let cell = match row.cells.get(&col.id) {
                Some(DbCellValue::Empty) | None => match col.column_type {
                    DbColumnType::CreatedTime => DbCellValue::Timestamp(row.created_at),
                    DbColumnType::UpdatedTime => DbCellValue::Timestamp(row.updated_at),
                    _ => DbCellValue::Empty,
                },
                Some(v) => v.clone(),
            };
            let align = match col.column_type {
                DbColumnType::Number { .. } | DbColumnType::Progress => "right",
                DbColumnType::Checkbox => "center",
                _ => "left",
            };
            let rendered = match &cell {
                DbCellValue::Checkbox(checked) => {
                    if *checked {
                        "<input type=\"checkbox\" disabled checked>".to_string()
                    } else {
                        "<input type=\"checkbox\" disabled>".to_string()
                    }
                }
                DbCellValue::Select(Some(_)) | DbCellValue::MultiSelect(_) => {
                    let txt = format_db_cell_text(&cell, col);
                    if txt.is_empty() {
                        String::new()
                    } else {
                        format!("<span class=\"ll-pill\">{}</span>", escape_html(&txt))
                    }
                }
                DbCellValue::Link { url, title } => {
                    let label = title
                        .as_deref()
                        .filter(|t| !t.trim().is_empty())
                        .unwrap_or(url);
                    format!(
                        "<a href=\"{}\" rel=\"noopener noreferrer\">{}</a>",
                        sanitize_url(url),
                        escape_html(label)
                    )
                }
                DbCellValue::RichText(spans) => render_spans_html(spans),
                _ => escape_html(&format_db_cell_text(&cell, col)),
            };
            let _ = write!(html, "<td style=\"text-align:{align}\">{rendered}</td>");
        }
        html.push_str("</tr>");
    }

    html.push_str("</tbody></table></div></section>");
    html
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ListTag {
    Ul,
    Ol,
    Todo,
}

fn list_tag_for(kind: &BlockKind) -> Option<ListTag> {
    match kind {
        BlockKind::BulletedList { .. } => Some(ListTag::Ul),
        BlockKind::NumberedList { .. } => Some(ListTag::Ol),
        BlockKind::TodoList { .. } => Some(ListTag::Todo),
        _ => None,
    }
}

fn open_list_tag(tag: ListTag) -> &'static str {
    match tag {
        ListTag::Ul => "<ul>",
        ListTag::Ol => "<ol>",
        ListTag::Todo => "<ul class=\"ll-todo-list\">",
    }
}

fn close_list_tag(tag: ListTag) -> &'static str {
    match tag {
        ListTag::Ul | ListTag::Todo => "</ul>",
        ListTag::Ol => "</ol>",
    }
}

fn render_blocks_html(
    block_ids: &[&str],
    block_map: &HashMap<&str, &Block>,
    db_map: &HashMap<&str, &DatabaseModel>,
    visited: &mut HashSet<String>,
    out: &mut String,
) {
    let mut active_list: Option<ListTag> = None;

    for &id in block_ids {
        if !visited.insert(id.to_string()) {
            continue;
        }
        let Some(&block) = block_map.get(id) else {
            continue;
        };

        let next_list = list_tag_for(&block.kind);
        if active_list != next_list {
            if let Some(prev) = active_list.take() {
                out.push_str(close_list_tag(prev));
            }
            if let Some(tag) = next_list {
                out.push_str(open_list_tag(tag));
                active_list = Some(tag);
            }
        }

        let child_ids: Vec<&str> = block.children.iter().map(String::as_str).collect();

        match &block.kind {
            BlockKind::Paragraph => {
                let _ = write!(out, "<p>{}</p>", render_spans_html(&block.content));
                if !child_ids.is_empty() {
                    render_blocks_html(&child_ids, block_map, db_map, visited, out);
                }
            }
            BlockKind::Heading { level, .. } => {
                let lvl = (*level).clamp(1, 6);
                let _ = write!(
                    out,
                    "<h{lvl}>{}</h{lvl}>",
                    render_spans_html(&block.content)
                );
                if !child_ids.is_empty() {
                    render_blocks_html(&child_ids, block_map, db_map, visited, out);
                }
            }
            BlockKind::BulletedList { .. } | BlockKind::NumberedList { .. } => {
                let _ = write!(out, "<li>{}", render_spans_html(&block.content));
                if !child_ids.is_empty() {
                    render_blocks_html(&child_ids, block_map, db_map, visited, out);
                }
                out.push_str("</li>");
            }
            BlockKind::TodoList { checked, .. } => {
                let checked_attr = if *checked { " checked" } else { "" };
                let cls = if *checked { " class=\"ll-todo-done\"" } else { "" };
                let _ = write!(
                    out,
                    "<li{cls}><label><input type=\"checkbox\" disabled{checked_attr}> <span>{}</span></label>",
                    render_spans_html(&block.content)
                );
                if !child_ids.is_empty() {
                    render_blocks_html(&child_ids, block_map, db_map, visited, out);
                }
                out.push_str("</li>");
            }
            BlockKind::Quote => {
                let _ = write!(
                    out,
                    "<blockquote>{}</blockquote>",
                    render_spans_html(&block.content)
                );
            }
            BlockKind::Callout { icon, tone } => {
                let _ = write!(
                    out,
                    "<aside class=\"ll-callout\" data-tone=\"{}\"><span class=\"ll-callout-icon\">{}</span><div class=\"ll-callout-body\">{}</div></aside>",
                    escape_html(tone),
                    escape_html(icon),
                    render_spans_html(&block.content)
                );
            }
            BlockKind::Code {
                language, caption, ..
            } => {
                let code_text: String = block.content.iter().map(|s| s.text.as_str()).collect();
                let lang_attr = if language.trim().is_empty() {
                    String::new()
                } else {
                    format!(" class=\"language-{}\"", escape_html(language.trim()))
                };
                out.push_str("<figure class=\"ll-code-block\">");
                if !language.trim().is_empty() {
                    let _ = write!(
                        out,
                        "<div class=\"ll-code-lang\">{}</div>",
                        escape_html(language.trim())
                    );
                }
                let _ = write!(
                    out,
                    "<pre><code{lang_attr}>{}</code></pre>",
                    escape_html(&code_text)
                );
                if !caption.trim().is_empty() {
                    let _ = write!(out, "<figcaption>{}</figcaption>", escape_html(caption));
                }
                out.push_str("</figure>");
            }
            BlockKind::Latex { equation } => {
                let _ = write!(
                    out,
                    "<div class=\"ll-math\" data-latex=\"{}\">{}</div>",
                    escape_html(equation),
                    escape_html(equation)
                );
            }
            BlockKind::Divider => {
                out.push_str("<hr class=\"ll-divider\">");
            }
            BlockKind::Image {
                blob_hash,
                caption,
                width,
                ..
            } => {
                let width_style = width
                    .filter(|w| w.is_finite() && *w > 0.0)
                    .map(|w| format!(" style=\"max-width:{w:.0}px\""))
                    .unwrap_or_default();
                let _ = write!(
                    out,
                    "<figure class=\"ll-figure\"><img src=\"{}\" alt=\"{}\"{width_style}>",
                    sanitize_url(blob_hash),
                    escape_html(caption)
                );
                if !caption.trim().is_empty() {
                    let _ = write!(out, "<figcaption>{}</figcaption>", escape_html(caption));
                }
                out.push_str("</figure>");
            }
            BlockKind::Attachment {
                blob_hash,
                filename,
                mime,
                size_bytes,
            } => {
                let _ = write!(
                    out,
                    "<div class=\"ll-attachment\"><a href=\"{}\">{}</a> <span class=\"ll-meta\">({}, {} bytes)</span></div>",
                    sanitize_url(blob_hash),
                    escape_html(filename),
                    escape_html(mime),
                    size_bytes
                );
            }
            BlockKind::Bookmark {
                url,
                title,
                description,
                ..
            } => {
                let label = if title.trim().is_empty() {
                    url.as_str()
                } else {
                    title.as_str()
                };
                let _ = write!(
                    out,
                    "<div class=\"ll-bookmark\"><a href=\"{}\" rel=\"noopener noreferrer\">{}</a>",
                    sanitize_url(url),
                    escape_html(label)
                );
                if !description.trim().is_empty() {
                    let _ = write!(out, "<p class=\"ll-meta\">{}</p>", escape_html(description));
                }
                out.push_str("</div>");
            }
            BlockKind::SimpleTable {
                headers,
                rows,
                alignments,
            } => {
                out.push_str(&render_simple_table_html(*headers, rows, alignments));
            }
            BlockKind::Database { database_id } => {
                if let Some(db) = db_map.get(database_id.as_str()) {
                    out.push_str(&render_database_html(db));
                }
            }
            BlockKind::EmbedDoc { target_doc_id, .. } => {
                let _ = write!(
                    out,
                    "<div class=\"ll-embed-doc\"><a class=\"ll-wikilink\" href=\"#doc-{}\">{}</a></div>",
                    escape_html(target_doc_id),
                    escape_html(target_doc_id)
                );
            }
            BlockKind::SurfaceRef {
                target_element_id,
                caption,
            } => {
                let label = if caption.trim().is_empty() {
                    target_element_id.as_str()
                } else {
                    caption.as_str()
                };
                let _ = write!(
                    out,
                    "<div class=\"ll-surface-ref\"><a href=\"#surface-{}\">{}</a></div>",
                    escape_html(target_element_id),
                    escape_html(label)
                );
            }
            BlockKind::EmbedWeb { url, title, .. } => {
                let label = if title.trim().is_empty() {
                    url.as_str()
                } else {
                    title.as_str()
                };
                let _ = write!(
                    out,
                    "<div class=\"ll-embed-web\"><a href=\"{}\" rel=\"noopener noreferrer\">{}</a></div>",
                    sanitize_url(url),
                    escape_html(label)
                );
            }
            BlockKind::NoteContainer { title, .. } => {
                out.push_str("<section class=\"ll-note-card\">");
                if let Some(t) = title
                    && !t.trim().is_empty()
                {
                    let _ = write!(out, "<h2>{}</h2>", escape_html(t.trim()));
                }
                if !child_ids.is_empty() {
                    render_blocks_html(&child_ids, block_map, db_map, visited, out);
                }
                out.push_str("</section>");
            }
        }
    }

    if let Some(prev) = active_list {
        out.push_str(close_list_tag(prev));
    }
}

/// Export a [`Doc`] with its Page [`Block`]s and embedded [`DatabaseModel`]s as a standalone,
/// print-ready HTML5 document styled in the warm Looseleaf paper palette (`#f8f5ee`, `#2a2420`,
/// `#2c4f9e`) with `@media print` CSS for crisp PDF printing and strict HTML escaping.
#[must_use]
pub fn export_doc_html(doc: &Doc, blocks: &[Block], databases: &[DatabaseModel]) -> String {
    let fallback_blocks: Vec<Block>;
    let effective_blocks: &[Block] = if !blocks.is_empty() {
        blocks
    } else if !doc.blocks.is_empty() {
        fallback_blocks = doc.blocks.values().cloned().collect();
        &fallback_blocks
    } else {
        blocks
    };

    let block_map: HashMap<&str, &Block> = effective_blocks
        .iter()
        .map(|b| (b.id.as_str(), b))
        .collect();
    let db_map: HashMap<&str, &DatabaseModel> =
        databases.iter().map(|d| (d.id.as_str(), d)).collect();

    let root_ids: Vec<&str> = if blocks.is_empty() && !doc.root_block_ids.is_empty() {
        doc.root_block_ids.iter().map(String::as_str).collect()
    } else {
        effective_blocks
            .iter()
            .filter(|b| {
                b.parent_id
                    .as_deref()
                    .is_none_or(|pid| !block_map.contains_key(pid))
            })
            .map(|b| b.id.as_str())
            .collect()
    };

    let mut body = String::new();
    let mut visited = HashSet::new();
    render_blocks_html(&root_ids, &block_map, &db_map, &mut visited, &mut body);

    let title_escaped = escape_html(if doc.meta.title.trim().is_empty() {
        "Untitled"
    } else {
        doc.meta.title.trim()
    });

    let mut tags_html = String::new();
    if !doc.meta.tags.is_empty() {
        tags_html.push_str("<div class=\"ll-tags\">");
        for tag in &doc.meta.tags {
            let _ = write!(
                tags_html,
                "<span class=\"ll-tag\">#{}</span>",
                escape_html(tag)
            );
        }
        tags_html.push_str("</div>");
    }

    let max_width = if doc.meta.full_width == Some(true) {
        "1080px"
    } else {
        "780px"
    };

    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title_escaped}</title>
<style>
:root {{
  --ll-desk: #a8c8bb;
  --ll-paper: #f8f5ee;
  --ll-ink: #2a2420;
  --ll-ink-muted: #6b6158;
  --ll-link: #2c4f9e;
  --ll-accent: #df6b3c;
  --ll-rule: #dfd8c7;
  --ll-code-bg: #efe9dc;
}}
* {{ box-sizing: border-box; }}
body {{
  margin: 0;
  padding: 2.5rem 1.25rem;
  background: var(--ll-desk);
  color: var(--ll-ink);
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Georgia, serif;
  line-height: 1.65;
  -webkit-font-smoothing: antialiased;
}}
.ll-sheet {{
  max-width: {max_width};
  margin: 0 auto;
  padding: 3rem 3.25rem;
  background: var(--ll-paper);
  border: 1px solid var(--ll-rule);
  border-radius: 6px;
  box-shadow: 0 10px 28px rgba(42, 36, 32, 0.14);
}}
.ll-doc-header {{
  margin-bottom: 1.75rem;
  padding-bottom: 1rem;
  border-bottom: 2px solid var(--ll-rule);
}}
.ll-doc-title {{
  margin: 0 0 0.5rem;
  font-size: 2.1rem;
  line-height: 1.2;
  color: var(--ll-ink);
}}
.ll-doc-meta {{
  font-size: 0.85rem;
  color: var(--ll-ink-muted);
}}
.ll-tags {{
  margin-top: 0.6rem;
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
}}
.ll-tag, .ll-pill {{
  display: inline-block;
  padding: 0.12rem 0.55rem;
  border-radius: 999px;
  background: #ede6d6;
  border: 1px solid var(--ll-rule);
  font-size: 0.8rem;
  color: var(--ll-ink);
}}
a {{
  color: var(--ll-link);
  text-decoration: underline;
  text-underline-offset: 2px;
}}
.ll-wikilink {{
  background: rgba(44, 79, 158, 0.08);
  padding: 0.05rem 0.35rem;
  border-radius: 4px;
  text-decoration: none;
}}
h1, h2, h3, h4, h5, h6 {{
  color: var(--ll-ink);
  margin: 1.5rem 0 0.6rem;
  line-height: 1.3;
}}
p {{ margin: 0.65rem 0; }}
ul, ol {{ margin: 0.65rem 0; padding-left: 1.5rem; }}
.ll-todo-list {{ list-style: none; padding-left: 0.25rem; }}
.ll-todo-list li {{ margin: 0.35rem 0; }}
.ll-todo-done > label > span {{ text-decoration: line-through; color: var(--ll-ink-muted); }}
blockquote {{
  margin: 1rem 0;
  padding: 0.5rem 1rem;
  border-left: 3px solid var(--ll-accent);
  background: rgba(223, 107, 60, 0.06);
  color: var(--ll-ink);
}}
.ll-callout {{
  display: flex;
  gap: 0.75rem;
  align-items: flex-start;
  margin: 1rem 0;
  padding: 0.85rem 1rem;
  border-radius: 6px;
  border: 1px solid var(--ll-rule);
  border-left: 4px solid var(--ll-link);
  background: #f2ede1;
  break-inside: avoid;
}}
.ll-callout[data-tone="warning"], .ll-callout[data-tone="caution"] {{
  border-left-color: var(--ll-accent);
}}
code {{
  font-family: "IBM Plex Mono", ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 0.9em;
  background: var(--ll-code-bg);
  padding: 0.1rem 0.32rem;
  border-radius: 3px;
}}
.ll-code-block {{
  margin: 1rem 0;
  border: 1px solid var(--ll-rule);
  border-radius: 6px;
  background: var(--ll-code-bg);
  overflow: hidden;
  break-inside: avoid;
}}
.ll-code-lang {{
  padding: 0.25rem 0.75rem;
  font-family: "IBM Plex Mono", ui-monospace, monospace;
  font-size: 0.75rem;
  color: var(--ll-ink-muted);
  border-bottom: 1px solid var(--ll-rule);
}}
.ll-code-block pre {{
  margin: 0;
  padding: 0.85rem 1rem;
  overflow-x: auto;
}}
.ll-code-block pre code {{ background: none; padding: 0; }}
.ll-math {{
  margin: 1rem 0;
  padding: 0.75rem 1rem;
  text-align: center;
  font-family: "IBM Plex Mono", ui-monospace, monospace;
  background: #f2ede1;
  border-radius: 6px;
  break-inside: avoid;
}}
.ll-inline-math {{
  font-family: "IBM Plex Mono", ui-monospace, monospace;
  background: rgba(42, 36, 32, 0.06);
  padding: 0.05rem 0.25rem;
  border-radius: 3px;
}}
.ll-divider {{
  border: 0;
  border-top: 1px dashed var(--ll-rule);
  margin: 1.5rem 0;
}}
.ll-table-wrap {{
  margin: 1rem 0;
  overflow-x: auto;
  break-inside: avoid;
}}
.ll-table {{
  width: 100%;
  border-collapse: collapse;
  font-size: 0.92rem;
}}
.ll-table th, .ll-table td {{
  padding: 0.5rem 0.7rem;
  border: 1px solid var(--ll-rule);
}}
.ll-table th {{
  background: #efe9dc;
  font-weight: 600;
}}
.ll-figure {{
  margin: 1.1rem 0;
  text-align: center;
  break-inside: avoid;
}}
.ll-figure img {{ max-width: 100%; height: auto; border-radius: 4px; }}
.ll-figure figcaption {{ font-size: 0.85rem; color: var(--ll-ink-muted); margin-top: 0.35rem; }}
.ll-bookmark, .ll-attachment, .ll-embed-doc, .ll-surface-ref, .ll-embed-web, .ll-note-card {{
  margin: 0.85rem 0;
  padding: 0.75rem 1rem;
  border: 1px solid var(--ll-rule);
  border-radius: 6px;
  background: #f3eee2;
  break-inside: avoid;
}}
.ll-meta {{ font-size: 0.85rem; color: var(--ll-ink-muted); margin: 0.25rem 0 0; }}
@media print {{
  @page {{ margin: 18mm; }}
  body {{
    background: #f8f5ee !important;
    padding: 0;
    color: #2a2420;
  }}
  .ll-sheet {{
    max-width: none;
    margin: 0;
    padding: 0;
    border: none;
    box-shadow: none;
  }}
  a {{ color: #2c4f9e; }}
  pre, blockquote, .ll-callout, .ll-table-wrap, .ll-figure, .ll-math {{
    break-inside: avoid;
    page-break-inside: avoid;
  }}
}}
</style>
</head>
<body>
<article class="ll-sheet">
  <header class="ll-doc-header">
    <h1 class="ll-doc-title">{title_escaped}</h1>
    <div class="ll-doc-meta">Updated {updated}</div>
    {tags_html}
  </header>
  <main class="ll-doc-body">
{body}
  </main>
</article>
</body>
</html>
"##,
        updated = escape_html(&doc.meta.updated_at.format("%Y-%m-%d %H:%M UTC").to_string()),
    )
}
