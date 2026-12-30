//! Smart snapping with alignment guide lines, multi-element alignment, distribution,
//! and z-index stacking operations.

use std::collections::HashSet;

use la_model::{CanvasAlignment, EdgelessElement, XYWH, ZOrderAction};
use serde::{Deserialize, Serialize};

use crate::geometry::{element_bounds_in_context, normalize_xywh};

/// Orientation of a visual alignment guide line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideOrientation {
    Horizontal,
    Vertical,
}

/// Visual alignment guide line emitted during smart snapping.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideLine {
    pub orientation: GuideOrientation,
    /// Constant coordinate along the snapped axis (`x` for `Vertical`, `y` for `Horizontal`).
    pub position: f64,
    /// Span start along the perpendicular axis (`y_min` for `Vertical`, `x_min` for `Horizontal`).
    pub start: f64,
    /// Span end along the perpendicular axis (`y_max` for `Vertical`, `x_max` for `Horizontal`).
    pub end: f64,
}

/// Result of snapping a moving rectangle against peer elements and/or a grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapResult {
    pub x: f64,
    pub y: f64,
    pub snapped_x: bool,
    pub snapped_y: bool,
    pub guides: Vec<GuideLine>,
}

/// Alignment edge or center mode for multi-element alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlignMode {
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
}

/// Distribution axis for multi-element equal spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DistributeAxis {
    Horizontal,
    Vertical,
}

fn x_anchors(r: XYWH) -> [f64; 3] {
    [r.x, r.x + r.w * 0.5, r.right()]
}

fn y_anchors(r: XYWH) -> [f64; 3] {
    [r.y, r.y + r.h * 0.5, r.bottom()]
}

fn merge_guide(guides: &mut Vec<GuideLine>, guide: GuideLine) {
    for existing in guides.iter_mut() {
        if existing.orientation == guide.orientation
            && (existing.position - guide.position).abs() <= 1e-5
        {
            existing.start = existing.start.min(guide.start);
            existing.end = existing.end.max(guide.end);
            return;
        }
    }
    guides.push(guide);
}

/// Compute smart snapped `(x, y)` coordinates and alignment [`GuideLine`]s for a `moving`
/// rectangle relative to `others` and an optional grid interval.
///
/// Peer edge/center alignment takes priority over grid snapping on each axis independently.
#[must_use]
pub fn compute_snap_and_guides(
    moving: XYWH,
    others: &[XYWH],
    grid_size: Option<f64>,
    threshold: f64,
) -> SnapResult {
    let m = normalize_xywh(moving);
    let thresh = threshold.max(0.0);
    let norm_others: Vec<XYWH> = others.iter().copied().map(normalize_xywh).collect();

    let mx = x_anchors(m);
    let my = y_anchors(m);

    // 1. Find closest peer snap on X axis.
    let mut best_dx: Option<(f64, f64)> = None; // (abs_dist, signed_delta)
    for o in &norm_others {
        for &ma in &mx {
            for &oa in &x_anchors(*o) {
                let delta = oa - ma;
                let dist = delta.abs();
                if dist <= thresh
                    && best_dx.is_none_or(|(best_d, _)| dist < best_d - 1e-9)
                {
                    best_dx = Some((dist, delta));
                }
            }
        }
    }

    let (snapped_x, did_snap_x) = if let Some((_, dx)) = best_dx {
        (m.x + dx, true)
    } else if let Some(g) = grid_size.filter(|g| g.is_finite() && *g > 0.0) {
        let gx = (m.x / g).round() * g;
        if (gx - m.x).abs() <= thresh {
            (gx, true)
        } else {
            (m.x, false)
        }
    } else {
        (m.x, false)
    };

    // 2. Find closest peer snap on Y axis.
    let mut best_dy: Option<(f64, f64)> = None;
    for o in &norm_others {
        for &ma in &my {
            for &oa in &y_anchors(*o) {
                let delta = oa - ma;
                let dist = delta.abs();
                if dist <= thresh
                    && best_dy.is_none_or(|(best_d, _)| dist < best_d - 1e-9)
                {
                    best_dy = Some((dist, delta));
                }
            }
        }
    }

    let (snapped_y, did_snap_y) = if let Some((_, dy)) = best_dy {
        (m.y + dy, true)
    } else if let Some(g) = grid_size.filter(|g| g.is_finite() && *g > 0.0) {
        let gy = (m.y / g).round() * g;
        if (gy - m.y).abs() <= thresh {
            (gy, true)
        } else {
            (m.y, false)
        }
    } else {
        (m.y, false)
    };

    // 3. Emit alignment guides for every peer edge/center aligned with the snapped rectangle.
    let final_rect = XYWH::new(snapped_x, snapped_y, m.w, m.h);
    let final_mx = x_anchors(final_rect);
    let final_my = y_anchors(final_rect);
    let mut guides = Vec::new();

    for o in &norm_others {
        for &ma in &final_mx {
            for &oa in &x_anchors(*o) {
                if (oa - ma).abs() <= 1e-5 {
                    merge_guide(
                        &mut guides,
                        GuideLine {
                            orientation: GuideOrientation::Vertical,
                            position: oa,
                            start: final_rect.y.min(o.y),
                            end: final_rect.bottom().max(o.bottom()),
                        },
                    );
                }
            }
        }
        for &ma in &final_my {
            for &oa in &y_anchors(*o) {
                if (oa - ma).abs() <= 1e-5 {
                    merge_guide(
                        &mut guides,
                        GuideLine {
                            orientation: GuideOrientation::Horizontal,
                            position: oa,
                            start: final_rect.x.min(o.x),
                            end: final_rect.right().max(o.right()),
                        },
                    );
                }
            }
        }
    }

    SnapResult {
        x: snapped_x,
        y: snapped_y,
        snapped_x: did_snap_x,
        snapped_y: did_snap_y,
        guides,
    }
}

