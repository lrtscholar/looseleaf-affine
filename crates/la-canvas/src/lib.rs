//! Edgeless infinite-canvas geometry engine for Looseleaf AFFiNE.
//!
//! Provides pure, deterministic 2D algorithms for:
//! - Spatial AABB calculation, hit-testing (rotated shapes, brush/highlighter strokes, connectors,
//!   and mindmap node boxes), and marquee selection (`geometry`).
//! - Smart snapping with alignment guide lines, multi-selection alignment & distribution, and
//!   z-index stacking (`layout`).
//! - Magnetic anchor port resolution, obstacle-clearing orthogonal elbows, smooth cubic Beziers,
//!   and live connector rerouting (`connector`).
//! - Non-overlapping `Right`, `Left`, and `Balanced` mindmap auto-layout with collapse handling
//!   and tree mutation helpers (`mindmap`).
//! - Frame element capture, presentation slide ordering, and group bounds (`frames`).
//! - Standalone Looseleaf-styled SVG whiteboard export with deterministic felt-tip scribbled
//!   paths, sticky notes with umber drop shadows and tape strips, and background patterns (`svg`).

pub mod connector;
pub mod frames;
pub mod geometry;
pub mod layout;
pub mod mindmap;
pub mod svg;

pub use la_model;
use thiserror::Error;

/// Crate identifier.
pub const CRATE_NAME: &str = "la-canvas";

/// Structured error type for canvas geometry and layout operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CanvasError {
    #[error("element not found: {0}")]
    ElementNotFound(String),
    #[error("invalid element kind: expected {expected}, found {found}")]
    InvalidElementKind {
        expected: &'static str,
        found: &'static str,
    },
    #[error("mindmap node not found: {0}")]
    MindmapNodeNotFound(String),
    #[error("invalid mindmap operation: {0}")]
    InvalidMindmapOperation(String),
}

pub use connector::{
    AnchorFace, RoutedConnector, anchor_port_point, eval_cubic_bezier, reroute_connected,
    route_connector, sample_cubic_bezier,
};
pub use frames::{
    frame_captured_elements, frame_preset_size, group_bounds, ordered_presentation_frames,
};
pub use geometry::{
    combined_bounds, element_bounds, element_bounds_in_context, hit_test_point,
    inverse_rotate_point, marquee_select, normalize_xywh, point_to_segment_distance, rotate_point,
    rotated_rect_bounds, union_bounds,
};
pub use layout::{
    AlignMode, DistributeAxis, GuideLine, GuideOrientation, SnapResult, align_elements,
    apply_canvas_alignment, compute_snap_and_guides, distribute_elements, reorder_z_index,
};
pub use mindmap::{
    MindmapBranch, MindmapLayoutResult, MindmapNodeBox, MindmapSide, hit_test_mindmap_node,
    layout_mindmap, measure_node_size, mindmap_add_child, mindmap_add_sibling, mindmap_delete_node,
    mindmap_find_node, mindmap_reparent_node, mindmap_toggle_collapse, mindmap_update_text,
};
pub use svg::{escape_xml, export_canvas_svg, export_frame_svg, scribbled_shape_path};
