//! View-based scroll container widget.
//!
//! Provides a `scroll_view()` function that returns a `lumina::View` with
//! momentum scrolling, spring physics, and auto-hiding scrollbars.
//!
//! # Features
//!
//! - **Momentum scrolling**: Physics-based scroll with friction
//! - **Spring bounce**: Apple-style bounce at edges using `spring_step()`
//! - **Auto-hiding scrollbar**: Fades out when not scrolling
//! - **Keyboard navigation**: Page Up/Down, Home/End support
//! - **Themable**: Works with light and dark themes
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//! use lumina::Signal;
//!
//! // Create scroll state signal
//! let scroll = Signal::new(ScrollState::new());
//!
//! // Build content (any View)
//! let content = vstack([
//!     label("Item 1").build(),
//!     label("Item 2").build(),
//!     // ... more items
//! ]).build();
//!
//! // Wrap in scroll view
//! let scrollable = scroll_view(content)
//!     .scroll(&scroll)
//!     .viewport_height(300.0)
//!     .content_height(1000.0)
//!     .build();
//! ```

use lumina::{EventResult, Key, KeyEvent, Overflow, Position, Signal, Style, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::Theme;
use crate::widgets::list_view::{
    scrollbar_view_interactive, ScrollAxis, ScrollbarConfig, ScrollbarState, ScrollController,
    ScrollState, DEFAULT_SCROLL_SENSITIVITY,
};

// =============================================================================
// Constants
// =============================================================================

const DEFAULT_VIEWPORT_HEIGHT: f32 = 300.0;
const DEFAULT_VIEWPORT_WIDTH: f32 = 300.0;

// =============================================================================
// ScrollView Builder
// =============================================================================

/// Builder for scroll view containers.
///
/// Created via `scroll_view()`. Configure with builder methods, then call `.build()`.
pub struct ScrollViewBuilder {
    content: View,
    scroll: Option<Signal<ScrollState>>,
    scrollbar: Option<Signal<ScrollbarState>>,
    scrollbar_h: Option<Signal<ScrollbarState>>,
    axis: ScrollAxis,
    viewport_width: f32,
    viewport_height: f32,
    content_width: f32,
    content_height: f32,
    scrollbar_config: ScrollbarConfig,
    show_scrollbar: bool,
    is_dark: bool,
}

impl ScrollViewBuilder {
    fn new(content: View) -> Self {
        Self {
            content,
            scroll: None,
            scrollbar: None,
            scrollbar_h: None,
            axis: ScrollAxis::Vertical,
            viewport_width: DEFAULT_VIEWPORT_WIDTH,
            viewport_height: DEFAULT_VIEWPORT_HEIGHT,
            content_width: 0.0,
            content_height: 0.0,
            scrollbar_config: ScrollbarConfig::light(),
            show_scrollbar: true,
            is_dark: false,
        }
    }

    /// Sets the scroll axis (Vertical, Horizontal, or Both).
    ///
    /// Default is Vertical. Use this to enable horizontal scrolling.
    pub fn axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;
        self
    }

    /// Binds scroll state to a Signal.
    ///
    /// The widget will automatically handle scroll events.
    /// You must call `ScrollState::tick()` in your render loop for momentum.
    pub fn scroll(mut self, state: &Signal<ScrollState>) -> Self {
        self.scroll = Some(state.clone());
        self
    }

    /// Binds vertical scrollbar state to a Signal for animated visibility.
    ///
    /// When provided, the scrollbar will animate in/out based on scroll activity.
    /// You must call `ScrollbarState::tick()` in your render loop for animation.
    pub fn scrollbar(mut self, state: &Signal<ScrollbarState>) -> Self {
        self.scrollbar = Some(state.clone());
        self
    }

    /// Binds horizontal scrollbar state to a Signal for animated visibility.
    pub fn scrollbar_h(mut self, state: &Signal<ScrollbarState>) -> Self {
        self.scrollbar_h = Some(state.clone());
        self
    }

    /// Binds to a ScrollController for managed scroll state.
    ///
    /// This is the recommended way to use scroll views. The controller
    /// handles physics, scrollbar animation, and rebuild detection.
    ///
    /// # Example
    ///
    /// ```ignore
    /// // Vertical scrolling
    /// let controller = ScrollController::new(400.0, 1200.0);
    ///
    /// // Horizontal scrolling
    /// let controller = ScrollController::horizontal(600.0, 2000.0);
    ///
    /// // Both axes
    /// let controller = ScrollController::both(600.0, 2000.0, 400.0, 1200.0);
    ///
    /// let view = scroll_view(content)
    ///     .controller(&controller)
    ///     .build();
    /// ```
    pub fn controller(mut self, controller: &ScrollController) -> Self {
        self.scroll = Some(controller.scroll_signal().clone());
        self.scrollbar = Some(controller.scrollbar_signal().clone());
        self.scrollbar_h = Some(controller.scrollbar_h_signal().clone());
        self.axis = controller.axis();
        self.viewport_width = controller.viewport_width();
        self.viewport_height = controller.viewport_height();
        self.content_width = controller.content_width();
        self.content_height = controller.content_height();
        self
    }

    /// Sets the viewport (visible area) height.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = height;
        self
    }

    /// Sets the viewport (visible area) width.
    pub fn viewport_width(mut self, width: f32) -> Self {
        self.viewport_width = width;
        self
    }

    /// Sets the total content height.
    ///
    /// This is required for vertical scrollbar calculations.
    pub fn content_height(mut self, height: f32) -> Self {
        self.content_height = height;
        self
    }

    /// Sets the total content width.
    ///
    /// This is required for horizontal scrollbar calculations.
    pub fn content_width(mut self, width: f32) -> Self {
        self.content_width = width;
        self
    }

    /// Sets whether to show the scrollbar (default: true).
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.show_scrollbar = show;
        self
    }

    /// Sets the theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.scrollbar_config = ScrollbarConfig::from_theme(theme);
        let bg = theme.colors().background;
        self.is_dark = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b < 0.5;
        self
    }

    /// Uses dark theme.
    pub fn dark(mut self) -> Self {
        self.scrollbar_config = ScrollbarConfig::dark();
        self.is_dark = true;
        self
    }

    /// Uses light theme.
    pub fn light(mut self) -> Self {
        self.scrollbar_config = ScrollbarConfig::light();
        self.is_dark = false;
        self
    }

    /// Builds the scroll view.
    ///
    /// # Scroll Offset Application
    ///
    /// The scroll offset is NOT baked into the View's style. Instead, use
    /// `apply_scroll_offset_2d()` or the axis-specific functions to apply scroll
    /// positions at render time. This allows efficient scrolling without rebuilding
    /// the entire ViewTree.
    pub fn build(self) -> View {
        let scroll_state = self.scroll.as_ref().map(|s| s.get());
        let scroll_offset = scroll_state.as_ref().map(|s| s.offset).unwrap_or(0.0);
        let scroll_offset_x = scroll_state.as_ref().map(|s| s.offset_x).unwrap_or(0.0);
        let viewport_height = self.viewport_height;
        let viewport_width = self.viewport_width;
        let content_height = self.content_height;
        let content_width = self.content_width;
        let axis = self.axis;

        // Inner container that holds the content
        // Note: Scroll offset is applied via ViewTree::set_scroll_offset_by_key(),
        // NOT via Style::top()/left(), to enable efficient render-time updates.
        let inner = View::new()
            .key("scroll-content")
            .style(
                Style::new()
                    .position(Position::Relative)
                    .width_percent(100.0)
                    .min_width(0.0), // Allow shrinking below content width
            )
            .child(self.content);

        // Clipping container - size based on axis
        let outer_style = match axis {
            ScrollAxis::Vertical => Style::new()
                .height(viewport_height)
                .width_percent(100.0)
                .min_width(0.0)
                .overflow(Overflow::Hidden)
                .position(Position::Relative),
            ScrollAxis::Horizontal => Style::new()
                .width(viewport_width)
                .height_percent(100.0)
                .min_height(0.0)
                .overflow(Overflow::Hidden)
                .position(Position::Relative),
            ScrollAxis::Both => Style::new()
                .width(viewport_width)
                .height(viewport_height)
                .overflow(Overflow::Hidden)
                .position(Position::Relative),
        };

        let mut outer = View::new()
            .key("scroll-viewport")
            .style(outer_style)
            .child(inner);

        // Add scroll handler based on axis
        if let Some(scroll_signal) = self.scroll.clone() {
            outer = outer.on_scroll(move |event| {
                let mut state = scroll_signal.get();
                match axis {
                    ScrollAxis::Vertical => {
                        // Negate delta_y: positive scroll delta = scroll up = decrease offset
                        state.apply_delta(-event.delta_y, DEFAULT_SCROLL_SENSITIVITY);
                    }
                    ScrollAxis::Horizontal => {
                        // Negate delta_x for horizontal scrolling
                        // Also use delta_y for horizontal (common for mouse wheel)
                        let delta = if event.delta_x.abs() > event.delta_y.abs() {
                            event.delta_x
                        } else {
                            event.delta_y
                        };
                        state.apply_delta_x(-delta, DEFAULT_SCROLL_SENSITIVITY);
                    }
                    ScrollAxis::Both => {
                        state.apply_delta_xy(
                            -event.delta_x,
                            -event.delta_y,
                            DEFAULT_SCROLL_SENSITIVITY,
                        );
                    }
                }
                scroll_signal.set(state);
                EventResult::Consume
            });
        }

        // Add keyboard handler
        let scroll_for_keys = self.scroll.clone();

        outer = outer.on_key_down(move |event| {
            let (key, _modifiers) = match event {
                KeyEvent::Down { key, modifiers } => (key, modifiers),
                _ => return EventResult::Propagate,
            };

            let Some(ref scroll_sig) = scroll_for_keys else {
                return EventResult::Propagate;
            };

            let mut scroll = scroll_sig.get();
            let line_scroll = 40.0;
            let page_scroll_v = viewport_height * 0.9;
            let page_scroll_h = viewport_width * 0.9;
            let max_scroll_v = (content_height - viewport_height).max(0.0);
            let max_scroll_h = (content_width - viewport_width).max(0.0);

            let old_offset = scroll.offset;
            let old_offset_x = scroll.offset_x;

            match (axis, key) {
                // Vertical keys (for Vertical and Both)
                (ScrollAxis::Vertical | ScrollAxis::Both, Key::Up) => scroll.offset -= line_scroll,
                (ScrollAxis::Vertical | ScrollAxis::Both, Key::Down) => {
                    scroll.offset += line_scroll
                }
                (ScrollAxis::Vertical | ScrollAxis::Both, Key::PageUp) => {
                    scroll.offset -= page_scroll_v
                }
                (ScrollAxis::Vertical | ScrollAxis::Both, Key::PageDown) => {
                    scroll.offset += page_scroll_v
                }
                (ScrollAxis::Vertical, Key::Home) => scroll.offset = 0.0,
                (ScrollAxis::Vertical, Key::End) => scroll.offset = max_scroll_v,

                // Horizontal keys (for Horizontal and Both)
                (ScrollAxis::Horizontal | ScrollAxis::Both, Key::Left) => {
                    scroll.offset_x -= line_scroll
                }
                (ScrollAxis::Horizontal | ScrollAxis::Both, Key::Right) => {
                    scroll.offset_x += line_scroll
                }
                (ScrollAxis::Horizontal, Key::Home) => scroll.offset_x = 0.0,
                (ScrollAxis::Horizontal, Key::End) => scroll.offset_x = max_scroll_h,
                (ScrollAxis::Horizontal, Key::PageUp) => scroll.offset_x -= page_scroll_h,
                (ScrollAxis::Horizontal, Key::PageDown) => scroll.offset_x += page_scroll_h,

                // Home/End for Both - go to corners
                (ScrollAxis::Both, Key::Home) => {
                    scroll.offset = 0.0;
                    scroll.offset_x = 0.0;
                }
                (ScrollAxis::Both, Key::End) => {
                    scroll.offset = max_scroll_v;
                    scroll.offset_x = max_scroll_h;
                }

                _ => return EventResult::Propagate,
            }

            scroll.offset = scroll.offset.clamp(0.0, max_scroll_v);
            scroll.offset_x = scroll.offset_x.clamp(0.0, max_scroll_h);

            let changed = (scroll.offset - old_offset).abs() > 0.1
                || (scroll.offset_x - old_offset_x).abs() > 0.1;
            if changed {
                scroll.velocity = 0.0; // Stop momentum on keyboard nav
                scroll.velocity_x = 0.0;
                scroll_sig.set(scroll);
                return EventResult::Consume;
            }

            EventResult::Propagate
        });

        #[cfg(feature = "a11y")]
        {
            outer = outer.role(Role::Group).label("Scrollable region");
        }

        // Add scrollbar(s) if enabled
        if self.show_scrollbar {
            let mut children: Vec<View> = Vec::new();

            // Vertical scrollbar (for Vertical and Both)
            if matches!(axis, ScrollAxis::Vertical | ScrollAxis::Both) {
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

                if let Some(scrollbar) = scrollbar_view_interactive(
                    scroll_offset,
                    content_height,
                    viewport_height,
                    scrollbar_opacity,
                    scrollbar_hovered,
                    &self.scrollbar_config,
                    self.scroll.clone(),
                    self.scrollbar.clone(),
                ) {
                    children.push(scrollbar);
                }
            }

            // Horizontal scrollbar (for Horizontal and Both)
            if matches!(axis, ScrollAxis::Horizontal | ScrollAxis::Both) {
                let scrollbar_h_opacity = self
                    .scrollbar_h
                    .as_ref()
                    .map(|s| s.get().opacity)
                    .unwrap_or(1.0);
                let scrollbar_h_hovered = self
                    .scrollbar_h
                    .as_ref()
                    .map(|s| s.get().hovered)
                    .unwrap_or(false);

                if let Some(scrollbar_h) = scrollbar_view_horizontal(
                    scroll_offset_x,
                    content_width,
                    viewport_width,
                    scrollbar_h_opacity,
                    scrollbar_h_hovered,
                    &self.scrollbar_config,
                    self.scroll.clone(),
                    self.scrollbar_h.clone(),
                ) {
                    children.push(scrollbar_h);
                }
            }

            if !children.is_empty() {
                children.push(outer);

                // Container size based on axis
                let container_style = match axis {
                    ScrollAxis::Vertical => Style::new()
                        .width_percent(100.0)
                        .height(viewport_height)
                        .position(Position::Relative),
                    ScrollAxis::Horizontal => Style::new()
                        .width(viewport_width)
                        .height_percent(100.0)
                        .position(Position::Relative),
                    ScrollAxis::Both => Style::new()
                        .width(viewport_width)
                        .height(viewport_height)
                        .position(Position::Relative),
                };

                outer = View::new()
                    .key("scroll-with-scrollbar")
                    .style(container_style)
                    .children(children);
            }
        }

        outer
    }
}

