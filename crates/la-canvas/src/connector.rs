//! Smart connector auto-routing with magnetic anchor ports, obstacle-clearing
//! orthogonal elbows, smooth cubic Beziers, and live rerouting.

use std::collections::HashSet;

use la_model::{ConnectorEndpoint, ConnectorMode, EdgelessElement, ElementKind, XYWH};
use serde::{Deserialize, Serialize};

use crate::geometry::{element_bounds, inverse_rotate_point, normalize_xywh, rotate_point};

/// Magnetic attachment face on a source or target element box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnchorFace {
    North,
    South,
    East,
    West,
    Auto,
}

impl AnchorFace {
    /// Unit outward normal vector `[nx, ny]` for a cardinal face (`Auto` yields `[0.0, 0.0]`).
    #[must_use]
    pub const fn normal(self) -> [f64; 2] {
        match self {
            Self::North => [0.0, -1.0],
            Self::South => [0.0, 1.0],
            Self::East => [1.0, 0.0],
            Self::West => [-1.0, 0.0],
            Self::Auto => [0.0, 0.0],
        }
    }
}

/// Resolved connector geometry ready for hit-testing, rendering, or SVG export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutedConnector {
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub start_face: AnchorFace,
    pub end_face: AnchorFace,
    pub mode: ConnectorMode,
    /// Polyline vertices for `Straight` / `Orthogonal`, or `[start, cp1, cp2, end]` for `Curve`.
    pub waypoints: Vec<[f64; 2]>,
    /// SVG `<path d="...">` command string.
    pub svg_path: String,
    /// World-space `[x, y]` midpoint position for connector labels.
    pub label_position: [f64; 2],
    /// Outgoing tangent angle in radians at `start`.
    pub start_angle: f64,
    /// Incoming tangent angle in radians arriving at `end`.
    pub end_angle: f64,
}

const DEFAULT_STUB: f64 = 24.0;
const OBSTACLE_CLEARANCE: f64 = 16.0;

/// Compute the magnetic port coordinates and resolved cardinal face on `bounds`.
///
/// When `face == AnchorFace::Auto`, selects the nearest face pointing toward `toward`.
#[must_use]
pub fn anchor_port_point(
    bounds: XYWH,
    face: AnchorFace,
    toward: [f64; 2],
) -> ([f64; 2], AnchorFace) {
    let r = normalize_xywh(bounds);
    let c = r.center();
    let resolved_face = match face {
        AnchorFace::Auto => nearest_face_toward(r, toward),
        explicit => explicit,
    };
    let pt = match resolved_face {
        AnchorFace::North => [c[0], r.y],
        AnchorFace::South => [c[0], r.bottom()],
        AnchorFace::East => [r.right(), c[1]],
        AnchorFace::West => [r.x, c[1]],
        AnchorFace::Auto => c,
    };
    (pt, resolved_face)
}

fn nearest_face_toward(rect: XYWH, toward: [f64; 2]) -> AnchorFace {
    let c = rect.center();
    let dx = toward[0] - c[0];
    let dy = toward[1] - c[1];
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 {
            AnchorFace::East
        } else {
            AnchorFace::West
        }
    } else if dy >= 0.0 {
        AnchorFace::South
    } else {
        AnchorFace::North
    }
}

fn vector_to_cardinal(dx: f64, dy: f64) -> AnchorFace {
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 {
            AnchorFace::East
        } else {
            AnchorFace::West
        }
    } else if dy >= 0.0 {
        AnchorFace::South
    } else {
        AnchorFace::North
    }
}

fn find_element<'a>(elements: &'a [EdgelessElement], id: &str) -> Option<&'a EdgelessElement> {
    elements.iter().find(|e| e.id == id)
}

fn endpoint_reference_center(
    endpoint: &ConnectorEndpoint,
    all_elements: &[EdgelessElement],
    fallback: [f64; 2],
) -> [f64; 2] {
    match endpoint {
        ConnectorEndpoint::Point { x, y } => [*x, *y],
        ConnectorEndpoint::Element { element_id, .. } => {
            if let Some(el) = find_element(all_elements, element_id) {
                element_bounds(el).center()
            } else {
                fallback
            }
        }
    }
}

