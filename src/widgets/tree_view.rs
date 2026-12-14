//! View-based tree view widget for hierarchical data.
//!
//! Provides a `tree_view()` function that renders a collapsible tree
//! of items with indentation, expand/collapse toggles, and selection.
//!
//! Supports **virtualization** for large trees: when `viewport_height()` is set,
//! only visible rows are rendered. A tree with 10,000 expanded nodes but 30
//! visible creates only 30 Views.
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
//! let view = tree_view(&nodes, |node, _depth, _selected| {
//!     label(&node.label).build()
//! }).build();
//! ```
//!
//! # Virtualized Example
//!
//! ```ignore
//! use lumina_ui::widgets::{tree_view, TreeNode, ScrollState};
//! use lumina::Signal;
//!
//! let scroll = Signal::new(ScrollState::new());
//!
//! let view = tree_view(&nodes, |data, _depth, _selected| {
//!     label(data).build()
//! })
//! .viewport_height(400.0)
//! .scroll(&scroll)
//! .build();
//! ```

use std::collections::HashSet;
use std::ops::Range;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, Overflow, PointerEvent, Position, Radius,
    SharedViewPool, Signal, Space, Style, StyleOverride, View,
};

use lumina::Role;

use crate::icons::WidgetIcons;
use crate::scroll_registry::ScrollContainer;
use crate::theme::{ScrollOverscroll, TextMetrics, TextTier, Theme, ThemeContext};
use crate::widgets::icon::{IconSource, icon};
use crate::widgets::scroll_controller::{ScrollAxis, ScrollController, ScrollState};
use crate::widgets::scrollbar::{ScrollbarConfig, ScrollbarState, bar_build_state, scrollbar_view};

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
    font: TextMetrics,
    item_radius: f32,
    highlight_inset: f32,
    // Platform abstractions
}

impl TreeThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.list().debug_validate();
        let colors = theme.colors();
        let list = theme.list();

        Self {
            text: colors.text,
            hover_bg: list.hover_background.unwrap_or(colors.hover_overlay),
            selected_bg: list.selected_background.unwrap_or(colors.primary),
            selected_text: list.selected_text.unwrap_or(Color::WHITE),
            chevron_color: colors.text_secondary,

            item_height: list.item_height,
            item_padding: list.item_padding,
            indent_width: 20.0,
            font: theme.text_style(TextTier::Body),
            item_radius: list.item_radius,
            highlight_inset: list.highlight_inset,
        }
    }
}

// =============================================================================
// Flattened Node Metadata (for virtualization)
// =============================================================================

/// Lightweight metadata for a flattened tree node.
/// Holds an index into the original node list rather than cloning data.
struct FlatNode {
    /// Index path to locate the node in the tree (avoids cloning).
    node_id: u64,
    depth: usize,
    is_expanded: bool,
    has_children: bool,
}

/// Flattens expanded nodes into a linear metadata list.
/// O(expanded nodes), no View allocation.
fn flatten_metadata<T: Clone>(
    nodes: &[TreeNode<T>],
    depth: usize,
    expanded: &HashSet<u64>,
    out: &mut Vec<FlatNode>,
) {
    for node in nodes {
        let has_children = node.has_children();
        let is_expanded = expanded.contains(&node.id);
        out.push(FlatNode {
            node_id: node.id,
            depth,
            is_expanded,
            has_children,
        });
        if has_children && is_expanded {
            flatten_metadata(&node.children, depth + 1, expanded, out);
        }
    }
}

/// Finds a node by ID in the tree. Returns a reference to the node.
fn find_node<T: Clone>(nodes: &[TreeNode<T>], id: u64) -> Option<&TreeNode<T>> {
    for node in nodes {
        if node.id == id {
            return Some(node);
        }
        if let Some(found) = find_node(&node.children, id) {
            return Some(found);
        }
    }
    None
}

// =============================================================================
// Tree View Builder
// =============================================================================

/// A tree view builder that creates a `View` when finalized.
///
/// When `viewport_height` is set, the tree uses **virtualization**: only visible
/// rows are rendered, enabling efficient display of trees with thousands of nodes.
pub struct TreeView<T: Clone, F: Fn(&T, usize, bool) -> View> {
    nodes: Vec<TreeNode<T>>,
    render_fn: F,
    label_fn: Option<Box<dyn Fn(&T) -> String>>,
    icon_fn: Option<Box<dyn Fn(&T, bool) -> Option<IconSource>>>,
    trailing_actions_fn: Option<Box<dyn Fn(&T, usize, bool) -> Vec<View>>>,
    expanded: HashSet<u64>,
    expanded_signal: Option<Signal<HashSet<u64>>>,
    selected: Option<u64>,
    highlighted: Option<u64>,
    on_select: Option<Box<dyn Fn(u64) + 'static>>,
    on_context_menu: Option<Box<dyn Fn(u64, &PointerEvent) -> EventResult + 'static>>,
    colors: Option<TreeThemeColors>,
    widget_icons: Option<WidgetIcons>,
    indent_width_override: Option<f32>,
    horizontal_overflow: bool,

    // Virtualization fields
    viewport_height: Option<f32>,
    scroll: Option<Signal<ScrollState>>,
    scrollbar: Option<Signal<ScrollbarState>>,
    scrollbar_config: ScrollbarConfig,
    show_scrollbar: bool,
    pool: Option<SharedViewPool>,
}

