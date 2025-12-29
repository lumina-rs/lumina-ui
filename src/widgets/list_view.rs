//! View-based virtualized list widget.
//!
//! Provides a `list_view()` function that returns a `lumina::View` with efficient
//! rendering of large datasets through virtualization - only visible items are rendered.
//!
//! # Features
//!
//! - **Virtualization**: Only renders items visible in the viewport
//! - **Multi-selection**: Standard patterns (click, Cmd/Ctrl+click, Shift+click)
//! - **Momentum scrolling**: Physics-based scroll with friction
//! - **Keyboard navigation**: Arrow keys, Page Up/Down, Home/End
//! - **Accessibility**: Screen reader support with proper ARIA roles
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//! use lumina::Signal;
//!
//! // Create items
//! let items: Vec<ListItem<String>> = (0..10_000)
//!     .map(|i| ListItem::new(i as u64, format!("Item {}", i)))
//!     .collect();
//!
//! // Create state signals
//! let selection = Signal::new(SelectionState::new());
//! let scroll = Signal::new(ScrollState::new());
//!
//! // Build list - widget handles all events internally
//! let list = list_view(&items, |data, selected| {
//!     label(data)
//!         .color(if selected { Color::WHITE } else { Color::BLACK })
//!         .build()
//! })
//! .selection(&selection)
//! .scroll(&scroll)
//! .viewport_height(400.0)
//! .on_activate(|id| println!("Activated item {}", id))
//! .build();
//! ```

use std::collections::HashSet;
use std::ops::Range;

use lumina::{
    math::spring_step, Color, CursorStyle, EventResult, Key, KeyEvent, Overflow, Position, Signal,
    Style, StyleOverride, Transition, View,
};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{frosted_palette, obsidian_palette, Theme};

// =============================================================================
// List Item
// =============================================================================

/// A single item in a virtualized list.
///
/// Items have a unique `id` used for:
/// - Stable View keys (preserving state across rebuilds)
/// - Selection tracking
/// - Event callbacks
#[derive(Debug, Clone)]
pub struct ListItem<T> {
    /// Unique identifier for this item.
    pub id: u64,
    /// User-provided data for this item.
    pub data: T,
}

impl<T> ListItem<T> {
    /// Creates a new list item with the given ID and data.
    pub fn new(id: u64, data: T) -> Self {
        Self { id, data }
    }
}

// =============================================================================
// Selection State
// =============================================================================

/// Selection state for multi-select lists.
///
/// Tracks which items are selected and maintains an anchor point for
/// Shift+click range selection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SelectionState {
    /// Set of selected item IDs.
    pub selected: HashSet<u64>,
    /// Anchor item for range selection (Shift+click).
    pub anchor: Option<u64>,
    /// Last focused item (for keyboard navigation).
    pub focused: Option<u64>,
}

impl SelectionState {
    /// Creates an empty selection state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a selection with a single item selected.
    pub fn with_selected(id: u64) -> Self {
        let mut selected = HashSet::new();
        selected.insert(id);
        Self {
            selected,
            anchor: Some(id),
            focused: Some(id),
        }
    }

    /// Returns whether the given item is selected.
    pub fn is_selected(&self, id: u64) -> bool {
        self.selected.contains(&id)
    }

    /// Selects a single item, clearing other selections.
    pub fn select_single(&mut self, id: u64) {
        self.selected.clear();
        self.selected.insert(id);
        self.anchor = Some(id);
        self.focused = Some(id);
    }

    /// Toggles selection of an item (for Cmd/Ctrl+click).
    pub fn toggle(&mut self, id: u64) {
        if self.selected.contains(&id) {
            self.selected.remove(&id);
        } else {
            self.selected.insert(id);
        }
        self.anchor = Some(id);
        self.focused = Some(id);
    }

