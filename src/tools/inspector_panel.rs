//! Interactive inspector panel for lumina-ui applications.
//!
//! `InspectorPanel` is Tier 2 of the Visual Inspector — it wraps lumina's core
//! `Inspector` (Tier 1) with lumina-ui widgets to provide:
//!
//! - **Element tree** — hierarchical view of the application's widget tree with
//!   expand/collapse, search filtering, and selection
//! - **Tabbed properties** — Layout, Style, and State tabs with collapsible
//!   sections, color swatches, and box model diagram
//! - **Live editing** — property edits are emitted as [`PropertyEdit`] commands
//!   for the application to apply
//! - **Dockable panel** — right-docked by default, resizable, collapsible
//!
//! # Usage
//!
//! ```ignore
//! use lumina_ui::tools::InspectorPanel;
//!
//! let mut panel = InspectorPanel::new();
//!
//! // In your event handler:
//! if f12_pressed { panel.toggle(); }
//!
//! // Once per frame — that's it:
//! panel.update(&mut view_tree, &inspector);
//! ```

use std::collections::HashSet;

use lumina::tools::{Inspector, InspectorData, WidgetSnapshot};
use lumina::{
    AlignItems, Color, CursorStyle, Overflow, OverlayLayer, Position, Radius, Shape, Signal, Style,
    StyleOverride, Transition, View, ViewId, ViewTree,
};

use crate::icons::WidgetIcons;
use crate::layout::{label, spacer, vstack};
use crate::theme::{Space, TextTier, Theme, ThemeContext};
use crate::widgets::{
    IconSource, ScrollAxis, ScrollController, TextFieldState, TreeNode, icon, scroll_view,
    split_view, text_input, tree_view,
};

use super::element_tree::{
    ElementInfo, RowColors, filter_nodes, render_element_node, snapshot_to_nodes,
};
use super::property_panel::{PropertyColors, default_expanded_sections, property_tabs};
use super::{DockSide, ToolText};

// =============================================================================
// Configuration
// =============================================================================

const DEFAULT_WIDTH: f32 = 280.0;
const MIN_WIDTH: f32 = 220.0;
const MAX_WIDTH_FRACTION: f32 = 0.5;

/// Overlay key used for the panel's ViewTree on the app's tree.
const OVERLAY_KEY: &str = "__inspector_panel";
/// Overlay key for the element highlight (renders below the panel).
const HIGHLIGHT_KEY: &str = "__inspector_highlight";

// =============================================================================
// InspectorColors
// =============================================================================

/// Theme-derived color palette for the inspector panel chrome.
///
/// Follows the `from_theme()` snapshot pattern used by other widgets
/// (e.g. `TreeThemeColors`, `ButtonThemeColors`).
struct InspectorColors {
    panel_bg: Color,
    text: Color,
    header_bg: Color,
    badge_bg: Color,
    badge_text: Color,
    close_color: Color,
    empty_color: Color,
    resize_handle: Color,
    resize_hover: Color,
    accent_border: Color,
    shadow_color: Color,
    rows: RowColors,
}

impl InspectorColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let c = theme.colors();
        Self {
            panel_bg: c.surface,
            text: c.text,
            header_bg: c.surface_elevated,
            badge_bg: c.primary,
            badge_text: Color::WHITE,
            close_color: c.text_secondary,
            empty_color: c.text_secondary,
            resize_handle: c.divider,
            resize_hover: c.primary.with_alpha(0.25),
            accent_border: c.primary.with_alpha(0.15),
            shadow_color: Color::BLACK.with_alpha(0.24),
            rows: RowColors::from_theme(theme),
        }
    }
}

// =============================================================================
// PropertyEdit
// =============================================================================

/// A property edit command produced by the inspector panel.
///
/// When a user edits a property value in the panel, a `PropertyEdit` is created.
/// The application can retrieve pending edits via [`InspectorPanel::drain_edits`]
/// and apply them to its view tree or state.
#[derive(Debug, Clone)]
pub struct PropertyEdit {
    /// The ViewId of the element being edited.
    pub view_id: u64,
    /// The property name (e.g. "padding_top", "background", "opacity").
    pub property: String,
    /// The original value (for undo).
    pub old_value: String,
    /// The new value.
    pub new_value: String,
}

// =============================================================================
// InspectorPanel
// =============================================================================

/// Interactive inspector panel for debugging lumina-ui applications.
///
/// The panel manages its own [`ViewTree`] as an overlay on the application tree.
/// Call [`update`](Self::update) once per frame — it handles snapshot capture,
/// property lookup, view rebuilding, and overlay management automatically.
///
/// See [module docs](self) for usage examples.
pub struct InspectorPanel {
    // ── Visibility & Layout ─────────────────────────────────────────────
    visible: bool,
    /// Signal mirror of `visible` for use in event handler closures (close button).
    visible_signal: Signal<bool>,
    width: Signal<f32>,
    dock_side: DockSide,
    dark_mode: bool,
    /// Whether element picking mode is active (hover highlights + click-to-select).
    picking: bool,
    /// Signal mirror of `picking` for use in the header button closure.
    picking_signal: Signal<bool>,

    /// Viewport width from the app tree, used by the resize handle closure.
    viewport_width: Signal<f32>,

    // ── Widget State (Signals for widget binding) ───────────────────────
    active_tab: Signal<usize>,
    selected_node: Signal<Option<u64>>,
    expanded_nodes: Signal<HashSet<u64>>,
    expanded_sections: Signal<HashSet<&'static str>>,
    search_query: TextFieldState,

    // ── Scroll Controllers ──────────────────────────────────────────────
    tree_scroll: ScrollController,
    property_scroll: ScrollController,
    /// Split ratio between tree view and property panel (0.0–1.0).
    split_ratio: Signal<f32>,
    /// Last active property tab index, for resetting scroll on tab switch.
    last_property_tab: usize,

    // ── Inspector Sync ────────────────────────────────────────────────
    /// Last selection we pushed to Inspector, to avoid ping-pong.
    last_synced_selection: Option<u64>,
    /// Selection most recently scrolled into view in the element tree.
    last_revealed_selection: std::cell::Cell<Option<u64>>,
    /// Hovered view ID from Inspector (mouse targeting in the app).
    hovered_node: Option<u64>,
    /// Current cursor position in logical pixels (set by the app).
    cursor_pos: (f32, f32),

