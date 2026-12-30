//! RPC handlers for Edgeless infinite canvas elements, connector routing, alignment,
//! z-order, grouping, mindmap auto-layout & mutations, frame capture, and SVG export.

use std::collections::{HashMap, HashSet};

use chrono::Utc;
use la_crdt::OpPayload;
use la_model::{
    CanvasAlignment, Doc, DocId, EdgelessBackground, EdgelessElement, ElementId, ElementKind,
    ExportedFile, MindmapLayout, MindmapStyle, RpcData, Theme, Viewport, WorkspaceId, XYWH,
    ZOrderAction, new_id,
};

use crate::error::{EngineError, EngineResult};
use crate::state::EngineInner;

pub(crate) fn edgeless_background_str(bg: EdgelessBackground) -> &'static str {
    match bg {
        EdgelessBackground::DotGrid => "dotGrid",
        EdgelessBackground::Graph => "graph",
        EdgelessBackground::Blank => "blank",
        EdgelessBackground::Desk => "desk",
    }
}

pub(crate) fn slugify_filename(raw: &str, fallback: &str) -> String {
    let mut slug = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn waypoints_bounds(waypoints: &[[f64; 2]]) -> Option<XYWH> {
    let first = waypoints.first()?;
    let mut min_x = first[0];
    let mut min_y = first[1];
    let mut max_x = first[0];
    let mut max_y = first[1];
    for pt in waypoints.iter().skip(1) {
        min_x = min_x.min(pt[0]);
        min_y = min_y.min(pt[1]);
        max_x = max_x.max(pt[0]);
        max_y = max_y.max(pt[1]);
    }
    Some(XYWH::new(
        min_x,
        min_y,
        (max_x - min_x).max(1.0),
        (max_y - min_y).max(1.0),
    ))
}

fn reroute_connectors_for_moved(doc: &mut Doc, moved_ids: &[String], ops: &mut Vec<OpPayload>) {
    if moved_ids.is_empty() {
        return;
    }
    let snapshot: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    let updates = la_canvas::reroute_connected(&snapshot, moved_ids);
    let now = Utc::now();
    for (conn_id, new_waypoints) in updates {
        if let Some(conn) = doc.elements.get_mut(&conn_id) {
            if let ElementKind::Connector { waypoints, .. } = &mut conn.kind {
                *waypoints = new_waypoints.clone();
            }
            if let Some(b) = waypoints_bounds(&new_waypoints) {
                conn.xywh = b;
            }
            conn.updated_at = now;
            ops.push(OpPayload::UpdateElementKind {
                element_id: conn.id.clone(),
                kind: Box::new(conn.kind.clone()),
            });
        }
    }
}

fn auto_route_connector_if_needed(doc: &mut Doc, connector_id: &str) {
    let needs_route = matches!(
        doc.elements.get(connector_id).map(|e| &e.kind),
        Some(ElementKind::Connector { waypoints, .. }) if waypoints.is_empty()
    );
    if !needs_route {
        return;
    }
    let snapshot: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    let Some(conn_ref) = snapshot.iter().find(|e| e.id == connector_id) else {
        return;
    };
    let routed = la_canvas::route_connector(conn_ref, &snapshot);
    if let Some(conn) = doc.elements.get_mut(connector_id) {
        if let ElementKind::Connector { waypoints, .. } = &mut conn.kind {
            *waypoints = routed.waypoints.clone();
        }
        if let Some(b) = waypoints_bounds(&routed.waypoints) {
            conn.xywh = b;
        }
    }
}

pub(crate) fn upsert_element(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    mut element: EdgelessElement,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();

    if element.id.trim().is_empty() {
        element.id = new_id();
    }
    let existed = doc.elements.contains_key(&element.id);
    if !existed {
        element.created_at = now;
    }
    element.updated_at = now;

    let el_id = element.id.clone();
    let is_connector = matches!(element.kind, ElementKind::Connector { .. });
    doc.elements.insert(el_id.clone(), element);

    let mut ops = Vec::new();
    if is_connector {
        auto_route_connector_if_needed(&mut doc, &el_id);
    } else {
        reroute_connectors_for_moved(&mut doc, std::slice::from_ref(&el_id), &mut ops);
    }

    let saved = doc
        .elements
        .get(&el_id)
        .cloned()
        .expect("upserted element exists");
    ops.insert(0, OpPayload::from_element(&saved));

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Upsert canvas element", ops)?;
    Ok(RpcData::Element(Box::new(saved)))
}

pub(crate) fn batch_upsert_elements(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    elements: Vec<EdgelessElement>,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    if elements.is_empty() {
        return Ok(RpcData::Elements(Vec::new()));
    }

    let before = doc.clone();
    let now = Utc::now();
    let mut upserted_ids = Vec::with_capacity(elements.len());
    let mut moved_non_connectors = Vec::new();
    let mut connector_ids = Vec::new();

    for mut el in elements {
        if el.id.trim().is_empty() {
            el.id = new_id();
        }
        if !doc.elements.contains_key(&el.id) {
            el.created_at = now;
        }
        el.updated_at = now;
        let id = el.id.clone();
        if matches!(el.kind, ElementKind::Connector { .. }) {
            connector_ids.push(id.clone());
        } else {
            moved_non_connectors.push(id.clone());
        }
        upserted_ids.push(id.clone());
        doc.elements.insert(id, el);
    }

    let mut ops = Vec::with_capacity(upserted_ids.len());
    for cid in &connector_ids {
        auto_route_connector_if_needed(&mut doc, cid);
    }
    reroute_connectors_for_moved(&mut doc, &moved_non_connectors, &mut ops);

    let mut saved_elements = Vec::with_capacity(upserted_ids.len());
    for id in &upserted_ids {
        if let Some(el) = doc.elements.get(id) {
            ops.push(OpPayload::from_element(el));
            saved_elements.push(el.clone());
        }
    }

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Batch upsert canvas elements", ops)?;
    Ok(RpcData::Elements(saved_elements))
}

pub(crate) fn delete_elements(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    element_ids: Vec<ElementId>,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();

    let id_set: HashSet<String> = element_ids.into_iter().collect();
    let mut deleted_count = 0usize;
    let mut ops = Vec::new();
    for id in &id_set {
        if doc.elements.remove(id).is_some() {
            deleted_count += 1;
            ops.push(OpPayload::DeleteElement {
                element_id: id.clone(),
            });
        }
    }

    if deleted_count > 0 {
        // Clean up dangling group/frame references on surviving elements.
        for el in doc.elements.values_mut() {
            if el
                .group_id
                .as_ref()
                .is_some_and(|gid| id_set.contains(gid))
            {
                el.group_id = None;
            }
            if el
                .frame_id
                .as_ref()
                .is_some_and(|fid| id_set.contains(fid))
            {
                el.frame_id = None;
            }
            if let ElementKind::Group { child_ids, .. } = &mut el.kind {
                child_ids.retain(|cid| !id_set.contains(cid));
            }
        }

        doc.meta.updated_at = now;
        doc.revision = doc.revision.saturating_add(1);
        inner.commit_doc_change(before, &doc, "Delete canvas elements", ops)?;
    }

    Ok(RpcData::Count(deleted_count))
}

pub(crate) fn update_viewport(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    viewport: Viewport,
) -> EngineResult<RpcData> {
    if !viewport.x.is_finite()
        || !viewport.y.is_finite()
        || !viewport.zoom.is_finite()
        || viewport.zoom <= 0.0
    {
        return Err(EngineError::ValidationFailed(
            "viewport x, y must be finite and zoom must be finite and > 0".to_owned(),
        ));
    }
    let _doc = inner.require_doc(workspace_id, doc_id)?;
    inner.storage.update_doc_viewport(doc_id, &viewport)?;
    Ok(RpcData::Viewport(viewport))
}

pub(crate) fn align_elements(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    element_ids: Vec<ElementId>,
    alignment: CanvasAlignment,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();

    let all_elems: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    let updates = la_canvas::apply_canvas_alignment(&all_elems, &element_ids, alignment);

    let mut ops = Vec::with_capacity(updates.len());
    let mut moved_ids = Vec::with_capacity(updates.len());
    let mut modified = Vec::with_capacity(updates.len());

    for (id, new_xywh) in updates {
        if let Some(el) = doc.elements.get_mut(&id) {
            el.xywh = new_xywh;
            el.updated_at = now;
            ops.push(OpPayload::UpdateElementGeometry {
                element_id: el.id.clone(),
                xywh: new_xywh,
                rotate: el.rotate,
            });
            moved_ids.push(id.clone());
            modified.push(el.clone());
        }
    }

    if !moved_ids.is_empty() {
        reroute_connectors_for_moved(&mut doc, &moved_ids, &mut ops);
        doc.meta.updated_at = now;
        doc.revision = doc.revision.saturating_add(1);
        inner.commit_doc_change(before, &doc, "Align canvas elements", ops)?;
    }

    Ok(RpcData::Elements(modified))
}

pub(crate) fn reorder_elements(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    element_ids: Vec<ElementId>,
    action: ZOrderAction,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();

    let all_elems: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    let updates = la_canvas::reorder_z_index(&all_elems, &element_ids, action);

    let mut ops = Vec::with_capacity(updates.len());
    let mut reordered = Vec::with_capacity(updates.len());
    for (id, new_z) in updates {
        if let Some(el) = doc.elements.get_mut(&id) {
            el.z_index = new_z;
            el.updated_at = now;
            ops.push(OpPayload::UpdateElementZIndex {
                element_id: el.id.clone(),
                z_index: new_z,
            });
            reordered.push(el.clone());
        }
    }

    if !reordered.is_empty() {
        doc.meta.updated_at = now;
        doc.revision = doc.revision.saturating_add(1);
        inner.commit_doc_change(before, &doc, "Reorder canvas elements", ops)?;
    }

    Ok(RpcData::Elements(reordered))
}

pub(crate) fn group_elements(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    element_ids: Vec<ElementId>,
    title: Option<String>,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let mut seen = HashSet::new();
    let valid_ids: Vec<String> = element_ids
        .into_iter()
        .filter(|id| doc.elements.contains_key(id) && seen.insert(id.clone()))
        .collect();
    if valid_ids.is_empty() {
        return Err(EngineError::ValidationFailed(
            "groupElements requires at least one existing elementId".to_owned(),
        ));
    }

    let before = doc.clone();
    let now = Utc::now();
    let all_elems: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    let bounds = la_canvas::group_bounds(&valid_ids, &all_elems).unwrap_or_default();
    let max_z = doc.elements.values().map(|e| e.z_index).max().unwrap_or(0);

    let group_id = new_id();
    let group_el = EdgelessElement {
        id: group_id.clone(),
        xywh: bounds,
        rotate: 0.0,
        z_index: max_z.saturating_add(1),
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind: ElementKind::Group {
            title: title
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| "Group".to_owned()),
            child_ids: valid_ids.clone(),
        },
        created_at: now,
        updated_at: now,
    };

    let mut ops = Vec::with_capacity(valid_ids.len() + 1);
    for cid in &valid_ids {
        if let Some(child) = doc.elements.get_mut(cid) {
            child.group_id = Some(group_id.clone());
            child.updated_at = now;
            ops.push(OpPayload::UpdateElementContainer {
                element_id: child.id.clone(),
                group_id: child.group_id.clone(),
                frame_id: child.frame_id.clone(),
            });
        }
    }
    ops.push(OpPayload::from_element(&group_el));
    doc.elements.insert(group_id, group_el.clone());

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Group canvas elements", ops)?;
    Ok(RpcData::Element(Box::new(group_el)))
}