/// Align the elements matching `ids` according to `mode`, returning updated `(id, XYWH)` pairs.
///
/// Requires at least 2 matching elements; returns an empty vector otherwise.
#[must_use]
pub fn align_elements(
    elements: &[EdgelessElement],
    ids: &[String],
    mode: AlignMode,
) -> Vec<(String, XYWH)> {
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let selected: Vec<(&EdgelessElement, XYWH)> = elements
        .iter()
        .filter(|el| id_set.contains(el.id.as_str()))
        .map(|el| (el, element_bounds_in_context(el, elements)))
        .collect();

    if selected.len() < 2 {
        return Vec::new();
    }

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for &(_, b) in &selected {
        min_x = min_x.min(b.x);
        max_x = max_x.max(b.right());
        min_y = min_y.min(b.y);
        max_y = max_y.max(b.bottom());
    }

    let center_x = (min_x + max_x) * 0.5;
    let center_y = (min_y + max_y) * 0.5;

    selected
        .into_iter()
        .map(|(el, b)| {
            let (dx, dy) = match mode {
                AlignMode::Left => (min_x - b.x, 0.0),
                AlignMode::CenterX => (center_x - b.center()[0], 0.0),
                AlignMode::Right => (max_x - b.right(), 0.0),
                AlignMode::Top => (0.0, min_y - b.y),
                AlignMode::CenterY => (0.0, center_y - b.center()[1]),
                AlignMode::Bottom => (0.0, max_y - b.bottom()),
            };
            (
                el.id.clone(),
                XYWH::new(el.xywh.x + dx, el.xywh.y + dy, el.xywh.w, el.xywh.h),
            )
        })
        .collect()
}

/// Equally space the elements matching `ids` along `axis`, preserving the outer two bounds.
///
/// Requires at least 3 matching elements; returns an empty vector otherwise.
#[must_use]
pub fn distribute_elements(
    elements: &[EdgelessElement],
    ids: &[String],
    axis: DistributeAxis,
) -> Vec<(String, XYWH)> {
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut selected: Vec<(&EdgelessElement, XYWH)> = elements
        .iter()
        .filter(|el| id_set.contains(el.id.as_str()))
        .map(|el| (el, element_bounds_in_context(el, elements)))
        .collect();

    if selected.len() < 3 {
        return Vec::new();
    }

    match axis {
        DistributeAxis::Horizontal => {
            selected.sort_by(|(el_a, a), (el_b, b)| {
                a.x.total_cmp(&b.x)
                    .then_with(|| a.center()[0].total_cmp(&b.center()[0]))
                    .then_with(|| el_a.id.cmp(&el_b.id))
            });
            let first_x = selected[0].1.x;
            let last_right = selected[selected.len() - 1].1.right();
            let total_span = last_right - first_x;
            let total_w: f64 = selected.iter().map(|(_, b)| b.w).sum();
            let gap = (total_span - total_w) / (selected.len() - 1) as f64;

            let mut cursor = first_x;
            selected
                .into_iter()
                .map(|(el, b)| {
                    let dx = cursor - b.x;
                    cursor += b.w + gap;
                    (
                        el.id.clone(),
                        XYWH::new(el.xywh.x + dx, el.xywh.y, el.xywh.w, el.xywh.h),
                    )
                })
                .collect()
        }
        DistributeAxis::Vertical => {
            selected.sort_by(|(el_a, a), (el_b, b)| {
                a.y.total_cmp(&b.y)
                    .then_with(|| a.center()[1].total_cmp(&b.center()[1]))
                    .then_with(|| el_a.id.cmp(&el_b.id))
            });
            let first_y = selected[0].1.y;
            let last_bottom = selected[selected.len() - 1].1.bottom();
            let total_span = last_bottom - first_y;
            let total_h: f64 = selected.iter().map(|(_, b)| b.h).sum();
            let gap = (total_span - total_h) / (selected.len() - 1) as f64;

            let mut cursor = first_y;
            selected
                .into_iter()
                .map(|(el, b)| {
                    let dy = cursor - b.y;
                    cursor += b.h + gap;
                    (
                        el.id.clone(),
                        XYWH::new(el.xywh.x, el.xywh.y + dy, el.xywh.w, el.xywh.h),
                    )
                })
                .collect()
        }
    }
}