fn resolve_element_port(
    el: &EdgelessElement,
    anchor: [f64; 2],
    toward_world: [f64; 2],
    force_auto_face: Option<AnchorFace>,
) -> ([f64; 2], AnchorFace) {
    let uses_world_bounds = matches!(
        el.kind,
        ElementKind::Mindmap { .. } | ElementKind::Brush { .. } | ElementKind::Highlighter { .. }
    );
    let local_rect = if uses_world_bounds {
        element_bounds(el)
    } else {
        normalize_xywh(el.xywh)
    };
    let center = local_rect.center();
    let rot_rad = if uses_world_bounds {
        0.0
    } else {
        el.rotate.to_radians()
    };

    let toward_local = if rot_rad.abs() > 1e-9 {
        inverse_rotate_point(toward_world, center, rot_rad)
    } else {
        toward_world
    };

    let ax = anchor[0];
    let ay = anchor[1];
    let is_auto = force_auto_face.is_some()
        || !ax.is_finite()
        || !ay.is_finite()
        || ((ax - 0.5).abs() <= 0.05 && (ay - 0.5).abs() <= 0.05);

    let (local_pt, local_face) = if is_auto {
        let face = force_auto_face.unwrap_or(AnchorFace::Auto);
        anchor_port_point(local_rect, face, toward_local)
    } else {
        let cx = ax.clamp(0.0, 1.0);
        let cy = ay.clamp(0.0, 1.0);
        if cy <= 0.05 {
            ([local_rect.x + cx * local_rect.w, local_rect.y], AnchorFace::North)
        } else if cy >= 0.95 {
            (
                [local_rect.x + cx * local_rect.w, local_rect.bottom()],
                AnchorFace::South,
            )
        } else if cx >= 0.95 {
            (
                [local_rect.right(), local_rect.y + cy * local_rect.h],
                AnchorFace::East,
            )
        } else if cx <= 0.05 {
            ([local_rect.x, local_rect.y + cy * local_rect.h], AnchorFace::West)
        } else {
            // Snap interior off-center anchor magnetically to its nearest face.
            let d_north = cy;
            let d_south = 1.0 - cy;
            let d_west = cx;
            let d_east = 1.0 - cx;
            let min_d = d_north.min(d_south).min(d_west).min(d_east);
            if (min_d - d_north).abs() < 1e-9 {
                ([local_rect.x + cx * local_rect.w, local_rect.y], AnchorFace::North)
            } else if (min_d - d_south).abs() < 1e-9 {
                (
                    [local_rect.x + cx * local_rect.w, local_rect.bottom()],
                    AnchorFace::South,
                )
            } else if (min_d - d_east).abs() < 1e-9 {
                (
                    [local_rect.right(), local_rect.y + cy * local_rect.h],
                    AnchorFace::East,
                )
            } else {
                ([local_rect.x, local_rect.y + cy * local_rect.h], AnchorFace::West)
            }
        }
    };

    if rot_rad.abs() > 1e-9 {
        let world_pt = rotate_point(local_pt, center, rot_rad);
        let [nx, ny] = local_face.normal();
        let (sin_a, cos_a) = rot_rad.sin_cos();
        let wnx = nx * cos_a - ny * sin_a;
        let wny = nx * sin_a + ny * cos_a;
        (world_pt, vector_to_cardinal(wnx, wny))
    } else {
        (local_pt, local_face)
    }
}

/// Evaluate a cubic Bezier curve `B(t)` at parameter `t` in `[0.0, 1.0]`.
#[must_use]
pub fn eval_cubic_bezier(
    p0: [f64; 2],
    p1: [f64; 2],
    p2: [f64; 2],
    p3: [f64; 2],
    t: f64,
) -> [f64; 2] {
    let u = 1.0 - t;
    let tt = t * t;
    let uu = u * u;
    let uuu = uu * u;
    let ttt = tt * t;
    let x = uuu * p0[0] + 3.0 * uu * t * p1[0] + 3.0 * u * tt * p2[0] + ttt * p3[0];
    let y = uuu * p0[1] + 3.0 * uu * t * p1[1] + 3.0 * u * tt * p2[1] + ttt * p3[1];
    [x, y]
}

