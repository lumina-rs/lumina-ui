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
use std::rc::Rc;

use lumina::{
    Color, CursorStyle, EventResult, Key, KeyEvent, Overflow, Position, SharedViewPool, Signal,
    Style, StyleOverride, Transition, View,
};

use lumina::{AccessibilityAttrs, Role};

use crate::scroll_registry::ScrollContainer;
use crate::theme::{Gloss, ScrollOverscroll, Theme, ThemeContext};
use crate::widgets::scroll_controller::{ScrollController, ScrollState};
use crate::widgets::scrollbar::{ScrollbarConfig, ScrollbarState, scrollbar_view};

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
// Theme Colors
// =============================================================================

#[derive(Debug, Clone)]
struct ListThemeColors {
    hover_background: Color,
    selected_background: Color,
    selected_gloss: Option<Gloss>,
    item_radius: f32,
    highlight_inset: f32,
    stripe_color: Option<Color>,

    // Platform abstractions
    spring_response: f32,
    spring_damping: f32,

    focus_ring: Color,
    focus_width: f32,
    focus_offset: f32,
}

impl ListThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.list().debug_validate();
        let colors = theme.colors();
        let list = theme.list();
        let motion = theme.motion_profile();
        let focus = theme.focus_ring();
        let bg = colors.background;
        let luminance = bg.luminance();
        let is_dark = luminance < 0.5;

        Self {
            hover_background: list.hover_background.unwrap_or(colors.hover_overlay),
            selected_gloss: list.selected_gloss.clone(),
            selected_background: list
                .selected_background
                .unwrap_or(colors.primary.with_alpha(if is_dark { 0.2 } else { 0.15 })),
            item_radius: list.item_radius,
            highlight_inset: list.highlight_inset,
            stripe_color: list.stripe_color,
            spring_response: motion.spring_response,
            spring_damping: motion.spring_damping,
            focus_ring: colors.focus_ring,
            focus_width: focus.width,
            focus_offset: focus.offset,
        }
    }
}

// =============================================================================
// Constants
// =============================================================================

