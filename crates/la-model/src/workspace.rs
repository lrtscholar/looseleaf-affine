//! Workspace metadata, Looseleaf stationery themes, paper stocks, and user settings.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::doc::{CustomPropertyDef, DocId};

/// Unique workspace identifier (UUID string).
pub type WorkspaceId = String;

/// Visual theme palette matching the Looseleaf stationery design system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Warm daylight notebook desk (`:root` default).
    #[default]
    LightDesk,
    /// High-contrast dark chalkboard desk (`.dark`).
    DarkChalkboard,
    /// Deep botanical stationery palette (`[data-theme="forest"]`).
    Forest,
    /// Expressive risograph zine palette (`[data-theme="zine"]`).
    Zine,
}

/// Looseleaf paper stock name (`kebab-case` on the wire to match Looseleaf CSS/TS `StockName`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PaperStock {
    #[default]
    Paper,
    Card,
    Slip,
    IndexCard,
    Graph,
    DotGrid,
    Check,
    Ledger,
    Pad,
    Kraft,
    Napkin,
    StickyYellow,
    StickyGreen,
    StickyOrange,
    StickyPink,
    StickyBlue,
    Photo,
    Parchment,
    Receipt,
}

/// Layout spacing density (`[data-density="..."]` in Looseleaf).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
    Calm,
}

/// Motion preference for ink boil, tilt, and view transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReducedMotion {
    /// Follow OS `prefers-reduced-motion`.
    #[default]
    System,
    /// Minimize animations and disable ink boil.
    Reduce,
    /// Always enable full tactile motion.
    Full,
}

/// Typography voice available for documents and canvas text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FontFamily {
    /// Looseleaf Kevin Sans Hand.
    #[default]
    Hand,
    /// Looseleaf Kevin Sans Script.
    Script,
    /// Looseleaf Kevin Sans Type (typewriter cadence).
    Type,
    /// Locally bundled IBM Plex Mono.
    Mono,
    /// Clean geometric sans-serif fallback stack.
    Sans,
    /// Editorial serif fallback stack.
    Serif,
}

/// Default document mode when creating a new doc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DefaultDocMode {
    #[default]
    Page,
    Edgeless,
    Ask,
}

/// Background surface pattern for the Edgeless infinite canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EdgelessBackground {
    #[default]
    DotGrid,
    Graph,
    Blank,
    Desk,
}

/// Display metadata for a local workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceMeta {
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub avatar_blob_hash: Option<String>,
}

/// Workspace-scoped appearance, editor, journal, and canvas preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSettings {
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub paper_stock: PaperStock,
    #[serde(default)]
    pub density: Density,
    #[serde(default)]
    pub reduced_motion: ReducedMotion,
    #[serde(default)]
    pub font_family: FontFamily,
    #[serde(default = "default_font_size")]
    pub font_size: u16,
    #[serde(default)]
    pub default_doc_mode: DefaultDocMode,
    #[serde(default)]
    pub full_width_default: bool,
    #[serde(default = "default_true")]
    pub display_doc_info: bool,
    #[serde(default = "default_true")]
    pub display_backlinks: bool,
    #[serde(default = "default_true")]
    pub code_line_numbers: bool,
    #[serde(default)]
    pub auto_title_with_date: bool,
    #[serde(default = "default_date_title_format")]
    pub date_title_format: String,
    #[serde(default)]
    pub default_doc_template_id: Option<DocId>,
    #[serde(default)]
    pub default_journal_template_id: Option<DocId>,
    /// 0 = Sunday, 1 = Monday, ..., 6 = Saturday.
    #[serde(default)]
    pub calendar_first_day_of_week: u8,
    #[serde(default)]
    pub edgeless_background: EdgelessBackground,
    #[serde(default = "default_true")]
    pub spellcheck: bool,
    #[serde(default = "default_snapshot_interval")]
    pub auto_snapshot_interval_mins: u32,
}

fn default_font_size() -> u16 {
    16
}

fn default_true() -> bool {
    true
}

fn default_date_title_format() -> String {
    "YYYY-MM-DD".to_string()
}

fn default_snapshot_interval() -> u32 {
    15
}

impl Default for WorkspaceSettings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            paper_stock: PaperStock::default(),
            density: Density::default(),
            reduced_motion: ReducedMotion::default(),
            font_family: FontFamily::default(),
            font_size: default_font_size(),
            default_doc_mode: DefaultDocMode::default(),
            full_width_default: false,
            display_doc_info: true,
            display_backlinks: true,
            code_line_numbers: true,
            auto_title_with_date: false,
            date_title_format: default_date_title_format(),
            default_doc_template_id: None,
            default_journal_template_id: None,
            calendar_first_day_of_week: 0,
            edgeless_background: EdgelessBackground::default(),
            spellcheck: true,
            auto_snapshot_interval_mins: default_snapshot_interval(),
        }
    }
}

/// Top-level local workspace record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: WorkspaceId,
    pub meta: WorkspaceMeta,
    #[serde(default)]
    pub settings: WorkspaceSettings,
    #[serde(default)]
    pub custom_properties: Vec<CustomPropertyDef>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
