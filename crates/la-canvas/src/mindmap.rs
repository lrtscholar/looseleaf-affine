//! Deterministic auto-layout and tree mutations for Edgeless mindmaps.

use la_model::{MindmapLayout, MindmapNode, MindmapStyle, XYWH, new_id};
use serde::{Deserialize, Serialize};

/// Which side of the root node a mindmap node occupies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MindmapSide {
    Root,
    Right,
    Left,
}

/// Positioned visual box for a single visible mindmap node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MindmapNodeBox {
    pub id: String,
    pub text: String,
    pub xywh: XYWH,
    pub depth: usize,
    pub side: MindmapSide,
    pub collapsed: bool,
    pub has_children: bool,
    pub color: String,
}

/// Branch connector edge linking a parent node to a child node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MindmapBranch {
    pub from_id: String,
    pub to_id: String,
    pub svg_path: String,
}

/// Complete deterministic layout output for an Edgeless mindmap tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MindmapLayoutResult {
    pub nodes: Vec<MindmapNodeBox>,
    pub branches: Vec<MindmapBranch>,
    pub bounds: XYWH,
}

const ROOT_H_GAP: f64 = 68.0;
const CHILD_H_GAP: f64 = 52.0;
const ROOT_V_GAP: f64 = 24.0;
const CHILD_V_GAP: f64 = 16.0;

/// Looseleaf stationery accent palette for top-level mindmap branches.
fn style_palette(style: MindmapStyle) -> (&'static str, &'static [&'static str]) {
    match style {
        MindmapStyle::One => (
            "#df6b3c",
            &[
                "#df6b3c", "#2c4f9e", "#3b7a4b", "#8f6fd6", "#2fb1a3", "#f59a2f", "#e8483a",
                "#4aa8e8",
            ],
        ),
        MindmapStyle::Two => (
            "#2c4f9e",
            &[
                "#2c4f9e", "#2fb1a3", "#df6b3c", "#3b7a4b", "#8f6fd6", "#c2412d", "#4aa8e8",
                "#f59a2f",
            ],
        ),
        MindmapStyle::Three => (
            "#3b7a4b",
            &[
                "#3b7a4b", "#2fb1a3", "#5db85c", "#a4502a", "#2c4f9e", "#df6b3c", "#8f6fd6",
                "#c2412d",
            ],
        ),
        MindmapStyle::Four => (
            "#8f6fd6",
            &[
                "#8f6fd6", "#e8483a", "#f59a2f", "#2fb1a3", "#4aa8e8", "#f38bb8", "#5db85c",
                "#2c4f9e",
            ],
        ),
    }
}

/// Measure deterministic box dimensions `(width, height)` for a mindmap node at `depth`.
#[must_use]
pub fn measure_node_size(text: &str, depth: usize) -> (f64, f64) {
    let (char_w, pad_x, min_w, max_w, base_h, line_h): (f64, f64, f64, f64, f64, f64) = match depth {
        0 => (9.5, 48.0, 136.0, 320.0, 48.0, 22.0),
        1 => (8.5, 36.0, 108.0, 268.0, 38.0, 20.0),
        _ => (7.8, 28.0, 88.0, 240.0, 32.0, 18.0),
    };

    let max_line_chars = text
        .split('\n')
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);

    let inner_max = (max_w - pad_x).max(40.0);
    let raw_inner = max_line_chars as f64 * char_w;
    let width = (raw_inner + pad_x).clamp(min_w, max_w);

    let mut total_lines: usize = 0;
    for line in text.split('\n') {
        let line_px = line.chars().count() as f64 * char_w;
        let wrapped = (line_px / inner_max).ceil().max(1.0) as usize;
        total_lines += wrapped;
    }
    let total_lines = total_lines.max(1);
    let height = base_h + (total_lines - 1) as f64 * line_h;

    (width, height)
}

/// Recursive measured subtree metadata used to lay out nodes without overlap.
struct MeasuredSubtree<'a> {
    node: &'a MindmapNode,
    width: f64,
    height: f64,
    subtree_height: f64,
    children: Vec<MeasuredSubtree<'a>>,
}

