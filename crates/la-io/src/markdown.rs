//! Lossless Markdown ↔ Page [`Block`] tree conversion powered by `pulldown-cmark`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use chrono::{DateTime, Utc};
use la_model::{
    Block, BlockId, BlockKind, CodePreviewMode, DatabaseModel, DbCellValue, DbColumn, DbColumnType,
    NumberFormat, RichTextSpan, TextAlign, TextMarks, new_id,
};
use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd,
};
use regex::Regex;

static WIKILINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[\[([^\]|]+?)(?:\|([^\]]+?))?\]\]").expect("valid wikilink regex")
});

static CALLOUT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)^\[!([A-Za-z0-9_-]+)\][ \t]*(.*)$").expect("valid callout regex")
});

/// Convert a flat pre-order slice of [`Block`]s into a document's `(root_block_ids, blocks_map)`.
#[must_use]
pub fn blocks_to_doc_tree(blocks: Vec<Block>) -> (Vec<BlockId>, BTreeMap<BlockId, Block>) {
    let ids: HashSet<String> = blocks.iter().map(|b| b.id.clone()).collect();
    let mut root_ids = Vec::new();
    let mut map = BTreeMap::new();
    for block in blocks {
        let is_root = block
            .parent_id
            .as_ref()
            .is_none_or(|pid| !ids.contains(pid));
        if is_root {
            root_ids.push(block.id.clone());
        }
        map.insert(block.id.clone(), block);
    }
    (root_ids, map)
}

fn callout_icon_and_tone(kind: &str) -> (String, String) {
    let tone = kind.trim().to_ascii_lowercase();
    let icon = match tone.as_str() {
        "note" => "📝",
        "tip" | "hint" => "💡",
        "important" => "❗",
        "warning" | "attention" => "⚠️",
        "caution" | "danger" | "error" => "🔥",
        "info" => "ℹ️",
        "todo" => "✅",
        "question" | "faq" => "❓",
        "quote" => "💬",
        _ => "📌",
    };
    (icon.to_string(), tone)
}

fn gfm_blockquote_to_callout(kind: BlockQuoteKind) -> (String, String) {
    match kind {
        BlockQuoteKind::Note => callout_icon_and_tone("note"),
        BlockQuoteKind::Tip => callout_icon_and_tone("tip"),
        BlockQuoteKind::Important => callout_icon_and_tone("important"),
        BlockQuoteKind::Warning => callout_icon_and_tone("warning"),
        BlockQuoteKind::Caution => callout_icon_and_tone("caution"),
    }
}

fn heading_level_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn map_alignment(align: Alignment) -> TextAlign {
    match align {
        Alignment::Center => TextAlign::Center,
        Alignment::Right => TextAlign::Right,
        Alignment::None | Alignment::Left => TextAlign::Left,
    }
}

fn push_text_with_wikilinks(out: &mut Vec<RichTextSpan>, text: &str, marks: &TextMarks) {
    if text.is_empty() {
        return;
    }
    if marks.code || marks.link.is_some() || marks.inline_latex.is_some() {
        out.push(RichTextSpan {
            text: text.to_string(),
            marks: marks.clone(),
        });
        return;
    }

    let mut last = 0usize;
    for caps in WIKILINK_RE.captures_iter(text) {
        let m = caps.get(0).expect("regex match 0");
        if m.start() > last {
            out.push(RichTextSpan {
                text: text[last..m.start()].to_string(),
                marks: marks.clone(),
            });
        }
        let target = caps
            .get(1)
            .map_or("", |g| g.as_str())
            .trim()
            .to_string();
        let display = caps
            .get(2)
            .map_or_else(|| target.clone(), |g| g.as_str().trim().to_string());

        let mut link_marks = marks.clone();
        link_marks.doc_ref = Some(target);
        out.push(RichTextSpan {
            text: display,
            marks: link_marks,
        });
        last = m.end();
    }
    if last < text.len() {
        out.push(RichTextSpan {
            text: text[last..].to_string(),
            marks: marks.clone(),
        });
    }
}

fn trim_leading_whitespace_spans(spans: &mut Vec<RichTextSpan>) {
    while let Some(first) = spans.first_mut() {
        let trimmed = first.text.trim_start_matches([' ', '\t', '\n', '\r']);
        if trimmed.is_empty() && first.marks.doc_ref.is_none() && first.marks.inline_latex.is_none()
        {
            spans.remove(0);
        } else {
            first.text = trimmed.to_string();
            break;
        }
    }
}

