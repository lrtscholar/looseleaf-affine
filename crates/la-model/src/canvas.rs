//! Edgeless infinite-canvas elements, geometry, connectors, brush strokes, mindmaps, and frames.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::block::{BlockId, RichTextSpan, TextAlign};
use crate::workspace::{FontFamily, PaperStock};

/// Unique Edgeless canvas element identifier (UUID string).
pub type ElementId = String;

/// Axis-aligned bounding rectangle in canvas world coordinates.
#[allow(clippy::upper_case_acronyms)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XYWH {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl XYWH {
    /// Construct a new bounding rectangle.
    #[must_use]
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// Right edge (`x + w`).
    #[must_use]
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    /// Bottom edge (`y + h`).
    #[must_use]
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// Geometric center point `[cx, cy]`.
    #[must_use]
    pub fn center(&self) -> [f64; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }

    /// Returns `true` if the point `(px, py)` lies inside or on the rectangle.
    #[must_use]
    pub fn contains_point(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    /// Returns `true` if two rectangles overlap.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.x <= other.right()
            && self.right() >= other.x
            && self.y <= other.bottom()
            && self.bottom() >= other.y
    }
}

/// Persisted camera state of an Edgeless canvas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        }
    }
}

/// Looseleaf sticky-note color palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StickyColor {
    #[default]
    Yellow,
    Green,
    Orange,
    Pink,
    Blue,
}

/// Primitive geometric shape variants on the Edgeless canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShapeType {
    #[default]
    Rect,
    RoundedRect,
    Ellipse,
    Diamond,
    Triangle,
}

/// Stroke aesthetic for shapes (hand-drawn Looseleaf ink vs clean vector).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShapeStyle {
    #[default]
    Scribbled,
    General,
}

/// Routing geometry for canvas connectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectorMode {
    Straight,
    #[default]
    Orthogonal,
    Curve,
}

/// Endpoint marker decoration for connectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PointStyle {
    #[default]
    None,
    Arrow,
    Triangle,
    Circle,
    Diamond,
}

/// Either an element-anchored connection (normalized `[0..1, 0..1]` box anchor) or a free point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ConnectorEndpoint {
    Element {
        element_id: ElementId,
        /// Normalized `[ax, ay]` coordinates in `0.0..=1.0` relative to the target element's `XYWH`.
        anchor: [f64; 2],
    },
    Point {
        x: f64,
        y: f64,
    },
}

/// Freehand drawing implement texture and pressure profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PenKind {
    #[default]
    Felt,
    Graphite,
    Marker,
}

/// Mindmap branch layout direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MindmapLayout {
    #[default]
    Right,
    Left,
    Balanced,
}

/// Mindmap visual styling preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MindmapStyle {
    #[default]
    One,
    Two,
    Three,
    Four,
}

/// Recursive tree node inside an Edgeless mindmap element.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MindmapNode {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub children: Vec<MindmapNode>,
}

/// Presentation / paper aspect-ratio preset for Edgeless frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FramePreset {
    #[default]
    Custom,
    Presentation16x9,
    Presentation4x3,
    A4Portrait,
    A4Landscape,
    Letter,
    Square,
}

/// Alignment and distribution command for multi-selected canvas elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CanvasAlignment {
    Left,
    CenterH,
    Right,
    Top,
    CenterV,
    Bottom,
    DistributeH,
    DistributeV,
}

/// Z-index stacking mutation for canvas elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ZOrderAction {
    BringToFront,
    BringForward,
    SendBackward,
    SendToBack,
}

/// Discriminated union of all 11 Edgeless infinite-canvas element variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ElementKind {
    /// Rich document note card bridged to a [`crate::block::BlockKind::NoteContainer`].
    NoteCard {
        block_id: BlockId,
        #[serde(default)]
        stock: PaperStock,
        #[serde(default = "default_true")]
        show_in_page: bool,
        #[serde(default)]
        collapsed: bool,
    },
    StickyNote {
        text: String,
        #[serde(default)]
        color: StickyColor,
        #[serde(default = "default_true")]
        tilted: bool,
    },
    EdgelessText {
        spans: Vec<RichTextSpan>,
        font_size: f64,
        #[serde(default)]
        font_family: FontFamily,
        color: String,
        #[serde(default)]
        align: TextAlign,
    },
    Shape {
        #[serde(default)]
        shape_type: ShapeType,
        #[serde(default)]
        style: ShapeStyle,
        #[serde(default)]
        fill: Option<String>,
        stroke: String,
        stroke_width: f64,
        #[serde(default)]
        dashed: bool,
        #[serde(default)]
        text: String,
        #[serde(default = "default_shape_font_size")]
        font_size: f64,
        #[serde(default)]
        radius: f64,
    },
    Connector {
        #[serde(default)]
        mode: ConnectorMode,
        source: ConnectorEndpoint,
        target: ConnectorEndpoint,
        #[serde(default)]
        front_style: PointStyle,
        #[serde(default)]
        rear_style: PointStyle,
        stroke: String,
        stroke_width: f64,
        #[serde(default)]
        dashed: bool,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        waypoints: Vec<[f64; 2]>,
    },
    /// Pressure-sensitive ink stroke; each point is `[x, y, pressure]`.
    Brush {
        points: Vec<[f64; 3]>,
        color: String,
        stroke_width: f64,
        #[serde(default)]
        pen_kind: PenKind,
    },
    /// Translucent marker highlighter stroke; each point is `[x, y, pressure]`.
    Highlighter {
        points: Vec<[f64; 3]>,
        color: String,
        stroke_width: f64,
    },
    Mindmap {
        #[serde(default)]
        layout: MindmapLayout,
        #[serde(default)]
        style: MindmapStyle,
        root: Box<MindmapNode>,
    },
    Frame {
        title: String,
        #[serde(default)]
        background: Option<String>,
        #[serde(default)]
        preset: FramePreset,
        #[serde(default)]
        order: i32,
    },
    Group {
        title: String,
        #[serde(default)]
        child_ids: Vec<ElementId>,
    },
    /// Canvas media card referencing an Image / Attachment / EmbedWeb / Bookmark block.
    MediaEmbed {
        block_id: BlockId,
    },
}

fn default_true() -> bool {
    true
}

fn default_shape_font_size() -> f64 {
    16.0
}

fn default_opacity() -> f64 {
    1.0
}

/// Top-level element stored on an Edgeless canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgelessElement {
    pub id: ElementId,
    pub xywh: XYWH,
    #[serde(default)]
    pub rotate: f64,
    #[serde(default)]
    pub z_index: i64,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub group_id: Option<ElementId>,
    #[serde(default)]
    pub frame_id: Option<ElementId>,
    pub kind: ElementKind,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
