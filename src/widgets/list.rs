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

use crate::theme::{Gloss, ScrollOverscroll, Theme, ThemeContext};

// =============================================================================
// Scrollbar State
// =============================================================================

/// State for scrollbar visibility and animation.
///
/// Tracks hover state, visibility timing, and drag state for scrollbars.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScrollbarState {
    /// Whether the scrollbar is currently visible (opacity > 0).
    pub visible: bool,
    /// Current opacity (0.0 to 1.0) for fade animation.
    pub opacity: f32,
    /// Whether the mouse is hovering over the scrollbar.
    pub hovered: bool,
    /// Whether the user is dragging the scrollbar thumb.
    pub dragging: bool,
    /// Time (in seconds) since last scroll activity.
    pub time_since_activity: f32,
    /// Y position where drag started (for vertical scrollbar).
    pub drag_start_y: f32,
    /// X position where drag started (for horizontal scrollbar).
    pub drag_start_x: f32,
    /// Scroll offset when drag started.
    pub drag_start_offset: f32,
}

impl ScrollbarState {
    /// Creates a new scrollbar state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates scrollbar visibility based on scroll activity.
    ///
    /// Call this in your tick loop to handle auto-hide animation.
    ///
    /// # Arguments
    /// * `dt` - Delta time in seconds
    /// * `is_scrolling` - Whether scroll is currently active (velocity > threshold)
    /// * `auto_hide` - Whether to auto-hide when inactive
    /// * `hide_delay` - Seconds to wait before starting fade out
    /// * `fade_duration` - Duration of fade animation in seconds
    pub fn tick(
        &mut self,
        dt: f32,
        is_scrolling: bool,
        auto_hide: bool,
        hide_delay: f32,
        fade_duration: f32,
    ) {
        if is_scrolling || self.hovered || self.dragging {
            // Reset activity timer and show scrollbar
            self.time_since_activity = 0.0;
            self.visible = true;
        } else {
            self.time_since_activity += dt;
        }

        let target_opacity =
            if !auto_hide || self.hovered || self.dragging || self.time_since_activity < hide_delay
            {
                1.0
            } else {
                0.0
            };

        // Animate opacity
        if fade_duration > 0.0 {
            let speed = 1.0 / fade_duration;
            if self.opacity < target_opacity {
                self.opacity = (self.opacity + speed * dt).min(target_opacity);
            } else if self.opacity > target_opacity {
                self.opacity = (self.opacity - speed * dt).max(target_opacity);
            }
        } else {
            self.opacity = target_opacity;
        }

        self.visible = self.opacity > 0.001;
    }

    /// Called when scroll activity occurs (wheel, drag, programmatic).
    pub fn on_scroll_activity(&mut self) {
        self.time_since_activity = 0.0;
        self.visible = true;
        self.opacity = 1.0;
    }
}

// =============================================================================
// Scrollbar Rendering
// =============================================================================

/// Configuration for scrollbar rendering.
#[derive(Debug, Clone)]
pub struct ScrollbarConfig {
    /// Width of the scrollbar.
    pub width: f32,
    /// Corner radius of the scrollbar.
    pub radius: f32,
    /// Minimum height of the thumb.
    pub min_thumb_height: f32,
    /// Track color (behind the thumb).
    pub track_color: Color,
    /// Thumb color (the draggable part).
    pub thumb_color: Color,
    /// Thumb color when hovered.
    pub thumb_hover_color: Color,
    /// Glossy track face, replacing [`track_color`](Self::track_color).
    pub track_gloss: Option<Gloss>,
    /// Glossy thumb face, replacing [`thumb_color`](Self::thumb_color).
    pub thumb_gloss: Option<Gloss>,
    /// Glossy thumb face on hover, replacing
    /// [`thumb_hover_color`](Self::thumb_hover_color).
    pub thumb_hover_gloss: Option<Gloss>,
    /// Padding from the edge of the container.
    pub padding: f32,
}

impl Default for ScrollbarConfig {
    fn default() -> Self {
        Self {
            width: 8.0,
            radius: 4.0,
            min_thumb_height: 32.0,
            track_color: Color::BLACK.with_alpha(0.1),
            thumb_color: Color::BLACK.with_alpha(0.3),
            thumb_hover_color: Color::BLACK.with_alpha(0.5),
            track_gloss: None,
            thumb_gloss: None,
            thumb_hover_gloss: None,
            padding: 2.0,
        }
    }
}

impl ScrollbarConfig {
    /// Creates a config from a theme.
    pub fn from_theme(theme: &dyn Theme) -> Self {
        let sv = theme.scroll_view();
        sv.debug_validate();
        let colors = theme.colors();

        Self {
            width: sv.scrollbar_width,
            radius: sv.scrollbar_radius,
            min_thumb_height: sv.min_thumb_height,
            track_color: sv.track_color.unwrap_or(colors.border.with_alpha(0.2)),
            thumb_color: sv
                .thumb_color
                .unwrap_or(colors.text_secondary.with_alpha(0.4)),
            thumb_hover_color: sv
                .thumb_hover_color
                .unwrap_or(colors.text_secondary.with_alpha(0.6)),
            track_gloss: sv.track_gloss.clone(),
            thumb_gloss: sv.thumb_gloss.clone(),
            thumb_hover_gloss: sv
                .thumb_hover_gloss
                .clone()
                .or_else(|| sv.thumb_gloss.clone()),
            padding: 2.0,
        }
    }

    /// Creates a dark theme config.
    pub fn dark() -> Self {
        Self {
            width: 8.0,
            radius: 4.0,
            min_thumb_height: 32.0,
            track_color: Color::WHITE.with_alpha(0.08),
            thumb_color: Color::WHITE.with_alpha(0.25),
            thumb_hover_color: Color::WHITE.with_alpha(0.45),
            track_gloss: None,
            thumb_gloss: None,
            thumb_hover_gloss: None,
            padding: 2.0,
        }
    }

    /// Creates a light theme config.
    pub fn light() -> Self {
        Self::default()
    }
}

