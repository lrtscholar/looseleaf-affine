//! Plain-text extraction across Page blocks, Databases, and Edgeless canvas elements,
//! plus safe SQLite FTS5 query escaping.

use std::collections::HashMap;

use la_model::{
    Block, BlockKind, CustomPropertyValue, DatabaseModel, DbCellValue, DbColumnType, DocMeta,
    EdgelessElement, ElementKind, MindmapNode, RichTextSpan,
};

/// Collapse consecutive whitespace into single spaces and trim leading/trailing whitespace.
#[must_use]
pub fn normalize_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extract searchable plain text from a slice of [`RichTextSpan`]s, including inline LaTeX.
#[must_use]
pub fn extract_spans_text(spans: &[RichTextSpan]) -> String {
    let mut buf = String::new();
    let mut ended_with_latex = false;
    for span in spans {
        if !span.text.is_empty() {
            if ended_with_latex && !buf.ends_with(char::is_whitespace) {
                buf.push(' ');
            }
            buf.push_str(&span.text);
            ended_with_latex = false;
        }
        if let Some(ref latex) = span.marks.inline_latex
            && !latex.trim().is_empty()
        {
            if !buf.is_empty() && !buf.ends_with(char::is_whitespace) {
                buf.push(' ');
            }
            buf.push_str(latex.trim());
            ended_with_latex = true;
        }
    }
    normalize_whitespace(&buf)
}

/// Extract searchable `(title, body)` text from a document's [`DocMeta`] (tags and custom properties).
#[must_use]
pub fn extract_doc_meta_text(meta: &DocMeta) -> (String, String) {
    let title = normalize_whitespace(&meta.title);
    let mut body_parts: Vec<String> = Vec::new();

    for tag in &meta.tags {
        let t = tag.trim();
        if !t.is_empty() {
            body_parts.push(t.to_owned());
        }
    }

    for val in meta.properties.values() {
        match val {
            CustomPropertyValue::Text(s) | CustomPropertyValue::Date(s) => {
                let s = s.trim();
                if !s.is_empty() {
                    body_parts.push(s.to_owned());
                }
            }
            CustomPropertyValue::Number(n) => {
                body_parts.push(n.to_string());
            }
            CustomPropertyValue::Tags(tags) => {
                for t in tags {
                    let t = t.trim();
                    if !t.is_empty() {
                        body_parts.push(t.to_owned());
                    }
                }
            }
            CustomPropertyValue::Checkbox(_) => {}
        }
    }

    (title, normalize_whitespace(&body_parts.join(" ")))
}

/// Extract searchable plain text from a [`Block`] across all 19 [`BlockKind`] variants.
#[must_use]
pub fn extract_block_text(block: &Block) -> String {
    let mut parts: Vec<String> = Vec::new();

    let span_text = extract_spans_text(&block.content);
    if !span_text.is_empty() {
        parts.push(span_text);
    }

    match &block.kind {
        BlockKind::Paragraph
        | BlockKind::Heading { .. }
        | BlockKind::BulletedList { .. }
        | BlockKind::NumberedList { .. }
        | BlockKind::TodoList { .. }
        | BlockKind::Quote
        | BlockKind::Callout { .. }
        | BlockKind::Divider
        | BlockKind::Database { .. }
        | BlockKind::EmbedDoc { .. } => {}

        BlockKind::Code {
            language, caption, ..
        } => {
            if !caption.trim().is_empty() {
                parts.push(caption.trim().to_owned());
            }
            if !language.trim().is_empty() {
                parts.push(language.trim().to_owned());
            }
        }

        BlockKind::Latex { equation } => {
            if !equation.trim().is_empty() {
                parts.push(equation.trim().to_owned());
            }
        }

        BlockKind::Image { caption, .. } | BlockKind::SurfaceRef { caption, .. } => {
            if !caption.trim().is_empty() {
                parts.push(caption.trim().to_owned());
            }
        }

        BlockKind::Attachment { filename, .. } => {
            if !filename.trim().is_empty() {
                parts.push(filename.trim().to_owned());
            }
        }

        BlockKind::Bookmark {
            url,
            title,
            description,
            ..
        } => {
            if !title.trim().is_empty() {
                parts.push(title.trim().to_owned());
            }
            if !description.trim().is_empty() {
                parts.push(description.trim().to_owned());
            }
            if !url.trim().is_empty() {
                parts.push(url.trim().to_owned());
            }
        }

        BlockKind::SimpleTable { rows, .. } => {
            for row in rows {
                for cell in row {
                    let cell_text = extract_spans_text(cell);
                    if !cell_text.is_empty() {
                        parts.push(cell_text);
                    }
                }
            }
        }

        BlockKind::EmbedWeb { url, title, .. } => {
            if !title.trim().is_empty() {
                parts.push(title.trim().to_owned());
            }
            if !url.trim().is_empty() {
                parts.push(url.trim().to_owned());
            }
        }

        BlockKind::NoteContainer { title, .. } => {
            if let Some(t) = title
                && !t.trim().is_empty()
            {
                parts.push(t.trim().to_owned());
            }
        }
    }

    normalize_whitespace(&parts.join(" "))
}

