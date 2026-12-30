//! Mindmap importers for indented Markdown/bullet outlines and `.xmind` ZIP archives.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use la_model::{MindmapNode, new_id};
use serde::Deserialize;
use zip::ZipArchive;

use crate::{IoError, IoResult};

#[derive(Debug)]
struct OutlineEntry {
    /// Effective hierarchy level (lower = closer to root).
    level: usize,
    text: String,
}

fn leading_indent_spaces(line: &str) -> usize {
    let mut spaces = 0usize;
    for ch in line.chars() {
        match ch {
            ' ' => spaces += 1,
            '\t' => spaces += 2,
            _ => break,
        }
    }
    spaces
}

fn strip_list_marker(trimmed: &str) -> &str {
    // Bullet prefixes: `- `, `* `, `+ `, `• `
    for prefix in ["- ", "* ", "+ ", "• "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.trim();
        }
    }
    // Numbered prefixes: `1. `, `12) `
    let digit_len = trimmed
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    if digit_len > 0 {
        let after_digits = &trimmed[digit_len..];
        if let Some(rest) = after_digits
            .strip_prefix(". ")
            .or_else(|| after_digits.strip_prefix(") "))
        {
            return rest.trim();
        }
    }
    trimmed
}

fn parse_outline_entries(outline_text: &str) -> Vec<OutlineEntry> {
    let mut entries = Vec::new();
    let mut active_heading_depth: Option<usize> = None;
    let mut bullet_indent_levels: Vec<usize> = Vec::new();

    for raw_line in outline_text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Markdown heading (`# `, `## `, ...)
        let hash_count = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hash_count) && trimmed[hash_count..].starts_with(' ') {
            let text = trimmed[hash_count..].trim().to_string();
            if text.is_empty() {
                continue;
            }
            let heading_level = hash_count - 1;
            active_heading_depth = Some(heading_level);
            bullet_indent_levels.clear();
            entries.push(OutlineEntry {
                level: heading_level,
                text,
            });
            continue;
        }

        let indent = leading_indent_spaces(raw_line);
        let text = strip_list_marker(trimmed).to_string();
        if text.is_empty() {
            continue;
        }

        // Normalize arbitrary indentation increments (2-space, 4-space, tabs) into rank depth
        while let Some(&top) = bullet_indent_levels.last() {
            if top >= indent {
                bullet_indent_levels.pop();
            } else {
                break;
            }
        }
        let rel_depth = bullet_indent_levels.len();
        bullet_indent_levels.push(indent);

        let level = match active_heading_depth {
            Some(h) => h + 1 + rel_depth,
            None => rel_depth,
        };
        entries.push(OutlineEntry { level, text });
    }

    entries
}

fn insert_at_path(roots: &mut Vec<MindmapNode>, path: &[usize], node: MindmapNode) -> usize {
    if path.is_empty() {
        roots.push(node);
        return roots.len() - 1;
    }
    let mut current = &mut roots[path[0]];
    for &idx in &path[1..] {
        current = &mut current.children[idx];
    }
    current.children.push(node);
    current.children.len() - 1
}

/// Parse an indented Markdown / bullet / numbered outline into a recursive [`MindmapNode`] tree.
///
/// - If the outline has a single top-level item, that item becomes the root node.
/// - If the outline has multiple top-level items, they are grouped under a `"Mindmap"` root node.
/// - If the outline is empty, returns a default `"Mindmap"` root node with no children.
#[must_use]
pub fn import_outline_to_mindmap(outline_text: &str) -> MindmapNode {
    let entries = parse_outline_entries(outline_text);
    if entries.is_empty() {
        return MindmapNode {
            id: new_id(),
            text: "Mindmap".to_string(),
            collapsed: false,
            color: None,
            children: Vec::new(),
        };
    }

    let mut roots: Vec<MindmapNode> = Vec::new();
    // Stack of `(entry.level, path_into_roots)` representing active ancestors
    let mut stack: Vec<(usize, Vec<usize>)> = Vec::new();

    for entry in entries {
        while let Some((top_level, _)) = stack.last() {
            if *top_level >= entry.level {
                stack.pop();
            } else {
                break;
            }
        }

        let parent_path = stack
            .last()
            .map(|(_, path)| path.clone())
            .unwrap_or_default();

        let node = MindmapNode {
            id: new_id(),
            text: entry.text,
            collapsed: false,
            color: None,
            children: Vec::new(),
        };

        let child_idx = insert_at_path(&mut roots, &parent_path, node);
        let mut node_path = parent_path;
        node_path.push(child_idx);
        stack.push((entry.level, node_path));
    }

    if roots.len() == 1 {
        roots.into_iter().next().expect("single root")
    } else {
        MindmapNode {
            id: new_id(),
            text: "Mindmap".to_string(),
            collapsed: false,
            color: None,
            children: roots,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct XMindSheet {
    #[serde(default)]
    root_topic: Option<XMindTopic>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct XMindTopic {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    branch: Option<String>,
    #[serde(default)]
    style: Option<XMindStyle>,
    #[serde(default)]
    children: Option<XMindChildren>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct XMindStyle {
    #[serde(default)]
    properties: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct XMindChildren {
    #[serde(default)]
    attached: Vec<XMindTopic>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum XMindContentJson {
    Sheets(Vec<XMindSheet>),
    SingleSheet(Box<XMindSheet>),
}

fn convert_xmind_topic(topic: XMindTopic, is_root: bool) -> MindmapNode {
    let id = topic
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(new_id);
    let text = topic
        .title
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if is_root {
                "Central Topic".to_string()
            } else {
                String::new()
            }
        });
    let collapsed = topic
        .branch
        .as_deref()
        .is_some_and(|b| b.eq_ignore_ascii_case("folded"));
    let color = topic.style.and_then(|s| {
        s.properties
            .get("svg:fill")
            .or_else(|| s.properties.get("border-line-color"))
            .cloned()
    });
    let children = topic
        .children
        .map(|c| {
            c.attached
                .into_iter()
                .map(|child| convert_xmind_topic(child, false))
                .collect()
        })
        .unwrap_or_default();

    MindmapNode {
        id,
        text,
        collapsed,
        color,
        children,
    }
}

/// Import a standard `.xmind` ZIP archive by reading `content.json` and recursively converting
/// the first sheet's `rootTopic` and its `children.attached` hierarchy into a [`MindmapNode`].
pub fn import_xmind_zip_to_mindmap(xmind_bytes: &[u8]) -> IoResult<MindmapNode> {
    let mut archive = ZipArchive::new(Cursor::new(xmind_bytes))?;

    let mut content_str = String::new();
    let mut found = false;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.name().eq_ignore_ascii_case("content.json") {
            entry.read_to_string(&mut content_str)?;
            found = true;
            break;
        }
    }
    if !found {
        return Err(IoError::MissingEntry("content.json".to_string()));
    }

    let parsed: XMindContentJson = serde_json::from_str(&content_str)?;
    let sheet = match parsed {
        XMindContentJson::Sheets(mut sheets) => {
            if sheets.is_empty() {
                return Err(IoError::InvalidFormat(
                    "xmind content.json contains no sheets".to_string(),
                ));
            }
            sheets.remove(0)
        }
        XMindContentJson::SingleSheet(sheet) => *sheet,
    };

    let root = sheet.root_topic.ok_or_else(|| {
        IoError::InvalidFormat("xmind sheet is missing required 'rootTopic'".to_string())
    })?;

    Ok(convert_xmind_topic(root, true))
}