/// Creates a horizontal scrollbar view with interactive drag support.
fn scrollbar_view_horizontal(
    scroll_offset: f32,
    content_width: f32,
    viewport_width: f32,
    opacity: f32,
    hovered: bool,
    config: &ScrollbarConfig,
    scroll_signal: Option<Signal<ScrollState>>,
    scrollbar_signal: Option<Signal<ScrollbarState>>,
) -> Option<View> {
    // Don't show if content fits
    let max_scroll = content_width - viewport_width;
    if max_scroll <= 0.0 {
        return None;
    }

    // Don't render if fully transparent
    if opacity < 0.001 {
        return None;
    }

    // Calculate thumb size and position
    let visible_ratio = (viewport_width / content_width).min(1.0);
    let track_width = viewport_width - config.padding * 2.0;
    let thumb_width = (track_width * visible_ratio).max(config.min_thumb_height); // reuse min_thumb_height for width

    // Calculate thumb position
    let scroll_ratio = (scroll_offset / max_scroll).clamp(0.0, 1.0);
    let thumb_travel = track_width - thumb_width;
    let thumb_left = scroll_ratio * thumb_travel;

    // Apply opacity to colors
    let track_color = config.track_color.with_alpha(config.track_color.a * opacity);
    let thumb_color = if hovered {
        config
            .thumb_hover_color
            .with_alpha(config.thumb_hover_color.a * opacity)
    } else {
        config
            .thumb_color
            .with_alpha(config.thumb_color.a * opacity)
    };

    // Track visual
    let track_visual = View::new()
        .key("scrollbar-h-track")
        .style(
            Style::new()
                .position(Position::Absolute)
                .bottom(config.padding)
                .left(config.padding)
                .height(config.width)
                .width(track_width)
                .background(track_color)
                .corner_radius(config.radius)
                .pointer_events_none(),
        );

    // Thumb visual
    let thumb_visual = View::new()
        .key("scrollbar-h-thumb")
        .style(
            Style::new()
                .position(Position::Absolute)
                .left(config.padding + thumb_left)
                .bottom(config.padding)
                .width(thumb_width)
                .height(config.width)
                .background(thumb_color)
                .corner_radius(config.radius)
                .pointer_events_none(),
        );

    // Container with event handlers
    let mut container = View::new()
        .key("scrollbar-h-container")
        .style(
            Style::new()
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .height(config.width + config.padding * 2.0),
        )
        .children([track_visual, thumb_visual]);

    // Add event handlers
    if let Some(scroll_sig) = scroll_signal.clone() {
        let scrollbar_sig = scrollbar_signal.clone();
        let c_width = content_width;
        let v_width = viewport_width;
        let padding = config.padding;

        container = container.on_pointer_down(move |event| {
            if let Some(ref sb_sig) = scrollbar_sig {
                let mut sb = sb_sig.get();
                sb.dragging = true;
                sb.drag_start_offset = scroll_sig.get().offset_x;
                sb.drag_start_x = event.local_x;
                sb_sig.set(sb);
            }

            // Calculate click position on track
            let track_width = v_width - padding * 2.0;
            let click_x = event.local_x - padding;
            let click_ratio = (click_x / track_width).clamp(0.0, 1.0);
            let max_scroll = c_width - v_width;
            let target_offset = click_ratio * max_scroll;

            let mut scroll = scroll_sig.get();
            scroll.offset_x = target_offset;
            scroll.velocity_x = 0.0;
            scroll_sig.set(scroll);

            EventResult::Consume
        });
    }

    if let Some(scroll_sig) = scroll_signal.clone() {
        let scrollbar_sig = scrollbar_signal.clone();
        let c_width = content_width;
        let v_width = viewport_width;
        let padding = config.padding;
        let min_thumb = config.min_thumb_height;

        container = container.on_pointer_move(move |event| {
            let Some(ref sb_sig) = scrollbar_sig else {
                return EventResult::Propagate;
            };

            let sb = sb_sig.get();
            if !sb.dragging {
                return EventResult::Propagate;
            }

            let track_width = v_width - padding * 2.0;
            let visible_ratio = (v_width / c_width).min(1.0);
            let thumb_width = (track_width * visible_ratio).max(min_thumb);
            let thumb_travel = track_width - thumb_width;
            let max_scroll = c_width - v_width;

            let drag_delta = event.local_x - sb.drag_start_x;
            let scroll_delta = if thumb_travel > 0.0 {
                drag_delta * (max_scroll / thumb_travel)
            } else {
                0.0
            };

            let new_offset = (sb.drag_start_offset + scroll_delta).clamp(0.0, max_scroll);

            let mut scroll = scroll_sig.get();
            scroll.offset_x = new_offset;
            scroll.velocity_x = 0.0;
            scroll_sig.set(scroll);

            EventResult::Consume
        });
    }

    if let Some(scrollbar_sig) = scrollbar_signal.clone() {
        container = container.on_pointer_up(move |_| {
            let mut sb = scrollbar_sig.get();
            sb.dragging = false;
            scrollbar_sig.set(sb);
            EventResult::Consume
        });
    }

    if let Some(scrollbar_sig) = scrollbar_signal.clone() {
        container = container.on_mouse_enter(move |_| {
            let mut sb = scrollbar_sig.get();
            sb.hovered = true;
            scrollbar_sig.set(sb);
            EventResult::Propagate
        });
    }

    if let Some(scrollbar_sig) = scrollbar_signal.clone() {
        container = container.on_mouse_leave(move |_| {
            let mut sb = scrollbar_sig.get();
            sb.hovered = false;
            scrollbar_sig.set(sb);
            EventResult::Propagate
        });
    }

    Some(container)
}