/// Extract searchable `(title, body)` text from a [`DatabaseModel`] including resolved select option labels.
#[must_use]
pub fn extract_database_text(db: &DatabaseModel) -> (String, String) {
    let title = normalize_whitespace(&db.title);
    let mut body_parts: Vec<String> = Vec::new();

    // Build `(column_id, option_id) -> label` lookup for Select / MultiSelect columns.
    let mut option_labels: HashMap<(&str, &str), &str> = HashMap::new();
    for col in &db.columns {
        if !col.name.trim().is_empty() {
            body_parts.push(col.name.trim().to_owned());
        }
        match &col.column_type {
            DbColumnType::Select { options } | DbColumnType::MultiSelect { options } => {
                for opt in options {
                    option_labels.insert((col.id.as_str(), opt.id.as_str()), opt.label.as_str());
                }
            }
            _ => {}
        }
    }

    // Iterate rows in deterministic order.
    let mut sorted_rows: Vec<_> = db.rows.iter().collect();
    sorted_rows.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));

    for row in sorted_rows {
        let mut cell_keys: Vec<_> = row.cells.keys().collect();
        cell_keys.sort();
        for col_id in cell_keys {
            let cell = &row.cells[col_id];
            match cell {
                DbCellValue::Empty | DbCellValue::Checkbox(_) => {}
                DbCellValue::Text(s) => {
                    if !s.trim().is_empty() {
                        body_parts.push(s.trim().to_owned());
                    }
                }
                DbCellValue::RichText(spans) => {
                    let t = extract_spans_text(spans);
                    if !t.is_empty() {
                        body_parts.push(t);
                    }
                }
                DbCellValue::Number(n) => {
                    body_parts.push(n.to_string());
                }
                DbCellValue::Select(Some(opt_id)) => {
                    let label = option_labels
                        .get(&(col_id.as_str(), opt_id.as_str()))
                        .copied()
                        .unwrap_or(opt_id.as_str());
                    if !label.trim().is_empty() {
                        body_parts.push(label.trim().to_owned());
                    }
                }
                DbCellValue::Select(None) => {}
                DbCellValue::MultiSelect(opt_ids) => {
                    for opt_id in opt_ids {
                        let label = option_labels
                            .get(&(col_id.as_str(), opt_id.as_str()))
                            .copied()
                            .unwrap_or(opt_id.as_str());
                        if !label.trim().is_empty() {
                            body_parts.push(label.trim().to_owned());
                        }
                    }
                }
                DbCellValue::Date { start, end, .. } => {
                    if !start.trim().is_empty() {
                        body_parts.push(start.trim().to_owned());
                    }
                    if let Some(end_s) = end
                        && !end_s.trim().is_empty()
                    {
                        body_parts.push(end_s.trim().to_owned());
                    }
                }
                DbCellValue::Progress(p) => {
                    body_parts.push(format!("{p}%"));
                }
                DbCellValue::Link { url, title } => {
                    if let Some(t) = title
                        && !t.trim().is_empty()
                    {
                        body_parts.push(t.trim().to_owned());
                    }
                    if !url.trim().is_empty() {
                        body_parts.push(url.trim().to_owned());
                    }
                }
                DbCellValue::Timestamp(dt) => {
                    body_parts.push(dt.to_rfc3339());
                }
                DbCellValue::Image { alt, .. } => {
                    if !alt.trim().is_empty() {
                        body_parts.push(alt.trim().to_owned());
                    }
                }
            }
        }
    }

    (title, normalize_whitespace(&body_parts.join(" ")))
}