fn merge_adjacent_spans(spans: Vec<RichTextSpan>) -> Vec<RichTextSpan> {
    let mut merged: Vec<RichTextSpan> = Vec::with_capacity(spans.len());
    for span in spans {
        if span.text.is_empty() && span.marks.inline_latex.is_none() && span.marks.doc_ref.is_none()
        {
            continue;
        }
        if let Some(prev) = merged.last_mut()
            && prev.marks == span.marks
            && prev.marks.inline_latex.is_none()
            && prev.marks.doc_ref.is_none()
        {
            prev.text.push_str(&span.text);
            continue;
        }
        merged.push(span);
    }
    merged
}

fn finalize_rich_spans(spans: Vec<RichTextSpan>) -> Vec<RichTextSpan> {
    let merged = merge_adjacent_spans(spans);
    let mut expanded = Vec::with_capacity(merged.len());
    for span in merged {
        if span.marks.doc_ref.is_some()
            || span.marks.inline_latex.is_some()
            || span.marks.code
            || span.marks.link.is_some()
        {
            expanded.push(span);
        } else {
            push_text_with_wikilinks(&mut expanded, &span.text, &span.marks);
        }
    }
    expanded
}

struct ListFrame {
    ordered: bool,
}

struct ItemFrame {
    block_idx: usize,
    block_id: BlockId,
    has_text_para: bool,
}

struct TableBuilder {
    alignments: Vec<TextAlign>,
    rows: Vec<Vec<Vec<RichTextSpan>>>,
    current_row: Option<Vec<Vec<RichTextSpan>>>,
    current_cell: Option<Vec<RichTextSpan>>,
}

struct BlockQuoteBuilder {
    gfm_kind: Option<BlockQuoteKind>,
    spans: Vec<RichTextSpan>,
    has_para: bool,
}

struct ImageBuilder {
    src: String,
    alt: String,
}

struct CodeBuilder {
    language: String,
    body: String,
}

struct MdParserState<'a> {
    doc_id: &'a str,
    now: DateTime<Utc>,
    counter: usize,
    blocks: Vec<Block>,
    marks: TextMarks,
    list_stack: Vec<ListFrame>,
    item_stack: Vec<ItemFrame>,
    heading_level: Option<u8>,
    paragraph_spans: Option<Vec<RichTextSpan>>,
    code_builder: Option<CodeBuilder>,
    blockquote_stack: Vec<BlockQuoteBuilder>,
    table_builder: Option<TableBuilder>,
    image_builder: Option<ImageBuilder>,
}

impl<'a> MdParserState<'a> {
    fn new(doc_id: &'a str) -> Self {
        Self {
            doc_id,
            now: Utc::now(),
            counter: 0,
            blocks: Vec::new(),
            marks: TextMarks::default(),
            list_stack: Vec::new(),
            item_stack: Vec::new(),
            heading_level: None,
            paragraph_spans: None,
            code_builder: None,
            blockquote_stack: Vec::new(),
            table_builder: None,
            image_builder: None,
        }
    }

    fn next_id(&mut self) -> BlockId {
        self.counter += 1;
        if self.doc_id.trim().is_empty() {
            new_id()
        } else {
            format!("{}-b{}", self.doc_id, self.counter)
        }
    }

    fn push_block(&mut self, kind: BlockKind, content: Vec<RichTextSpan>) -> usize {
        let id = self.next_id();
        let parent_id = self.item_stack.last().map(|f| f.block_id.clone());
        let idx = self.blocks.len();
        if let Some(parent) = self.item_stack.last() {
            self.blocks[parent.block_idx].children.push(id.clone());
        }
        let finalized = if matches!(kind, BlockKind::Code { .. }) {
            merge_adjacent_spans(content)
        } else {
            finalize_rich_spans(content)
        };
        self.blocks.push(Block {
            id,
            parent_id,
            kind,
            content: finalized,
            children: Vec::new(),
            created_at: self.now,
            updated_at: self.now,
        });
        idx
    }