/// Creates a vertical scrollbar View with drag support using the unified controller pattern.
///
/// # Unified Controller Pattern
///
/// Instead of splitting handlers across thumb and track views, a single parent
/// "controller" view handles all pointer events and uses simple math to determine
/// intent (drag thumb vs. click track). This eliminates hit-box conflicts where
/// the thumb accidentally blocks track clicks.
///
/// # Arguments
/// * `scroll_offset` - Current scroll position in pixels
/// * `content_height` - Total height of scrollable content
/// * `viewport_height` - Height of the visible viewport
/// * `opacity` - Opacity for fade animation (0.0 to 1.0)
/// * `hovered` - Whether the scrollbar is hovered
/// * `config` - Scrollbar visual configuration
/// * `scroll_signal` - Optional signal for scroll state (enables dragging)
/// * `scrollbar_signal` - Optional signal for scrollbar state (enables dragging)
// Scrollbar geometry, appearance, and the two optional state signals — the
// natural inputs to render one scrollbar. Kept as positional parameters to
// mirror `scroll_view::scrollbar_view_horizontal`.
#[allow(clippy::too_many_arguments)]
pub fn scrollbar_view(
    scroll_offset: f32,
    content_height: f32,
    viewport_height: f32,
    opacity: f32,
    hovered: bool,
    config: &ScrollbarConfig,
    scroll_signal: Option<Signal<ScrollState>>,
    scrollbar_signal: Option<Signal<ScrollbarState>>,
) -> Option<View> {
    // Don't render if content fits in viewport
    let max_scroll = content_height - viewport_height;
    if max_scroll <= 0.0 {
        return None;
    }

    // Don't render if fully transparent
    if opacity < 0.001 {
        return None;
    }

    // Calculate thumb dimensions
    let visible_ratio = (viewport_height / content_height).min(1.0);
    let track_height = viewport_height - config.padding * 2.0;
    let thumb_height = (track_height * visible_ratio).max(config.min_thumb_height);

    // Calculate thumb position
    let scroll_ratio = (scroll_offset / max_scroll).clamp(0.0, 1.0);
    let thumb_travel = track_height - thumb_height;
    let thumb_y = scroll_ratio * thumb_travel;

    // Check if currently dragging (for cursor style)
    let is_dragging = scrollbar_signal
        .as_ref()
        .map(|s| s.get().dragging)
        .unwrap_or(false);

    // Apply opacity to colors
    let track_color = config
        .track_color
        .with_alpha(config.track_color.a * opacity);
    let thumb_color = if hovered {
        config
            .thumb_hover_color
            .with_alpha(config.thumb_hover_color.a * opacity)
    } else {
        config
            .thumb_color
            .with_alpha(config.thumb_color.a * opacity)
    };
    let track_gloss = config.track_gloss.as_ref().map(|g| g.with_opacity(opacity));
    let thumb_gloss = if hovered {
        config.thumb_hover_gloss.as_ref()
    } else {
        config.thumb_gloss.as_ref()
    }
    .map(|g| g.with_opacity(opacity));

    // === Visual-only children (no handlers, pointer_events disabled) ===

    // Track visual - background for the scrollbar
    // pointer_events_none() lets clicks pass through to parent
    let track_base = Style::new()
        .position(Position::Absolute)
        .right(config.padding)
        .top(config.padding)
        .width(config.width)
        .height(track_height)
        .corner_radius(config.radius)
        .pointer_events_none();
    let track_visual = View::new()
        .key("scrollbar-track")
        .style(match &track_gloss {
            Some(gloss) => gloss.apply(track_base),
            None => track_base.background(track_color),
        });

    // Thumb visual - the draggable indicator
    // pointer_events_none() lets clicks pass through to parent
    let thumb_base = Style::new()
        .position(Position::Absolute)
        .right(config.padding)
        .top(config.padding + thumb_y)
        .width(config.width)
        .height(thumb_height)
        .corner_radius(config.radius)
        .pointer_events_none();
    let thumb_visual = View::new()
        .key("scrollbar-thumb")
        .style(match &thumb_gloss {
            Some(gloss) => gloss.apply(thumb_base),
            None => thumb_base.background(thumb_color),
        });

    // === Unified Controller ===
    // The scrollbar container handles ALL events and uses math to determine intent.
    // Children have pointer_events_none() so events reach this parent controller.

    let cursor = if is_dragging {
        CursorStyle::Grabbing
    } else if hovered {
        CursorStyle::Grab
    } else {
        CursorStyle::Pointer
    };

    // Scrollbar container - handles all events, children are visual-only
    let mut scrollbar = View::new()
        .key("scrollbar")
        .style(
            Style::new()
                .position(Position::Absolute)
                .right(0.0)
                .top(0.0)
                .width(config.width + config.padding * 2.0)
                .height(viewport_height)
                .z_index(10.0)
                .cursor(cursor),
        )
        .children([track_visual, thumb_visual]);

    // Add unified event handlers if signals are provided
    if let (Some(scroll_sig), Some(scrollbar_sig)) = (scroll_signal, scrollbar_signal) {
        // Store dimensions for closures
        let padding = config.padding;

        // === on_pointer_down: Decide thumb drag vs track click ===
        let scroll_for_down = scroll_sig.clone();
        let scrollbar_for_down = scrollbar_sig.clone();
        scrollbar = scrollbar.on_pointer_down(move |event| {
            // local_y is relative to the scrollbar container (computed by ViewTree)
            // Track starts at `padding`, so subtract padding to get Y relative to track top
            let click_y = event.local_y - padding;

            // Calculate current thumb position (must recalculate from current scroll state)
            let current_offset = scroll_for_down.get().offset();
            let current_ratio = (current_offset / max_scroll).clamp(0.0, 1.0);
            let current_thumb_y = current_ratio * thumb_travel;

            // Check if click is on the thumb
            let thumb_top = current_thumb_y;
            let thumb_bottom = current_thumb_y + thumb_height;
            let on_thumb = click_y >= thumb_top && click_y <= thumb_bottom;

            if on_thumb {
                // Start dragging the thumb
                let mut scrollbar_state = scrollbar_for_down.get();
                scrollbar_state.dragging = true;
                scrollbar_state.drag_start_y = event.local_y;
                scrollbar_state.drag_start_offset = current_offset;
                scrollbar_for_down.set(scrollbar_state);
                EventResult::ConsumeAndCapture
            } else {
                // Click on track - jump to position (center thumb on click point)
                let desired_thumb_top = click_y - thumb_height / 2.0;
                let clamped_thumb_top = desired_thumb_top.clamp(0.0, thumb_travel);

                let new_ratio = if thumb_travel > 0.0 {
                    clamped_thumb_top / thumb_travel
                } else {
                    0.0
                };
                let target_offset = (new_ratio * max_scroll).clamp(0.0, max_scroll);

                let mut scroll_state = scroll_for_down.get();
                scroll_state.set_offset(target_offset);
                scroll_for_down.set(scroll_state);

                EventResult::Consume
            }
        });

        // === on_pointer_move: Handle drag and hover ===
        let scroll_for_move = scroll_sig.clone();
        let scrollbar_for_move = scrollbar_sig.clone();
        scrollbar = scrollbar.on_pointer_move(move |event| {
            let scrollbar_state = scrollbar_for_move.get();

            if scrollbar_state.dragging {
                // Update scroll position based on drag delta (using local coordinates)
                let drag_delta = event.local_y - scrollbar_state.drag_start_y;
                let scroll_delta = if thumb_travel > 0.0 {
                    drag_delta / thumb_travel * max_scroll
                } else {
                    0.0
                };

                let new_offset =
                    (scrollbar_state.drag_start_offset + scroll_delta).clamp(0.0, max_scroll);
                let mut scroll_state = scroll_for_move.get();
                scroll_state.set_offset(new_offset);
                scroll_for_move.set(scroll_state);

                return EventResult::Consume;
            }

            // Update hover state based on whether pointer is over thumb
            let click_y = event.local_y - padding;
            let current_offset = scroll_for_move.get().offset();
            let current_ratio = (current_offset / max_scroll).clamp(0.0, 1.0);
            let current_thumb_y = current_ratio * thumb_travel;
            let thumb_top = current_thumb_y;
            let thumb_bottom = current_thumb_y + thumb_height;
            let on_thumb = click_y >= thumb_top && click_y <= thumb_bottom;

            let mut new_state = scrollbar_for_move.get();
            if new_state.hovered != on_thumb {
                new_state.hovered = on_thumb;
                scrollbar_for_move.set(new_state);
            }

            EventResult::Propagate
        });

        // === on_pointer_up: End drag ===
        let scrollbar_for_up = scrollbar_sig.clone();
        scrollbar = scrollbar.on_pointer_up(move |_| {
            let mut scrollbar_state = scrollbar_for_up.get();
            if scrollbar_state.dragging {
                scrollbar_state.dragging = false;
                scrollbar_for_up.set(scrollbar_state);
                return EventResult::Release;
            }
            EventResult::Propagate
        });

        // === on_mouse_enter: Show scrollbar as hovered area ===
        let scrollbar_for_enter = scrollbar_sig.clone();
        scrollbar = scrollbar.on_mouse_enter(move |_| {
            let mut scrollbar_state = scrollbar_for_enter.get();
            scrollbar_state.on_scroll_activity(); // Keep visible while hovering
            scrollbar_for_enter.set(scrollbar_state);
            EventResult::Propagate
        });

        // === on_mouse_leave: Clear hover state (but not while dragging) ===
        let scrollbar_for_leave = scrollbar_sig;
        scrollbar = scrollbar.on_mouse_leave(move |_| {
            let scrollbar_state = scrollbar_for_leave.get();
            // Don't clear hover while dragging - we need to preserve capture
            // Hover will be recalculated when drag ends
            if !scrollbar_state.dragging {
                let mut state = scrollbar_state;
                state.hovered = false;
                scrollbar_for_leave.set(state);
            }
            EventResult::Propagate
        });
    }

    Some(scrollbar)
}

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
// Scroll Axis
// =============================================================================