const DEFAULT_ITEM_HEIGHT: f32 = 44.0;
const DEFAULT_VIEWPORT_HEIGHT: f32 = 300.0;
/// Default glow color for Android-style overscroll (semi-transparent gray).
const DEFAULT_GLOW_COLOR: Color = Color::rgba(153, 153, 153, 179);
/// Height of the glow gradient overlay as a fraction of the viewport.
const GLOW_HEIGHT_FRACTION: f32 = 0.2;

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
    scrollbar: Option<Signal<ScrollbarState>>,
    item_height: f32,
    viewport_height: f32,
    fill: bool,
    colors: Option<ListThemeColors>,
    scrollbar_config: ScrollbarConfig,
    show_scrollbar: bool,
    striped: bool,
    on_activate: Option<Rc<dyn Fn(u64) + 'static>>,
    overscroll_mode: ScrollOverscroll,
    glow_color: Color,
    pool: Option<SharedViewPool>,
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
            scrollbar: None,
            item_height: DEFAULT_ITEM_HEIGHT,
            viewport_height: DEFAULT_VIEWPORT_HEIGHT,
            fill: true,
            colors: None,
            scrollbar_config: ScrollbarConfig::light(),
            show_scrollbar: true,
            striped: false,
            on_activate: None,
            overscroll_mode: ScrollOverscroll::default(),
            glow_color: DEFAULT_GLOW_COLOR,
            pool: None,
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

    /// Sets a callback for item activation — double-clicking an item, or
    /// pressing Enter with the list focused. Distinct from selection (a single
    /// click): activation is the "open this item" action.
    pub fn on_activate<C: Fn(u64) + 'static>(mut self, callback: C) -> Self {
        self.on_activate = Some(Rc::new(callback));
        self
    }

    /// Binds scrollbar state to a Signal for animated visibility.
    ///
    /// When provided, the scrollbar will animate in/out based on scroll activity.
    /// You must call `ScrollbarState::tick()` in your render loop for animation.
    pub fn scrollbar(mut self, state: Signal<ScrollbarState>) -> Self {
        self.scrollbar = Some(state);
        self
    }

    /// Binds to a ScrollController for managed scroll state.
    ///
    /// This is the recommended way to use list views. The controller
    /// handles physics, scrollbar animation, and rebuild detection.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let controller = ScrollController::new(400.0, items.len() as f32 * 44.0);
    ///
    /// let view = list_view(&items, |data, selected| {
    ///     label(data).build()
    /// })
    /// .controller(&controller)
    /// .selection(selection)
    /// .build();
    /// ```
    pub fn controller(mut self, controller: &ScrollController) -> Self {
        self.scroll = Some(controller.scroll_signal().clone());
        self.scrollbar = Some(controller.scrollbar_signal().clone());
        self.viewport_height = controller.viewport_height();
        self
    }

    /// Sets whether to show the scrollbar (default: true).
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.show_scrollbar = show;
        self
    }

    /// Sets the theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ListThemeColors::from_theme(theme));
        self.scrollbar_config = ScrollbarConfig::from_theme(theme);
        self.overscroll_mode = theme.scroll_overscroll();
        self
    }

    /// Uses dark theme.
    pub fn dark(mut self) -> Self {
        let theme = ThemeContext::current_dark();
        self.colors = Some(ListThemeColors::from_theme(&*theme));
        self.scrollbar_config = ScrollbarConfig::from_theme(&*theme);
        self
    }

    /// Uses light theme.
    pub fn light(mut self) -> Self {
        let theme = ThemeContext::current_light();
        self.colors = Some(ListThemeColors::from_theme(&*theme));
        self.scrollbar_config = ScrollbarConfig::from_theme(&*theme);
        self
    }

    /// Sets the overscroll behavior directly.
    pub fn overscroll(mut self, mode: ScrollOverscroll) -> Self {
        self.overscroll_mode = mode;
        self
    }

    /// Sets the glow color for `ScrollOverscroll::Glow` mode.
    pub fn glow_color(mut self, color: Color) -> Self {
        self.glow_color = color;
        self
    }

    /// Sets item height.
    pub fn item_height(mut self, height: f32) -> Self {
        self.item_height = height;
        self
    }

    /// Pins the visible height to a fixed value instead of filling the
    /// container.
    ///
    /// By default a list **fills its parent** and measures its own height after
    /// layout (see [`fill`](Self::fill)); this opts into a fixed height — for a
    /// list that should size to a set number of rows rather than stretch.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = height;
        self.fill = false;
        self
    }

    /// Sets whether the list fills its parent's height (the default) or uses a
    /// fixed [`viewport_height`](Self::viewport_height).
    ///
    /// A filling list needs no magic height number: it stretches to its flex
    /// parent and learns its real height from layout, virtualizing to match.
    /// The first frame is seeded from the ambient viewport height, so it renders
    /// a screenful immediately rather than flashing empty.
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    /// Enables alternating row stripes.
    pub fn striped(mut self, enabled: bool) -> Self {
        self.striped = enabled;
        self
    }

    /// Binds a view pool for recycling item view allocations.
    ///
    /// When set, the list acquires item views from the pool instead of
    /// allocating fresh ones each frame. This eliminates allocation churn
    /// for virtualized lists — particularly beneficial for large datasets
    /// where items scroll in and out frequently.
    ///
    /// Create the pool once outside the build loop and pass it in each frame:
    ///
    /// ```ignore
    /// let pool = SharedViewPool::new(64);
    ///
    /// // In build:
    /// list_view(&items, render_fn)
    ///     .pool(pool.clone())
    ///     .build()
    /// ```
    pub fn pool(mut self, pool: SharedViewPool) -> Self {
        self.pool = Some(pool);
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
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| ListThemeColors::from_theme(&*ThemeContext::current_theme()));

        // Ensure the scroll state has the correct overscroll mode
        if let Some(ref scroll_signal) = self.scroll {
            let mut state = scroll_signal.get();
            if state.overscroll_mode() != self.overscroll_mode {
                state.set_overscroll_mode(self.overscroll_mode);
                scroll_signal.set(state);
            }
        }

        let scroll_state = self.scroll.as_ref().map(|s| s.get());
        let scroll_offset = scroll_state.as_ref().map(|s| s.offset()).unwrap_or(0.0);
        let (glow_top, glow_bottom) = scroll_state
            .as_ref()
            .map(|s| s.glow_vertical())
            .unwrap_or((0.0, 0.0));

        let selection_state = self.selection.as_ref().map(|s| s.get()).unwrap_or_default();

        // Collect item IDs for range selection
        // In fill mode the visible height comes from layout, one step after this
        // build. The list keys its viewport and reads the height back through a
        // registered signal — persisted across rebuilds via the registry so it
        // never oscillates — seeded from the ambient viewport for the first
        // frame. A fixed `viewport_height` skips all of this.
        let viewport_key: Option<String> = if self.fill {
            let key = crate::widgets::generate_widget_key("list-viewport");
            let height = crate::measured_viewport_signal(&key).unwrap_or_else(|| {
                let seed = crate::viewport().get_untracked().height.max(1.0);
                let signal = Signal::new(seed);
                crate::register_measured_viewport(&key, &signal);
                signal
            });
            self.viewport_height = height.get().max(1.0);
            Some(key)
        } else {
            None
        };

        let item_ids: Vec<u64> = self.items.iter().map(|i| i.id).collect();
        let item_height = self.item_height;
        let viewport_height = self.viewport_height;

        // Calculate scrollbar space to reserve
        let scrollbar_space = if self.show_scrollbar {
            self.scrollbar_config.width + self.scrollbar_config.padding * 2.0
        } else {
            0.0
        };

        // Build visible items
        let total_items = self.items.len();
        let on_activate = self.on_activate.clone();
        let visible = self.visible_range(scroll_offset);
        let items: Vec<View> = visible
            .map(|i| {
                let item = &self.items[i];
                let is_selected = selection_state.is_selected(item.id);
                let y_offset = i as f32 * item_height - scroll_offset;

                let content = (self.render_item)(&item.data, is_selected);

                let bg = if is_selected {
                    colors.selected_background
                } else if self.striped && i % 2 == 1 {
                    colors.stripe_color.unwrap_or(Color::TRANSPARENT)
                } else {
                    Color::TRANSPARENT
                };
                let row_gloss = colors.selected_gloss.as_ref().filter(|_| is_selected);

                let inset = colors.highlight_inset;
                let mut item_style = Style::new()
                    .position(Position::Absolute)
                    .top(y_offset)
                    .left(inset)
                    .right(inset)
                    .height(item_height)
                    .corner_radius(colors.item_radius)
                    .cursor(CursorStyle::Pointer);
                item_style = match row_gloss {
                    Some(gloss) => gloss.apply(item_style),
                    None => item_style.background(bg),
                };

                let item_id = item.id;
                let selection_signal = self.selection.clone();

                let base_view = match self.pool {
                    Some(ref pool) => pool.acquire(),
                    None => View::new(),
                };
                let mut item_view = base_view
                    .key(format!("list-item-{}", item_id))
                    .style(item_style)
                    .child(content)
                    .transition(Transition::response(
                        colors.spring_response,
                        colors.spring_damping,
                    ));
                // A glossy selection is a gradient, and `StyleOverride` can
                // only animate flat colors — the gradient would paint over any
                // background it set. Selection redraws through the selection
                // signal instead, so the state override is simply dropped.
                if colors.selected_gloss.is_none() {
                    item_view = item_view.selected_style(
                        StyleOverride::new().background(colors.selected_background),
                    );
                }
                item_view =
                    item_view.hover_style(StyleOverride::new().background(colors.hover_background));

                // Add click handler for selection
                if let Some(sel) = selection_signal {
                    item_view = item_view.on_click(move || {
                        let mut state = sel.get();
                        state.select_single(item_id);
                        sel.set(state);
                    });
                }

                // Double-click activates the item — the "open" action, separate
                // from the single-click selection above.
                if let Some(activate) = &on_activate {
                    let activate = activate.clone();
                    item_view = item_view.on_double_click(move |_| {
                        activate(item_id);
                        EventResult::Consume
                    });
                }

                {
                    item_view = item_view.accessibility(
                        AccessibilityAttrs::new()
                            .role(Role::ListItem)
                            .label(format!("item {} of {}", i + 1, total_items))
                            .selected(is_selected),
                    );
                }

                item_view
            })
            .collect();

        // Fill mode fills the flex-sized outer; fixed mode takes the set height.
        let inner_style = if self.fill {
            Style::new()
                .position(Position::Relative)
                .width_percent(100.0)
                .height_percent(100.0)
        } else {
            Style::new()
                .position(Position::Relative)
                .left(0.0)
                .right(0.0)
                .height(viewport_height)
        };
        let inner = View::new().style(inner_style).children(items);

        // Fill mode grows to the parent, keyed so the runner can feed its
        // measured height back; fixed mode is an absolute box of the set height.
        let outer_style = if self.fill {
            Style::new()
                .position(Position::Relative)
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .width_percent(100.0)
                .min_height(0.0)
                .padding_edges(0.0, scrollbar_space, 0.0, 0.0)
                .overflow(Overflow::Hidden)
        } else {
            Style::new()
                .position(Position::Absolute)
                .left(0.0)
                .right(scrollbar_space)
                .height(viewport_height)
                .overflow(Overflow::Hidden)
        };

        let mut outer = View::new().style(outer_style).child(inner);
        if let Some(ref key) = viewport_key {
            outer = outer.key(key.clone());
        }

        // Add scroll handler
        let content_height = self.content_height();
        if let Some(scroll_signal) = self.scroll.clone() {
            outer = outer.on_scroll(move |event| {
                let mut state = scroll_signal.get();
                // Set bounds before applying the event (must be set each time as state is cloned)
                state.set_vertical_bounds(content_height, viewport_height);
                // The Scroller reads delta direction, `precise`, `phase`, and the
                // OS-momentum flag straight off the event.
                state.apply_event_vertical(event);
                scroll_signal.set(state);
                EventResult::Consume
            });
        }

        // Add keyboard handler
        let selection_for_keys = self.selection.clone();
        let scroll_for_keys = self.scroll.clone();
        let item_ids_for_keys = item_ids.clone();
        let on_activate_keys = self.on_activate.clone();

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
                Key::Enter if on_activate_keys.is_some() => {
                    if let (Some(activate), Some(id)) = (&on_activate_keys, selection.focused) {
                        activate(id);
                    }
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
                    // Clamp scroll (scroll_to_item already sets the offset)
                    let max = (content_height - viewport_height).max(0.0);
                    let clamped = scroll.offset().clamp(0.0, max);
                    scroll.set_offset(clamped);
                    scroll_sig.set(scroll);
                }

                return EventResult::Consume;
            }

            EventResult::Propagate
        });

        // A list with selection or activation is a keyboard target, so the
        // arrow-key nav and Enter activation reach its handler; a static display
        // list stays out of the tab order.
        if self.selection.is_some() || self.on_activate.is_some() {
            outer = outer.focusable(true).focused_style(
                StyleOverride::new()
                    .outline(colors.focus_width, colors.focus_ring)
                    .outline_offset(colors.focus_offset),
            );
        }

        {
            outer = outer
                .role(Role::List)
                .label(format!("List, {} items", total_items));
        }

        // Add glow overlays for Glow overscroll mode
        if self.overscroll_mode == ScrollOverscroll::Glow {
            let glow_color = self.glow_color;
            let glow_h = viewport_height * GLOW_HEIGHT_FRACTION;

            if glow_top > 0.0 {
                outer = outer.child(
                    View::new().key("glow-top").style(
                        Style::new()
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .right(0.0)
                            .height(glow_h)
                            .gradient(
                                glow_color.with_alpha(glow_color.a * glow_top),
                                Color::TRANSPARENT,
                            )
                            .gradient_angle_degrees(90.0)
                            .pointer_events(false),
                    ),
                );
            }
            if glow_bottom > 0.0 {
                outer = outer.child(
                    View::new().key("glow-bottom").style(
                        Style::new()
                            .position(Position::Absolute)
                            .bottom(0.0)
                            .left(0.0)
                            .right(0.0)
                            .height(glow_h)
                            .gradient(
                                Color::TRANSPARENT,
                                glow_color.with_alpha(glow_color.a * glow_bottom),
                            )
                            .gradient_angle_degrees(90.0)
                            .pointer_events(false),
                    ),
                );
            }
        }

        // Add scrollbar if enabled
        if self.show_scrollbar {
            let content_height = self.content_height();
            let scrollbar_opacity = self
                .scrollbar
                .as_ref()
                .map(|s| s.get().opacity)
                .unwrap_or(1.0);
            let scrollbar_hovered = self
                .scrollbar
                .as_ref()
                .map(|s| s.get().hovered)
                .unwrap_or(false);

            if let Some((scrollbar, thumb)) = scrollbar_view(
                content_height,
                viewport_height,
                scrollbar_opacity,
                scrollbar_hovered,
                &self.scrollbar_config,
                self.scroll.clone(),
                self.scrollbar.clone(),
                Some("list"),
            ) {
                if let Some(scroll_signal) = &self.scroll {
                    crate::scroll_registry::register_scroll_container(
                        ScrollContainer::new(
                            viewport_key
                                .clone()
                                .unwrap_or_else(|| "list-viewport".into()),
                            scroll_signal,
                        )
                        .extent(None)
                        .thumb(thumb),
                    );
                }
                // Wrap outer and scrollbar in a positioned container. In fill
                // mode it grows to the parent (the keyed `outer` fills it, so
                // its measured height is still the viewport height); in fixed
                // mode it takes the set height.
                let wrapper_style = if self.fill {
                    Style::new()
                        .width_percent(100.0)
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .min_height(0.0)
                        .position(Position::Relative)
                } else {
                    Style::new()
                        .width_percent(100.0)
                        .height(viewport_height)
                        .position(Position::Relative)
                };
                outer = View::new()
                    .key("list-with-scrollbar")
                    .style(wrapper_style)
                    .children([outer, scrollbar]);
            }
        }

        outer
    }
}