pub(crate) fn ungroup_element(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    group_id: &ElementId,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let Some(group_el) = doc.elements.get(group_id) else {
        return Err(EngineError::NotFound(format!(
            "group element '{group_id}' not found in document '{doc_id}'"
        )));
    };
    let child_ids = match &group_el.kind {
        ElementKind::Group { child_ids, .. } => child_ids.clone(),
        _ => {
            return Err(EngineError::ValidationFailed(format!(
                "element '{group_id}' is not a group"
            )));
        }
    };

    let before = doc.clone();
    let now = Utc::now();
    doc.elements.remove(group_id);

    let child_set: HashSet<String> = child_ids.into_iter().collect();
    let mut released = Vec::new();
    let mut ops = vec![OpPayload::DeleteElement {
        element_id: group_id.clone(),
    }];

    for el in doc.elements.values_mut() {
        if child_set.contains(&el.id) || el.group_id.as_deref() == Some(group_id.as_str()) {
            el.group_id = None;
            el.updated_at = now;
            ops.push(OpPayload::UpdateElementContainer {
                element_id: el.id.clone(),
                group_id: None,
                frame_id: el.frame_id.clone(),
            });
            released.push(el.clone());
        }
    }

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Ungroup canvas elements", ops)?;
    Ok(RpcData::Elements(released))
}