impl<T: Clone, F: Fn(&T, usize, bool) -> View> TreeView<T, F> {
    fn new(nodes: Vec<TreeNode<T>>, render_fn: F) -> Self {
        // Expand root-level nodes by default
        let expanded: HashSet<u64> = nodes.iter().map(|n| n.id).collect();

        Self {
            nodes,
            render_fn,
            label_fn: None,
            icon_fn: None,
            trailing_actions_fn: None,
            expanded,
            expanded_signal: None,
            selected: None,
            highlighted: None,
            on_select: None,
            on_context_menu: None,
            colors: None,
            widget_icons: None,
            indent_width_override: None,
            horizontal_overflow: false,

            viewport_height: None,
            scroll: None,
            scrollbar: None,
            scrollbar_config: ScrollbarConfig::default(),
            show_scrollbar: true,
            pool: None,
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
    ///
    /// This subscribes the surrounding build [`Effect`](lumina::Effect) to the
    /// signal so that mutations made by row click handlers (`update` of the
    /// expanded set) trigger a rebuild. Without that subscription, clicking the
    /// same row twice would be invisible: the click handler also calls
    /// `on_select`, which only triggers a rebuild on the *first* click (when
    /// the selection changes); the toggle on subsequent clicks would be lost.
    pub fn expanded_signal(mut self, signal: Signal<HashSet<u64>>) -> Self {
        self.expanded = signal.get();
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

    /// Sets the callback fired when a node row is right-clicked.
    ///
    /// The handler receives the node's `u64` ID and the raw [`PointerEvent`]
    /// so callers can position a context menu at the click location (via
    /// `event.x` / `event.y` in window coordinates). Return
    /// [`EventResult::Consume`] to suppress default handling, or
    /// [`EventResult::Propagate`] to let the event bubble.
    ///
    /// Unlike `on_select`, right-click does **not** change the selection —
    /// that's the caller's responsibility (e.g., select the right-clicked
    /// node if it isn't already in the selection, mirroring the typical
    /// canvas / file-tree pattern).
    pub fn on_context_menu(
        mut self,
        handler: impl Fn(u64, &PointerEvent) -> EventResult + 'static,
    ) -> Self {
        self.on_context_menu = Some(Box::new(handler));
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
    ///             Some(IconSource::glyph('\u{1F4C1}')) // folder
    ///         } else {
    ///             Some(IconSource::glyph('\u{1F4C4}')) // document
    ///         }
    ///     })
    ///     .build();
    /// ```
    pub fn node_icon(mut self, icon_fn: impl Fn(&T, bool) -> Option<IconSource> + 'static) -> Self {
        self.icon_fn = Some(Box::new(icon_fn));
        self
    }

    /// Sets a function that provides trailing action views for each row.
    ///
    /// Actions are rendered right-aligned after the node content and receive
    /// pointer events normally — clicks on action views do not trigger the
    /// row's `on_select` handler. The function receives the node data and
    /// depth, returning a `Vec<View>` of action views (empty = no actions).
    ///
    /// # Example
    ///
    /// ```ignore
    /// tree_view(&nodes, render_fn)
    ///     .trailing_actions(|data, _depth, _selected| vec![
    ///         icon_button(eye_icon, "Toggle visibility").build(),
    ///         icon_button(lock_icon, "Toggle lock").build(),
    ///     ])
    ///     .build();
    /// ```
    pub fn trailing_actions(
        mut self,
        actions_fn: impl Fn(&T, usize, bool) -> Vec<View> + 'static,
    ) -> Self {
        self.trailing_actions_fn = Some(Box::new(actions_fn));
        self
    }

    /// Sets pre-loaded SVG icons for widget chrome (disclosure arrows).
    pub fn icons(mut self, icons: WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }

    /// Overrides the per-depth indentation width (default: 20.0px).
    ///
    /// Compact sidebars (like a Layers inspector) typically use 12.0px so
    /// deeply nested trees stay readable without consuming the panel width.
    pub fn indent_width(mut self, width: f32) -> Self {
        self.indent_width_override = Some(width.max(0.0));
        self
    }

    /// Allows rows to expand beyond the viewport width instead of clipping
    /// their content to 100%, so a parent `scroll_view` with `ScrollAxis::Both`
    /// can scroll horizontally across deeply nested or long layer names.
    ///
    /// Rows still stretch to at least 100% of the viewport width when all
    /// content fits. Defaults to `false`.
    pub fn horizontal_overflow(mut self, allow: bool) -> Self {
        self.horizontal_overflow = allow;
        self
    }

    /// Sets the viewport height, enabling virtualization.
    ///
    /// When set, only rows visible within this height are rendered.
    /// A tree with 10,000 expanded nodes but viewport for 30 rows
    /// creates only ~30 Views instead of 10,000.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = Some(height);
        self
    }

    /// Sets the scroll state signal for virtualized scrolling.
    ///
    /// Required for interactive scrolling when `viewport_height` is set.
    /// The signal drives momentum physics and scroll offset.
    pub fn scroll(mut self, state: &Signal<ScrollState>) -> Self {
        self.scroll = Some(state.clone());
        self
    }

    /// Sets the scrollbar state signal for scrollbar visibility animation.
    pub fn scrollbar(mut self, state: &Signal<ScrollbarState>) -> Self {
        self.scrollbar = Some(state.clone());
        self
    }

    /// Sets the scrollbar configuration.
    pub fn scrollbar_config(mut self, config: ScrollbarConfig) -> Self {
        self.scrollbar_config = config;
        self
    }

    /// Hides the scrollbar.
    pub fn hide_scrollbar(mut self) -> Self {
        self.show_scrollbar = false;
        self
    }

    /// Binds a view pool for recycling row view allocations.
    ///
    /// When set, the tree view acquires row views from the pool instead of
    /// allocating fresh ones each frame. Particularly beneficial for large
    /// trees where expand/collapse causes many rows to churn.
    pub fn pool(mut self, pool: SharedViewPool) -> Self {
        self.pool = Some(pool);
        self
    }

    /// Configures scrolling from a [`ScrollController`].
    ///
    /// This sets viewport height, scroll state, and scrollbar signals from
    /// the controller in one call — the same pattern as `list_view().controller()`.
    pub fn controller(mut self, controller: &ScrollController) -> Self {
        self.viewport_height = Some(controller.viewport_height());
        self.scroll = Some(controller.scroll_signal().clone());
        self.scrollbar = Some(controller.scrollbar_signal().clone());
        self
    }

    /// Builds the tree view `View`.
    pub fn build(mut self) -> View {
        let default_theme = ThemeContext::current_theme();
        let mut colors = self
            .colors
            .take()
            .unwrap_or_else(|| TreeThemeColors::from_theme(&*default_theme));
        if let Some(indent) = self.indent_width_override {
            colors.indent_width = indent;
        }
        let widget_icons = self
            .widget_icons
            .take()
            .or_else(|| default_theme.widget_icons());

        if self.viewport_height.is_some() {
            self.build_virtualized(colors, widget_icons)
        } else {
            self.build_non_virtualized(colors, widget_icons)
        }
    }

    /// Non-virtualized path: renders all expanded rows (original behavior).
    fn build_non_virtualized(
        self,
        colors: TreeThemeColors,
        widget_icons: Option<WidgetIcons>,
    ) -> View {
        let expanded_signal = self.expanded_signal;
        let on_select: Option<std::rc::Rc<dyn Fn(u64)>> = self.on_select.map(std::rc::Rc::from);
        let on_context_menu: Option<std::rc::Rc<dyn Fn(u64, &PointerEvent) -> EventResult>> =
            self.on_context_menu.map(|f| std::rc::Rc::from(f));
        let label_fn: Option<std::rc::Rc<dyn Fn(&T) -> String>> =
            self.label_fn.map(|f| std::rc::Rc::from(f));
        let icon_fn: Option<std::rc::Rc<dyn Fn(&T, bool) -> Option<IconSource>>> =
            self.icon_fn.map(|f| std::rc::Rc::from(f));
        let trailing_actions_fn: Option<std::rc::Rc<dyn Fn(&T, usize, bool) -> Vec<View>>> =
            self.trailing_actions_fn.map(|f| std::rc::Rc::from(f));

        let horizontal_overflow = self.horizontal_overflow;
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
            &trailing_actions_fn,
            &expanded_signal,
            &on_select,
            &on_context_menu,
            widget_icons,
            horizontal_overflow,
            &mut rows,
            &self.pool,
        );

        let mut container_style = Style::new().column().gap(Space::Px(0.0));
        if horizontal_overflow {
            container_style.min_width = lumina::Dimension::Percent(100.0);
            container_style = container_style.flex_shrink(0.0);
        } else {
            container_style = container_style.width_percent(100.0);
        }

        View::new()
            .style(container_style)
            .children(rows)
            .role(Role::Tree)
            .label("Tree")
    }

    /// Virtualized path: only renders rows visible in the viewport.
    fn build_virtualized(self, colors: TreeThemeColors, widget_icons: Option<WidgetIcons>) -> View {
        let viewport_height = self.viewport_height.unwrap_or(300.0);
        let item_height = colors.item_height;

        // Phase 1: Flatten expanded nodes into lightweight metadata
        let mut flat: Vec<FlatNode> = Vec::new();
        flatten_metadata(&self.nodes, 0, &self.expanded, &mut flat);
        let total_expanded = flat.len();

        // Phase 2: Compute visible range
        let scroll_offset = self
            .scroll
            .as_ref()
            .map(|s| s.get().offset())
            .unwrap_or(0.0);
        let visible = visible_range(scroll_offset, item_height, viewport_height, total_expanded);

        tracing::debug!(
            total_expanded = total_expanded,
            visible = visible.end - visible.start,
            first_visible = visible.start,
            "tree view virtualization"
        );

        // Phase 3: Build Views only for visible rows
        let expanded_signal = self.expanded_signal;
        let on_select: Option<std::rc::Rc<dyn Fn(u64)>> = self.on_select.map(std::rc::Rc::from);
        let on_context_menu: Option<std::rc::Rc<dyn Fn(u64, &PointerEvent) -> EventResult>> =
            self.on_context_menu.map(|f| std::rc::Rc::from(f));
        let label_fn: Option<std::rc::Rc<dyn Fn(&T) -> String>> =
            self.label_fn.map(|f| std::rc::Rc::from(f));
        let icon_fn: Option<std::rc::Rc<dyn Fn(&T, bool) -> Option<IconSource>>> =
            self.icon_fn.map(|f| std::rc::Rc::from(f));
        let trailing_actions_fn: Option<std::rc::Rc<dyn Fn(&T, usize, bool) -> Vec<View>>> =
            self.trailing_actions_fn.map(|f| std::rc::Rc::from(f));

        let items: Vec<View> = flat[visible.clone()]
            .iter()
            .enumerate()
            .map(|(vi, flat_node)| {
                let global_index = visible.start + vi;
                let y_offset = global_index as f32 * item_height - scroll_offset;

                // `flat` is produced by flattening `self.nodes`, so every
                // FlatNode's id resolves back to a node in the same tree.
                #[allow(clippy::expect_used)]
                let node = find_node(&self.nodes, flat_node.node_id)
                    .expect("FlatNode ID must exist in tree");

                let is_selected = self.selected == Some(flat_node.node_id);
                let is_highlighted = self.highlighted == Some(flat_node.node_id) && !is_selected;

                let mut row = Self::build_row(
                    node,
                    flat_node.depth,
                    is_selected,
                    is_highlighted,
                    flat_node.is_expanded,
                    flat_node.has_children,
                    &colors,
                    &self.render_fn,
                    &label_fn,
                    &icon_fn,
                    &trailing_actions_fn,
                    &expanded_signal,
                    &on_select,
                    &on_context_menu,
                    widget_icons,
                    false,
                    &self.pool,
                );

                // Override style to use absolute positioning
                row = row
                    .key(format!("tree-{}", flat_node.node_id))
                    .with_style(|s| {
                        s.position(Position::Absolute)
                            .top(y_offset)
                            .left(0.0)
                            .right(0.0)
                    });

                row
            })
            .collect();

        // Phase 4: Build scroll container
        let content_height = total_expanded as f32 * item_height;

        // Scrollbar space
        let scrollbar_space = if self.show_scrollbar {
            self.scrollbar_config.width + self.scrollbar_config.padding * 2.0
        } else {
            0.0
        };

        // Inner container holds absolutely-positioned visible items
        let inner = View::new()
            .style(
                Style::new()
                    .position(Position::Relative)
                    .width_percent(100.0)
                    .height(viewport_height),
            )
            .children(items);

        // Scroll viewport — clips to viewport bounds
        let outer_style = Style::new()
            .position(Position::Absolute)
            .left(0.0)
            .right(scrollbar_space)
            .height(viewport_height)
            .overflow(Overflow::Hidden);

        let mut scroll_viewport = View::new()
            .key("tree-scroll-viewport")
            .style(outer_style)
            .child(inner);

        // Wire scroll handler
        if let Some(ref scroll_sig) = self.scroll {
            // Ensure scroll state has correct bounds and clamped overscroll
            {
                let mut state = scroll_sig.get();
                state.set_overscroll_mode(ScrollOverscroll::Clamp);
                state.set_vertical_bounds(content_height, viewport_height);
                scroll_sig.set(state);
            }

            let sig = scroll_sig.clone();
            scroll_viewport = scroll_viewport.on_scroll(move |event| {
                let mut state = sig.get();
                state.set_vertical_bounds(content_height, viewport_height);
                // Pinned at the end this event pushes toward, the tree
                // declines: the gesture goes to the scroller or pan above it.
                if !state.can_consume_vertical(event) {
                    return EventResult::Propagate;
                }
                state.apply_event_vertical(event);
                sig.set(state);
                EventResult::Consume
            });
        }

        // Scrollbar
        let bar = bar_build_state(self.scrollbar.as_ref());

        // Rows are positioned at build, so only the thumb is runner-driven.
        let scrollbar = if self.show_scrollbar && content_height > viewport_height {
            scrollbar_view(
                content_height,
                viewport_height,
                bar,
                &self.scrollbar_config,
                self.scroll.clone(),
                self.scrollbar.clone(),
                Some("tree"),
            )
            .map(|parts| {
                if let Some(scroll_signal) = &self.scroll {
                    let controller = ScrollController::from_signals(
                        scroll_signal,
                        self.scrollbar.as_ref(),
                        None,
                        ScrollAxis::Vertical,
                    );
                    crate::scroll_registry::register_scroll_container(
                        ScrollContainer::new("tree-scroll-viewport", &controller)
                            .extent(None)
                            .thumb(parts.thumb)
                            .fade(parts.fade),
                    );
                }
                parts.view
            })
        } else {
            None
        };

        // Wrapper with relative positioning context
        let mut wrapper_children = vec![scroll_viewport];
        if let Some(sb) = scrollbar {
            wrapper_children.push(sb);
        }

        let wrapper = View::new()
            .key("tree-scroll-container")
            .style(
                Style::new()
                    .width_percent(100.0)
                    .height(viewport_height)
                    .position(Position::Relative),
            )
            .children(wrapper_children);

        wrapper.role(Role::Tree).label("Tree")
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
        trailing_actions_fn: &Option<std::rc::Rc<dyn Fn(&T, usize, bool) -> Vec<View>>>,
        expanded_signal: &Option<Signal<HashSet<u64>>>,
        on_select: &Option<std::rc::Rc<dyn Fn(u64)>>,
        on_context_menu: &Option<std::rc::Rc<dyn Fn(u64, &PointerEvent) -> EventResult>>,
        widget_icons: Option<WidgetIcons>,
        horizontal_overflow: bool,
        rows: &mut Vec<View>,
        pool: &Option<SharedViewPool>,
    ) {
        for node in nodes {
            let is_selected = selected == Some(node.id);
            let is_highlighted = highlighted == Some(node.id) && !is_selected;
            let is_expanded = expanded.contains(&node.id);
            let has_children = node.has_children();

            rows.push(Self::build_row(
                node,
                depth,
                is_selected,
                is_highlighted,
                is_expanded,
                has_children,
                colors,
                render_fn,
                label_fn,
                icon_fn,
                trailing_actions_fn,
                expanded_signal,
                on_select,
                on_context_menu,
                widget_icons,
                horizontal_overflow,
                pool,
            ));

            if has_children && is_expanded {
                Self::flatten_nodes(
                    &node.children,
                    depth + 1,
                    expanded,
                    selected,
                    highlighted,
                    colors,
                    render_fn,
                    label_fn,
                    icon_fn,
                    trailing_actions_fn,
                    expanded_signal,
                    on_select,
                    on_context_menu,
                    widget_icons,
                    horizontal_overflow,
                    rows,
                    pool,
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
        trailing_actions_fn: &Option<std::rc::Rc<dyn Fn(&T, usize, bool) -> Vec<View>>>,
        expanded_signal: &Option<Signal<HashSet<u64>>>,
        on_select: &Option<std::rc::Rc<dyn Fn(u64)>>,
        on_context_menu: &Option<std::rc::Rc<dyn Fn(u64, &PointerEvent) -> EventResult>>,
        widget_icons: Option<WidgetIcons>,
        horizontal_overflow: bool,
        pool: &Option<SharedViewPool>,
    ) -> View {
        let indent = depth as f32 * tc.indent_width;
        let text = if is_selected {
            tc.selected_text
        } else {
            tc.text
        };

        // Chevron/expand toggle — rotates a single right-pointing arrow 90°
        // when expanded via cross-rebuild base-style transition.
        let chevron = if has_children {
            let source = match widget_icons {
                Some(icons) => icons.disclosure_right,
                None => IconSource::glyph('\u{25B8}'), // ▸ fallback
            };
            icon(source)
                .size(tc.font.size)
                .color(tc.chevron_color)
                .build()
                .key(format!("tree-chevron-{}", node.id))
                .with_style(|s| {
                    s.width(16.0)
                        .flex_shrink(0.0)
                        .pointer_events(false)
                        .rotate_degrees(if is_expanded { 90.0 } else { 0.0 })
                })
                .animate_style_changes()
        } else {
            View::new().style(
                Style::new()
                    .width(16.0)
                    .flex_shrink(0.0)
                    .pointer_events(false),
            )
        };

        // Node icon: custom icon_fn takes priority, then default folder/document from WidgetIcons
        let icon_source = if let Some(f) = icon_fn.as_ref() {
            f(&node.data, has_children)
        } else {
            widget_icons.map(|icons| {
                if has_children {
                    if is_expanded {
                        icons.folder_open
                    } else {
                        icons.folder
                    }
                } else {
                    icons.document
                }
            })
        };
        let node_icon_view = icon_source.map(|source| {
            icon(source)
                .size(tc.font.size)
                .color(text)
                .build()
                .with_style(|s| s.flex_shrink(0.0).pointer_events(false))
        });

        // User content wrapped so pointer passes through to row for hover/click.
        // Unless horizontal overflow is enabled, `min_width(0.0)` and
        // `overflow(Hidden)` let a truncating child shrink to the remaining
        // width instead of pushing trailing actions off-row.
        let content_inner = render_fn(&node.data, depth, is_selected);
        let mut content_style = Style::new().pointer_events(false).flex_grow(1.0);
        if horizontal_overflow {
            content_style = content_style.flex_shrink(0.0);
        } else {
            content_style = content_style.min_width(0.0).overflow(Overflow::Hidden);
        }
        let content = View::new().style(content_style).child(content_inner);

        // Row background
        let bg = if is_selected {
            tc.selected_bg
        } else if is_highlighted {
            tc.hover_bg
        } else {
            Color::TRANSPARENT
        };

        let inset = tc.highlight_inset;
        let row_style = Style::new()
            .row()
            .height(tc.item_height)
            .align(AlignItems::Center)
            .corner_radius(Radius::Px(tc.item_radius))
            .margin_left(inset)
            .margin_right(inset)
            .padding_left(Space::Px(tc.item_padding + indent - inset))
            .padding_right(Space::Px(tc.item_padding - inset))
            .gap(Space::Px(4.0))
            .background(bg)
            .text_color(text)
            .cursor(CursorStyle::Pointer);

        let mut row_children = vec![chevron];
        if let Some(icon_view) = node_icon_view {
            row_children.push(icon_view);
        }
        row_children.push(content);

        // Trailing actions — interactive views that don't trigger row selection
        if let Some(actions_fn) = trailing_actions_fn {
            let actions = actions_fn(&node.data, depth, is_selected);
            if !actions.is_empty() {
                let actions_container = View::new()
                    .style(
                        Style::new()
                            .row()
                            .align(AlignItems::Center)
                            .flex_shrink(0.0)
                            .gap(Space::Px(4.0)),
                    )
                    .children(actions)
                    .on_click(|| {});
                row_children.push(actions_container);
            }
        }

        let base_row = match *pool {
            Some(ref pool) => pool.acquire(),
            None => View::new(),
        };
        let mut row = base_row
            .key(format!("tree-row-{}", node.id))
            .style(row_style)
            .animate_style_changes()
            .children(row_children)
            .focusable(true)
            .tab_index(-1);

        // Hover/press (only if not selected — highlighted rows already show hover_bg)
        if !is_selected && !is_highlighted {
            row = row.hover_style(StyleOverride::new().background(tc.hover_bg));
        }

        // Click handler: toggle expand and/or select
        let node_id = node.id;
        let exp_sig = expanded_signal.clone();
        let sel_handler = on_select.clone();
        if exp_sig.is_some() || sel_handler.is_some() {
            row = row.on_click(move || {
                if has_children && let Some(ref sig) = exp_sig {
                    sig.update(|set| {
                        if set.contains(&node_id) {
                            set.remove(&node_id);
                        } else {
                            set.insert(node_id);
                        }
                    });
                }
                if let Some(ref handler) = sel_handler {
                    handler(node_id);
                }
            });
        }

        // Context menu handler (right-click): fires independently of the
        // click handler so selection and expansion stay untouched — the
        // caller decides whether to move selection onto the right-clicked
        // row (mirroring Finder / VS Code behavior).
        if let Some(ctx_handler) = on_context_menu {
            let handler = ctx_handler.clone();
            row = row.on_context_menu(move |event| handler(node_id, event));
        }

        // Accessibility — use label_fn for meaningful labels, fall back to id
        {
            let a11y_label = if let Some(lf) = label_fn {
                lf(&node.data)
            } else {
                format!("Tree item {}", node.id)
            };
            row = row
                .role(Role::TreeItem)
                .label(&a11y_label)
                .a11y_selected(is_selected);
            // Only a row with children has an expanded state to report.
            if has_children {
                row = row.a11y_expanded(is_expanded);
            }
        }

        row
    }
}

impl<T: Clone, F: Fn(&T, usize, bool) -> View> From<TreeView<T, F>> for View {
    fn from(tree: TreeView<T, F>) -> Self {
        tree.build()
    }
}

// =============================================================================
// Visible Range Calculation
// =============================================================================

/// Computes the range of flattened indices visible in the viewport.
/// Same formula as list.rs / table.rs.
fn visible_range(
    scroll_offset: f32,
    item_height: f32,
    viewport_height: f32,
    total_items: usize,
) -> Range<usize> {
    if total_items == 0 || item_height <= 0.0 {
        return 0..0;
    }
    let start = (scroll_offset / item_height).floor().max(0.0) as usize;
    let end_y = scroll_offset + viewport_height;
    let end = ((end_y / item_height).ceil() as usize).min(total_items);
    let start = start.min(end);
    start..end
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a tree view with the given nodes and render function.
///
/// The render function receives the node data, depth level, and whether
/// the row is selected, returning a `View` for the node's content area.
/// Text that sets no colour, a plain [`label`](crate::label), takes the
/// row's, which turns to the selection's text colour on the selected row;
/// `is_selected` is for content that sets its own colours, such as icons.
///
/// For virtualization, chain `.viewport_height()` and `.scroll()`:
///
/// ```ignore
/// use lumina_ui::widgets::{tree_view, TreeNode, ScrollState};
/// use lumina::Signal;
///
/// let scroll = Signal::new(ScrollState::new());
///
/// let view = tree_view(&nodes, |data, _depth, _selected| {
///     label(data).build()
/// })
/// .viewport_height(400.0)
/// .scroll(&scroll)
/// .build();
/// ```
pub fn tree_view<T: Clone, F: Fn(&T, usize, bool) -> View>(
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
    use std::cell::Cell;
    use std::rc::Rc;

    use lumina::Effect;

    use super::*;
    use crate::theme::ObsidianTheme;

    fn sample_tree() -> Vec<TreeNode<String>> {
        vec![TreeNode::new(0, "Root".to_string()).children(vec![
                TreeNode::leaf(1, "Child A".to_string()),
                TreeNode::new(2, "Child B".to_string()).children(vec![
                    TreeNode::leaf(3, "Grandchild".to_string()),
                ]),
            ])]
    }

    fn render_label(data: &String, _depth: usize, _selected: bool) -> View {
        View::new().text(data).text_color(Color::BLACK)
    }

    // --- Existing tests (non-virtualized path) ---

    #[test]
    fn tree_creates_view() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label).build();
        let _ = view.id();
    }

    /// A plain label takes its row's text colour: the selection's on the
    /// selected row, the tree's on the rest.
    #[test]
    fn a_plain_label_takes_its_rows_text_colour() {
        let tc = TreeThemeColors::from_theme(&*ThemeContext::current_theme());
        let view = tree_view(&sample_tree(), |data, _, _| crate::label(data).build())
            .selected(1)
            .build();
        let mut tree = lumina::ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 400.0).expect("layout");
        let text = tree.generate_positioned_text(None);
        let color_of = |s: &str| text.iter().find(|t| t.text == s).expect("drawn").color;
        let rgba = |c: Color| [c.r, c.g, c.b, c.a];
        assert_eq!(color_of("Child A"), rgba(tc.selected_text));
        assert_eq!(color_of("Root"), rgba(tc.text));
    }

    /// Finds the first descendant of `view` whose handlers have `on_context_menu`
    /// attached. Used by the context-menu tests to locate a specific row.
    fn find_row_with_context_menu(view: &View) -> Option<&View> {
        if view
            .handlers()
            .and_then(|h| h.on_context_menu.as_ref())
            .is_some()
        {
            return Some(view);
        }
        for child in view.child_views() {
            if let Some(found) = find_row_with_context_menu(child) {
                return Some(found);
            }
        }
        None
    }

    #[test]
    fn on_context_menu_attaches_handler_to_rows() {
        // Structural: any row of the built tree should carry the
        // `on_context_menu` handler we installed.
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label)
            .on_context_menu(|_id, _event| EventResult::Consume)
            .build();
        assert!(
            find_row_with_context_menu(&view).is_some(),
            "at least one row should have on_context_menu wired",
        );
    }

    #[test]
    fn on_context_menu_fires_with_node_id_and_position() {
        // Functional: invoking the row's installed handler must call the
        // user closure with the clicked node's ID and forward the PointerEvent.
        let nodes = sample_tree();
        let fired = Rc::new(Cell::new(0u32));
        let last_id = Rc::new(Cell::new(u64::MAX));
        let last_xy = Rc::new(Cell::new((0.0f32, 0.0f32)));

        let view = {
            let fired = fired.clone();
            let last_id = last_id.clone();
            let last_xy = last_xy.clone();
            tree_view(&nodes, render_label)
                .on_context_menu(move |id, event| {
                    fired.set(fired.get() + 1);
                    last_id.set(id);
                    last_xy.set((event.x, event.y));
                    EventResult::Consume
                })
                .build()
        };

        let row =
            find_row_with_context_menu(&view).expect("tree row must have context menu handler");
        let handler = row
            .handlers()
            .and_then(|h| h.on_context_menu.as_ref())
            .expect("handler slot must be populated");

        let event = PointerEvent {
            x: 123.5,
            y: 456.5,
            button: 1,
            ..PointerEvent::default()
        };
        let result = handler(&event);

        assert_eq!(fired.get(), 1, "handler should have fired exactly once");
        assert_eq!(
            last_id.get(),
            0,
            "root node is the first row and should be reported"
        );
        assert_eq!(
            last_xy.get(),
            (123.5, 456.5),
            "PointerEvent position should pass through"
        );
        assert!(matches!(result, EventResult::Consume));
    }

    #[test]
    fn no_context_menu_handler_leaves_rows_untouched() {
        // Regression guard: if the caller didn't install on_context_menu,
        // rows must not carry one — otherwise right-click would be silently
        // eaten, breaking propagation to any ancestor ContextMenuRegistration.
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label).build();
        assert!(
            find_row_with_context_menu(&view).is_none(),
            "no on_context_menu should be attached when the caller didn't set one",
        );
    }

    #[test]
    fn tree_with_custom_expanded() {
        let nodes = sample_tree();
        let mut expanded = HashSet::new();
        expanded.insert(0);
        // Don't expand node 2, so grandchild should not be visible
        let view = tree_view(&nodes, render_label).expanded(expanded).build();
        let _ = view.id();
    }

    /// Regression: passing a `Signal` via `expanded_signal()` must subscribe
    /// the surrounding build effect, so that toggling the same row twice
    /// (which mutates the set without changing any selection signal) still
    /// triggers a rebuild.
    ///
    /// Was broken in `widgets_demo`: the first click on a row collapsed/expanded
    /// it because the click also moved selection (rebuild), but the second
    /// click on the same row was a no-op for selection and the expansion
    /// change went unobserved.
    #[test]
    fn expanded_signal_subscribes_build_effect() {
        let nodes = sample_tree();
        let expanded = Signal::new({
            let mut s = HashSet::new();
            s.insert(0);
            s
        });

        let run_count = Rc::new(Cell::new(0));

        let _effect = Effect::new({
            let nodes = nodes.clone();
            let expanded = expanded.clone();
            let run_count = run_count.clone();
            move || {
                let _view = tree_view(&nodes, render_label)
                    .expanded_signal(expanded.clone())
                    .build();
                run_count.set(run_count.get() + 1);
            }
        });

        assert_eq!(run_count.get(), 1, "initial build");

        // Collapse node 0 — equivalent to a row click toggling the set.
        expanded.update(|s| {
            s.remove(&0);
        });
        assert_eq!(run_count.get(), 2, "rebuild after first toggle");

        // Re-expand the same node — the bug surfaced here, because nothing
        // else changed in the surrounding scope.
        expanded.update(|s| {
            s.insert(0);
        });
        assert_eq!(run_count.get(), 3, "rebuild after second toggle");
    }

    #[test]
    fn tree_dark_theme() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label).dark().build();
        let _ = view.id();
    }

    #[test]
    fn tree_with_theme() {
        let nodes = sample_tree();
        let obsidian = ObsidianTheme::new();
        let view = tree_view(&nodes, render_label).theme(&obsidian).build();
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

    // --- Visible range calculation tests ---

    #[test]
    fn visible_range_empty() {
        assert_eq!(visible_range(0.0, 30.0, 300.0, 0), 0..0);
    }

    #[test]
    fn visible_range_zero_height() {
        assert_eq!(visible_range(0.0, 0.0, 300.0, 100), 0..0);
    }

    #[test]
    fn visible_range_at_top() {
        // 300px viewport / 30px items = 10 visible items
        assert_eq!(visible_range(0.0, 30.0, 300.0, 100), 0..10);
    }

    #[test]
    fn visible_range_scrolled() {
        // Scrolled 60px down: first visible = floor(60/30) = 2
        // end_y = 60 + 300 = 360, last = ceil(360/30) = 12
        assert_eq!(visible_range(60.0, 30.0, 300.0, 100), 2..12);
    }

    #[test]
    fn visible_range_partial_item() {
        // Scrolled 15px: partial first item visible
        // first = floor(15/30) = 0, end_y = 315, last = ceil(315/30) = 11
        assert_eq!(visible_range(15.0, 30.0, 300.0, 100), 0..11);
    }

    #[test]
    fn visible_range_near_end() {
        // 100 items, scrolled near end
        // first = floor(2850/30) = 95, end_y = 2850 + 300 = 3150, last = ceil(3150/30) = 105 → clamped to 100
        assert_eq!(visible_range(2850.0, 30.0, 300.0, 100), 95..100);
    }

    #[test]
    fn visible_range_fewer_items_than_viewport() {
        // Only 3 items, viewport could fit 10
        assert_eq!(visible_range(0.0, 30.0, 300.0, 3), 0..3);
    }

    #[test]
    fn visible_range_single_item() {
        assert_eq!(visible_range(0.0, 30.0, 300.0, 1), 0..1);
    }

    #[test]
    fn visible_range_exact_boundary() {
        // Scrolled exactly to item 5 boundary
        assert_eq!(visible_range(150.0, 30.0, 300.0, 100), 5..15);
    }

    // --- Flatten metadata tests ---

    #[test]
    fn flatten_metadata_all_expanded() {
        let nodes = sample_tree();
        let mut expanded = HashSet::new();
        expanded.insert(0);
        expanded.insert(2);

        let mut flat = Vec::new();
        flatten_metadata(&nodes, 0, &expanded, &mut flat);

        // Root (expanded), Child A, Child B (expanded), Grandchild
        assert_eq!(flat.len(), 4);
        assert_eq!(flat[0].node_id, 0);
        assert_eq!(flat[0].depth, 0);
        assert!(flat[0].has_children);
        assert!(flat[0].is_expanded);

        assert_eq!(flat[1].node_id, 1);
        assert_eq!(flat[1].depth, 1);
        assert!(!flat[1].has_children);

        assert_eq!(flat[2].node_id, 2);
        assert_eq!(flat[2].depth, 1);
        assert!(flat[2].has_children);
        assert!(flat[2].is_expanded);

        assert_eq!(flat[3].node_id, 3);
        assert_eq!(flat[3].depth, 2);
    }

    #[test]
    fn flatten_metadata_partially_expanded() {
        let nodes = sample_tree();
        let mut expanded = HashSet::new();
        expanded.insert(0); // Only root expanded

        let mut flat = Vec::new();
        flatten_metadata(&nodes, 0, &expanded, &mut flat);

        // Root (expanded), Child A, Child B (collapsed — grandchild not shown)
        assert_eq!(flat.len(), 3);
        assert_eq!(flat[0].node_id, 0);
        assert_eq!(flat[1].node_id, 1);
        assert_eq!(flat[2].node_id, 2);
        assert!(!flat[2].is_expanded);
    }

    #[test]
    fn flatten_metadata_nothing_expanded() {
        let nodes = sample_tree();
        let expanded = HashSet::new();

        let mut flat = Vec::new();
        flatten_metadata(&nodes, 0, &expanded, &mut flat);

        // Only root visible (collapsed)
        assert_eq!(flat.len(), 1);
        assert_eq!(flat[0].node_id, 0);
        assert!(!flat[0].is_expanded);
    }

    #[test]
    fn flatten_metadata_empty_tree() {
        let nodes: Vec<TreeNode<String>> = vec![];
        let expanded = HashSet::new();

        let mut flat = Vec::new();
        flatten_metadata(&nodes, 0, &expanded, &mut flat);
        assert!(flat.is_empty());
    }

    // --- Virtualized build tests ---

    #[test]
    fn tree_virtualized_builds() {
        let nodes = sample_tree();
        let scroll = Signal::new(ScrollState::new());
        let view = tree_view(&nodes, render_label)
            .viewport_height(300.0)
            .scroll(&scroll)
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_virtualized_empty() {
        let nodes: Vec<TreeNode<String>> = vec![];
        let scroll = Signal::new(ScrollState::new());
        let view = tree_view(&nodes, render_label)
            .viewport_height(300.0)
            .scroll(&scroll)
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_virtualized_with_selection() {
        let nodes = sample_tree();
        let scroll = Signal::new(ScrollState::new());
        let view = tree_view(&nodes, render_label)
            .viewport_height(300.0)
            .scroll(&scroll)
            .selected(1)
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_virtualized_dark() {
        let nodes = sample_tree();
        let scroll = Signal::new(ScrollState::new());
        let view = tree_view(&nodes, render_label)
            .viewport_height(300.0)
            .scroll(&scroll)
            .dark()
            .build();
        let _ = view.id();
    }

    /// Pinned at the top, a tree declines a scroll that pushes further up, so
    /// the page or sheet around it takes the gesture; the other direction
    /// scrolls the tree.
    #[test]
    fn tree_declines_a_scroll_only_when_pinned_against_it() {
        use crate::widgets::pointer_test_support::{center_of, laid_out};
        use lumina::InteractionContext;
        use lumina::api::events::{ScrollEvent, ScrollPhase};

        let nodes: Vec<TreeNode<String>> = (0..100)
            .map(|i| TreeNode::leaf(i, format!("Node {i}")))
            .collect();
        let scroll = Signal::new(ScrollState::new());
        let view = tree_view(&nodes, render_label)
            .viewport_height(200.0)
            .scroll(&scroll)
            .build();
        let mut tree = laid_out(view, 300.0, 400.0);
        let (viewport, _) = tree
            .view_by_key("tree-scroll-viewport")
            .expect("scroll viewport");
        let (x, y) = center_of(&tree, viewport);
        let mut wheel = |delta_y| {
            let event = ScrollEvent::new(x, y, 0.0, delta_y).with_phase(ScrollPhase::Moved);
            tree.handle_scroll_event(&mut InteractionContext::new(), event)
        };

        assert!(!wheel(50.0), "pinned at the top, an upward push declines");
        assert!(wheel(-50.0), "the tree scrolls down");
    }

    #[test]
    fn tree_virtualized_no_scrollbar() {
        let nodes = sample_tree();
        let scroll = Signal::new(ScrollState::new());
        let view = tree_view(&nodes, render_label)
            .viewport_height(300.0)
            .scroll(&scroll)
            .hide_scrollbar()
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_virtualized_without_scroll_signal() {
        // viewport_height without a scroll signal — static view, no scrolling
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label)
            .viewport_height(300.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn find_node_works() {
        let nodes = sample_tree();
        assert_eq!(find_node(&nodes, 0).unwrap().id, 0);
        assert_eq!(find_node(&nodes, 3).unwrap().id, 3);
        assert!(find_node(&nodes, 99).is_none());
    }

    // --- Trailing actions tests ---

    #[test]
    fn tree_with_trailing_actions() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label)
            .trailing_actions(|_data, _depth, _selected| {
                vec![View::new().text("action1"), View::new().text("action2")]
            })
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_trailing_actions_empty_vec() {
        let nodes = sample_tree();
        let view = tree_view(&nodes, render_label)
            .trailing_actions(|_data, _depth, _selected| vec![])
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_trailing_actions_conditional() {
        let nodes = sample_tree();
        // Only leaf nodes get actions
        let view = tree_view(&nodes, render_label)
            .trailing_actions(|_data, depth, _selected| {
                if depth > 0 {
                    vec![View::new().text("delete")]
                } else {
                    vec![]
                }
            })
            .build();
        let _ = view.id();
    }

    #[test]
    fn tree_virtualized_with_trailing_actions() {
        let nodes = sample_tree();
        let scroll = Signal::new(ScrollState::new());
        let view = tree_view(&nodes, render_label)
            .viewport_height(300.0)
            .scroll(&scroll)
            .trailing_actions(|_data, _depth, _selected| vec![View::new().text("action")])
            .build();
        let _ = view.id();
    }

    #[test]
    fn narrow_row_shrinks_truncating_label_without_pushing_trailing_actions() {
        use lumina::layout::{TextMeasurer, ViewTree};

        struct FixedCharMeasurer;
        impl TextMeasurer for FixedCharMeasurer {
            fn measure_text(
                &mut self,
                text: &str,
                _font_size: f32,
                line_height: f32,
                max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                let w = text.chars().count() as f32 * 8.0;
                match max_width {
                    Some(max_w) if w > max_w => (max_w, line_height * (w / max_w).ceil()),
                    _ => (w, line_height),
                }
            }
        }

        let nodes = vec![TreeNode::new(0, "Root").children(vec![
            TreeNode::new(1, "Tasks").children(vec![TreeNode::leaf(
                2,
                "API authentication flow with very long name",
            )]),
        ])];
        let expanded: HashSet<u64> = [0, 1].into_iter().collect();

        let tv = tree_view(&nodes, |data, _, _| {
            let mut v = crate::label(*data).truncate().build();
            if data.starts_with("API") {
                v = v.key("long-label");
            }
            v
        })
        .expanded(expanded)
        .trailing_actions(|_, _, _| {
            vec![
                View::new().style(Style::new().size(16.0, 16.0)),
                View::new().style(Style::new().size(16.0, 16.0)),
            ]
        })
        .build();

        let root = View::new().style(Style::new().width(200.0)).child(tv);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout_with_text(200.0, 400.0, &mut FixedCharMeasurer)
            .expect("layout");

        let lbl_id = tree.find_view_by_key("long-label").expect("long label");
        let lbl = tree.get_bounds(lbl_id).expect("long label bounds");
        let mut row_rect = None;
        tree.for_each_view(|v| {
            if v.a11y().label.as_deref() == Some("Tree item 2") {
                row_rect = tree.get_bounds(v.id());
            }
        });
        let row = row_rect.expect("row bounds");

        assert!(
            lbl.height <= row.height,
            "truncating label ({}px) must stay single-line inside {}px row",
            lbl.height,
            row.height
        );
        // Trailing actions need 16 + 4 + 16 = 36px plus right padding (~6px).
        assert!(
            lbl.x + lbl.width <= row.x + row.width - 36.0,
            "label right edge ({}) must leave room for trailing actions inside row right ({})",
            lbl.x + lbl.width,
            row.x + row.width
        );
    }

    #[test]
    fn horizontal_overflow_tree_expands_inside_two_axis_scroll_view() {
        use crate::widgets::{ScrollAxis, ScrollController, scroll_view};
        use lumina::layout::{TextMeasurer, ViewTree};

        struct FixedCharMeasurer;
        impl TextMeasurer for FixedCharMeasurer {
            fn measure_text(
                &mut self,
                text: &str,
                _font_size: f32,
                line_height: f32,
                max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                let w = text.chars().count() as f32 * 8.0;
                match max_width {
                    Some(max_w) if w > max_w => (max_w, line_height * (w / max_w).ceil()),
                    _ => (w, line_height),
                }
            }
        }

        let nodes = vec![TreeNode::new(0, "Tasks").children(vec![
            TreeNode::new(1, "Task List").children(vec![TreeNode::new(2, "ScrollView").children(
                vec![TreeNode::new(3, "Tasks Repeater").children(vec![
                        TreeNode::new(4, "Task Row Template")
                            .children(vec![TreeNode::leaf(5, "Checkbox")]),
                    ])],
            )]),
        ])];
        let expanded: HashSet<u64> = [0, 1, 2, 3, 4].into_iter().collect();

        let tv = tree_view(&nodes, |data, _, _| {
            let mut v = crate::label(*data).build();
            if *data == "Task Row Template" {
                v = v.key("deep-label");
            }
            v
        })
        .expanded(expanded)
        .indent_width(12.0)
        .horizontal_overflow(true)
        .trailing_actions(|_, _, _| {
            vec![
                View::new().style(Style::new().size(14.0, 14.0)),
                View::new().style(Style::new().size(14.0, 14.0)),
            ]
        })
        .build();

        let controller = ScrollController::both(0.0, 0.0, 0.0, 0.0).key_prefix("layers");
        let sv = scroll_view(tv)
            .axis(ScrollAxis::Both)
            .controller(&controller)
            .fill()
            .build();

        let root = View::new()
            .style(Style::new().column().width(194.0).height(240.0))
            .child(sv);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout_with_text(194.0, 240.0, &mut FixedCharMeasurer)
            .expect("layout");

        let lbl_id = tree.find_view_by_key("deep-label").expect("deep label");
        let lbl = tree.get_bounds(lbl_id).expect("deep label bounds");
        let (content_w, _) = tree
            .content_size_by_key("layers-scroll-viewport")
            .expect("scroll viewport content size");

        assert!(
            lbl.width >= 17.0 * 8.0 - 1.0,
            "deep label must keep its full untruncated width (~136px), got {}",
            lbl.width
        );
        assert!(
            content_w > 194.0,
            "two-axis scroll view must measure horizontal overflow > 194px, got {}",
            content_w
        );
    }

    #[test]
    fn tree_chevron_and_row_selection_animate_across_rebuilds() {
        use lumina::{InteractionContext, ViewTree};

        struct NoText;
        impl lumina::TextMeasurer for NoText {
            fn measure_text(
                &mut self,
                _: &str,
                _: f32,
                _: f32,
                _: Option<f32>,
                _: Option<u16>,
                _: Option<&str>,
            ) -> (f32, f32) {
                (40.0, 14.0)
            }
        }

        const DT: f32 = 1.0 / 60.0;
        let nodes = vec![TreeNode::new(1, "Folder").children(vec![TreeNode::leaf(2, "Child")])];
        let theme = crate::theme::FrostedTheme::new();
        let build = |expanded: bool, selected: Option<u64>| {
            let mut exp = HashSet::new();
            if expanded {
                exp.insert(1);
            }
            let mut tv = tree_view(&nodes, |name, _, _| crate::label(*name).build())
                .expanded(exp)
                .theme(&theme);
            if let Some(id) = selected {
                tv = tv.selected(id);
            }
            tv.build()
        };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build(false, None)).expect("tree");
        ctx.layout_frame(&mut tree, 260.0, 140.0, DT, &mut NoText)
            .expect("layout 0");
        assert!(!ctx.is_animating());

        // Expanding rotates chevron 0° -> 90° and selecting animates row fill.
        tree.set_root(build(true, Some(1))).expect("expand");
        ctx.layout_frame(&mut tree, 260.0, 140.0, DT, &mut NoText)
            .expect("layout 1");
        assert!(ctx.is_animating());

        ctx.settle_animations();
        assert!(!ctx.is_animating());
    }
}