    fn active_inline_target(&mut self) -> Option<&mut Vec<RichTextSpan>> {
        if let Some(tb) = self.table_builder.as_mut()
            && let Some(cell) = tb.current_cell.as_mut()
        {
            return Some(cell);
        }
        if let Some(bq) = self.blockquote_stack.last_mut() {
            return Some(&mut bq.spans);
        }
        if let Some(spans) = self.paragraph_spans.as_mut() {
            return Some(spans);
        }
        if let Some(item) = self.item_stack.last() {
            return Some(&mut self.blocks[item.block_idx].content);
        }
        None
    }

    fn flush_paragraph_buffer(&mut self) {
        if let Some(spans) = self.paragraph_spans.take() {
            let merged = merge_adjacent_spans(spans);
            if !merged.is_empty()
                && merged
                    .iter()
                    .any(|s| !s.text.trim().is_empty() || s.marks.inline_latex.is_some())
            {
                self.push_block(BlockKind::Paragraph, merged);
            }
        }
    }

    fn handle_event(&mut self, event: Event<'_>) {
        // Capture image alt text while inside Tag::Image
        if let Some(img) = self.image_builder.as_mut() {
            match event {
                Event::Text(t) | Event::Code(t) => {
                    img.alt.push_str(&t);
                    return;
                }
                Event::SoftBreak | Event::HardBreak => {
                    img.alt.push(' ');
                    return;
                }
                Event::End(TagEnd::Image) => {
                    let finished = self.image_builder.take().expect("image builder present");
                    // If inside a paragraph with preceding text, flush preceding text first
                    if let Some(spans) = self.paragraph_spans.as_mut() {
                        let has_text = spans.iter().any(|s| !s.text.trim().is_empty());
                        if has_text {
                            let preceding = std::mem::take(spans);
                            self.push_block(BlockKind::Paragraph, preceding);
                        }
                    }
                    self.push_block(
                        BlockKind::Image {
                            blob_hash: finished.src,
                            caption: finished.alt.trim().to_string(),
                            width: None,
                            height: None,
                            rotation: 0.0,
                        },
                        Vec::new(),
                    );
                    return;
                }
                _ => return,
            }
        }

        // Capture fenced / indented code block body verbatim
        if let Some(cb) = self.code_builder.as_mut() {
            match event {
                Event::Text(t) => {
                    cb.body.push_str(&t);
                    return;
                }
                Event::End(TagEnd::CodeBlock) => {
                    let mut finished = self.code_builder.take().expect("code builder present");
                    if finished.body.ends_with('\n') {
                        finished.body.pop();
                    }
                    let content = if finished.body.is_empty() {
                        Vec::new()
                    } else {
                        vec![RichTextSpan::plain(finished.body)]
                    };
                    self.push_block(
                        BlockKind::Code {
                            language: finished.language,
                            caption: String::new(),
                            line_numbers: true,
                            wrap: false,
                            preview_mode: CodePreviewMode::Code,
                        },
                        content,
                    );
                    return;
                }
                _ => return,
            }
        }

        match event {
            Event::Start(tag) => self.handle_start(tag),
            Event::End(tag_end) => self.handle_end(tag_end),
            Event::Text(t) => {
                let marks = self.marks.clone();
                if let Some(target) = self.active_inline_target() {
                    target.push(RichTextSpan {
                        text: t.to_string(),
                        marks,
                    });
                }
            }
            Event::Code(code) => {
                let mut marks = self.marks.clone();
                marks.code = true;
                if let Some(target) = self.active_inline_target() {
                    target.push(RichTextSpan {
                        text: code.to_string(),
                        marks,
                    });
                }
            }
            Event::InlineMath(eq) => {
                let mut marks = self.marks.clone();
                let eq_str = eq.trim().to_string();
                marks.inline_latex = Some(eq_str.clone());
                if let Some(target) = self.active_inline_target() {
                    target.push(RichTextSpan {
                        text: eq_str,
                        marks,
                    });
                }
            }
            Event::DisplayMath(eq) => {
                // Flush any text before display math so $$...$$ becomes a dedicated Latex block
                if let Some(spans) = self.paragraph_spans.as_mut() {
                    let has_text = spans.iter().any(|s| !s.text.trim().is_empty());
                    if has_text {
                        let preceding = std::mem::take(spans);
                        self.push_block(BlockKind::Paragraph, preceding);
                    }
                }
                self.push_block(
                    BlockKind::Latex {
                        equation: eq.trim().to_string(),
                    },
                    Vec::new(),
                );
            }
            Event::SoftBreak => {
                let sep = if !self.blockquote_stack.is_empty() {
                    "\n"
                } else {
                    " "
                };
                let marks = self.marks.clone();
                if let Some(target) = self.active_inline_target() {
                    target.push(RichTextSpan {
                        text: sep.to_string(),
                        marks,
                    });
                }
            }
            Event::HardBreak => {
                let marks = self.marks.clone();
                if let Some(target) = self.active_inline_target() {
                    target.push(RichTextSpan {
                        text: "\n".to_string(),
                        marks,
                    });
                }
            }
            Event::Rule => {
                self.push_block(BlockKind::Divider, Vec::new());
            }
            Event::TaskListMarker(checked) => {
                if let Some(item) = self.item_stack.last() {
                    self.blocks[item.block_idx].kind = BlockKind::TodoList {
                        checked,
                        collapsed: false,
                    };
                }
            }
            Event::InlineHtml(html) | Event::Html(html) => {
                let trimmed = html.trim().to_ascii_lowercase();
                if trimmed == "<u>" {
                    self.marks.underline = true;
                } else if trimmed == "</u>" {
                    self.marks.underline = false;
                }
            }
            Event::FootnoteReference(_) => {}
        }
    }

