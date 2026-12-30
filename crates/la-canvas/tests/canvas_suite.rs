//! Comprehensive integration & unit test suite for `la-canvas`.

use std::collections::HashMap;

use chrono::{TimeZone, Utc};
use la_canvas::*;
use la_model::{
    CanvasAlignment, ConnectorEndpoint, ConnectorMode, EdgelessElement, ElementKind, FontFamily,
    FramePreset, MindmapLayout, MindmapNode, MindmapStyle, PaperStock, PenKind, PointStyle,
    RichTextSpan, ShapeStyle, ShapeType, StickyColor, TextAlign, TextMarks, XYWH, ZOrderAction,
};

fn fixed_ts() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 15, 10, 0, 0).unwrap()
}

fn make_el(id: &str, xywh: XYWH, z_index: i64, kind: ElementKind) -> EdgelessElement {
    let ts = fixed_ts();
    EdgelessElement {
        id: id.to_string(),
        xywh,
        rotate: 0.0,
        z_index,
        locked: false,
        opacity: 1.0,
        group_id: None,
        frame_id: None,
        kind,
        created_at: ts,
        updated_at: ts,
    }
}

fn make_shape(
    id: &str,
    xywh: XYWH,
    z_index: i64,
    shape_type: ShapeType,
    style: ShapeStyle,
) -> EdgelessElement {
    make_el(
        id,
        xywh,
        z_index,
        ElementKind::Shape {
            shape_type,
            style,
            fill: Some("#f8f5ee".to_string()),
            stroke: "#2a2420".to_string(),
            stroke_width: 2.0,
            dashed: false,
            text: String::new(),
            font_size: 16.0,
            radius: 16.0,
        },
    )
}

fn sample_mindmap_root() -> MindmapNode {
    MindmapNode {
        id: "root".into(),
        text: "Looseleaf Architecture".into(),
        collapsed: false,
        color: None,
        children: vec![
            MindmapNode {
                id: "b1".into(),
                text: "Geometry Engine".into(),
                collapsed: false,
                color: None,
                children: vec![
                    MindmapNode {
                        id: "b1-1".into(),
                        text: "Hit Testing & AABB".into(),
                        collapsed: false,
                        color: None,
                        children: vec![],
                    },
                    MindmapNode {
                        id: "b1-2".into(),
                        text: "Snap Guides & Alignment".into(),
                        collapsed: false,
                        color: None,
                        children: vec![MindmapNode {
                            id: "b1-2-1".into(),
                            text: "Grid Fallback".into(),
                            collapsed: false,
                            color: None,
                            children: vec![],
                        }],
                    },
                ],
            },
            MindmapNode {
                id: "b2".into(),
                text: "Connector Router".into(),
                collapsed: false,
                color: None,
                children: vec![
                    MindmapNode {
                        id: "b2-1".into(),
                        text: "Orthogonal Clearance".into(),
                        collapsed: false,
                        color: None,
                        children: vec![],
                    },
                    MindmapNode {
                        id: "b2-2".into(),
                        text: "Cubic Bezier Curves".into(),
                        collapsed: false,
                        color: None,
                        children: vec![],
                    },
                ],
            },
            MindmapNode {
                id: "b3".into(),
                text: "SVG Stationery Export".into(),
                collapsed: false,
                color: Some("#3b7a4b".into()),
                children: vec![],
            },
            MindmapNode {
                id: "b4".into(),
                text: "Presentation Frames".into(),
                collapsed: false,
                color: None,
                children: vec![],
            },
        ],
    }
}

/// Minimal strict XML structural validator checking well-formed tag nesting, attribute quoting,
/// and absence of unescaped `<` or bare `&` inside text nodes.
fn assert_valid_xml_svg(svg: &str) {
    assert!(
        svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""),
        "SVG must start with standalone xmlns declaration"
    );
    assert!(svg.ends_with("</svg>"), "SVG must end with </svg>");

    let bytes = svg.as_bytes();
    let mut i = 0;
    let mut stack: Vec<String> = Vec::new();

    while i < bytes.len() {
        if bytes[i] == b'<' {
            let start = i;
            let mut in_quote: Option<u8> = None;
            i += 1;
            while i < bytes.len() {
                let c = bytes[i];
                if let Some(q) = in_quote {
                    if c == q {
                        in_quote = None;
                    }
                } else if c == b'"' || c == b'\'' {
                    in_quote = Some(c);
                } else if c == b'>' {
                    break;
                }
                i += 1;
            }
            assert!(i < bytes.len(), "Unclosed XML tag starting at {start}");
            assert!(in_quote.is_none(), "Unclosed attribute quote in tag");
            let tag_inner = &svg[start + 1..i];
            i += 1;

            if let Some(closing) = tag_inner.strip_prefix('/') {
                let name = closing.trim();
                let popped = stack.pop().expect("Unexpected closing tag");
                assert_eq!(popped, name, "Mismatched closing tag </{name}>");
            } else {
                let self_closing = tag_inner.ends_with('/');
                let name = tag_inner
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("");
                assert!(!name.is_empty(), "Empty XML tag name");
                if !self_closing {
                    stack.push(name.to_string());
                }
            }
        } else {
            let text_start = i;
            while i < bytes.len() && bytes[i] != b'<' {
                i += 1;
            }
            let text = &svg[text_start..i];
            assert!(
                !text.contains('>'),
                "Unescaped '>' inside XML text node: {text:?}"
            );
            // Verify every '&' starts a recognized entity or numeric char ref.
            for (pos, _) in text.match_indices('&') {
                let tail = &text[pos..];
                let valid = tail.starts_with("&amp;")
                    || tail.starts_with("&lt;")
                    || tail.starts_with("&gt;")
                    || tail.starts_with("&quot;")
                    || tail.starts_with("&apos;")
                    || tail.starts_with("&#");
                assert!(valid, "Bare unescaped '&' in XML text: {tail:?}");
            }
        }
    }

    assert!(stack.is_empty(), "Unclosed XML tags remaining: {stack:?}");
}

// =============================================================================
// 1. Spatial AABB, Hit-Testing & Selection
// =============================================================================

#[test]
fn element_bounds_rotated_and_normalized() {
    let mut rect = make_shape(
        "r1",
        XYWH::new(0.0, 0.0, 100.0, 20.0),
        1,
        ShapeType::Rect,
        ShapeStyle::General,
    );
    assert_eq!(element_bounds(&rect), XYWH::new(0.0, 0.0, 100.0, 20.0));

    // Rotating 100x20 rect by 90° around center (50, 10) gives 20x100 AABB at (40, -40).
    rect.rotate = 90.0;
    let b = element_bounds(&rect);
    assert!((b.x - 40.0).abs() < 1e-6);
    assert!((b.y - (-40.0)).abs() < 1e-6);
    assert!((b.w - 20.0).abs() < 1e-6);
    assert!((b.h - 100.0).abs() < 1e-6);

    // Negative width/height normalizes cleanly.
    let inv = make_shape(
        "r2",
        XYWH::new(100.0, 80.0, -40.0, -30.0),
        1,
        ShapeType::Rect,
        ShapeStyle::General,
    );
    assert_eq!(element_bounds(&inv), XYWH::new(60.0, 50.0, 40.0, 30.0));
}

#[test]
fn element_bounds_brush_mindmap_and_combined() {
    assert_eq!(combined_bounds(&[]), None);

    let brush = make_el(
        "brush-1",
        XYWH::default(),
        1,
        ElementKind::Brush {
            points: vec![[10.0, 20.0, 0.5], [110.0, 70.0, 0.8]],
            color: "#2a2420".into(),
            stroke_width: 4.0,
            pen_kind: PenKind::Felt,
        },
    );
    let bb = element_bounds(&brush);
    assert!((bb.x - 8.0).abs() < 1e-6);
    assert!((bb.y - 18.0).abs() < 1e-6);
    assert!((bb.right() - 112.0).abs() < 1e-6);
    assert!((bb.bottom() - 72.0).abs() < 1e-6);

    let mm = make_el(
        "mm-1",
        XYWH::new(200.0, 100.0, 160.0, 48.0),
        2,
        ElementKind::Mindmap {
            layout: MindmapLayout::Right,
            style: MindmapStyle::One,
            root: Box::new(sample_mindmap_root()),
        },
    );
    let mb = element_bounds(&mm);
    assert!(mb.w > 350.0, "Mindmap bounds must encompass expanded children");
    assert!(mb.h > 150.0);

    let all = vec![brush, mm];
    let cb = combined_bounds(&all).unwrap();
    assert!((cb.x - 8.0).abs() < 1e-6);
    assert!(cb.right() >= mb.right() - 1e-6);
}

