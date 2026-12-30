//! Frame element capture, presentation slide ordering, and group bounding boxes.

use std::collections::HashSet;

use la_model::{EdgelessElement, ElementKind, FramePreset, XYWH};

use crate::geometry::{
    element_bounds, element_bounds_in_context, inverse_rotate_point, normalize_xywh, union_bounds,
};

/// Return the IDs of all non-frame elements whose bounding center lies inside `frame`.
///
/// Returns an empty vector if `frame` is not an [`ElementKind::Frame`].
#[must_use]
pub fn frame_captured_elements(
    frame: &EdgelessElement,
    all_elements: &[EdgelessElement],
) -> Vec<String> {
    if !matches!(frame.kind, ElementKind::Frame { .. }) {
        return Vec::new();
    }

    let frame_rect = normalize_xywh(frame.xywh);
    let frame_center = frame_rect.center();
    let rot_rad = frame.rotate.to_radians();

    let mut captured = Vec::new();
    for el in all_elements {
        if el.id == frame.id || matches!(el.kind, ElementKind::Frame { .. }) {
            continue;
        }
        let center = element_bounds_in_context(el, all_elements).center();
        let local_center = if rot_rad.abs() > 1e-9 {
            inverse_rotate_point(center, frame_center, rot_rad)
        } else {
            center
        };
        if frame_rect.contains_point(local_center[0], local_center[1]) {
            captured.push(el.id.clone());
        }
    }

    captured
}

/// Return all [`ElementKind::Frame`] elements sorted in presentation slide order:
/// ascending by `Frame.order`, tie-breaking by `xywh.y`, then `xywh.x`, then `id`.
#[must_use]
pub fn ordered_presentation_frames(elements: &[EdgelessElement]) -> Vec<&EdgelessElement> {
    let mut frames: Vec<(i32, &EdgelessElement)> = elements
        .iter()
        .filter_map(|el| match el.kind {
            ElementKind::Frame { order, .. } => Some((order, el)),
            _ => None,
        })
        .collect();

    frames.sort_by(|(order_a, a), (order_b, b)| {
        order_a
            .cmp(order_b)
            .then_with(|| a.xywh.y.total_cmp(&b.xywh.y))
            .then_with(|| a.xywh.x.total_cmp(&b.xywh.x))
            .then_with(|| a.id.cmp(&b.id))
    });

    frames.into_iter().map(|(_, el)| el).collect()
}

/// Compute the combined world-space bounding box of the elements referenced by `group_child_ids`.
///
/// Recursively resolves nested groups while guarding against cycles. Returns `None` if no
/// referenced child elements exist.
#[must_use]
pub fn group_bounds(
    group_child_ids: &[String],
    all_elements: &[EdgelessElement],
) -> Option<XYWH> {
    let mut visited = HashSet::new();
    group_bounds_inner(group_child_ids, all_elements, &mut visited)
}

fn group_bounds_inner<'a>(
    group_child_ids: &[String],
    all_elements: &'a [EdgelessElement],
    visited: &mut HashSet<&'a str>,
) -> Option<XYWH> {
    let id_set: HashSet<&str> = group_child_ids.iter().map(String::as_str).collect();
    let mut acc: Option<XYWH> = None;

    for el in all_elements {
        if !id_set.contains(el.id.as_str()) {
            continue;
        }
        if !visited.insert(el.id.as_str()) {
            continue;
        }
        let maybe_b = match &el.kind {
            ElementKind::Group { child_ids, .. } => {
                group_bounds_inner(child_ids, all_elements, visited).or_else(|| {
                    if el.xywh.w.abs() > 1e-6 || el.xywh.h.abs() > 1e-6 {
                        Some(element_bounds(el))
                    } else {
                        None
                    }
                })
            }
            ElementKind::Connector { .. } => Some(element_bounds_in_context(el, all_elements)),
            _ => Some(element_bounds(el)),
        };
        if let Some(b) = maybe_b {
            acc = Some(match acc {
                Some(prev) => union_bounds(prev, b),
                None => b,
            });
        }
    }

    acc
}

/// Standard world-space canvas dimensions `(width, height)` for built-in [`FramePreset`] values.
#[must_use]
pub const fn frame_preset_size(preset: FramePreset) -> Option<(f64, f64)> {
    match preset {
        FramePreset::Custom => None,
        FramePreset::Presentation16x9 => Some((1280.0, 720.0)),
        FramePreset::Presentation4x3 => Some((1024.0, 768.0)),
        FramePreset::A4Portrait => Some((794.0, 1123.0)),
        FramePreset::A4Landscape => Some((1123.0, 794.0)),
        FramePreset::Letter => Some((816.0, 1056.0)),
        FramePreset::Square => Some((800.0, 800.0)),
    }
}