    fn handle_start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.heading_level = Some(heading_level_u8(level));
                self.paragraph_spans = Some(Vec::new());
            }
            Tag::Paragraph => {
                if let Some(bq) = self.blockquote_stack.last_mut() {
                    if bq.has_para && !bq.spans.is_empty() {
                        bq.spans.push(RichTextSpan::plain("\n"));
                    }
                    bq.has_para = true;
                } else if let Some(item) = self.item_stack.last_mut() {
                    if item.has_text_para && !self.blocks[item.block_idx].content.is_empty() {
                        self.blocks[item.block_idx]
                            .content
                            .push(RichTextSpan::plain("\n"));
                    }
                    item.has_text_para = true;
                } else {
                    self.paragraph_spans = Some(Vec::new());
                }
            }
            Tag::BlockQuote(kind_opt) => {
                self.blockquote_stack.push(BlockQuoteBuilder {
                    gfm_kind: kind_opt,
                    spans: Vec::new(),
                    has_para: false,
                });
            }
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code_builder = Some(CodeBuilder {
                    language,
                    body: String::new(),
                });
            }
            Tag::List(start_num) => {
                self.list_stack.push(ListFrame {
                    ordered: start_num.is_some(),
                });
            }
            Tag::Item => {
                let ordered = self.list_stack.last().is_some_and(|l| l.ordered);
                let kind = if ordered {
                    BlockKind::NumberedList { collapsed: false }
                } else {
                    BlockKind::BulletedList { collapsed: false }
                };
                let idx = self.push_block(kind, Vec::new());
                let block_id = self.blocks[idx].id.clone();
                self.item_stack.push(ItemFrame {
                    block_idx: idx,
                    block_id,
                    has_text_para: false,
                });
            }
            Tag::Table(aligns) => {
                self.table_builder = Some(TableBuilder {
                    alignments: aligns.into_iter().map(map_alignment).collect(),
                    rows: Vec::new(),
                    current_row: None,
                    current_cell: None,
                });
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(tb) = self.table_builder.as_mut() {
                    tb.current_row = Some(Vec::new());
                }
            }
            Tag::TableCell => {
                if let Some(tb) = self.table_builder.as_mut() {
                    tb.current_cell = Some(Vec::new());
                }
            }
            Tag::Strong => self.marks.bold = true,
            Tag::Emphasis => self.marks.italic = true,
            Tag::Strikethrough => self.marks.strike = true,
            Tag::Link { dest_url, .. } => {
                self.marks.link = Some(dest_url.to_string());
            }
            Tag::Image { dest_url, .. } => {
                self.image_builder = Some(ImageBuilder {
                    src: dest_url.to_string(),
                    alt: String::new(),
                });
            }
            _ => {}
        }
    }

    fn handle_end(&mut self, tag_end: TagEnd) {
        match tag_end {
            TagEnd::Heading(_) => {
                let level = self.heading_level.take().unwrap_or(1);
                let spans = self.paragraph_spans.take().unwrap_or_default();
                self.push_block(
                    BlockKind::Heading {
                        level,
                        collapsed: false,
                    },
                    spans,
                );
            }
            TagEnd::Paragraph => {
                if self.blockquote_stack.is_empty() && self.item_stack.is_empty() {
                    self.flush_paragraph_buffer();
                }
            }
            TagEnd::BlockQuote(_) => {
                if let Some(bq) = self.blockquote_stack.pop() {
                    if let Some(outer) = self.blockquote_stack.last_mut() {
                        if !outer.spans.is_empty() && !bq.spans.is_empty() {
                            outer.spans.push(RichTextSpan::plain("\n"));
                        }
                        outer.spans.extend(bq.spans);
                    } else {
                        self.emit_blockquote(bq);
                    }
                }
            }
            TagEnd::Item => {
                if let Some(item) = self.item_stack.pop() {
                    let finalized = finalize_rich_spans(std::mem::take(
                        &mut self.blocks[item.block_idx].content,
                    ));
                    self.blocks[item.block_idx].content = finalized;
                }
            }
            TagEnd::List(_) => {
                self.list_stack.pop();
            }
            TagEnd::TableCell => {
                if let Some(tb) = self.table_builder.as_mut()
                    && let Some(cell) = tb.current_cell.take()
                    && let Some(row) = tb.current_row.as_mut()
                {
                    row.push(finalize_rich_spans(cell));
                }
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                if let Some(tb) = self.table_builder.as_mut()
                    && let Some(row) = tb.current_row.take()
                    && !row.is_empty()
                {
                    tb.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(tb) = self.table_builder.take() {
                    self.push_block(
                        BlockKind::SimpleTable {
                            headers: true,
                            rows: tb.rows,
                            alignments: tb.alignments,
                        },
                        Vec::new(),
                    );
                }
            }
            TagEnd::Strong => self.marks.bold = false,
            TagEnd::Emphasis => self.marks.italic = false,
            TagEnd::Strikethrough => self.marks.strike = false,
            TagEnd::Link => self.marks.link = None,
            _ => {}
        }
    }

    fn emit_blockquote(&mut self, bq: BlockQuoteBuilder) {
        let mut spans = merge_adjacent_spans(bq.spans);
        if let Some(gfm_kind) = bq.gfm_kind {
            let (icon, tone) = gfm_blockquote_to_callout(gfm_kind);
            trim_leading_whitespace_spans(&mut spans);
            self.push_block(BlockKind::Callout { icon, tone }, spans);
            return;
        }

        // Detect Obsidian / GitHub callout syntax: `> [!NOTE] ...`
        if let Some(first) = spans.first_mut()
            && let Some(caps) = CALLOUT_RE.captures(&first.text)
        {
            let kind_name = caps.get(1).map_or("note", |m| m.as_str()).to_string();
            let rest = caps
                .get(2)
                .map_or("", |m| m.as_str())
                .trim_start_matches(['\n', '\r'])
                .to_string();
            first.text = rest;
            trim_leading_whitespace_spans(&mut spans);
            let (icon, tone) = callout_icon_and_tone(&kind_name);
            self.push_block(BlockKind::Callout { icon, tone }, spans);
            return;
        }

        self.push_block(BlockKind::Quote, spans);
    }
}