pub(crate) fn auto_layout_mindmap(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    element_id: &ElementId,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let Some(el) = doc.elements.get(element_id) else {
        return Err(EngineError::NotFound(format!(
            "mindmap element '{element_id}' not found in document '{doc_id}'"
        )));
    };
    let (layout, style, root, origin) = match &el.kind {
        ElementKind::Mindmap {
            layout,
            style,
            root,
        } => (*layout, *style, root.clone(), [el.xywh.x, el.xywh.y]),
        _ => {
            return Err(EngineError::ValidationFailed(format!(
                "element '{element_id}' is not a mindmap"
            )));
        }
    };

    let before = doc.clone();
    let now = Utc::now();
    let laid = la_canvas::layout_mindmap(&root, origin, layout, style);

    let updated = {
        let target = doc
            .elements
            .get_mut(element_id)
            .expect("mindmap verified above");
        target.xywh = laid.bounds;
        target.updated_at = now;
        target.clone()
    };

    let mut ops = vec![OpPayload::UpdateElementGeometry {
        element_id: updated.id.clone(),
        xywh: updated.xywh,
        rotate: updated.rotate,
    }];
    reroute_connectors_for_moved(&mut doc, std::slice::from_ref(element_id), &mut ops);

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Auto-layout mindmap", ops)?;
    Ok(RpcData::Element(Box::new(updated)))
}