#[test]
fn hit_test_topmost_z_index_and_rotated_rect() {
    let low = make_shape(
        "low",
        XYWH::new(0.0, 0.0, 100.0, 100.0),
        1,
        ShapeType::Rect,
        ShapeStyle::General,
    );
    let high = make_shape(
        "high",
        XYWH::new(20.0, 20.0, 100.0, 100.0),
        10,
        ShapeType::Rect,
        ShapeStyle::General,
    );
    let elements = vec![high.clone(), low.clone()];
    assert_eq!(hit_test_point(&elements, 50.0, 50.0, 0.0).as_deref(), Some("high"));
    assert_eq!(hit_test_point(&elements, 10.0, 10.0, 0.0).as_deref(), Some("low"));
    assert_eq!(hit_test_point(&elements, 200.0, 200.0, 0.0), None);

    // Rotated 90° thin bar at (0, 0, 100, 20), center (50, 10) -> vertical bar x in [40..60], y in [-40..60].
    let mut bar = make_shape(
        "bar",
        XYWH::new(0.0, 0.0, 100.0, 20.0),
        5,
        ShapeType::Rect,
        ShapeStyle::General,
    );
    bar.rotate = 90.0;
    let rotated = vec![bar];
    assert_eq!(hit_test_point(&rotated, 50.0, 50.0, 0.0).as_deref(), Some("bar"));
    assert_eq!(hit_test_point(&rotated, 50.0, -30.0, 0.0).as_deref(), Some("bar"));
    assert_eq!(hit_test_point(&rotated, 90.0, 10.0, 0.0), None);
}

#[test]
fn hit_test_ellipse_diamond_triangle_rounded_rect() {
    let ellipse = make_shape(
        "ellipse",
        XYWH::new(0.0, 0.0, 100.0, 100.0),
        1,
        ShapeType::Ellipse,
        ShapeStyle::General,
    );
    assert_eq!(
        hit_test_point(std::slice::from_ref(&ellipse), 50.0, 50.0, 0.0).as_deref(),
        Some("ellipse")
    );
    assert_eq!(hit_test_point(std::slice::from_ref(&ellipse), 5.0, 5.0, 0.0), None);

    let diamond = make_shape(
        "diamond",
        XYWH::new(0.0, 0.0, 100.0, 100.0),
        1,
        ShapeType::Diamond,
        ShapeStyle::General,
    );
    assert_eq!(
        hit_test_point(std::slice::from_ref(&diamond), 50.0, 50.0, 0.0).as_deref(),
        Some("diamond")
    );
    assert_eq!(hit_test_point(std::slice::from_ref(&diamond), 10.0, 10.0, 0.0), None);
    // Right on diamond edge (25, 25) should hit.
    assert_eq!(
        hit_test_point(std::slice::from_ref(&diamond), 25.0, 25.0, 1.0).as_deref(),
        Some("diamond")
    );

    let tri = make_shape(
        "tri",
        XYWH::new(0.0, 0.0, 100.0, 100.0),
        1,
        ShapeType::Triangle,
        ShapeStyle::General,
    );
    assert_eq!(
        hit_test_point(std::slice::from_ref(&tri), 50.0, 75.0, 0.0).as_deref(),
        Some("tri")
    );
    assert_eq!(hit_test_point(std::slice::from_ref(&tri), 10.0, 10.0, 0.0), None);

    let mut rounded = make_shape(
        "rr",
        XYWH::new(0.0, 0.0, 100.0, 100.0),
        1,
        ShapeType::RoundedRect,
        ShapeStyle::General,
    );
    if let ElementKind::Shape { ref mut radius, .. } = rounded.kind {
        *radius = 30.0;
    }
    assert_eq!(
        hit_test_point(std::slice::from_ref(&rounded), 50.0, 50.0, 0.0).as_deref(),
        Some("rr")
    );
    assert_eq!(hit_test_point(std::slice::from_ref(&rounded), 2.0, 2.0, 0.0), None);
}

#[test]
fn hit_test_brush_connector_and_mindmap_nodes() {
    let brush = make_el(
        "b1",
        XYWH::default(),
        2,
        ElementKind::Brush {
            points: vec![[0.0, 0.0, 0.5], [100.0, 100.0, 0.5]],
            color: "#2a2420".into(),
            stroke_width: 4.0,
            pen_kind: PenKind::Felt,
        },
    );
    assert_eq!(
        hit_test_point(std::slice::from_ref(&brush), 50.0, 50.0, 3.0).as_deref(),
        Some("b1")
    );
    assert_eq!(hit_test_point(std::slice::from_ref(&brush), 10.0, 90.0, 3.0), None);

    let box_a = make_shape("a", XYWH::new(0.0, 0.0, 80.0, 60.0), 1, ShapeType::Rect, ShapeStyle::General);
    let box_b = make_shape("b", XYWH::new(280.0, 120.0, 80.0, 60.0), 1, ShapeType::Rect, ShapeStyle::General);
    let conn = make_el(
        "c1",
        XYWH::default(),
        5,
        ElementKind::Connector {
            mode: ConnectorMode::Curve,
            source: ConnectorEndpoint::Element {
                element_id: "a".into(),
                anchor: [0.5, 0.5],
            },
            target: ConnectorEndpoint::Element {
                element_id: "b".into(),
                anchor: [0.5, 0.5],
            },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: false,
            label: None,
            waypoints: vec![],
        },
    );
    let scene = vec![box_a, box_b, conn.clone()];
    let routed = route_connector(&conn, &scene);
    // Midpoint label_position lies directly on the cubic Bezier curve.
    assert_eq!(
        hit_test_point(&scene, routed.label_position[0], routed.label_position[1], 4.0).as_deref(),
        Some("c1")
    );
    assert_eq!(hit_test_point(&scene, 180.0, 260.0, 4.0), None);

    // Mindmap node boxes hit-test + collapsed subtree miss.
    let mut root = sample_mindmap_root();
    mindmap_toggle_collapse(&mut root, "b1");
    let laid = layout_mindmap(&root, [50.0, 50.0], MindmapLayout::Right, MindmapStyle::One);
    let b2_box = laid.nodes.iter().find(|n| n.id == "b2").unwrap().xywh;
    let mm = make_el(
        "mm",
        XYWH::new(50.0, 50.0, 160.0, 48.0),
        3,
        ElementKind::Mindmap {
            layout: MindmapLayout::Right,
            style: MindmapStyle::One,
            root: Box::new(root),
        },
    );
    let [bx, by] = b2_box.center();
    assert_eq!(
        hit_test_point(std::slice::from_ref(&mm), bx, by, 2.0).as_deref(),
        Some("mm")
    );
    assert_eq!(hit_test_point(std::slice::from_ref(&mm), -100.0, -100.0, 2.0), None);
}

#[test]
fn marquee_select_handles_normal_and_inverted_rects() {
    let e1 = make_shape("e1", XYWH::new(10.0, 10.0, 40.0, 40.0), 1, ShapeType::Rect, ShapeStyle::General);
    let e2 = make_shape("e2", XYWH::new(120.0, 120.0, 40.0, 40.0), 2, ShapeType::Rect, ShapeStyle::General);
    let e3 = make_shape("e3", XYWH::new(400.0, 400.0, 40.0, 40.0), 3, ShapeType::Rect, ShapeStyle::General);
    let els = vec![e1, e2, e3];

    assert_eq!(
        marquee_select(&els, XYWH::new(0.0, 0.0, 150.0, 150.0)),
        vec!["e1".to_string(), "e2".to_string()]
    );
    // Inverted right-to-left, bottom-to-top drag marquee.
    assert_eq!(
        marquee_select(&els, XYWH::new(150.0, 150.0, -150.0, -150.0)),
        vec!["e1".to_string(), "e2".to_string()]
    );
}