/// Convenience dispatcher adapting `la_model::CanvasAlignment` onto [`align_elements`] and
/// [`distribute_elements`].
#[must_use]
pub fn apply_canvas_alignment(
    elements: &[EdgelessElement],
    ids: &[String],
    alignment: CanvasAlignment,
) -> Vec<(String, XYWH)> {
    match alignment {
        CanvasAlignment::Left => align_elements(elements, ids, AlignMode::Left),
        CanvasAlignment::CenterH => align_elements(elements, ids, AlignMode::CenterX),
        CanvasAlignment::Right => align_elements(elements, ids, AlignMode::Right),
        CanvasAlignment::Top => align_elements(elements, ids, AlignMode::Top),
        CanvasAlignment::CenterV => align_elements(elements, ids, AlignMode::CenterY),
        CanvasAlignment::Bottom => align_elements(elements, ids, AlignMode::Bottom),
        CanvasAlignment::DistributeH => {
            distribute_elements(elements, ids, DistributeAxis::Horizontal)
        }
        CanvasAlignment::DistributeV => {
            distribute_elements(elements, ids, DistributeAxis::Vertical)
        }
    }
}

/// Reorder `z_index` stacking for elements matching `ids` under `action`.
///
/// Returns `(element_id, new_z_index)` ordered bottom-to-top with strictly increasing z-indices.
/// Returns an empty vector if `elements` is empty or no element matches `ids`.
#[must_use]
pub fn reorder_z_index(
    elements: &[EdgelessElement],
    ids: &[String],
    action: ZOrderAction,
) -> Vec<(String, i64)> {
    if elements.is_empty() || ids.is_empty() {
        return Vec::new();
    }

    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    if !elements.iter().any(|el| id_set.contains(el.id.as_str())) {
        return Vec::new();
    }

    // Canonical bottom-to-top stacking order.
    let mut order: Vec<usize> = (0..elements.len()).collect();
    order.sort_by(|&a, &b| {
        elements[a]
            .z_index
            .cmp(&elements[b].z_index)
            .then_with(|| a.cmp(&b))
    });

    // Build strictly increasing target z-index slots preserving the existing scale.
    let mut z_slots: Vec<i64> = Vec::with_capacity(order.len());
    for (rank, &idx) in order.iter().enumerate() {
        let base_z = elements[idx].z_index;
        let slot = if rank == 0 {
            base_z
        } else {
            base_z.max(z_slots[rank - 1].saturating_add(1))
        };
        z_slots.push(slot);
    }

    let is_selected = |idx: usize| id_set.contains(elements[idx].id.as_str());

    match action {
        ZOrderAction::BringToFront => {
            let mut unselected = Vec::with_capacity(order.len());
            let mut selected = Vec::new();
            for idx in order {
                if is_selected(idx) {
                    selected.push(idx);
                } else {
                    unselected.push(idx);
                }
            }
            unselected.extend(selected);
            order = unselected;
        }
        ZOrderAction::SendToBack => {
            let mut selected = Vec::new();
            let mut unselected = Vec::with_capacity(order.len());
            for idx in order {
                if is_selected(idx) {
                    selected.push(idx);
                } else {
                    unselected.push(idx);
                }
            }
            selected.extend(unselected);
            order = selected;
        }
        ZOrderAction::BringForward => {
            if order.len() >= 2 {
                for i in (0..order.len() - 1).rev() {
                    if is_selected(order[i]) && !is_selected(order[i + 1]) {
                        order.swap(i, i + 1);
                    }
                }
            }
        }
        ZOrderAction::SendBackward => {
            if order.len() >= 2 {
                for i in 1..order.len() {
                    if is_selected(order[i]) && !is_selected(order[i - 1]) {
                        order.swap(i, i - 1);
                    }
                }
            }
        }
    }

    order
        .into_iter()
        .zip(z_slots)
        .map(|(idx, new_z)| (elements[idx].id.clone(), new_z))
        .collect()
}
