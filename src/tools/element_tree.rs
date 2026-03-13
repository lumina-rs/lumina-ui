//! Converts [`WidgetSnapshot`] trees into [`TreeNode`] data for the inspector's
//! element tree view.
//!
//! This module bridges lumina's serializable inspection protocol with lumina-ui's
//! `tree_view` widget. It handles:
//!
//! - Recursive snapshot → tree node conversion with smart labeling
//! - Per-node rendering (type badge + label)
//! - Search filtering that preserves ancestor paths

use lumina::tools::WidgetSnapshot;
use lumina::{Color, Style, View};

use crate::layout::label;
use crate::widgets::TreeNode;

// =============================================================================
// Colors
// =============================================================================

/// Type badge text.
const TYPE_COLOR: Color = Color::from_srgb_u8(130, 140, 155, 255);
/// Primary label text.
const LABEL_COLOR: Color = Color::from_srgb_u8(220, 225, 230, 255);
/// Quoted text content hint.
const TEXT_HINT_COLOR: Color = Color::from_srgb_u8(160, 180, 140, 255);
/// Dim annotation (dimensions, child count).
const DIM_COLOR: Color = Color::from_srgb_u8(90, 100, 115, 255);

// =============================================================================
// Element Info
// =============================================================================

/// Data associated with each node in the inspector element tree.
#[derive(Debug, Clone)]
pub struct ElementInfo {
    /// View ID (matches [`ViewId`](lumina::ViewId).0).
    pub id: u64,
    /// Short type badge (e.g. "Button", "View", "Nav").
    pub type_badge: String,
    /// Primary display label — human-readable, never a raw path.
    pub display_label: String,
    /// Optional text content hint (e.g. `"Submit"`).
    pub text_hint: Option<String>,
    /// Bounding rect `[x, y, width, height]`.
    pub bounds: [f32; 4],
    /// Accessibility role if set.
    pub role: Option<String>,
}

// =============================================================================
// Snapshot → TreeNode conversion
// =============================================================================

/// Converts a [`WidgetSnapshot`] tree into [`TreeNode`]s for the `tree_view` widget.
pub fn snapshot_to_nodes(snapshot: &WidgetSnapshot) -> Vec<TreeNode<ElementInfo>> {
    vec![convert_node(snapshot)]
}

fn convert_node(snap: &WidgetSnapshot) -> TreeNode<ElementInfo> {
    let info = build_element_info(snap);
    let children: Vec<TreeNode<ElementInfo>> = snap.children.iter().map(convert_node).collect();

    if children.is_empty() {
        TreeNode::leaf(snap.id, info)
    } else {
        TreeNode::new(snap.id, info).children(children)
    }
}

/// Builds a smart [`ElementInfo`] from a snapshot node.
///
/// Priority for display_label:
/// 1. A11y label (e.g. "Submit", "Search input")
/// 2. Role name for non-generic roles (e.g. "Tab navigation")
/// 3. Dimensions for anonymous views (e.g. "720×36")
fn build_element_info(snap: &WidgetSnapshot) -> ElementInfo {
    let type_badge = abbreviate_type(&snap.type_name);

    // Build the display label — prefer a11y label, then role hint, then dims
    let display_label = if let Some(lbl) = &snap.label {
        // A11y label is the best source
        lbl.clone()
    } else if snap.role.is_some() && snap.type_name != "View" {
        // Has a typed role but no label — role is already the type badge,
        // so show dimensions as context
        format_dims(snap.bounds[2], snap.bounds[3])
    } else {
        // Anonymous container/leaf — show dimensions
        format_dims(snap.bounds[2], snap.bounds[3])
    };

    // Text content hint — show quoted text for text-bearing views
    let text_hint = snap.text.as_ref().map(|t| {
        let truncated = if t.len() > 24 {
            format!("\"{}…\"", &t[..24])
        } else {
            format!("\"{}\"", t)
        };
        truncated
    });

    ElementInfo {
        id: snap.id,
        type_badge,
        display_label,
        text_hint,
        bounds: snap.bounds,
        role: snap.role.clone(),
    }
}

fn format_dims(w: f32, h: f32) -> String {
    format!("{}×{}", fmt_int(w), fmt_int(h))
}

fn fmt_int(v: f32) -> String {
    if (v - v.round()).abs() < 0.1 {
        format!("{}", v as i32)
    } else {
        format!("{:.1}", v)
    }
}

// =============================================================================
// Tree node rendering
// =============================================================================

/// Renders a single element tree row for the `tree_view` widget.
///
/// Layout: `[Badge] label  "text hint"`
pub fn render_element_node(info: &ElementInfo, _depth: usize) -> View {
    let mut children: Vec<View> = vec![
        // Type badge
        View::new()
            .text(&info.type_badge)
            .font_size(10.0)
            .text_color(TYPE_COLOR)
            .style(
                Style::new()
                    .background(Color::from_srgb_u8(255, 255, 255, 13))
                    .corner_radius(3.0)
                    .padding_edges(1.0, 4.0, 1.0, 4.0),
            ),
    ];

    // Display label
    children.push(
        label(&info.display_label)
            .font_size(12.0)
            .color(LABEL_COLOR)
            .build(),
    );

    // Text content hint (e.g. "Submit") — shown in green for visual distinction
    if let Some(hint) = &info.text_hint {
        children.push(
            label(hint)
                .font_size(11.0)
                .color(TEXT_HINT_COLOR)
                .build(),
        );
    }

    View::new()
        .style(
            Style::new()
                .row()
                .align(lumina::AlignItems::Center)
                .gap(6.0)
                .overflow(lumina::Overflow::Hidden),
        )
        .children(children)
}