/// Parse Markdown into a pre-order [`Vec<Block>`] tree (preserving parent/child links for nested lists).
///
/// Supports H1–H6, paragraphs, inline bold/italic/strikethrough/underline/code/links/`[[wikilinks]]`/
/// `$inline math$`, nested bullet/numbered/todo lists, blockquotes, GitHub/Obsidian callouts
/// (`> [!NOTE]`, `> [!WARNING]`, etc.), fenced code blocks with language, display math (`$$...$$`),
/// horizontal rules (`---`), images, and GFM tables (`SimpleTable`).
#[must_use]
pub fn markdown_to_blocks(md: &str, doc_id: &str) -> Vec<Block> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_MATH);
    options.insert(Options::ENABLE_GFM);

    let parser = Parser::new_ext(md, options);
    let mut state = MdParserState::new(doc_id);
    for event in parser {
        state.handle_event(event);
    }
    state.flush_paragraph_buffer();
    state.blocks
}

fn render_span_md(span: &RichTextSpan) -> String {
    if let Some(eq) = &span.marks.inline_latex {
        return format!("${eq}$");
    }
    if let Some(target) = &span.marks.doc_ref {
        let link = if span.text.is_empty() || span.text == *target {
            format!("[[{target}]]")
        } else {
            format!("[[{target}|{}]]", span.text)
        };
        return wrap_emphasis_marks(link, &span.marks);
    }

    let mut out = if span.marks.code {
        if span.text.contains('`') {
            format!("`` {} ``", span.text)
        } else {
            format!("`{}`", span.text)
        }
    } else {
        span.text.clone()
    };

    out = wrap_emphasis_marks(out, &span.marks);

    if let Some(url) = &span.marks.link {
        out = format!("[{out}]({url})");
    }
    out
}