// =============================================================================
// 2. Smart Snap, Alignment, Distribution & Z-Order
// =============================================================================

#[test]
fn snap_guides_peer_priority_and_grid_fallback() {
    let peers = vec![
        XYWH::new(100.0, 200.0, 80.0, 60.0),
        XYWH::new(300.0, 200.0, 80.0, 60.0),
    ];

    // Moving box slightly off left=100 and top=200 (within threshold 6.0).
    let res = compute_snap_and_guides(
        XYWH::new(103.5, 196.0, 80.0, 60.0),
        &peers,
        Some(20.0),
        6.0,
    );
    assert!(res.snapped_x);
    assert!(res.snapped_y);
    assert!((res.x - 100.0).abs() < 1e-6);
    assert!((res.y - 200.0).abs() < 1e-6);
    assert!(
        res.guides
            .iter()
            .any(|g| g.orientation == GuideOrientation::Vertical && (g.position - 100.0).abs() < 1e-6)
    );
    assert!(
        res.guides
            .iter()
            .any(|g| g.orientation == GuideOrientation::Horizontal && (g.position - 200.0).abs() < 1e-6)
    );

    // Grid snap when far from peers.
    let grid_res = compute_snap_and_guides(
        XYWH::new(22.5, 38.0, 40.0, 40.0),
        &[],
        Some(20.0),
        5.0,
    );
    assert!(grid_res.snapped_x);
    assert!(grid_res.snapped_y);
    assert!((grid_res.x - 20.0).abs() < 1e-6);
    assert!((grid_res.y - 40.0).abs() < 1e-6);
    assert!(grid_res.guides.is_empty());

    // Outside threshold does not snap.
    let no_snap = compute_snap_and_guides(
        XYWH::new(29.0, 51.0, 40.0, 40.0),
        &[],
        Some(20.0),
        4.0,
    );
    assert!(!no_snap.snapped_x);
    assert!(!no_snap.snapped_y);
    assert!((no_snap.x - 29.0).abs() < 1e-6);
    assert!((no_snap.y - 51.0).abs() < 1e-6);
}

#[test]
fn align_and_distribute_all_modes() {
    let els = vec![
        make_shape("a", XYWH::new(10.0, 20.0, 40.0, 30.0), 1, ShapeType::Rect, ShapeStyle::General),
        make_shape("b", XYWH::new(110.0, 90.0, 60.0, 50.0), 2, ShapeType::Rect, ShapeStyle::General),
        make_shape("c", XYWH::new(250.0, 200.0, 50.0, 40.0), 3, ShapeType::Rect, ShapeStyle::General),
    ];
    let ids = vec!["a".into(), "b".into(), "c".into()];

    // Left: all x == 10.0
    let left: HashMap<_, _> = align_elements(&els, &ids, AlignMode::Left).into_iter().collect();
    assert!((left["a"].x - 10.0).abs() < 1e-6);
    assert!((left["b"].x - 10.0).abs() < 1e-6);
    assert!((left["c"].x - 10.0).abs() < 1e-6);

    // Right: all right == 300.0 (250 + 50)
    let right: HashMap<_, _> = align_elements(&els, &ids, AlignMode::Right).into_iter().collect();
    assert!((right["a"].right() - 300.0).abs() < 1e-6);
    assert!((right["b"].right() - 300.0).abs() < 1e-6);
    assert!((right["c"].right() - 300.0).abs() < 1e-6);

    // CenterX: union is [10..300] -> center 155.0
    let cx: HashMap<_, _> = align_elements(&els, &ids, AlignMode::CenterX).into_iter().collect();
    assert!((cx["a"].center()[0] - 155.0).abs() < 1e-6);
    assert!((cx["b"].center()[0] - 155.0).abs() < 1e-6);
    assert!((cx["c"].center()[0] - 155.0).abs() < 1e-6);

    // Top: all y == 20.0
    let top: HashMap<_, _> = align_elements(&els, &ids, AlignMode::Top).into_iter().collect();
    assert!((top["c"].y - 20.0).abs() < 1e-6);

    // Bottom: all bottom == 240.0 (200 + 40)
    let bot: HashMap<_, _> = align_elements(&els, &ids, AlignMode::Bottom).into_iter().collect();
    assert!((bot["a"].bottom() - 240.0).abs() < 1e-6);

    // CenterY: union is [20..240] -> center 130.0
    let cy: HashMap<_, _> = align_elements(&els, &ids, AlignMode::CenterY).into_iter().collect();
    assert!((cy["a"].center()[1] - 130.0).abs() < 1e-6);
    assert!((cy["b"].center()[1] - 130.0).abs() < 1e-6);
    assert!((cy["c"].center()[1] - 130.0).abs() < 1e-6);

    // Horizontal distribution: span = 300 - 10 = 290, sum_w = 40+60+50 = 150, gap = 70.
    // Expected: a.x = 10, b.x = 10 + 40 + 70 = 120, c.x = 120 + 60 + 70 = 250.
    let dist_h: HashMap<_, _> =
        distribute_elements(&els, &ids, DistributeAxis::Horizontal).into_iter().collect();
    assert!((dist_h["a"].x - 10.0).abs() < 1e-6);
    assert!((dist_h["b"].x - 120.0).abs() < 1e-6);
    assert!((dist_h["c"].x - 250.0).abs() < 1e-6);

    // Vertical distribution: span = 240 - 20 = 220, sum_h = 30+50+40 = 120, gap = 50.
    // Expected: a.y = 20, b.y = 20 + 30 + 50 = 100, c.y = 100 + 50 + 50 = 200.
    let dist_v: HashMap<_, _> =
        apply_canvas_alignment(&els, &ids, CanvasAlignment::DistributeV).into_iter().collect();
    assert!((dist_v["a"].y - 20.0).abs() < 1e-6);
    assert!((dist_v["b"].y - 100.0).abs() < 1e-6);
    assert!((dist_v["c"].y - 200.0).abs() < 1e-6);

    // Edge cases: too few elements.
    assert!(align_elements(&els, &["a".into()], AlignMode::Left).is_empty());
    assert!(distribute_elements(&els, &["a".into(), "b".into()], DistributeAxis::Horizontal).is_empty());
}

#[test]
fn reorder_z_index_all_actions_and_multi_selection() {
    let els = vec![
        make_shape("a", XYWH::new(0.0, 0.0, 50.0, 50.0), 1, ShapeType::Rect, ShapeStyle::General),
        make_shape("b", XYWH::new(0.0, 0.0, 50.0, 50.0), 2, ShapeType::Rect, ShapeStyle::General),
        make_shape("c", XYWH::new(0.0, 0.0, 50.0, 50.0), 3, ShapeType::Rect, ShapeStyle::General),
        make_shape("d", XYWH::new(0.0, 0.0, 50.0, 50.0), 4, ShapeType::Rect, ShapeStyle::General),
    ];

    let front: Vec<String> = reorder_z_index(&els, &["a".into()], ZOrderAction::BringToFront)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(front, vec!["b", "c", "d", "a"]);

    let back: Vec<String> = reorder_z_index(&els, &["d".into()], ZOrderAction::SendToBack)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(back, vec!["d", "a", "b", "c"]);

    let fwd: Vec<String> =
        reorder_z_index(&els, &["a".into(), "b".into()], ZOrderAction::BringForward)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
    assert_eq!(fwd, vec!["c", "a", "b", "d"]);

    let bwd: Vec<String> =
        reorder_z_index(&els, &["c".into(), "d".into()], ZOrderAction::SendBackward)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
    assert_eq!(bwd, vec!["a", "c", "d", "b"]);

    // Strictly monotonic z-indices even when inputs had tied z_index = 0.
    let tied = vec![
        make_shape("x", XYWH::new(0.0, 0.0, 20.0, 20.0), 0, ShapeType::Rect, ShapeStyle::General),
        make_shape("y", XYWH::new(0.0, 0.0, 20.0, 20.0), 0, ShapeType::Rect, ShapeStyle::General),
        make_shape("z", XYWH::new(0.0, 0.0, 20.0, 20.0), 0, ShapeType::Rect, ShapeStyle::General),
    ];
    let reordered = reorder_z_index(&tied, &["x".into()], ZOrderAction::BringToFront);
    assert!(reordered[0].1 < reordered[1].1 && reordered[1].1 < reordered[2].1);
    assert_eq!(reordered[2].0, "x");
}