/// Sample a cubic Bezier curve into `segments + 1` points for hit-testing or bounds checks.
#[must_use]
pub fn sample_cubic_bezier(
    p0: [f64; 2],
    p1: [f64; 2],
    p2: [f64; 2],
    p3: [f64; 2],
    segments: usize,
) -> Vec<[f64; 2]> {
    let steps = segments.max(1);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        pts.push(eval_cubic_bezier(p0, p1, p2, p3, t));
    }
    pts
}

fn polyline_midpoint(pts: &[[f64; 2]]) -> [f64; 2] {
    if pts.is_empty() {
        return [0.0, 0.0];
    }
    if pts.len() == 1 {
        return pts[0];
    }
    let mut total_len = 0.0;
    for pair in pts.windows(2) {
        total_len += (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
    }
    if total_len <= 1e-9 {
        return pts[0];
    }
    let half = total_len * 0.5;
    let mut acc = 0.0;
    for pair in pts.windows(2) {
        let seg_len = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
        if acc + seg_len >= half && seg_len > 1e-9 {
            let frac = (half - acc) / seg_len;
            return [
                pair[0][0] + (pair[1][0] - pair[0][0]) * frac,
                pair[0][1] + (pair[1][1] - pair[0][1]) * frac,
            ];
        }
        acc += seg_len;
    }
    *pts.last().unwrap_or(&pts[0])
}

fn segment_intersects_rect(a: [f64; 2], b: [f64; 2], rect: XYWH) -> bool {
    let r = normalize_xywh(rect);
    if r.w <= 0.0 || r.h <= 0.0 {
        return false;
    }
    // Liang-Barsky clipping for axis-aligned or general segments.
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;

    let checks = [
        (-dx, a[0] - r.x),
        (dx, r.right() - a[0]),
        (-dy, a[1] - r.y),
        (dy, r.bottom() - a[1]),
    ];

    for (p, q) in checks {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return false;
            }
        } else {
            let r_val = q / p;
            if p < 0.0 {
                if r_val > t1 {
                    return false;
                }
                if r_val > t0 {
                    t0 = r_val;
                }
            } else {
                if r_val < t0 {
                    return false;
                }
                if r_val < t1 {
                    t1 = r_val;
                }
            }
        }
    }
    t0 <= t1
}

fn shrink_rect(r: XYWH, inset: f64) -> XYWH {
    let norm = normalize_xywh(r);
    let ix = inset.min(norm.w * 0.45);
    let iy = inset.min(norm.h * 0.45);
    XYWH::new(norm.x + ix, norm.y + iy, norm.w - 2.0 * ix, norm.h - 2.0 * iy)
}

fn expand_rect(r: XYWH, pad: f64) -> XYWH {
    let norm = normalize_xywh(r);
    XYWH::new(norm.x - pad, norm.y - pad, norm.w + 2.0 * pad, norm.h + 2.0 * pad)
}

fn simplify_orthogonal(raw: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut dedup: Vec<[f64; 2]> = Vec::with_capacity(raw.len());
    for &p in raw {
        if let Some(&last) = dedup.last()
            && (p[0] - last[0]).abs() < 1e-4
            && (p[1] - last[1]).abs() < 1e-4
        {
            continue;
        }
        dedup.push(p);
    }

    // Collapse collinear intermediate vertices iteratively.
    let mut changed = true;
    while changed && dedup.len() >= 3 {
        changed = false;
        let mut next = Vec::with_capacity(dedup.len());
        next.push(dedup[0]);
        for i in 1..dedup.len() - 1 {
            let prev = *next.last().unwrap();
            let curr = dedup[i];
            let after = dedup[i + 1];
            let same_x = (prev[0] - curr[0]).abs() < 1e-4 && (curr[0] - after[0]).abs() < 1e-4;
            let same_y = (prev[1] - curr[1]).abs() < 1e-4 && (curr[1] - after[1]).abs() < 1e-4;
            if same_x || same_y {
                changed = true;
            } else {
                next.push(curr);
            }
        }
        next.push(*dedup.last().unwrap());
        dedup = next;
    }

    if dedup.len() == 1 {
        dedup.push(dedup[0]);
    }
    dedup
}