    // ── App Data (refreshed each frame) ─────────────────────────────────
    snapshot: Option<WidgetSnapshot>,
    selected_data: Option<InspectorData>,

    // ── Edit History ────────────────────────────────────────────────────
    pending_edits: Vec<PropertyEdit>,
}

impl InspectorPanel {
    /// Creates a new inspector panel.
    ///
    /// The panel starts hidden — call [`toggle`](Self::toggle) to show it.
    /// Defaults to dark mode (appropriate for dev tools).
    pub fn new() -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(0);

        Self {
            visible: false,
            visible_signal: Signal::new(false),
            width: Signal::new(DEFAULT_WIDTH),
            dock_side: DockSide::Right,
            dark_mode: true,
            picking: false,
            picking_signal: Signal::new(false),

            viewport_width: Signal::new(900.0),

            active_tab: Signal::new(0),
            selected_node: Signal::new(None),
            expanded_nodes: Signal::new(expanded),
            expanded_sections: Signal::new(default_expanded_sections()),
            search_query: TextFieldState::new(""),

            tree_scroll: ScrollController::both(0.0, 0.0, 0.0, 0.0).key_prefix("tree"),
            property_scroll: ScrollController::new(300.0, 800.0).key_prefix("props"),
            split_ratio: Signal::new(0.5),
            last_property_tab: 0,

            last_synced_selection: None,
            last_revealed_selection: std::cell::Cell::new(None),
            hovered_node: None,
            cursor_pos: (0.0, 0.0),

            snapshot: None,
            selected_data: None,

            pending_edits: Vec::new(),
        }
    }

    // ── Primary API ─────────────────────────────────────────────────────

    /// Update the inspector panel for the current frame.
    ///
    /// This single call handles everything:
    /// 1. Captures a snapshot of the app tree for the element tree display
    /// 2. Reads detailed properties for the selected element
    /// 3. Rebuilds the panel's UI
    /// 4. Manages the overlay on `tree` (adds, updates, or removes it)
    ///
    /// Call this once per frame, typically right before rendering.
    /// The panel renders as an overlay — it does not modify the app's views.
    pub fn update(&mut self, tree: &mut ViewTree, inspector: &mut Inspector) {
        // Sync visibility from signal (close button sets it)
        if !self.visible_signal.get() && self.visible {
            self.visible = false;
        }

        // Sync picking from signal (header button sets it)
        self.picking = self.picking_signal.get();

        if !self.visible {
            tree.remove_overlay(OVERLAY_KEY);
            tree.remove_overlay(HIGHLIGHT_KEY);
            inspector.disable();
            self.last_revealed_selection.set(None);
            return;
        }

        // Enable Inspector when panel is visible
        if !inspector.is_enabled() {
            inspector.enable();
            // Disable Tier 1's own info/badge panels — Tier 2 handles display
            inspector.config_mut().show_info_panel = false;
            inspector.config_mut().show_badge = false;
        }

        // 1. Hover tracking — only in picking mode and outside the panel area
        if self.picking {
            if self.cursor_in_panel(tree) {
                inspector.clear_hover();
            } else {
                inspector.update_hover(self.cursor_pos.0, self.cursor_pos.1, tree);
            }
        } else {
            inspector.clear_hover();
        }

        // 2. Capture snapshot + selected element data
        self.snapshot = Some(tree.snapshot());

        // Bidirectional selection sync:
        // - If the panel's selection changed (user clicked tree), push to Inspector
        // - If the Inspector's selection changed (user clicked app), pull to panel
        let panel_sel = self.selected_node.get();
        let inspector_sel = inspector.selected().map(|id| id.0);

        if panel_sel != self.last_synced_selection && panel_sel != inspector_sel {
            // Panel selection changed — push to Inspector
            match panel_sel {
                Some(id) => inspector.select(ViewId(id)),
                None => inspector.clear_selection(),
            }
            self.last_synced_selection = panel_sel;
        } else if inspector_sel != self.last_synced_selection {
            // Inspector selection changed (user clicked in app) — pull to panel
            // and expand ancestors so the selected node is visible in the tree
            self.selected_node.set(inspector_sel);
            self.last_synced_selection = inspector_sel;
            if let (Some(id), Some(snapshot)) = (inspector_sel, &self.snapshot) {
                self.expand_ancestors(snapshot, id);
            }
        }

        // Read hover state from Inspector for tree highlighting
        self.hovered_node = inspector.hovered().map(|id| id.0);

        if let Some(node_id) = self.selected_node.get() {
            self.selected_data = inspector.inspect(ViewId(node_id), tree);
        } else {
            self.selected_data = None;
        }

        // 3. Compute viewport width and store in signal for resize handle
        let viewport_w = tree.cached_bounds().map(|b| b.width).unwrap_or(900.0);
        self.viewport_width.set(viewport_w);

        // 4. Build the element highlight overlay (only in picking mode)
        if self.picking {
            self.update_highlight_overlay(tree, inspector, viewport_w);
        } else {
            tree.remove_overlay(HIGHLIGHT_KEY);
        }

        // 5. Reset property scroll when tab changes
        let current_tab = self.active_tab.get();
        if current_tab != self.last_property_tab {
            self.last_property_tab = current_tab;
            self.property_scroll.set_offset(0.0);
        }

        // 6. Build the panel view
        let Some(overlay_view) = self.build_overlay_view() else {
            return;
        };

        // 7. Compute the offset to position the panel at the correct edge
        let panel_w = self.width.get();
        let offset_x = match self.dock_side {
            DockSide::Right => viewport_w - panel_w,
            DockSide::Left => 0.0,
        };

        // 8. Update or create the panel overlay
        if let Some(overlay_tree) = tree.overlay_mut(OVERLAY_KEY) {
            // The panel's scroll views registered themselves during build;
            // drive them against the overlay tree, which the runner's own
            // per-frame drive never sees.
            crate::scroll_registry::drive_bounds(overlay_tree);

            let _ = overlay_tree.set_root(overlay_view);

            // Apply scroll offsets after set_root so the keyed views exist.
            crate::scroll_registry::snap_offsets(overlay_tree);
            crate::scroll_registry::drive_fades(overlay_tree);

            overlay_tree.set_transform(lumina::RenderTransform {
                offset: (offset_x, 0.0),
                scale: 1.0,
                opacity: 1.0,
                pivot: None,
                force_rtt: false,
            });
        } else if let Ok(mut overlay_tree) = ViewTree::new(overlay_view) {
            overlay_tree.set_transform(lumina::RenderTransform {
                offset: (offset_x, 0.0),
                scale: 1.0,
                opacity: 1.0,
                pivot: None,
                force_rtt: false,
            });
            tree.set_overlay(OverlayLayer::new(OVERLAY_KEY, overlay_tree).z_index(1000));
        }
    }

    // ── Visibility ──────────────────────────────────────────────────────

    /// Toggle panel visibility.
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        self.visible_signal.set(self.visible);
    }

    /// Whether the panel is currently visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Set panel visibility directly.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.visible_signal.set(visible);
    }

    // ── Panel sizing ────────────────────────────────────────────────────

    /// Current panel width in pixels.
    pub fn width(&self) -> f32 {
        self.width.get()
    }

    /// Set the panel width, clamped to `[220, viewport_width * 0.5]`.
    pub fn set_width(&mut self, width: f32, viewport_width: f32) {
        let max = viewport_width * MAX_WIDTH_FRACTION;
        self.width.set(width.clamp(MIN_WIDTH, max));
    }

    /// Which side the panel is docked to.
    pub fn dock_side(&self) -> DockSide {
        self.dock_side
    }

    /// Dock the panel to a different side.
    pub fn set_dock_side(&mut self, side: DockSide) {
        self.dock_side = side;
    }

    // ── Dark Mode ───────────────────────────────────────────────────────

    /// Set dark mode for the inspector panel.
    ///
    /// Default is `true` — dev tools typically use a dark theme.
    pub fn set_dark_mode(&mut self, dark: bool) {
        self.dark_mode = dark;
    }

    // ── Picking Mode ─────────────────────────────────────────────────────

    /// Toggle element picking mode.
    ///
    /// When active, hovering over app elements shows highlight overlays
    /// and clicking selects the element. Off by default — the user can
    /// browse the app normally while the panel is open.
    pub fn toggle_picking(&mut self) {
        self.picking = !self.picking;
        self.picking_signal.set(self.picking);
    }

    /// Whether element picking mode is currently active.
    pub fn is_picking(&self) -> bool {
        self.picking || self.picking_signal.get()
    }

    // ── Selection ───────────────────────────────────────────────────────

    /// Currently selected element's ViewId, if any.
    pub fn selected(&self) -> Option<u64> {
        self.selected_node.get()
    }

    /// Programmatically select an element by ViewId.
    pub fn select(&self, id: u64) {
        self.selected_node.set(Some(id));
    }

    /// Clear the current selection.
    pub fn clear_selection(&self) {
        self.selected_node.set(None);
    }

    // ── Cursor / Hover ────────────────────────────────────────────────

    /// Update the cursor position in logical pixels.
    ///
    /// Call this from `CursorMoved` events. The panel uses the cursor
    /// position to drive Inspector hover highlighting and to determine
    /// whether the cursor is over the panel or the app content.
    pub fn set_cursor_position(&mut self, x: f32, y: f32) {
        self.cursor_pos = (x, y);
    }

    /// Handle a left-click event for element picking.
    ///
    /// If the panel is visible, picking mode is active, and the cursor is over
    /// the app content (not the panel), selects the element under the cursor
    /// via the Inspector, exits one-shot picking mode, and returns `true` so
    /// the caller can consume the click instead of activating the underlying
    /// widget.
    pub fn handle_click(&mut self, tree: &ViewTree, inspector: &mut Inspector) -> bool {
        if !self.visible || !self.is_picking() || self.cursor_in_panel(tree) {
            return false;
        }
        if !inspector.is_enabled() {
            inspector.enable();
        }
        inspector.update_hover(self.cursor_pos.0, self.cursor_pos.1, tree);
        inspector.handle_click(tree);
        let picked = inspector.selected().map(|id| id.0);
        self.selected_node.set(picked);
        self.last_synced_selection = picked;
        if let (Some(id), Some(snapshot)) = (picked, &self.snapshot) {
            self.expand_ancestors(snapshot, id);
        }
        // Auto-disable picking after selection (one-shot pick)
        self.picking = false;
        self.picking_signal.set(false);
        true
    }

    /// Whether the cursor is currently over the panel area.
    fn cursor_in_panel(&self, tree: &ViewTree) -> bool {
        let viewport_w = tree.cached_bounds().map(|b| b.width).unwrap_or(900.0);
        let panel_w = self.width.get();
        match self.dock_side {
            DockSide::Right => self.cursor_pos.0 >= viewport_w - panel_w,
            DockSide::Left => self.cursor_pos.0 <= panel_w,
        }
    }

    // ── Live Editing ────────────────────────────────────────────────────

    /// Drain all pending property edits.
    pub fn drain_edits(&mut self) -> Vec<PropertyEdit> {
        std::mem::take(&mut self.pending_edits)
    }

    // ── Private: View Building ──────────────────────────────────────────

    /// Expands all ancestors of `target_id` in the tree so it becomes visible.
    fn expand_ancestors(&self, snapshot: &WidgetSnapshot, target_id: u64) {
        let mut path = Vec::new();
        if Self::find_path(snapshot, target_id, &mut path) {
            self.expanded_nodes.update(|set| {
                for id in path {
                    set.insert(id);
                }
            });
        }
    }

    /// Expands collapsed ancestors and smoothly scrolls the element tree so
    /// `selected` is visible, firing once per selection change once the tree
    /// viewport has been measured.
    fn reveal_selected_row(&self, nodes: &[TreeNode<ElementInfo>], selected: Option<u64>) {
        let Some(target_id) = selected else {
            self.last_revealed_selection.set(None);
            return;
        };
        if self.last_revealed_selection.get() == Some(target_id) {
            return;
        }

        let mut ancestors = Vec::new();
        if find_tree_node_ancestors(nodes, target_id, &mut ancestors) && !ancestors.is_empty() {
            let needs_expand = self
                .expanded_nodes
                .with_untracked(|set| ancestors.iter().any(|id| !set.contains(id)));
            if needs_expand {
                self.expanded_nodes.update(|set| set.extend(ancestors));
            }
        }

        let signal = self.tree_scroll.scroll_signal();
        let mut scroll = signal.get_untracked();
        let viewport_h = scroll.viewport_height();
        if viewport_h <= 0.0 {
            return;
        }

        let expanded = self.expanded_nodes.get_untracked();
        let Some((row_index, depth)) = find_visible_tree_row(nodes, &expanded, target_id) else {
            return;
        };

        let item_height = if self.dark_mode {
            ThemeContext::current_dark().list().item_height
        } else {
            ThemeContext::current_theme().list().item_height
        };
        scroll.scroll_to_item_ex(row_index, item_height, viewport_h, true);

        let viewport_w = scroll.viewport_width();
        if viewport_w > 0.0 {
            let indent_x = depth as f32 * 14.0;
            let cur_x = scroll.offset_x();
            if indent_x < cur_x {
                scroll.scroll_to_x((indent_x - 8.0).max(0.0), true);
            } else if indent_x + 120.0 > cur_x + viewport_w {
                scroll.scroll_to_x((indent_x + 120.0 - viewport_w).max(0.0), true);
            }
        }

        signal.set_quiet(scroll);
        self.last_revealed_selection.set(Some(target_id));
    }

    /// Finds the path of ancestor IDs from root to the node with `target_id`.
    /// Returns true if found, with `path` containing ancestor IDs (not the target itself).
    fn find_path(node: &WidgetSnapshot, target_id: u64, path: &mut Vec<u64>) -> bool {
        if node.id == target_id {
            return true;
        }
        path.push(node.id);
        for child in &node.children {
            if Self::find_path(child, target_id, path) {
                return true;
            }
        }
        path.pop();
        false
    }

    /// Builds and manages the element highlight overlay.
    ///
    /// This renders colored rectangles (bounds, padding, margin) over the
    /// hovered or selected element in the app. It's a ViewTree overlay that
    /// renders BEFORE the panel overlay, so the panel always stays on top.
    fn update_highlight_overlay(
        &self,
        tree: &mut ViewTree,
        inspector: &Inspector,
        viewport_w: f32,
    ) {
        // Determine which element to highlight: selected takes priority
        let data = if let Some(sel_id) = inspector.selected() {
            inspector.inspect(sel_id, tree)
        } else if let Some(hov_id) = inspector.hovered() {
            inspector.inspect(hov_id, tree)
        } else {
            tree.remove_overlay(HIGHLIGHT_KEY);
            return;
        };

        let Some(data) = data else {
            tree.remove_overlay(HIGHLIGHT_KEY);
            return;
        };

        let viewport_h = tree.cached_bounds().map(|b| b.height).unwrap_or(600.0);

        let is_selection = inspector.selected().is_some();

        // Build highlight views as absolutely-positioned colored rectangles
        let mut children: Vec<View> = Vec::new();

        let bounds = &data.bounds;
        let [pt, pr, pb, pl] = data.padding;
        let [mt, mr, mb, ml] = data.margin;

        // Margin area (outermost, orange tint)
        let has_margin = mt > 0.0 || mr > 0.0 || mb > 0.0 || ml > 0.0;
        if has_margin {
            children.push(
                View::new().style(
                    Style::new()
                        .position(Position::Absolute)
                        .left(bounds.x - ml)
                        .top(bounds.y - mt)
                        .width(bounds.width + ml + mr)
                        .height(bounds.height + mt + mb)
                        .background(Color::srgba(0.96, 0.65, 0.25, 0.15))
                        .pointer_events(false),
                ),
            );
        }

        // Padding area (green tint)
        let has_padding = pt > 0.0 || pr > 0.0 || pb > 0.0 || pl > 0.0;
        if has_padding {
            children.push(
                View::new().style(
                    Style::new()
                        .position(Position::Absolute)
                        .left(bounds.x)
                        .top(bounds.y)
                        .width(bounds.width)
                        .height(bounds.height)
                        .background(Color::srgba(0.39, 0.78, 0.47, 0.15))
                        .pointer_events(false),
                ),
            );
        }

        // Content area (blue outline for hover, magenta for selection)
        let border_color = if is_selection {
            Color::srgba(0.93, 0.2, 0.93, 0.8)
        } else {
            Color::srgba(0.31, 0.55, 1.0, 0.6)
        };
        let content_x = bounds.x + pl;
        let content_y = bounds.y + pt;
        let content_w = (bounds.width - pl - pr).max(0.0);
        let content_h = (bounds.height - pt - pb).max(0.0);

        children.push(
            View::new().style(
                Style::new()
                    .position(Position::Absolute)
                    .left(content_x)
                    .top(content_y)
                    .width(content_w)
                    .height(content_h)
                    .background(Color::srgba(0.31, 0.55, 1.0, 0.08))
                    .border_top(2.0, border_color)
                    .border_right(2.0, border_color)
                    .border_bottom(2.0, border_color)
                    .border_left(2.0, border_color)
                    .pointer_events(false),
            ),
        );

        // Clip to app area (exclude panel region)
        let panel_w = self.width.get();
        let app_w = match self.dock_side {
            DockSide::Right => viewport_w - panel_w,
            DockSide::Left => viewport_w - panel_w,
        };

        let highlight_view = View::new()
            .key("__inspector_highlight")
            .style(
                Style::new()
                    .width(app_w)
                    .height(viewport_h)
                    .overflow(Overflow::Hidden)
                    .pointer_events(false),
            )
            .children(children);

        // Offset for left-docked panel
        let highlight_offset_x = match self.dock_side {
            DockSide::Right => 0.0,
            DockSide::Left => panel_w,
        };

        if let Some(overlay_tree) = tree.overlay_mut(HIGHLIGHT_KEY) {
            let _ = overlay_tree.set_root(highlight_view);
            overlay_tree.set_transform(lumina::RenderTransform {
                offset: (highlight_offset_x, 0.0),
                scale: 1.0,
                opacity: 1.0,
                pivot: None,
                force_rtt: false,
            });
        } else if let Ok(mut overlay_tree) = ViewTree::new(highlight_view) {
            overlay_tree.set_transform(lumina::RenderTransform {
                offset: (highlight_offset_x, 0.0),
                scale: 1.0,
                opacity: 1.0,
                pivot: None,
                force_rtt: false,
            });
            tree.set_overlay(OverlayLayer::new(HIGHLIGHT_KEY, overlay_tree).z_index(999));
        }
    }

    fn resolve_colors(&self) -> InspectorColors {
        let theme = if self.dark_mode {
            ThemeContext::current_dark()
        } else {
            ThemeContext::current_light()
        };
        InspectorColors::from_theme(&*theme)
    }

    fn resolve_property_colors(&self) -> PropertyColors {
        let theme = if self.dark_mode {
            ThemeContext::current_dark()
        } else {
            ThemeContext::current_light()
        };
        PropertyColors::from_theme(&*theme)
    }

    fn build_overlay_view(&self) -> Option<View> {
        // Scope generated widget keys (tabs, text inputs, tree drawers) so they
        // stay deterministic across frames and never collide with main-tree keys.
        // Do NOT prefix with `__`: the engine reserves `__` for positional
        // auto-keys and skips them in presence/FLIP reconciliation.
        let _scope =
            crate::widgets::enter_component_scope(std::borrow::Cow::Borrowed("inspector_panel"));

        let snapshot = self.snapshot.as_ref()?;
        let panel_theme = if self.dark_mode {
            ThemeContext::current_dark()
        } else {
            ThemeContext::current_light()
        };

        let view = crate::theme::with_theme(panel_theme, || {
            let colors = self.resolve_colors();
            let prop_colors = self.resolve_property_colors();

            let right_docked = self.dock_side == DockSide::Right;

            let tree_pane = self.build_tree(snapshot, &colors);
            let props_pane = self.build_properties(&prop_colors);

            let sv = split_view(tree_pane, props_pane)
                .vertical()
                .ratio(&self.split_ratio)
                .min_size(60.0);

            let mut panel_children: Vec<View> =
                vec![self.build_header(&colors), self.build_search(), sv.build()];

            panel_children.push(self.build_resize_handle(&colors));

            // Panel shadow offset depends on dock side
            let shadow_offset = if right_docked {
                [-6.0, 0.0]
            } else {
                [6.0, 0.0]
            };

            // Accent border on inner edge
            let mut panel_style = Style::new()
                .width(self.width.get())
                .height_percent(100.0)
                .column()
                .gap(Space::Px(0.0))
                .background(colors.panel_bg)
                .text_color(colors.text)
                .overflow(Overflow::Hidden)
                .shadow(16.0, colors.shadow_color, shadow_offset);

            panel_style = if right_docked {
                panel_style.border_left(1.0, colors.accent_border)
            } else {
                panel_style.border_right(1.0, colors.accent_border)
            };

            View::new()
                .key("__inspector_panel")
                .style(panel_style)
                .children(panel_children)
        });

        Some(view)
    }

    fn build_header(&self, colors: &InspectorColors) -> View {
        let visible = self.visible_signal.clone();
        let picking = self.picking_signal.clone();
        let is_picking = self.picking;

        // Pick button background — highlighted when active
        let pick_bg = if is_picking {
            colors.badge_bg.with_alpha(0.3)
        } else {
            Color::TRANSPARENT
        };

        View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .gap(Space::Px(8.0))
                    .padding_edges(
                        Space::Px(8.0),
                        Space::Px(10.0),
                        Space::Px(8.0),
                        Space::Px(10.0),
                    )
                    .background(colors.header_bg)
                    .min_height(36.0)
                    .pointer_events(false),
            )
            .children([
                View::new()
                    .text("INSPECTOR")
                    .tool_tier(TextTier::Footnote)
                    .text_color(colors.badge_text)
                    .style(
                        Style::new()
                            .background(colors.badge_bg)
                            .corner_radius(Radius::Px(4.0))
                            .padding_edges(
                                Space::Px(2.0),
                                Space::Px(6.0),
                                Space::Px(2.0),
                                Space::Px(6.0),
                            )
                            .pointer_events(false),
                    ),
                spacer().build(),
                // Pick element button (target icon)
                View::new()
                    .style(
                        Style::new()
                            .width(24.0)
                            .height(24.0)
                            .center()
                            .corner_radius(Radius::Px(4.0))
                            .background(pick_bg)
                            .cursor(CursorStyle::Pointer)
                            .pointer_events(true),
                    )
                    .hover_style(StyleOverride::new().background(colors.badge_bg.with_alpha(0.15)))
                    .transition(Transition::SNAPPY)
                    .children([pick_icon_view(if is_picking {
                        colors.badge_bg
                    } else {
                        colors.close_color
                    })])
                    .on_click(move || {
                        picking.update(|p| *p = !*p);
                    }),
                // Close button
                View::new()
                    .style(
                        Style::new()
                            .width(24.0)
                            .height(24.0)
                            .center()
                            .corner_radius(Radius::Px(4.0))
                            .cursor(CursorStyle::Pointer)
                            .pointer_events(true),
                    )
                    .hover_style(StyleOverride::new().background(Color::rgba(255, 60, 60, 30)))
                    .pressed_style(StyleOverride::new().background(Color::rgba(255, 60, 60, 50)))
                    .transition(Transition::SNAPPY)
                    .children([close_icon_view(colors.close_color)])
                    .on_click(move || {
                        visible.set(false);
                    }),
            ])
    }

    fn build_search(&self) -> View {
        let search = text_input(&self.search_query).placeholder("Search elements...");

        View::new()
            .style(Style::new().padding_edges(
                Space::Px(6.0),
                Space::Px(10.0),
                Space::Px(6.0),
                Space::Px(10.0),
            ))
            .children([search.build()])
    }

    fn build_tree(&self, snapshot: &WidgetSnapshot, colors: &InspectorColors) -> View {
        let nodes = snapshot_to_nodes(snapshot);

        let query = self.search_query.get();
        let display_nodes = if query.is_empty() {
            nodes
        } else {
            filter_nodes(&nodes, &query)
        };

        if display_nodes.is_empty() {
            return View::new()
                .style(
                    Style::new()
                        .flex_grow(1.0)
                        .center()
                        .padding(Space::Px(16.0))
                        .min_height(60.0),
                )
                .children([label(if query.is_empty() {
                    "No elements"
                } else {
                    "No matching elements"
                })
                .tool_tier(TextTier::Caption)
                .color(colors.empty_color)
                .build()]);
        }

        let selected_opt = self.selected_node.get();
        self.reveal_selected_row(&display_nodes, selected_opt);
        let selected_id = selected_opt.unwrap_or(u64::MAX);

        let rows = colors.rows;
        let mut builder = tree_view(&display_nodes, move |info, _depth, selected| {
            render_element_node(info, selected, rows)
        })
        .indent_width(14.0)
        .horizontal_overflow(true)
        .expanded_signal(self.expanded_nodes.clone())
        .selected(selected_id)
        .on_select({
            let signal = self.selected_node.clone();
            move |id| signal.set(Some(id))
        })
        .a11y_label(|info| {
            if info.display_label.is_empty() {
                format!("{} #{}", info.type_badge, info.id)
            } else {
                format!("{}: {}", info.type_badge, info.display_label)
            }
        });

        // Show which element the mouse is hovering in the app
        if let Some(hovered_id) = self.hovered_node {
            builder = builder.highlighted(hovered_id);
        }

        scroll_view(builder.build())
            .axis(ScrollAxis::Both)
            .controller(&self.tree_scroll)
            .fill()
            .build()
    }

    fn build_properties(&self, colors: &PropertyColors) -> View {
        match &self.selected_data {
            Some(data) => View::new()
                .style(
                    Style::new()
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .overflow(Overflow::Hidden),
                )
                .children([property_tabs(
                    data,
                    &self.active_tab,
                    &self.expanded_sections,
                    &self.property_scroll,
                    colors,
                )]),
            None => View::new()
                .style(
                    Style::new()
                        .flex_grow(1.0)
                        .center()
                        .padding(Space::Px(24.0)),
                )
                .children([vstack([
                    label("No element selected")
                        .tool_tier(TextTier::Body)
                        .color(colors.empty_color)
                        .build(),
                    label("Click an element in the tree above")
                        .tool_tier(TextTier::Caption)
                        .color(colors.placeholder_color)
                        .build(),
                ])
                .gap(Space::Md)
                .align(AlignItems::Center)
                .build()]),
        }
    }

    fn build_resize_handle(&self, colors: &InspectorColors) -> View {
        let width = self.width.clone();
        let viewport_width = self.viewport_width.clone();
        let right_docked = self.dock_side == DockSide::Right;

        // Position the handle on the inner edge (facing the app content)
        let mut handle_style = Style::new()
            .position(Position::Absolute)
            .top(0.0)
            .bottom(0.0)
            .width(6.0)
            .background(colors.resize_handle)
            .cursor(CursorStyle::ColResize);

        handle_style = if right_docked {
            handle_style.left(0.0)
        } else {
            handle_style.right(0.0)
        };

        View::new()
            .key("__inspector_resize_handle")
            .style(handle_style)
            .hover_style(StyleOverride::new().background(colors.resize_hover))
            .pressed_style(StyleOverride::new().background(colors.resize_hover))
            .transition(Transition::SNAPPY)
            .on_pointer_down(|_: &lumina::PointerEvent| lumina::EventResult::ConsumeAndCapture)
            .on_pointer_move({
                let width = width.clone();
                let viewport_width = viewport_width.clone();
                move |e: &lumina::PointerEvent| {
                    if e.buttons_down & 1 != 0 {
                        // Compute desired width from absolute cursor position.
                        // Using local_x deltas creates a feedback loop because
                        // each width change moves the handle, shifting local_x.
                        let vw = viewport_width.get();
                        let max_w = vw * MAX_WIDTH_FRACTION;
                        let desired = if right_docked { vw - e.x } else { e.x };
                        width.set(desired.clamp(MIN_WIDTH, max_w));
                    }
                    lumina::EventResult::Propagate
                }
            })
            .on_pointer_up(|_: &lumina::PointerEvent| lumina::EventResult::Release)
    }
}