    /// Selects a range of items (for Shift+click).
    ///
    /// Requires item IDs in order to determine the range.
    pub fn select_range(&mut self, target_id: u64, item_ids: &[u64]) {
        let Some(anchor_id) = self.anchor else {
            self.select_single(target_id);
            return;
        };

        let anchor_idx = item_ids.iter().position(|&id| id == anchor_id);
        let target_idx = item_ids.iter().position(|&id| id == target_id);

        match (anchor_idx, target_idx) {
            (Some(a), Some(t)) => {
                let (start, end) = if a <= t { (a, t) } else { (t, a) };
                self.selected.clear();
                for &id in &item_ids[start..=end] {
                    self.selected.insert(id);
                }
                self.focused = Some(target_id);
            }
            _ => {
                self.select_single(target_id);
            }
        }
    }

    /// Selects all items.
    pub fn select_all(&mut self, item_ids: &[u64]) {
        self.selected.clear();
        for &id in item_ids {
            self.selected.insert(id);
        }
    }

    /// Clears all selections.
    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }
}

// =============================================================================
// Scroll State
// =============================================================================

/// Scroll state with momentum physics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScrollState {
    /// Current scroll offset in pixels.
    pub offset: f32,
    /// Current scroll velocity in pixels/second.
    pub velocity: f32,
}

impl ScrollState {
    /// Creates a new scroll state at offset 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates scroll state at a specific offset.
    pub fn at(offset: f32) -> Self {
        Self {
            offset,
            velocity: 0.0,
        }
    }

    /// Applies scroll delta (from scroll event).
    pub fn apply_delta(&mut self, delta: f32, sensitivity: f32) {
        self.velocity += delta * sensitivity;
    }

    /// Updates scroll position with momentum physics.
    ///
    /// Call this in your physics tick loop (e.g., 240Hz via Engine::consume_tick).
    pub fn tick(&mut self, dt: f32, content_height: f32, viewport_height: f32, friction: f32) {
        let max_scroll = (content_height - viewport_height).max(0.0);

        // Check if we're past bounds
        let target = if self.offset < 0.0 {
            Some(0.0)
        } else if self.offset > max_scroll {
            Some(max_scroll)
        } else {
            None
        };

        if let Some(target) = target {
            // Use lumina's spring for smooth bounce-back
            // stiffness=180 is the default, damping=1.0 is critically damped
            (self.offset, self.velocity) =
                spring_step(self.offset, self.velocity, target, 180.0, 1.0, dt);
        } else {
            // Normal momentum scrolling with friction
            self.velocity *= friction;
            self.offset += self.velocity * dt;

            if self.velocity.abs() < 0.1 {
                self.velocity = 0.0;
            }
        }
    }

    /// Scrolls to ensure an item is visible.
    pub fn scroll_to_item(&mut self, index: usize, item_height: f32, viewport_height: f32) {
        let item_top = index as f32 * item_height;
        let item_bottom = item_top + item_height;

        if item_top < self.offset {
            self.offset = item_top;
            self.velocity = 0.0;
        } else if item_bottom > self.offset + viewport_height {
            self.offset = item_bottom - viewport_height;
            self.velocity = 0.0;
        }
    }
}

// =============================================================================
// Theme Colors
// =============================================================================

#[derive(Debug, Clone)]
struct ListThemeColors {
    hover_background: Color,
    selected_background: Color,
    item_radius: f32,
    stripe_color: Option<Color>,
}

impl ListThemeColors {
    fn frosted() -> Self {
        Self {
            hover_background: frosted_palette::HOVER_OVERLAY,
            selected_background: frosted_palette::ACCENT.with_alpha(0.15),
            item_radius: 4.0,
            stripe_color: None,
        }
    }

    fn obsidian() -> Self {
        Self {
            hover_background: obsidian_palette::HOVER_OVERLAY,
            selected_background: obsidian_palette::ACCENT.with_alpha(0.2),
            item_radius: 4.0,
            stripe_color: None,
        }
    }

    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let list = theme.list();
        let bg = colors.background;
        let luminance = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;
        let is_dark = luminance < 0.5;

        Self {
            hover_background: list.hover_background.unwrap_or(colors.hover_overlay),
            selected_background: list
                .selected_background
                .unwrap_or(colors.primary.with_alpha(if is_dark { 0.2 } else { 0.15 })),
            item_radius: list.item_radius,
            stripe_color: list.stripe_color,
        }
    }
}