impl<'a, T, F> From<ListView<'a, T, F>> for View
where
    F: Fn(&T, bool) -> View + Clone + 'static,
    T: 'static,
{
    fn from(list: ListView<'a, T, F>) -> Self {
        list.build()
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
    fn list_view_builds() {
        let items = make_items(100);
        let view = list_view(&items, |data, _| View::new().text(data)).build();
        let _ = view.id();
    }

    #[test]
    fn on_activate_is_stored_and_builds() {
        // The callback used to be stored but never wired to a handler; guard
        // that it's retained (it's now invoked on double-click / Enter) and that
        // a list carrying one still builds.
        let items = make_items(5);
        let lv = list_view(&items, |data, _| View::new().text(data)).on_activate(|_| {});
        assert!(lv.on_activate.is_some());
        let _ = lv.build().id();
    }

    #[test]
    fn list_view_fills_by_default() {
        // No viewport_height: the list fills its container. It builds without a
        // magic height, seeding its visible height from the ambient viewport.
        let items = make_items(100);
        let lv = list_view(&items, |data, _| View::new().text(data));
        assert!(lv.fill, "a fresh list fills its container by default");
        let _ = lv.build().id();
    }

    #[test]
    fn viewport_height_opts_out_of_fill() {
        let items = make_items(10);
        let lv = list_view(&items, |data, _| View::new().text(data)).viewport_height(200.0);
        assert!(!lv.fill, "a fixed viewport_height turns filling off");
        assert_eq!(lv.viewport_height, 200.0);
    }

    #[test]
    fn measured_viewport_registry_round_trips() {
        // The persistence handle a fill-mode list reuses across rebuilds: a
        // registered signal is found by key (so the measured height is not
        // re-seeded), and an unregistered key is absent.
        let signal = Signal::new(0.0);
        crate::register_measured_viewport("list-viewport-test", &signal);
        let found = crate::measured_viewport_signal("list-viewport-test");
        assert!(found.is_some());
        found.unwrap().set(321.0);
        assert_eq!(
            signal.get(),
            321.0,
            "the registry hands back the same signal"
        );
        assert!(crate::measured_viewport_signal("list-viewport-absent").is_none());
    }
}