// =============================================================================
// 3. Smart Connector Auto-Routing & Live Reroute
// =============================================================================

#[test]
fn route_connector_straight_orthogonal_curve_and_obstacle_clearance() {
    let src = make_shape("src", XYWH::new(0.0, 100.0, 100.0, 80.0), 1, ShapeType::Rect, ShapeStyle::General);
    let dst = make_shape("dst", XYWH::new(360.0, 100.0, 100.0, 80.0), 1, ShapeType::Rect, ShapeStyle::General);
    let blocker = make_shape("obs", XYWH::new(180.0, 80.0, 100.0, 120.0), 1, ShapeType::Rect, ShapeStyle::General);

    // 1. Straight connector with Auto magnetic ports.
    let c_straight = make_el(
        "c-straight",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Straight,
            source: ConnectorEndpoint::Element { element_id: "src".into(), anchor: [0.5, 0.5] },
            target: ConnectorEndpoint::Element { element_id: "dst".into(), anchor: [0.5, 0.5] },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: false,
            label: Some("direct".into()),
            waypoints: vec![],
        },
    );
    let scene = vec![src.clone(), dst.clone(), blocker.clone(), c_straight.clone()];
    let r_straight = route_connector(&c_straight, &scene);
    assert_eq!(r_straight.start_face, AnchorFace::East);
    assert_eq!(r_straight.end_face, AnchorFace::West);
    assert_eq!(r_straight.start, [100.0, 140.0]);
    assert_eq!(r_straight.end, [360.0, 140.0]);
    assert_eq!(r_straight.label_position, [230.0, 140.0]);
    assert!(r_straight.svg_path.starts_with("M ") && r_straight.svg_path.contains(" L "));

    // 2. Orthogonal connector must clear the intermediate blocker obstacle cleanly!
    let c_ortho = make_el(
        "c-ortho",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Orthogonal,
            source: ConnectorEndpoint::Element { element_id: "src".into(), anchor: [1.0, 0.5] },
            target: ConnectorEndpoint::Element { element_id: "dst".into(), anchor: [0.0, 0.5] },
            front_style: PointStyle::Circle,
            rear_style: PointStyle::Arrow,
            stroke: "#2c4f9e".into(),
            stroke_width: 2.0,
            dashed: false,
            label: Some("detour".into()),
            waypoints: vec![],
        },
    );
    let scene_ortho = vec![src.clone(), dst.clone(), blocker.clone(), c_ortho.clone()];
    let r_ortho = route_connector(&c_ortho, &scene_ortho);
    assert!(r_ortho.waypoints.len() >= 4, "Orthogonal detour should elbow around obstacle");
    for seg in r_ortho.waypoints.windows(2) {
        let is_horizontal = (seg[0][1] - seg[1][1]).abs() < 1e-4;
        let is_vertical = (seg[0][0] - seg[1][0]).abs() < 1e-4;
        assert!(is_horizontal || is_vertical, "Segment {seg:?} is not orthogonal");
        // Verify segment midpoint never lies inside the obstacle interior.
        let mid = [(seg[0][0] + seg[1][0]) * 0.5, (seg[0][1] + seg[1][1]) * 0.5];
        assert!(
            !blocker.xywh.contains_point(mid[0], mid[1]),
            "Orthogonal segment {seg:?} penetrated blocker obstacle!"
        );
    }

    // 3. Curve connector uses cubic Bezier with exact t=0.5 label midpoint.
    let c_curve = make_el(
        "c-curve",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Curve,
            source: ConnectorEndpoint::Element { element_id: "src".into(), anchor: [0.5, 0.0] },
            target: ConnectorEndpoint::Element { element_id: "dst".into(), anchor: [0.5, 1.0] },
            front_style: PointStyle::Diamond,
            rear_style: PointStyle::Triangle,
            stroke: "#df6b3c".into(),
            stroke_width: 2.5,
            dashed: true,
            label: Some("curved".into()),
            waypoints: vec![],
        },
    );
    let r_curve = route_connector(&c_curve, &scene);
    assert_eq!(r_curve.start_face, AnchorFace::North);
    assert_eq!(r_curve.end_face, AnchorFace::South);
    assert_eq!(r_curve.waypoints.len(), 4);
    assert!(r_curve.svg_path.contains(" C "));
    let expected_mid = eval_cubic_bezier(
        r_curve.waypoints[0],
        r_curve.waypoints[1],
        r_curve.waypoints[2],
        r_curve.waypoints[3],
        0.5,
    );
    assert!((r_curve.label_position[0] - expected_mid[0]).abs() < 1e-6);
    assert!((r_curve.label_position[1] - expected_mid[1]).abs() < 1e-6);
}

#[test]
fn reroute_connected_only_updates_attached_connectors() {
    let a = make_shape("a", XYWH::new(0.0, 0.0, 100.0, 60.0), 1, ShapeType::Rect, ShapeStyle::General);
    let b = make_shape("b", XYWH::new(300.0, 0.0, 100.0, 60.0), 1, ShapeType::Rect, ShapeStyle::General);
    let c = make_shape("c", XYWH::new(300.0, 200.0, 100.0, 60.0), 1, ShapeType::Rect, ShapeStyle::General);

    let conn_ab = make_el(
        "conn-ab",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Straight,
            source: ConnectorEndpoint::Element { element_id: "a".into(), anchor: [0.5, 0.5] },
            target: ConnectorEndpoint::Element { element_id: "b".into(), anchor: [0.5, 0.5] },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: false,
            label: None,
            waypoints: vec![],
        },
    );
    let conn_bc = make_el(
        "conn-bc",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Orthogonal,
            source: ConnectorEndpoint::Element { element_id: "b".into(), anchor: [0.5, 0.5] },
            target: ConnectorEndpoint::Element { element_id: "c".into(), anchor: [0.5, 0.5] },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: false,
            label: None,
            waypoints: vec![],
        },
    );

    let els = vec![a, b, c, conn_ab, conn_bc];

    // Moving only "a" should reroute ONLY "conn-ab".
    let updates_a = reroute_connected(&els, &["a".into()]);
    assert_eq!(updates_a.len(), 1);
    assert_eq!(updates_a[0].0, "conn-ab");
    assert_eq!(updates_a[0].1.first(), Some(&[100.0, 30.0]));
    assert_eq!(updates_a[0].1.last(), Some(&[300.0, 30.0]));

    // Moving "b" should reroute BOTH "conn-ab" and "conn-bc".
    let updates_b = reroute_connected(&els, &["b".into()]);
    assert_eq!(updates_b.len(), 2);
}

#[test]
fn route_connector_self_loop_and_free_points_never_panic() {
    let box_a = make_shape("a", XYWH::new(50.0, 50.0, 100.0, 80.0), 1, ShapeType::Rect, ShapeStyle::General);
    let self_loop = make_el(
        "loop",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Orthogonal,
            source: ConnectorEndpoint::Element { element_id: "a".into(), anchor: [0.5, 0.5] },
            target: ConnectorEndpoint::Element { element_id: "a".into(), anchor: [0.5, 0.5] },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: false,
            label: None,
            waypoints: vec![],
        },
    );
    let routed = route_connector(&self_loop, &[box_a, self_loop.clone()]);
    assert_ne!(routed.start, routed.end);
    assert!(routed.waypoints.len() >= 3);

    // Free point-to-point connector.
    let free = make_el(
        "free",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Straight,
            source: ConnectorEndpoint::Point { x: 10.0, y: 20.0 },
            target: ConnectorEndpoint::Point { x: 110.0, y: 220.0 },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: false,
            label: None,
            waypoints: vec![],
        },
    );
    let r_free = route_connector(&free, std::slice::from_ref(&free));
    assert_eq!(r_free.start, [10.0, 20.0]);
    assert_eq!(r_free.end, [110.0, 220.0]);
    assert_eq!(r_free.label_position, [60.0, 120.0]);
}