/// Shortens type names for compact badge display.
fn abbreviate_type(type_name: &str) -> String {
    match type_name {
        "Container" => "Box".into(),
        "TextField" => "Input".into(),
        "Navigation" => "Nav".into(),
        "ProgressBar" => "Progress".into(),
        "RadioButton" => "Radio".into(),
        "StaticText" => "Text".into(),
        other => other.into(),
    }
}

// =============================================================================
// Search filtering
// =============================================================================

/// Filters tree nodes by a search query, preserving ancestor paths.
pub fn filter_nodes(
    nodes: &[TreeNode<ElementInfo>],
    query: &str,
) -> Vec<TreeNode<ElementInfo>> {
    let query_lower = query.to_lowercase();
    nodes
        .iter()
        .filter_map(|node| filter_node(node, &query_lower))
        .collect()
}

fn filter_node(node: &TreeNode<ElementInfo>, query: &str) -> Option<TreeNode<ElementInfo>> {
    let info = &node.data;

    let self_matches = info.display_label.to_lowercase().contains(query)
        || info.type_badge.to_lowercase().contains(query)
        || info
            .text_hint
            .as_ref()
            .is_some_and(|t| t.to_lowercase().contains(query))
        || info
            .role
            .as_ref()
            .is_some_and(|r| r.to_lowercase().contains(query))
        || info.id.to_string() == query;

    let filtered_children: Vec<TreeNode<ElementInfo>> = node
        .children
        .iter()
        .filter_map(|child| filter_node(child, query))
        .collect();

    if self_matches || !filtered_children.is_empty() {
        Some(TreeNode::new(node.id, info.clone()).children(filtered_children))
    } else {
        None
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> WidgetSnapshot {
        WidgetSnapshot {
            id: 0,
            type_name: "View".into(),
            display_label: "View(0) > Root".into(), // ugly path from lumina
            bounds: [0.0, 0.0, 800.0, 600.0],
            padding: [0.0; 4],
            margin: [0.0; 4],
            children: vec![
                WidgetSnapshot {
                    id: 1,
                    type_name: "Button".into(),
                    display_label: "Submit".into(),
                    bounds: [10.0, 10.0, 100.0, 40.0],
                    padding: [8.0; 4],
                    margin: [0.0; 4],
                    children: vec![],
                    role: Some("Button".into()),
                    label: Some("Submit".into()),
                    text: Some("Submit".into()),
                    value: None,
                    disabled: None,
                    expanded: None,
                    selected: None,
                    checked: None,
                },
                WidgetSnapshot {
                    id: 2,
                    type_name: "View".into(),
                    display_label: "View(2) > child[0]".into(),
                    bounds: [10.0, 60.0, 200.0, 36.0],
                    padding: [4.0; 4],
                    margin: [0.0; 4],
                    children: vec![],
                    role: None,
                    label: None,
                    text: Some("Hello world".into()),
                    value: None,
                    disabled: None,
                    expanded: None,
                    selected: None,
                    checked: None,
                },
            ],
            role: None,
            label: None,
            text: None,
            value: None,
            disabled: None,
            expanded: None,
            selected: None,
            checked: None,
        }
    }

    #[test]
    fn labeled_element_uses_a11y_label() {
        let snap = sample_snapshot();
        let nodes = snapshot_to_nodes(&snap);
        let button = &nodes[0].children[0].data;
        assert_eq!(button.display_label, "Submit");
        assert_eq!(button.type_badge, "Button");
    }

    #[test]
    fn anonymous_view_shows_dimensions() {
        let snap = sample_snapshot();
        let nodes = snapshot_to_nodes(&snap);
        let root = &nodes[0].data;
        // No role, no label → dimensions
        assert_eq!(root.display_label, "800×600");
        assert_eq!(root.type_badge, "View");
    }

    #[test]
    fn text_hint_from_content() {
        let snap = sample_snapshot();
        let nodes = snapshot_to_nodes(&snap);
        let child = &nodes[0].children[1].data;
        assert_eq!(child.text_hint.as_deref(), Some("\"Hello world\""));
    }

    #[test]
    fn filter_by_text_hint() {
        let snap = sample_snapshot();
        let nodes = snapshot_to_nodes(&snap);
        let filtered = filter_nodes(&nodes, "hello");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].children.len(), 1);
    }

    #[test]
    fn filter_no_match_returns_empty() {
        let snap = sample_snapshot();
        let nodes = snapshot_to_nodes(&snap);
        let filtered = filter_nodes(&nodes, "nonexistent");
        assert!(filtered.is_empty());
    }
}