fn measure_subtree(node: &MindmapNode, depth: usize) -> MeasuredSubtree<'_> {
    let (width, height) = measure_node_size(&node.text, depth);
    if node.collapsed || node.children.is_empty() {
        return MeasuredSubtree {
            node,
            width,
            height,
            subtree_height: height,
            children: Vec::new(),
        };
    }

    let v_gap = if depth == 0 { ROOT_V_GAP } else { CHILD_V_GAP };
    let measured_children: Vec<MeasuredSubtree<'_>> = node
        .children
        .iter()
        .map(|child| measure_subtree(child, depth + 1))
        .collect();

    let children_stack_h: f64 = measured_children
        .iter()
        .map(|c| c.subtree_height)
        .sum::<f64>()
        + v_gap * (measured_children.len().saturating_sub(1) as f64);

    let subtree_height = height.max(children_stack_h);
    MeasuredSubtree {
        node,
        width,
        height,
        subtree_height,
        children: measured_children,
    }
}

fn format_branch_path(
    parent: XYWH,
    child: XYWH,
    side: MindmapSide,
    style: MindmapStyle,
) -> String {
    let (sx, sy, ex, ey) = match side {
        MindmapSide::Left => (parent.x, parent.center()[1], child.right(), child.center()[1]),
        MindmapSide::Right | MindmapSide::Root => {
            (parent.right(), parent.center()[1], child.x, child.center()[1])
        }
    };

    match style {
        MindmapStyle::One | MindmapStyle::Three => {
            let dx = ex - sx;
            let c1x = sx + dx * 0.52;
            let c2x = ex - dx * 0.48;
            format!("M {sx:.2} {sy:.2} C {c1x:.2} {sy:.2}, {c2x:.2} {ey:.2}, {ex:.2} {ey:.2}")
        }
        MindmapStyle::Two | MindmapStyle::Four => {
            let mid_x = (sx + ex) * 0.5;
            format!("M {sx:.2} {sy:.2} L {mid_x:.2} {sy:.2} L {mid_x:.2} {ey:.2} L {ex:.2} {ey:.2}")
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn place_subtree(
    subtree: &MeasuredSubtree<'_>,
    parent_box: XYWH,
    parent_id: &str,
    depth: usize,
    side: MindmapSide,
    style: MindmapStyle,
    slot_top_y: f64,
    inherited_color: &str,
    nodes_out: &mut Vec<MindmapNodeBox>,
    branches_out: &mut Vec<MindmapBranch>,
) {
    let h_gap = if depth == 1 { ROOT_H_GAP } else { CHILD_H_GAP };
    let x = match side {
        MindmapSide::Left => parent_box.x - h_gap - subtree.width,
        MindmapSide::Right | MindmapSide::Root => parent_box.right() + h_gap,
    };
    let center_y = slot_top_y + subtree.subtree_height * 0.5;
    let y = center_y - subtree.height * 0.5;
    let rect = XYWH::new(x, y, subtree.width, subtree.height);

    let color = subtree
        .node
        .color
        .clone()
        .unwrap_or_else(|| inherited_color.to_string());

    nodes_out.push(MindmapNodeBox {
        id: subtree.node.id.clone(),
        text: subtree.node.text.clone(),
        xywh: rect,
        depth,
        side,
        collapsed: subtree.node.collapsed,
        has_children: !subtree.node.children.is_empty(),
        color: color.clone(),
    });

    branches_out.push(MindmapBranch {
        from_id: parent_id.to_string(),
        to_id: subtree.node.id.clone(),
        svg_path: format_branch_path(parent_box, rect, side, style),
    });

    if subtree.children.is_empty() {
        return;
    }

    let children_total_h: f64 = subtree
        .children
        .iter()
        .map(|c| c.subtree_height)
        .sum::<f64>()
        + CHILD_V_GAP * (subtree.children.len().saturating_sub(1) as f64);

    let mut cursor_y = center_y - children_total_h * 0.5;
    for child in &subtree.children {
        place_subtree(
            child,
            rect,
            &subtree.node.id,
            depth + 1,
            side,
            style,
            cursor_y,
            &color,
            nodes_out,
            branches_out,
        );
        cursor_y += child.subtree_height + CHILD_V_GAP;
    }
}

/// Deterministically lay out a mindmap tree into non-overlapping node boxes and branch paths.
///
/// The root node's top-left corner is anchored at `origin` so collapsing or mutating branches
/// keeps the root visually stable on the canvas.
#[must_use]
pub fn layout_mindmap(
    root: &MindmapNode,
    origin: [f64; 2],
    layout: MindmapLayout,
    style: MindmapStyle,
) -> MindmapLayoutResult {
    let (root_default_color, branch_colors) = style_palette(style);
    let (root_w, root_h) = measure_node_size(&root.text, 0);
    let root_rect = XYWH::new(origin[0], origin[1], root_w, root_h);
    let root_color = root
        .color
        .clone()
        .unwrap_or_else(|| root_default_color.to_string());

    let mut nodes = Vec::new();
    let mut branches = Vec::new();

    nodes.push(MindmapNodeBox {
        id: root.id.clone(),
        text: root.text.clone(),
        xywh: root_rect,
        depth: 0,
        side: MindmapSide::Root,
        collapsed: root.collapsed,
        has_children: !root.children.is_empty(),
        color: root_color,
    });

    if !root.collapsed && !root.children.is_empty() {
        let mut right_children: Vec<(usize, MeasuredSubtree<'_>)> = Vec::new();
        let mut left_children: Vec<(usize, MeasuredSubtree<'_>)> = Vec::new();

        for (idx, child) in root.children.iter().enumerate() {
            let measured = measure_subtree(child, 1);
            match layout {
                MindmapLayout::Right => right_children.push((idx, measured)),
                MindmapLayout::Left => left_children.push((idx, measured)),
                MindmapLayout::Balanced => {
                    if idx % 2 == 0 {
                        right_children.push((idx, measured));
                    } else {
                        left_children.push((idx, measured));
                    }
                }
            }
        }

        let root_cy = root_rect.center()[1];

        for (side, list) in [
            (MindmapSide::Right, &right_children),
            (MindmapSide::Left, &left_children),
        ] {
            if list.is_empty() {
                continue;
            }
            let total_h: f64 = list.iter().map(|(_, c)| c.subtree_height).sum::<f64>()
                + ROOT_V_GAP * (list.len().saturating_sub(1) as f64);
            let mut cursor_y = root_cy - total_h * 0.5;
            for (orig_idx, child) in list {
                let accent = branch_colors[orig_idx % branch_colors.len()];
                place_subtree(
                    child,
                    root_rect,
                    &root.id,
                    1,
                    side,
                    style,
                    cursor_y,
                    accent,
                    &mut nodes,
                    &mut branches,
                );
                cursor_y += child.subtree_height + ROOT_V_GAP;
            }
        }
    }

    let mut min_x = root_rect.x;
    let mut min_y = root_rect.y;
    let mut max_x = root_rect.right();
    let mut max_y = root_rect.bottom();
    for n in &nodes {
        min_x = min_x.min(n.xywh.x);
        min_y = min_y.min(n.xywh.y);
        max_x = max_x.max(n.xywh.right());
        max_y = max_y.max(n.xywh.bottom());
    }
    let bounds = XYWH::new(min_x, min_y, max_x - min_x, max_y - min_y);

    MindmapLayoutResult {
        nodes,
        branches,
        bounds,
    }
}

/// Find a node by ID anywhere in a mindmap tree.
#[must_use]
pub fn mindmap_find_node<'a>(root: &'a MindmapNode, node_id: &str) -> Option<&'a MindmapNode> {
    if root.id == node_id {
        return Some(root);
    }
    for child in &root.children {
        if let Some(found) = mindmap_find_node(child, node_id) {
            return Some(found);
        }
    }
    None
}

fn find_node_mut<'a>(root: &'a mut MindmapNode, node_id: &str) -> Option<&'a mut MindmapNode> {
    if root.id == node_id {
        return Some(root);
    }
    for child in &mut root.children {
        if let Some(found) = find_node_mut(child, node_id) {
            return Some(found);
        }
    }
    None
}

fn subtree_contains(node: &MindmapNode, target_id: &str) -> bool {
    if node.id == target_id {
        return true;
    }
    node.children
        .iter()
        .any(|c| subtree_contains(c, target_id))
}

fn extract_node(parent: &mut MindmapNode, target_id: &str) -> Option<MindmapNode> {
    if let Some(pos) = parent.children.iter().position(|c| c.id == target_id) {
        return Some(parent.children.remove(pos));
    }
    for child in &mut parent.children {
        if let Some(extracted) = extract_node(child, target_id) {
            return Some(extracted);
        }
    }
    None
}

/// Append a new child node under `parent_id`, uncollapsing the parent so the child is visible.
///
/// Returns `Some(new_node_id)` if `parent_id` was found, or `None` otherwise.
pub fn mindmap_add_child(
    root: &mut MindmapNode,
    parent_id: &str,
    text: impl Into<String>,
) -> Option<String> {
    let parent = find_node_mut(root, parent_id)?;
    let id = new_id();
    parent.collapsed = false;
    parent.children.push(MindmapNode {
        id: id.clone(),
        text: text.into(),
        collapsed: false,
        color: None,
        children: Vec::new(),
    });
    Some(id)
}

/// Insert a new sibling node immediately after `sibling_id`.
///
/// Returns `None` if `sibling_id` is the root node (root has no parent) or is not found.
pub fn mindmap_add_sibling(
    root: &mut MindmapNode,
    sibling_id: &str,
    text: impl Into<String>,
) -> Option<String> {
    if root.id == sibling_id {
        return None;
    }
    add_sibling_recursive(root, sibling_id, text.into())
}

fn add_sibling_recursive(
    parent: &mut MindmapNode,
    sibling_id: &str,
    text: String,
) -> Option<String> {
    if let Some(pos) = parent.children.iter().position(|c| c.id == sibling_id) {
        let id = new_id();
        parent.children.insert(
            pos + 1,
            MindmapNode {
                id: id.clone(),
                text,
                collapsed: false,
                color: None,
                children: Vec::new(),
            },
        );
        return Some(id);
    }
    for child in &mut parent.children {
        if let Some(id) = add_sibling_recursive(child, sibling_id, text.clone()) {
            return Some(id);
        }
    }
    None
}

/// Delete `node_id` (and its entire subtree) from the mindmap.
///
/// The root node itself cannot be deleted and returns `false`.
pub fn mindmap_delete_node(root: &mut MindmapNode, node_id: &str) -> bool {
    if root.id == node_id {
        return false;
    }
    extract_node(root, node_id).is_some()
}

/// Move `node_id` (with its subtree) to become a child of `new_parent_id` at `index`.
///
/// Rejects invalid moves (moving root, moving a node onto itself or into its own descendant,
/// or referencing a missing node/parent) without mutating the tree.
pub fn mindmap_reparent_node(
    root: &mut MindmapNode,
    node_id: &str,
    new_parent_id: &str,
    index: Option<usize>,
) -> bool {
    if root.id == node_id || node_id == new_parent_id {
        return false;
    }

    // Validate both endpoints exist and prevent cycles before mutating.
    let Some(node_ref) = mindmap_find_node(root, node_id) else {
        return false;
    };
    if subtree_contains(node_ref, new_parent_id) {
        return false;
    }
    if mindmap_find_node(root, new_parent_id).is_none() {
        return false;
    }

    let Some(moved_subtree) = extract_node(root, node_id) else {
        return false;
    };
    let Some(new_parent) = find_node_mut(root, new_parent_id) else {
        return false;
    };
    new_parent.collapsed = false;
    let insert_at = index
        .map(|i| i.min(new_parent.children.len()))
        .unwrap_or(new_parent.children.len());
    new_parent.children.insert(insert_at, moved_subtree);
    true
}

/// Toggle the `collapsed` state of `node_id`, returning its new `collapsed` state if found.
pub fn mindmap_toggle_collapse(root: &mut MindmapNode, node_id: &str) -> Option<bool> {
    let node = find_node_mut(root, node_id)?;
    node.collapsed = !node.collapsed;
    Some(node.collapsed)
}

/// Update the display text of `node_id`, returning `true` if found.
pub fn mindmap_update_text(
    root: &mut MindmapNode,
    node_id: &str,
    text: impl Into<String>,
) -> bool {
    let Some(node) = find_node_mut(root, node_id) else {
        return false;
    };
    node.text = text.into();
    true
}

/// Hit-test a world coordinate against laid-out mindmap node boxes, returning the hit node ID.
#[must_use]
pub fn hit_test_mindmap_node(
    root: &MindmapNode,
    origin: [f64; 2],
    layout: MindmapLayout,
    style: MindmapStyle,
    x: f64,
    y: f64,
    tolerance: f64,
) -> Option<String> {
    let tol = tolerance.max(0.0);
    let laid = layout_mindmap(root, origin, layout, style);
    for node_box in laid.nodes.iter().rev() {
        let r = node_box.xywh;
        if x >= r.x - tol && x <= r.right() + tol && y >= r.y - tol && y <= r.bottom() + tol {
            return Some(node_box.id.clone());
        }
    }
    None
}