fn score_orthogonal_candidate(
    pts: &[[f64; 2]],
    start_face: AnchorFace,
    end_face: AnchorFace,
    endpoint_boxes: &[XYWH],
    obstacles: &[XYWH],
) -> f64 {
    if pts.len() < 2 {
        return f64::INFINITY;
    }

    let mut intersections: usize = 0;
    let mut total_len = 0.0;
    let mut diagonal_penalty = 0.0;
    let seg_count = pts.len() - 1;

    for (idx, seg) in pts.windows(2).enumerate() {
        let a = seg[0];
        let b = seg[1];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let seg_len = dx.hypot(dy);
        total_len += seg_len;
        if seg_len < 1e-6 {
            continue;
        }
        if dx.abs() > 1e-3 && dy.abs() > 1e-3 {
            diagonal_penalty += 5_000_000.0;
        }

        // Check obstacles on all segments.
        for &obs in obstacles {
            if segment_intersects_rect(a, b, obs) {
                intersections += 1;
            }
        }

        // Check shrunken source/target boxes on interior segments (and full cross-overs).
        if idx > 0 && idx + 1 < seg_count {
            for &eb in endpoint_boxes {
                if segment_intersects_rect(a, b, eb) {
                    intersections += 1;
                }
            }
        }
    }

    // Penalize reversing into the exit/entry face immediately at start or end.
    let mut direction_penalty = 0.0;
    if pts.len() >= 2 {
        let [snx, sny] = start_face.normal();
        let d0x = pts[1][0] - pts[0][0];
        let d0y = pts[1][1] - pts[0][1];
        if d0x * snx + d0y * sny < -1e-3 {
            direction_penalty += 50_000.0;
        }
        let [enx, eny] = end_face.normal();
        let last = pts.len() - 1;
        let dlx = pts[last - 1][0] - pts[last][0];
        let dly = pts[last - 1][1] - pts[last][1];
        if dlx * enx + dly * eny < -1e-3 {
            direction_penalty += 50_000.0;
        }
    }

    let bends = pts.len().saturating_sub(2) as f64;
    (intersections as f64) * 1_000_000.0
        + diagonal_penalty
        + direction_penalty
        + total_len
        + bends * 28.0
}