// =============================================================================
// 4. Interactive Mindmap Auto-Layout & Mutations
// =============================================================================

fn assert_no_node_overlaps(result: &MindmapLayoutResult) {
    for i in 0..result.nodes.len() {
        for j in (i + 1)..result.nodes.len() {
            let a = result.nodes[i].xywh;
            let b = result.nodes[j].xywh;
            assert!(
                !a.intersects(&b),
                "Mindmap nodes '{}' ({a:?}) and '{}' ({b:?}) overlap!",
                result.nodes[i].id,
                result.nodes[j].id
            );
        }
    }
}

#[test]
fn layout_mindmap_right_left_balanced_non_overlapping_and_deterministic() {
    let root = sample_mindmap_root();
    let origin = [400.0, 300.0];

    // Right layout (curved branches via Style::One)
    let right1 = layout_mindmap(&root, origin, MindmapLayout::Right, MindmapStyle::One);
    let right2 = layout_mindmap(&root, origin, MindmapLayout::Right, MindmapStyle::One);
    assert_eq!(right1, right2, "Mindmap layout must be 100% deterministic");
    assert_no_node_overlaps(&right1);
    assert_eq!(right1.nodes.len(), 10);
    assert_eq!(right1.branches.len(), 9);
    let root_box = right1.nodes[0].xywh;
    assert_eq!(right1.nodes[0].side, MindmapSide::Root);
    for node in &right1.nodes[1..] {
        assert_eq!(node.side, MindmapSide::Right);
        assert!(node.xywh.x > root_box.right());
    }
    assert!(right1.branches.iter().all(|b| b.svg_path.contains(" C ")));

    // Left layout (stepped branches via Style::Two)
    let left = layout_mindmap(&root, origin, MindmapLayout::Left, MindmapStyle::Two);
    assert_no_node_overlaps(&left);
    for node in &left.nodes[1..] {
        assert_eq!(node.side, MindmapSide::Left);
        assert!(node.xywh.right() < root_box.x);
    }
    assert!(left.branches.iter().all(|b| b.svg_path.contains(" L ")));

    // Balanced layout splits children across both sides with zero overlaps.
    let balanced = layout_mindmap(&root, origin, MindmapLayout::Balanced, MindmapStyle::Three);
    assert_no_node_overlaps(&balanced);
    let right_count = balanced
        .nodes
        .iter()
        .filter(|n| n.side == MindmapSide::Right)
        .count();
    let left_count = balanced
        .nodes
        .iter()
        .filter(|n| n.side == MindmapSide::Left)
        .count();
    assert!(right_count > 0 && left_count > 0);
}

#[test]
fn layout_mindmap_collapse_and_tree_mutations() {
    let mut root = sample_mindmap_root();

    // Collapse branch b1 (which has 3 descendants: b1-1, b1-2, b1-2-1).
    assert_eq!(mindmap_toggle_collapse(&mut root, "b1"), Some(true));
    let collapsed = layout_mindmap(&root, [0.0, 0.0], MindmapLayout::Right, MindmapStyle::One);
    assert_eq!(collapsed.nodes.len(), 7);
    assert!(collapsed.nodes.iter().all(|n| !n.id.starts_with("b1-")));
    let b1_box = collapsed.nodes.iter().find(|n| n.id == "b1").unwrap();
    assert!(b1_box.collapsed);
    assert!(b1_box.has_children);

    // Add child uncollapses parent and inserts child.
    let added_child = mindmap_add_child(&mut root, "b1", "New Subtopic").unwrap();
    assert!(!mindmap_find_node(&root, "b1").unwrap().collapsed);
    assert_eq!(
        mindmap_find_node(&root, &added_child).unwrap().text,
        "New Subtopic"
    );

    // Update text.
    assert!(mindmap_update_text(&mut root, &added_child, "Renamed Subtopic"));
    assert_eq!(
        mindmap_find_node(&root, &added_child).unwrap().text,
        "Renamed Subtopic"
    );

    // Add sibling (rejected for root, succeeds for b3).
    assert_eq!(mindmap_add_sibling(&mut root, "root", "Nope"), None);
    let sib_id = mindmap_add_sibling(&mut root, "b3", "Sibling Topic").unwrap();
    let b3_idx = root.children.iter().position(|c| c.id == "b3").unwrap();
    assert_eq!(root.children[b3_idx + 1].id, sib_id);

    // Reparent b1-2 (along with its child b1-2-1) under b3 at index 0.
    assert!(mindmap_reparent_node(&mut root, "b1-2", "b3", Some(0)));
    let b3 = mindmap_find_node(&root, "b3").unwrap();
    assert_eq!(b3.children[0].id, "b1-2");
    assert_eq!(b3.children[0].children[0].id, "b1-2-1");

    // Cycle & invalid reparent guards must reject without corrupting tree.
    assert!(!mindmap_reparent_node(&mut root, "root", "b3", None));
    assert!(!mindmap_reparent_node(&mut root, "b3", "b3", None));
    assert!(!mindmap_reparent_node(&mut root, "b3", "b1-2-1", None));
    assert!(!mindmap_reparent_node(&mut root, "missing", "b3", None));
    assert!(!mindmap_reparent_node(&mut root, "b3", "missing", None));
    assert!(mindmap_find_node(&root, "b1-2-1").is_some());

    // Delete subtree (rejected for root, succeeds for non-root).
    assert!(!mindmap_delete_node(&mut root, "root"));
    assert!(mindmap_delete_node(&mut root, "b3"));
    assert!(mindmap_find_node(&root, "b3").is_none());
    assert!(mindmap_find_node(&root, "b1-2-1").is_none());
}

// =============================================================================
// 5. Frames, Presentation Slides & Groups
// =============================================================================

#[test]
fn frames_capture_slide_order_and_group_bounds() {
    let frame1 = make_el(
        "f1",
        XYWH::new(0.0, 0.0, 400.0, 300.0),
        0,
        ElementKind::Frame {
            title: "Intro".into(),
            background: None,
            preset: FramePreset::Presentation16x9,
            order: 2,
        },
    );
    let frame2 = make_el(
        "f2",
        XYWH::new(500.0, 200.0, 400.0, 300.0),
        0,
        ElementKind::Frame {
            title: "Second (lower y)".into(),
            background: None,
            preset: FramePreset::Custom,
            order: 1,
        },
    );
    let frame3 = make_el(
        "f3",
        XYWH::new(100.0, 50.0, 400.0, 300.0),
        0,
        ElementKind::Frame {
            title: "First (same order, smaller y)".into(),
            background: None,
            preset: FramePreset::A4Landscape,
            order: 1,
        },
    );
    let frame4 = make_el(
        "f4",
        XYWH::new(600.0, 50.0, 400.0, 300.0),
        0,
        ElementKind::Frame {
            title: "Tie y, larger x".into(),
            background: None,
            preset: FramePreset::Square,
            order: 1,
        },
    );

    let inside = make_shape("in", XYWH::new(150.0, 100.0, 80.0, 60.0), 1, ShapeType::Rect, ShapeStyle::General);
    let outside = make_shape("out", XYWH::new(450.0, 100.0, 80.0, 60.0), 1, ShapeType::Rect, ShapeStyle::General);
    let nested_group = make_el(
        "grp",
        XYWH::default(),
        2,
        ElementKind::Group {
            title: "Pair".into(),
            child_ids: vec!["in".into(), "out".into()],
        },
    );

    let all = vec![
        frame1.clone(),
        frame2,
        frame3,
        frame4,
        inside,
        outside,
        nested_group,
    ];

    // Frame capture includes only non-frame elements whose center lies inside f1.
    let captured = frame_captured_elements(&frame1, &all);
    assert!(captured.contains(&"in".to_string()));
    assert!(captured.contains(&"grp".to_string())); // center of [150..530] is 340, inside [0..400]
    assert!(!captured.contains(&"out".to_string()));
    assert!(!captured.contains(&"f3".to_string()));

    // Slide ordering: order ascending -> y ascending -> x ascending.
    let ordered: Vec<&str> = ordered_presentation_frames(&all)
        .into_iter()
        .map(|f| f.id.as_str())
        .collect();
    assert_eq!(ordered, vec!["f3", "f4", "f2", "f1"]);

    // Group bounds union.
    let gb = group_bounds(&["in".into(), "out".into()], &all).unwrap();
    assert_eq!(gb, XYWH::new(150.0, 100.0, 380.0, 60.0));
    assert_eq!(group_bounds(&["missing".into()], &all), None);

    // Preset sizes.
    assert_eq!(frame_preset_size(FramePreset::Presentation16x9), Some((1280.0, 720.0)));
    assert_eq!(frame_preset_size(FramePreset::Custom), None);
}