pub(crate) fn route_connector(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    element_id: &ElementId,
) -> EngineResult<RpcData> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let Some(el) = doc.elements.get(element_id) else {
        return Err(EngineError::NotFound(format!(
            "connector element '{element_id}' not found in document '{doc_id}'"
        )));
    };
    if !matches!(el.kind, ElementKind::Connector { .. }) {
        return Err(EngineError::ValidationFailed(format!(
            "element '{element_id}' is not a connector"
        )));
    }

    let before = doc.clone();
    let now = Utc::now();
    let all_elems: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    let conn_ref = all_elems
        .iter()
        .find(|e| e.id == *element_id)
        .expect("connector present");
    let routed = la_canvas::route_connector(conn_ref, &all_elems);

    let updated = {
        let target = doc
            .elements
            .get_mut(element_id)
            .expect("connector verified above");
        if let ElementKind::Connector { waypoints, .. } = &mut target.kind {
            *waypoints = routed.waypoints.clone();
        }
        if let Some(b) = waypoints_bounds(&routed.waypoints) {
            target.xywh = b;
        }
        target.updated_at = now;
        target.clone()
    };

    let ops = vec![
        OpPayload::UpdateElementGeometry {
            element_id: updated.id.clone(),
            xywh: updated.xywh,
            rotate: updated.rotate,
        },
        OpPayload::UpdateElementKind {
            element_id: updated.id.clone(),
            kind: Box::new(updated.kind.clone()),
        },
    ];
    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Route connector", ops)?;
    Ok(RpcData::Element(Box::new(updated)))
}

pub(crate) fn export_canvas_svg(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    frame_id: Option<ElementId>,
) -> EngineResult<RpcData> {
    let ws = inner.require_workspace(workspace_id)?;
    let doc = inner.require_doc(workspace_id, doc_id)?;
    let all_elems: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    let bg = edgeless_background_str(ws.settings.edgeless_background);
    let dark_mode = matches!(ws.settings.theme, Theme::DarkChalkboard);

    let (svg, stem) = if let Some(ref fid) = frame_id {
        let frame_title = doc.elements.get(fid).and_then(|el| match &el.kind {
            ElementKind::Frame { title, .. } => Some(title.as_str()),
            _ => None,
        });
        let rendered = la_canvas::export_frame_svg(fid, &all_elems, bg, dark_mode).ok_or_else(
            || {
                EngineError::NotFound(format!(
                    "frame '{fid}' not found in document '{doc_id}'"
                ))
            },
        )?;
        let stem = frame_title
            .map(|t| slugify_filename(t, "frame"))
            .unwrap_or_else(|| slugify_filename(&doc.meta.title, "frame"));
        (rendered, stem)
    } else {
        let rendered = la_canvas::export_canvas_svg(&all_elems, bg, dark_mode);
        let stem = slugify_filename(&doc.meta.title, "canvas");
        (rendered, stem)
    };

    Ok(RpcData::ExportedFile(ExportedFile {
        filename: format!("{stem}.svg"),
        mime: "image/svg+xml".to_owned(),
        content_utf8: Some(svg),
        content_base64: None,
    }))
}