fn wrap_emphasis_marks(mut inner: String, marks: &TextMarks) -> String {
    if marks.underline {
        inner = format!("<u>{inner}</u>");
    }
    if marks.strike {
        inner = format!("~~{inner}~~");
    }
    if marks.italic {
        inner = format!("*{inner}*");
    }
    if marks.bold {
        inner = format!("**{inner}**");
    }
    inner
}

pub(crate) fn render_spans_md(spans: &[RichTextSpan]) -> String {
    let mut out = String::new();
    for span in spans {
        out.push_str(&render_span_md(span));
    }
    out
}

fn escape_table_cell_md(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', "<br>")
}

fn render_gfm_table_md(
    headers: bool,
    rows: &[Vec<Vec<RichTextSpan>>],
    alignments: &[TextAlign],
) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let col_count = rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(alignments.len());
    if col_count == 0 {
        return String::new();
    }

    let mut lines = Vec::new();
    let format_row = |cells: &[Vec<RichTextSpan>]| -> String {
        let mut parts = Vec::with_capacity(col_count);
        for i in 0..col_count {
            let cell_md = cells
                .get(i)
                .map(|c| escape_table_cell_md(render_spans_md(c).trim()))
                .unwrap_or_default();
            parts.push(cell_md);
        }
        format!("| {} |", parts.join(" | "))
    };

    let sep_row = || -> String {
        let mut parts = Vec::with_capacity(col_count);
        for i in 0..col_count {
            let align = alignments.get(i).copied().unwrap_or(TextAlign::Left);
            parts.push(match align {
                TextAlign::Left => "---",
                TextAlign::Center => ":---:",
                TextAlign::Right => "---:",
            });
        }
        format!("| {} |", parts.join(" | "))
    };

    if headers {
        lines.push(format_row(&rows[0]));
        lines.push(sep_row());
        for row in rows.iter().skip(1) {
            lines.push(format_row(row));
        }
    } else {
        let blank_header: Vec<Vec<RichTextSpan>> = vec![Vec::new(); col_count];
        lines.push(format_row(&blank_header));
        lines.push(sep_row());
        for row in rows {
            lines.push(format_row(row));
        }
    }

    lines.join("\n")
}

pub(crate) fn format_db_cell_text(cell: &DbCellValue, column: &DbColumn) -> String {
    match cell {
        DbCellValue::Empty => String::new(),
        DbCellValue::Text(s) => s.clone(),
        DbCellValue::RichText(spans) => render_spans_md(spans),
        DbCellValue::Number(n) => {
            let base = if (n - n.trunc()).abs() < 1e-9 {
                format!("{n:.0}")
            } else {
                format!("{n:.2}")
            };
            match &column.column_type {
                DbColumnType::Number {
                    format: NumberFormat::Percent,
                } => format!("{base}%"),
                DbColumnType::Number {
                    format: NumberFormat::Currency(code),
                } => format!("{code} {base}"),
                _ => base,
            }
        }
        DbCellValue::Select(opt) => match opt {
            Some(id) => {
                if let DbColumnType::Select { options } = &column.column_type
                    && let Some(o) = options.iter().find(|o| o.id == *id)
                {
                    return o.label.clone();
                }
                id.clone()
            }
            None => String::new(),
        },
        DbCellValue::MultiSelect(ids) => {
            let labels: Vec<String> = ids
                .iter()
                .map(|id| {
                    if let DbColumnType::MultiSelect { options } = &column.column_type
                        && let Some(o) = options.iter().find(|o| o.id == *id)
                    {
                        return o.label.clone();
                    }
                    id.clone()
                })
                .collect();
            labels.join(", ")
        }
        DbCellValue::Checkbox(b) => if *b { "[x]" } else { "[ ]" }.to_string(),
        DbCellValue::Date { start, end, .. } => match end {
            Some(e) if !e.trim().is_empty() => format!("{start} → {e}"),
            _ => start.clone(),
        },
        DbCellValue::Progress(p) => format!("{p}%"),
        DbCellValue::Link { url, title } => match title {
            Some(t) if !t.trim().is_empty() => format!("[{t}]({url})"),
            _ => url.clone(),
        },
        DbCellValue::Timestamp(dt) => dt.format("%Y-%m-%d %H:%M UTC").to_string(),
        DbCellValue::Image { blob_hash, alt } => {
            if alt.trim().is_empty() {
                format!("![]({blob_hash})")
            } else {
                format!("![{alt}]({blob_hash})")
            }
        }
    }
}

