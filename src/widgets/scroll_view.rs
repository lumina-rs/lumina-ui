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

use lumina::{
    AlignItems, Color, Event, EventResult, FilterResult, Key, KeyEvent, Overflow, Position, Signal,
    Style, View,
};

use lumina::Role;

use crate::theme::{ScrollOverscroll, Theme};
use crate::widgets::list::{
    ScrollAxis, ScrollController, ScrollState, ScrollbarConfig, ScrollbarState, scrollbar_view,
};

// =============================================================================
// Constants
// =============================================================================

const DEFAULT_VIEWPORT_HEIGHT: f32 = 300.0;
const DEFAULT_VIEWPORT_WIDTH: f32 = 300.0;
/// Default glow color for Android-style overscroll.
const DEFAULT_GLOW_COLOR: Color = Color::rgba(153, 153, 153, 179);
/// Height of the glow gradient overlay as a fraction of the viewport.
const GLOW_HEIGHT_FRACTION: f32 = 0.2;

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
    overscroll_mode: ScrollOverscroll,
    glow_color: Color,
    key_prefix: Option<String>,
    /// When true, the builder and on_scroll handler will NOT call set_bounds()
    /// on the scroll state. The caller is responsible for setting bounds
    /// externally (e.g., in an after_layout callback).
    external_bounds: bool,
    /// Optional event filter applied to the scroll viewport.
    event_filter: Option<Box<dyn for<'a> Fn(&Event<'a>) -> FilterResult>>,
    /// When true, the viewport uses flex_grow/flex_shrink to fill available
    /// parent space instead of a fixed pixel height. The scroll view must be
    /// inside a flex container for this to take effect.
    fill: bool,
    /// When true, the compositor renders scroll content to an offscreen texture
    /// and caches it across frames. Defaults to `true` — widget-library scroll
    /// views wrap small, clipped regions where RTT caching preserves correct
    /// paint ordering across the scroll boundary. Callers wrapping large
    /// dynamic surfaces can opt out with `.cache_content(false)`.
    cache_content: bool,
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
            overscroll_mode: ScrollOverscroll::default(),
            glow_color: DEFAULT_GLOW_COLOR,
            key_prefix: None,
            external_bounds: false,
            event_filter: None,
            fill: false,
            cache_content: true,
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
        self.key_prefix = controller.get_key_prefix().map(String::from);
        self.viewport_width = controller.viewport_width();
        self.viewport_height = controller.viewport_height();
        self.content_width = controller.content_width();
        self.content_height = controller.content_height();
        self
    }

    /// Sets a key prefix for this scroll view's internal keys.
    ///
    /// When multiple scroll views coexist in the same tree, each needs
    /// unique keys for `content_size_by_key` and `set_scroll_offset_by_key`
    /// to address the correct instance. The prefix is prepended to the
    /// default keys: `"scroll-content"` → `"{prefix}-scroll-content"`, etc.
    pub fn key_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.key_prefix = Some(prefix.into());
        self
    }

    /// Marks bounds as externally managed.
    ///
    /// When set, the scroll view will not call `set_bounds()` on the scroll
    /// state during build or in the on_scroll handler. The caller must set
    /// bounds via an `after_layout` callback using `content_size_by_key` on
    /// the viewport key.
    pub fn external_bounds(mut self) -> Self {
        self.external_bounds = true;
        self
    }

    /// Sets an event filter on the scroll viewport.
    ///
    /// The filter runs before any built-in handler (scroll, keyboard).
    /// Return [`FilterResult::Consume`] to prevent the built-in handler
    /// from processing the event.
    pub fn event_filter<F: for<'a> Fn(&Event<'a>) -> FilterResult + 'static>(
        mut self,
        filter: F,
    ) -> Self {
        self.event_filter = Some(Box::new(filter));
        self
    }

    /// Makes the scroll view fill available space in its parent flex container
    /// instead of using a fixed viewport height. The parent must constrain
    /// height (via fixed size, flex layout, or `min_height`) or the scroll
    /// view will collapse.
    ///
    /// Implies `external_bounds` — the caller must set scroll bounds after
    /// layout since viewport and content sizes are unknown at build time.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self.external_bounds = true;
        self
    }

    /// Toggles offscreen-texture caching of the scroll viewport.
    ///
    /// When enabled (the default), the compositor renders this scroll view's
    /// content to an offscreen texture and blits it each frame. This isolates
    /// the scroll subtree's paint order from surrounding UI and keeps clipped
    /// regions clean across the scroll boundary.
    ///
    /// Pass `false` to render directly into the main scene — appropriate for
    /// scroll views wrapping large dynamic surfaces (e.g. a whole app shell)
    /// where the per-frame offscreen pass is pure overhead.
    pub fn cache_content(mut self, enabled: bool) -> Self {
        self.cache_content = enabled;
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
        self.is_dark = bg.luminance() < 0.5;
        self.overscroll_mode = theme.scroll_overscroll();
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
        let scroll_offset_x = scroll_state.as_ref().map(|s| s.offset_x()).unwrap_or(0.0);

        // Read glow intensities for overlay rendering
        let (glow_top, glow_bottom) = scroll_state
            .as_ref()
            .map(|s| s.glow_vertical())
            .unwrap_or((0.0, 0.0));
        let (glow_left, glow_right) = scroll_state
            .as_ref()
            .map(|s| s.glow_horizontal())
            .unwrap_or((0.0, 0.0));
        let viewport_height = self.viewport_height;
        let viewport_width = self.viewport_width;
        let content_height = self.content_height;
        let content_width = self.content_width;
        let axis = self.axis;

        // Build key names (optionally prefixed for multi-instance support)
        let content_key: std::borrow::Cow<'static, str> = match &self.key_prefix {
            Some(prefix) => format!("{prefix}-scroll-content").into(),
            None => "scroll-content".into(),
        };
        let viewport_key: std::borrow::Cow<'static, str> = match &self.key_prefix {
            Some(prefix) => format!("{prefix}-scroll-viewport").into(),
            None => "scroll-viewport".into(),
        };
        let wrapper_key: std::borrow::Cow<'static, str> = match &self.key_prefix {
            Some(prefix) => format!("{prefix}-scroll-with-scrollbar").into(),
            None => "scroll-with-scrollbar".into(),
        };

        // Inner container that holds the content
        // Note: Scroll offset is applied via ViewTree::set_scroll_offset_by_key(),
        // NOT via Style::top()/left(), to enable efficient render-time updates.
        let inner = View::new()
            .key(content_key.clone())
            .style(
                Style::new()
                    .position(Position::Relative)
                    .width_percent(100.0)
                    .min_width(0.0) // Allow shrinking below content width
                    .flex_shrink(0.0), // Content must overflow, not shrink to viewport
            )
            .child(self.content);

        // Clipping container - size based on axis.
        //
        // Uses Overflow::Scroll so Taffy tracks content_size (enabling
        // auto-measured scroll bounds via content_size_by_key) and the
        // compositor clips children + applies the scroll offset. RTT caching
        // of the viewport is opt-in via `.cache_content(true)`.
        let fill = self.fill;
        let cache_content = self.cache_content;
        let outer_style = match axis {
            ScrollAxis::Vertical => {
                let mut s = Style::new()
                    .width_percent(100.0)
                    .min_width(0.0)
                    .overflow(Overflow::Scroll)
                    .cache_scroll_content(cache_content)
                    .position(Position::Relative)
                    .align(AlignItems::Start);
                if fill {
                    s = s.flex_grow(1.0).flex_shrink(1.0).min_height(0.0);
                } else {
                    s = s.height(viewport_height);
                }
                s
            }
            ScrollAxis::Horizontal => {
                let mut s = Style::new()
                    .height_percent(100.0)
                    .min_height(0.0)
                    .overflow(Overflow::Scroll)
                    .cache_scroll_content(cache_content)
                    .position(Position::Relative)
                    .align(AlignItems::Start);
                if fill {
                    s = s.flex_grow(1.0).flex_shrink(1.0).min_width(0.0);
                } else {
                    s = s.width(viewport_width);
                }
                s
            }
            ScrollAxis::Both => {
                let mut s = Style::new()
                    .overflow(Overflow::Scroll)
                    .cache_scroll_content(cache_content)
                    .position(Position::Relative)
                    .align(AlignItems::Start);
                if fill {
                    s = s
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .min_width(0.0)
                        .min_height(0.0);
                } else {
                    s = s.width(viewport_width).height(viewport_height);
                }
                s
            }
        };

        // Register for programmatic reveal (keyboard avoidance, focus
        // reveal): the runner routes scroll adjustments through the same
        // signal user gestures drive.
        if let Some(scroll_signal) = &self.scroll {
            crate::register_scroll_container(viewport_key.to_string(), scroll_signal);
        }

        let mut outer = View::new()
            .key(viewport_key)
            .style(outer_style)
            .child(inner);

        // Add scroll handler based on axis
        let external_bounds = self.external_bounds;
        if let Some(scroll_signal) = self.scroll.clone() {
            // Set initial bounds on scroll state for rubber-band physics
            // (skipped when caller manages bounds externally via after_layout)
            if !external_bounds {
                let mut state = scroll_signal.get();
                state.set_bounds(
                    content_width,
                    viewport_width,
                    content_height,
                    viewport_height,
                );
                scroll_signal.set(state);
            }

            outer = outer.on_scroll(move |event| {
                let mut state = scroll_signal.get();
                // Ensure bounds are set before applying delta (Signal cloning may lose them)
                // (skipped when caller manages bounds externally via after_layout)
                if !external_bounds {
                    state.set_bounds(
                        content_width,
                        viewport_width,
                        content_height,
                        viewport_height,
                    );
                }
                // Pinned at the bound this event pushes toward, there is
                // nothing to scroll and claiming the gesture would strand it.
                // Propagating hands it back to whatever is waiting on this
                // content edge — a sheet's dismiss pan takes over there, the
                // way iOS and Android do. Checked before applying, since
                // applying is what would hide the answer.
                let has_room = match axis {
                    ScrollAxis::Vertical => state.can_consume_vertical(event),
                    ScrollAxis::Horizontal => state.can_consume_horizontal(event),
                    ScrollAxis::Both => state.can_consume(event),
                };
                if !has_room {
                    // Still commit the bounds refresh above, or the next event
                    // re-derives them from a stale clone.
                    scroll_signal.set(state);
                    return EventResult::Propagate;
                }
                // The Scroller reads delta direction, `precise`, `phase`, and the
                // OS-momentum flag straight off the event. Each axis variant maps
                // the event the way that axis expects (the horizontal variant also
                // folds a plain mouse wheel's `delta_y` into horizontal motion).
                match axis {
                    ScrollAxis::Vertical => state.apply_event_vertical(event),
                    ScrollAxis::Horizontal => state.apply_event_horizontal(event),
                    ScrollAxis::Both => state.apply_event(event),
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

            let scroll = scroll_sig.get();
            let line_scroll = 40.0;
            let page_scroll_v = viewport_height * 0.9;
            let page_scroll_h = viewport_width * 0.9;
            let max_scroll_v = (content_height - viewport_height).max(0.0);
            let max_scroll_h = (content_width - viewport_width).max(0.0);

            let old_offset = scroll.offset();
            let old_offset_x = scroll.offset_x();

            // Calculate new offset values
            let mut new_offset = old_offset;
            let mut new_offset_x = old_offset_x;

            match (axis, key) {
                // Vertical keys (for Vertical and Both)
                (ScrollAxis::Vertical | ScrollAxis::Both, Key::Up) => new_offset -= line_scroll,
                (ScrollAxis::Vertical | ScrollAxis::Both, Key::Down) => new_offset += line_scroll,
                (ScrollAxis::Vertical | ScrollAxis::Both, Key::PageUp) => {
                    new_offset -= page_scroll_v
                }
                (ScrollAxis::Vertical | ScrollAxis::Both, Key::PageDown) => {
                    new_offset += page_scroll_v
                }
                (ScrollAxis::Vertical, Key::Home) => new_offset = 0.0,
                (ScrollAxis::Vertical, Key::End) => new_offset = max_scroll_v,

                // Horizontal keys (for Horizontal and Both)
                (ScrollAxis::Horizontal | ScrollAxis::Both, Key::Left) => {
                    new_offset_x -= line_scroll
                }
                (ScrollAxis::Horizontal | ScrollAxis::Both, Key::Right) => {
                    new_offset_x += line_scroll
                }
                (ScrollAxis::Horizontal, Key::Home) => new_offset_x = 0.0,
                (ScrollAxis::Horizontal, Key::End) => new_offset_x = max_scroll_h,
                (ScrollAxis::Horizontal, Key::PageUp) => new_offset_x -= page_scroll_h,
                (ScrollAxis::Horizontal, Key::PageDown) => new_offset_x += page_scroll_h,

                // Home/End for Both - go to corners
                (ScrollAxis::Both, Key::Home) => {
                    new_offset = 0.0;
                    new_offset_x = 0.0;
                }
                (ScrollAxis::Both, Key::End) => {
                    new_offset = max_scroll_v;
                    new_offset_x = max_scroll_h;
                }

                _ => return EventResult::Propagate,
            }

            // Clamp to valid range
            new_offset = new_offset.clamp(0.0, max_scroll_v);
            new_offset_x = new_offset_x.clamp(0.0, max_scroll_h);

            let changed =
                (new_offset - old_offset).abs() > 0.1 || (new_offset_x - old_offset_x).abs() > 0.1;
            if changed {
                let mut scroll = scroll_sig.get();
                scroll.set_offset(new_offset);
                scroll.set_offset_x(new_offset_x);
                scroll_sig.set(scroll);
                return EventResult::Consume;
            }

            EventResult::Propagate
        });

        {
            outer = outer.role(Role::Group).label("Scrollable region");
        }

        // Apply event filter if provided
        if let Some(filter) = self.event_filter {
            outer = outer.event_filter(move |event| filter(event));
        }

        // Add glow overlays for Glow overscroll mode
        if self.overscroll_mode == ScrollOverscroll::Glow {
            let glow_color = self.glow_color;

            // Vertical glow (top/bottom)
            if matches!(axis, ScrollAxis::Vertical | ScrollAxis::Both) {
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

            // Horizontal glow (left/right)
            if matches!(axis, ScrollAxis::Horizontal | ScrollAxis::Both) {
                let glow_w = viewport_width * GLOW_HEIGHT_FRACTION;

                if glow_left > 0.0 {
                    outer = outer.child(
                        View::new().key("glow-left").style(
                            Style::new()
                                .position(Position::Absolute)
                                .top(0.0)
                                .left(0.0)
                                .bottom(0.0)
                                .width(glow_w)
                                .gradient(
                                    glow_color.with_alpha(glow_color.a * glow_left),
                                    Color::TRANSPARENT,
                                )
                                .pointer_events(false),
                        ),
                    );
                }
                if glow_right > 0.0 {
                    outer = outer.child(
                        View::new().key("glow-right").style(
                            Style::new()
                                .position(Position::Absolute)
                                .top(0.0)
                                .right(0.0)
                                .bottom(0.0)
                                .width(glow_w)
                                .gradient(
                                    Color::TRANSPARENT,
                                    glow_color.with_alpha(glow_color.a * glow_right),
                                )
                                .pointer_events(false),
                        ),
                    );
                }
            }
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
                    ScrollAxis::Vertical => {
                        let mut s = Style::new()
                            .width_percent(100.0)
                            .position(Position::Relative);
                        if fill {
                            s = s.flex_grow(1.0).flex_shrink(1.0).min_height(0.0);
                        } else {
                            s = s.height(viewport_height);
                        }
                        s
                    }
                    ScrollAxis::Horizontal => {
                        let mut s = Style::new()
                            .height_percent(100.0)
                            .position(Position::Relative);
                        if fill {
                            s = s.flex_grow(1.0).flex_shrink(1.0).min_width(0.0);
                        } else {
                            s = s.width(viewport_width);
                        }
                        s
                    }
                    ScrollAxis::Both => {
                        let mut s = Style::new().position(Position::Relative);
                        if fill {
                            s = s
                                .flex_grow(1.0)
                                .flex_shrink(1.0)
                                .min_width(0.0)
                                .min_height(0.0);
                        } else {
                            s = s.width(viewport_width).height(viewport_height);
                        }
                        s
                    }
                };

                outer = View::new()
                    .key(wrapper_key)
                    .style(container_style)
                    .children(children);
            }
        }

        outer
    }
}