/// Structured mindmap tree mutation commands exposed on [`crate::Engine`].
#[derive(Debug, Clone)]
pub enum MindmapMutation {
    AddChild {
        parent_node_id: String,
        text: String,
    },
    AddSibling {
        sibling_node_id: String,
        text: String,
    },
    DeleteNode {
        node_id: String,
    },
    ReparentNode {
        node_id: String,
        new_parent_id: String,
        index: Option<usize>,
    },
    ToggleCollapse {
        node_id: String,
    },
    UpdateText {
        node_id: String,
        text: String,
    },
    SetLayoutAndStyle {
        layout: Option<MindmapLayout>,
        style: Option<MindmapStyle>,
    },
}

/// Apply a structured mindmap tree mutation, auto-layout its bounds, record Undo/CRDT, and reindex FTS5.
pub(crate) fn mutate_mindmap(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    element_id: &ElementId,
    mutation: MindmapMutation,
) -> EngineResult<(EdgelessElement, Option<String>)> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let Some(existing) = doc.elements.get(element_id) else {
        return Err(EngineError::NotFound(format!(
            "mindmap element '{element_id}' not found in document '{doc_id}'"
        )));
    };
    if !matches!(existing.kind, ElementKind::Mindmap { .. }) {
        return Err(EngineError::ValidationFailed(format!(
            "element '{element_id}' is not a mindmap"
        )));
    }

    let before = doc.clone();
    let now = Utc::now();
    let mut created_node_id: Option<String> = None;

    let updated = {
        let el = doc
            .elements
            .get_mut(element_id)
            .expect("mindmap verified above");
        let ElementKind::Mindmap {
            layout,
            style,
            root,
        } = &mut el.kind
        else {
            unreachable!("verified mindmap above");
        };

        match mutation {
            MindmapMutation::AddChild {
                parent_node_id,
                text,
            } => {
                let id = la_canvas::mindmap_add_child(root, &parent_node_id, text).ok_or_else(
                    || {
                        EngineError::NotFound(format!(
                            "mindmap parent node '{parent_node_id}' not found"
                        ))
                    },
                )?;
                created_node_id = Some(id);
            }
            MindmapMutation::AddSibling {
                sibling_node_id,
                text,
            } => {
                let id = la_canvas::mindmap_add_sibling(root, &sibling_node_id, text).ok_or_else(
                    || {
                        EngineError::ValidationFailed(format!(
                            "cannot add sibling for node '{sibling_node_id}' (missing or root)"
                        ))
                    },
                )?;
                created_node_id = Some(id);
            }
            MindmapMutation::DeleteNode { node_id } => {
                if !la_canvas::mindmap_delete_node(root, &node_id) {
                    return Err(EngineError::ValidationFailed(format!(
                        "cannot delete mindmap node '{node_id}' (missing or root)"
                    )));
                }
            }
            MindmapMutation::ReparentNode {
                node_id,
                new_parent_id,
                index,
            } => {
                if !la_canvas::mindmap_reparent_node(root, &node_id, &new_parent_id, index) {
                    return Err(EngineError::ValidationFailed(format!(
                        "invalid mindmap reparent of '{node_id}' under '{new_parent_id}'"
                    )));
                }
            }
            MindmapMutation::ToggleCollapse { node_id } => {
                if la_canvas::mindmap_toggle_collapse(root, &node_id).is_none() {
                    return Err(EngineError::NotFound(format!(
                        "mindmap node '{node_id}' not found"
                    )));
                }
            }
            MindmapMutation::UpdateText { node_id, text } => {
                if !la_canvas::mindmap_update_text(root, &node_id, text) {
                    return Err(EngineError::NotFound(format!(
                        "mindmap node '{node_id}' not found"
                    )));
                }
            }
            MindmapMutation::SetLayoutAndStyle {
                layout: new_layout,
                style: new_style,
            } => {
                if let Some(l) = new_layout {
                    *layout = l;
                }
                if let Some(s) = new_style {
                    *style = s;
                }
            }
        }

        let laid = la_canvas::layout_mindmap(root, [el.xywh.x, el.xywh.y], *layout, *style);
        el.xywh = laid.bounds;
        el.updated_at = now;
        el.clone()
    };

    let mut ops = vec![
        OpPayload::UpdateElementGeometry {
            element_id: updated.id.clone(),
            xywh: updated.xywh,
            rotate: updated.rotate,
        },
        OpPayload::UpdateElementKind {
            element_id: updated.id.clone(),
            kind: Box::new(updated.kind.clone()),
        },
    ];
    reroute_connectors_for_moved(&mut doc, std::slice::from_ref(element_id), &mut ops);

    doc.meta.updated_at = now;
    doc.revision = doc.revision.saturating_add(1);
    inner.commit_doc_change(before, &doc, "Mutate mindmap", ops)?;
    Ok((updated, created_node_id))
}