fn route_orthogonal(
    start: [f64; 2],
    end: [f64; 2],
    start_face: AnchorFace,
    end_face: AnchorFace,
    source_bounds: Option<XYWH>,
    target_bounds: Option<XYWH>,
    raw_obstacles: &[XYWH],
) -> Vec<[f64; 2]> {
    let dist = (end[0] - start[0]).hypot(end[1] - start[1]);
    let stub = if dist < DEFAULT_STUB * 2.0 && raw_obstacles.is_empty() {
        (dist * 0.4).max(8.0)
    } else {
        DEFAULT_STUB
    };

    let [snx, sny] = start_face.normal();
    let [enx, eny] = end_face.normal();
    let p1 = [start[0] + snx * stub, start[1] + sny * stub];
    let p2 = [end[0] + enx * stub, end[1] + eny * stub];

    let mut endpoint_boxes = Vec::new();
    if let Some(sb) = source_bounds {
        endpoint_boxes.push(shrink_rect(sb, 1.0));
    }
    if let Some(tb) = target_bounds {
        endpoint_boxes.push(shrink_rect(tb, 1.0));
    }

    // Pad intermediate obstacles while ensuring padding doesn't engulf p1 or p2.
    let obstacles: Vec<XYWH> = raw_obstacles
        .iter()
        .map(|&ob| {
            let padded = expand_rect(ob, 8.0);
            if padded.contains_point(p1[0], p1[1]) || padded.contains_point(p2[0], p2[1]) {
                expand_rect(ob, 2.0)
            } else {
                padded
            }
        })
        .collect();

    let mid_x = (p1[0] + p2[0]) * 0.5;
    let mid_y = (p1[1] + p2[1]) * 0.5;

    let mut candidates: Vec<Vec<[f64; 2]>> = Vec::with_capacity(32);

    // Direct / Z / L candidates between stubs p1 and p2.
    candidates.push(vec![start, p1, [mid_x, p1[1]], [mid_x, p2[1]], p2, end]);
    candidates.push(vec![start, p1, [p1[0], mid_y], [p2[0], mid_y], p2, end]);
    candidates.push(vec![start, p1, [p2[0], p1[1]], p2, end]);
    candidates.push(vec![start, p1, [p1[0], p2[1]], p2, end]);

    // Also try clean straight alignment when faces directly oppose on same axis.
    if (start[1] - end[1]).abs() < 1e-3 && matches!(start_face, AnchorFace::East | AnchorFace::West)
    {
        candidates.push(vec![start, end]);
    }
    if (start[0] - end[0]).abs() < 1e-3
        && matches!(start_face, AnchorFace::North | AnchorFace::South)
    {
        candidates.push(vec![start, end]);
    }

    // Collect channel lines around all obstacles + source/target boxes for clean clearance detours.
    let mut all_boxes: Vec<XYWH> = raw_obstacles.to_vec();
    if let Some(sb) = source_bounds {
        all_boxes.push(sb);
    }
    if let Some(tb) = target_bounds {
        all_boxes.push(tb);
    }

    if !all_boxes.is_empty() {
        let mut union_min_x = f64::INFINITY;
        let mut union_min_y = f64::INFINITY;
        let mut union_max_x = f64::NEG_INFINITY;
        let mut union_max_y = f64::NEG_INFINITY;

        let mut h_channels: Vec<f64> = Vec::new();
        let mut v_channels: Vec<f64> = Vec::new();

        for b in &all_boxes {
            let nb = normalize_xywh(*b);
            union_min_x = union_min_x.min(nb.x);
            union_min_y = union_min_y.min(nb.y);
            union_max_x = union_max_x.max(nb.right());
            union_max_y = union_max_y.max(nb.bottom());

            h_channels.push(nb.y - OBSTACLE_CLEARANCE);
            h_channels.push(nb.bottom() + OBSTACLE_CLEARANCE);
            v_channels.push(nb.x - OBSTACLE_CLEARANCE);
            v_channels.push(nb.right() + OBSTACLE_CLEARANCE);
        }

        h_channels.push(union_min_y - OBSTACLE_CLEARANCE * 1.5);
        h_channels.push(union_max_y + OBSTACLE_CLEARANCE * 1.5);
        v_channels.push(union_min_x - OBSTACLE_CLEARANCE * 1.5);
        v_channels.push(union_max_x + OBSTACLE_CLEARANCE * 1.5);

        for &cy in &h_channels {
            candidates.push(vec![start, p1, [p1[0], cy], [p2[0], cy], p2, end]);
        }
        for &cx in &v_channels {
            candidates.push(vec![start, p1, [cx, p1[1]], [cx, p2[1]], p2, end]);
        }

        // Compound escape routes around the full bounding union (handles wrap-around / walls).
        let outer_top = union_min_y - OBSTACLE_CLEARANCE * 1.5;
        let outer_bot = union_max_y + OBSTACLE_CLEARANCE * 1.5;
        let outer_left = union_min_x - OBSTACLE_CLEARANCE * 1.5;
        let outer_right = union_max_x + OBSTACLE_CLEARANCE * 1.5;

        for &oy in &[outer_top, outer_bot] {
            for &ox1 in &[p1[0], outer_left, outer_right] {
                for &ox2 in &[p2[0], outer_left, outer_right] {
                    candidates.push(vec![
                        start,
                        p1,
                        [ox1, p1[1]],
                        [ox1, oy],
                        [ox2, oy],
                        [ox2, p2[1]],
                        p2,
                        end,
                    ]);
                }
            }
        }
        for &ox in &[outer_left, outer_right] {
            for &oy1 in &[p1[1], outer_top, outer_bot] {
                for &oy2 in &[p2[1], outer_top, outer_bot] {
                    candidates.push(vec![
                        start,
                        p1,
                        [p1[0], oy1],
                        [ox, oy1],
                        [ox, oy2],
                        [p2[0], oy2],
                        p2,
                        end,
                    ]);
                }
            }
        }
    }

    let mut best_pts = simplify_orthogonal(&candidates[0]);
    let mut best_score = score_orthogonal_candidate(
        &best_pts,
        start_face,
        end_face,
        &endpoint_boxes,
        &obstacles,
    );

    for cand in candidates.into_iter().skip(1) {
        let simplified = simplify_orthogonal(&cand);
        let score = score_orthogonal_candidate(
            &simplified,
            start_face,
            end_face,
            &endpoint_boxes,
            &obstacles,
        );
        if score + 1e-6 < best_score {
            best_score = score;
            best_pts = simplified;
        }
    }

    best_pts
}

