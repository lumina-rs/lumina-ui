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
    AlignItems, Color, CursorStyle, OverlayLayer, Overflow, Position, Signal, Style, View, ViewId,
    ViewTree,
};

use crate::layout::{label, spacer, vstack};
use crate::widgets::{text_input, tree_view, ScrollController, TextFieldState};

use super::element_tree::{filter_nodes, render_element_node, snapshot_to_nodes};
use super::property_panel::{default_expanded_sections, property_tabs};

// =============================================================================
// Panel colors
// =============================================================================

const PANEL_BG: Color = Color::from_srgb_u8(12, 12, 18, 255);
const PANEL_BORDER: Color = Color::from_srgb_u8(255, 255, 255, 25);
const HEADER_BG: Color = Color::from_srgb_u8(16, 16, 24, 255);
const TITLE_COLOR: Color = Color::from_srgb_u8(220, 225, 230, 255);
const BADGE_BG: Color = Color::from_srgb_u8(90, 50, 160, 230);
const BADGE_TEXT: Color = Color::from_srgb_u8(255, 255, 255, 255);
const DIVIDER_COLOR: Color = Color::from_srgb_u8(255, 255, 255, 30);
const CLOSE_COLOR: Color = Color::from_srgb_u8(130, 140, 155, 255);
const PLACEHOLDER_COLOR: Color = Color::from_srgb_u8(80, 90, 105, 255);
const EMPTY_COLOR: Color = Color::from_srgb_u8(100, 110, 125, 255);
const RESIZE_HANDLE: Color = Color::from_srgb_u8(255, 255, 255, 8);
const RESIZE_HOVER: Color = Color::from_srgb_u8(80, 140, 255, 60);

// =============================================================================
// Configuration
// =============================================================================

const DEFAULT_WIDTH: f32 = 280.0;
const MIN_WIDTH: f32 = 220.0;
const MAX_WIDTH_FRACTION: f32 = 0.5;

/// Overlay key used for the panel's ViewTree on the app's tree.
const OVERLAY_KEY: &str = "__inspector_panel";

// =============================================================================
// DockSide
// =============================================================================