/// Capture elements spatially inside `frame_id` (setting their `frame_id`) and return captured IDs.
pub(crate) fn capture_frame_elements(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    frame_id: &ElementId,
) -> EngineResult<Vec<ElementId>> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let Some(frame) = doc.elements.get(frame_id).cloned() else {
        return Err(EngineError::NotFound(format!(
            "frame '{frame_id}' not found in document '{doc_id}'"
        )));
    };
    if !matches!(frame.kind, ElementKind::Frame { .. }) {
        return Err(EngineError::ValidationFailed(format!(
            "element '{frame_id}' is not a frame"
        )));
    }

    let before = doc.clone();
    let now = Utc::now();
    let all_elems: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    let captured = la_canvas::frame_captured_elements(&frame, &all_elems);
    let captured_set: HashSet<&str> = captured.iter().map(String::as_str).collect();

    let mut ops = Vec::new();
    for el in doc.elements.values_mut() {
        if el.id == *frame_id {
            continue;
        }
        let should_capture = captured_set.contains(el.id.as_str());
        let new_frame_id = if should_capture {
            Some(frame_id.clone())
        } else if el.frame_id.as_deref() == Some(frame_id.as_str()) {
            None
        } else {
            continue;
        };
        if el.frame_id != new_frame_id {
            el.frame_id = new_frame_id;
            el.updated_at = now;
            ops.push(OpPayload::UpdateElementContainer {
                element_id: el.id.clone(),
                group_id: el.group_id.clone(),
                frame_id: el.frame_id.clone(),
            });
        }
    }

    if !ops.is_empty() {
        doc.meta.updated_at = now;
        doc.revision = doc.revision.saturating_add(1);
        inner.commit_doc_change(before, &doc, "Capture frame elements", ops)?;
    }

    Ok(captured)
}

/// Return all presentation frames in canonical slide order, optionally reordering them according
/// to `ordered_frame_ids`.
pub(crate) fn presentation_frames(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
) -> EngineResult<Vec<EdgelessElement>> {
    let doc = inner.require_doc(workspace_id, doc_id)?;
    let all_elems: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    Ok(la_canvas::ordered_presentation_frames(&all_elems)
        .into_iter()
        .cloned()
        .collect())
}

pub(crate) fn reorder_presentation_frames(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    doc_id: &DocId,
    ordered_frame_ids: &[ElementId],
) -> EngineResult<Vec<EdgelessElement>> {
    let mut doc = inner.require_doc(workspace_id, doc_id)?;
    let before = doc.clone();
    let now = Utc::now();

    let order_map: HashMap<&str, i32> = ordered_frame_ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i as i32))
        .collect();

    let mut ops = Vec::new();
    for el in doc.elements.values_mut() {
        if let Some(&new_order) = order_map.get(el.id.as_str())
            && let ElementKind::Frame { order, .. } = &mut el.kind
        {
            *order = new_order;
            el.updated_at = now;
            ops.push(OpPayload::UpdateElementKind {
                element_id: el.id.clone(),
                kind: Box::new(el.kind.clone()),
            });
        }
    }

    if !ops.is_empty() {
        doc.meta.updated_at = now;
        doc.revision = doc.revision.saturating_add(1);
        inner.commit_doc_change(before, &doc, "Reorder presentation frames", ops)?;
    }

    let all_elems: Vec<EdgelessElement> = doc.elements.values().cloned().collect();
    Ok(la_canvas::ordered_presentation_frames(&all_elems)
        .into_iter()
        .cloned()
        .collect())
}
