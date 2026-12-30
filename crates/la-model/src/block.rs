//! Page-mode block tree and inline rich-text span models.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::workspace::PaperStock;

/// Unique block identifier within a document (UUID string).
pub type BlockId = String;

/// Horizontal text alignment for table cells and edgeless text blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Rendering mode for preview-capable code blocks (Mermaid, HTML, SVG, LaTeX).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CodePreviewMode {
    #[default]
    Code,
    Preview,
    Split,
}

/// Display style for an embedded reference to another local document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EmbedDocStyle {
    #[default]
    Card,
    SyncedBlock,
    Link,
}

/// Recognized web embed provider (rendered offline-safely or via local iframe preview).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WebEmbedProvider {
    #[default]
    Generic,
    Youtube,
    Vimeo,
    Figma,
    Github,
    Loom,
    Excalidraw,
    Pdf,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Inline formatting, color, link, LaTeX, mention, and comment anchor marks on a text span.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMarks {
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub strike: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub code: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Inline LaTeX expression rendered via local KaTeX.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline_latex: Option<String>,
    /// Bidirectional `@doc` reference storing target `DocId`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_ref: Option<String>,
    /// Inline `@date` reference storing ISO `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_ref: Option<String>,
    /// Anchor referencing a [`crate::doc::LocalComment`] ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<String>,
}

/// A contiguous run of text sharing identical inline [`TextMarks`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RichTextSpan {
    pub text: String,
    #[serde(default)]
    pub marks: TextMarks,
}

impl RichTextSpan {
    /// Create an unmarked plain-text span.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            marks: TextMarks::default(),
        }
    }
}

/// Discriminated union of all 19 AFFiNE local-first Page block variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BlockKind {
    Paragraph,
    Heading {
        /// Heading level 1..=6.
        level: u8,
        #[serde(default)]
        collapsed: bool,
    },
    BulletedList {
        #[serde(default)]
        collapsed: bool,
    },
    NumberedList {
        #[serde(default)]
        collapsed: bool,
    },
    TodoList {
        #[serde(default)]
        checked: bool,
        #[serde(default)]
        collapsed: bool,
    },
    Quote,
    Callout {
        icon: String,
        tone: String,
    },
    Code {
        language: String,
        #[serde(default)]
        caption: String,
        #[serde(default = "default_true")]
        line_numbers: bool,
        #[serde(default)]
        wrap: bool,
        #[serde(default)]
        preview_mode: CodePreviewMode,
    },
    Latex {
        equation: String,
    },
    Divider,
    Image {
        blob_hash: String,
        #[serde(default)]
        caption: String,
        #[serde(default)]
        width: Option<f64>,
        #[serde(default)]
        height: Option<f64>,
        #[serde(default)]
        rotation: f64,
    },
    Attachment {
        blob_hash: String,
        filename: String,
        mime: String,
        size_bytes: u64,
    },
    Bookmark {
        url: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        icon_url: Option<String>,
    },
    SimpleTable {
        #[serde(default = "default_true")]
        headers: bool,
        #[serde(default)]
        rows: Vec<Vec<Vec<RichTextSpan>>>,
        #[serde(default)]
        alignments: Vec<TextAlign>,
    },
    Database {
        database_id: String,
    },
    EmbedDoc {
        target_doc_id: String,
        #[serde(default)]
        style: EmbedDocStyle,
    },
    SurfaceRef {
        target_element_id: String,
        #[serde(default)]
        caption: String,
    },
    EmbedWeb {
        url: String,
        #[serde(default)]
        provider: WebEmbedProvider,
        #[serde(default)]
        title: String,
    },
    /// Note container bridging Page-mode content with an Edgeless `NoteCard`.
    NoteContainer {
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        paper_stock: Option<PaperStock>,
        #[serde(default = "default_true")]
        show_in_page: bool,
    },
}

fn default_true() -> bool {
    true
}

/// A single node in a document's hierarchical block tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub id: BlockId,
    #[serde(default)]
    pub parent_id: Option<BlockId>,
    pub kind: BlockKind,
    #[serde(default)]
    pub content: Vec<RichTextSpan>,
    #[serde(default)]
    pub children: Vec<BlockId>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
