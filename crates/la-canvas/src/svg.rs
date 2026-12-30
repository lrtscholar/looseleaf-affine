//! Looseleaf-styled standalone SVG whiteboard exporter with authentic stationery palettes,
//! background patterns, deterministic felt-tip scribbled paths, sticky notes with umber drop
//! shadows and tape strips, connectors with arrowheads/labels, brush/highlighter strokes,
//! and mindmaps.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::fmt::Write as _;

use la_model::{
    EdgelessElement, ElementKind, FontFamily, PaperStock, PenKind, PointStyle, RichTextSpan,
    ShapeStyle, ShapeType, StickyColor, TextAlign, XYWH,
};

use crate::connector::route_connector;
use crate::frames::{frame_captured_elements, group_bounds};
use crate::geometry::{combined_bounds, normalize_xywh, rotated_rect_bounds};
use crate::mindmap::layout_mindmap;

const VIEWPORT_PADDING: f64 = 48.0;

#[derive(Debug, Clone, Copy)]
struct Palette {
    desk: &'static str,
    desk_deep: &'static str,
    paper: &'static str,
    paper_shade: &'static str,
    card: &'static str,
    slip: &'static str,
    graph: &'static str,
    pad: &'static str,
    kraft: &'static str,
    check: &'static str,
    photo: &'static str,
    ink: &'static str,
    ink_soft: &'static str,
    pencil: &'static str,
    pencil_mark: &'static str,
    rule_blue: &'static str,
    rule_red: &'static str,
    marker: &'static str,
    shadow_color: &'static str,
    shadow_opacity: f64,
    tape_fill: &'static str,
    tape_opacity: f64,
    tape_edge: &'static str,
    tape_edge_opacity: f64,
    sticky_yellow: &'static str,
    sticky_green: &'static str,
    sticky_orange: &'static str,
    sticky_pink: &'static str,
    sticky_blue: &'static str,
}

impl Palette {
    const fn for_mode(dark_mode: bool) -> Self {
        if dark_mode {
            Self {
                desk: "#1b2022",
                desk_deep: "#131719",
                paper: "#24282b",
                paper_shade: "#2e3338",
                card: "#282c30",
                slip: "#2a2f33",
                graph: "#23292b",
                pad: "#232629",
                kraft: "#3a332a",
                check: "#242f2a",
                photo: "#32373c",
                ink: "#ece6d9",
                ink_soft: "#c9c3b6",
                pencil: "#a39e94",
                pencil_mark: "#74797f",
                rule_blue: "#4c6b8a",
                rule_red: "#8c4a42",
                marker: "#e87a4e",
                shadow_color: "#080a0c",
                shadow_opacity: 0.48,
                tape_fill: "#e0dcd0",
                tape_opacity: 0.24,
                tape_edge: "#b4afa4",
                tape_edge_opacity: 0.34,
                sticky_yellow: "#4d4420",
                sticky_green: "#283f2e",
                sticky_orange: "#4f3322",
                sticky_pink: "#4f2c33",
                sticky_blue: "#243a4d",
            }
        } else {
            Self {
                desk: "#a8c8bb",
                desk_deep: "#93b4a7",
                paper: "#f8f5ee",
                paper_shade: "#ece6da",
                card: "#fbf6e9",
                slip: "#fbf8f1",
                graph: "#f4f7ef",
                pad: "#f8f2de",
                kraft: "#dcc8a3",
                check: "#dfe9d8",
                photo: "#fffdf6",
                ink: "#2a2420",
                ink_soft: "#4a423b",
                pencil: "#6b6660",
                pencil_mark: "#8e887f",
                rule_blue: "#8fb0d4",
                rule_red: "#d9776a",
                marker: "#df6b3c",
                shadow_color: "#3a2c1e",
                shadow_opacity: 0.22,
                tape_fill: "#f6f4ec",
                tape_opacity: 0.65,
                tape_edge: "#8c8778",
                tape_edge_opacity: 0.42,
                sticky_yellow: "#f7e38a",
                sticky_green: "#cfe6a8",
                sticky_orange: "#f7c08e",
                sticky_pink: "#f6b8b0",
                sticky_blue: "#bcd8f0",
            }
        }
    }

    const fn sticky_fill(self, color: StickyColor) -> &'static str {
        match color {
            StickyColor::Yellow => self.sticky_yellow,
            StickyColor::Green => self.sticky_green,
            StickyColor::Orange => self.sticky_orange,
            StickyColor::Pink => self.sticky_pink,
            StickyColor::Blue => self.sticky_blue,
        }
    }

    const fn paper_stock_fill(self, stock: PaperStock) -> &'static str {
        match stock {
            PaperStock::Paper | PaperStock::DotGrid | PaperStock::Ledger => self.paper,
            PaperStock::Card | PaperStock::IndexCard | PaperStock::Parchment => self.card,
            PaperStock::Slip | PaperStock::Napkin | PaperStock::Receipt => self.slip,
            PaperStock::Graph => self.graph,
            PaperStock::Check => self.check,
            PaperStock::Pad => self.pad,
            PaperStock::Kraft => self.kraft,
            PaperStock::Photo => self.photo,
            PaperStock::StickyYellow => self.sticky_yellow,
            PaperStock::StickyGreen => self.sticky_green,
            PaperStock::StickyOrange => self.sticky_orange,
            PaperStock::StickyPink => self.sticky_pink,
            PaperStock::StickyBlue => self.sticky_blue,
        }
    }
}

