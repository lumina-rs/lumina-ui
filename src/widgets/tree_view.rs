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
use std::rc::Rc;
use std::time::Duration;

use lumina::Role;
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, Key, KeyEvent, Overflow, PointerEvent, Position,
    Radius, SharedViewPool, Signal, Space, Style, StyleOverride, Transition, View,
};

use crate::icons::WidgetIcons;
use crate::theme::{
    FocusIndicatorStyle, ScrollOverscroll, TextMetrics, TextTier, Theme, ThemeContext,
};
use crate::widgets::icon::{IconSource, icon};
use crate::widgets::list::ListItem;
use crate::widgets::scroll_controller::{ScrollAxis, ScrollController, ScrollState};
use crate::widgets::scrollbar::{ScrollbarConfig, ScrollbarState};
use crate::widgets::virtual_list::{RowExtent, VirtualListState, virtual_list};

/// Minimum pointer target width for disclosure chevrons (WCAG 2.2 SC 2.5.8).
const DISCLOSURE_SLOT_WIDTH: f32 = 24.0;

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
    hover_overlay: Color,
    press_overlay: Color,
    selected_bg: Color,
    selected_text: Color,
    selected_secondary_text: Color,
    chevron_color: Color,

    item_height: f32,
    item_padding: f32,
    indent_width: f32,
    font: TextMetrics,
    item_radius: f32,
    highlight_inset: f32,
    motion_duration: Duration,
    focus_style: FocusIndicatorStyle,
    focus_ring: Color,
    focus_width: f32,
    focus_offset: f32,
}

impl TreeThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.list().debug_validate();
        let colors = theme.colors();
        let list = theme.list();
        let focus = theme.focus_ring();
        let (selected_bg, selected_inks) = list.resolved_selection_with_secondary(colors);

        Self {
            text: colors.text,
            hover_bg: list.hover_background.unwrap_or(colors.hover_overlay),
            hover_overlay: colors.hover_overlay,
            press_overlay: colors.press_overlay,
            selected_bg,
            selected_text: selected_inks.primary,
            selected_secondary_text: selected_inks.secondary,
            chevron_color: colors.text_secondary,

            item_height: list.item_height,
            item_padding: list.item_padding,
            indent_width: 20.0,
            font: theme.text_style(TextTier::Body),
            item_radius: list.item_radius,
            highlight_inset: list.highlight_inset,
            motion_duration: theme.motion_profile().transition().duration(),
            focus_style: focus.style,
            focus_ring: focus.color,
            focus_width: focus.width,
            focus_offset: focus.offset,
        }
    }
}

// =============================================================================
// Flattened Node Metadata (for virtualization)
// =============================================================================

/// Flattened tree row owned by the virtualized path, avoiding O(N) lookups
/// per visible row while keeping the original `ListItem<T>` intact for
/// `RowExtent::PerItem`.
struct FlatTreeRow<T> {
    item: ListItem<T>,
    depth: usize,
    parent_id: Option<u64>,
    is_expanded: bool,
    has_children: bool,
}

/// Flattens expanded nodes into a linear list of `ListItem<FlatTreeRow<T>>`
/// in one O(expanded) pass.
fn flatten_rows<T: Clone>(
    nodes: &[TreeNode<T>],
    depth: usize,
    parent_id: Option<u64>,
    expanded: &HashSet<u64>,
    out: &mut Vec<ListItem<FlatTreeRow<T>>>,
) {
    for node in nodes {
        let has_children = node.has_children();
        let is_expanded = expanded.contains(&node.id);
        out.push(ListItem::new(
            node.id,
            FlatTreeRow {
                item: ListItem::new(node.id, node.data.clone()),
                depth,
                parent_id,
                is_expanded,
                has_children,
            },
        ));
        if has_children && is_expanded {
            flatten_rows(&node.children, depth + 1, Some(node.id), expanded, out);
        }
    }
}

// =============================================================================
// Tree View Builder
// =============================================================================

/// A tree view builder that creates a `View` when finalized.
///
/// When [`viewport_height`](Self::viewport_height), [`state`](Self::state),
/// [`controller`](Self::controller), [`scroll`](Self::scroll), or
/// [`row_extent`](Self::row_extent) is configured, the tree renders through
/// [`virtual_list`](crate::widgets::virtual_list) so only the visible window
/// is mounted and rows inherit unified scroll physics and
/// [`RowExtent::Estimated`] auto-measured variable row heights.
pub struct TreeView<T: Clone + 'static, F: Fn(&T, usize, bool) -> View + 'static> {
    nodes: Vec<TreeNode<T>>,
    render_fn: F,
    key: Option<String>,
    label_fn: Option<Box<dyn Fn(&T) -> String>>,
    icon_fn: Option<Box<dyn Fn(&T, bool) -> Option<IconSource>>>,
    trailing_actions_fn: Option<Box<dyn Fn(&T, usize, bool) -> Vec<View>>>,
    decorate_row_fn: Option<Box<dyn Fn(&T, usize, bool, View) -> View>>,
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
    extent: Option<RowExtent<T>>,
    overscan: Option<usize>,
    virtual_state: Option<VirtualListState>,
    controller: Option<ScrollController>,
    scroll: Option<Signal<ScrollState>>,
    scrollbar: Option<Signal<ScrollbarState>>,
    scrollbar_config: Option<ScrollbarConfig>,
    overscroll: Option<ScrollOverscroll>,
    show_scrollbar: bool,
    pool: Option<SharedViewPool>,
}

impl<T: Clone + 'static, F: Fn(&T, usize, bool) -> View + 'static> TreeView<T, F> {
    fn new(nodes: Vec<TreeNode<T>>, render_fn: F) -> Self {
        // Expand root-level nodes by default
        let expanded: HashSet<u64> = nodes.iter().map(|n| n.id).collect();

        Self {
            nodes,
            render_fn,
            key: None,
            label_fn: None,
            icon_fn: None,
            trailing_actions_fn: None,
            decorate_row_fn: None,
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
            extent: None,
            overscan: None,
            virtual_state: None,
            controller: None,
            scroll: None,
            scrollbar: None,
            scrollbar_config: None,
            overscroll: None,
            show_scrollbar: true,
            pool: None,
        }
    }

    /// Sets a stable key prefix for the tree view and its internal virtual list.
    /// Defaults to `"tree"` in virtualized mode.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the theme for this tree view.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(TreeThemeColors::from_theme(theme));
        self.scrollbar_config = Some(ScrollbarConfig::from_theme(theme));
        self.overscroll = Some(theme.scroll_overscroll());
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Sets which nodes are expanded (static snapshot — not interactive).
    pub fn expanded(mut self, ids: HashSet<u64>) -> Self {
        self.expanded = ids;
        self
    }

    /// Sets which nodes are expanded via a Signal (enables interactive collapse/expand).
    ///
    /// Clicking a parent row's disclosure chevron toggles expansion without
    /// changing selection. When [`on_select`](Self::on_select) is wired,
    /// clicking the rest of the row only selects the node so navigating between
    /// parent and child layers does not collapse open branches; without
    /// `on_select`, clicking the row body toggles expansion as well.
    ///
    /// This subscribes the surrounding build [`Effect`](lumina::Effect) to the
    /// signal so that toggle mutations trigger a rebuild even when selection
    /// does not change.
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

