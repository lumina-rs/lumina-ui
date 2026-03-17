//! View-based tree view widget for hierarchical data.
//!
//! Provides a `tree_view()` function that renders a collapsible tree
//! of items with indentation, expand/collapse toggles, and selection.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{tree_view, TreeNode};
//!
//! let nodes = vec![
//!     TreeNode::new(0, "Root")
//!         .children(vec![
//!             TreeNode::leaf(1, "Child A"),
//!             TreeNode::new(2, "Child B")
//!                 .children(vec![
//!                     TreeNode::leaf(3, "Grandchild"),
//!                 ]),
//!         ]),
//! ];
//!
//! let view = tree_view(&nodes, |node, depth| {
//!     label(&node.label).build()
//! }).build();
//! ```

use std::collections::HashSet;

use lumina::{AlignItems, Color, CursorStyle, Signal, Style, StyleOverride, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::icons::WidgetIcons;
use crate::theme::{Theme, ThemeContext};
use crate::widgets::icon::{icon, IconSource};

// =============================================================================
// Tree Data Types
// =============================================================================

/// A node in the tree hierarchy.
#[derive(Debug, Clone)]
pub struct TreeNode<T: Clone> {
    /// Unique identifier for this node.
    pub id: u64,
    /// User data for this node.
    pub data: T,
    /// Child nodes.
    pub children: Vec<TreeNode<T>>,
}

impl<T: Clone> TreeNode<T> {
    /// Creates a new tree node with children.
    pub fn new(id: u64, data: T) -> Self {
        Self {
            id,
            data,
            children: Vec::new(),
        }
    }

    /// Creates a leaf node (no children).
    pub fn leaf(id: u64, data: T) -> Self {
        Self::new(id, data)
    }

    /// Sets the children of this node.
    pub fn children(mut self, children: Vec<TreeNode<T>>) -> Self {
        self.children = children;
        self
    }

    /// Returns true if this node has children.
    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct TreeThemeColors {
    text: Color,
    hover_bg: Color,
    selected_bg: Color,
    selected_text: Color,
    chevron_color: Color,

    item_height: f32,
    item_padding: f32,
    indent_width: f32,
    font_size: f32,
    item_radius: f32,
    highlight_inset: f32,

    // Platform abstractions
    spring_response: f32,
    spring_damping: f32,
}

impl TreeThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.list().debug_validate();
        let colors = theme.colors();
        let list = theme.list();
        let motion = theme.motion_profile();

        Self {
            text: colors.text,
            hover_bg: list.hover_background.unwrap_or(colors.hover_overlay),
            selected_bg: list.selected_background.unwrap_or(colors.primary),
            selected_text: list.selected_text.unwrap_or(Color::WHITE),
            chevron_color: colors.text_secondary,

            item_height: list.item_height,
            item_padding: list.item_padding,
            indent_width: 20.0,
            font_size: 14.0,
            item_radius: list.item_radius,
            highlight_inset: list.highlight_inset,

            spring_response: motion.spring_response,
            spring_damping: motion.spring_damping,
        }
    }
}

// =============================================================================
// Tree View Builder
// =============================================================================

/// A tree view builder that creates a `View` when finalized.
pub struct TreeView<T: Clone, F: Fn(&T, usize) -> View> {
    nodes: Vec<TreeNode<T>>,
    render_fn: F,
    label_fn: Option<Box<dyn Fn(&T) -> String>>,
    icon_fn: Option<Box<dyn Fn(&T, bool) -> Option<IconSource>>>,
    expanded: HashSet<u64>,
    expanded_signal: Option<Signal<HashSet<u64>>>,
    selected: Option<u64>,
    highlighted: Option<u64>,
    on_select: Option<Box<dyn Fn(u64) + 'static>>,
    colors: Option<TreeThemeColors>,
    widget_icons: Option<WidgetIcons>,
}

impl<T: Clone, F: Fn(&T, usize) -> View> TreeView<T, F> {
    fn new(nodes: Vec<TreeNode<T>>, render_fn: F) -> Self {
        // Expand root-level nodes by default
        let expanded: HashSet<u64> = nodes.iter().map(|n| n.id).collect();

        Self {
            nodes,
            render_fn,
            label_fn: None,
            icon_fn: None,
            expanded,
            expanded_signal: None,
            selected: None,
            highlighted: None,
            on_select: None,
            colors: None,
            widget_icons: None,
        }
    }

