//! Spatial AABB computation, hit-testing, and marquee selection for Edgeless elements.

use la_model::{ConnectorEndpoint, ConnectorMode, EdgelessElement, ElementKind, ShapeType, XYWH};

use crate::connector::{route_connector, sample_cubic_bezier};
use crate::frames::group_bounds;
use crate::mindmap::{hit_test_mindmap_node, layout_mindmap};

/// Normalize a rectangle so that `w >= 0.0` and `h >= 0.0`.
#[must_use]
pub fn normalize_xywh(r: XYWH) -> XYWH {
    let (x, w) = if r.w < 0.0 {
        (r.x + r.w, -r.w)
    } else {
        (r.x, r.w)
    };
    let (y, h) = if r.h < 0.0 {
        (r.y + r.h, -r.h)
    } else {
        (r.y, r.h)
    };
    XYWH::new(x, y, w, h)
}

/// Rotate `pt` clockwise in screen coordinates around `center` by `angle_rad`.
#[must_use]
pub fn rotate_point(pt: [f64; 2], center: [f64; 2], angle_rad: f64) -> [f64; 2] {
    let (sin_a, cos_a) = angle_rad.sin_cos();
    let dx = pt[0] - center[0];
    let dy = pt[1] - center[1];
    [
        center[0] + dx * cos_a - dy * sin_a,
        center[1] + dx * sin_a + dy * cos_a,
    ]
}

/// Inverse-rotate a world point `pt` into the local unrotated frame of an element rotated by `angle_rad`.
#[must_use]
pub fn inverse_rotate_point(pt: [f64; 2], center: [f64; 2], angle_rad: f64) -> [f64; 2] {
    rotate_point(pt, center, -angle_rad)
}