    /// Wraps or decorates each built row [`View`] before it is mounted.
    ///
    /// Receives `(data, depth, is_selected, row_view)` and returns the final
    /// row view — useful for attaching drag-and-drop handles (`draggable` /
    /// `drop_zone`), custom tooltips, or row-level badges across both
    /// virtualized and non-virtualized trees.
    pub fn decorate_row(
        mut self,
        decorate_fn: impl Fn(&T, usize, bool, View) -> View + 'static,
    ) -> Self {
        self.decorate_row_fn = Some(Box::new(decorate_fn));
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
    /// creates only the visible window instead of 10,000 Views.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = Some(height.max(1.0));
        self
    }

    /// Sets a uniform row height, overriding the theme's `list.item_height`.
    pub fn item_height(mut self, height: f32) -> Self {
        self.extent = Some(RowExtent::Fixed(height));
        self
    }

    /// Sets the row height strategy — fixed, per-item, or auto-measured
    /// variable-height rows ([`RowExtent::Estimated`]) — enabling
    /// virtualization through [`virtual_list`](crate::widgets::virtual_list).
    pub fn row_extent(mut self, extent: RowExtent<T>) -> Self {
        self.extent = Some(extent);
        self
    }

    /// Rows built beyond each visible edge (window quantum). Default: 8.
    pub fn overscan(mut self, rows: usize) -> Self {
        self.overscan = Some(rows.max(1));
        self
    }

    /// Binds persistent [`VirtualListState`], enabling virtualization with
    /// caller-owned scroll physics, `scroll_to_index`, and measured-height
    /// invalidation. Without [`viewport_height`](Self::viewport_height), the
    /// tree fills its bounded flex parent.
    pub fn state(mut self, state: &VirtualListState) -> Self {
        self.virtual_state = Some(state.clone());
        self
    }