/// Scroll direction(s) for a scroll view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollAxis {
    /// Vertical scrolling only (default).
    #[default]
    Vertical,
    /// Horizontal scrolling only.
    Horizontal,
    /// Both vertical and horizontal scrolling.
    Both,
}

// =============================================================================
// Scroll Physics (relocated to lumina::Scroller)
// =============================================================================

// The scroll physics — momentum, velocity estimation, rubber-band overscroll,
// and the bounce spring — now live in Lumina as [`lumina::Scroller`]. lumina-ui
// keeps the *widgets* (scrollbar visuals, the [`ScrollController`] glue) as thin
// readers of the primitive. `ScrollState` is retained as an alias so the many
// existing imports compile unchanged.
pub use lumina::{
    DECELERATION_FAST, DECELERATION_NORMAL, INPUT_GRACE_PERIOD, MAX_MOMENTUM_VELOCITY,
    RUBBER_BAND_COEFFICIENT, Scroller, Scroller as ScrollState, VELOCITY_THRESHOLD,
    VELOCITY_WINDOW,
};

// =============================================================================
// Scroll Controller
// =============================================================================

/// High-level scroll controller that manages all scroll state and logic.
///
/// Encapsulates scroll physics, scrollbar visibility, and rebuild detection
/// so applications don't need to manage these details manually.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::ScrollController;
///
/// // Create vertical scroll controller
/// let mut scroll = ScrollController::new(400.0, 1200.0);
///
/// // Or horizontal scroll controller
/// let mut hscroll = ScrollController::horizontal(600.0, 2000.0);
///
/// // Or both axes
/// let mut scroll2d = ScrollController::both(600.0, 2000.0, 400.0, 1200.0);
///
/// // In your event loop:
/// loop {
///     // 1. Tick physics (call at high rate, e.g., 240Hz)
///     scroll.tick(dt);
///
///     // 2. Check if UI needs rebuild (call at frame rate)
///     if scroll.needs_rebuild() {
///         let ui = scroll_view(content)
///             .controller(&scroll)
///             .build();
///         tree.set_root(ui);
///     }
///
///     // 3. Render
///     renderer.frame(...).view_tree(&tree).present();
/// }
/// ```
#[derive(Debug, Clone)]
pub struct ScrollController {
    /// Scroll state signal (owned)
    scroll: Signal<ScrollState>,
    /// Scrollbar state signal (owned) - vertical
    scrollbar: Signal<ScrollbarState>,
    /// Scrollbar state signal (owned) - horizontal
    scrollbar_h: Signal<ScrollbarState>,
    /// Scroll axis configuration
    axis: ScrollAxis,
    /// Optional key prefix for multi-instance support.
    ///
    /// When set, the scroll view uses `"{prefix}-scroll-content"` etc. instead
    /// of the default `"scroll-content"`. The same prefix is used by
    /// [`update_bounds`](Self::update_bounds) to read the correct viewport.
    key_prefix: Option<String>,
    /// Viewport width in pixels
    viewport_width: f32,
    /// Viewport height in pixels
    viewport_height: f32,
    /// Content width in pixels
    content_width: f32,
    /// Content height in pixels
    content_height: f32,
    /// Friction coefficient (velocity retained after 1 second)
    friction: f32,
    /// User override for auto-hide. `None` means follow the ambient theme's
    /// `ScrollViewTheme::auto_hide`; `Some(v)` is an explicit caller choice.
    auto_hide_override: Option<bool>,
    /// Delay before scrollbar starts fading (seconds)
    hide_delay: f32,
    /// User override for fade duration. `None` means follow the ambient theme's
    /// `ScrollViewTheme::fade_duration`; `Some(v)` is an explicit caller choice.
    fade_duration_override: Option<f32>,
    // Change tracking for rebuild detection
    prev_offset: f32,
    prev_offset_x: f32,
    prev_dragging: bool,
    prev_dragging_h: bool,
    prev_hovered: bool,
    prev_hovered_h: bool,
    prev_scrolling: bool,
    prev_glow_active: bool,
    needs_rebuild: bool,
}