// =============================================================================
// Public API
// =============================================================================

/// Applies vertical scroll offset to a scroll_view's content.
///
/// This updates the content position using the ViewTree's scroll offset system,
/// enabling smooth interpolated scrolling without rebuilding the UI.
///
/// Note: The scrollbar thumb is positioned via Style, updated on rebuild.
///
/// # Arguments
///
/// * `tree` - The ViewTree containing the scroll_view
/// * `offset` - Current vertical scroll offset in pixels
/// * `_content_height` - Unused, kept for API compatibility
/// * `_viewport_height` - Unused, kept for API compatibility
pub fn apply_scroll_offset(
    tree: &mut lumina::ViewTree,
    offset: f32,
    _content_height: f32,
    _viewport_height: f32,
) {
    tree.set_scroll_offset_by_key("scroll-content", 0.0, -offset);
}

/// Same as `apply_scroll_offset` but only updates the "current" value for interpolation.
///
/// Use this during physics ticks, after calling `tree.tick_scroll_offsets()` once at frame start.
pub fn apply_scroll_offset_current(
    tree: &mut lumina::ViewTree,
    offset: f32,
    _content_height: f32,
    _viewport_height: f32,
) {
    tree.set_scroll_offset_current_by_key("scroll-content", 0.0, -offset);
}