/// Deterministic FNV-1a 64-bit hash used to seed Looseleaf hand-drawn wobble paths.
fn fnv1a_64(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Deterministic SplitMix64 PRNG for seeded felt-tip wobble and organic sticky tilt.
struct SeededRng {
    state: u64,
}

impl SeededRng {
    fn from_seed(seed: &str) -> Self {
        Self {
            state: fnv1a_64(seed) | 1,
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Returns a deterministic float in `[-1.0, 1.0]`.
    fn next_signed(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        let unit = (bits as f64) * (1.0 / ((1_u64 << 53) as f64));
        unit * 2.0 - 1.0
    }
}

/// Escape text or attribute values for safe embedding inside XML/SVG.
#[must_use]
pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

fn safe_num(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn font_stack(family: FontFamily) -> &'static str {
    match family {
        FontFamily::Hand => "'Kevin Sans Hand', 'Kevin Sans', sans-serif",
        FontFamily::Script => "'Kevin Sans Script', 'Kevin Sans', cursive",
        FontFamily::Type => "'Kevin Sans Type', 'Kevin Sans', monospace",
        FontFamily::Mono => "'IBM Plex Mono', ui-monospace, monospace",
        FontFamily::Sans => "system-ui, -apple-system, 'Segoe UI', sans-serif",
        FontFamily::Serif => "Georgia, 'Iowan Old Style', serif",
    }
}

fn append_wobbly_segment(
    path: &mut String,
    a: [f64; 2],
    b: [f64; 2],
    wobble: f64,
    rng: &mut SeededRng,
) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dist = dx.hypot(dy);
    if dist < 1e-4 {
        return;
    }
    let nx = -dy / dist;
    let ny = dx / dist;
    let steps = ((dist / 36.0).ceil() as usize).clamp(2, 12);

    let mut prev = a;
    for step in 1..=steps {
        let t = step as f64 / steps as f64;
        let end_jitter = if step == steps { 0.35 } else { 1.0 };
        let offset = rng.next_signed() * wobble * end_jitter;
        let target = [
            a[0] + dx * t + nx * offset,
            a[1] + dy * t + ny * offset,
        ];
        let ctrl_offset = rng.next_signed() * wobble * 0.9;
        let cx = (prev[0] + target[0]) * 0.5 + nx * ctrl_offset;
        let cy = (prev[1] + target[1]) * 0.5 + ny * ctrl_offset;
        let _ = write!(
            path,
            " Q {:.2} {:.2}, {:.2} {:.2}",
            safe_num(cx),
            safe_num(cy),
            safe_num(target[0]),
            safe_num(target[1])
        );
        prev = target;
    }
}

fn scribbled_polygon_path(vertices: &[[f64; 2]], wobble: f64, rng: &mut SeededRng) -> String {
    if vertices.len() < 2 {
        return String::new();
    }
    let start = [
        vertices[0][0] + rng.next_signed() * wobble * 0.4,
        vertices[0][1] + rng.next_signed() * wobble * 0.4,
    ];
    let mut path = format!("M {:.2} {:.2}", safe_num(start[0]), safe_num(start[1]));
    for i in 0..vertices.len() {
        let a = if i == 0 { start } else { vertices[i] };
        let b = if i + 1 == vertices.len() {
            start
        } else {
            vertices[i + 1]
        };
        append_wobbly_segment(&mut path, a, b, wobble, rng);
    }
    path.push_str(" Z");
    path
}

fn rounded_rect_vertices(rect: XYWH, radius: f64) -> Vec<[f64; 2]> {
    let r = radius.clamp(0.0, rect.w.min(rect.h) * 0.5);
    if r <= 1.0 {
        return vec![
            [rect.x, rect.y],
            [rect.right(), rect.y],
            [rect.right(), rect.bottom()],
            [rect.x, rect.bottom()],
        ];
    }
    let corner_centers = [
        ([rect.right() - r, rect.y + r], -PI * 0.5, 0.0),
        ([rect.right() - r, rect.bottom() - r], 0.0, PI * 0.5),
        ([rect.x + r, rect.bottom() - r], PI * 0.5, PI),
        ([rect.x + r, rect.y + r], PI, PI * 1.5),
    ];
    let mut pts = Vec::with_capacity(20);
    for (center, start_a, end_a) in corner_centers {
        let arc_steps = 4;
        for i in 0..=arc_steps {
            let a = start_a + (end_a - start_a) * (i as f64 / arc_steps as f64);
            pts.push([center[0] + r * a.cos(), center[1] + r * a.sin()]);
        }
    }
    pts
}

/// Generate a deterministic, seeded hand-drawn Looseleaf felt-tip SVG path for any [`ShapeType`].
#[must_use]
pub fn scribbled_shape_path(shape_type: ShapeType, rect: XYWH, radius: f64, seed: &str) -> String {
    let r = normalize_xywh(rect);
    let mut rng = SeededRng::from_seed(seed);
    let wobble = (r.w.min(r.h) * 0.022).clamp(1.1, 2.6);

    match shape_type {
        ShapeType::Rect => {
            let verts = [
                [r.x, r.y],
                [r.right(), r.y],
                [r.right(), r.bottom()],
                [r.x, r.bottom()],
            ];
            scribbled_polygon_path(&verts, wobble, &mut rng)
        }
        ShapeType::RoundedRect => {
            let eff_r = if radius > 0.0 {
                radius
            } else {
                (r.w.min(r.h) * 0.14).min(16.0)
            };
            let verts = rounded_rect_vertices(r, eff_r);
            scribbled_polygon_path(&verts, wobble * 0.8, &mut rng)
        }
        ShapeType::Diamond => {
            let [cx, cy] = r.center();
            let verts = [
                [cx, r.y],
                [r.right(), cy],
                [cx, r.bottom()],
                [r.x, cy],
            ];
            scribbled_polygon_path(&verts, wobble, &mut rng)
        }
        ShapeType::Triangle => {
            let [cx, _] = r.center();
            let verts = [[cx, r.y], [r.right(), r.bottom()], [r.x, r.bottom()]];
            scribbled_polygon_path(&verts, wobble, &mut rng)
        }
        ShapeType::Ellipse => {
            let [cx, cy] = r.center();
            let rx = (r.w * 0.5).max(1.0);
            let ry = (r.h * 0.5).max(1.0);
            let samples = 20_usize;
            let mut pts = Vec::with_capacity(samples);
            for i in 0..samples {
                let theta = (i as f64 / samples as f64) * 2.0 * PI;
                let dr = 1.0 + (rng.next_signed() * wobble) / rx.min(ry).max(12.0);
                pts.push([cx + rx * dr * theta.cos(), cy + ry * dr * theta.sin()]);
            }
            let first_mid = [
                (pts[samples - 1][0] + pts[0][0]) * 0.5,
                (pts[samples - 1][1] + pts[0][1]) * 0.5,
            ];
            let mut path = format!(
                "M {:.2} {:.2}",
                safe_num(first_mid[0]),
                safe_num(first_mid[1])
            );
            for i in 0..samples {
                let ctrl = pts[i];
                let next = pts[(i + 1) % samples];
                let mid = [(ctrl[0] + next[0]) * 0.5, (ctrl[1] + next[1]) * 0.5];
                let _ = write!(
                    path,
                    " Q {:.2} {:.2}, {:.2} {:.2}",
                    safe_num(ctrl[0]),
                    safe_num(ctrl[1]),
                    safe_num(mid[0]),
                    safe_num(mid[1])
                );
            }
            path.push_str(" Z");
            path
        }
    }
}

fn smooth_stroke_path(points: &[[f64; 3]]) -> String {
    if points.is_empty() {
        return String::new();
    }
    if points.len() == 1 {
        return format!(
            "M {:.2} {:.2} L {:.2} {:.2}",
            safe_num(points[0][0]),
            safe_num(points[0][1]),
            safe_num(points[0][0] + 0.1),
            safe_num(points[0][1] + 0.1)
        );
    }
    if points.len() == 2 {
        return format!(
            "M {:.2} {:.2} L {:.2} {:.2}",
            safe_num(points[0][0]),
            safe_num(points[0][1]),
            safe_num(points[1][0]),
            safe_num(points[1][1])
        );
    }
    let mut path = format!(
        "M {:.2} {:.2}",
        safe_num(points[0][0]),
        safe_num(points[0][1])
    );
    for i in 1..points.len() - 1 {
        let mid_x = (points[i][0] + points[i + 1][0]) * 0.5;
        let mid_y = (points[i][1] + points[i + 1][1]) * 0.5;
        let _ = write!(
            path,
            " Q {:.2} {:.2}, {:.2} {:.2}",
            safe_num(points[i][0]),
            safe_num(points[i][1]),
            safe_num(mid_x),
            safe_num(mid_y)
        );
    }
    let last = points[points.len() - 1];
    let _ = write!(path, " L {:.2} {:.2}", safe_num(last[0]), safe_num(last[1]));
    path
}

fn wrap_lines(text: &str, max_chars_per_line: usize) -> Vec<String> {
    let limit = max_chars_per_line.max(6);
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            let word_len = word.chars().count();
            let curr_len = current.chars().count();
            if current.is_empty() {
                current.push_str(word);
            } else if curr_len + 1 + word_len <= limit {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn render_background_defs_and_rect(
    svg: &mut String,
    viewport: XYWH,
    background: &str,
    palette: Palette,
) {
    let bg_key = background.trim().to_ascii_lowercase();
    let _ = write!(
        svg,
        "<defs>\
<filter id=\"ll-umber-shadow\" x=\"-20%\" y=\"-20%\" width=\"150%\" height=\"150%\">\
<feDropShadow dx=\"2\" dy=\"4\" stdDeviation=\"3.5\" flood-color=\"{}\" flood-opacity=\"{:.2}\"/>\
</filter>\
<filter id=\"ll-card-shadow\" x=\"-15%\" y=\"-15%\" width=\"140%\" height=\"140%\">\
<feDropShadow dx=\"1.5\" dy=\"3\" stdDeviation=\"2.5\" flood-color=\"{}\" flood-opacity=\"{:.2}\"/>\
</filter>",
        palette.shadow_color,
        palette.shadow_opacity,
        palette.shadow_color,
        palette.shadow_opacity * 0.85,
    );

    let (base_fill, pattern_id) = match bg_key.as_str() {
        "graph" | "grid" => {
            let _ = write!(
                svg,
                "<pattern id=\"ll-bg-graph\" width=\"24\" height=\"24\" patternUnits=\"userSpaceOnUse\">\
<path d=\"M 24 0 L 0 0 0 24\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.8\" stroke-opacity=\"0.34\"/>\
</pattern>\
<pattern id=\"ll-bg-graph-major\" width=\"120\" height=\"120\" patternUnits=\"userSpaceOnUse\">\
<rect width=\"120\" height=\"120\" fill=\"url(#ll-bg-graph)\"/>\
<path d=\"M 120 0 L 0 0 0 120\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\" stroke-opacity=\"0.46\"/>\
</pattern>",
                palette.rule_blue, palette.rule_blue
            );
            (palette.graph, Some("ll-bg-graph-major"))
        }
        "paper" | "blank" | "ruled" => {
            let _ = write!(
                svg,
                "<pattern id=\"ll-bg-paper\" width=\"28\" height=\"28\" patternUnits=\"userSpaceOnUse\">\
<line x1=\"0\" y1=\"28\" x2=\"28\" y2=\"28\" stroke=\"{}\" stroke-width=\"0.75\" stroke-opacity=\"0.18\"/>\
</pattern>",
                palette.rule_blue
            );
            (
                palette.paper,
                if bg_key == "blank" {
                    None
                } else {
                    Some("ll-bg-paper")
                },
            )
        }
        "desk" => {
            let _ = write!(
                svg,
                "<pattern id=\"ll-bg-desk\" width=\"32\" height=\"32\" patternUnits=\"userSpaceOnUse\">\
<path d=\"M 0 32 L 32 0 M -8 8 L 8 -8 M 24 40 L 40 24\" stroke=\"{}\" stroke-width=\"0.8\" stroke-opacity=\"0.28\"/>\
</pattern>",
                palette.desk_deep
            );
            (palette.desk, Some("ll-bg-desk"))
        }
        _ => {
            // Default: Looseleaf DotGrid
            let _ = write!(
                svg,
                "<pattern id=\"ll-bg-dotgrid\" width=\"24\" height=\"24\" patternUnits=\"userSpaceOnUse\">\
<circle cx=\"12\" cy=\"12\" r=\"1.35\" fill=\"{}\" fill-opacity=\"0.46\"/>\
</pattern>",
                palette.pencil_mark
            );
            (palette.paper, Some("ll-bg-dotgrid"))
        }
    };

    svg.push_str("</defs>");

    let _ = write!(
        svg,
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        safe_num(viewport.x),
        safe_num(viewport.y),
        safe_num(viewport.w),
        safe_num(viewport.h),
        base_fill
    );
    if let Some(pid) = pattern_id {
        let _ = write!(
            svg,
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"url(#{})\"/>",
            safe_num(viewport.x),
            safe_num(viewport.y),
            safe_num(viewport.w),
            safe_num(viewport.h),
            pid
        );
    }
}

fn render_connector_marker(
    svg: &mut String,
    style: PointStyle,
    tip: [f64; 2],
    angle_rad: f64,
    stroke: &str,
    stroke_width: f64,
) {
    if style == PointStyle::None {
        return;
    }
    let size = (stroke_width * 3.8).clamp(8.0, 18.0);
    let deg = angle_rad.to_degrees();
    let escaped_stroke = escape_xml(stroke);

    let _ = write!(
        svg,
        "<g transform=\"translate({:.2} {:.2}) rotate({:.2})\">",
        safe_num(tip[0]),
        safe_num(tip[1]),
        safe_num(deg)
    );
    match style {
        PointStyle::None => {}
        PointStyle::Arrow => {
            let _ = write!(
                svg,
                "<path d=\"M {:.2} {:.2} L 0 0 L {:.2} {:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                -size,
                -size * 0.55,
                -size,
                size * 0.55,
                escaped_stroke,
                stroke_width.max(1.5)
            );
        }
        PointStyle::Triangle => {
            let _ = write!(
                svg,
                "<polygon points=\"0,0 {:.2},{:.2} {:.2},{:.2}\" fill=\"{}\"/>",
                -size,
                -size * 0.52,
                -size,
                size * 0.52,
                escaped_stroke
            );
        }
        PointStyle::Circle => {
            let r = size * 0.38;
            let _ = write!(
                svg,
                "<circle cx=\"{:.2}\" cy=\"0\" r=\"{:.2}\" fill=\"{}\"/>",
                -r, r, escaped_stroke
            );
        }
        PointStyle::Diamond => {
            let half = size * 0.52;
            let _ = write!(
                svg,
                "<polygon points=\"0,0 {:.2},{:.2} {:.2},0 {:.2},{:.2}\" fill=\"{}\"/>",
                -half,
                -half * 0.65,
                -half * 2.0,
                -half,
                half * 0.65,
                escaped_stroke
            );
        }
    }
    svg.push_str("</g>");
}

fn render_rich_spans(
    svg: &mut String,
    spans: &[RichTextSpan],
    origin: [f64; 2],
    font_size: f64,
    font_family: FontFamily,
    default_color: &str,
    align: TextAlign,
) {
    let [x, y] = origin;
    let anchor = match align {
        TextAlign::Left => "start",
        TextAlign::Center => "middle",
        TextAlign::Right => "end",
    };
    let line_height = font_size * 1.38;
    let family_css = font_stack(font_family);
    let escaped_color = escape_xml(default_color);

    // Split span stream into explicit lines on '\n'.
    let mut lines: Vec<Vec<RichTextSpan>> = vec![Vec::new()];
    for span in spans {
        let mut parts = span.text.split('\n');
        if let Some(first) = parts.next() {
            if !first.is_empty() {
                lines.last_mut().unwrap().push(RichTextSpan {
                    text: first.to_string(),
                    marks: span.marks.clone(),
                });
            }
            for next_part in parts {
                lines.push(Vec::new());
                if !next_part.is_empty() {
                    lines.last_mut().unwrap().push(RichTextSpan {
                        text: next_part.to_string(),
                        marks: span.marks.clone(),
                    });
                }
            }
        }
    }

    for (line_idx, line_spans) in lines.iter().enumerate() {
        let ly = y + font_size + (line_idx as f64) * line_height;
        let _ = write!(
            svg,
            "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{:.1}\" font-family=\"{}\" fill=\"{}\" text-anchor=\"{}\">",
            safe_num(x),
            safe_num(ly),
            safe_num(font_size),
            family_css,
            escaped_color,
            anchor
        );
        if line_spans.is_empty() {
            svg.push_str("&#160;");
        } else {
            for span in line_spans {
                let mut attrs = String::new();
                if span.marks.bold {
                    attrs.push_str(" font-weight=\"700\"");
                }
                if span.marks.italic {
                    attrs.push_str(" font-style=\"italic\"");
                }
                if span.marks.underline && span.marks.strike {
                    attrs.push_str(" text-decoration=\"underline line-through\"");
                } else if span.marks.underline {
                    attrs.push_str(" text-decoration=\"underline\"");
                } else if span.marks.strike {
                    attrs.push_str(" text-decoration=\"line-through\"");
                }
                if span.marks.code {
                    let _ = write!(attrs, " font-family=\"{}\"", font_stack(FontFamily::Mono));
                }
                if let Some(ref c) = span.marks.color {
                    let _ = write!(attrs, " fill=\"{}\"", escape_xml(c));
                }
                let _ = write!(svg, "<tspan{}>{}</tspan>", attrs, escape_xml(&span.text));
            }
        }
        svg.push_str("</text>");
    }
}

fn rotation_pivot(el: &EdgelessElement, all_elements: &[EdgelessElement]) -> [f64; 2] {
    match &el.kind {
        ElementKind::Mindmap {
            layout,
            style,
            root,
        } => {
            let laid = layout_mindmap(root, [el.xywh.x, el.xywh.y], *layout, *style);
            laid.bounds.center()
        }
        ElementKind::Brush { points, .. } | ElementKind::Highlighter { points, .. } => {
            if el.xywh.w.abs() > 1e-6 || el.xywh.h.abs() > 1e-6 {
                normalize_xywh(el.xywh).center()
            } else if !points.is_empty() {
                let mut min_x = f64::INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for p in points {
                    min_x = min_x.min(p[0]);
                    min_y = min_y.min(p[1]);
                    max_x = max_x.max(p[0]);
                    max_y = max_y.max(p[1]);
                }
                [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5]
            } else {
                [0.0, 0.0]
            }
        }
        ElementKind::Group { child_ids, .. } => {
            if el.xywh.w.abs() > 1e-6 || el.xywh.h.abs() > 1e-6 {
                normalize_xywh(el.xywh).center()
            } else if let Some(gb) = group_bounds(child_ids, all_elements) {
                gb.center()
            } else {
                normalize_xywh(el.xywh).center()
            }
        }
        _ => normalize_xywh(el.xywh).center(),
    }
}

fn render_element(
    svg: &mut String,
    el: &EdgelessElement,
    all_elements: &[EdgelessElement],
    palette: Palette,
) {
    let rect = normalize_xywh(el.xywh);
    let [cx, cy] = rect.center();

    // Compute element-level rotation (StickyNote gets a subtle deterministic tilt when tilted == true).
    let effective_rotate = match &el.kind {
        ElementKind::StickyNote { tilted: true, .. } if el.rotate.abs() <= 1e-9 => {
            let mut rng = SeededRng::from_seed(&el.id);
            let s = rng.next_signed();
            let sign = if s < 0.0 { -1.0 } else { 1.0 };
            sign * (0.9 + s.abs() * 1.4)
        }
        _ => el.rotate,
    };

    let _ = write!(svg, "<g data-element-id=\"{}\"", escape_xml(&el.id));
    if (el.opacity - 1.0).abs() > 1e-4 {
        let _ = write!(
            svg,
            " opacity=\"{:.3}\"",
            safe_num(el.opacity).clamp(0.0, 1.0)
        );
    }
    if effective_rotate.abs() > 1e-6
        && !matches!(el.kind, ElementKind::Connector { .. })
    {
        let [px, py] = rotation_pivot(el, all_elements);
        let _ = write!(
            svg,
            " transform=\"rotate({:.2} {:.2} {:.2})\"",
            safe_num(effective_rotate),
            safe_num(px),
            safe_num(py)
        );
    }
    svg.push('>');

    match &el.kind {
        ElementKind::Frame {
            title,
            background,
            order,
            ..
        } => {
            let fill = background
                .as_deref()
                .map(escape_xml)
                .unwrap_or_else(|| palette.slip.to_string());
            let fill_opacity = if background.is_some() { "0.85" } else { "0.42" };
            let _ = write!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"10\" ry=\"10\" fill=\"{}\" fill-opacity=\"{}\" stroke=\"{}\" stroke-width=\"1.6\" stroke-dasharray=\"8 5\"/>",
                safe_num(rect.x),
                safe_num(rect.y),
                safe_num(rect.w),
                safe_num(rect.h),
                fill,
                fill_opacity,
                palette.pencil_mark
            );
            let label_text = if title.is_empty() {
                format!("Slide {}", order + 1)
            } else {
                title.clone()
            };
            let badge_w = ((label_text.chars().count() as f64) * 7.8 + 24.0).max(76.0);
            let _ = write!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"24\" rx=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>\
<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"12\" font-weight=\"600\" font-family=\"{}\" fill=\"{}\">{}</text>",
                safe_num(rect.x + 10.0),
                safe_num(rect.y - 12.0),
                safe_num(badge_w),
                palette.paper,
                palette.pencil_mark,
                safe_num(rect.x + 20.0),
                safe_num(rect.y + 4.0),
                font_stack(FontFamily::Hand),
                palette.ink_soft,
                escape_xml(&label_text)
            );
        }

        ElementKind::Group { title, child_ids } => {
            let gb = group_bounds(child_ids, all_elements).unwrap_or(rect);
            let _ = write!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\" stroke-dasharray=\"5 5\"/>",
                safe_num(gb.x - 6.0),
                safe_num(gb.y - 6.0),
                safe_num(gb.w + 12.0),
                safe_num(gb.h + 12.0),
                palette.rule_blue
            );
            if !title.is_empty() {
                let _ = write!(
                    svg,
                    "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"11\" font-family=\"{}\" fill=\"{}\">{}</text>",
                    safe_num(gb.x),
                    safe_num(gb.y - 10.0),
                    font_stack(FontFamily::Hand),
                    palette.pencil,
                    escape_xml(title)
                );
            }
        }

        ElementKind::Shape {
            shape_type,
            style,
            fill,
            stroke,
            stroke_width,
            dashed,
            text,
            font_size,
            radius,
        } => {
            let fill_attr = fill
                .as_deref()
                .map(escape_xml)
                .unwrap_or_else(|| "none".to_string());
            let stroke_attr = if stroke.is_empty() {
                palette.ink.to_string()
            } else {
                escape_xml(stroke)
            };
            let sw = safe_num(*stroke_width).max(1.0);
            let dash_attr = if *dashed {
                " stroke-dasharray=\"8 6\""
            } else {
                ""
            };

            match style {
                ShapeStyle::Scribbled => {
                    let d = scribbled_shape_path(*shape_type, rect, *radius, &el.id);
                    let _ = write!(
                        svg,
                        "<path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}/>",
                        d, fill_attr, stroke_attr, sw, dash_attr
                    );
                }
                ShapeStyle::General => match shape_type {
                    ShapeType::Rect => {
                        let _ = write!(
                            svg,
                            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.2}\"{}/>",
                            safe_num(rect.x),
                            safe_num(rect.y),
                            safe_num(rect.w),
                            safe_num(rect.h),
                            fill_attr,
                            stroke_attr,
                            sw,
                            dash_attr
                        );
                    }
                    ShapeType::RoundedRect => {
                        let r_val = if *radius > 0.0 {
                            *radius
                        } else {
                            (rect.w.min(rect.h) * 0.14).min(16.0)
                        };
                        let _ = write!(
                            svg,
                            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.2}\"{}/>",
                            safe_num(rect.x),
                            safe_num(rect.y),
                            safe_num(rect.w),
                            safe_num(rect.h),
                            safe_num(r_val),
                            safe_num(r_val),
                            fill_attr,
                            stroke_attr,
                            sw,
                            dash_attr
                        );
                    }
                    ShapeType::Ellipse => {
                        let _ = write!(
                            svg,
                            "<ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.2}\"{}/>",
                            safe_num(cx),
                            safe_num(cy),
                            safe_num((rect.w * 0.5).max(0.5)),
                            safe_num((rect.h * 0.5).max(0.5)),
                            fill_attr,
                            stroke_attr,
                            sw,
                            dash_attr
                        );
                    }
                    ShapeType::Diamond => {
                        let _ = write!(
                            svg,
                            "<polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linejoin=\"round\"{}/>",
                            safe_num(cx),
                            safe_num(rect.y),
                            safe_num(rect.right()),
                            safe_num(cy),
                            safe_num(cx),
                            safe_num(rect.bottom()),
                            safe_num(rect.x),
                            safe_num(cy),
                            fill_attr,
                            stroke_attr,
                            sw,
                            dash_attr
                        );
                    }
                    ShapeType::Triangle => {
                        let _ = write!(
                            svg,
                            "<polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linejoin=\"round\"{}/>",
                            safe_num(cx),
                            safe_num(rect.y),
                            safe_num(rect.right()),
                            safe_num(rect.bottom()),
                            safe_num(rect.x),
                            safe_num(rect.bottom()),
                            fill_attr,
                            stroke_attr,
                            sw,
                            dash_attr
                        );
                    }
                },
            }

            if !text.is_empty() {
                let fs = safe_num(*font_size).clamp(8.0, 72.0);
                let chars_per_line = ((rect.w - 20.0) / (fs * 0.56)).floor().max(6.0) as usize;
                let lines = wrap_lines(text, chars_per_line);
                let line_h = fs * 1.3;
                let total_h = (lines.len() as f64) * line_h;
                let start_y = cy - total_h * 0.5 + fs * 0.85;
                for (idx, line) in lines.iter().enumerate() {
                    let _ = write!(
                        svg,
                        "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{:.1}\" font-family=\"{}\" fill=\"{}\" text-anchor=\"middle\">{}</text>",
                        safe_num(cx),
                        safe_num(start_y + (idx as f64) * line_h),
                        fs,
                        font_stack(FontFamily::Hand),
                        palette.ink,
                        escape_xml(line)
                    );
                }
            }
        }

        ElementKind::StickyNote { text, color, .. } => {
            let fill = palette.sticky_fill(*color);
            // Sticky paper body with warm umber drop shadow.
            let _ = write!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" ry=\"3\" fill=\"{}\" stroke=\"{}\" stroke-opacity=\"0.28\" stroke-width=\"1.1\" filter=\"url(#ll-umber-shadow)\"/>",
                safe_num(rect.x),
                safe_num(rect.y),
                safe_num(rect.w),
                safe_num(rect.h),
                fill,
                palette.ink
            );
            // Subtle top adhesive sheen.
            let _ = write!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"#ffffff\" fill-opacity=\"0.12\"/>",
                safe_num(rect.x),
                safe_num(rect.y),
                safe_num(rect.w),
                safe_num((rect.h * 0.16).min(24.0))
            );
            // Translucent Looseleaf masking tape strip across top center edge.
            let tape_w = (rect.w * 0.34).clamp(44.0, 88.0);
            let tape_h = 16.0;
            let tape_x = cx - tape_w * 0.5;
            let tape_y = rect.y - tape_h * 0.45;
            let _ = write!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"1.5\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-opacity=\"{:.2}\" stroke-width=\"0.9\" transform=\"rotate(-1.8 {:.2} {:.2})\"/>",
                safe_num(tape_x),
                safe_num(tape_y),
                safe_num(tape_w),
                tape_h,
                palette.tape_fill,
                palette.tape_opacity,
                palette.tape_edge,
                palette.tape_edge_opacity,
                safe_num(cx),
                safe_num(rect.y)
            );

            if !text.is_empty() {
                let fs = 15.0;
                let pad_x = 16.0;
                let pad_y = 26.0;
                let chars_per_line =
                    ((rect.w - 2.0 * pad_x) / (fs * 0.56)).floor().max(8.0) as usize;
                let lines = wrap_lines(text, chars_per_line);
                let line_h = fs * 1.4;
                for (idx, line) in lines.iter().enumerate() {
                    let ly = rect.y + pad_y + fs + (idx as f64) * line_h;
                    if ly > rect.bottom() - 8.0 {
                        break;
                    }
                    let _ = write!(
                        svg,
                        "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{:.1}\" font-family=\"{}\" fill=\"{}\">{}</text>",
                        safe_num(rect.x + pad_x),
                        safe_num(ly),
                        fs,
                        font_stack(FontFamily::Hand),
                        palette.ink,
                        escape_xml(line)
                    );
                }
            }
        }

        ElementKind::NoteCard {
            block_id,
            stock,
            collapsed,
            ..
        } => {
            let fill = palette.paper_stock_fill(*stock);
            let h = if *collapsed {
                rect.h.clamp(40.0, 54.0)
            } else {
                rect.h
            };
            let _ = write!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" ry=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\" filter=\"url(#ll-card-shadow)\"/>",
                safe_num(rect.x),
                safe_num(rect.y),
                safe_num(rect.w),
                safe_num(h),
                fill,
                palette.pencil_mark
            );
            // Stationery header underline + red margin rule accent.
            let _ = write!(
                svg,
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" stroke-opacity=\"0.55\"/>",
                safe_num(rect.x + 12.0),
                safe_num(rect.y + 32.0),
                safe_num(rect.right() - 12.0),
                safe_num(rect.y + 32.0),
                palette.rule_blue
            );
            if !*collapsed && h > 56.0 {
                let _ = write!(
                    svg,
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" stroke-opacity=\"0.42\"/>",
                    safe_num(rect.x + 26.0),
                    safe_num(rect.y + 36.0),
                    safe_num(rect.x + 26.0),
                    safe_num(rect.y + h - 10.0),
                    palette.rule_red
                );
            }
            let title = if *collapsed {
                format!("Note (collapsed): {block_id}")
            } else {
                format!("Note: {block_id}")
            };
            let _ = write!(
                svg,
                "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"13\" font-weight=\"600\" font-family=\"{}\" fill=\"{}\">{}</text>",
                safe_num(rect.x + 16.0),
                safe_num(rect.y + 22.0),
                font_stack(FontFamily::Hand),
                palette.ink,
                escape_xml(&title)
            );
        }

        ElementKind::EdgelessText {
            spans,
            font_size,
            font_family,
            color,
            align,
        } => {
            let text_x = match align {
                TextAlign::Left => rect.x,
                TextAlign::Center => cx,
                TextAlign::Right => rect.right(),
            };
            let text_color = if color.is_empty() {
                palette.ink
            } else {
                color.as_str()
            };
            render_rich_spans(
                svg,
                spans,
                [text_x, rect.y],
                safe_num(*font_size).clamp(8.0, 128.0),
                *font_family,
                text_color,
                *align,
            );
        }

        ElementKind::Connector {
            front_style,
            rear_style,
            stroke,
            stroke_width,
            dashed,
            label,
            ..
        } => {
            let routed = route_connector(el, all_elements);
            let stroke_color = if stroke.is_empty() {
                palette.ink
            } else {
                stroke.as_str()
            };
            let sw = safe_num(*stroke_width).max(1.2);
            let dash_attr = if *dashed {
                " stroke-dasharray=\"8 5\""
            } else {
                ""
            };
            let _ = write!(
                svg,
                "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}/>",
                routed.svg_path,
                escape_xml(stroke_color),
                sw,
                dash_attr
            );
            render_connector_marker(
                svg,
                *front_style,
                routed.start,
                routed.start_angle + PI,
                stroke_color,
                sw,
            );
            render_connector_marker(
                svg,
                *rear_style,
                routed.end,
                routed.end_angle,
                stroke_color,
                sw,
            );
            if let Some(lbl) = label.as_deref().filter(|s| !s.is_empty()) {
                let [lx, ly] = routed.label_position;
                let pill_w = ((lbl.chars().count() as f64) * 7.6 + 18.0).max(36.0);
                let pill_h = 22.0;
                let _ = write!(
                    svg,
                    "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"11\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>\
<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"12\" font-family=\"{}\" fill=\"{}\" text-anchor=\"middle\">{}</text>",
                    safe_num(lx - pill_w * 0.5),
                    safe_num(ly - pill_h * 0.5),
                    safe_num(pill_w),
                    pill_h,
                    palette.paper,
                    palette.pencil_mark,
                    safe_num(lx),
                    safe_num(ly + 4.2),
                    font_stack(FontFamily::Hand),
                    palette.ink,
                    escape_xml(lbl)
                );
            }
        }

        ElementKind::Brush {
            points,
            color,
            stroke_width,
            pen_kind,
        } => {
            if !points.is_empty() {
                let avg_pressure =
                    points.iter().map(|p| p[2].clamp(0.2, 1.5)).sum::<f64>() / points.len() as f64;
                let (width_scale, opacity) = match pen_kind {
                    PenKind::Felt => (1.0, 0.96),
                    PenKind::Graphite => (0.85, 0.78),
                    PenKind::Marker => (1.35, 0.84),
                };
                let sw = (safe_num(*stroke_width) * width_scale * (0.7 + 0.6 * avg_pressure))
                    .max(1.0);
                let stroke_color = if color.is_empty() {
                    palette.ink
                } else {
                    color.as_str()
                };
                let d = smooth_stroke_path(points);
                let _ = write!(
                    svg,
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-opacity=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                    d,
                    escape_xml(stroke_color),
                    sw,
                    opacity
                );
            }
        }

        ElementKind::Highlighter {
            points,
            color,
            stroke_width,
        } => {
            if !points.is_empty() {
                let sw = safe_num(*stroke_width).max(6.0);
                let stroke_color = if color.is_empty() {
                    palette.marker
                } else {
                    color.as_str()
                };
                let d = smooth_stroke_path(points);
                let _ = write!(
                    svg,
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-opacity=\"0.38\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                    d,
                    escape_xml(stroke_color),
                    sw
                );
            }
        }

        ElementKind::Mindmap {
            layout,
            style,
            root,
        } => {
            let laid = layout_mindmap(root, [el.xywh.x, el.xywh.y], *layout, *style);
            let color_by_id: HashMap<&str, &str> = laid
                .nodes
                .iter()
                .map(|n| (n.id.as_str(), n.color.as_str()))
                .collect();

            // Branches first so nodes sit cleanly on top.
            for branch in &laid.branches {
                let stroke = color_by_id
                    .get(branch.to_id.as_str())
                    .copied()
                    .unwrap_or(palette.marker);
                let _ = write!(
                    svg,
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.2\" stroke-linecap=\"round\"/>",
                    branch.svg_path,
                    escape_xml(stroke)
                );
            }

            // Mindmap node boxes.
            for node in &laid.nodes {
                let nr = node.xywh;
                let [ncx, ncy] = nr.center();
                let accent = escape_xml(&node.color);
                if node.depth == 0 {
                    let _ = write!(
                        svg,
                        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"12\" ry=\"12\" fill=\"{}\" filter=\"url(#ll-card-shadow)\"/>\
<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"15\" font-weight=\"700\" font-family=\"{}\" fill=\"#fbf8f1\" text-anchor=\"middle\">{}</text>",
                        safe_num(nr.x),
                        safe_num(nr.y),
                        safe_num(nr.w),
                        safe_num(nr.h),
                        accent,
                        safe_num(ncx),
                        safe_num(ncy + 5.2),
                        font_stack(FontFamily::Hand),
                        escape_xml(&node.text)
                    );
                } else {
                    let rx = if node.depth == 1 { 9.0 } else { 7.0 };
                    let fs = if node.depth == 1 { 13.5 } else { 12.5 };
                    let _ = write!(
                        svg,
                        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.1}\" ry=\"{:.1}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.8\" filter=\"url(#ll-card-shadow)\"/>\
<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{:.1}\" font-family=\"{}\" fill=\"{}\" text-anchor=\"middle\">{}</text>",
                        safe_num(nr.x),
                        safe_num(nr.y),
                        safe_num(nr.w),
                        safe_num(nr.h),
                        rx,
                        rx,
                        palette.card,
                        accent,
                        safe_num(ncx),
                        safe_num(ncy + fs * 0.34),
                        fs,
                        font_stack(FontFamily::Hand),
                        palette.ink,
                        escape_xml(&node.text)
                    );
                }

                if node.collapsed && node.has_children {
                    let badge_x = match node.side {
                        crate::mindmap::MindmapSide::Left => nr.x - 10.0,
                        crate::mindmap::MindmapSide::Right | crate::mindmap::MindmapSide::Root => {
                            nr.right() + 10.0
                        }
                    };
                    let _ = write!(
                        svg,
                        "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\"/>\
<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"11\" font-weight=\"700\" fill=\"{}\" text-anchor=\"middle\">+</text>",
                        safe_num(badge_x),
                        safe_num(ncy),
                        palette.paper,
                        accent,
                        safe_num(badge_x),
                        safe_num(ncy + 3.8),
                        accent
                    );
                }
            }
        }

        ElementKind::MediaEmbed { block_id } => {
            let _ = write!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\" filter=\"url(#ll-card-shadow)\"/>\
<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" fill=\"{}\"/>\
<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"12\" font-family=\"{}\" fill=\"{}\" text-anchor=\"middle\">Media: {}</text>",
                safe_num(rect.x),
                safe_num(rect.y),
                safe_num(rect.w),
                safe_num(rect.h),
                palette.photo,
                palette.pencil_mark,
                safe_num(rect.x + 10.0),
                safe_num(rect.y + 10.0),
                safe_num((rect.w - 20.0).max(8.0)),
                safe_num((rect.h - 36.0).max(8.0)),
                palette.paper_shade,
                safe_num(cx),
                safe_num(rect.bottom() - 10.0),
                font_stack(FontFamily::Hand),
                palette.ink_soft,
                escape_xml(block_id)
            );
        }
    }

    svg.push_str("</g>");
}

