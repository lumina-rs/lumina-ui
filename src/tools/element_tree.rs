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
use lumina::{Color, Radius, Style, View};

use super::ToolText;
use crate::layout::{hstack, label};
use crate::theme::{Space, TextTier, Theme};
use crate::widgets::TreeNode;

// =============================================================================
// Colors
// =============================================================================

/// The colours an element row draws its type badge and text hint in, from
/// the panel's theme. The label takes its row's text colour, which the tree
/// sets for the selected row and the rest alike.
#[derive(Debug, Clone, Copy)]
pub(super) struct RowColors {
    /// The type badge's text.
    badge_text: Color,
    /// The type badge's chip: a surface raised off the tree on every row,
    /// so its text reads the same on the selected row.
    badge_fill: Color,
    /// The quoted text hint on a row that isn't selected; on the selected
    /// row it takes the selection's text colour, as the label does.
    hint: Color,
}

impl RowColors {
    pub(super) fn from_theme(theme: &dyn Theme) -> Self {
        let c = theme.colors();
        Self {
            badge_text: c.text_secondary,
            badge_fill: c.surface_elevated,
            hint: c.text_secondary,
        }
    }
}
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
        if t.len() > 24 {
            format!("\"{}…\"", &t[..t.floor_char_boundary(24)])
        } else {
            format!("\"{}\"", t)
        }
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

/// Renders a single element tree row for the `tree_view` widget, in
/// `colors`; `selected` is whether the tree draws the row selected.
///
/// Layout: `[Badge] label  "text hint"`
pub(super) fn render_element_node(info: &ElementInfo, selected: bool, colors: RowColors) -> View {
    let mut children: Vec<View> = vec![
        View::new()
            .text(&info.type_badge)
            .tool_tier(TextTier::Footnote)
            .text_color(colors.badge_text)
            .style(
                Style::new()
                    .background(colors.badge_fill)
                    .corner_radius(Radius::Px(3.0))
                    .flex_shrink(0.0)
                    .padding_edges(
                        Space::Px(1.0),
                        Space::Px(4.0),
                        Space::Px(1.0),
                        Space::Px(4.0),
                    ),
            ),
    ];

    children.push(
        label(&info.display_label)
            .tool_tier(TextTier::Callout)
            .build()
            .with_style(|s| s.flex_shrink(0.0)),
    );

    if let Some(hint) = &info.text_hint {
        let hint = label(hint).tool_tier(TextTier::Caption);
        children.push(
            if selected {
                hint
            } else {
                hint.color(colors.hint)
            }
            .build()
            .with_style(|s| s.flex_shrink(0.0)),
        );
    }

    hstack(children)
        // Between sm and md: the badge needs to read as attached to its label
        // without touching it, and the scale has no step there.
        .gap(Space::Px(6.0))
        .align(lumina::AlignItems::Center)
        .build()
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

/// A search query in the forms the per-node test needs, prepared once so the
/// walk over the tree allocates only for the nodes it keeps.
struct SearchQuery {
    /// Lowercased, to compare against lazily-lowered text fields.
    lowered: String,
    /// The query read as a view id, when it is one.
    id: Option<u64>,
}

impl SearchQuery {
    fn new(query: &str) -> Self {
        Self {
            lowered: query.chars().flat_map(fold).collect(),
            // A `u64` prints without a sign or a leading zero, so a query not
            // already in that form matches no id however it parses.
            id: query
                .parse()
                .ok()
                .filter(|id: &u64| id.to_string() == query),
        }
    }

    fn matches(&self, info: &ElementInfo) -> bool {
        let text = |s: &str| contains_ignore_case(s, &self.lowered);
        text(&info.display_label)
            || text(&info.type_badge)
            || info.text_hint.as_deref().is_some_and(text)
            || info.role.as_deref().is_some_and(text)
            || self.id == Some(info.id)
    }
}

/// Lowercases one `char` for comparison, folding the two lowercase sigmas
/// together.
///
/// `str::to_lowercase` applies the final-sigma rule — a word-final `Σ` becomes
/// `ς`, not `σ` — and `char::to_lowercase`, seeing one char with no context,
/// cannot. Folding `ς` onto `σ` sidesteps the difference, and lets a search
/// for either sigma find the other.
fn fold(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase().map(|c| if c == 'ς' { 'σ' } else { c })
}

/// Whether `haystack` contains `needle` ignoring case, without allocating.
///
/// `needle` must already be [`fold`]ed. The haystack is folded lazily, one
/// `char` at a time, which agrees with lowercasing it up front over the
/// mappings that lengthen (`İ` → `i` + U+0307) as well as the ones that don't.
/// The single divergence is a needle starting partway inside such an
/// expansion: it has no char boundary in the haystack to anchor on.
///
/// Element labels, type badges and roles are overwhelmingly ASCII, and the
/// char-wise walk is several times slower than lowercasing into a scratch
/// `String` and searching that — measured, not assumed. So ASCII, where a
/// case mapping is one byte for one byte, takes a byte-wise path instead;
/// that one is the faster of the three.
fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        return contains_ignore_ascii_case(haystack.as_bytes(), needle.as_bytes());
    }
    haystack
        .char_indices()
        .any(|(offset, _)| starts_with_ignore_case(&haystack[offset..], needle))
}