// =============================================================================
// Constants
// =============================================================================

const DEFAULT_ITEM_HEIGHT: f32 = 44.0;
const DEFAULT_VIEWPORT_HEIGHT: f32 = 300.0;

/// Default scroll sensitivity.
pub const DEFAULT_SCROLL_SENSITIVITY: f32 = 40.0;

/// Default friction for momentum scrolling.
pub const DEFAULT_FRICTION: f32 = 0.95;

// =============================================================================
// ListView Builder
// =============================================================================

/// Builder for virtualized list views.
///
/// Created via `list_view()`. Configure with builder methods, then call `.build()`.
pub struct ListView<'a, T, F>
where
    F: Fn(&T, bool) -> View + Clone + 'static,
    T: 'static,
{
    items: &'a [ListItem<T>],
    render_item: F,
    selection: Option<Signal<SelectionState>>,
    scroll: Option<Signal<ScrollState>>,
    item_height: f32,
    viewport_height: f32,
    colors: ListThemeColors,
    striped: bool,
    on_activate: Option<Box<dyn Fn(u64) + 'static>>,
}

impl<'a, T, F> ListView<'a, T, F>
where
    F: Fn(&T, bool) -> View + Clone + 'static,
    T: 'static,
{
    fn new(items: &'a [ListItem<T>], render_item: F) -> Self {
        Self {
            items,
            render_item,
            selection: None,
            scroll: None,
            item_height: DEFAULT_ITEM_HEIGHT,
            viewport_height: DEFAULT_VIEWPORT_HEIGHT,
            colors: ListThemeColors::frosted(),
            striped: false,
            on_activate: None,
        }
    }

    /// Binds selection state to a Signal.
    ///
    /// The widget will automatically handle click events to update selection:
    /// - Click: Select single item
    /// - Cmd/Ctrl+Click: Toggle item in selection
    /// - Shift+Click: Range select from anchor
    pub fn selection(mut self, state: Signal<SelectionState>) -> Self {
        self.selection = Some(state);
        self
    }

    /// Binds scroll state to a Signal.
    ///
    /// The widget will automatically handle scroll events.
    /// You must call `ScrollState::tick()` in your render loop for momentum.
    pub fn scroll(mut self, state: Signal<ScrollState>) -> Self {
        self.scroll = Some(state);
        self
    }

    /// Sets a callback for item activation (double-click or Enter key).
    pub fn on_activate<C: Fn(u64) + 'static>(mut self, callback: C) -> Self {
        self.on_activate = Some(Box::new(callback));
        self
    }

    /// Sets the theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = ListThemeColors::from_theme(theme);
        self
    }

    /// Uses dark theme.
    pub fn dark(mut self) -> Self {
        self.colors = ListThemeColors::obsidian();
        self
    }

    /// Uses light theme.
    pub fn light(mut self) -> Self {
        self.colors = ListThemeColors::frosted();
        self
    }

    /// Sets item height.
    pub fn item_height(mut self, height: f32) -> Self {
        self.item_height = height;
        self
    }

    /// Sets viewport height.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = height;
        self
    }

    /// Enables alternating row stripes.
    pub fn striped(mut self, enabled: bool) -> Self {
        self.striped = enabled;
        self
    }

    fn visible_range(&self, scroll_offset: f32) -> Range<usize> {
        if self.items.is_empty() {
            return 0..0;
        }
        let start = (scroll_offset / self.item_height).floor() as usize;
        let end_y = scroll_offset + self.viewport_height;
        let end = ((end_y / self.item_height).ceil() as usize).min(self.items.len());
        start..end
    }

    fn content_height(&self) -> f32 {
        self.items.len() as f32 * self.item_height
    }

    /// Builds the list View.
    pub fn build(self) -> View {
        let scroll_offset = self.scroll.as_ref().map(|s| s.get().offset).unwrap_or(0.0);
        let selection_state = self
            .selection
            .as_ref()
            .map(|s| s.get())
            .unwrap_or_default();

        // Collect item IDs for range selection
        let item_ids: Vec<u64> = self.items.iter().map(|i| i.id).collect();
        let item_height = self.item_height;
        let viewport_height = self.viewport_height;

        // Build visible items
        let visible = self.visible_range(scroll_offset);
        let items: Vec<View> = visible
            .map(|i| {
                let item = &self.items[i];
                let is_selected = selection_state.is_selected(item.id);
                let y_offset = i as f32 * item_height - scroll_offset;

                let content = (self.render_item)(&item.data, is_selected);

                let bg = if is_selected {
                    self.colors.selected_background
                } else if self.striped && i % 2 == 1 {
                    self.colors.stripe_color.unwrap_or(Color::TRANSPARENT)
                } else {
                    Color::TRANSPARENT
                };

                let item_style = Style::new()
                    .position(Position::Absolute)
                    .top(y_offset)
                    .left(0.0)
                    .width_percent(100.0)
                    .height(item_height)
                    .background(bg)
                    .corner_radius(self.colors.item_radius)
                    .cursor(CursorStyle::Pointer);

                let item_id = item.id;
                let selection_signal = self.selection.clone();
                let item_ids_clone = item_ids.clone();

                let mut item_view = View::new()
                    .key(format!("list-item-{}", item_id))
                    .style(item_style)
                    .child(content)
                    .hover_style(StyleOverride::new().background(self.colors.hover_background))
                    .selected_style(
                        StyleOverride::new().background(self.colors.selected_background),
                    )
                    .transition(Transition::SNAPPY);

                // Add click handler for selection
                if let Some(sel) = selection_signal {
                    item_view = item_view.on_click(move |event| {
                        let mut state = sel.get();
                        let mods = event.modifiers;

                        if mods.meta || mods.ctrl {
                            // Cmd/Ctrl+click: toggle item
                            state.toggle(item_id);
                        } else if mods.shift {
                            // Shift+click: range select
                            state.select_range(item_id, &item_ids_clone);
                        } else {
                            // Plain click: single select
                            state.select_single(item_id);
                        }

                        sel.set(state);
                        EventResult::Consume
                    });
                }

                #[cfg(feature = "a11y")]
                {
                    item_view = item_view.role(Role::ListItem);
                }

                item_view
            })
            .collect();

        // Inner container
        let inner = View::new()
            .style(
                Style::new()
                    .width_percent(100.0)
                    .height(viewport_height)
                    .position(Position::Relative),
            )
            .children(items);

        // Outer container with scroll handling
        let outer_style = Style::new()
            .height(viewport_height)
            .width_percent(100.0)
            .overflow(Overflow::Hidden);

        let mut outer = View::new().style(outer_style).child(inner);

        // Add scroll handler
        if let Some(scroll_signal) = self.scroll.clone() {
            outer = outer.on_scroll(move |event| {
                let mut state = scroll_signal.get();
                // Negate delta_y: positive scroll delta = scroll up = decrease offset
                state.apply_delta(-event.delta_y, DEFAULT_SCROLL_SENSITIVITY);
                scroll_signal.set(state);
                EventResult::Consume
            });
        }

        // Add keyboard handler
        let selection_for_keys = self.selection.clone();
        let scroll_for_keys = self.scroll.clone();
        let item_ids_for_keys = item_ids.clone();
        let content_height = self.content_height();

        outer = outer.on_key_down(move |event| {
            // KeyEvent is an enum - extract key and modifiers from Down variant
            let (key, modifiers) = match event {
                KeyEvent::Down { key, modifiers } => (key, modifiers),
                _ => return EventResult::Propagate,
            };

            let Some(ref sel) = selection_for_keys else {
                return EventResult::Propagate;
            };

            let mut selection = sel.get();
            let current_idx = selection
                .focused
                .and_then(|id| item_ids_for_keys.iter().position(|&i| i == id))
                .unwrap_or(0);

            let new_idx = match key {
                Key::Down => Some((current_idx + 1).min(item_ids_for_keys.len() - 1)),
                Key::Up => Some(current_idx.saturating_sub(1)),
                Key::PageDown => {
                    let page = (viewport_height / item_height) as usize;
                    Some((current_idx + page).min(item_ids_for_keys.len() - 1))
                }
                Key::PageUp => {
                    let page = (viewport_height / item_height) as usize;
                    Some(current_idx.saturating_sub(page))
                }
                Key::Home => Some(0),
                Key::End => Some(item_ids_for_keys.len().saturating_sub(1)),
                Key::A if modifiers.meta || modifiers.ctrl => {
                    // Cmd/Ctrl+A: select all
                    selection.select_all(&item_ids_for_keys);
                    sel.set(selection);
                    return EventResult::Consume;
                }
                Key::Escape => {
                    selection.clear();
                    sel.set(selection);
                    return EventResult::Consume;
                }
                _ => None,
            };

            if let Some(idx) = new_idx {
                let id = item_ids_for_keys[idx];

                if modifiers.shift {
                    selection.select_range(id, &item_ids_for_keys);
                } else {
                    selection.select_single(id);
                }
                sel.set(selection);

                // Scroll to keep focused item visible
                if let Some(ref scroll_sig) = scroll_for_keys {
                    let mut scroll = scroll_sig.get();
                    scroll.scroll_to_item(idx, item_height, viewport_height);
                    // Clamp scroll
                    let max = (content_height - viewport_height).max(0.0);
                    scroll.offset = scroll.offset.clamp(0.0, max);
                    scroll_sig.set(scroll);
                }

                return EventResult::Consume;
            }

            EventResult::Propagate
        });

        #[cfg(feature = "a11y")]
        {
            outer = outer.role(Role::List).label("List");
        }

        outer
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a virtualized list view.
///
/// # Arguments
///
/// * `items` - Slice of `ListItem<T>` to display
/// * `render_item` - Closure that renders each item: `(data: &T, selected: bool) -> View`
///
/// # Example
///
/// ```ignore
/// use lumina_ui::prelude::*;
/// use lumina::Signal;
///
/// let items: Vec<ListItem<String>> = (0..1000)
///     .map(|i| ListItem::new(i as u64, format!("Item {}", i)))
///     .collect();
///
/// let selection = Signal::new(SelectionState::new());
/// let scroll = Signal::new(ScrollState::new());
///
/// let list = list_view(&items, |data, selected| {
///     label(data).build()
/// })
/// .selection(selection)
/// .scroll(scroll)
/// .viewport_height(400.0)
/// .build();
/// ```
pub fn list_view<'a, T, F>(items: &'a [ListItem<T>], render_item: F) -> ListView<'a, T, F>
where
    F: Fn(&T, bool) -> View + Clone + 'static,
    T: 'static,
{
    ListView::new(items, render_item)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn make_items(count: usize) -> Vec<ListItem<String>> {
        (0..count)
            .map(|i| ListItem::new(i as u64, format!("Item {}", i)))
            .collect()
    }

    #[test]
    fn selection_state_single() {
        let mut state = SelectionState::new();
        state.select_single(5);
        assert!(state.is_selected(5));
        assert!(!state.is_selected(3));
    }

    #[test]
    fn selection_state_toggle() {
        let mut state = SelectionState::new();
        state.toggle(1);
        state.toggle(2);
        assert!(state.is_selected(1));
        assert!(state.is_selected(2));
        state.toggle(1);
        assert!(!state.is_selected(1));
    }

    #[test]
    fn selection_state_range() {
        let ids: Vec<u64> = (0..10).collect();
        let mut state = SelectionState::new();
        state.select_single(2);
        state.select_range(5, &ids);
        assert!(state.is_selected(2));
        assert!(state.is_selected(3));
        assert!(state.is_selected(4));
        assert!(state.is_selected(5));
    }

    #[test]
    fn scroll_state_tick() {
        let mut scroll = ScrollState::new();
        scroll.velocity = 100.0;
        scroll.tick(0.016, 1000.0, 300.0, 0.95);
        assert!(scroll.offset > 0.0);
        assert!(scroll.velocity < 100.0);
    }

    #[test]
    fn list_view_builds() {
        let items = make_items(100);
        let view = list_view(&items, |data, _| View::new().text(data)).build();
        let _ = view.id();
    }
}