/// Recursively collect plain text from a [`MindmapNode`] tree in pre-order traversal.
#[must_use]
pub fn extract_mindmap_text(root: &MindmapNode) -> String {
    fn walk(node: &MindmapNode, out: &mut Vec<String>) {
        let t = node.text.trim();
        if !t.is_empty() {
            out.push(t.to_owned());
        }
        for child in &node.children {
            walk(child, out);
        }
    }

    let mut parts = Vec::new();
    walk(root, &mut parts);
    normalize_whitespace(&parts.join(" "))
}

/// Extract searchable `(title, body)` text from an [`EdgelessElement`].
#[must_use]
pub fn extract_element_text(element: &EdgelessElement) -> (String, String) {
    match &element.kind {
        ElementKind::StickyNote { text, .. } | ElementKind::Shape { text, .. } => {
            (String::new(), normalize_whitespace(text))
        }
        ElementKind::EdgelessText { spans, .. } => (String::new(), extract_spans_text(spans)),
        ElementKind::Connector { label, .. } => (
            String::new(),
            label
                .as_deref()
                .map(normalize_whitespace)
                .unwrap_or_default(),
        ),
        ElementKind::Frame { title, .. } | ElementKind::Group { title, .. } => {
            (normalize_whitespace(title), String::new())
        }
        ElementKind::Mindmap { root, .. } => (String::new(), extract_mindmap_text(root)),
        ElementKind::NoteCard { .. }
        | ElementKind::Brush { .. }
        | ElementKind::Highlighter { .. }
        | ElementKind::MediaEmbed { .. } => (String::new(), String::new()),
    }
}

/// Convert arbitrary untrusted user query input into a guaranteed syntax-safe SQLite FTS5
/// `MATCH` expression.
///
/// - Neutralizes all FTS5 operators (`AND`, `OR`, `NOT`, `NEAR`), column filters (`col:`),
///   unbalanced quotes, parentheses, wildcards, dashes, and punctuation.
/// - Preserves full Unicode letters and numbers (matching SQLite's `unicode61` tokenizer).
/// - Applies prefix matching (`*`) so incremental Quick Switcher queries match smoothly.
/// - Returns `None` when the input contains no searchable alphanumeric tokens.
#[must_use]
pub fn escape_fts5_query(raw: &str) -> Option<String> {
    let mut clauses: Vec<String> = Vec::new();

    for word in raw.split_whitespace() {
        let mut segments: Vec<String> = Vec::new();
        let mut current = String::new();

        for ch in word.chars() {
            if ch.is_alphanumeric() {
                current.push(ch);
            } else if !current.is_empty() {
                segments.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() {
            segments.push(current);
        }

        if !segments.is_empty() {
            // Quoting alphanumeric-only segments guarantees zero FTS5 syntax characters
            // and >= 1 valid `unicode61` token before the trailing prefix wildcard.
            let phrase = segments.join(" ");
            clauses.push(format!("\"{phrase}\"*"));
        }
    }

    if clauses.is_empty() {
        None
    } else {
        Some(clauses.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts5_escaping_handles_operators_punctuation_and_unicode() {
        assert_eq!(escape_fts5_query(""), None);
        assert_eq!(escape_fts5_query("   \t\n  "), None);
        assert_eq!(escape_fts5_query("--- () [] \"\"\" *** ::: ^^^"), None);
        assert_eq!(
            escape_fts5_query("NOT AND OR NEAR"),
            Some("\"NOT\"* \"AND\"* \"OR\"* \"NEAR\"*".to_owned())
        );
        assert_eq!(
            escape_fts5_query("\"unclosed quote title:secret"),
            Some("\"unclosed\"* \"quote\"* \"title secret\"*".to_owned())
        );
        assert_eq!(
            escape_fts5_query("local-first C++ café 日本語"),
            Some("\"local first\"* \"C\"* \"café\"* \"日本語\"*".to_owned())
        );
    }
}