/// Applies both horizontal and vertical scroll offsets to a scroll_view's content.
///
/// Use this for scroll views with `ScrollAxis::Horizontal` or `ScrollAxis::Both`.
pub fn apply_scroll_offset_2d(tree: &mut lumina::ViewTree, offset_x: f32, offset_y: f32) {
    tree.set_scroll_offset_by_key("scroll-content", -offset_x, -offset_y);
}

/// Same as `apply_scroll_offset_2d` but only updates the "current" value for interpolation.
pub fn apply_scroll_offset_2d_current(tree: &mut lumina::ViewTree, offset_x: f32, offset_y: f32) {
    tree.set_scroll_offset_current_by_key("scroll-content", -offset_x, -offset_y);
}

/// Creates a scrollable container for any content.
///
/// # Arguments
///
/// * `content` - The View to make scrollable
///
/// # Example
///
/// ```ignore
/// use lumina_ui::prelude::*;
/// use lumina::Signal;
///
/// let scroll = Signal::new(ScrollState::new());
///
/// let content = vstack([
///     label("Line 1").build(),
///     label("Line 2").build(),
///     label("Line 3").build(),
/// ]).build();
///
/// let scrollable = scroll_view(content)
///     .scroll(&scroll)
///     .viewport_height(200.0)
///     .content_height(600.0)
///     .build();
/// ```
pub fn scroll_view(content: View) -> ScrollViewBuilder {
    ScrollViewBuilder::new(content)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_view_builds() {
        let content = View::new().text("Hello");
        let view = scroll_view(content)
            .viewport_height(200.0)
            .content_height(500.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn scroll_view_with_signal() {
        let scroll = Signal::new(ScrollState::new());
        let content = View::new().text("Content");
        let view = scroll_view(content)
            .scroll(&scroll)
            .viewport_height(300.0)
            .content_height(1000.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn scroll_view_dark_theme() {
        let content = View::new().text("Dark content");
        let view = scroll_view(content).dark().build();
        let _ = view.id();
    }

    #[test]
    fn scroll_view_no_scrollbar() {
        let content = View::new().text("No scrollbar");
        let view = scroll_view(content).show_scrollbar(false).build();
        let _ = view.id();
    }
}