/// Whether `haystack` contains the already-lowercased, non-empty `needle`,
/// both known to be ASCII.
fn contains_ignore_ascii_case(haystack: &[u8], needle: &[u8]) -> bool {
    let lower = needle[0];
    let upper = lower.to_ascii_uppercase();
    // Windowing yields nothing when the needle is the longer of the two, and
    // rejecting on the first byte keeps most windows from being compared.
    haystack.windows(needle.len()).any(|window| {
        (window[0] == lower || window[0] == upper) && window.eq_ignore_ascii_case(needle)
    })
}

/// Whether `haystack` folded begins with the already-folded `needle`.
fn starts_with_ignore_case(haystack: &str, needle: &str) -> bool {
    let mut folded = haystack.chars().flat_map(fold);
    needle.chars().all(|wanted| folded.next() == Some(wanted))
}

/// Filters tree nodes by a search query, preserving ancestor paths.
pub fn filter_nodes(nodes: &[TreeNode<ElementInfo>], query: &str) -> Vec<TreeNode<ElementInfo>> {
    let query = SearchQuery::new(query);
    nodes
        .iter()
        .filter_map(|node| filter_node(node, &query))
        .collect()
}

fn filter_node(node: &TreeNode<ElementInfo>, query: &SearchQuery) -> Option<TreeNode<ElementInfo>> {
    let info = &node.data;

    let filtered_children: Vec<TreeNode<ElementInfo>> = node
        .children
        .iter()
        .filter_map(|child| filter_node(child, query))
        .collect();

    if query.matches(info) || !filtered_children.is_empty() {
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

    #[test]
    fn filter_ignores_case_of_query_and_label() {
        let snap = sample_snapshot();
        let nodes = snapshot_to_nodes(&snap);
        let filtered = filter_nodes(&nodes, "SUBmit");
        assert_eq!(filtered[0].children.len(), 1);
        assert_eq!(filtered[0].children[0].data.display_label, "Submit");
    }

    #[test]
    fn filter_by_id_takes_the_whole_query() {
        let snap = sample_snapshot();
        let nodes = snapshot_to_nodes(&snap);

        let by_id = filter_nodes(&nodes, "1");
        assert_eq!(by_id[0].children.len(), 1);
        assert_eq!(by_id[0].children[0].id, 1);

        // An id match is equality, not a prefix, and "01" is not how 1 prints.
        assert!(filter_nodes(&nodes, "01").is_empty());
        assert!(filter_nodes(&nodes, "11").is_empty());
    }

    /// The fast path has to answer what lowercasing the haystack would answer,
    /// including where a lowercase mapping changes length.
    #[test]
    fn contains_ignore_case_agrees_with_lowercasing() {
        let cases = [
            ("Submit", "sub"),
            ("Submit", "MIT"),
            ("Submit", "submitted"),
            ("Submit", ""),
            ("", "x"),
            ("", ""),
            ("View(2) > child[0]", "child["),
            // Either side non-ASCII takes the char-wise path; both ASCII the
            // byte-wise one. The table has to cross that line in both
            // directions.
            ("Submit", "sü"),
            ("Grüße", "gru"),
            ("STRASSE", "strasse"),
            ("Grüße", "GRÜSSE"),
            ("ÅNGSTRÖM", "ngstr"),
            ("İstanbul", "istanbul"),
            ("İstanbul", "İST"),
            ("ΟΔΌΣ", "οδόσ"),
            ("ΟΔΌΣ", "οδός"),
            ("τέλος", "ΤΈΛΟΣ"),
        ];

        for (haystack, needle) in cases {
            let folded: String = needle.chars().flat_map(fold).collect();
            let expected = haystack
                .chars()
                .flat_map(fold)
                .collect::<String>()
                .contains(&folded);
            assert_eq!(
                contains_ignore_case(haystack, &folded),
                expected,
                "{haystack:?} contains {needle:?}"
            );
        }
    }

    #[test]
    fn folding_erases_the_final_sigma_distinction() {
        // `str::to_lowercase` would end this one in `ς`; a search for either
        // sigma has to find the word.
        let snap = WidgetSnapshot {
            text: Some("ΟΔΌΣ".into()),
            ..sample_snapshot()
        };
        let nodes = snapshot_to_nodes(&snap);
        assert_eq!(filter_nodes(&nodes, "οδός").len(), 1);
        assert_eq!(filter_nodes(&nodes, "οδόσ").len(), 1);
    }
}