// =============================================================================
// 6. Looseleaf-Styled SVG Whiteboard Exporter
// =============================================================================

#[test]
fn export_canvas_svg_all_elements_light_and_dark_valid_xml() {
    let mut elements = vec![
        make_el(
            "frame-1",
            XYWH::new(0.0, 0.0, 960.0, 560.0),
            0,
            ElementKind::Frame {
                title: "Architecture Overview".into(),
                background: None,
                preset: FramePreset::Presentation16x9,
                order: 0,
            },
        ),
        make_shape(
            "shape-scrib",
            XYWH::new(40.0, 60.0, 160.0, 90.0),
            2,
            ShapeType::RoundedRect,
            ShapeStyle::Scribbled,
        ),
        make_shape(
            "shape-gen",
            XYWH::new(280.0, 60.0, 130.0, 90.0),
            2,
            ShapeType::Diamond,
            ShapeStyle::General,
        ),
        make_el(
            "sticky-1",
            XYWH::new(40.0, 200.0, 180.0, 160.0),
            3,
            ElementKind::StickyNote {
                text: "Drafting desk note with tape & shadow".into(),
                color: StickyColor::Yellow,
                tilted: true,
            },
        ),
        make_el(
            "note-1",
            XYWH::new(260.0, 200.0, 200.0, 140.0),
            3,
            ElementKind::NoteCard {
                block_id: "blk-101".into(),
                stock: PaperStock::Ledger,
                show_in_page: true,
                collapsed: false,
            },
        ),
        make_el(
            "text-1",
            XYWH::new(40.0, 400.0, 260.0, 60.0),
            4,
            ElementKind::EdgelessText {
                spans: vec![
                    RichTextSpan {
                        text: "Looseleaf ".into(),
                        marks: TextMarks {
                            bold: true,
                            ..TextMarks::default()
                        },
                    },
                    RichTextSpan {
                        text: "AFFiNE".into(),
                        marks: TextMarks {
                            italic: true,
                            color: Some("#df6b3c".into()),
                            ..TextMarks::default()
                        },
                    },
                ],
                font_size: 20.0,
                font_family: FontFamily::Hand,
                color: "#2a2420".into(),
                align: TextAlign::Left,
            },
        ),
        make_el(
            "conn-1",
            XYWH::default(),
            5,
            ElementKind::Connector {
                mode: ConnectorMode::Orthogonal,
                source: ConnectorEndpoint::Element {
                    element_id: "shape-scrib".into(),
                    anchor: [0.5, 0.5],
                },
                target: ConnectorEndpoint::Element {
                    element_id: "shape-gen".into(),
                    anchor: [0.5, 0.5],
                },
                front_style: PointStyle::Circle,
                rear_style: PointStyle::Arrow,
                stroke: "#2c4f9e".into(),
                stroke_width: 2.0,
                dashed: false,
                label: Some("flows to".into()),
                waypoints: vec![],
            },
        ),
        make_el(
            "brush-1",
            XYWH::default(),
            6,
            ElementKind::Brush {
                points: vec![[50.0, 480.0, 0.5], [120.0, 495.0, 0.9], [200.0, 475.0, 0.6]],
                color: "#2a2420".into(),
                stroke_width: 3.0,
                pen_kind: PenKind::Felt,
            },
        ),
        make_el(
            "hi-1",
            XYWH::default(),
            6,
            ElementKind::Highlighter {
                points: vec![[40.0, 412.0, 0.8], [210.0, 412.0, 0.8]],
                color: "#f8dc4c".into(),
                stroke_width: 14.0,
            },
        ),
        make_el(
            "mm-1",
            XYWH::new(500.0, 180.0, 150.0, 48.0),
            4,
            ElementKind::Mindmap {
                layout: MindmapLayout::Right,
                style: MindmapStyle::One,
                root: Box::new(sample_mindmap_root()),
            },
        ),
        make_el(
            "grp-1",
            XYWH::default(),
            1,
            ElementKind::Group {
                title: "Shapes".into(),
                child_ids: vec!["shape-scrib".into(), "shape-gen".into()],
            },
        ),
        make_el(
            "media-1",
            XYWH::new(500.0, 420.0, 180.0, 110.0),
            3,
            ElementKind::MediaEmbed {
                block_id: "img-42".into(),
            },
        ),
    ];

    // Add text inside shape-scrib.
    if let ElementKind::Shape { ref mut text, .. } = elements[1].kind {
        *text = "Scribbled Box".into();
    }

    let light_svg = export_canvas_svg(&elements, "dotGrid", false);
    assert_valid_xml_svg(&light_svg);
    assert!(light_svg.contains("ll-bg-dotgrid"));
    assert!(light_svg.contains("ll-umber-shadow"));
    assert!(light_svg.contains("#f7e38a"), "Light sticky yellow token");
    assert!(light_svg.contains("Scribbled Box"));
    assert!(light_svg.contains("flows to"));
    assert!(light_svg.contains("Looseleaf Architecture"));

    let dark_svg = export_canvas_svg(&elements, "graph", true);
    assert_valid_xml_svg(&dark_svg);
    assert!(dark_svg.contains("ll-bg-graph"));
    assert!(dark_svg.contains("#4d4420"), "Dark chalkboard sticky yellow token");
    assert_ne!(light_svg, dark_svg);

    // Paper, Desk, Blank backgrounds and empty canvas all produce valid SVG.
    for bg in ["paper", "blank", "desk", "dot-grid", "graph"] {
        let s = export_canvas_svg(&[], bg, false);
        assert_valid_xml_svg(&s);
    }

    // Frame-scoped SVG export.
    let frame_svg = export_frame_svg("frame-1", &elements, "paper", false).unwrap();
    assert_valid_xml_svg(&frame_svg);
    assert_eq!(export_frame_svg("nonexistent", &elements, "paper", false), None);
}

#[test]
fn export_canvas_svg_escapes_xml_and_scribbled_paths_are_deterministic() {
    let payload = "<script>alert(\"xss\" & 'quote')</script>";
    let mut sticky = make_el(
        "s-xss",
        XYWH::new(20.0, 20.0, 200.0, 140.0),
        1,
        ElementKind::StickyNote {
            text: payload.into(),
            color: StickyColor::Pink,
            tilted: true,
        },
    );
    sticky.id = "id<\"&'>".into();

    let svg = export_canvas_svg(&[sticky], "desk", false);
    assert_valid_xml_svg(&svg);
    assert!(!svg.contains("<script>"));
    assert!(svg.contains("&lt;script&gt;"));
    assert!(svg.contains("&amp;"));
    assert!(svg.contains("&quot;"));
    assert!(svg.contains("&apos;"));

    // Determinism of scribbled felt-tip path generator.
    let r = XYWH::new(10.0, 20.0, 140.0, 80.0);
    for st in [
        ShapeType::Rect,
        ShapeType::RoundedRect,
        ShapeType::Ellipse,
        ShapeType::Diamond,
        ShapeType::Triangle,
    ] {
        let p1 = scribbled_shape_path(st, r, 12.0, "seed-alpha");
        let p2 = scribbled_shape_path(st, r, 12.0, "seed-alpha");
        let p3 = scribbled_shape_path(st, r, 12.0, "seed-beta");
        assert_eq!(p1, p2, "Scribbled path must be deterministic for {st:?}");
        assert_ne!(p1, p3, "Different seeds should produce distinct hand-drawn paths for {st:?}");
        assert!(p1.starts_with("M ") && p1.contains(" Q ") && p1.ends_with(" Z"));
    }
}