/// Creates a horizontal scrollbar view with interactive drag support.
///
/// Uses the same unified controller pattern as the vertical scrollbar:
/// - Click on thumb: start drag with pointer capture
/// - Click on track: jump to position
/// - Drag: update scroll position based on drag delta
// Horizontal counterpart to `list::scrollbar_view`; same parameter shape.
#[allow(clippy::too_many_arguments)]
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
    let thumb_width = (track_width * visible_ratio).max(config.min_thumb_height);

    // Calculate thumb position
    let scroll_ratio = (scroll_offset / max_scroll).clamp(0.0, 1.0);
    let thumb_travel = track_width - thumb_width;
    let thumb_left = scroll_ratio * thumb_travel;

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

    // === Visual-only children (pointer_events disabled) ===

    // Track visual
    let track_visual = View::new().key("scrollbar-h-track").style(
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
    let thumb_visual = View::new().key("scrollbar-h-thumb").style(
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

    // === Unified Controller ===
    // Like the vertical scrollbar, a single parent handles ALL events.

    let cursor = if is_dragging {
        lumina::CursorStyle::Grabbing
    } else if hovered {
        lumina::CursorStyle::Grab
    } else {
        lumina::CursorStyle::Pointer
    };

    let mut container = View::new()
        .key("scrollbar-h")
        .style(
            Style::new()
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .height(config.width + config.padding * 2.0)
                .z_index(10.0)
                .cursor(cursor),
        )
        .children([track_visual, thumb_visual]);

    // Add unified event handlers if signals are provided
    if let (Some(scroll_sig), Some(scrollbar_sig)) = (scroll_signal, scrollbar_signal) {
        let padding = config.padding;

        // === on_pointer_down: Decide thumb drag vs track click ===
        let scroll_for_down = scroll_sig.clone();
        let scrollbar_for_down = scrollbar_sig.clone();
        container = container.on_pointer_down(move |event| {
            // local_x is relative to the scrollbar container
            // Track starts at `padding`, so subtract to get X relative to track left
            let click_x = event.local_x - padding;

            // Calculate current thumb position from scroll state
            let current_offset = scroll_for_down.get().offset_x();
            let current_ratio = (current_offset / max_scroll).clamp(0.0, 1.0);
            let current_thumb_x = current_ratio * thumb_travel;

            // Check if click is on the thumb
            let thumb_left_edge = current_thumb_x;
            let thumb_right_edge = current_thumb_x + thumb_width;
            let on_thumb = click_x >= thumb_left_edge && click_x <= thumb_right_edge;

            if on_thumb {
                // Start dragging the thumb
                let mut scrollbar_state = scrollbar_for_down.get();
                scrollbar_state.dragging = true;
                scrollbar_state.drag_start_x = event.local_x;
                scrollbar_state.drag_start_offset = current_offset;
                scrollbar_for_down.set(scrollbar_state);
                EventResult::ConsumeAndCapture
            } else {
                // Click on track - jump to position (center thumb on click point)
                let desired_thumb_left = click_x - thumb_width / 2.0;
                let clamped_thumb_left = desired_thumb_left.clamp(0.0, thumb_travel);

                let new_ratio = if thumb_travel > 0.0 {
                    clamped_thumb_left / thumb_travel
                } else {
                    0.0
                };
                let target_offset = (new_ratio * max_scroll).clamp(0.0, max_scroll);

                let mut scroll_state = scroll_for_down.get();
                scroll_state.set_offset_x(target_offset);
                scroll_for_down.set(scroll_state);

                EventResult::Consume
            }
        });

        // === on_pointer_move: Handle drag and hover ===
        let scroll_for_move = scroll_sig.clone();
        let scrollbar_for_move = scrollbar_sig.clone();
        container = container.on_pointer_move(move |event| {
            let scrollbar_state = scrollbar_for_move.get();

            if scrollbar_state.dragging {
                // Update scroll position based on drag delta
                let drag_delta = event.local_x - scrollbar_state.drag_start_x;
                let scroll_delta = if thumb_travel > 0.0 {
                    drag_delta / thumb_travel * max_scroll
                } else {
                    0.0
                };

                let new_offset =
                    (scrollbar_state.drag_start_offset + scroll_delta).clamp(0.0, max_scroll);
                let mut scroll_state = scroll_for_move.get();
                scroll_state.set_offset_x(new_offset);
                scroll_for_move.set(scroll_state);

                return EventResult::Consume;
            }

            // Update hover state based on whether pointer is over thumb
            let click_x = event.local_x - padding;
            let current_offset = scroll_for_move.get().offset_x();
            let current_ratio = (current_offset / max_scroll).clamp(0.0, 1.0);
            let current_thumb_x = current_ratio * thumb_travel;
            let thumb_left_edge = current_thumb_x;
            let thumb_right_edge = current_thumb_x + thumb_width;
            let on_thumb = click_x >= thumb_left_edge && click_x <= thumb_right_edge;

            let mut new_state = scrollbar_for_move.get();
            if new_state.hovered != on_thumb {
                new_state.hovered = on_thumb;
                scrollbar_for_move.set(new_state);
            }

            EventResult::Propagate
        });

        // === on_pointer_up: End drag ===
        let scrollbar_for_up = scrollbar_sig.clone();
        container = container.on_pointer_up(move |_| {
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
        container = container.on_mouse_enter(move |_| {
            let mut scrollbar_state = scrollbar_for_enter.get();
            scrollbar_state.on_scroll_activity(); // Keep visible while hovering
            scrollbar_for_enter.set(scrollbar_state);
            EventResult::Propagate
        });

        // === on_mouse_leave: Clear hover state (but not while dragging) ===
        let scrollbar_for_leave = scrollbar_sig;
        container = container.on_mouse_leave(move |_| {
            let scrollbar_state = scrollbar_for_leave.get();
            // Don't clear hover while dragging - preserve capture
            if !scrollbar_state.dragging {
                let mut state = scrollbar_state;
                state.hovered = false;
                scrollbar_for_leave.set(state);
            }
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
pub fn apply_scroll_offset(tree: &mut lumina::ViewTree, offset: f32) {
    tree.set_scroll_offset_by_key("scroll-content", 0.0, -offset);
}

/// Same as `apply_scroll_offset` but only updates the "current" value for interpolation.
///
/// Use this during physics ticks, after calling `tree.tick_scroll_offsets()` once at frame start.
pub fn apply_scroll_offset_current(tree: &mut lumina::ViewTree, offset: f32) {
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

    /// Builds a real `scroll_view` around `scroll`, drops it into a tree, and
    /// dispatches one vertical wheel event at its centre. Returns whether a
    /// scroll container consumed it — the exact bit the touch layer arbitrates
    /// on to decide between drag-scrolling and handing off to a dismiss pan.
    fn dispatch_wheel(scroll: &Signal<ScrollState>, delta_y: f32) -> bool {
        use lumina::api::events::{ScrollEvent, ScrollPhase};
        use lumina::{InteractionContext, ViewTree};

        let content = View::new().style(Style::new().width(300.0).height(1000.0));
        let view = scroll_view(content)
            .scroll(scroll)
            .viewport_height(300.0)
            .content_height(1000.0)
            .build();

        let root = View::new()
            .style(Style::new().width(300.0).height(300.0))
            .child(view);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(300.0, 300.0).expect("layout");

        let event = ScrollEvent::new(150.0, 150.0, 0.0, delta_y).with_phase(ScrollPhase::Moved);
        let mut ctx = InteractionContext::new();
        tree.handle_scroll_event(&mut ctx, event)
    }

    /// The contract the sheet↔scroll coordination rests on: at the top edge,
    /// a scroll pushing further up finds no room and propagates, so an outer
    /// dismiss pan can take the drag over; the opposite direction still
    /// consumes. Mid-content both directions consume.
    #[test]
    fn scroll_view_propagates_only_when_pinned_against_the_drag() {
        let scroll = Signal::new(ScrollState::new());

        // At the top: up is pinned, down has room.
        assert!(
            !dispatch_wheel(&scroll, 50.0),
            "pinned at the top, an upward push must propagate so a sheet can \
             take the drag"
        );
        assert!(
            dispatch_wheel(&scroll, -50.0),
            "the same edge still scrolls in the direction with content"
        );

        // Mid-content: both directions consume.
        {
            let mut state = scroll.get();
            state.set_bounds(0.0, 0.0, 1000.0, 300.0);
            state.set_offset(300.0);
            scroll.set(state);
        }
        assert!(dispatch_wheel(&scroll, 50.0), "mid-content scrolls up");
        assert!(dispatch_wheel(&scroll, -50.0), "mid-content scrolls down");
    }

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

    #[test]
    fn scroll_view_cache_content_opt_in() {
        let content = View::new().text("Cached content");
        let view = scroll_view(content).cache_content(true).build();
        let _ = view.id();
    }
}