fn render_svg_with_viewport(
    elements: &[EdgelessElement],
    context_elements: &[EdgelessElement],
    viewport: XYWH,
    background: &str,
    dark_mode: bool,
) -> String {
    let palette = Palette::for_mode(dark_mode);
    let mut svg = String::with_capacity(2048);

    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.2} {:.2} {:.2} {:.2}\" width=\"{:.0}\" height=\"{:.0}\">",
        safe_num(viewport.x),
        safe_num(viewport.y),
        safe_num(viewport.w),
        safe_num(viewport.h),
        safe_num(viewport.w).ceil().max(1.0),
        safe_num(viewport.h).ceil().max(1.0),
    );

    render_background_defs_and_rect(&mut svg, viewport, background, palette);

    // Painter's order: ascending z_index (tie-breaking by slice order).
    let mut draw_order: Vec<usize> = (0..elements.len()).collect();
    draw_order.sort_by(|&a, &b| {
        elements[a]
            .z_index
            .cmp(&elements[b].z_index)
            .then_with(|| a.cmp(&b))
    });

    for idx in draw_order {
        render_element(&mut svg, &elements[idx], context_elements, palette);
    }

    svg.push_str("</svg>");
    svg
}

/// Export an Edgeless canvas as a standalone Looseleaf-styled SVG document.
///
/// Supports `background` patterns (`"dotGrid"` / `"dot-grid"`, `"graph"`, `"paper"`, `"blank"`,
/// `"desk"`) in light desk (`dark_mode = false`) and dark chalkboard (`dark_mode = true`) themes.
#[must_use]
pub fn export_canvas_svg(
    elements: &[EdgelessElement],
    background: &str,
    dark_mode: bool,
) -> String {
    let viewport = match combined_bounds(elements) {
        Some(b) => XYWH::new(
            b.x - VIEWPORT_PADDING,
            b.y - VIEWPORT_PADDING,
            (b.w + 2.0 * VIEWPORT_PADDING).max(200.0),
            (b.h + 2.0 * VIEWPORT_PADDING).max(150.0),
        ),
        None => XYWH::new(0.0, 0.0, 800.0, 600.0),
    };

    render_svg_with_viewport(elements, elements, viewport, background, dark_mode)
}