/// Route a connector element against all canvas elements, snapping magnetic ports on
/// source/target faces, avoiding obstacles in `Orthogonal` mode, and producing SVG path data.
#[must_use]
pub fn route_connector(
    connector: &EdgelessElement,
    all_elements: &[EdgelessElement],
) -> RoutedConnector {
    let ElementKind::Connector {
        mode,
        source,
        target,
        ..
    } = &connector.kind
    else {
        let c = connector.xywh.center();
        return RoutedConnector {
            start: c,
            end: c,
            start_face: AnchorFace::Auto,
            end_face: AnchorFace::Auto,
            mode: ConnectorMode::Straight,
            waypoints: vec![c, c],
            svg_path: format!("M {:.2} {:.2} L {:.2} {:.2}", c[0], c[1], c[0], c[1]),
            label_position: c,
            start_angle: 0.0,
            end_angle: 0.0,
        };
    };

    let fallback_start = [connector.xywh.x, connector.xywh.y];
    let fallback_end = [connector.xywh.right(), connector.xywh.bottom()];

    let dst_ref = endpoint_reference_center(target, all_elements, fallback_end);

    let same_element = match (source, target) {
        (
            ConnectorEndpoint::Element { element_id: a, .. },
            ConnectorEndpoint::Element { element_id: b, .. },
        ) => a == b,
        _ => false,
    };

    let (start, start_face, source_id, source_bounds) = match source {
        ConnectorEndpoint::Point { x, y } => (
            [*x, *y],
            vector_to_cardinal(dst_ref[0] - *x, dst_ref[1] - *y),
            None,
            None,
        ),
        ConnectorEndpoint::Element { element_id, anchor } => {
            if let Some(el) = find_element(all_elements, element_id) {
                let forced = if same_element {
                    Some(AnchorFace::East)
                } else {
                    None
                };
                let (pt, face) = resolve_element_port(el, *anchor, dst_ref, forced);
                (pt, face, Some(element_id.as_str()), Some(element_bounds(el)))
            } else {
                (
                    fallback_start,
                    vector_to_cardinal(dst_ref[0] - fallback_start[0], dst_ref[1] - fallback_start[1]),
                    None,
                    None,
                )
            }
        }
    };

    let (end, end_face, target_id, target_bounds) = match target {
        ConnectorEndpoint::Point { x, y } => (
            [*x, *y],
            vector_to_cardinal(start[0] - *x, start[1] - *y),
            None,
            None,
        ),
        ConnectorEndpoint::Element { element_id, anchor } => {
            if let Some(el) = find_element(all_elements, element_id) {
                let forced = if same_element {
                    Some(AnchorFace::South)
                } else {
                    None
                };
                let (pt, face) = resolve_element_port(el, *anchor, start, forced);
                (pt, face, Some(element_id.as_str()), Some(element_bounds(el)))
            } else {
                (
                    fallback_end,
                    vector_to_cardinal(start[0] - fallback_end[0], start[1] - fallback_end[1]),
                    None,
                    None,
                )
            }
        }
    };

    match *mode {
        ConnectorMode::Straight => {
            let waypoints = vec![start, end];
            let svg_path = format!(
                "M {:.2} {:.2} L {:.2} {:.2}",
                start[0], start[1], end[0], end[1]
            );
            let label_position = [(start[0] + end[0]) * 0.5, (start[1] + end[1]) * 0.5];
            let angle = (end[1] - start[1]).atan2(end[0] - start[0]);
            RoutedConnector {
                start,
                end,
                start_face,
                end_face,
                mode: ConnectorMode::Straight,
                waypoints,
                svg_path,
                label_position,
                start_angle: angle,
                end_angle: angle,
            }
        }
        ConnectorMode::Curve => {
            let dist = (end[0] - start[0]).hypot(end[1] - start[1]);
            let handle = (dist * 0.38).clamp(32.0, 180.0);
            let [snx, sny] = start_face.normal();
            let [enx, eny] = end_face.normal();
            let cp1 = [start[0] + snx * handle, start[1] + sny * handle];
            let cp2 = [end[0] + enx * handle, end[1] + eny * handle];
            let waypoints = vec![start, cp1, cp2, end];
            let svg_path = format!(
                "M {:.2} {:.2} C {:.2} {:.2}, {:.2} {:.2}, {:.2} {:.2}",
                start[0], start[1], cp1[0], cp1[1], cp2[0], cp2[1], end[0], end[1]
            );
            let label_position = eval_cubic_bezier(start, cp1, cp2, end, 0.5);
            let start_angle = (cp1[1] - start[1]).atan2(cp1[0] - start[0]);
            let end_angle = (end[1] - cp2[1]).atan2(end[0] - cp2[0]);
            RoutedConnector {
                start,
                end,
                start_face,
                end_face,
                mode: ConnectorMode::Curve,
                waypoints,
                svg_path,
                label_position,
                start_angle,
                end_angle,
            }
        }
        ConnectorMode::Orthogonal => {
            let obstacles: Vec<XYWH> = all_elements
                .iter()
                .filter(|el| {
                    el.id != connector.id
                        && source_id != Some(el.id.as_str())
                        && target_id != Some(el.id.as_str())
                        && !matches!(
                            el.kind,
                            ElementKind::Frame { .. }
                                | ElementKind::Group { .. }
                                | ElementKind::Connector { .. }
                                | ElementKind::Brush { .. }
                                | ElementKind::Highlighter { .. }
                        )
                })
                .map(element_bounds)
                .collect();

            let waypoints = route_orthogonal(
                start,
                end,
                start_face,
                end_face,
                source_bounds,
                target_bounds,
                &obstacles,
            );

            let mut svg_path = String::new();
            for (idx, pt) in waypoints.iter().enumerate() {
                if idx == 0 {
                    svg_path.push_str(&format!("M {:.2} {:.2}", pt[0], pt[1]));
                } else {
                    svg_path.push_str(&format!(" L {:.2} {:.2}", pt[0], pt[1]));
                }
            }

            let label_position = polyline_midpoint(&waypoints);
            let start_angle = if waypoints.len() >= 2 {
                (waypoints[1][1] - waypoints[0][1]).atan2(waypoints[1][0] - waypoints[0][0])
            } else {
                0.0
            };
            let end_angle = if waypoints.len() >= 2 {
                let n = waypoints.len();
                (waypoints[n - 1][1] - waypoints[n - 2][1])
                    .atan2(waypoints[n - 1][0] - waypoints[n - 2][0])
            } else {
                0.0
            };

            RoutedConnector {
                start,
                end,
                start_face,
                end_face,
                mode: ConnectorMode::Orthogonal,
                waypoints,
                svg_path,
                label_position,
                start_angle,
                end_angle,
            }
        }
    }
}

/// Recompute waypoints for all connectors attached to any element whose ID is in `moved_ids`.
#[must_use]
pub fn reroute_connected(
    elements: &[EdgelessElement],
    moved_ids: &[String],
) -> Vec<(String, Vec<[f64; 2]>)> {
    if moved_ids.is_empty() {
        return Vec::new();
    }
    let moved_set: HashSet<&str> = moved_ids.iter().map(String::as_str).collect();
    let mut updates = Vec::new();

    for el in elements {
        if let ElementKind::Connector { source, target, .. } = &el.kind {
            let src_moved = matches!(
                source,
                ConnectorEndpoint::Element { element_id, .. } if moved_set.contains(element_id.as_str())
            );
            let dst_moved = matches!(
                target,
                ConnectorEndpoint::Element { element_id, .. } if moved_set.contains(element_id.as_str())
            );
            if src_moved || dst_moved {
                let routed = route_connector(el, elements);
                updates.push((el.id.clone(), routed.waypoints));
            }
        }
    }

    updates
}