fn render_database_md(db: &DatabaseModel) -> String {
    let mut sections = Vec::new();
    if !db.title.trim().is_empty() {
        sections.push(format!("### {}", db.title.trim()));
    }
    if db.columns.is_empty() {
        return sections.join("\n\n");
    }

    let header_cells: Vec<String> = db
        .columns
        .iter()
        .map(|c| escape_table_cell_md(&c.name))
        .collect();
    let sep_cells: Vec<&str> = db
        .columns
        .iter()
        .map(|c| match c.column_type {
            DbColumnType::Number { .. } | DbColumnType::Progress => "---:",
            DbColumnType::Checkbox => ":---:",
            _ => "---",
        })
        .collect();

    let mut ordered_rows = db.rows.clone();
    ordered_rows.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));

    let mut lines = Vec::with_capacity(ordered_rows.len() + 2);
    lines.push(format!("| {} |", header_cells.join(" | ")));
    lines.push(format!("| {} |", sep_cells.join(" | ")));

    for row in &ordered_rows {
        let cells: Vec<String> = db
            .columns
            .iter()
            .map(|col| {
                let cell = match row.cells.get(&col.id) {
                    Some(DbCellValue::Empty) | None => match col.column_type {
                        DbColumnType::CreatedTime => DbCellValue::Timestamp(row.created_at),
                        DbColumnType::UpdatedTime => DbCellValue::Timestamp(row.updated_at),
                        _ => DbCellValue::Empty,
                    },
                    Some(v) => v.clone(),
                };
                escape_table_cell_md(&format_db_cell_text(&cell, col))
            })
            .collect();
        lines.push(format!("| {} |", cells.join(" | ")));
    }

    sections.push(lines.join("\n"));
    sections.join("\n\n")
}

fn fence_for_code(code: &str) -> String {
    let mut max_run = 0usize;
    let mut current = 0usize;
    for ch in code.chars() {
        if ch == '`' {
            current += 1;
            max_run = max_run.max(current);
        } else {
            current = 0;
        }
    }
    "`".repeat(max_run.max(2) + 1)
}

fn is_list_block(kind: &BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::BulletedList { .. }
            | BlockKind::NumberedList { .. }
            | BlockKind::TodoList { .. }
    )
}