// =============================================================================
// Visual test helpers
// =============================================================================

#[cfg(feature = "testing")]
impl InspectorPanel {
    /// Sets a mock snapshot for visual tests.
    pub fn set_mock_snapshot(&mut self, snapshot: WidgetSnapshot) {
        self.snapshot = Some(snapshot);
    }

    /// Sets mock selected data for visual tests.
    pub fn set_mock_selected_data(&mut self, data: InspectorData) {
        self.selected_data = Some(data);
    }

    /// Sets the active property tab index.
    pub fn set_active_tab(&self, index: usize) {
        self.active_tab.set(index);
    }

    /// Types `query` into the element search, as a user filtering the tree.
    pub fn set_search_query(&self, query: &str) {
        self.search_query.set(query);
    }

    /// Builds the panel view for visual tests.
    pub fn build_test_view(&self) -> Option<View> {
        self.build_overlay_view()
    }
}

impl Default for InspectorPanel {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Icon helpers
// =============================================================================

/// Builds a target/bullseye pick icon from SDF ellipses so chrome never depends
/// on a host system font fallback.
fn pick_icon_view(color: Color) -> View {
    View::new()
        .style(
            Style::new()
                .width(12.0)
                .height(12.0)
                .shape(Shape::Ellipse)
                .border(1.25, color)
                .center()
                .pointer_events(false),
        )
        .children([View::new().style(
            Style::new()
                .width(4.0)
                .height(4.0)
                .shape(Shape::Ellipse)
                .background(color)
                .pointer_events(false),
        )])
}

/// Builds a close icon view, preferring SVG texture when ambient icons are loaded.
fn close_icon_view(color: Color) -> View {
    let source = match WidgetIcons::current() {
        Some(icons) => icons.close,
        None => IconSource::glyph('\u{00D7}'), // × fallback
    };
    icon(source).size(12.0).color(color).build()
}

// =============================================================================
// Tests
// =============================================================================

fn find_tree_node_ancestors<T: Clone>(
    nodes: &[TreeNode<T>],
    target_id: u64,
    out: &mut Vec<u64>,
) -> bool {
    for node in nodes {
        if node.id == target_id {
            return true;
        }
        if !node.children.is_empty() {
            out.push(node.id);
            if find_tree_node_ancestors(&node.children, target_id, out) {
                return true;
            }
            out.pop();
        }
    }
    false
}

fn find_visible_tree_row<T: Clone>(
    nodes: &[TreeNode<T>],
    expanded: &HashSet<u64>,
    target_id: u64,
) -> Option<(usize, usize)> {
    fn walk<T: Clone>(
        nodes: &[TreeNode<T>],
        expanded: &HashSet<u64>,
        target_id: u64,
        depth: usize,
        row: &mut usize,
    ) -> Option<(usize, usize)> {
        for node in nodes {
            let current = *row;
            *row += 1;
            if node.id == target_id {
                return Some((current, depth));
            }
            if !node.children.is_empty()
                && expanded.contains(&node.id)
                && let Some(found) = walk(&node.children, expanded, target_id, depth + 1, row)
            {
                return Some(found);
            }
        }
        None
    }
    let mut row = 0usize;
    walk(nodes, expanded, target_id, 0, &mut row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_panel_is_hidden() {
        let panel = InspectorPanel::new();
        assert!(!panel.is_visible());
    }

    #[test]
    fn toggle_changes_visibility() {
        let mut panel = InspectorPanel::new();
        panel.toggle();
        assert!(panel.is_visible());
        panel.toggle();
        assert!(!panel.is_visible());
    }

    #[test]
    fn set_width_clamps() {
        let mut panel = InspectorPanel::new();
        panel.set_width(100.0, 1000.0);
        assert_eq!(panel.width(), MIN_WIDTH);

        panel.set_width(800.0, 1000.0);
        assert_eq!(panel.width(), 500.0);

        panel.set_width(300.0, 1000.0);
        assert_eq!(panel.width(), 300.0);
    }

    #[test]
    fn selection_api() {
        let panel = InspectorPanel::new();
        assert_eq!(panel.selected(), None);

        panel.select(42);
        assert_eq!(panel.selected(), Some(42));

        panel.clear_selection();
        assert_eq!(panel.selected(), None);
    }

    #[test]
    fn drain_edits_clears() {
        let mut panel = InspectorPanel::new();
        panel.pending_edits.push(PropertyEdit {
            view_id: 1,
            property: "opacity".into(),
            old_value: "1.0".into(),
            new_value: "0.5".into(),
        });
        let edits = panel.drain_edits();
        assert_eq!(edits.len(), 1);
        assert!(panel.drain_edits().is_empty());
    }

    #[test]
    fn default_sections_expanded() {
        let sections = default_expanded_sections();
        assert!(sections.contains("Dimensions"));
        assert!(sections.contains("Spacing"));
        assert!(sections.contains("Appearance"));
        assert!(sections.contains("Accessibility"));
        assert!(!sections.contains("Shadow"));
        assert!(!sections.contains("Transform"));
    }

    #[test]
    fn default_dark_mode() {
        let panel = InspectorPanel::new();
        assert!(panel.dark_mode);
    }

    #[test]
    fn set_dark_mode() {
        let mut panel = InspectorPanel::new();
        panel.set_dark_mode(false);
        assert!(!panel.dark_mode);
    }

    #[test]
    fn viewport_width_defaults_to_900() {
        let panel = InspectorPanel::new();
        assert_eq!(panel.viewport_width.get(), 900.0);
    }

    #[test]
    fn handle_click_picks_outside_panel_and_ignores_inside_panel() {
        let target = View::new()
            .label("Pick Target")
            .style(Style::new().width(100.0).height(40.0));
        let target_id = target.id();
        let root = View::new()
            .style(Style::new().width(900.0).height(600.0))
            .child(target);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(900.0, 600.0).expect("layout");

        let mut panel = InspectorPanel::new();
        let mut inspector = Inspector::new();
        panel.set_visible(true);
        panel.toggle_picking();

        // Click inside the right-docked panel is not consumed for picking.
        panel.set_cursor_position(850.0, 50.0);
        assert!(!panel.handle_click(&tree, &mut inspector));
        assert!(panel.is_picking());
        assert_eq!(panel.selected(), None);

        // Click over app content picks the target, exits picking, and consumes the event.
        panel.set_cursor_position(20.0, 20.0);
        assert!(panel.handle_click(&tree, &mut inspector));
        assert!(!panel.is_picking());
        assert_eq!(panel.selected(), Some(target_id.0));
    }

    #[test]
    fn overlay_tabs_measure_slots_and_mount_sliding_indicator() {
        use lumina::{InteractionContext, TextMeasurer};

        struct FixedText;
        impl TextMeasurer for FixedText {
            fn measure_text(
                &mut self,
                text: &str,
                _font_size: f32,
                line_height: f32,
                _max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                (text.chars().count() as f32 * 8.0, line_height)
            }
        }

        let target = View::new()
            .label("Button Target")
            .style(Style::new().width(120.0).height(36.0));
        let target_id = target.id();
        let root = View::new()
            .style(Style::new().width(900.0).height(600.0))
            .child(target);
        let mut tree = ViewTree::new(root).expect("tree");
        let mut ctx = InteractionContext::new();
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("initial layout");

        let mut panel = InspectorPanel::new();
        let mut inspector = Inspector::new();
        panel.set_visible(true);
        panel.select(target_id.0);

        // Frame 0: mounts overlay with deterministic scoped keys; layout measures tab slots.
        panel.update(&mut tree, &mut inspector);
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("overlay layout 0");
        assert!(
            crate::apply_measured_sizes_with_dirty(&tree),
            "measuring inspector overlay tab slots must report dirty for follow-up frame"
        );

        // Frame 1: rebuilds with measured slots, mounting the keyed sliding indicator.
        panel.update(&mut tree, &mut inspector);
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("overlay layout 1");
        ctx.update_presence_animations(&mut tree, 1.0 / 60.0);
        let overlay = tree.overlay_mut(OVERLAY_KEY).expect("inspector overlay");
        let (_, ind_tab0) = overlay
            .view_by_key("inspector_panel::tabs-0::indicator")
            .expect("sliding tab indicator must mount inside inspector overlay");

        // Switching to the Style tab starts a FLIP glide on the same keyed indicator.
        panel.active_tab.set(1);
        panel.update(&mut tree, &mut inspector);
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("overlay layout 2");
        assert!(
            ctx.update_presence_animations(&mut tree, 1.0 / 60.0),
            "switching inspector tabs must animate the sliding indicator via presence FLIP"
        );
        let overlay = tree.overlay_mut(OVERLAY_KEY).expect("inspector overlay");
        let (_, ind_tab1) = overlay
            .view_by_key("inspector_panel::tabs-0::indicator")
            .expect("sliding tab indicator must remain keyed on tab switch");
        assert!(
            ind_tab1.x > ind_tab0.x,
            "sliding indicator should move right from Layout ({}) to Style ({})",
            ind_tab0.x,
            ind_tab1.x
        );
    }

    #[test]
    fn inspector_tree_measures_horizontal_overflow_for_deep_trees() {
        use lumina::{InteractionContext, TextMeasurer};

        struct FixedText;
        impl TextMeasurer for FixedText {
            fn measure_text(
                &mut self,
                text: &str,
                _font_size: f32,
                line_height: f32,
                _max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                (text.chars().count() as f32 * 8.0, line_height)
            }
        }

        // Build a 12-level deep app view tree with a long leaf label.
        let mut node = View::new()
            .label("Deeply nested interactive button label")
            .style(Style::new().width(180.0).height(32.0));
        let leaf_id = node.id();
        for _ in 0..12 {
            node = View::new()
                .style(Style::new().width(800.0).height(500.0))
                .child(node);
        }
        let mut tree = ViewTree::new(node).expect("tree");
        let mut ctx = InteractionContext::new();
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("initial layout");

        let mut panel = InspectorPanel::new();
        let mut inspector = Inspector::new();
        panel.set_visible(true);
        inspector.select(leaf_id);

        panel.update(&mut tree, &mut inspector);
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("overlay layout");

        let overlay = tree.overlay_mut(OVERLAY_KEY).expect("inspector overlay");
        let (content_w, _) = overlay
            .content_size_by_key("tree-scroll-viewport")
            .expect("tree scroll viewport content size");
        let (_, viewport) = overlay
            .view_by_key("tree-scroll-viewport")
            .expect("tree scroll viewport bounds");
        assert!(
            content_w > viewport.width + 100.0,
            "deeply nested inspector tree ({content_w}px) must overflow narrow viewport ({}px) so horizontal scrolling activates",
            viewport.width
        );
    }

    #[test]
    fn inspector_tree_scrolls_selected_offscreen_element_into_view_and_latches() {
        use lumina::{InteractionContext, TextMeasurer};

        struct FixedText;
        impl TextMeasurer for FixedText {
            fn measure_text(
                &mut self,
                text: &str,
                _font_size: f32,
                line_height: f32,
                _max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                (text.chars().count() as f32 * 8.0, line_height)
            }
        }

        // Build 25 siblings above a deep leaf so the selected element starts
        // far below the inspector tree viewport and indented horizontally.
        let mut children: Vec<View> = (0..25)
            .map(|i| {
                View::new()
                    .label(format!("Row {i}"))
                    .style(Style::new().width(100.0).height(20.0))
            })
            .collect();
        let mut deep = View::new()
            .label("Offscreen Deep Leaf")
            .style(Style::new().width(100.0).height(20.0));
        let leaf_id = deep.id();
        for _ in 0..12 {
            deep = View::new()
                .style(Style::new().width(200.0).height(30.0))
                .child(deep);
        }
        children.push(deep);
        let root = View::new()
            .style(Style::new().width(800.0).height(600.0).column())
            .children(children);

        let mut tree = ViewTree::new(root).expect("tree");
        let mut ctx = InteractionContext::new();
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("initial layout");

        let mut panel = InspectorPanel::new();
        let mut inspector = Inspector::new();
        panel.set_visible(true);
        // Use manual clock so physics ticks advance deterministically.
        panel
            .tree_scroll
            .scroll_signal()
            .set(crate::ScrollState::new().with_manual_clock());

        // Frame 1: mount overlay and measure tree viewport.
        panel.update(&mut tree, &mut inspector);
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("overlay layout 1");

        // Programmatically select the deep leaf (matches remote Live Connect Select).
        panel.select(leaf_id.0);
        // Frame 2: drive_bounds measures viewport, then frame 3 reveals the row.
        panel.update(&mut tree, &mut inspector);
        ctx.layout_frame(&mut tree, 900.0, 600.0, 1.0 / 60.0, &mut FixedText)
            .expect("overlay layout 2");
        panel.update(&mut tree, &mut inspector);

        let mut scroll = panel.tree_scroll.scroll_signal().get_untracked();
        for _ in 0..80 {
            scroll.advance_time(0.05);
            scroll.tick(0.05);
        }
        assert!(
            scroll.offset() > 200.0,
            "off-screen selected element must scroll vertically into view, got y={}",
            scroll.offset()
        );

        // Manually scrolling back to top while selection is unchanged must stay latched.
        scroll.scroll_to_xy(0.0, 0.0, false);
        panel.tree_scroll.scroll_signal().set(scroll);
        panel.update(&mut tree, &mut inspector);
        let mut after = panel.tree_scroll.scroll_signal().get_untracked();
        for _ in 0..20 {
            after.advance_time(0.05);
            after.tick(0.05);
        }
        assert!(
            after.offset().abs() < 0.5,
            "unchanged selection must remain latched without yanking scroll back, got y={}",
            after.offset()
        );
    }
}