impl ScrollController {
    /// Creates a new vertical scroll controller.
    ///
    /// # Arguments
    /// * `viewport_height` - Height of the visible area
    /// * `content_height` - Total height of scrollable content
    pub fn new(viewport_height: f32, content_height: f32) -> Self {
        let mut initial_state = ScrollState::new();
        initial_state.set_vertical_bounds(content_height, viewport_height);
        Self {
            scroll: Signal::new(initial_state),
            scrollbar: Signal::new(ScrollbarState::new()),
            scrollbar_h: Signal::new(ScrollbarState::new()),
            axis: ScrollAxis::Vertical,
            key_prefix: None,
            viewport_width: 0.0,
            viewport_height,
            content_width: 0.0,
            content_height,
            friction: DEFAULT_FRICTION,
            auto_hide_override: None,
            hide_delay: 1.0,
            fade_duration_override: None,
            prev_offset: 0.0,
            prev_offset_x: 0.0,
            prev_dragging: false,
            prev_dragging_h: false,
            prev_hovered: false,
            prev_hovered_h: false,
            prev_scrolling: false,
            prev_glow_active: false,
            needs_rebuild: true, // Initial build needed
        }
    }

    /// Creates a new horizontal scroll controller.
    ///
    /// # Arguments
    /// * `viewport_width` - Width of the visible area
    /// * `content_width` - Total width of scrollable content
    pub fn horizontal(viewport_width: f32, content_width: f32) -> Self {
        let mut initial_state = ScrollState::new();
        initial_state.set_horizontal_bounds(content_width, viewport_width);
        Self {
            scroll: Signal::new(initial_state),
            scrollbar: Signal::new(ScrollbarState::new()),
            scrollbar_h: Signal::new(ScrollbarState::new()),
            axis: ScrollAxis::Horizontal,
            key_prefix: None,
            viewport_width,
            viewport_height: 0.0,
            content_width,
            content_height: 0.0,
            friction: DEFAULT_FRICTION,
            auto_hide_override: None,
            hide_delay: 1.0,
            fade_duration_override: None,
            prev_offset: 0.0,
            prev_offset_x: 0.0,
            prev_dragging: false,
            prev_dragging_h: false,
            prev_hovered: false,
            prev_hovered_h: false,
            prev_scrolling: false,
            prev_glow_active: false,
            needs_rebuild: true,
        }
    }

    /// Creates a scroll controller that supports both axes.
    ///
    /// # Arguments
    /// * `viewport_width` - Width of the visible area
    /// * `content_width` - Total width of scrollable content
    /// * `viewport_height` - Height of the visible area
    /// * `content_height` - Total height of scrollable content
    pub fn both(
        viewport_width: f32,
        content_width: f32,
        viewport_height: f32,
        content_height: f32,
    ) -> Self {
        let mut initial_state = ScrollState::new();
        initial_state.set_bounds(
            content_width,
            viewport_width,
            content_height,
            viewport_height,
        );
        Self {
            scroll: Signal::new(initial_state),
            scrollbar: Signal::new(ScrollbarState::new()),
            scrollbar_h: Signal::new(ScrollbarState::new()),
            axis: ScrollAxis::Both,
            key_prefix: None,
            viewport_width,
            viewport_height,
            content_width,
            content_height,
            friction: DEFAULT_FRICTION,
            auto_hide_override: None,
            hide_delay: 1.0,
            fade_duration_override: None,
            prev_offset: 0.0,
            prev_offset_x: 0.0,
            prev_dragging: false,
            prev_dragging_h: false,
            prev_hovered: false,
            prev_hovered_h: false,
            prev_scrolling: false,
            prev_glow_active: false,
            needs_rebuild: true,
        }
    }

    /// Returns the scroll axis configuration.
    pub fn axis(&self) -> ScrollAxis {
        self.axis
    }