/// Export a single presentation frame (and its captured elements) as a standalone SVG cropped
/// cleanly to the frame's bounding rectangle.
#[must_use]
pub fn export_frame_svg(
    frame_id: &str,
    all_elements: &[EdgelessElement],
    background: &str,
    dark_mode: bool,
) -> Option<String> {
    let frame = all_elements
        .iter()
        .find(|el| el.id == frame_id && matches!(el.kind, ElementKind::Frame { .. }))?;
    let captured: HashSet<String> = frame_captured_elements(frame, all_elements)
        .into_iter()
        .collect();

    let subset: Vec<EdgelessElement> = all_elements
        .iter()
        .filter(|el| el.id == frame.id || captured.contains(&el.id))
        .cloned()
        .collect();

    let rect = rotated_rect_bounds(frame.xywh, frame.rotate);
    let raw_w = rect.w + 32.0;
    let raw_h = rect.h + 40.0;
    let vw = raw_w.max(200.0);
    let vh = raw_h.max(150.0);
    let vx = rect.x - 16.0 - (vw - raw_w) * 0.5;
    let vy = rect.y - 24.0 - (vh - raw_h) * 0.5;
    let viewport = XYWH::new(vx, vy, vw, vh);
    Some(render_svg_with_viewport(
        &subset,
        all_elements,
        viewport,
        background,
        dark_mode,
    ))
}