    /// Sets the scroll state signal for virtualized scrolling.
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
        self.scrollbar_config = Some(config);
        self
    }

    /// Sets whether to show the vertical scrollbar (default: `true`).
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.show_scrollbar = show;
        self
    }

    /// Sets the overscroll behavior, overriding the theme's.
    pub fn overscroll(mut self, mode: ScrollOverscroll) -> Self {
        self.overscroll = Some(mode);
        self
    }

    /// Hides the scrollbar.
    pub fn hide_scrollbar(mut self) -> Self {
        self.show_scrollbar = false;
        self
    }

    /// Binds a view pool for recycling row view allocations.
    pub fn pool(mut self, pool: SharedViewPool) -> Self {
        self.pool = Some(pool);
        self
    }

    /// Configures scrolling from a [`ScrollController`], enabling virtualization.
    pub fn controller(mut self, controller: &ScrollController) -> Self {
        if controller.viewport_height() > 0.0 {
            self.viewport_height = Some(controller.viewport_height());
        }
        self.controller = Some(controller.clone());
        self
    }

    /// Builds the tree view `View`.
    pub fn build(mut self) -> View {
        let use_virtualized = self.viewport_height.is_some()
            || self.virtual_state.is_some()
            || self.controller.is_some()
            || self.scroll.is_some()
            || self.extent.is_some();

        if use_virtualized {
            self.build_virtualized()
        } else {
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
            self.build_non_virtualized(colors, widget_icons)
        }
    }

    /// Non-virtualized path: renders expanded rows with height-animated
    /// collapsible drawers for each branch's children.
    fn build_non_virtualized(
        self,
        colors: TreeThemeColors,
        widget_icons: Option<WidgetIcons>,
    ) -> View {
        let key_prefix = match (super::current_scope_key(), &self.expanded_signal) {
            (Some(scope), Some(sig)) => format!("{scope}::tree-{:?}-", sig.id()),
            (Some(scope), None) => format!("{scope}::tree-"),
            (None, Some(sig)) => format!("tree-{:?}-", sig.id()),
            (None, None) => "tree-".to_string(),
        };
        let prev_expanded = crate::window_scope::with_ambient(|ambient| {
            ambient
                .tree_last_expanded
                .borrow()
                .get(&key_prefix)
                .cloned()
        })
        .unwrap_or_default();
        let mut rendered_expanded = HashSet::new();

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
        let decorate_row_fn: Option<std::rc::Rc<dyn Fn(&T, usize, bool, View) -> View>> =
            self.decorate_row_fn.map(std::rc::Rc::from);

        let horizontal_overflow = self.horizontal_overflow;
        let drawer_transition = Transition::spring(colors.motion_duration, 0.0);
        let mut rows: Vec<View> = Vec::new();
        Self::flatten_nodes(
            &self.nodes,
            0,
            &self.expanded,
            &prev_expanded,
            &mut rendered_expanded,
            self.selected,
            self.highlighted,
            &colors,
            &self.render_fn,
            &label_fn,
            &icon_fn,
            &trailing_actions_fn,
            &decorate_row_fn,
            &expanded_signal,
            &on_select,
            &on_context_menu,
            widget_icons,
            horizontal_overflow,
            &key_prefix,
            drawer_transition,
            &mut rows,
            &self.pool,
        );

        crate::window_scope::with_ambient(|ambient| {
            ambient
                .tree_last_expanded
                .borrow_mut()
                .insert(key_prefix, rendered_expanded);
        });

        let mut container_style = Style::new()
            .column()
            .gap(Space::Px(0.0))
            .position(Position::Relative);
        if horizontal_overflow {
            container_style.min_width = lumina::Dimension::Percent(100.0);
            container_style = container_style.flex_shrink(0.0);
        } else {
            container_style = container_style.width_percent(100.0);
        }

        super::focus::focus_on_itself(
            View::new()
                .style(container_style)
                .children(rows)
                .focusable(true)
                .role(Role::Tree)
                .label("Tree"),
            colors.focus_style,
            colors.focus_width,
            colors.focus_ring,
            colors.focus_offset,
        )
    }

    /// Virtualized path rebased onto [`virtual_list`]: flattens expanded nodes
    /// once, builds only the visible block-quantized window, and inherits
    /// unified scroll physics plus [`RowExtent::Estimated`] variable-height rows.
    fn build_virtualized(mut self) -> View {
        let explicit_colors = self.colors.take();
        let explicit_icons = self.widget_icons.take();
        let indent_override = self.indent_width_override;
        let initial_colors = explicit_colors.clone().unwrap_or_else(|| {
            let mut c = TreeThemeColors::from_theme(&*ThemeContext::current_theme());
            if let Some(indent) = indent_override {
                c.indent_width = indent;
            }
            c
        });
        let colors = initial_colors.clone();

        let key = self.key.take().unwrap_or_else(|| "tree".to_string());
        let key_prefix = format!("{key}-");

        let mut flat: Vec<ListItem<FlatTreeRow<T>>> = Vec::new();
        flatten_rows(&self.nodes, 0, None, &self.expanded, &mut flat);
        let flat_items: Rc<[ListItem<FlatTreeRow<T>>]> = Rc::from(flat);

        tracing::debug!(
            total_expanded = flat_items.len(),
            "tree view virtualization via virtual_list"
        );

        let virtual_state = if let Some(state) = self.virtual_state.take() {
            state
        } else if let Some(ctrl) = self.controller.take() {
            let cache_key = format!("tree:{key}:ctrl:{:?}", ctrl.scroll_signal().id());
            super::cached_uncontrolled_virtual_list(&cache_key, || {
                VirtualListState::from_controller(ctrl)
            })
        } else if let Some(scroll_sig) = self.scroll.take() {
            let scrollbar_sig = self.scrollbar.take();
            let cache_key = format!("tree:{key}:sig:{:?}", scroll_sig.id());
            super::cached_uncontrolled_virtual_list(&cache_key, || {
                let ctrl = ScrollController::from_signals(
                    &scroll_sig,
                    scrollbar_sig.as_ref(),
                    None,
                    ScrollAxis::Vertical,
                );
                VirtualListState::from_controller(ctrl)
            })
        } else {
            let cache_key = format!("tree:{key}:uncontrolled");
            super::cached_uncontrolled_virtual_list(&cache_key, VirtualListState::new)
        };

        let is_estimated = matches!(self.extent, Some(RowExtent::Estimated(_)));
        let mapped_extent: RowExtent<FlatTreeRow<T>> = match self.extent.take() {
            None => RowExtent::Fixed(colors.item_height),
            Some(RowExtent::Fixed(h)) => RowExtent::Fixed(h),
            Some(RowExtent::PerItem(f)) => {
                RowExtent::per_item(move |item: &ListItem<FlatTreeRow<T>>| f(&item.data.item))
            }
            Some(RowExtent::Estimated(h)) => RowExtent::Estimated(h),
        };

        let render_fn = Rc::new(self.render_fn);
        let expanded_signal = self.expanded_signal.take();
        let on_select: Option<Rc<dyn Fn(u64)>> = self.on_select.take().map(Rc::from);
        let on_context_menu: Option<Rc<dyn Fn(u64, &PointerEvent) -> EventResult>> =
            self.on_context_menu.take().map(Rc::from);
        let label_fn: Option<Rc<dyn Fn(&T) -> String>> = self.label_fn.take().map(Rc::from);
        let icon_fn: Option<Rc<dyn Fn(&T, bool) -> Option<IconSource>>> =
            self.icon_fn.take().map(Rc::from);
        let trailing_actions_fn: Option<Rc<dyn Fn(&T, usize, bool) -> Vec<View>>> =
            self.trailing_actions_fn.take().map(Rc::from);
        let decorate_row_fn: Option<Rc<dyn Fn(&T, usize, bool, View) -> View>> =
            self.decorate_row_fn.take().map(Rc::from);
        let selected = self.selected;
        let highlighted = self.highlighted;
        let pool = self.pool.take();

        let row_builder = {
            let explicit_colors = explicit_colors.map(|mut c| {
                if let Some(indent) = indent_override {
                    c.indent_width = indent;
                }
                c
            });
            let render_fn = Rc::clone(&render_fn);
            let label_fn = label_fn.clone();
            let icon_fn = icon_fn.clone();
            let trailing_actions_fn = trailing_actions_fn.clone();
            let decorate_row_fn = decorate_row_fn.clone();
            let expanded_signal = expanded_signal.clone();
            let on_select = on_select.clone();
            let on_context_menu = on_context_menu.clone();
            let pool = pool.clone();
            let key_prefix = key_prefix.clone();
            move |_index: usize, item: &ListItem<FlatTreeRow<T>>| -> View {
                let current_theme = ThemeContext::current_theme();
                let colors = explicit_colors.clone().unwrap_or_else(|| {
                    let mut c = TreeThemeColors::from_theme(&*current_theme);
                    if let Some(indent) = indent_override {
                        c.indent_width = indent;
                    }
                    c
                });
                let widget_icons = explicit_icons.or_else(|| current_theme.widget_icons());

                let flat_row = &item.data;
                let node_id = item.id;
                let is_selected = selected == Some(node_id);
                let is_highlighted = highlighted == Some(node_id) && !is_selected;
                let fixed_height = if is_estimated {
                    None
                } else {
                    Some(colors.item_height)
                };

                Self::build_row_parts(
                    node_id,
                    &flat_row.item.data,
                    flat_row.depth,
                    is_selected,
                    is_highlighted,
                    flat_row.is_expanded,
                    flat_row.has_children,
                    fixed_height,
                    &colors,
                    &*render_fn,
                    &label_fn,
                    &icon_fn,
                    &trailing_actions_fn,
                    &decorate_row_fn,
                    &expanded_signal,
                    &on_select,
                    &on_context_menu,
                    widget_icons,
                    false,
                    &key_prefix,
                    &pool,
                )
            }
        };

        let mut rows_list = virtual_list(&virtual_state, Rc::clone(&flat_items), row_builder)
            .key(key.clone())
            .extent(mapped_extent)
            .rows_role(Role::GenericContainer)
            .show_scrollbar(self.show_scrollbar)
            .keyboard_scroll(false);
        if let Some(overscan) = self.overscan {
            rows_list = rows_list.overscan(overscan);
        }
        if let Some(config) = self.scrollbar_config {
            rows_list = rows_list.scrollbar_config(config);
        }
        if let Some(mode) = self.overscroll {
            rows_list = rows_list.overscroll(mode);
        }
        if let Some(vh) = self.viewport_height {
            rows_list = rows_list.viewport_height(vh);
        }
        let rows_view = rows_list.build();

        let mut outer_style = Style::new()
            .column()
            .gap(Space::Px(0.0))
            .width_percent(100.0)
            .position(Position::Relative);
        outer_style = match self.viewport_height {
            Some(vh) => outer_style.height(vh),
            None => outer_style.flex_grow(1.0).flex_shrink(1.0).min_height(0.0),
        };

        let mut outer = super::focus::focus_on_itself(
            View::new()
                .key(format!("{key}-outer"))
                .style(outer_style)
                .child(rows_view)
                .role(Role::Tree)
                .label("Tree")
                .focusable(true)
                .tab_index(0),
            colors.focus_style,
            colors.focus_width,
            colors.focus_ring,
            colors.focus_offset,
        );

        if on_select.is_some() || expanded_signal.is_some() {
            let vstate = virtual_state;
            let is_rtl = crate::current_direction().is_rtl();
            let expand_key = if is_rtl { Key::Left } else { Key::Right };
            let collapse_key = if is_rtl { Key::Right } else { Key::Left };
            outer = outer.on_key_down(move |event| {
                let KeyEvent::Down { key, .. } = event else {
                    return EventResult::Propagate;
                };
                if flat_items.is_empty() {
                    return EventResult::Propagate;
                }

                let current_idx =
                    selected.and_then(|id| flat_items.iter().position(|item| item.id == id));
                let last = flat_items.len() - 1;
                let page = page_rows(&vstate);

                let select_idx = |idx: usize| {
                    if let Some(ref cb) = on_select {
                        cb(flat_items[idx].id);
                    }
                    vstate.scroll_to_index(idx, false);
                };

                match key {
                    Key::Down => {
                        let target = current_idx.map(|i| (i + 1).min(last)).unwrap_or(0);
                        select_idx(target);
                        EventResult::Consume
                    }
                    Key::Up => {
                        let target = current_idx.map(|i| i.saturating_sub(1)).unwrap_or(0);
                        select_idx(target);
                        EventResult::Consume
                    }
                    Key::Home => {
                        select_idx(0);
                        EventResult::Consume
                    }
                    Key::End => {
                        select_idx(last);
                        EventResult::Consume
                    }
                    Key::PageDown => {
                        let target = (current_idx.unwrap_or(0) + page).min(last);
                        select_idx(target);
                        EventResult::Consume
                    }
                    Key::PageUp => {
                        let target = current_idx.unwrap_or(0).saturating_sub(page);
                        select_idx(target);
                        EventResult::Consume
                    }
                    k if *k == expand_key => {
                        let Some(idx) = current_idx else {
                            select_idx(0);
                            return EventResult::Consume;
                        };
                        let row = &flat_items[idx].data;
                        if row.has_children && !row.is_expanded {
                            if let Some(ref exp_sig) = expanded_signal {
                                let id = flat_items[idx].id;
                                exp_sig.update(|set| {
                                    set.insert(id);
                                });
                                return EventResult::Consume;
                            }
                        } else if row.has_children && row.is_expanded && idx + 1 < flat_items.len()
                        {
                            select_idx(idx + 1);
                            return EventResult::Consume;
                        }
                        EventResult::Propagate
                    }
                    k if *k == collapse_key => {
                        let Some(idx) = current_idx else {
                            return EventResult::Propagate;
                        };
                        let row = &flat_items[idx].data;
                        if row.has_children && row.is_expanded {
                            if let Some(ref exp_sig) = expanded_signal {
                                let id = flat_items[idx].id;
                                exp_sig.update(|set| {
                                    set.remove(&id);
                                });
                                return EventResult::Consume;
                            }
                        } else if let Some(parent_id) = row.parent_id
                            && let Some(parent_idx) =
                                flat_items.iter().position(|item| item.id == parent_id)
                        {
                            select_idx(parent_idx);
                            return EventResult::Consume;
                        }
                        EventResult::Propagate
                    }
                    Key::Enter | Key::Space => {
                        if let Some(idx) = current_idx {
                            let row = &flat_items[idx].data;
                            if row.has_children
                                && let Some(ref exp_sig) = expanded_signal
                            {
                                let id = flat_items[idx].id;
                                exp_sig.update(|set| {
                                    if set.contains(&id) {
                                        set.remove(&id);
                                    } else {
                                        set.insert(id);
                                    }
                                });
                                return EventResult::Consume;
                            }
                        }
                        EventResult::Propagate
                    }
                    _ => EventResult::Propagate,
                }
            });
        }

        outer
    }

    #[allow(clippy::too_many_arguments)]
    fn flatten_nodes(
        nodes: &[TreeNode<T>],
        depth: usize,
        expanded: &HashSet<u64>,
        prev_expanded: &HashSet<u64>,
        rendered_expanded: &mut HashSet<u64>,
        selected: Option<u64>,
        highlighted: Option<u64>,
        colors: &TreeThemeColors,
        render_fn: &F,
        label_fn: &Option<std::rc::Rc<dyn Fn(&T) -> String>>,
        icon_fn: &Option<std::rc::Rc<dyn Fn(&T, bool) -> Option<IconSource>>>,
        trailing_actions_fn: &Option<std::rc::Rc<dyn Fn(&T, usize, bool) -> Vec<View>>>,
        decorate_row_fn: &Option<std::rc::Rc<dyn Fn(&T, usize, bool, View) -> View>>,
        expanded_signal: &Option<Signal<HashSet<u64>>>,
        on_select: &Option<std::rc::Rc<dyn Fn(u64)>>,
        on_context_menu: &Option<std::rc::Rc<dyn Fn(u64, &PointerEvent) -> EventResult>>,
        widget_icons: Option<WidgetIcons>,
        horizontal_overflow: bool,
        key_prefix: &str,
        drawer_transition: Transition,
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
                decorate_row_fn,
                expanded_signal,
                on_select,
                on_context_menu,
                widget_icons,
                horizontal_overflow,
                key_prefix,
                pool,
            ));

            if has_children {
                if is_expanded {
                    rendered_expanded.insert(node.id);
                }
                let drawer_key = format!("{key_prefix}children-{}", node.id);
                let keep_mounted = is_expanded
                    || prev_expanded.contains(&node.id)
                    || crate::is_size_animating_key(&drawer_key);

                let mut child_rows = Vec::new();
                if keep_mounted {
                    Self::flatten_nodes(
                        &node.children,
                        depth + 1,
                        expanded,
                        prev_expanded,
                        rendered_expanded,
                        selected,
                        highlighted,
                        colors,
                        render_fn,
                        label_fn,
                        icon_fn,
                        trailing_actions_fn,
                        decorate_row_fn,
                        expanded_signal,
                        on_select,
                        on_context_menu,
                        widget_icons,
                        horizontal_overflow,
                        key_prefix,
                        drawer_transition,
                        &mut child_rows,
                        pool,
                    );
                }

                // Height-animated drawer matching `collapsible`: expands from 0
                // to natural height and collapses cleanly back to 0 while
                // clipping rows and moving siblings below in lockstep. When
                // horizontal_overflow is enabled, open drawers expand with
                // their widest descendant while closed drawers stay at 100% so
                // hidden deep subtrees don't leave ghost horizontal scroll
                // width.
                let mut outer_style = Style::new()
                    .column()
                    .gap(Space::Px(0.0))
                    .overflow(Overflow::Hidden)
                    .flex_shrink(0.0)
                    .set_inert(!is_expanded);
                let mut inner_style = Style::new().column().gap(Space::Px(0.0)).flex_shrink(0.0);

                if horizontal_overflow && is_expanded {
                    outer_style.min_width = lumina::Dimension::Percent(100.0);
                    inner_style.min_width = lumina::Dimension::Percent(100.0);
                } else {
                    outer_style = outer_style.width_percent(100.0);
                    inner_style = inner_style.width_percent(100.0);
                }
                if !is_expanded {
                    outer_style = outer_style.height(0.0);
                }

                let inner = View::new().style(inner_style).children(child_rows);
                let drawer = View::new()
                    .key(drawer_key)
                    .style(outer_style)
                    .height_transition(drawer_transition)
                    .a11y_hidden(!is_expanded)
                    .child(inner);
                rows.push(drawer);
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
        label_fn: &Option<Rc<dyn Fn(&T) -> String>>,
        icon_fn: &Option<Rc<dyn Fn(&T, bool) -> Option<IconSource>>>,
        trailing_actions_fn: &Option<Rc<dyn Fn(&T, usize, bool) -> Vec<View>>>,
        decorate_row_fn: &Option<Rc<dyn Fn(&T, usize, bool, View) -> View>>,
        expanded_signal: &Option<Signal<HashSet<u64>>>,
        on_select: &Option<Rc<dyn Fn(u64)>>,
        on_context_menu: &Option<Rc<dyn Fn(u64, &PointerEvent) -> EventResult>>,
        widget_icons: Option<WidgetIcons>,
        horizontal_overflow: bool,
        key_prefix: &str,
        pool: &Option<SharedViewPool>,
    ) -> View {
        Self::build_row_parts(
            node.id,
            &node.data,
            depth,
            is_selected,
            is_highlighted,
            is_expanded,
            has_children,
            Some(tc.item_height),
            tc,
            render_fn,
            label_fn,
            icon_fn,
            trailing_actions_fn,
            decorate_row_fn,
            expanded_signal,
            on_select,
            on_context_menu,
            widget_icons,
            horizontal_overflow,
            key_prefix,
            pool,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build_row_parts(
        node_id: u64,
        data: &T,
        depth: usize,
        is_selected: bool,
        is_highlighted: bool,
        is_expanded: bool,
        has_children: bool,
        fixed_height: Option<f32>,
        tc: &TreeThemeColors,
        render_fn: &F,
        label_fn: &Option<Rc<dyn Fn(&T) -> String>>,
        icon_fn: &Option<Rc<dyn Fn(&T, bool) -> Option<IconSource>>>,
        trailing_actions_fn: &Option<Rc<dyn Fn(&T, usize, bool) -> Vec<View>>>,
        decorate_row_fn: &Option<Rc<dyn Fn(&T, usize, bool, View) -> View>>,
        expanded_signal: &Option<Signal<HashSet<u64>>>,
        on_select: &Option<Rc<dyn Fn(u64)>>,
        on_context_menu: &Option<Rc<dyn Fn(u64, &PointerEvent) -> EventResult>>,
        widget_icons: Option<WidgetIcons>,
        horizontal_overflow: bool,
        key_prefix: &str,
        pool: &Option<SharedViewPool>,
    ) -> View {
        let indent = depth as f32 * tc.indent_width;
        let text = if is_selected {
            tc.selected_text
        } else {
            tc.text
        };
        let a11y_label = if let Some(lf) = label_fn {
            lf(data)
        } else {
            format!("Tree item {node_id}")
        };

        // Disclosure chevron slot — owns its own full-row-height hit target so
        // clicking the arrow toggles expansion independently of row selection,
        // while the inner icon rotates 0° <-> 90° without rotating the hit box.
        let is_rtl = crate::current_direction().is_rtl();
        let chevron = if has_children {
            let source = WidgetIcons::resolve(widget_icons, |i| i.disclosure_right, '\u{25B8}');
            let open_deg = if is_rtl { -90.0 } else { 90.0 };
            let glyph = icon(source)
                .size(tc.font.size)
                .color(tc.chevron_color)
                .mirror_in_rtl(true)
                .build()
                .key(format!("{key_prefix}chevron-{node_id}"))
                .with_style(|s| {
                    s.flex_shrink(0.0)
                        .pointer_events(false)
                        .rotate_degrees(if is_expanded { open_deg } else { 0.0 })
                })
                .animate_style_changes();

            let slot_height = DISCLOSURE_SLOT_WIDTH.min(tc.item_height);
            let mut slot = View::new()
                .key(format!("{key_prefix}toggle-{node_id}"))
                .style(
                    Style::new()
                        .width(DISCLOSURE_SLOT_WIDTH)
                        .height(slot_height)
                        .corner_radius(Radius::Px(tc.item_radius))
                        .center()
                        .flex_shrink(0.0),
                )
                .child(glyph);

            if let Some(sig) = expanded_signal {
                let sig = sig.clone();
                let action_label = if is_expanded {
                    format!("Collapse {a11y_label}")
                } else {
                    format!("Expand {a11y_label}")
                };
                slot = slot
                    .with_style(|s| s.cursor(CursorStyle::Pointer))
                    .role(Role::Button)
                    .label(action_label)
                    .on_click_event(move |_| {
                        sig.update(|set| {
                            if set.contains(&node_id) {
                                set.remove(&node_id);
                            } else {
                                set.insert(node_id);
                            }
                        });
                        EventResult::Consume
                    });
                // When the row itself selects, give the chevron its own subtle
                // hover/press pill so the independent toggle boundary is clear.
                if on_select.is_some() {
                    slot = slot
                        .hover_style(StyleOverride::new().background(tc.hover_overlay))
                        .pressed_style(StyleOverride::new().background(tc.press_overlay))
                        .animate_style_changes();
                }
            } else {
                slot = slot.with_style(|s| s.pointer_events(false));
            }
            slot
        } else {
            View::new().style(
                Style::new()
                    .width(DISCLOSURE_SLOT_WIDTH)
                    .flex_shrink(0.0)
                    .pointer_events(false),
            )
        };

        // Node icon: custom icon_fn takes priority, then default folder/document from WidgetIcons
        let icon_source = if let Some(f) = icon_fn.as_ref() {
            f(data, has_children)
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
        let content_inner = {
            let _ink_guard = is_selected.then(|| {
                crate::theme::enter_selection_ink_scope(crate::theme::SelectionInks {
                    primary: tc.selected_text,
                    secondary: tc.selected_secondary_text,
                })
            });
            render_fn(data, depth, is_selected)
        };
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
        let mut row_style = Style::new()
            .row()
            .flex_shrink(0.0)
            .align(AlignItems::Center)
            .corner_radius(Radius::Px(tc.item_radius))
            .margin_inline_start(inset)
            .margin_inline_end(inset)
            .padding_inline_start(Space::Px(tc.item_padding + indent - inset))
            .padding_inline_end(Space::Px(tc.item_padding - inset))
            .gap(Space::Px(4.0))
            .background(bg)
            .text_color(text)
            .cursor(CursorStyle::Pointer);
        if let Some(h) = fixed_height {
            row_style = row_style.height(h);
        }

        let mut row_children = vec![chevron];
        if let Some(icon_view) = node_icon_view {
            row_children.push(icon_view);
        }
        row_children.push(content);

        // Trailing actions — interactive views that don't trigger row selection
        if let Some(actions_fn) = trailing_actions_fn {
            let actions = {
                let _ink_guard = is_selected.then(|| {
                    crate::theme::enter_selection_ink_scope(crate::theme::SelectionInks {
                        primary: tc.selected_text,
                        secondary: tc.selected_secondary_text,
                    })
                });
                actions_fn(data, depth, is_selected)
            };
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
            .key(format!("{key_prefix}row-{node_id}"))
            .style(row_style)
            .animate_style_changes()
            .children(row_children)
            .focusable(true)
            .tab_index(-1);

        // Hover/press (only if not selected — highlighted rows already show hover_bg)
        if !is_selected && !is_highlighted {
            row = row.hover_style(StyleOverride::new().background(tc.hover_bg));
        }

        // Row click handler: when selection is wired, clicking the row body only
        // selects (expansion belongs to the disclosure chevron). Without
        // `on_select`, clicking a branch row still toggles expansion so
        // non-selectable category trees remain clickable across the full row.
        if let Some(sel_handler) = on_select {
            let sel_handler = sel_handler.clone();
            row = row.on_click(move || {
                sel_handler(node_id);
            });
        } else if has_children && let Some(exp_sig) = expanded_signal {
            let exp_sig = exp_sig.clone();
            row = row.on_click(move || {
                exp_sig.update(|set| {
                    if set.contains(&node_id) {
                        set.remove(&node_id);
                    } else {
                        set.insert(node_id);
                    }
                });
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
        row = row
            .role(Role::TreeItem)
            .label(&a11y_label)
            .a11y_selected(is_selected);
        // Only a row with children has an expanded state to report.
        if has_children {
            row = row.a11y_expanded(is_expanded);
        }

        if let Some(decorate) = decorate_row_fn {
            decorate(data, depth, is_selected, row)
        } else {
            row
        }
    }
}

impl<T: Clone + 'static, F: Fn(&T, usize, bool) -> View + 'static> From<TreeView<T, F>> for View {
    fn from(tree: TreeView<T, F>) -> Self {
        tree.build()
    }
}

/// Rows in one page: the viewport over the mean row height, at least one.
fn page_rows(rows: &VirtualListState) -> usize {
    let viewport = rows.viewport_size().get_untracked().height;
    rows.layout()
        .filter(|layout| !layout.is_empty() && layout.total() > 0.0)
        .map(|layout| {
            let mean = layout.total() / layout.len() as f32;
            ((viewport / mean).floor() as usize).max(1)
        })
        .unwrap_or(1)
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
pub fn tree_view<T: Clone + 'static, F: Fn(&T, usize, bool) -> View + 'static>(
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
        let rgba = |c: Color| [c.linear_r(), c.linear_g(), c.linear_b(), c.alpha()];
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

        let mut event = PointerEvent::default();
        event.x = 123.5;
        event.y = 456.5;
        event.button = 1;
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
        let view = crate::theme::with_dark_theme(|| tree_view(&nodes, render_label).build());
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

    // --- Flattened row tests ---

    #[test]
    fn flatten_rows_all_expanded() {
        let nodes = sample_tree();
        let mut expanded = HashSet::new();
        expanded.insert(0);
        expanded.insert(2);

        let mut flat = Vec::new();
        flatten_rows(&nodes, 0, None, &expanded, &mut flat);

        // Root (expanded), Child A, Child B (expanded), Grandchild
        assert_eq!(flat.len(), 4);
        assert_eq!(flat[0].id, 0);
        assert_eq!(flat[0].data.depth, 0);
        assert_eq!(flat[0].data.parent_id, None);
        assert!(flat[0].data.has_children);
        assert!(flat[0].data.is_expanded);

        assert_eq!(flat[1].id, 1);
        assert_eq!(flat[1].data.depth, 1);
        assert_eq!(flat[1].data.parent_id, Some(0));
        assert!(!flat[1].data.has_children);

        assert_eq!(flat[2].id, 2);
        assert_eq!(flat[2].data.depth, 1);
        assert_eq!(flat[2].data.parent_id, Some(0));
        assert!(flat[2].data.has_children);
        assert!(flat[2].data.is_expanded);

        assert_eq!(flat[3].id, 3);
        assert_eq!(flat[3].data.depth, 2);
        assert_eq!(flat[3].data.parent_id, Some(2));
    }

    #[test]
    fn flatten_rows_partially_expanded() {
        let nodes = sample_tree();
        let mut expanded = HashSet::new();
        expanded.insert(0); // Only root expanded

        let mut flat = Vec::new();
        flatten_rows(&nodes, 0, None, &expanded, &mut flat);

        // Root (expanded), Child A, Child B (collapsed — grandchild not shown)
        assert_eq!(flat.len(), 3);
        assert_eq!(flat[0].id, 0);
        assert_eq!(flat[1].id, 1);
        assert_eq!(flat[2].id, 2);
        assert!(!flat[2].data.is_expanded);
    }

    #[test]
    fn flatten_rows_nothing_expanded() {
        let nodes = sample_tree();
        let expanded = HashSet::new();

        let mut flat = Vec::new();
        flatten_rows(&nodes, 0, None, &expanded, &mut flat);

        // Only root visible (collapsed)
        assert_eq!(flat.len(), 1);
        assert_eq!(flat[0].id, 0);
        assert!(!flat[0].data.is_expanded);
    }

    #[test]
    fn flatten_rows_empty_tree() {
        let nodes: Vec<TreeNode<String>> = vec![];
        let expanded = HashSet::new();

        let mut flat = Vec::new();
        flatten_rows(&nodes, 0, None, &expanded, &mut flat);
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
        let view = crate::theme::with_dark_theme(|| {
            tree_view(&nodes, render_label)
                .viewport_height(300.0)
                .scroll(&scroll)
                .build()
        });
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
    fn tree_virtualized_large_dataset_mounts_window_only() {
        let nodes: Vec<TreeNode<String>> = (0..5_000)
            .map(|i| TreeNode::leaf(i, format!("Node {i}")))
            .collect();
        let state = VirtualListState::new();
        let view = tree_view(&nodes, render_label)
            .key("large-tree")
            .state(&state)
            .viewport_height(300.0)
            .build();
        let mut tree = lumina::ViewTree::new(view).expect("tree");
        tree.compute_layout(300.0, 300.0).expect("layout");
        assert!(tree.view_by_key("large-tree-row-0").is_some());
        assert!(
            tree.view_by_key("large-tree-row-4999").is_none(),
            "off-screen tree nodes must stay unmounted"
        );
    }

    #[test]
    fn tree_estimated_row_heights_measure_and_stack() {
        let nodes = vec![
            TreeNode::new(0, 28.0f32)
                .children(vec![TreeNode::leaf(1, 76.0f32), TreeNode::leaf(2, 32.0f32)]),
        ];
        let state = VirtualListState::new();
        let view = tree_view(&nodes, |h, _depth, _sel| {
            View::new().style(Style::new().width(120.0).height(*h))
        })
        .key("est-tree")
        .state(&state)
        .row_extent(RowExtent::Estimated(40.0))
        .viewport_height(240.0)
        .build();

        let mut tree = lumina::ViewTree::new(view).expect("tree");
        crate::component::sync_components(&tree);
        tree.compute_layout(320.0, 240.0).expect("layout");
        let (dirty, _) = crate::widgets::virtual_list::apply_measured_row_heights(&tree);
        assert!(
            dirty,
            "measuring variable tree rows updates Fenwick heights"
        );

        let layout = state.layout().expect("measured layout");
        let h0 = layout.height(0);
        let h1 = layout.height(1);
        let h2 = layout.height(2);
        assert!(
            h1 > h0 + 40.0 && h1 > h2 + 35.0,
            "tall child ({h1}) must measure taller than siblings ({h0}, {h2})"
        );
        let (_, r0) = tree.view_by_key("est-tree-row-0").expect("row 0");
        let (_, r1) = tree.view_by_key("est-tree-row-1").expect("row 1");
        let (_, r2) = tree.view_by_key("est-tree-row-2").expect("row 2");
        assert!((r1.y - (r0.y + r0.height)).abs() < 0.5);
        assert!((r2.y - (r1.y + r1.height)).abs() < 0.5);
    }

    #[test]
    fn tree_virtualized_keyboard_navigation_and_expand_collapse() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers};
        use std::cell::Cell;

        let nodes = sample_tree();
        let expanded = Signal::new([0u64].into_iter().collect::<HashSet<_>>());
        let selected = Rc::new(Cell::new(Some(2u64)));
        let state = VirtualListState::new();

        let build = || {
            let sel_rc = Rc::clone(&selected);
            let mut tv = tree_view(&nodes, render_label)
                .key("kb-tree")
                .state(&state)
                .viewport_height(240.0)
                .expanded_signal(expanded.clone())
                .on_select(move |id| sel_rc.set(Some(id)));
            if let Some(id) = selected.get() {
                tv = tv.selected(id);
            }
            tv.build()
        };

        let mut tree = lumina::ViewTree::new(build()).expect("tree");
        tree.compute_layout(300.0, 240.0).expect("layout");
        let mut ctx = InteractionContext::new();

        // Tab focuses the tree; Right expands collapsed branch node 2.
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert!(ctx.is_focus_visible());
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, Modifiers::default()));
        assert!(
            expanded.get_untracked().contains(&2),
            "Right arrow must expand collapsed branch"
        );

        // Rebuild with expanded node 2; Down moves to Grandchild (3), Left returns to parent (2).
        tree.set_root(build()).expect("rebuild");
        tree.compute_layout(300.0, 240.0).expect("layout 2");
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Down, Modifiers::default()));
        assert_eq!(selected.get(), Some(3));

        tree.set_root(build()).expect("rebuild 2");
        tree.compute_layout(300.0, 240.0).expect("layout 3");
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
        assert_eq!(
            selected.get(),
            Some(2),
            "Left on leaf moves selection to parent"
        );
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

    #[test]
    fn tree_branch_expand_and_collapse_animate_drawer_height_and_move_siblings() {
        use lumina::{InteractionContext, Rect, ViewTree};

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
        let nodes = vec![
            TreeNode::new(10, "Branch").children(vec![
                TreeNode::leaf(11, "Child 1"),
                TreeNode::leaf(12, "Child 2"),
                TreeNode::leaf(13, "Child 3"),
            ]),
            TreeNode::leaf(20, "Sibling Below"),
        ];
        let expanded = Signal::new(HashSet::<u64>::new());
        let theme = crate::theme::FrostedTheme::new();
        let row_h = theme.list().item_height;
        let drawer_key = format!("tree-{:?}-children-10", expanded.id());
        let sibling_key = format!("tree-{:?}-row-20", expanded.id());
        let child_key = format!("tree-{:?}-row-11", expanded.id());

        let build = || {
            tree_view(&nodes, |name, _, _| crate::label(*name).build())
                .expanded_signal(expanded.clone())
                .theme(&theme)
                .build()
        };
        let bounds = |tree: &ViewTree, key: &str| -> Rect { tree.view_by_key(key).expect(key).1 };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build()).expect("tree");
        ctx.layout_frame(&mut tree, 260.0, 400.0, DT, &mut NoText)
            .expect("layout 0");
        crate::apply_measured_sizes(&tree);

        assert!(!tree.has_animating_sizes());
        assert_eq!(bounds(&tree, &drawer_key).height, 0.0);
        assert!((bounds(&tree, &sibling_key).y - row_h).abs() < 0.5);

        // Expand branch: drawer springs from 0 toward 3 * row_h, sibling moves in lockstep.
        expanded.update(|s| {
            s.insert(10);
        });
        tree.set_root(build()).expect("expand");
        ctx.layout_frame(&mut tree, 260.0, 400.0, DT, &mut NoText)
            .expect("expand frame");
        crate::apply_measured_sizes(&tree);

        assert!(tree.has_animating_sizes());
        let open_mid = bounds(&tree, &drawer_key).height;
        let full_h = 3.0 * row_h;
        assert!(
            open_mid > 0.0 && open_mid < full_h,
            "expected mid-flight opening height in (0, {full_h}), got {open_mid}"
        );
        assert!(
            (bounds(&tree, &sibling_key).y - (row_h + open_mid)).abs() < 0.5,
            "sibling row must stay flush below animating tree drawer"
        );

        // Settle open.
        for _ in 0..300 {
            ctx.layout_frame(&mut tree, 260.0, 400.0, DT, &mut NoText)
                .expect("settle open");
            crate::apply_measured_sizes(&tree);
            if !tree.has_animating_sizes() {
                break;
            }
        }
        assert!(!tree.has_animating_sizes());
        assert!((bounds(&tree, &drawer_key).height - full_h).abs() < 0.5);

        // Collapse branch: drawer springs back down with children still mounted
        // (even across per-frame rebuilds like InspectorPanel!).
        expanded.update(|s| {
            s.remove(&10);
        });
        tree.set_root(build()).expect("collapse 1");
        ctx.layout_frame(&mut tree, 260.0, 400.0, DT, &mut NoText)
            .expect("collapse frame 1");
        crate::apply_measured_sizes(&tree);

        assert!(tree.has_animating_sizes());
        assert!(
            tree.view_by_key(&child_key).is_some(),
            "closing drawer must keep children mounted on collapse frame"
        );
        let close_mid_1 = bounds(&tree, &drawer_key).height;
        assert!(
            close_mid_1 > 0.0 && close_mid_1 < full_h,
            "expected mid-flight closing height, got {close_mid_1}"
        );

        // Rebuild again mid-close (simulating InspectorPanel / LiveConnect per-frame rebuild):
        // children stay mounted while the size spring is still running.
        tree.set_root(build()).expect("collapse rebuild");
        ctx.layout_frame(&mut tree, 260.0, 400.0, DT, &mut NoText)
            .expect("collapse frame 2");
        crate::apply_measured_sizes(&tree);
        assert!(
            tree.view_by_key(&child_key).is_some(),
            "closing drawer must stay populated across mid-flight rebuilds"
        );

        // Settle closed.
        for _ in 0..300 {
            ctx.layout_frame(&mut tree, 260.0, 400.0, DT, &mut NoText)
                .expect("settle close");
            crate::apply_measured_sizes(&tree);
            if !tree.has_animating_sizes() {
                break;
            }
        }
        assert!(!tree.has_animating_sizes());
        assert_eq!(bounds(&tree, &drawer_key).height, 0.0);
        assert!((bounds(&tree, &sibling_key).y - row_h).abs() < 0.5);

        // Once settled closed, a subsequent rebuild drops collapsed children so
        // settled collapsed subtrees carry zero layout cost.
        tree.set_root(build()).expect("post-settle rebuild");
        ctx.layout_frame(&mut tree, 260.0, 400.0, DT, &mut NoText)
            .expect("post-settle layout");
        assert!(
            tree.view_by_key(&child_key).is_none(),
            "settled collapsed drawer must not keep mounting hidden children"
        );
    }

    #[test]
    fn clicking_selectable_parent_row_selects_without_toggling_expansion() {
        use crate::widgets::pointer_test_support::{click_center, laid_out};

        let nodes = sample_tree();
        // Root (0) and Child B (2) start expanded; Child B has a Grandchild (3).
        let expanded = Signal::new([0u64, 2u64].into_iter().collect::<HashSet<_>>());
        let selected = Rc::new(Cell::new(None::<u64>));
        let row_key = format!("tree-{:?}-row-2", expanded.id());
        let toggle_key = format!("tree-{:?}-toggle-2", expanded.id());

        let build = || {
            let selected = selected.clone();
            tree_view(&nodes, render_label)
                .expanded_signal(expanded.clone())
                .on_select(move |id| selected.set(Some(id)))
                .build()
        };

        let mut tree = laid_out(build(), 300.0, 400.0);
        let (row_id, _) = tree.view_by_key(&row_key).expect("Child B row");

        // Clicking the row body selects the open parent without collapsing it.
        click_center(&mut tree, row_id);
        assert_eq!(selected.get(), Some(2));
        assert!(
            expanded.get_untracked().contains(&2),
            "selecting an open parent row must keep it expanded"
        );

        // Clicking the disclosure chevron collapses it without firing on_select.
        selected.set(None);
        let (toggle_id, toggle_bounds) = tree.view_by_key(&toggle_key).expect("Child B chevron");
        assert!(
            toggle_bounds.width >= 24.0 && toggle_bounds.height >= 24.0,
            "disclosure chevron must meet 24x24px minimum target size, got {}x{}",
            toggle_bounds.width,
            toggle_bounds.height
        );
        let mut has_hover_and_pressed = false;
        tree.for_each_view(|v| {
            if v.id() == toggle_id
                && let Some(is) = v.interactive_styles()
            {
                has_hover_and_pressed = is.hover().is_some() && is.pressed().is_some();
            }
        });
        assert!(
            has_hover_and_pressed,
            "selectable tree chevron must show its own hover/press pill"
        );
        click_center(&mut tree, toggle_id);
        assert_eq!(
            selected.get(),
            None,
            "clicking the disclosure chevron must not change selection"
        );
        assert!(
            !expanded.get_untracked().contains(&2),
            "clicking the disclosure chevron must collapse an open parent"
        );

        // Clicking the collapsed parent's row body selects it without re-opening it.
        let mut tree = laid_out(build(), 300.0, 400.0);
        let (row_id, _) = tree.view_by_key(&row_key).expect("Child B row");
        click_center(&mut tree, row_id);
        assert_eq!(selected.get(), Some(2));
        assert!(
            !expanded.get_untracked().contains(&2),
            "selecting a collapsed parent row must leave it collapsed"
        );

        // Clicking the chevron again re-expands it without firing on_select.
        selected.set(None);
        let (toggle_id, _) = tree.view_by_key(&toggle_key).expect("Child B chevron");
        click_center(&mut tree, toggle_id);
        assert_eq!(selected.get(), None);
        assert!(
            expanded.get_untracked().contains(&2),
            "clicking the disclosure chevron must re-expand a collapsed parent"
        );
    }

    #[test]
    fn non_selectable_tree_row_and_chevron_each_toggle_once() {
        use crate::widgets::pointer_test_support::{click_center, laid_out};

        let nodes = sample_tree();
        let expanded = Signal::new([0u64, 2u64].into_iter().collect::<HashSet<_>>());
        let row_key = format!("tree-{:?}-row-2", expanded.id());
        let toggle_key = format!("tree-{:?}-toggle-2", expanded.id());

        let build = || {
            tree_view(&nodes, render_label)
                .expanded_signal(expanded.clone())
                .build()
        };

        // Without on_select, clicking the row body collapses the branch.
        let mut tree = laid_out(build(), 300.0, 400.0);
        let (row_id, _) = tree.view_by_key(&row_key).expect("Child B row");
        click_center(&mut tree, row_id);
        assert!(!expanded.get_untracked().contains(&2));

        // Clicking the chevron toggles once (must not bubble and double-toggle),
        // and carries no separate nested hover pill since the whole row toggles.
        let mut tree = laid_out(build(), 300.0, 400.0);
        let (toggle_id, _) = tree.view_by_key(&toggle_key).expect("Child B chevron");
        let mut has_hover = false;
        tree.for_each_view(|v| {
            if v.id() == toggle_id
                && let Some(is) = v.interactive_styles()
            {
                has_hover = is.hover().is_some();
            }
        });
        assert!(
            !has_hover,
            "non-selectable tree chevron must not draw a nested hover pill"
        );
        click_center(&mut tree, toggle_id);
        assert!(expanded.get_untracked().contains(&2));
    }

    #[test]
    fn virtualized_selectable_parent_row_selects_without_collapsing() {
        use crate::widgets::pointer_test_support::{click_center, laid_out};

        let nodes = sample_tree();
        let expanded = Signal::new([0u64, 2u64].into_iter().collect::<HashSet<_>>());
        let scroll = Signal::new(ScrollState::new());
        let selected = Rc::new(Cell::new(None::<u64>));

        let view = {
            let selected = selected.clone();
            tree_view(&nodes, render_label)
                .viewport_height(300.0)
                .scroll(&scroll)
                .expanded_signal(expanded.clone())
                .on_select(move |id| selected.set(Some(id)))
                .build()
        };

        let mut tree = laid_out(view, 300.0, 300.0);
        let (row_id, _) = tree
            .view_by_key("tree-row-2")
            .expect("virtualized Child B row");
        click_center(&mut tree, row_id);
        assert_eq!(selected.get(), Some(2));
        assert!(expanded.get_untracked().contains(&2));

        selected.set(None);
        let (toggle_id, _) = tree
            .view_by_key("tree-toggle-2")
            .expect("virtualized Child B chevron");
        click_center(&mut tree, toggle_id);
        assert_eq!(selected.get(), None);
        assert!(!expanded.get_untracked().contains(&2));
    }

    #[test]
    fn decorate_row_wraps_both_standard_and_virtualized_rows() {
        let nodes = sample_tree();
        let expanded = Signal::new([0u64, 2u64].into_iter().collect::<HashSet<_>>());
        let std_view = tree_view(&nodes, render_label)
            .expanded_signal(expanded.clone())
            .decorate_row(|data, _depth, _sel, row| {
                View::new()
                    .child(View::new().key(format!("marker-{data}")))
                    .child(row)
            })
            .build();
        let std_tree = lumina::ViewTree::new(std_view).expect("standard tree");
        assert!(std_tree.find_view_by_key("marker-Root").is_some());
        assert!(std_tree.find_view_by_key("marker-Child B").is_some());

        let scroll = Signal::new(ScrollState::new());
        let virt_view = tree_view(&nodes, render_label)
            .viewport_height(300.0)
            .scroll(&scroll)
            .expanded_signal(expanded)
            .decorate_row(|data, _depth, _sel, row| {
                View::new()
                    .child(View::new().key(format!("vmarker-{data}")))
                    .child(row)
            })
            .build();
        let virt_tree = lumina::ViewTree::new(virt_view).expect("virtualized tree");
        assert!(virt_tree.find_view_by_key("vmarker-Root").is_some());
        assert!(virt_tree.find_view_by_key("vmarker-Child B").is_some());
    }
}