#[test]
fn serde_roundtrip_canvas_output_types() {
    let snap = compute_snap_and_guides(
        XYWH::new(102.0, 50.0, 80.0, 40.0),
        &[XYWH::new(100.0, 200.0, 80.0, 40.0)],
        None,
        5.0,
    );
    let snap_json = serde_json::to_string(&snap).unwrap();
    let snap_back: SnapResult = serde_json::from_str(&snap_json).unwrap();
    assert_eq!(snap, snap_back);

    let mm = layout_mindmap(
        &sample_mindmap_root(),
        [0.0, 0.0],
        MindmapLayout::Balanced,
        MindmapStyle::Four,
    );
    let mm_json = serde_json::to_string(&mm).unwrap();
    let mm_back: MindmapLayoutResult = serde_json::from_str(&mm_json).unwrap();
    assert_eq!(mm, mm_back);
}

// =============================================================================
// 7. Additional Edge Cases & Regression Tests
// =============================================================================

#[test]
fn route_connector_orthogonal_wrap_around_avoids_source_and_target() {
    // Source sits to the RIGHT of target, yet explicitly exits East -> enters West.
    let src = make_shape("src", XYWH::new(300.0, 100.0, 100.0, 80.0), 1, ShapeType::Rect, ShapeStyle::General);
    let dst = make_shape("dst", XYWH::new(0.0, 100.0, 100.0, 80.0), 1, ShapeType::Rect, ShapeStyle::General);
    let conn = make_el(
        "wrap",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Orthogonal,
            source: ConnectorEndpoint::Element { element_id: "src".into(), anchor: [1.0, 0.5] },
            target: ConnectorEndpoint::Element { element_id: "dst".into(), anchor: [0.0, 0.5] },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: false,
            label: None,
            waypoints: vec![],
        },
    );
    let scene = vec![src.clone(), dst.clone(), conn.clone()];
    let routed = route_connector(&conn, &scene);

    assert_eq!(routed.start_face, AnchorFace::East);
    assert_eq!(routed.end_face, AnchorFace::West);
    assert!(routed.waypoints.len() >= 6, "Wrap-around route needs clean detour bends");

    for seg in routed.waypoints.windows(2) {
        let is_h = (seg[0][1] - seg[1][1]).abs() < 1e-4;
        let is_v = (seg[0][0] - seg[1][0]).abs() < 1e-4;
        assert!(is_h || is_v, "Non-orthogonal wrap segment: {seg:?}");
    }
    // Check interior segments never slice through source or target interiors.
    let src_inner = XYWH::new(305.0, 105.0, 90.0, 70.0);
    let dst_inner = XYWH::new(5.0, 105.0, 90.0, 70.0);
    for seg in routed.waypoints.windows(2) {
        let mid = [(seg[0][0] + seg[1][0]) * 0.5, (seg[0][1] + seg[1][1]) * 0.5];
        assert!(!src_inner.contains_point(mid[0], mid[1]), "Segment pierced source: {seg:?}");
        assert!(!dst_inner.contains_point(mid[0], mid[1]), "Segment pierced target: {seg:?}");
    }
}

#[test]
fn route_connector_respects_rotated_element_ports() {
    // 100x40 box rotated 90° clockwise: local East [1.0, 0.5] rotates to world South!
    let mut rotated = make_shape("rot", XYWH::new(0.0, 0.0, 100.0, 40.0), 1, ShapeType::Rect, ShapeStyle::General);
    rotated.rotate = 90.0;
    let conn = make_el(
        "c-rot",
        XYWH::default(),
        2,
        ElementKind::Connector {
            mode: ConnectorMode::Straight,
            source: ConnectorEndpoint::Element { element_id: "rot".into(), anchor: [1.0, 0.5] },
            target: ConnectorEndpoint::Point { x: 50.0, y: 200.0 },
            front_style: PointStyle::None,
            rear_style: PointStyle::Arrow,
            stroke: "#2a2420".into(),
            stroke_width: 2.0,
            dashed: false,
            label: None,
            waypoints: vec![],
        },
    );
    let routed = route_connector(&conn, &[rotated, conn.clone()]);
    assert_eq!(routed.start_face, AnchorFace::South);
    assert!((routed.start[0] - 50.0).abs() < 1e-6);
    assert!((routed.start[1] - 70.0).abs() < 1e-6);
}

#[test]
fn group_bounds_cyclic_reference_is_safe_and_nested_resolves() {
    let leaf = make_shape("leaf", XYWH::new(10.0, 20.0, 50.0, 40.0), 1, ShapeType::Rect, ShapeStyle::General);
    let grp_a = make_el(
        "ga",
        XYWH::default(),
        2,
        ElementKind::Group {
            title: "A".into(),
            child_ids: vec!["gb".into(), "leaf".into()],
        },
    );
    let grp_b = make_el(
        "gb",
        XYWH::default(),
        2,
        ElementKind::Group {
            title: "B".into(),
            child_ids: vec!["ga".into()],
        },
    );
    let all = vec![leaf, grp_a, grp_b];
    let bounds = group_bounds(&["ga".into()], &all).unwrap();
    assert_eq!(bounds, XYWH::new(10.0, 20.0, 50.0, 40.0));
}

#[test]
fn snap_center_to_center_and_right_to_left_guides() {
    let peer = XYWH::new(200.0, 100.0, 100.0, 100.0); // center (250, 150)
    // Moving 60x60 box with center at (253, 147) -> snaps center to (250, 150) -> x=220, y=120.
    let res = compute_snap_and_guides(
        XYWH::new(223.0, 117.0, 60.0, 60.0),
        &[peer],
        None,
        5.0,
    );
    assert!(res.snapped_x && res.snapped_y);
    assert!((res.x - 220.0).abs() < 1e-6);
    assert!((res.y - 120.0).abs() < 1e-6);
    assert!(res.guides.iter().any(|g| g.orientation == GuideOrientation::Vertical && (g.position - 250.0).abs() < 1e-6));
    assert!(res.guides.iter().any(|g| g.orientation == GuideOrientation::Horizontal && (g.position - 150.0).abs() < 1e-6));
}

#[test]
fn mindmap_collapsed_root_and_node_hit_test() {
    let mut root = sample_mindmap_root();
    assert_eq!(mindmap_toggle_collapse(&mut root, "root"), Some(true));
    let collapsed = layout_mindmap(&root, [10.0, 20.0], MindmapLayout::Balanced, MindmapStyle::Four);
    assert_eq!(collapsed.nodes.len(), 1);
    assert!(collapsed.branches.is_empty());
    assert!(collapsed.nodes[0].collapsed);
    assert!(collapsed.nodes[0].has_children);

    // Uncollapse and hit-test specific nested node ID.
    assert_eq!(mindmap_toggle_collapse(&mut root, "root"), Some(false));
    let expanded = layout_mindmap(&root, [10.0, 20.0], MindmapLayout::Right, MindmapStyle::One);
    let target = expanded.nodes.iter().find(|n| n.id == "b1-2-1").unwrap();
    let [cx, cy] = target.xywh.center();
    assert_eq!(
        hit_test_mindmap_node(&root, [10.0, 20.0], MindmapLayout::Right, MindmapStyle::One, cx, cy, 1.0)
            .as_deref(),
        Some("b1-2-1")
    );
}