/// Which edge of the screen the inspector panel is docked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSide {
    /// Right edge (default).
    Right,
    /// Left edge.
    Left,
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

    // ── Widget State (Signals for widget binding) ───────────────────────
    active_tab: Signal<usize>,
    selected_node: Signal<Option<u64>>,
    expanded_nodes: Signal<HashSet<u64>>,
    expanded_sections: Signal<HashSet<&'static str>>,
    search_query: TextFieldState,

    // ── Scroll Controllers ──────────────────────────────────────────────
    property_scroll: ScrollController,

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
    pub fn new() -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(0);

        Self {
            visible: false,
            visible_signal: Signal::new(false),
            width: Signal::new(DEFAULT_WIDTH),
            dock_side: DockSide::Right,

            active_tab: Signal::new(0),
            selected_node: Signal::new(None),
            expanded_nodes: Signal::new(expanded),
            expanded_sections: Signal::new(default_expanded_sections()),
            search_query: TextFieldState::new(""),

            property_scroll: ScrollController::new(300.0, 800.0),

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
    pub fn update(&mut self, tree: &mut ViewTree, inspector: &Inspector) {
        // Sync visibility from signal (close button sets it)
        if !self.visible_signal.get() && self.visible {
            self.visible = false;
        }

        if !self.visible {
            tree.remove_overlay(OVERLAY_KEY);
            return;
        }

        // 1. Capture snapshot + selected element data
        self.snapshot = Some(tree.snapshot());

        if let Some(id) = inspector.selected() {
            let current = self.selected_node.get();
            if current != Some(id.0) {
                self.selected_node.set(Some(id.0));
            }
        }

        if let Some(node_id) = self.selected_node.get() {
            self.selected_data = inspector.inspect(ViewId(node_id), tree);
        } else {
            self.selected_data = None;
        }

        // 2. Build the panel view
        let Some(overlay_view) = self.build_overlay_view() else {
            return;
        };

        // 3. Compute the offset to position the panel at the correct edge
        let viewport_w = tree
            .cached_bounds()
            .map(|b| b.width)
            .unwrap_or(900.0);
        let panel_w = self.width.get();
        let offset_x = match self.dock_side {
            DockSide::Right => viewport_w - panel_w,
            DockSide::Left => 0.0,
        };

        // 4. Update or create the overlay, with a transform to position it
        if let Some(overlay_tree) = tree.overlay_mut(OVERLAY_KEY) {
            let _ = overlay_tree.set_root(overlay_view);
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
            tree.set_overlay(OverlayLayer::new(OVERLAY_KEY, overlay_tree));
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

    // ── Live Editing ────────────────────────────────────────────────────

    /// Drain all pending property edits.
    pub fn drain_edits(&mut self) -> Vec<PropertyEdit> {
        std::mem::take(&mut self.pending_edits)
    }

    // ── Private: View Building ──────────────────────────────────────────

    fn build_overlay_view(&self) -> Option<View> {
        let snapshot = self.snapshot.as_ref()?;

        let mut panel_children: Vec<View> = vec![
            self.build_header(),
            self.build_search(),
            self.build_tree(snapshot),
            self.build_divider(),
            self.build_properties(),
        ];

        panel_children.push(self.build_resize_handle());

        // Panel uses normal flow layout (not absolute) — positioning is handled
        // by RenderTransform on the overlay ViewTree in update().
        Some(
            View::new()
                .key("__inspector_panel")
                .style(
                    Style::new()
                        .width(self.width.get())
                        .height_percent(100.0)
                        .column()
                        .background(PANEL_BG)
                        .overflow(Overflow::Hidden),
                )
                .children(panel_children),
        )
    }

    fn build_header(&self) -> View {
        let visible = self.visible_signal.clone();

        View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .gap(8.0)
                    .padding_edges(8.0, 10.0, 8.0, 10.0)
                    .background(HEADER_BG)
                    .min_height(36.0)
                    .pointer_events(false),
            )
            .children([
                View::new()
                    .text("INSPECTOR")
                    .font_size(10.0)
                    .text_color(BADGE_TEXT)
                    .style(
                        Style::new()
                            .background(BADGE_BG)
                            .corner_radius(4.0)
                            .padding_edges(2.0, 6.0, 2.0, 6.0)
                            .pointer_events(false),
                    ),
                label("Element Inspector")
                    .font_size(12.0)
                    .color(TITLE_COLOR)
                    .build(),
                spacer().build(),
                View::new()
                    .text("\u{00D7}") // ×
                    .font_size(16.0)
                    .text_color(CLOSE_COLOR)
                    .text_centered()
                    .style(
                        Style::new()
                            .width(24.0)
                            .height(24.0)
                            .center()
                            .corner_radius(4.0)
                            .cursor(CursorStyle::Pointer)
                            .pointer_events(true), // override parent's false
                    )
                    .hover_style(
                        lumina::StyleOverride::new()
                            .background(Color::from_srgb_u8(255, 60, 60, 30)),
                    )
                    .on_click_consume(move |_| {
                        visible.set(false);
                    }),
            ])
    }

    fn build_search(&self) -> View {
        View::new()
            .style(Style::new().padding_edges(6.0, 10.0, 6.0, 10.0))
            .children([
                text_input(&self.search_query)
                    .placeholder("Search elements...")
                    .dark()
                    .build(),
            ])
    }

    fn build_tree(&self, snapshot: &WidgetSnapshot) -> View {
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
                        .padding(16.0)
                        .min_height(60.0),
                )
                .children([
                    label(if query.is_empty() {
                        "No elements"
                    } else {
                        "No matching elements"
                    })
                    .font_size(12.0)
                    .color(EMPTY_COLOR)
                    .build(),
                ]);
        }

        let selected_id = self.selected_node.get().unwrap_or(u64::MAX);

        let tree = tree_view(&display_nodes, render_element_node)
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
            })
            .dark()
            .build();

        View::new()
            .style(
                Style::new()
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .overflow(Overflow::Hidden)
                    .min_height(80.0),
            )
            .children([tree])
    }

    fn build_divider(&self) -> View {
        View::new().style(Style::new().height(1.0).background(DIVIDER_COLOR))
    }

    fn build_properties(&self) -> View {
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
                )]),
            None => View::new()
                .style(Style::new().flex_grow(1.0).center().padding(24.0))
                .children([
                    vstack([
                        label("No element selected")
                            .font_size(13.0)
                            .color(EMPTY_COLOR)
                            .build(),
                        label("Click an element in the tree above")
                            .font_size(11.0)
                            .color(PLACEHOLDER_COLOR)
                            .build(),
                    ])
                    .gap(6.0)
                    .align(AlignItems::Center)
                    .build(),
                ]),
        }
    }

    fn build_resize_handle(&self) -> View {
        let width = self.width.clone();
        let right_docked = self.dock_side == DockSide::Right;

        // Position the handle on the inner edge (facing the app content)
        let mut handle_style = Style::new()
            .position(Position::Absolute)
            .top(0.0)
            .bottom(0.0)
            .width(6.0)
            .background(RESIZE_HANDLE)
            .cursor(CursorStyle::ColResize);

        handle_style = if right_docked {
            handle_style.left(0.0)
        } else {
            handle_style.right(0.0)
        };

        View::new()
            .key("__inspector_resize_handle")
            .style(handle_style)
            .hover_style(lumina::StyleOverride::new().background(RESIZE_HOVER))
            .pressed_style(lumina::StyleOverride::new().background(RESIZE_HOVER))
            .on_pointer_down(|_: &lumina::PointerEvent| lumina::EventResult::ConsumeAndCapture)
            .on_pointer_move({
                let width = width.clone();
                move |e: &lumina::PointerEvent| {
                    if e.buttons_down & 1 != 0 {
                        // local_x is relative to the 6px handle. The offset from
                        // center tells us how far the pointer is from where the
                        // handle edge "wants" to be. Convert to width delta.
                        let offset = e.local_x - e.view_width / 2.0;
                        // Right-docked: dragging left (negative offset) = wider
                        // Left-docked: dragging right (positive offset) = wider
                        let delta = if right_docked { -offset } else { offset };
                        let max_w = e.parent_width * MAX_WIDTH_FRACTION;
                        width.update(|w| {
                            *w = (*w + delta).clamp(MIN_WIDTH, max_w);
                        });
                    }
                    lumina::EventResult::Propagate
                }
            })
            .on_pointer_up(|_: &lumina::PointerEvent| lumina::EventResult::Release)
    }
}

impl Default for InspectorPanel {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Tests
// =============================================================================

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
}