    /// Sets the theme for this tree view.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(TreeThemeColors::from_theme(theme));
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = Some(TreeThemeColors::from_theme(&*ThemeContext::current_dark()));
        self
    }

    /// Sets which nodes are expanded (static snapshot — not interactive).
    pub fn expanded(mut self, ids: HashSet<u64>) -> Self {
        self.expanded = ids;
        self
    }

    /// Sets which nodes are expanded via a Signal (enables interactive collapse/expand).
    pub fn expanded_signal(mut self, signal: Signal<HashSet<u64>>) -> Self {
        self.expanded = signal.get_untracked();
        self.expanded_signal = Some(signal);
        self
    }

    /// Sets the selected node.
    pub fn selected(mut self, id: u64) -> Self {
        self.selected = Some(id);
        self
    }

    /// Sets a highlighted node (e.g. hovered in an external view).
    ///
    /// Shows a subtle visual indicator distinct from the selection highlight.
    /// Used by the inspector panel to show which element is under the mouse
    /// in the application.
    pub fn highlighted(mut self, id: u64) -> Self {
        self.highlighted = Some(id);
        self
    }

    /// Sets the callback when a node row is clicked.
    pub fn on_select(mut self, handler: impl Fn(u64) + 'static) -> Self {
        self.on_select = Some(Box::new(handler));
        self
    }

    /// Sets a function that provides a11y labels from node data.
    ///
    /// By default, tree items use `"Tree item {id}"` as their label.
    /// This method provides meaningful labels derived from the actual data.
    pub fn a11y_label(mut self, label_fn: impl Fn(&T) -> String + 'static) -> Self {
        self.label_fn = Some(Box::new(label_fn));
        self
    }

    /// Sets a function that provides an icon for each node.
    ///
    /// The function receives the node data and whether the node has children,
    /// returning an optional [`IconSource`] to display before the node content.
    ///
    /// # Example
    ///
    /// ```ignore
    /// tree_view(&nodes, render_fn)
    ///     .node_icon(|_data, has_children| {
    ///         if has_children {
    ///             Some(IconSource::glyph('\u{1F4C1}')) // 📁
    ///         } else {
    ///             Some(IconSource::glyph('\u{1F4C4}')) // 📄
    ///         }
    ///     })
    ///     .build();
    /// ```
    pub fn node_icon(mut self, icon_fn: impl Fn(&T, bool) -> Option<IconSource> + 'static) -> Self {
        self.icon_fn = Some(Box::new(icon_fn));
        self
    }

    /// Sets pre-loaded SVG icons for widget chrome (disclosure arrows).
    pub fn icons(mut self, icons: WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }

    /// Builds the tree view `View`.
    pub fn build(self) -> View {
        let default_theme = ThemeContext::current_theme();
        let colors = self.colors.unwrap_or_else(||
            TreeThemeColors::from_theme(&*default_theme)
        );
        let widget_icons = self.widget_icons.or_else(|| default_theme.widget_icons());

        let expanded_signal = self.expanded_signal;
        let on_select: Option<std::rc::Rc<dyn Fn(u64)>> =
            self.on_select.map(|f| std::rc::Rc::from(f));
        let label_fn: Option<std::rc::Rc<dyn Fn(&T) -> String>> =
            self.label_fn.map(|f| std::rc::Rc::from(f));
        let icon_fn: Option<std::rc::Rc<dyn Fn(&T, bool) -> Option<IconSource>>> =
            self.icon_fn.map(|f| std::rc::Rc::from(f));

        let mut rows: Vec<View> = Vec::new();
        Self::flatten_nodes(
            &self.nodes,
            0,
            &self.expanded,
            self.selected,
            self.highlighted,
            &colors,
            &self.render_fn,
            &label_fn,
            &icon_fn,
            &expanded_signal,
            &on_select,
            widget_icons,
            &mut rows,
        );

        let container_style = Style::new().column();

        #[cfg(feature = "a11y")]
        let container = View::new()
            .style(container_style)
            .children(rows)
            .role(Role::Tree);

        #[cfg(not(feature = "a11y"))]
        let container = View::new()
            .style(container_style)
            .children(rows);

        container
    }

    #[allow(clippy::too_many_arguments)]
    fn flatten_nodes(
        nodes: &[TreeNode<T>],
        depth: usize,
        expanded: &HashSet<u64>,
        selected: Option<u64>,
        highlighted: Option<u64>,
        colors: &TreeThemeColors,
        render_fn: &F,
        label_fn: &Option<std::rc::Rc<dyn Fn(&T) -> String>>,
        icon_fn: &Option<std::rc::Rc<dyn Fn(&T, bool) -> Option<IconSource>>>,
        expanded_signal: &Option<Signal<HashSet<u64>>>,
        on_select: &Option<std::rc::Rc<dyn Fn(u64)>>,
        widget_icons: Option<WidgetIcons>,
        rows: &mut Vec<View>,
    ) {
        for node in nodes {
            let is_selected = selected == Some(node.id);
            let is_highlighted = highlighted == Some(node.id) && !is_selected;
            let is_expanded = expanded.contains(&node.id);
            let has_children = node.has_children();

            rows.push(Self::build_row(
                node, depth, is_selected, is_highlighted, is_expanded, has_children,
                colors, render_fn, label_fn, icon_fn, expanded_signal, on_select, widget_icons,
            ));

            if has_children && is_expanded {
                Self::flatten_nodes(
                    &node.children, depth + 1, expanded, selected, highlighted,
                    colors, render_fn, label_fn, icon_fn, expanded_signal, on_select, widget_icons, rows,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_row(
        node: &TreeNode<T>,
        depth: usize,
        is_selected: bool,
        is_highlighted: bool,
        is_expanded: bool,
        has_children: bool,
        tc: &TreeThemeColors,
        render_fn: &F,
        label_fn: &Option<std::rc::Rc<dyn Fn(&T) -> String>>,
        icon_fn: &Option<std::rc::Rc<dyn Fn(&T, bool) -> Option<IconSource>>>,
        expanded_signal: &Option<Signal<HashSet<u64>>>,
        on_select: &Option<std::rc::Rc<dyn Fn(u64)>>,
        widget_icons: Option<WidgetIcons>,
    ) -> View {
        let indent = depth as f32 * tc.indent_width;

        // Chevron/expand toggle (SVG disclosure arrows when available, glyph fallback)
        let chevron = if has_children {
            let source = match widget_icons {
                Some(icons) if is_expanded => IconSource::Texture(icons.disclosure_down),
                Some(icons) => IconSource::Texture(icons.disclosure_right),
                None if is_expanded => IconSource::glyph('\u{25BE}'), // ▾ fallback
                None => IconSource::glyph('\u{25B8}'), // ▸ fallback
            };
            icon(source)
                .size(tc.font_size)
                .color(tc.chevron_color)
                .build()
                .with_style(|s| s.width(16.0).pointer_events(false))
        } else {
            View::new()
                .style(Style::new().width(16.0).pointer_events(false))
        };

        // Node icon (optional, between chevron and content)
        let node_icon_view = icon_fn.as_ref().and_then(|f| {
            f(&node.data, has_children).map(|source| {
                let color = if is_selected { tc.selected_text } else { tc.text };
                icon(source)
                    .size(tc.font_size)
                    .color(color)
                    .build()
                    .with_style(|s| s.pointer_events(false))
            })
        });

        // User content wrapped so pointer passes through to row for hover/click
        let content_inner = render_fn(&node.data, depth);
        let content = View::new()
            .style(Style::new().pointer_events(false).flex_grow(1.0))
            .child(content_inner);

        // Row background
        let (bg, _text_color) = if is_selected {
            (tc.selected_bg, tc.selected_text)
        } else if is_highlighted {
            (tc.hover_bg, tc.text)
        } else {
            (Color::TRANSPARENT, tc.text)
        };

        let inset = tc.highlight_inset;
        let row_style = Style::new()
            .row()
            .height(tc.item_height)
            .align(AlignItems::Center)
            .corner_radius(tc.item_radius)
            .margin_left(inset)
            .margin_right(inset)
            .padding_left(tc.item_padding + indent - inset)
            .padding_right(tc.item_padding - inset)
            .gap(4.0)
            .background(bg)
            .cursor(CursorStyle::Pointer);

        let mut row_children = vec![chevron];
        if let Some(icon_view) = node_icon_view {
            row_children.push(icon_view);
        }
        row_children.push(content);

        let mut row = View::new()
            .style(row_style)
            .children(row_children)
            .focusable(true)
            .tab_index(-1);

        // Hover/press (only if not selected — highlighted rows already show hover_bg)
        if !is_selected && !is_highlighted {
            row = row
                .hover_style(StyleOverride::new().background(tc.hover_bg))
                .transition(Transition::response(tc.spring_response, tc.spring_damping));
        }

        // Click handler: toggle expand and/or select
        let node_id = node.id;
        let exp_sig = expanded_signal.clone();
        let sel_handler = on_select.clone();
        if exp_sig.is_some() || sel_handler.is_some() {
            row = row.on_click(move || {
                if has_children {
                    if let Some(ref sig) = exp_sig {
                        sig.update(|set| {
                            if set.contains(&node_id) {
                                set.remove(&node_id);
                            } else {
                                set.insert(node_id);
                            }
                        });
                    }
                }
                if let Some(ref handler) = sel_handler {
                    handler(node_id);
                }
            });
        }

        // Accessibility — use label_fn for meaningful labels, fall back to id
        #[cfg(feature = "a11y")]
        {
            let a11y_label = if let Some(lf) = label_fn {
                lf(&node.data)
            } else {
                format!("Tree item {}", node.id)
            };
            row = row
                .role(Role::TreeItem)
                .label(&a11y_label);
        }

        row
    }
}

impl<T: Clone, F: Fn(&T, usize) -> View> From<TreeView<T, F>> for View {
    fn from(tree: TreeView<T, F>) -> Self {
        tree.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a tree view with the given nodes and render function.
///
/// The render function receives the node data and depth level,
/// returning a `View` for the node's content area.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::{tree_view, TreeNode};
/// use lumina_ui::layout::label;
///
/// let nodes = vec![
///     TreeNode::new(0, "Root".to_string())
///         .children(vec![
///             TreeNode::leaf(1, "Child".to_string()),
///         ]),
/// ];
///
/// let view = tree_view(&nodes, |data, _depth| {
///     label(data).build()
/// }).build();
/// ```
pub fn tree_view<T: Clone, F: Fn(&T, usize) -> View>(
    nodes: &[TreeNode<T>],
    render_fn: F,
) -> TreeView<T, F> {
    TreeView::new(nodes.to_vec(), render_fn)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    fn sample_tree() -> Vec<TreeNode<String>> {
        vec![
            TreeNode::new(0, "Root".to_string()).children(vec![
                TreeNode::leaf(1, "Child A".to_string()),
                TreeNode::new(2, "Child B".to_string()).children(vec![
                    TreeNode::leaf(3, "Grandchild".to_string()),
                ]),
            ]),
        ]
    }

    fn render_label(data: &String, _depth: usize) -> View {
        View::new().text(data).text_color(Color::BLACK)
    }

    #[test]
    fn tree_creates_view() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label).build();
        let _ = view.id();
    }

    #[test]
    fn tree_with_selection() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label)
            .selected(1)
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_with_custom_expanded() {
        let nodes = sample_tree();
        let mut expanded = HashSet::new();
        expanded.insert(0);
        // Don't expand node 2, so grandchild should not be visible
        let view = tree_view(&nodes, render_label)
            .expanded(expanded)
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_dark_theme() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label)
            .dark()
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_with_theme() {
        let nodes = sample_tree();
        let obsidian = ObsidianTheme::new();
        let view = tree_view(&nodes, render_label)
            .theme(&obsidian)
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_node_constructors() {
        let leaf = TreeNode::leaf(1, "leaf".to_string());
        assert!(!leaf.has_children());

        let branch = TreeNode::new(2, "branch".to_string())
            .children(vec![TreeNode::leaf(3, "child".to_string())]);
        assert!(branch.has_children());
    }

    #[test]
    fn tree_empty() {
        let nodes: Vec<TreeNode<String>> = vec![];
        let view = tree_view(&nodes, render_label).build();
        let _ = view.id();
    }

    #[test]
    fn tree_flat_list() {
        let nodes = vec![
            TreeNode::leaf(0, "A".to_string()),
            TreeNode::leaf(1, "B".to_string()),
            TreeNode::leaf(2, "C".to_string()),
        ];
        let view = tree_view(&nodes, render_label).build();
        let _ = view.id();
    }

    #[test]
    fn tree_with_a11y_label() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label)
            .a11y_label(|data| data.clone())
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_with_node_icon() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label)
            .node_icon(|_data, has_children| {
                if has_children {
                    Some(IconSource::glyph('\u{1F4C1}'))
                } else {
                    Some(IconSource::glyph('\u{1F4C4}'))
                }
            })
            .build();
        let _ = view.id();
    }
}