#[test]
fn rotated_frame_captures_only_rotated_interior() {
    // 200x40 frame at (0, 0), center (100, 20), rotated 90° -> covers x in [80..120], y in [-80..120].
    let mut frame = make_el(
        "rot-frame",
        XYWH::new(0.0, 0.0, 200.0, 40.0),
        0,
        ElementKind::Frame {
            title: "Rotated".into(),
            background: None,
            preset: FramePreset::Custom,
            order: 0,
        },
    );
    frame.rotate = 90.0;
    let in_rot = make_shape("in-rot", XYWH::new(90.0, 80.0, 20.0, 20.0), 1, ShapeType::Rect, ShapeStyle::General);
    let out_rot = make_shape("out-rot", XYWH::new(160.0, 10.0, 20.0, 20.0), 1, ShapeType::Rect, ShapeStyle::General);
    let all = vec![frame.clone(), in_rot, out_rot];

    assert_eq!(frame_captured_elements(&frame, &all), vec!["in-rot".to_string()]);
}

#[test]
fn export_svg_covers_collapsed_mindmap_badge_all_sticky_colors_and_markers() {
    let mut mm_root = sample_mindmap_root();
    mindmap_toggle_collapse(&mut mm_root, "b1");

    let elements = vec![
        make_el("sy", XYWH::new(0.0, 0.0, 140.0, 120.0), 1, ElementKind::StickyNote { text: "Y".into(), color: StickyColor::Yellow, tilted: false }),
        make_el("sg", XYWH::new(160.0, 0.0, 140.0, 120.0), 1, ElementKind::StickyNote { text: "G".into(), color: StickyColor::Green, tilted: true }),
        make_el("so", XYWH::new(320.0, 0.0, 140.0, 120.0), 1, ElementKind::StickyNote { text: "O".into(), color: StickyColor::Orange, tilted: true }),
        make_el("sp", XYWH::new(480.0, 0.0, 140.0, 120.0), 1, ElementKind::StickyNote { text: "P".into(), color: StickyColor::Pink, tilted: true }),
        make_el("sb", XYWH::new(640.0, 0.0, 140.0, 120.0), 1, ElementKind::StickyNote { text: "B".into(), color: StickyColor::Blue, tilted: true }),
        make_el("nc-col", XYWH::new(0.0, 160.0, 180.0, 140.0), 1, ElementKind::NoteCard { block_id: "b-col".into(), stock: PaperStock::Kraft, show_in_page: false, collapsed: true }),
        make_el(
            "conn-markers",
            XYWH::default(),
            2,
            ElementKind::Connector {
                mode: ConnectorMode::Curve,
                source: ConnectorEndpoint::Element { element_id: "sy".into(), anchor: [0.5, 1.0] },
                target: ConnectorEndpoint::Element { element_id: "nc-col".into(), anchor: [0.5, 0.0] },
                front_style: PointStyle::Diamond,
                rear_style: PointStyle::Triangle,
                stroke: "#df6b3c".into(),
                stroke_width: 2.5,
                dashed: true,
                label: Some("A & B".into()),
                waypoints: vec![],
            },
        ),
        make_el(
            "mm-col",
            XYWH::new(260.0, 220.0, 140.0, 48.0),
            2,
            ElementKind::Mindmap {
                layout: MindmapLayout::Balanced,
                style: MindmapStyle::Two,
                root: Box::new(mm_root),
            },
        ),
    ];

    let svg = export_canvas_svg(&elements, "dotGrid", false);
    assert_valid_xml_svg(&svg);
    assert!(svg.contains("#f7e38a"));
    assert!(svg.contains("#cfe6a8"));
    assert!(svg.contains("#f7c08e"));
    assert!(svg.contains("#f6b8b0"));
    assert!(svg.contains("#bcd8f0"));
    assert!(svg.contains("A &amp; B"));
    assert!(svg.contains(">+</text>"), "Collapsed mindmap node should render '+' badge");
    assert!(svg.contains("Note (collapsed): b-col"));
}

#[test]
fn svg_rotation_pivots_and_rotated_frame_viewport_match_geometry() {
    // 1. Rotated Mindmap pivots around laid.bounds.center(), matching geometry.rs.
    let root = sample_mindmap_root();
    let laid = layout_mindmap(&root, [100.0, 200.0], MindmapLayout::Right, MindmapStyle::One);
    let [mm_cx, mm_cy] = laid.bounds.center();
    let mut mm = make_el(
        "rot-mm",
        XYWH::new(100.0, 200.0, 120.0, 40.0),
        1,
        ElementKind::Mindmap {
            layout: MindmapLayout::Right,
            style: MindmapStyle::One,
            root: Box::new(root),
        },
    );
    mm.rotate = 30.0;
    let mm_svg = export_canvas_svg(std::slice::from_ref(&mm), "dotGrid", false);
    assert_valid_xml_svg(&mm_svg);
    let expected_mm_tf = format!("transform=\"rotate(30.00 {:.2} {:.2})\"", mm_cx, mm_cy);
    assert!(
        mm_svg.contains(&expected_mm_tf),
        "Expected mindmap rotation pivot {expected_mm_tf}, got SVG: {mm_svg}"
    );

    // 2. Rotated Brush and Highlighter with zero xywh pivot around polyline bounds center.
    let mut brush = make_el(
        "rot-brush",
        XYWH::default(),
        2,
        ElementKind::Brush {
            points: vec![[100.0, 50.0, 0.5], [200.0, 150.0, 0.8]],
            color: "#2a2420".into(),
            stroke_width: 4.0,
            pen_kind: PenKind::Felt,
        },
    );
    brush.rotate = 45.0;
    let mut hi = make_el(
        "rot-hi",
        XYWH::default(),
        2,
        ElementKind::Highlighter {
            points: vec![[300.0, 200.0, 0.7], [400.0, 240.0, 0.7]],
            color: "#f8dc4c".into(),
            stroke_width: 12.0,
        },
    );
    hi.rotate = -20.0;
    let strokes_svg = export_canvas_svg(&[brush, hi], "paper", false);
    assert_valid_xml_svg(&strokes_svg);
    assert!(
        strokes_svg.contains("transform=\"rotate(45.00 150.00 100.00)\""),
        "Expected brush pivot at polyline center (150, 100)"
    );
    assert!(
        strokes_svg.contains("transform=\"rotate(-20.00 350.00 220.00)\""),
        "Expected highlighter pivot at polyline center (350, 220)"
    );

    // 3. export_frame_svg crops around rotated_rect_bounds for rotated frames.
    // 200x40 frame at (0, 0), center (100, 20), rotated 90° -> AABB [80..120] x [-80..120].
    let mut frame = make_el(
        "rot-frame-svg",
        XYWH::new(0.0, 0.0, 200.0, 40.0),
        0,
        ElementKind::Frame {
            title: "Rotated Slide".into(),
            background: None,
            preset: FramePreset::Custom,
            order: 0,
        },
    );
    frame.rotate = 90.0;
    let inside = make_shape(
        "inside-rot",
        XYWH::new(90.0, 80.0, 20.0, 20.0),
        1,
        ShapeType::Rect,
        ShapeStyle::General,
    );
    let all = vec![frame, inside];
    let frame_svg = export_frame_svg("rot-frame-svg", &all, "paper", false).unwrap();
    assert_valid_xml_svg(&frame_svg);

    // Extract viewBox="vx vy vw vh" and verify it fully encloses rotated AABB [80..120] x [-80..120].
    let vb_prefix = "viewBox=\"";
    let start = frame_svg.find(vb_prefix).unwrap() + vb_prefix.len();
    let end = frame_svg[start..].find('"').unwrap() + start;
    let nums: Vec<f64> = frame_svg[start..end]
        .split_whitespace()
        .map(|s| s.parse::<f64>().unwrap())
        .collect();
    assert_eq!(nums.len(), 4);
    let [vx, vy, vw, vh] = [nums[0], nums[1], nums[2], nums[3]];
    assert!(vx <= 80.0, "viewBox x={vx} must enclose rotated frame left=80");
    assert!(vx + vw >= 120.0, "viewBox right={} must enclose rotated frame right=120", vx + vw);
    assert!(vy <= -80.0, "viewBox y={vy} must enclose rotated frame top=-80");
    assert!(vy + vh >= 120.0, "viewBox bottom={} must enclose rotated frame bottom=120", vy + vh);
}