/// Compute the world-space axis-aligned bounding box of a rectangle rotated by `rotate_deg` degrees.
#[must_use]
pub fn rotated_rect_bounds(rect: XYWH, rotate_deg: f64) -> XYWH {
    let norm = normalize_xywh(rect);
    if rotate_deg.abs() <= 1e-9 {
        return norm;
    }
    let rad = rotate_deg.to_radians();
    let center = norm.center();
    let corners = [
        rotate_point([norm.x, norm.y], center, rad),
        rotate_point([norm.right(), norm.y], center, rad),
        rotate_point([norm.right(), norm.bottom()], center, rad),
        rotate_point([norm.x, norm.bottom()], center, rad),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for c in corners {
        min_x = min_x.min(c[0]);
        min_y = min_y.min(c[1]);
        max_x = max_x.max(c[0]);
        max_y = max_y.max(c[1]);
    }
    XYWH::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

/// Union of two axis-aligned bounding rectangles.
#[must_use]
pub fn union_bounds(a: XYWH, b: XYWH) -> XYWH {
    let na = normalize_xywh(a);
    let nb = normalize_xywh(b);
    let min_x = na.x.min(nb.x);
    let min_y = na.y.min(nb.y);
    let max_x = na.right().max(nb.right());
    let max_y = na.bottom().max(nb.bottom());
    XYWH::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

/// Euclidean distance from point `p` to line segment `a`–`b`.
#[must_use]
pub fn point_to_segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a[0] + t * dx;
    let proj_y = a[1] + t * dy;
    (p[0] - proj_x).hypot(p[1] - proj_y)
}

fn polyline_bounds(pts: &[[f64; 2]], pad: f64) -> Option<XYWH> {
    if pts.is_empty() {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &[x, y] in pts {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    let p = pad.max(0.0);
    Some(XYWH::new(
        min_x - p,
        min_y - p,
        (max_x - min_x) + 2.0 * p,
        (max_y - min_y) + 2.0 * p,
    ))
}

fn stroke_points_world(points: &[[f64; 3]], xywh: XYWH, rotate_deg: f64) -> Vec<[f64; 2]> {
    let raw: Vec<[f64; 2]> = points.iter().map(|p| [p[0], p[1]]).collect();
    if rotate_deg.abs() <= 1e-9 || raw.is_empty() {
        return raw;
    }
    let center = if xywh.w.abs() > 1e-6 || xywh.h.abs() > 1e-6 {
        normalize_xywh(xywh).center()
    } else if let Some(b) = polyline_bounds(&raw, 0.0) {
        b.center()
    } else {
        [0.0, 0.0]
    };
    let rad = rotate_deg.to_radians();
    raw.into_iter()
        .map(|p| rotate_point(p, center, rad))
        .collect()
}

/// Compute the world-space AABB of a single Edgeless element.
#[must_use]
pub fn element_bounds(el: &EdgelessElement) -> XYWH {
    match &el.kind {
        ElementKind::Brush {
            points,
            stroke_width,
            ..
        }
        | ElementKind::Highlighter {
            points,
            stroke_width,
            ..
        } => {
            let world_pts = stroke_points_world(points, el.xywh, el.rotate);
            polyline_bounds(&world_pts, stroke_width * 0.5)
                .unwrap_or_else(|| rotated_rect_bounds(el.xywh, el.rotate))
        }
        ElementKind::Connector {
            source,
            target,
            waypoints,
            stroke_width,
            mode,
            ..
        } => {
            let mut pts = Vec::new();
            if *mode == ConnectorMode::Curve && waypoints.len() == 4 {
                pts.extend(sample_cubic_bezier(
                    waypoints[0],
                    waypoints[1],
                    waypoints[2],
                    waypoints[3],
                    16,
                ));
            } else {
                pts.extend_from_slice(waypoints);
            }
            if let ConnectorEndpoint::Point { x, y } = source {
                pts.push([*x, *y]);
            }
            if let ConnectorEndpoint::Point { x, y } = target {
                pts.push([*x, *y]);
            }
            polyline_bounds(&pts, (stroke_width * 0.5).max(1.0))
                .unwrap_or_else(|| normalize_xywh(el.xywh))
        }
        ElementKind::Mindmap {
            layout,
            style,
            root,
        } => {
            let laid = layout_mindmap(root, [el.xywh.x, el.xywh.y], *layout, *style);
            rotated_rect_bounds(laid.bounds, el.rotate)
        }
        ElementKind::NoteCard { .. }
        | ElementKind::StickyNote { .. }
        | ElementKind::EdgelessText { .. }
        | ElementKind::Shape { .. }
        | ElementKind::Frame { .. }
        | ElementKind::Group { .. }
        | ElementKind::MediaEmbed { .. } => rotated_rect_bounds(el.xywh, el.rotate),
    }
}

/// Compute the world-space AABB of an element with access to all canvas elements (resolving
/// live connector routes and group child unions).
#[must_use]
pub fn element_bounds_in_context(
    el: &EdgelessElement,
    all_elements: &[EdgelessElement],
) -> XYWH {
    match &el.kind {
        ElementKind::Connector { stroke_width, .. } => {
            let routed = route_connector(el, all_elements);
            let pts = if routed.mode == ConnectorMode::Curve && routed.waypoints.len() == 4 {
                sample_cubic_bezier(
                    routed.waypoints[0],
                    routed.waypoints[1],
                    routed.waypoints[2],
                    routed.waypoints[3],
                    16,
                )
            } else {
                routed.waypoints
            };
            polyline_bounds(&pts, (stroke_width * 0.5).max(1.0))
                .unwrap_or_else(|| element_bounds(el))
        }
        ElementKind::Group { child_ids, .. } => {
            group_bounds(child_ids, all_elements).unwrap_or_else(|| element_bounds(el))
        }
        _ => element_bounds(el),
    }
}

/// Compute the combined bounding box enclosing all provided elements, or `None` if empty.
#[must_use]
pub fn combined_bounds(elements: &[EdgelessElement]) -> Option<XYWH> {
    let mut iter = elements.iter();
    let first = iter.next()?;
    let mut acc = element_bounds_in_context(first, elements);
    for el in iter {
        acc = union_bounds(acc, element_bounds_in_context(el, elements));
    }
    Some(acc)
}

fn hit_test_polyline(pts: &[[f64; 2]], px: f64, py: f64, threshold: f64) -> bool {
    if pts.is_empty() {
        return false;
    }
    if pts.len() == 1 {
        return (px - pts[0][0]).hypot(py - pts[0][1]) <= threshold;
    }
    pts.windows(2)
        .any(|seg| point_to_segment_distance([px, py], seg[0], seg[1]) <= threshold)
}

fn hit_test_rect(rect: XYWH, lx: f64, ly: f64, tol: f64) -> bool {
    lx >= rect.x - tol && lx <= rect.right() + tol && ly >= rect.y - tol && ly <= rect.bottom() + tol
}

fn hit_test_rounded_rect(rect: XYWH, radius: f64, lx: f64, ly: f64, tol: f64) -> bool {
    let r = radius.clamp(0.0, rect.w.min(rect.h) * 0.5);
    let [cx, cy] = rect.center();
    let hw = rect.w * 0.5;
    let hh = rect.h * 0.5;
    let qx = (lx - cx).abs() - (hw - r);
    let qy = (ly - cy).abs() - (hh - r);
    let sdf = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    sdf <= tol
}

fn hit_test_ellipse(rect: XYWH, lx: f64, ly: f64, tol: f64) -> bool {
    let [cx, cy] = rect.center();
    let rx = rect.w * 0.5 + tol;
    let ry = rect.h * 0.5 + tol;
    if rx <= 1e-9 || ry <= 1e-9 {
        return (lx - cx).hypot(ly - cy) <= tol;
    }
    let nx = (lx - cx) / rx;
    let ny = (ly - cy) / ry;
    nx * nx + ny * ny <= 1.0
}

fn hit_test_diamond(rect: XYWH, lx: f64, ly: f64, tol: f64) -> bool {
    let [cx, cy] = rect.center();
    let hw = rect.w * 0.5;
    let hh = rect.h * 0.5;
    if hw > 1e-9 && hh > 1e-9 && ((lx - cx).abs() / hw + (ly - cy).abs() / hh) <= 1.0 {
        return true;
    }
    let top = [cx, rect.y];
    let right = [rect.right(), cy];
    let bottom = [cx, rect.bottom()];
    let left = [rect.x, cy];
    let edges = [(top, right), (right, bottom), (bottom, left), (left, top)];
    edges
        .iter()
        .any(|&(a, b)| point_to_segment_distance([lx, ly], a, b) <= tol)
}

fn cross_sign(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (p[0] - b[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (p[1] - b[1])
}

fn hit_test_triangle(rect: XYWH, lx: f64, ly: f64, tol: f64) -> bool {
    let p = [lx, ly];
    let p0 = [rect.center()[0], rect.y];
    let p1 = [rect.right(), rect.bottom()];
    let p2 = [rect.x, rect.bottom()];

    let d1 = cross_sign(p, p0, p1);
    let d2 = cross_sign(p, p1, p2);
    let d3 = cross_sign(p, p2, p0);
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    if !(has_neg && has_pos) {
        return true;
    }

    let edges = [(p0, p1), (p1, p2), (p2, p0)];
    edges
        .iter()
        .any(|&(a, b)| point_to_segment_distance(p, a, b) <= tol)
}

fn hit_test_element(
    el: &EdgelessElement,
    all_elements: &[EdgelessElement],
    x: f64,
    y: f64,
    tol: f64,
) -> bool {
    match &el.kind {
        ElementKind::Shape {
            shape_type,
            radius,
            ..
        } => {
            let rect = normalize_xywh(el.xywh);
            let [lx, ly] = if el.rotate.abs() > 1e-9 {
                inverse_rotate_point([x, y], rect.center(), el.rotate.to_radians())
            } else {
                [x, y]
            };
            match shape_type {
                ShapeType::Rect => hit_test_rect(rect, lx, ly, tol),
                ShapeType::RoundedRect => hit_test_rounded_rect(rect, *radius, lx, ly, tol),
                ShapeType::Ellipse => hit_test_ellipse(rect, lx, ly, tol),
                ShapeType::Diamond => hit_test_diamond(rect, lx, ly, tol),
                ShapeType::Triangle => hit_test_triangle(rect, lx, ly, tol),
            }
        }
        ElementKind::Brush {
            points,
            stroke_width,
            ..
        }
        | ElementKind::Highlighter {
            points,
            stroke_width,
            ..
        } => {
            if points.is_empty() {
                let rect = normalize_xywh(el.xywh);
                let [lx, ly] = if el.rotate.abs() > 1e-9 {
                    inverse_rotate_point([x, y], rect.center(), el.rotate.to_radians())
                } else {
                    [x, y]
                };
                return hit_test_rect(rect, lx, ly, tol);
            }
            let world_pts = stroke_points_world(points, el.xywh, el.rotate);
            let hit_radius = (stroke_width * 0.5).max(1.5) + tol;
            hit_test_polyline(&world_pts, x, y, hit_radius)
        }
        ElementKind::Connector { stroke_width, .. } => {
            let routed = route_connector(el, all_elements);
            let hit_radius = (stroke_width * 0.5).max(2.0) + tol;
            let pts = if routed.mode == ConnectorMode::Curve && routed.waypoints.len() == 4 {
                sample_cubic_bezier(
                    routed.waypoints[0],
                    routed.waypoints[1],
                    routed.waypoints[2],
                    routed.waypoints[3],
                    24,
                )
            } else {
                routed.waypoints
            };
            hit_test_polyline(&pts, x, y, hit_radius)
        }
        ElementKind::Mindmap {
            layout,
            style,
            root,
        } => {
            let [lx, ly] = if el.rotate.abs() > 1e-9 {
                let laid = layout_mindmap(root, [el.xywh.x, el.xywh.y], *layout, *style);
                inverse_rotate_point([x, y], laid.bounds.center(), el.rotate.to_radians())
            } else {
                [x, y]
            };
            hit_test_mindmap_node(root, [el.xywh.x, el.xywh.y], *layout, *style, lx, ly, tol)
                .is_some()
        }
        ElementKind::Group { child_ids, .. } => {
            let rect = if el.xywh.w.abs() > 1e-6 || el.xywh.h.abs() > 1e-6 {
                normalize_xywh(el.xywh)
            } else if let Some(gb) = group_bounds(child_ids, all_elements) {
                gb
            } else {
                return false;
            };
            let [lx, ly] = if el.rotate.abs() > 1e-9 {
                inverse_rotate_point([x, y], rect.center(), el.rotate.to_radians())
            } else {
                [x, y]
            };
            hit_test_rect(rect, lx, ly, tol)
        }
        ElementKind::NoteCard { .. }
        | ElementKind::StickyNote { .. }
        | ElementKind::EdgelessText { .. }
        | ElementKind::Frame { .. }
        | ElementKind::MediaEmbed { .. } => {
            let rect = normalize_xywh(el.xywh);
            let [lx, ly] = if el.rotate.abs() > 1e-9 {
                inverse_rotate_point([x, y], rect.center(), el.rotate.to_radians())
            } else {
                [x, y]
            };
            hit_test_rect(rect, lx, ly, tol)
        }
    }
}

/// Hit-test a world coordinate `(x, y)` against all canvas elements, returning the topmost
/// matching element ID ordered by `z_index` descending (tie-breaking by later slice index).
#[must_use]
pub fn hit_test_point(
    elements: &[EdgelessElement],
    x: f64,
    y: f64,
    tolerance: f64,
) -> Option<String> {
    let tol = tolerance.max(0.0);
    let mut order: Vec<usize> = (0..elements.len()).collect();
    order.sort_by(|&a, &b| {
        elements[b]
            .z_index
            .cmp(&elements[a].z_index)
            .then_with(|| b.cmp(&a))
    });

    for idx in order {
        let el = &elements[idx];
        if hit_test_element(el, elements, x, y, tol) {
            return Some(el.id.clone());
        }
    }
    None
}

/// Return the IDs of all elements whose world bounding box intersects `rect` (handling inverted
/// drag rectangles with negative width or height).
#[must_use]
pub fn marquee_select(elements: &[EdgelessElement], rect: XYWH) -> Vec<String> {
    let norm = normalize_xywh(rect);
    elements
        .iter()
        .filter(|el| element_bounds_in_context(el, elements).intersects(&norm))
        .map(|el| el.id.clone())
        .collect()
}