    /// Sets a key prefix for multi-instance support.
    ///
    /// When multiple scroll views coexist in the same tree, each needs
    /// unique keys. The prefix is shared with the scroll view builder via
    /// [`ScrollViewBuilder::controller`] and used by [`update_bounds`](Self::update_bounds).
    pub fn key_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.key_prefix = Some(prefix.into());
        self
    }

    /// Returns the key prefix, if set.
    pub fn get_key_prefix(&self) -> Option<&str> {
        self.key_prefix.as_deref()
    }

    /// Sets the viewport height.
    pub fn set_viewport_height(&mut self, height: f32) {
        if (self.viewport_height - height).abs() > 0.5 {
            self.viewport_height = height;
            let mut state = self.scroll.get();
            state.set_vertical_bounds(state.content_height(), height);
            self.scroll.set(state);
            self.needs_rebuild = true;
        }
    }

    /// Sets the viewport width.
    pub fn set_viewport_width(&mut self, width: f32) {
        if (self.viewport_width - width).abs() > 0.5 {
            self.viewport_width = width;
            let mut state = self.scroll.get();
            state.set_horizontal_bounds(state.content_width(), width);
            self.scroll.set(state);
            self.needs_rebuild = true;
        }
    }

    /// Sets the content height.
    pub fn set_content_height(&mut self, height: f32) {
        if (self.content_height - height).abs() > 0.5 {
            self.content_height = height;
            let mut state = self.scroll.get();
            state.set_vertical_bounds(height, state.viewport_height());
            self.scroll.set(state);
            self.needs_rebuild = true;
        }
    }

    /// Sets the content width.
    pub fn set_content_width(&mut self, width: f32) {
        if (self.content_width - width).abs() > 0.5 {
            self.content_width = width;
            let mut state = self.scroll.get();
            state.set_horizontal_bounds(width, state.viewport_width());
            self.scroll.set(state);
            self.needs_rebuild = true;
        }
    }

    /// Updates scroll bounds from measured layout sizes in the view tree.
    ///
    /// Call this in an `after_layout` callback to auto-detect content and
    /// viewport dimensions instead of hardcoding them. Uses the controller's
    /// key prefix (if set) to find the correct viewport node.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let scroll = ScrollController::new(400.0, 0.0); // content_height auto-measured
    ///
    /// app.after_layout({
    ///     let mut scroll = scroll.clone();
    ///     move |tree| scroll.update_bounds(tree)
    /// });
    /// ```
    pub fn update_bounds(&mut self, tree: &lumina::ViewTree) {
        let (content_key, viewport_key) = match &self.key_prefix {
            Some(prefix) => (
                format!("{prefix}-scroll-content"),
                format!("{prefix}-scroll-viewport"),
            ),
            None => ("scroll-content".to_string(), "scroll-viewport".to_string()),
        };

        let mut cw = self.content_width;
        let mut ch = self.content_height;
        let mut vw = self.viewport_width;
        let mut vh = self.viewport_height;

        // Read the actual content extent from the inner content node's layout bounds.
        if let Some((_, bounds)) = tree.view_by_key(&content_key) {
            match self.axis {
                ScrollAxis::Vertical => ch = bounds.height,
                ScrollAxis::Horizontal => cw = bounds.width,
                ScrollAxis::Both => {
                    cw = bounds.width;
                    ch = bounds.height;
                }
            }
        }
        // Read the actual viewport layout size
        if let Some((_, bounds)) = tree.view_by_key(&viewport_key) {
            match self.axis {
                ScrollAxis::Vertical => vh = bounds.height,
                ScrollAxis::Horizontal => vw = bounds.width,
                ScrollAxis::Both => {
                    vw = bounds.width;
                    vh = bounds.height;
                }
            }
        }

        // Update local fields
        self.content_width = cw;
        self.content_height = ch;
        self.viewport_width = vw;
        self.viewport_height = vh;

        // Push to shared ScrollState so other clones (tick, build) see them
        let mut state = self.scroll.get();
        state.set_bounds(cw, vw, ch, vh);
        self.scroll.set(state);
    }

    /// Sets the friction coefficient (0.0-1.0, lower = more friction).
    pub fn set_friction(&mut self, friction: f32) {
        self.friction = friction.clamp(0.0, 1.0);
    }

    /// Sets the overscroll behavior on the underlying scroll state.
    pub fn set_overscroll_mode(&mut self, mode: ScrollOverscroll) {
        let mut state = self.scroll.get();
        state.set_overscroll_mode(mode);
        self.scroll.set(state);
    }

    /// Sets whether the scrollbar auto-hides when inactive.
    ///
    /// This is an explicit override that takes precedence over the ambient
    /// theme's [`ScrollViewTheme::auto_hide`](crate::theme::ScrollViewTheme).
    /// Call [`use_theme_auto_hide()`](Self::use_theme_auto_hide) to clear
    /// the override and follow the theme again.
    pub fn set_auto_hide(&mut self, auto_hide: bool) {
        self.auto_hide_override = Some(auto_hide);
    }

    /// Clears any explicit auto-hide override and follows the ambient theme.
    ///
    /// After calling this, the controller resolves auto-hide behavior from
    /// `ThemeContext::current_theme().scroll_view().auto_hide` on each tick,
    /// so live theme switches are picked up automatically.
    pub fn use_theme_auto_hide(&mut self) {
        self.auto_hide_override = None;
    }

    /// Returns the effective auto-hide value the controller will use on the
    /// next tick: the explicit override if set, otherwise the ambient theme's
    /// `ScrollViewTheme::auto_hide`.
    pub fn auto_hide(&self) -> bool {
        self.auto_hide_override
            .unwrap_or_else(|| ThemeContext::current_theme().scroll_view().auto_hide)
    }

    /// Sets the scrollbar fade-out duration in seconds.
    ///
    /// This is an explicit override that takes precedence over the ambient
    /// theme's [`ScrollViewTheme::fade_duration`](crate::theme::ScrollViewTheme).
    /// Call [`use_theme_fade_duration()`](Self::use_theme_fade_duration) to
    /// clear the override and follow the theme again.
    ///
    /// Negative values are clamped to `0.0` (instant transition).
    pub fn set_fade_duration(&mut self, fade_duration: f32) {
        self.fade_duration_override = Some(fade_duration.max(0.0));
    }

    /// Clears any explicit fade-duration override and follows the ambient theme.
    ///
    /// After calling this, the controller resolves fade duration from
    /// `ThemeContext::current_theme().scroll_view().fade_duration` on each
    /// tick, so live theme switches are picked up automatically.
    pub fn use_theme_fade_duration(&mut self) {
        self.fade_duration_override = None;
    }

    /// Returns the effective fade duration the controller will use on the
    /// next tick: the explicit override if set, otherwise the ambient theme's
    /// `ScrollViewTheme::fade_duration`.
    pub fn fade_duration(&self) -> f32 {
        self.fade_duration_override
            .unwrap_or_else(|| ThemeContext::current_theme().scroll_view().fade_duration)
    }

    /// Returns the scroll state signal for binding to ScrollView.
    pub fn scroll_signal(&self) -> &Signal<ScrollState> {
        &self.scroll
    }

    /// Returns the vertical scrollbar state signal for binding to ScrollView.
    pub fn scrollbar_signal(&self) -> &Signal<ScrollbarState> {
        &self.scrollbar
    }

    /// Returns the horizontal scrollbar state signal for binding to ScrollView.
    pub fn scrollbar_h_signal(&self) -> &Signal<ScrollbarState> {
        &self.scrollbar_h
    }

    /// Returns the current vertical scroll offset.
    pub fn offset(&self) -> f32 {
        self.scroll.get().offset()
    }

    /// Returns the current horizontal scroll offset.
    pub fn offset_x(&self) -> f32 {
        self.scroll.get().offset_x()
    }

    /// Returns the current vertical scroll velocity.
    pub fn velocity(&self) -> f32 {
        self.scroll.get().velocity()
    }

    /// Returns the current horizontal scroll velocity.
    pub fn velocity_x(&self) -> f32 {
        self.scroll.get().velocity_x()
    }

    /// Returns the vertical glow intensities (top, bottom) for `ScrollOverscroll::Glow`.
    pub fn glow_vertical(&self) -> (f32, f32) {
        self.scroll.get().glow_vertical()
    }

    /// Returns the horizontal glow intensities (left, right) for `ScrollOverscroll::Glow`.
    pub fn glow_horizontal(&self) -> (f32, f32) {
        self.scroll.get().glow_horizontal()
    }

    /// Sets the vertical scroll offset directly (stops any momentum).
    pub fn set_offset(&mut self, offset: f32) {
        let state = self.scroll.get();
        let max = (state.content_height() - state.viewport_height()).max(0.0);
        let clamped = offset.clamp(0.0, max);
        let mut state = self.scroll.get();
        state.set_offset(clamped);
        self.scroll.set(state);
    }

    /// Scrolls to ensure the item at the given index is visible (instant).
    ///
    /// If the item is already visible, this is a no-op. Otherwise, scrolls
    /// the minimum amount needed to bring the item into view.
    ///
    /// # Arguments
    /// * `index` - Zero-based index of the item
    /// * `item_height` - Height of each item in pixels
    pub fn scroll_to_item(&mut self, index: usize, item_height: f32) {
        let mut state = self.scroll.get();
        state.scroll_to_item(index, item_height, self.viewport_height);
        self.scroll.set(state);
        self.needs_rebuild = true;
    }

    /// Scrolls to ensure the item at the given index is visible, with smooth animation.
    ///
    /// Uses spring physics for an Apple-style smooth scroll transition.
    pub fn scroll_to_item_animated(&mut self, index: usize, item_height: f32) {
        let mut state = self.scroll.get();
        state.scroll_to_item_ex(index, item_height, self.viewport_height, true);
        self.scroll.set(state);
        self.needs_rebuild = true;
    }

    /// Sets the horizontal scroll offset directly (stops any momentum).
    pub fn set_offset_x(&mut self, offset: f32) {
        let state = self.scroll.get();
        let max = (state.content_width() - state.viewport_width()).max(0.0);
        let clamped = offset.clamp(0.0, max);
        let mut state = self.scroll.get();
        state.set_offset_x(clamped);
        self.scroll.set(state);
    }

    /// Scrolls to an arbitrary vertical offset, optionally with animation.
    ///
    /// When `animated` is true, uses spring physics for a smooth transition.
    /// The target is clamped to valid scroll bounds.
    pub fn scroll_to(&mut self, y: f32, animated: bool) {
        let mut state = self.scroll.get();
        state.scroll_to(y, animated);
        self.scroll.set(state);
        self.needs_rebuild = true;
    }

    /// Scrolls to an arbitrary horizontal offset, optionally with animation.
    ///
    /// When `animated` is true, uses spring physics for a smooth transition.
    /// The target is clamped to valid scroll bounds.
    pub fn scroll_to_x(&mut self, x: f32, animated: bool) {
        let mut state = self.scroll.get();
        state.scroll_to_x(x, animated);
        self.scroll.set(state);
        self.needs_rebuild = true;
    }

    /// Scrolls to an arbitrary 2D offset, optionally with animation.
    ///
    /// Both axes animate independently when `animated` is true.
    pub fn scroll_to_xy(&mut self, x: f32, y: f32, animated: bool) {
        let mut state = self.scroll.get();
        state.scroll_to_xy(x, y, animated);
        self.scroll.set(state);
        self.needs_rebuild = true;
    }

    /// Returns true if currently scrolling (has velocity on any active axis).
    pub fn is_scrolling(&self) -> bool {
        let state = self.scroll.get();
        match self.axis {
            ScrollAxis::Vertical => state.velocity().abs() > 1.0,
            ScrollAxis::Horizontal => state.velocity_x().abs() > 1.0,
            ScrollAxis::Both => state.velocity().abs() > 1.0 || state.velocity_x().abs() > 1.0,
        }
    }

    /// Returns true if either scrollbar is being dragged.
    pub fn is_dragging(&self) -> bool {
        self.scrollbar.get().dragging || self.scrollbar_h.get().dragging
    }

    /// Updates scroll physics and scrollbar animation.
    ///
    /// Call this at a high rate (e.g., 240Hz) for smooth physics.
    pub fn tick(&mut self, dt: f32) {
        let mut scroll = self.scroll.get_untracked();

        let old_offset = scroll.offset();
        let old_offset_x = scroll.offset_x();
        let old_velocity = scroll.velocity();
        let old_velocity_x = scroll.velocity_x();
        let old_glow_v = scroll.glow_vertical();
        let old_glow_h = scroll.glow_horizontal();

        // Advance physics. The Scroller ticks both axes from its stored bounds
        // (set by the constructor, update_bounds, or the setters); an axis with no
        // scrollable range is inert, so this is correct for every ScrollAxis.
        scroll.tick(dt);

        // Only set if changed (to avoid unnecessary observer notifications)
        let v_changed = (scroll.offset() - old_offset).abs() > 0.001
            || (scroll.velocity() - old_velocity).abs() > 0.1;
        let h_changed = (scroll.offset_x() - old_offset_x).abs() > 0.001
            || (scroll.velocity_x() - old_velocity_x).abs() > 0.1;
        let new_glow_v = scroll.glow_vertical();
        let new_glow_h = scroll.glow_horizontal();
        let glow_changed = (new_glow_v.0 - old_glow_v.0).abs() > 0.001
            || (new_glow_v.1 - old_glow_v.1).abs() > 0.001
            || (new_glow_h.0 - old_glow_h.0).abs() > 0.001
            || (new_glow_h.1 - old_glow_h.1).abs() > 0.001;
        if v_changed || h_changed || glow_changed {
            self.scroll.set(scroll);
        }

        // Resolve theme-driven knobs once per tick: explicit overrides win,
        // otherwise read from the ambient theme so runtime theme switches are
        // honored without rebuilding the controller.
        let auto_hide = self.auto_hide();
        let fade_duration = self.fade_duration();

        // Update vertical scrollbar visibility.
        //
        // ScrollbarState::tick mutates internal timing fields (e.g.
        // `time_since_activity`) on every call. We must persist them every
        // tick or the fade timer cannot accumulate across frames — but we
        // only want to wake observers when the user-visible opacity actually
        // changed. `set_quiet` updates the underlying value without firing
        // notifications; `set` notifies and triggers a redraw.
        if matches!(self.axis, ScrollAxis::Vertical | ScrollAxis::Both) {
            let is_scrolling_v = self.scroll.get_untracked().velocity().abs() > 1.0;
            let mut scrollbar = self.scrollbar.get_untracked();
            let old_opacity = scrollbar.opacity;
            scrollbar.tick(
                dt,
                is_scrolling_v,
                auto_hide,
                self.hide_delay,
                fade_duration,
            );
            if (scrollbar.opacity - old_opacity).abs() > 0.001 {
                self.scrollbar.set(scrollbar);
            } else {
                self.scrollbar.set_quiet(scrollbar);
            }
        }

        // Update horizontal scrollbar visibility (see note above).
        if matches!(self.axis, ScrollAxis::Horizontal | ScrollAxis::Both) {
            let is_scrolling_h = self.scroll.get_untracked().velocity_x().abs() > 1.0;
            let mut scrollbar_h = self.scrollbar_h.get_untracked();
            let old_opacity = scrollbar_h.opacity;
            scrollbar_h.tick(
                dt,
                is_scrolling_h,
                auto_hide,
                self.hide_delay,
                fade_duration,
            );
            if (scrollbar_h.opacity - old_opacity).abs() > 0.001 {
                self.scrollbar_h.set(scrollbar_h);
            } else {
                self.scrollbar_h.set_quiet(scrollbar_h);
            }
        }

        self.detect_changes();
    }

    /// Detects state changes and sets `needs_rebuild` flag.
    fn detect_changes(&mut self) {
        let scroll = self.scroll.get_untracked();
        let scrollbar = self.scrollbar.get_untracked();
        let scrollbar_h = self.scrollbar_h.get_untracked();
        let is_scrolling = self.is_scrolling();

        // Vertical scrollbar changes
        if scrollbar.dragging != self.prev_dragging {
            self.needs_rebuild = true;
        }
        if scrollbar.hovered != self.prev_hovered && !scrollbar.dragging {
            self.needs_rebuild = true;
        }

        // Horizontal scrollbar changes
        if scrollbar_h.dragging != self.prev_dragging_h {
            self.needs_rebuild = true;
        }
        if scrollbar_h.hovered != self.prev_hovered_h && !scrollbar_h.dragging {
            self.needs_rebuild = true;
        }

        // Rebuild when scrolling stops
        if self.prev_scrolling && !is_scrolling {
            self.needs_rebuild = true;
        }

        // Rebuild when vertical offset changes significantly (for thumb position)
        if (scroll.offset() - self.prev_offset).abs() > 0.5 {
            self.needs_rebuild = true;
        }

        // Rebuild when horizontal offset changes significantly
        if (scroll.offset_x() - self.prev_offset_x).abs() > 0.5 {
            self.needs_rebuild = true;
        }

        // Rebuild when glow intensities change (for Glow overscroll mode)
        let (glow_v_start, glow_v_end) = scroll.glow_vertical();
        let (glow_h_start, glow_h_end) = scroll.glow_horizontal();
        let glow_active =
            glow_v_start > 0.01 || glow_v_end > 0.01 || glow_h_start > 0.01 || glow_h_end > 0.01;
        if glow_active || self.prev_glow_active {
            self.needs_rebuild = true;
        }

        // Update previous state
        self.prev_offset = scroll.offset();
        self.prev_offset_x = scroll.offset_x();
        self.prev_dragging = scrollbar.dragging;
        self.prev_dragging_h = scrollbar_h.dragging;
        self.prev_hovered = scrollbar.hovered;
        self.prev_hovered_h = scrollbar_h.hovered;
        self.prev_scrolling = is_scrolling;
        self.prev_glow_active = glow_active;
    }

    /// Returns true if the UI needs to be rebuilt.
    ///
    /// Call this at frame rate. Clears the flag after returning true.
    pub fn needs_rebuild(&mut self) -> bool {
        let result = self.needs_rebuild;
        self.needs_rebuild = false;
        result
    }

    /// Forces a rebuild on the next `needs_rebuild()` check.
    pub fn request_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    /// Returns viewport height (from shared scroll state).
    pub fn viewport_height(&self) -> f32 {
        self.scroll.get().viewport_height()
    }

    /// Returns viewport width (from shared scroll state).
    pub fn viewport_width(&self) -> f32 {
        self.scroll.get().viewport_width()
    }

    /// Returns content height (from shared scroll state).
    pub fn content_height(&self) -> f32 {
        self.scroll.get().content_height()
    }

    /// Returns content width (from shared scroll state).
    pub fn content_width(&self) -> f32 {
        self.scroll.get().content_width()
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

/// Default scroll sensitivity.
pub const DEFAULT_SCROLL_SENSITIVITY: f32 = 40.0;

/// Default friction for momentum scrolling.
/// This is the velocity multiplier applied per SECOND (not per frame).
/// 0.05 means velocity drops to 5% after 1 second (smooth iOS-like deceleration).
pub const DEFAULT_FRICTION: f32 = 0.05;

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

            if let Some(scrollbar) = scrollbar_view(
                scroll_offset,
                content_height,
                viewport_height,
                scrollbar_opacity,
                scrollbar_hovered,
                &self.scrollbar_config,
                self.scroll.clone(),
                self.scrollbar.clone(),
            ) {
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

    #[test]
    fn scroll_controller_scroll_to_item() {
        let mut controller = ScrollController::new(200.0, 4400.0);

        // Item 50 at height 44.0 is at y=2200, well below viewport (0..200)
        controller.scroll_to_item(50, 44.0);
        let offset = controller.offset();
        // Item bottom = 50*44 + 44 = 2244, viewport = 200
        // Expected offset = 2244 - 200 = 2044
        assert!(
            (offset - 2044.0).abs() < 1.0,
            "Expected offset ~2044, got {}",
            offset
        );

        // Item 0 should scroll back to top
        controller.scroll_to_item(0, 44.0);
        assert!(
            controller.offset().abs() < 1.0,
            "Expected offset ~0, got {}",
            controller.offset()
        );

        // Item already visible should not change offset
        controller.scroll_to_item(2, 44.0); // item at y=88..132, viewport 0..200
        assert!(
            controller.offset().abs() < 1.0,
            "Visible item should not change offset, got {}",
            controller.offset()
        );
    }

    #[test]
    fn scroll_controller_auto_hide_follows_ambient_theme() {
        use crate::theme::{FrostedTheme, HighContrastTheme};

        // Frosted's ScrollViewTheme has auto_hide: true
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));
        let controller = ScrollController::new(200.0, 1000.0);
        assert!(
            controller.auto_hide(),
            "Default controller under FrostedTheme should auto-hide"
        );

        // HighContrastTheme has auto_hide: false (always show)
        ThemeContext::set_current(ThemeContext::new(
            HighContrastTheme::new(),
            HighContrastTheme::new(),
        ));
        assert!(
            !controller.auto_hide(),
            "Same controller under HighContrastTheme should follow theme and not auto-hide"
        );
    }

    #[test]
    fn scroll_controller_set_auto_hide_overrides_theme() {
        use crate::theme::HighContrastTheme;

        // Theme says always show...
        ThemeContext::set_current(ThemeContext::new(
            HighContrastTheme::new(),
            HighContrastTheme::new(),
        ));
        let mut controller = ScrollController::new(200.0, 1000.0);
        assert!(!controller.auto_hide());

        // ...but explicit override wins.
        controller.set_auto_hide(true);
        assert!(
            controller.auto_hide(),
            "Explicit set_auto_hide(true) must override theme's always-show setting"
        );

        // Clearing the override returns to theme tracking.
        controller.use_theme_auto_hide();
        assert!(
            !controller.auto_hide(),
            "use_theme_auto_hide should restore theme-driven behavior"
        );
    }

    #[test]
    fn scroll_controller_fade_duration_follows_ambient_theme() {
        use crate::theme::{FrostedTheme, SolsticeTheme};

        // Frosted's ScrollViewTheme has the default fade_duration of 0.3
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));
        let controller = ScrollController::new(200.0, 1000.0);
        assert!(
            (controller.fade_duration() - 0.3).abs() < 1e-6,
            "Default controller under FrostedTheme should report fade_duration 0.3, got {}",
            controller.fade_duration()
        );

        // Solstice overrides it to 0.2
        ThemeContext::set_current(ThemeContext::new(
            SolsticeTheme::new(),
            SolsticeTheme::new(),
        ));
        assert!(
            (controller.fade_duration() - 0.2).abs() < 1e-6,
            "Same controller under SolsticeTheme should pick up theme's 0.2, got {}",
            controller.fade_duration()
        );
    }

    #[test]
    fn scroll_controller_set_fade_duration_overrides_theme() {
        use crate::theme::SolsticeTheme;

        ThemeContext::set_current(ThemeContext::new(
            SolsticeTheme::new(),
            SolsticeTheme::new(),
        ));
        let mut controller = ScrollController::new(200.0, 1000.0);
        // Sanity: theme value first.
        assert!((controller.fade_duration() - 0.2).abs() < 1e-6);

        controller.set_fade_duration(0.75);
        assert!(
            (controller.fade_duration() - 0.75).abs() < 1e-6,
            "Explicit set_fade_duration must override theme"
        );

        // Negative input is clamped to 0 (instant transition).
        controller.set_fade_duration(-1.0);
        assert!(
            controller.fade_duration().abs() < 1e-6,
            "Negative fade_duration should clamp to 0.0, got {}",
            controller.fade_duration()
        );

        controller.use_theme_fade_duration();
        assert!(
            (controller.fade_duration() - 0.2).abs() < 1e-6,
            "use_theme_fade_duration should restore theme value"
        );
    }

    #[test]
    fn scroll_controller_tick_consumes_resolved_fade_duration() {
        use crate::theme::FrostedTheme;

        // Use the default Frosted theme as a stable baseline. The other two
        // tests already prove that fade_duration() resolves from the ambient
        // theme; this test verifies that tick() actually consumes the resolved
        // value rather than the previously-hardcoded constant.
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));
        let mut controller = ScrollController::new(200.0, 1000.0);

        // Helper: prime the scrollbar fully visible with no idle time.
        let prime = |c: &ScrollController| {
            let mut sb = c.scrollbar.get_untracked();
            sb.opacity = 1.0;
            sb.visible = true;
            sb.time_since_activity = 0.0;
            c.scrollbar.set(sb);
        };

        // Fast fade: 50ms. Wait out the 1.0s hide_delay, then take 50ms more.
        controller.set_fade_duration(0.05);
        prime(&controller);
        for _ in 0..63 {
            // ~1.05s at 60Hz
            controller.tick(1.0 / 60.0);
        }
        let opacity_fast = controller.scrollbar.get_untracked().opacity;
        assert!(
            opacity_fast < 0.1,
            "With fade_duration 0.05s, opacity should be near zero ~50ms past hide_delay, got {}",
            opacity_fast
        );

        // Slow fade: 5.0s. Same elapsed time should leave opacity nearly full.
        controller.set_fade_duration(5.0);
        prime(&controller);
        for _ in 0..63 {
            controller.tick(1.0 / 60.0);
        }
        let opacity_slow = controller.scrollbar.get_untracked().opacity;
        assert!(
            opacity_slow > 0.95,
            "With fade_duration 5.0s, opacity should still be near 1.0 ~50ms past hide_delay, got {}",
            opacity_slow
        );
    }

    #[test]
    fn scroll_controller_tick_holds_opacity_when_theme_disables_auto_hide() {
        use crate::theme::HighContrastTheme;

        ThemeContext::set_current(ThemeContext::new(
            HighContrastTheme::new(),
            HighContrastTheme::new(),
        ));
        let mut controller = ScrollController::new(200.0, 1000.0);

        // Prime the scrollbar to fully visible (as if scrolling just happened).
        let mut sb = controller.scrollbar.get_untracked();
        sb.opacity = 1.0;
        sb.visible = true;
        controller.scrollbar.set(sb);

        // Tick well past the hide_delay (1.0s) plus fade_duration (0.3s).
        // With auto_hide disabled, opacity must remain pinned at 1.0.
        for _ in 0..600 {
            controller.tick(1.0 / 60.0); // 10 seconds total
        }

        let opacity = controller.scrollbar.get_untracked().opacity;
        assert!(
            (opacity - 1.0).abs() < 0.001,
            "Theme says always-show: opacity should stay at 1.0, got {}",
            opacity
        );
    }
}