fn render_block_sequence(
    block_ids: &[&str],
    block_map: &HashMap<&str, &Block>,
    db_map: &HashMap<&str, &DatabaseModel>,
    indent_spaces: usize,
    visited: &mut HashSet<String>,
    out: &mut String,
) {
    let mut num_index: usize = 0;
    let mut prev_was_list = false;

    for (idx, &id) in block_ids.iter().enumerate() {
        if !visited.insert(id.to_string()) {
            continue;
        }
        let Some(&block) = block_map.get(id) else {
            continue;
        };

        let is_list = is_list_block(&block.kind);
        if matches!(block.kind, BlockKind::NumberedList { .. }) {
            num_index += 1;
        } else {
            num_index = 0;
        }

        if idx > 0 || !out.is_empty() {
            if is_list && (prev_was_list || indent_spaces > 0) {
                out.push('\n');
            } else if !out.is_empty() {
                out.push_str("\n\n");
            }
        }

        let indent = " ".repeat(indent_spaces);
        match &block.kind {
            BlockKind::Paragraph => {
                out.push_str(&render_spans_md(&block.content));
            }
            BlockKind::Heading { level, .. } => {
                let hashes = "#".repeat(usize::from((*level).clamp(1, 6)));
                out.push_str(&format!("{hashes} {}", render_spans_md(&block.content)));
            }
            BlockKind::BulletedList { .. } => {
                out.push_str(&format!("{indent}- {}", render_spans_md(&block.content)));
            }
            BlockKind::NumberedList { .. } => {
                out.push_str(&format!(
                    "{indent}{num_index}. {}",
                    render_spans_md(&block.content)
                ));
            }
            BlockKind::TodoList { checked, .. } => {
                let mark = if *checked { "x" } else { " " };
                out.push_str(&format!(
                    "{indent}- [{mark}] {}",
                    render_spans_md(&block.content)
                ));
            }
            BlockKind::Quote => {
                let body = render_spans_md(&block.content);
                let quoted = body
                    .lines()
                    .map(|l| format!("> {l}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                out.push_str(&quoted);
            }
            BlockKind::Callout { tone, .. } => {
                let tag = if tone.trim().is_empty() {
                    "NOTE".to_string()
                } else {
                    tone.trim().to_ascii_uppercase()
                };
                let body = render_spans_md(&block.content);
                out.push_str(&format!("> [!{tag}]"));
                for line in body.lines() {
                    out.push_str(&format!("\n> {line}"));
                }
            }
            BlockKind::Code { language, .. } => {
                let code = block
                    .content
                    .iter()
                    .map(|s| s.text.as_str())
                    .collect::<String>();
                let fence = fence_for_code(&code);
                out.push_str(&format!("{fence}{language}\n{code}\n{fence}"));
            }
            BlockKind::Latex { equation } => {
                out.push_str(&format!("$$\n{equation}\n$$"));
            }
            BlockKind::Divider => {
                out.push_str("---");
            }
            BlockKind::Image {
                blob_hash, caption, ..
            } => {
                out.push_str(&format!("![{caption}]({blob_hash})"));
            }
            BlockKind::Attachment {
                blob_hash,
                filename,
                ..
            } => {
                out.push_str(&format!("[{filename}]({blob_hash})"));
            }
            BlockKind::Bookmark { url, title, .. } | BlockKind::EmbedWeb { url, title, .. } => {
                let label = if title.trim().is_empty() {
                    url.as_str()
                } else {
                    title.as_str()
                };
                out.push_str(&format!("[{label}]({url})"));
            }
            BlockKind::SimpleTable {
                headers,
                rows,
                alignments,
            } => {
                out.push_str(&render_gfm_table_md(*headers, rows, alignments));
            }
            BlockKind::Database { database_id } => {
                if let Some(db) = db_map.get(database_id.as_str()) {
                    out.push_str(&render_database_md(db));
                } else {
                    out.push_str(&format!("<!-- database:{database_id} -->"));
                }
            }
            BlockKind::EmbedDoc { target_doc_id, .. } => {
                out.push_str(&format!("[[{target_doc_id}]]"));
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
                out.push_str(&format!("[{label}](#surface-{target_element_id})"));
            }
            BlockKind::NoteContainer { title, .. } => {
                if let Some(t) = title
                    && !t.trim().is_empty()
                {
                    out.push_str(&format!("## {}", t.trim()));
                }
            }
        }

        if !block.children.is_empty() {
            let child_refs: Vec<&str> = block.children.iter().map(String::as_str).collect();
            let next_indent_spaces = match &block.kind {
                BlockKind::BulletedList { .. } | BlockKind::TodoList { .. } => indent_spaces + 2,
                BlockKind::NumberedList { .. } => indent_spaces + num_index.to_string().len() + 2,
                _ => indent_spaces,
            };
            render_block_sequence(
                &child_refs,
                block_map,
                db_map,
                next_indent_spaces,
                visited,
                out,
            );
        }

        prev_was_list = is_list;
    }
}

/// Export a document's title, Page [`Block`] tree, and embedded [`DatabaseModel`]s to clean Markdown.
#[must_use]
pub fn blocks_to_markdown(title: &str, blocks: &[Block], databases: &[DatabaseModel]) -> String {
    let block_map: HashMap<&str, &Block> = blocks.iter().map(|b| (b.id.as_str(), b)).collect();
    let db_map: HashMap<&str, &DatabaseModel> =
        databases.iter().map(|d| (d.id.as_str(), d)).collect();

    let root_ids: Vec<&str> = blocks
        .iter()
        .filter(|b| {
            b.parent_id
                .as_deref()
                .is_none_or(|pid| !block_map.contains_key(pid))
        })
        .map(|b| b.id.as_str())
        .collect();

    let mut out = String::new();
    if !title.trim().is_empty() {
        out.push_str(&format!("# {}", title.trim()));
    }

    let mut visited = HashSet::new();
    render_block_sequence(&root_ids, &block_map, &db_map, 0, &mut visited, &mut out);

    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}
