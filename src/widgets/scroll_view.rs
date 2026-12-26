//! View-based scroll container widget.
//!
//! Provides [`scroll_view()`] for interactive scrollable containers with
//! momentum scrolling, spring overscroll, keyboard navigation, and themed
//! scrollbars, plus [`scroll_view_static()`] for non-interactive visual
//! previews.
//!
//! # State management
//!
//! `scroll_view(content).build()` works out of the box without attaching a
//! [`ScrollController`] or [`Signal<ScrollState>`]: it automatically allocates
//! and reuses a scoped [`ScrollController`] under its viewport key in
//! [`crate::scroll_registry`], evicting it when the view unmounts. Pass
//! `.key_prefix("...")` (or wrap in [`crate::component`]) when conditional
//! sibling scroll views share a scope so positional keys cannot shift.
//!
//! Attach `.controller(&ctrl)` (or `.scroll(&signal)`) when you need
//! programmatic control (`scroll_to`, reading `offset()`, syncing two views,
//! or preserving scroll position across unmount/remount).
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! // Zero-config scrollable pane (fills its bounded parent automatically)
//! let content = vstack([
//!     label("Item 1").build(),
//!     label("Item 2").build(),
//! ]).build();
//! let scrollable = scroll_view(content).build();
//!
//! // Or attach a ScrollController for programmatic scrolling / observation
//! let ctrl = ScrollController::new(0.0, 0.0).key_prefix("feed");
//! let controlled = scroll_view(content).controller(&ctrl).build();
//! ```
//!
//! Under the app runner the view drives itself: it registers as a
//! [`ScrollContainer`] and the runner ticks its physics and fades, translates
//! its content and scrollbar thumbs to the scroll position and fades the bars
//! to their current opacity every frame, and feeds measured bounds back after
//! layout. Outside the runner, call
//! [`crate::scroll_registry::drive_physics`],
//! [`crate::scroll_registry::drive_offsets`],
//! [`crate::scroll_registry::drive_fades`], and
//! [`crate::scroll_registry::drive_bounds`] yourself.

use lumina::{
    AlignItems, Color, Computed, Event, EventResult, FilterResult, FlexDirection, Key, KeyEvent,
    Overflow, Position, Signal, Space, Style, View,
};

use lumina::Role;

use crate::scroll_registry::{BarFade, ExtentSource, ScrollContainer, ThumbDrive};
use crate::theme::{ScrollOverscroll, Theme, ThemeContext};
use crate::widgets::scroll_controller::{ScrollAxis, ScrollController, ScrollState};
use crate::widgets::scrollbar::{
    ScrollbarConfig, ScrollbarState, bar_build_state, scrollbar_view, scrollbar_view_horizontal,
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

/// Controls whether the scroll view reserves layout space for its scrollbar(s).
///
/// Mirrors CSS `scrollbar-gutter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ScrollbarGutter {
    /// Always reserves space along the scrolling edge(s) (`padding_inline_end`
    /// for vertical, `padding_bottom` for horizontal) whenever scrollbars are
    /// enabled, even on auto-hiding themes.
    ///
    /// Full-width controls and trailing row actions never land underneath the
    /// scrollbar, horizontal clipping stops at the scrollbar rail, and layout
    /// never jumps when content crosses the overflow threshold.
    Stable,
    /// Reserves equal space on both the leading and trailing edges of each
    /// scrolling axis (`padding_inline_start` + `padding_inline_end` for
    /// vertical, `padding_top` + `padding_bottom` for horizontal) whenever
    /// scrollbars are enabled.
    ///
    /// Mirrors CSS `scrollbar-gutter: stable both-edges`: centered content
    /// stays optically centered in the container while preserving a dedicated
    /// scrollbar lane that never overlaps trailing controls.
    StableBothEdges,
    /// Floats the scrollbar over the viewport with zero inset (macOS-style
    /// overlay bar), even on classic always-visible scrollbar themes. Use for
    /// edge-to-edge full-bleed lists, tables, or canvases, or when the content
    /// already provides its own trailing margin.
    Overlay,
    /// Follows the effective scrollbar auto-hide behavior (from the bound
    /// [`ScrollController`], explicit [`.theme()`](ScrollViewBuilder::theme),
    /// or ambient [`ThemeContext::current_theme`]).
    ///
    /// - When scrollbars auto-hide (`auto_hide: true`), floats the bar over the
    ///   viewport with zero layout inset ([`Overlay`](Self::Overlay)), keeping
    ///   cards centered and aligned with sticky headers while idle.
    /// - When scrollbars stay persistently visible (`auto_hide: false`),
    ///   reserves a dedicated rail along the scrolling edge(s)
    ///   ([`Stable`](Self::Stable)) so opaque tracks never cover trailing
    ///   controls or cause layout jumps at the overflow threshold.
    #[default]
    Auto,
}

// =============================================================================
// ScrollView Builder
// =============================================================================

/// Builder for scroll view containers.
///
/// Created via `scroll_view()`. Configure with builder methods, then call `.build()`.
pub struct ScrollViewBuilder {
    content: View,
    /// The controller bound with [`controller`](Self::controller); a view
    /// bound signal by signal gets one made around them at registration.
    controller: Option<ScrollController>,
    scroll: Option<Signal<ScrollState>>,
    scrollbar: Option<Signal<ScrollbarState>>,
    scrollbar_h: Option<Signal<ScrollbarState>>,
    axis: ScrollAxis,
    /// Explicit sizes. `None` means "whatever the Scroller knows" — seeded by
    /// a controller, or measured by the runner after layout.
    viewport_width: Option<f32>,
    viewport_height: Option<f32>,
    content_width: Option<f32>,
    content_height: Option<f32>,
    /// Explicit scrollbar config; `None` resolves from [`ThemeContext::current_theme`].
    scrollbar_config: Option<ScrollbarConfig>,
    /// Explicit theme `auto_hide` captured by [`.theme()`](Self::theme); `None`
    /// resolves from [`ThemeContext::current_theme`].
    theme_auto_hide: Option<bool>,
    show_scrollbar: bool,
    scrollbar_gutter: ScrollbarGutter,
    /// Explicit overscroll mode; `None` resolves from [`ThemeContext::current_theme`].
    overscroll_mode: Option<ScrollOverscroll>,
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
    /// Whether arrows, Page Up/Down and Home/End scroll the viewport.
    keyboard_scroll: bool,
    /// Whether the vertical offset stays pinned to the bottom as content grows.
    stick_to_bottom: bool,
    /// Whether `build()` should synthesize and persist an internal
    /// [`ScrollController`] when neither `.controller(...)` nor `.scroll(...)`
    /// was supplied (`true` for [`scroll_view`], `false` for
    /// [`scroll_view_static`]).
    auto_manage: bool,
    /// Padding applied to the inner `scroll-content` box inside the clipping
    /// viewport (`[top, right, bottom, left]`).
    content_padding: Option<[Space; 4]>,
}

impl ScrollViewBuilder {
    fn new(content: View) -> Self {
        Self::with_auto_manage(content, true)
    }

    fn new_static(content: View) -> Self {
        Self::with_auto_manage(content, false)
    }

    fn with_auto_manage(content: View, auto_manage: bool) -> Self {
        Self {
            content,
            controller: None,
            scroll: None,
            scrollbar: None,
            scrollbar_h: None,
            axis: ScrollAxis::Vertical,
            viewport_width: None,
            viewport_height: None,
            content_width: None,
            content_height: None,
            scrollbar_config: None,
            theme_auto_hide: None,
            show_scrollbar: true,
            scrollbar_gutter: ScrollbarGutter::default(),
            overscroll_mode: None,
            glow_color: DEFAULT_GLOW_COLOR,
            key_prefix: None,
            external_bounds: false,
            event_filter: None,
            fill: false,
            cache_content: true,
            keyboard_scroll: true,
            stick_to_bottom: false,
            auto_manage,
            content_padding: None,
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
    /// The view synthesizes a [`ScrollController`] around it, kept across
    /// rebuilds under the view's key, so the scrollbars drag and fade just as
    /// they do with [`controller`](Self::controller). Prefer a controller when
    /// the app also drives the scroll position.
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
        self.controller = Some(controller.clone());
        self.scroll = Some(controller.scroll_signal().clone());
        self.scrollbar = Some(controller.scrollbar_signal().clone());
        self.scrollbar_h = Some(controller.scrollbar_h_signal().clone());
        self.axis = controller.axis();
        self.key_prefix = self
            .key_prefix
            .or_else(|| controller.get_key_prefix().map(String::from));
        let configured = |px: f32| (px > 0.0).then_some(px);
        self.viewport_width = self
            .viewport_width
            .or(configured(controller.configured_viewport_width()));
        self.viewport_height = self
            .viewport_height
            .or(configured(controller.configured_viewport_height()));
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
    /// When set, the scroll view does not seed the Scroller's bounds at build
    /// and registers a measured extent, so the runner reads both the viewport
    /// and the content size from layout. Implied by [`fill`](Self::fill).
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

    /// Forces the scroll view to fill available space in its parent flex
    /// container instead of using a fixed viewport size.
    ///
    /// Filling is already the default whenever no viewport size is configured
    /// on the builder or its [`ScrollController`]; call `.fill()` explicitly to
    /// override a controller that carries a fixed viewport size. The parent
    /// must constrain size along the scroll axis (via fixed size, flex layout,
    /// or `min_height`/`min_width`) or the scroll view will collapse.
    ///
    /// Like CSS `flex: 1`, the flex basis is zero: siblings that fill split
    /// the free space by their grow factors, so a long list never squeezes a
    /// short one to its floor. The viewport size is measured by the runner
    /// after layout; so is the content extent unless set explicitly.
    pub fn fill(mut self) -> Self {
        self.fill = true;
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

    /// Whether arrows, Page Up/Down and Home/End scroll the viewport. Default
    /// `true`.
    ///
    /// Keys reach the scroll view when focus is anywhere inside it and nothing
    /// closer consumed them, so keyboard scrolling is the fallback the web
    /// gives a page. A list or grid that navigates by those keys itself turns
    /// it off: otherwise a focused row's arrows would scroll the viewport on
    /// their way to the list, and the selection would never move. The list
    /// scrolls through its selection instead.
    pub fn keyboard_scroll(mut self, enabled: bool) -> Self {
        self.keyboard_scroll = enabled;
        self
    }

    /// Keeps the vertical scroll position pinned to the bottom as content
    /// grows — for streaming logs, terminals, and live message feeds. Default
    /// `false`.
    ///
    /// When enabled, layout updates advance the vertical offset to the new
    /// bottom whenever the viewport was already at the bottom before layout.
    /// Scrolling up unpins so the reader's place is preserved; scrolling back
    /// down to the bottom re-engages pinning automatically.
    pub fn stick_to_bottom(mut self, enabled: bool) -> Self {
        self.stick_to_bottom = enabled;
        self
    }

    /// Sets the viewport (visible area) height.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = Some(height);
        self
    }

    /// Sets the viewport (visible area) width.
    pub fn viewport_width(mut self, width: f32) -> Self {
        self.viewport_width = Some(width);
        self
    }

    /// Sets the total content height explicitly instead of measuring it.
    pub fn content_height(mut self, height: f32) -> Self {
        self.content_height = Some(height);
        self
    }

    /// Sets the total content width explicitly instead of measuring it.
    pub fn content_width(mut self, width: f32) -> Self {
        self.content_width = Some(width);
        self
    }

    /// Sets whether to show the scrollbar (default: true).
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.show_scrollbar = show;
        self
    }

    /// Sets how the scroll view allocates space for its scrollbar(s).
    ///
    /// Defaults to [`ScrollbarGutter::Auto`], which floats auto-hiding
    /// scrollbars with zero layout inset and reserves a dedicated trailing lane
    /// whenever scrollbars are persistently visible (`auto_hide: false`). Pass
    /// [`ScrollbarGutter::Stable`] to always reserve the trailing edge,
    /// [`ScrollbarGutter::StableBothEdges`] to mirror the lane on both edges so
    /// centered content stays centered, or [`ScrollbarGutter::Overlay`] to
    /// float the bar over full-bleed content on every theme.
    pub fn scrollbar_gutter(mut self, gutter: ScrollbarGutter) -> Self {
        self.scrollbar_gutter = gutter;
        self
    }

    /// Sets the scrollbar appearance directly, for callers that resolved a
    /// theme earlier than this build.
    pub fn scrollbar_config(mut self, config: ScrollbarConfig) -> Self {
        self.scrollbar_config = Some(config);
        self
    }

    /// Sets the theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.scrollbar_config = Some(ScrollbarConfig::from_theme(theme));
        self.overscroll_mode = Some(theme.scroll_overscroll());
        self.theme_auto_hide = Some(theme.scroll_view().auto_hide);
        self
    }

    /// Sets the overscroll behavior directly.
    pub fn overscroll(mut self, mode: ScrollOverscroll) -> Self {
        self.overscroll_mode = Some(mode);
        self
    }

    /// Sets the glow color for `ScrollOverscroll::Glow` mode.
    pub fn glow_color(mut self, color: Color) -> Self {
        self.glow_color = color;
        self
    }

    /// Sets uniform padding inside the scrolling viewport around the content.
    ///
    /// Unlike `.with_style(|s| s.padding(...))` on the built view — which pads
    /// the outer wrapper outside the clip rect and overwrites any reserved
    /// scrollbar gutter — content padding lives inside the clipping viewport so
    /// child drop shadows and focus rings have room on all four sides while the
    /// scrollbar stays flush against the outer edge.
    pub fn content_padding(mut self, padding: Space) -> Self {
        self.content_padding = Some([padding; 4]);
        self
    }

    /// Sets vertical and horizontal padding inside the scrolling viewport.
    pub fn content_padding_vh(mut self, vertical: Space, horizontal: Space) -> Self {
        self.content_padding = Some([vertical, horizontal, vertical, horizontal]);
        self
    }

    /// Sets per-edge padding (`top`, `right`, `bottom`, `left`) inside the
    /// scrolling viewport.
    pub fn content_padding_edges(
        mut self,
        top: Space,
        right: Space,
        bottom: Space,
        left: Space,
    ) -> Self {
        self.content_padding = Some([top, right, bottom, left]);
        self
    }

    /// Builds the scroll view.
    ///
    /// # Scroll offset application
    ///
    /// The scroll offset is never baked into a style. The view registers a
    /// [`ScrollContainer`] and the app runner translates its content and
    /// scrollbar thumbs to the Scroller's offset every frame and fades the
    /// bars to their current opacity, so neither scrolling nor auto-hide
    /// rebuilds anything. The build reads the Scroller and the scrollbars only
    /// through change-only [`Computed`]s — bounds rounded to whole pixels,
    /// edge glow when that overscroll mode is on, and the three scrollbar
    /// flags that change what is built — so it re-runs when the scrollbar's
    /// geometry actually changes, never per scrolled pixel or faded frame.
    pub fn build(mut self) -> View {
        let axis = self.axis;
        let (scrollbar_config, overscroll_mode, theme_auto_hide) = match (
            self.scrollbar_config.take(),
            self.overscroll_mode,
            self.theme_auto_hide,
        ) {
            (Some(cfg), Some(mode), Some(auto_hide)) => (cfg, mode, auto_hide),
            (cfg_opt, mode_opt, auto_hide_opt) => {
                let theme = ThemeContext::current_theme();
                (
                    cfg_opt.unwrap_or_else(|| ScrollbarConfig::from_theme(&*theme)),
                    mode_opt.unwrap_or_else(|| theme.scroll_overscroll()),
                    auto_hide_opt.unwrap_or_else(|| theme.scroll_view().auto_hide),
                )
            }
        };
        // Fill by default whenever the caller hasn't configured an explicit
        // viewport size on this builder or its controller; otherwise honour
        // the configured fixed size unless `.fill()` explicitly overrides it.
        let fill = self.fill
            || match axis {
                ScrollAxis::Vertical => self.viewport_height.is_none(),
                ScrollAxis::Horizontal => self.viewport_width.is_none(),
                ScrollAxis::Both => self.viewport_height.is_none() && self.viewport_width.is_none(),
            };
        let external_bounds = self.external_bounds;
        // Scope unprefixed scroll views through `claim_scoped_key` so distinct
        // component scopes (such as `NavigationStack` screens) and sibling
        // unprefixed scroll views never collide in `ContentLayerCache`,
        // `SceneCache`, `ViewTree::scroll_offsets`, or `scroll_registry`. A
        // lone root-level scroll view still resolves to `"scroll-viewport"`.
        let effective_key_prefix: Option<String> = match self.key_prefix.clone() {
            Some(prefix) => Some(prefix),
            None => {
                let hint = self.scroll.as_ref().map(|s| format!("{:?}", s.id()));
                let claimed = crate::widgets::claim_scoped_key("scroll-view", hint.as_deref());
                if claimed == "scroll-view" {
                    None
                } else {
                    Some(claimed)
                }
            }
        };
        let viewport_key: std::borrow::Cow<'static, str> = match &effective_key_prefix {
            Some(prefix) => format!("{prefix}-scroll-viewport").into(),
            None => "scroll-viewport".into(),
        };

        // Ensure every interactive scroll view has a controller so wheel/key
        // scrolling, physics, measured bounds, and draggable/fading scrollbars
        // work without boilerplate. When bound to a bare scroll signal, reuse
        // the controller registered under this key while it wraps the same
        // signal; when unbound (and not `scroll_view_static`), reuse the
        // auto-managed controller registered under this key so scroll position
        // survives rebuilds without ever hijacking a caller-owned signal.
        let mut is_auto_managed = false;
        match (&self.scroll, &self.controller) {
            (Some(scroll), None) => {
                let reused = (self.scrollbar.is_none() && self.scrollbar_h.is_none())
                    .then(|| crate::scroll_registry::scroll_container_controller(&viewport_key))
                    .flatten()
                    .filter(|c| c.scroll_signal().id() == scroll.id() && c.axis() == axis);
                let controller = reused.unwrap_or_else(|| {
                    ScrollController::from_signals(
                        scroll,
                        self.scrollbar.as_ref(),
                        self.scrollbar_h.as_ref(),
                        axis,
                    )
                });
                self.scrollbar
                    .get_or_insert_with(|| controller.scrollbar_signal().clone());
                self.scrollbar_h
                    .get_or_insert_with(|| controller.scrollbar_h_signal().clone());
                self.controller = Some(controller);
            }
            (None, None) if self.auto_manage => {
                is_auto_managed = true;
                let reused = (self.scrollbar.is_none() && self.scrollbar_h.is_none())
                    .then(|| {
                        crate::scroll_registry::scroll_container_auto_controller(&viewport_key)
                    })
                    .flatten()
                    .filter(|c| c.axis() == axis);
                let controller = reused.unwrap_or_else(|| {
                    let scroll = Signal::new(ScrollState::new());
                    ScrollController::from_signals(
                        &scroll,
                        self.scrollbar.as_ref(),
                        self.scrollbar_h.as_ref(),
                        axis,
                    )
                });
                self.scroll = Some(controller.scroll_signal().clone());
                self.scrollbar
                    .get_or_insert_with(|| controller.scrollbar_signal().clone());
                self.scrollbar_h
                    .get_or_insert_with(|| controller.scrollbar_h_signal().clone());
                self.controller = Some(controller);
            }
            _ => {}
        }

        // Sync the overscroll mode and seed explicitly configured bounds, so
        // the Scroller can answer wheel events before the first layout — and
        // in a headless tree, at all.
        if let Some(ref scroll_signal) = self.scroll {
            let before = scroll_signal.get_untracked();
            let mut state = before.clone();
            state.set_overscroll_mode(overscroll_mode);
            state.set_direction(crate::current_direction());
            if !external_bounds {
                state.set_bounds(
                    self.content_width.unwrap_or(state.content_width()),
                    self.viewport_width.unwrap_or(state.viewport_width()),
                    self.content_height.unwrap_or(state.content_height()),
                    self.viewport_height.unwrap_or(state.viewport_height()),
                );
            }
            if self.stick_to_bottom
                && matches!(axis, ScrollAxis::Vertical | ScrollAxis::Both)
                && !self
                    .controller
                    .as_ref()
                    .is_some_and(ScrollController::is_dragging)
            {
                crate::scroll_registry::apply_stick_to_bottom(&before, &mut state);
            }
            if state != before {
                scroll_signal.set(state);
            }
        }

        // A fixed viewport size comes only from the builder or the controller
        // it was configured with. A measured size is never baked back into
        // the style: it would become the next build's flex basis, and the
        // runner's measurement would then chase itself frame after frame.
        let style_viewport_width = self.viewport_width.unwrap_or(DEFAULT_VIEWPORT_WIDTH);
        let style_viewport_height = self.viewport_height.unwrap_or(DEFAULT_VIEWPORT_HEIGHT);

        let fallback_content_width = self.content_width.unwrap_or(0.0);
        let fallback_viewport_width = self.viewport_width.unwrap_or(DEFAULT_VIEWPORT_WIDTH);
        let fallback_content_height = self.content_height.unwrap_or(0.0);
        let fallback_viewport_height = self.viewport_height.unwrap_or(DEFAULT_VIEWPORT_HEIGHT);

        // Build key names (optionally prefixed for multi-instance support)
        let content_key: std::borrow::Cow<'static, str> = match &effective_key_prefix {
            Some(prefix) => format!("{prefix}-scroll-content").into(),
            None => "scroll-content".into(),
        };
        let wrapper_key: std::borrow::Cow<'static, str> = match &effective_key_prefix {
            Some(prefix) => format!("{prefix}-scroll-with-scrollbar").into(),
            None => "scroll-with-scrollbar".into(),
        };

        // Inner container that holds the content. Its position comes from the
        // tree's scroll-offset map, never from Style::top()/left(). A vertical
        // scroller lays its content out as a column so the child stretches to
        // the viewport width by default, and at least one viewport tall so a
        // child that grows (a page's centering column, a nested fill list)
        // finds a bounded height while taller content still overflows; a
        // horizontal or two-axis scroller keeps a row so the child stays
        // content-sized on the axis that must overflow.
        let content_direction = match axis {
            ScrollAxis::Vertical => FlexDirection::Column,
            ScrollAxis::Horizontal | ScrollAxis::Both => FlexDirection::Row,
        };
        let mut content_style = Style::new()
            .position(Position::Relative)
            .flex_direction(content_direction)
            .width_percent(100.0)
            .min_width(0.0) // Allow shrinking below content width
            .flex_shrink(0.0); // Content must overflow, not shrink to viewport
        if axis == ScrollAxis::Vertical {
            content_style.min_height = lumina::Dimension::Percent(100.0);
        }
        if let Some([top, right, bottom, left]) = self.content_padding {
            content_style = content_style.padding_edges(top, right, bottom, left);
        }
        let inner = View::new()
            .key(content_key.clone())
            .style(content_style)
            .child(self.content);

        // Clipping container (`scroll-viewport`). The outer wrapper owns the
        // scroll view's configured/fill footprint and any reserved scrollbar
        // gutter padding, so the viewport always fills the wrapper's content
        // box cleanly. `Overflow::Scroll` tells Taffy to track `content_size`
        // (enabling auto-measured bounds via `content_size_by_key`) and tells
        // the compositor to clip children to the viewport (stopping before the
        // reserved scrollbar lane in `Stable` mode).
        let cache_content = self.cache_content;
        let outer_style = Style::new()
            .width_percent(100.0)
            .min_width(0.0)
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(0.0)
            .min_height(0.0)
            .overflow(Overflow::Scroll)
            .cache_scroll_content(cache_content)
            .position(Position::Relative)
            .align(AlignItems::Start);

        let mut outer = View::new()
            .key(viewport_key.clone())
            .style(outer_style)
            .child(inner);

        // Add scroll handler based on axis
        if let Some(scroll_signal) = self.scroll.clone() {
            let scrollbars: Vec<Signal<ScrollbarState>> = match axis {
                ScrollAxis::Vertical => self.scrollbar.iter().cloned().collect(),
                ScrollAxis::Horizontal => self.scrollbar_h.iter().cloned().collect(),
                ScrollAxis::Both => self
                    .scrollbar
                    .iter()
                    .chain(&self.scrollbar_h)
                    .cloned()
                    .collect(),
            };
            outer = outer.on_scroll(move |event| {
                let mut state = scroll_signal.get();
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
                // A wheel step moves the content without ever registering
                // as velocity, so the fade timer would sleep through it;
                // the input itself is the activity that shows the bar.
                for scrollbar in &scrollbars {
                    let mut bar = scrollbar.get();
                    bar.on_scroll_activity();
                    scrollbar.set(bar);
                }
                EventResult::Consume
            });
        }

        if self.keyboard_scroll {
            let scroll_for_keys = self.scroll.clone();

            outer = outer.on_key_down(move |event| {
                let (key, _modifiers) = match event {
                    KeyEvent::Down { key, modifiers } => (key, modifiers),
                    _ => return EventResult::Propagate,
                };

                let Some(ref scroll_sig) = scroll_for_keys else {
                    return EventResult::Propagate;
                };

                let scroll = scroll_sig.get_untracked();
                let line_scroll = 40.0;
                let viewport_height = scroll.viewport_height();
                let viewport_width = scroll.viewport_width();
                let content_height = scroll.content_height();
                let content_width = scroll.content_width();
                let page_scroll_v = viewport_height * 0.9;
                let page_scroll_h = viewport_width * 0.9;
                let max_scroll_v = (content_height - viewport_height).max(0.0);
                let max_scroll_h = (content_width - viewport_width).max(0.0);

                let old_offset = scroll.offset();
                let old_offset_x = scroll.offset_x();

                // Calculate new offset values
                let mut new_offset = old_offset;
                let mut new_offset_x = old_offset_x;
                let inline_sign = if scroll.direction().is_rtl() {
                    -1.0
                } else {
                    1.0
                };

                match (axis, key) {
                    // Vertical keys (for Vertical and Both)
                    (ScrollAxis::Vertical | ScrollAxis::Both, Key::Up) => new_offset -= line_scroll,
                    (ScrollAxis::Vertical | ScrollAxis::Both, Key::Down) => {
                        new_offset += line_scroll
                    }
                    (ScrollAxis::Vertical | ScrollAxis::Both, Key::PageUp) => {
                        new_offset -= page_scroll_v
                    }
                    (ScrollAxis::Vertical | ScrollAxis::Both, Key::PageDown) => {
                        new_offset += page_scroll_v
                    }
                    (ScrollAxis::Vertical, Key::Home) => new_offset = 0.0,
                    (ScrollAxis::Vertical, Key::End) => new_offset = max_scroll_v,

                    // Horizontal keys (for Horizontal and Both): Left/Right move
                    // visually left/right, which flips logical offset sign in RTL.
                    (ScrollAxis::Horizontal | ScrollAxis::Both, Key::Left) => {
                        new_offset_x -= line_scroll * inline_sign
                    }
                    (ScrollAxis::Horizontal | ScrollAxis::Both, Key::Right) => {
                        new_offset_x += line_scroll * inline_sign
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

                let changed = (new_offset - old_offset).abs() > 0.1
                    || (new_offset_x - old_offset_x).abs() > 0.1;
                if changed {
                    let mut scroll = scroll_sig.get();
                    scroll.set_offset(new_offset);
                    scroll.set_offset_x(new_offset_x);
                    scroll_sig.set(scroll);
                    return EventResult::Consume;
                }

                EventResult::Propagate
            });
        }

        outer = outer.role(Role::ScrollView).label("Scrollable region");

        // Apply event filter if provided
        if let Some(filter) = self.event_filter {
            outer = outer.event_filter(move |event| filter(event));
        }

        // Add glow overlays for Glow overscroll mode inside an isolated
        // component positioned over the viewport as a sibling of `outer`, so
        // overscroll glow stays pinned to the viewport when `outer`'s scroll
        // offset moves its children and glow ticks never invalidate `outer`'s
        // content-layer cache.
        let effective_auto_hide = self
            .controller
            .as_ref()
            .and_then(ScrollController::auto_hide_override)
            .unwrap_or(theme_auto_hide);
        let resolved_gutter = match self.scrollbar_gutter {
            ScrollbarGutter::Auto => {
                if effective_auto_hide {
                    ScrollbarGutter::Overlay
                } else {
                    ScrollbarGutter::Stable
                }
            }
            explicit => explicit,
        };
        let gutter_px = scrollbar_config.width + scrollbar_config.padding * 2.0;
        let (gutter_top, gutter_inline_end, gutter_bottom, gutter_inline_start) =
            if self.show_scrollbar {
                match (resolved_gutter, axis) {
                    (ScrollbarGutter::Stable, ScrollAxis::Vertical) => (0.0, gutter_px, 0.0, 0.0),
                    (ScrollbarGutter::Stable, ScrollAxis::Horizontal) => (0.0, 0.0, gutter_px, 0.0),
                    (ScrollbarGutter::Stable, ScrollAxis::Both) => (0.0, gutter_px, gutter_px, 0.0),
                    (ScrollbarGutter::StableBothEdges, ScrollAxis::Vertical) => {
                        (0.0, gutter_px, 0.0, gutter_px)
                    }
                    (ScrollbarGutter::StableBothEdges, ScrollAxis::Horizontal) => {
                        (gutter_px, 0.0, gutter_px, 0.0)
                    }
                    (ScrollbarGutter::StableBothEdges, ScrollAxis::Both) => {
                        (gutter_px, gutter_px, gutter_px, gutter_px)
                    }
                    (ScrollbarGutter::Overlay | ScrollbarGutter::Auto, _) => (0.0, 0.0, 0.0, 0.0),
                }
            } else {
                (0.0, 0.0, 0.0, 0.0)
            };

        let glow_overlay = if overscroll_mode == ScrollOverscroll::Glow
            && let Some(scroll_signal) = self.scroll.clone()
        {
            let glow_color = self.glow_color;
            let glow_key: std::borrow::Cow<'static, str> = match &effective_key_prefix {
                Some(prefix) => format!("{prefix}-scroll-glow").into(),
                None => crate::widgets::claim_scoped_key("scroll-glow", None).into(),
            };
            let glow_key_for_children = glow_key.clone();
            Some(crate::component(glow_key, move || {
                let glow = Computed::new({
                    let scroll = scroll_signal.clone();
                    move || {
                        let s = scroll.get();
                        let (top, bottom) = s.glow_vertical();
                        let (left, right) = s.glow_horizontal();
                        [top, bottom, left, right].map(|g| (g * 32.0).round() as u8)
                    }
                });
                let [glow_top, glow_bottom, glow_left, glow_right] =
                    glow.get().map(|q| f32::from(q) / 32.0);
                let mut glow_children = Vec::new();
                if glow_top > 0.0 || glow_bottom > 0.0 || glow_left > 0.0 || glow_right > 0.0 {
                    let s = scroll_signal.get_untracked();
                    let viewport_height = s.viewport_height();
                    let viewport_width = s.viewport_width();
                    if matches!(axis, ScrollAxis::Vertical | ScrollAxis::Both) {
                        let glow_h = viewport_height * GLOW_HEIGHT_FRACTION;
                        if glow_top > 0.0 {
                            glow_children.push(
                                View::new()
                                    .key(format!("{glow_key_for_children}-top"))
                                    .a11y_hidden(true)
                                    .style(
                                        Style::new()
                                            .position(Position::Absolute)
                                            .top(0.0)
                                            .left(0.0)
                                            .right(0.0)
                                            .height(glow_h)
                                            .gradient(
                                                glow_color
                                                    .with_alpha(glow_color.alpha() * glow_top),
                                                Color::TRANSPARENT,
                                            )
                                            .gradient_angle_degrees(90.0)
                                            .pointer_events(false),
                                    ),
                            );
                        }
                        if glow_bottom > 0.0 {
                            glow_children.push(
                                View::new()
                                    .key(format!("{glow_key_for_children}-bottom"))
                                    .a11y_hidden(true)
                                    .style(
                                        Style::new()
                                            .position(Position::Absolute)
                                            .bottom(0.0)
                                            .left(0.0)
                                            .right(0.0)
                                            .height(glow_h)
                                            .gradient(
                                                Color::TRANSPARENT,
                                                glow_color
                                                    .with_alpha(glow_color.alpha() * glow_bottom),
                                            )
                                            .gradient_angle_degrees(90.0)
                                            .pointer_events(false),
                                    ),
                            );
                        }
                    }
                    if matches!(axis, ScrollAxis::Horizontal | ScrollAxis::Both) {
                        let glow_w = viewport_width * GLOW_HEIGHT_FRACTION;
                        if glow_left > 0.0 {
                            glow_children.push(
                                View::new()
                                    .key(format!("{glow_key_for_children}-left"))
                                    .a11y_hidden(true)
                                    .style(
                                        Style::new()
                                            .position(Position::Absolute)
                                            .top(0.0)
                                            .left(0.0)
                                            .bottom(0.0)
                                            .width(glow_w)
                                            .gradient(
                                                glow_color
                                                    .with_alpha(glow_color.alpha() * glow_left),
                                                Color::TRANSPARENT,
                                            )
                                            .pointer_events(false),
                                    ),
                            );
                        }
                        if glow_right > 0.0 {
                            glow_children.push(
                                View::new()
                                    .key(format!("{glow_key_for_children}-right"))
                                    .a11y_hidden(true)
                                    .style(
                                        Style::new()
                                            .position(Position::Absolute)
                                            .top(0.0)
                                            .right(0.0)
                                            .bottom(0.0)
                                            .width(glow_w)
                                            .gradient(
                                                Color::TRANSPARENT,
                                                glow_color
                                                    .with_alpha(glow_color.alpha() * glow_right),
                                            )
                                            .pointer_events(false),
                                    ),
                            );
                        }
                    }
                }
                View::new()
                    .a11y_hidden(true)
                    .style(
                        Style::new()
                            .position(Position::Absolute)
                            .top(gutter_top)
                            .inset_inline_start(gutter_inline_start)
                            .inset_inline_end(gutter_inline_end)
                            .bottom(gutter_bottom)
                            .z_index(5.0)
                            .exclude_from_scroll_cache(true)
                            .pointer_events(false),
                    )
                    .children(glow_children)
            }))
        } else {
            None
        };

        // Register for the runner BEFORE mounting the isolated scrollbar
        // component so the component's initial synchronous run attaches its
        // thumbs and fades directly onto this container entry.
        // Drive the scroll offset on `viewport_key` (the `Overflow::Scroll` +
        // `cache_scroll_content` node) rather than `content_key`: the engine's
        // `ContentLayerCache` reads the offset on the `Overflow::Scroll` view
        // itself and invalidates the cache whenever a strict descendant has an
        // unbaked scroll offset.
        if let Some(controller) = self.controller.clone() {
            let extent = if external_bounds
                || (self.content_width.is_none() && self.content_height.is_none())
            {
                ExtentSource::Measured
            } else {
                ExtentSource::Fixed(
                    self.content_width.unwrap_or(0.0),
                    self.content_height.unwrap_or(0.0),
                )
            };
            let container = ScrollContainer::new(viewport_key.to_string(), &controller)
                .content_key(viewport_key.to_string())
                .extent(Some(extent))
                .stick_to_bottom(self.stick_to_bottom);
            if is_auto_managed {
                crate::scroll_registry::register_auto_scroll_container(container);
            } else {
                crate::scroll_registry::register_scroll_container(container);
            }
        }

        // Add glow overlay and scrollbar(s) inside isolated child components so
        // layout-driven bounds updates and fade transitions patch only the
        // chrome overlays instead of rebuilding the calling panel or content.
        let mut children = vec![outer];
        if let Some(glow) = glow_overlay {
            children.push(glow);
        }
        if self.show_scrollbar {
            let bars_key: std::borrow::Cow<'static, str> = match &effective_key_prefix {
                Some(prefix) => format!("{prefix}-scroll-bars").into(),
                None => crate::widgets::claim_scoped_key("scroll-bars", None).into(),
            };
            let scroll_for_bars = self.scroll.clone();
            let scrollbar_v = self.scrollbar.clone();
            let scrollbar_h = self.scrollbar_h.clone();
            let key_prefix_owned = effective_key_prefix;
            let viewport_key_owned = viewport_key.to_string();
            let has_controller = self.controller.is_some();
            let bars_overlay = crate::component(bars_key, move || {
                let (content_width, viewport_width, content_height, viewport_height) =
                    match &scroll_for_bars {
                        Some(scroll_signal) => {
                            let bounds = Computed::new({
                                let scroll = scroll_signal.clone();
                                move || {
                                    let s = scroll.get();
                                    [
                                        s.content_width().round() as i32,
                                        s.viewport_width().round() as i32,
                                        s.content_height().round() as i32,
                                        s.viewport_height().round() as i32,
                                    ]
                                }
                            });
                            let [cw, vw, ch, vh] = bounds.get();
                            (cw as f32, vw as f32, ch as f32, vh as f32)
                        }
                        None => (
                            fallback_content_width,
                            fallback_viewport_width,
                            fallback_content_height,
                            fallback_viewport_height,
                        ),
                    };

                let mut thumbs: Vec<ThumbDrive> = Vec::new();
                let mut fades: Vec<BarFade> = Vec::new();
                let mut bars: Vec<View> = Vec::new();
                let key_prefix = key_prefix_owned.as_deref();

                // Vertical scrollbar (for Vertical and Both)
                if matches!(axis, ScrollAxis::Vertical | ScrollAxis::Both) {
                    let bar = bar_build_state(scrollbar_v.as_ref());
                    if let Some(mut parts) = scrollbar_view(
                        content_height,
                        viewport_height,
                        bar,
                        &scrollbar_config,
                        scroll_for_bars.clone(),
                        scrollbar_v.clone(),
                        key_prefix,
                    ) {
                        if gutter_top > 0.0 {
                            parts.view = parts.view.with_style(|s| s.top(gutter_top));
                        }
                        thumbs.push(parts.thumb);
                        fades.push(parts.fade);
                        bars.push(parts.view);
                    }
                }

                // Horizontal scrollbar (for Horizontal and Both)
                if matches!(axis, ScrollAxis::Horizontal | ScrollAxis::Both) {
                    let bar = bar_build_state(scrollbar_h.as_ref());
                    if let Some(mut parts) = scrollbar_view_horizontal(
                        content_width,
                        viewport_width,
                        bar,
                        &scrollbar_config,
                        scroll_for_bars.clone(),
                        scrollbar_h.clone(),
                        key_prefix,
                    ) {
                        if gutter_inline_start > 0.0 || gutter_inline_end > 0.0 {
                            parts.view = parts.view.with_style(|s| {
                                s.inset_inline_start(gutter_inline_start)
                                    .inset_inline_end(gutter_inline_end)
                            });
                        }
                        thumbs.push(parts.thumb);
                        fades.push(parts.fade);
                        bars.push(parts.view);
                    }
                }

                if has_controller {
                    crate::scroll_registry::update_scroll_chrome(
                        &viewport_key_owned,
                        thumbs,
                        fades,
                    );
                }

                View::new()
                    .style(
                        Style::new()
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .right(0.0)
                            .bottom(0.0)
                            .exclude_from_scroll_cache(true)
                            .pointer_events(false),
                    )
                    .children(bars)
            });
            children.push(bars_overlay);
        }

        // Always wrap the viewport in the outer container, even before
        // overflow is measured or when scrollbars are hidden. Two invariants
        // depend on this:
        //
        // 1. Callers routinely tag a built widget with `.key("my-pane")`. If
        //    `build()` returned the viewport directly when not yet overflowing
        //    (the initial state of every auto-measured `ScrollController::new(0.0, 0.0)`),
        //    `.key(...)` would silently overwrite `viewport_key` and detach the
        //    scroller from `scroll_registry::drive_bounds` forever.
        // 2. The returned view's identity and the viewport's parent stay stable
        //    across non-overflowing ↔ overflowing transitions and fade cycles.
        //
        // `Overflow::Hidden` is load-bearing, not cosmetic. A scroll
        // container zeroes its content's size contribution only along
        // its own main axis, so a plain wrapper re-exposes the other
        // one: a vertical scroller's 10_000px of content would reach
        // the parent as the wrapper's cross-axis measurement and
        // squeeze every sibling. Containing the wrapper stops that on
        // both axes. It clips nothing the viewport doesn't already.
        let mut container_style = match axis {
            ScrollAxis::Vertical => {
                let mut s = Style::new()
                    .column()
                    .width_percent(100.0)
                    .min_width(0.0)
                    .overflow(Overflow::Hidden)
                    .position(Position::Relative);
                if fill {
                    s = s
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .flex_basis(0.0)
                        .min_height(0.0);
                } else {
                    s = s.height(style_viewport_height);
                }
                s
            }
            ScrollAxis::Horizontal => {
                let mut s = Style::new()
                    .column()
                    .height_percent(100.0)
                    .min_height(0.0)
                    .overflow(Overflow::Hidden)
                    .position(Position::Relative);
                if fill {
                    s = s
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .flex_basis(0.0)
                        .min_width(0.0);
                } else {
                    s = s.width(style_viewport_width);
                }
                s
            }
            ScrollAxis::Both => {
                let mut s = Style::new()
                    .column()
                    .overflow(Overflow::Hidden)
                    .position(Position::Relative);
                if fill {
                    s = s
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .flex_basis(0.0)
                        .min_width(0.0)
                        .min_height(0.0);
                } else {
                    s = s.width(style_viewport_width).height(style_viewport_height);
                }
                s
            }
        };
        if gutter_top > 0.0 {
            container_style = container_style.padding_top(Space::Px(gutter_top));
        }
        if gutter_inline_end > 0.0 {
            container_style = container_style.padding_inline_end(Space::Px(gutter_inline_end));
        }
        if gutter_bottom > 0.0 {
            container_style = container_style.padding_bottom(Space::Px(gutter_bottom));
        }
        if gutter_inline_start > 0.0 {
            container_style = container_style.padding_inline_start(Space::Px(gutter_inline_start));
        }

        View::new()
            .key(wrapper_key)
            .style(container_style)
            .children(children)
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates an interactive scrollable container for any content.
///
/// Works out of the box without attaching a [`ScrollController`] or
/// [`Signal<ScrollState>`]: an internal controller is allocated and reused
/// across rebuilds under the view's scoped key, and evicted automatically when
/// the scroll view unmounts. Pass `.key_prefix("...")` when conditional
/// sibling scroll views share a scope, or attach `.controller(&ctrl)` /
/// `.scroll(&signal)` when you need programmatic control or observation.
///
/// # Arguments
///
/// * `content` - The View to make scrollable
///
/// # Example
///
/// ```ignore
/// use lumina_ui::prelude::*;
///
/// let content = vstack([
///     label("Line 1").build(),
///     label("Line 2").build(),
///     label("Line 3").build(),
/// ]).build();
///
/// let scrollable = scroll_view(content).build();
/// ```
pub fn scroll_view(content: View) -> ScrollViewBuilder {
    ScrollViewBuilder::new(content)
}

/// Creates a non-interactive static scroll container preview.
///
/// Renders clipping, content padding, scrollbar gutter, and (when explicit
/// viewport/content bounds overflow) a static scrollbar without registering in
/// [`crate::scroll_registry`] or consuming pointer wheel and keyboard events.
/// Intended for design-canvas previews, offline snapshots, and static visual
/// tests where an outer canvas or test harness owns pointer input.
pub fn scroll_view_static(content: View) -> ScrollViewBuilder {
    ScrollViewBuilder::new_static(content)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::Space;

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

    /// Lays a scroll view out in a 400×300 window and returns the child's
    /// laid-out width.
    fn child_width(axis: ScrollAxis, child: View) -> f32 {
        use lumina::ViewTree;
        let child_id = child.id();
        let view = scroll_view(child).axis(axis).fill().build();
        let root = View::new()
            .style(Style::new().column().width(400.0).height(300.0))
            .child(view);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        tree.get_bounds(child_id).expect("child laid out").width
    }

    /// A child that sets no width fills the viewport of a vertical scroller
    /// (full width in `Auto` on auto-hiding themes / `Overlay`, or minus the
    /// reserved scrollbar gutter in `Stable` mode): a lone caption or tab bar
    /// must not collapse the pane narrower than its panel.
    #[test]
    fn vertical_scroll_content_stretches_its_child() {
        let theme = ThemeContext::current_theme();
        let cfg = ScrollbarConfig::from_theme(&*theme);
        let gutter = cfg.width + cfg.padding * 2.0;
        let expected_default = if theme.scroll_view().auto_hide {
            400.0
        } else {
            400.0 - gutter
        };
        let caption = View::new().style(Style::new().height(20.0));
        assert_eq!(child_width(ScrollAxis::Vertical, caption), expected_default);

        // Explicit Stable mode reserves the trailing scrollbar lane.
        use lumina::ViewTree;
        let stable_caption = View::new().style(Style::new().height(20.0));
        let cid = stable_caption.id();
        let view = scroll_view(stable_caption)
            .axis(ScrollAxis::Vertical)
            .scrollbar_gutter(ScrollbarGutter::Stable)
            .fill()
            .build();
        let root = View::new()
            .style(Style::new().column().width(400.0).height(300.0))
            .child(view);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        assert_eq!(
            tree.get_bounds(cid).expect("laid out").width,
            400.0 - gutter
        );
    }

    /// A horizontal scroller keeps its child content-sized so a strip wider
    /// than the viewport overflows it instead of being squeezed into it.
    #[test]
    fn horizontal_scroll_content_still_overflows() {
        let chips = (0..5).map(|_| View::new().style(Style::new().width(200.0).height(20.0)));
        let strip = View::new()
            .style(Style::new().row().gap(Space::Sm))
            .children(chips);
        assert_eq!(
            child_width(ScrollAxis::Horizontal, strip),
            5.0 * 200.0 + 4.0 * 4.0
        );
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
        let view = crate::theme::with_dark_theme(|| scroll_view(content).build());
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

    /// The scrollbar paints over the viewport and must receive the pointer
    /// over it too: hit-testing walks siblings back to front and ignores
    /// z-index, so the bar has to come after the viewport. A track click
    /// lands the offset where the thumb would be centred and ticks leave it
    /// there.
    #[test]
    fn scrollbar_receives_the_pointer_over_the_viewport() {
        use lumina::api::events::{PointerEvent, PointerEventKind};
        use lumina::{InteractionContext, ViewTree};

        let controller = ScrollController::new(300.0, 10_000.0);
        let mut bar = controller.scrollbar_signal().get();
        bar.opacity = 1.0;
        controller.scrollbar_signal().set(bar);
        let content = View::new().style(Style::new().width(300.0).height(10_000.0));
        let view = scroll_view(content).controller(&controller).build();
        let root = View::new()
            .style(Style::new().width(300.0).height(300.0))
            .child(view);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(300.0, 300.0).expect("layout");

        let bar_id = tree.id_for_key("scrollbar").expect("scrollbar");
        assert_eq!(tree.interactive_view_at(296.0, 250.0), Some(bar_id));

        let mut ctx = InteractionContext::new();
        let down = PointerEvent::new(296.0, 250.0);
        assert!(tree.handle_pointer_event(&mut ctx, down, PointerEventKind::Down));
        let up = PointerEvent::new(296.0, 250.0);
        tree.handle_pointer_event(&mut ctx, up, PointerEventKind::Up);

        // Track 296px tall (2px padding), thumb 32px: the click centres the
        // thumb on y = 248, so it sits 232px into 264px of travel.
        let expected = 232.0 / 264.0 * 9_700.0;
        let offset = controller.offset();
        assert!(
            (offset - expected).abs() < 1.0,
            "offset {offset}, expected {expected}"
        );

        for _ in 0..30 {
            controller.tick(1.0 / 120.0);
        }
        assert!(
            (controller.offset() - offset).abs() < 0.01,
            "a jump is instant and stays"
        );
    }

    /// A bar rests in the tree so a screen reader can read the position from
    /// it at any time, and is transparent to the pointer while nobody can see
    /// it: the strip it occupies still belongs to the content beneath.
    #[test]
    fn a_faded_out_scrollbar_is_in_the_tree_and_out_of_the_pointers_way() {
        use lumina::api::events::{PointerEvent, PointerEventKind};
        use lumina::{InteractionContext, ViewTree};

        let controller = ScrollController::new(300.0, 10_000.0);
        assert_eq!(
            controller.scrollbar_signal().get_untracked().opacity,
            0.0,
            "a bar nobody has scrolled rests hidden"
        );
        let content = View::new().style(Style::new().width(300.0).height(10_000.0));
        let view = scroll_view(content).controller(&controller).build();
        let root = View::new()
            .style(Style::new().width(300.0).height(300.0))
            .child(view);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(300.0, 300.0).expect("layout");

        let bar_id = tree.id_for_key("scrollbar").expect("the bar is built");
        assert_ne!(
            tree.interactive_view_at(296.0, 250.0),
            Some(bar_id),
            "an invisible bar must not be the hit target"
        );

        let mut ctx = InteractionContext::new();
        let down = PointerEvent::new(296.0, 250.0);
        tree.handle_pointer_event(&mut ctx, down, PointerEventKind::Down);
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(296.0, 250.0),
            PointerEventKind::Up,
        );
        assert_eq!(
            controller.offset(),
            0.0,
            "a press on the strip is not a track click"
        );
    }

    fn find_by_key<'a>(view: &'a View, key: &str) -> Option<&'a View> {
        if view.get_key() == Some(key) {
            return Some(view);
        }
        view.child_views().iter().find_map(|c| find_by_key(c, key))
    }

    fn column_of(children: Vec<View>) -> lumina::ViewTree {
        use lumina::ViewTree;
        let root = View::new()
            .style(
                Style::new()
                    .column()
                    .gap(Space::Px(0.0))
                    .width(300.0)
                    .height(1000.0),
            )
            .children(children);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(300.0, 1000.0).expect("layout");
        tree
    }

    fn height_of(tree: &lumina::ViewTree, key: &str) -> f32 {
        tree.view_by_key(key).expect(key).1.height
    }

    #[test]
    fn filled_siblings_split_free_space_regardless_of_content() {
        let short = Signal::new(ScrollState::new());
        let long = Signal::new(ScrollState::new());
        let scroller = |sig: &Signal<ScrollState>, prefix: &str, content: f32| {
            scroll_view(View::new().style(Style::new().height(content)))
                .scroll(sig)
                .key_prefix(prefix)
                .fill()
                .build()
        };
        let tree = column_of(vec![
            scroller(&short, "fill-short", 200.0),
            scroller(&long, "fill-long", 5000.0),
        ]);
        let short_h = height_of(&tree, "fill-short-scroll-viewport");
        let long_h = height_of(&tree, "fill-long-scroll-viewport");
        assert!(
            (short_h - 500.0).abs() < 1.0 && (long_h - 500.0).abs() < 1.0,
            "fill is CSS `flex: 1`, basis zero: got {short_h} and {long_h}"
        );
    }

    #[test]
    fn a_measured_viewport_is_never_baked_into_the_style() {
        let scroll = Signal::new(ScrollState::new());
        let mut measured = scroll.get_untracked();
        measured.set_vertical_bounds(2000.0, 184.0);
        scroll.set(measured);

        let build = |explicit: Option<f32>| {
            let mut b = scroll_view(View::new().style(Style::new().height(2000.0)))
                .scroll(&scroll)
                .key_prefix("baked")
                .external_bounds();
            if let Some(px) = explicit {
                b = b.viewport_height(px);
            }
            column_of(vec![b.build()])
        };
        let key = "baked-scroll-viewport";
        let from_measurement = height_of(&build(None), key);
        assert!(
            (from_measurement - 1000.0).abs() < 1.0,
            "without an explicit viewport size, scroll_view fills its 1000 px parent \
             rather than baking the 184 px measurement into the style, got {from_measurement}"
        );
        let from_builder = height_of(&build(Some(184.0)), key);
        assert!((from_builder - 184.0).abs() < 1.0, "got {from_builder}");
    }

    #[test]
    fn a_scroll_signal_alone_gets_draggable_scrollbars_that_persist() {
        let scroll = Signal::new(ScrollState::new());
        let build = || {
            scroll_view(View::new().style(Style::new().height(2000.0)))
                .scroll(&scroll)
                .key_prefix("bare")
                .viewport_height(300.0)
                .content_height(2000.0)
                .build()
        };

        let _view = build();
        let first = crate::scroll_registry::scroll_container_controller("bare-scroll-viewport")
            .expect("registered");
        // The synthesized bar starts hidden, as a controller's does, and shows
        // on scroll activity; a rebuild then renders it.
        first.scrollbar_signal().update(|s| s.on_scroll_activity());

        let view = build();
        let bar = find_by_key(&view, "bare-scrollbar").expect("scrollbar rendered");
        let handlers = bar.handlers().expect("scrollbar has handlers");
        assert!(
            handlers.on_pointer_down.is_some() && handlers.on_pointer_move.is_some(),
            "a bar with only a scroll signal must still drag"
        );
        let second = crate::scroll_registry::scroll_container_controller("bare-scroll-viewport")
            .expect("registered");
        assert_eq!(
            first.scrollbar_signal().id(),
            second.scrollbar_signal().id(),
            "scrollbar fade and drag state survive a rebuild"
        );

        let other = Signal::new(ScrollState::new());
        let _view = scroll_view(View::new())
            .scroll(&other)
            .key_prefix("bare")
            .build();
        let third = crate::scroll_registry::scroll_container_controller("bare-scroll-viewport")
            .expect("registered");
        assert_ne!(
            first.scrollbar_signal().id(),
            third.scrollbar_signal().id(),
            "a different signal under the same key starts fresh"
        );
    }

    #[test]
    fn a_growing_child_of_scroll_content_is_bounded_by_the_viewport() {
        let scroll = Signal::new(ScrollState::new());
        let growing = View::new()
            .key("grows")
            .style(Style::new().flex_grow(1.0).min_height(0.0));
        let tree = column_of(vec![
            scroll_view(growing)
                .scroll(&scroll)
                .key_prefix("bounded")
                .viewport_height(300.0)
                .build(),
        ]);
        let h = height_of(&tree, "grows");
        assert!(
            (h - 300.0).abs() < 1.0,
            "content is at least one viewport tall, got {h}"
        );
    }

    /// The invariant this widget exists to keep: the auto-hide fade is a
    /// render-time channel, so the ~36 ticks it takes to fade a bar out cost
    /// no rebuilds at all. Only the two edges — the bar becoming clickable on
    /// scroll activity and stopping when it reaches zero — touch the tree.
    ///
    /// Before the fade moved to `drive_fades`, this cost 36: opacity was
    /// quantized to 1/16 steps for the build, and two raw reads of the same
    /// signal (`hovered`, `dragging`) then defeated the quantization.
    #[test]
    fn a_fade_costs_two_rebuilds_not_thirty_six() {
        use std::cell::Cell;
        use std::rc::Rc;

        let controller = ScrollController::new(300.0, 10_000.0);
        let runs = Rc::new(Cell::new(0u32));
        let _effect = lumina::Effect::new({
            let controller = controller.clone();
            let runs = runs.clone();
            move || {
                runs.set(runs.get() + 1);
                let content = View::new().style(Style::new().width(300.0).height(10_000.0));
                let _ = scroll_view(content).controller(&controller).build();
            }
        });

        // A wheel step's worth of activity brings the bar in.
        let mut bar = controller.scrollbar_signal().get();
        bar.on_scroll_activity();
        controller.scrollbar_signal().set(bar);
        let appeared = runs.get();

        for _ in 0..600 {
            controller.tick(1.0 / 120.0);
            if !controller.is_animating() {
                break;
            }
        }
        assert_eq!(
            controller.scrollbar_signal().get().opacity,
            0.0,
            "the bar faded all the way out"
        );
        assert_eq!(
            runs.get() - appeared,
            0,
            "scrollbar fade is isolated in its own component and must not rebuild scrolled content"
        );
        // Layout-driven bounds changes (window resize, content growth) must also
        // patch only the scrollbar overlay without rebuilding the caller's content.
        let mut bounds = controller.scroll_signal().get_untracked();
        bounds.set_bounds(300.0, 300.0, 10_000.0, 480.0);
        controller.scroll_signal().set(bounds);
        assert_eq!(
            runs.get(),
            appeared,
            "bounds updates must not rebuild scrolled content"
        );
    }

    /// A bar fading out must not change what `scroll_view` *is*. It used to:
    /// the `scroll-with-scrollbar` wrapper was built only when a bar was
    /// drawn, so the returned view's key — and the viewport's parent —
    /// flipped every time the bar finished fading.
    ///
    /// The bar itself is built either way, so a screen reader can read the
    /// scroll position from it at rest. What the fade changes is whether it
    /// answers the pointer.
    #[test]
    fn the_root_key_and_the_bar_both_survive_the_fade() {
        let built: Vec<_> = [1.0f32, 0.0]
            .iter()
            .map(|&opacity| {
                crate::widgets::reset_widget_keys();
                let controller = ScrollController::new(300.0, 10_000.0);
                let mut bar = controller.scrollbar_signal().get();
                bar.opacity = opacity;
                controller.scrollbar_signal().set(bar);
                let content = View::new().style(Style::new().width(300.0).height(10_000.0));
                let view = scroll_view(content).controller(&controller).build();
                let root_key = view.get_key().map(str::to_owned);
                let tree = lumina::ViewTree::new(
                    View::new()
                        .style(Style::new().width(300.0).height(300.0))
                        .child(view),
                )
                .expect("tree");
                let bar_id = tree
                    .id_for_key("scrollbar")
                    .expect("the bar is built whatever the fade says");
                let answers_pointer = tree
                    .get_style(bar_id)
                    .map(|s| s.pointer_events)
                    .expect("the bar has a style");
                (root_key, answers_pointer)
            })
            .collect();

        assert_eq!(built[0].0.as_deref(), Some("scroll-with-scrollbar"));
        assert_eq!(
            built[0].0, built[1].0,
            "the root key is the same either way"
        );
        assert!(built[0].1, "a visible bar answers the pointer");
        assert!(!built[1].1, "a faded-out one cannot be clicked");
    }

    /// The bar is built at full strength; the fade is applied on top of it at
    /// render time. A build that baked opacity into the colors would make
    /// `drive_fades` multiply it twice.
    #[test]
    fn the_built_bar_is_fully_opaque_whatever_the_fade_says() {
        let controller = ScrollController::new(300.0, 10_000.0);
        let mut bar = controller.scrollbar_signal().get();
        bar.opacity = 0.25;
        controller.scrollbar_signal().set(bar);
        let content = View::new().style(Style::new().width(300.0).height(10_000.0));
        let view = scroll_view(content)
            .controller(&controller)
            .scrollbar_config(ScrollbarConfig::light())
            .build();
        let tree = lumina::ViewTree::new(
            View::new()
                .style(Style::new().width(300.0).height(300.0))
                .child(view),
        )
        .expect("tree");

        let track_id = tree.id_for_key("scrollbar-track").expect("track");
        let alpha = tree.get_style(track_id).map(|s| s.background.alpha());
        assert_eq!(
            alpha,
            Some(ScrollbarConfig::light().track_color.alpha()),
            "the track carries its themed alpha, not a faded one"
        );
    }

    /// A scroll view's box must not change when a scrollbar joins it. The
    /// wrapper that hosts the bar sits between the viewport and the parent,
    /// and a scroll container zeroes its content's size contribution only
    /// along its own main axis — so an uncontained wrapper re-exposes the
    /// other axis and the content's full extent reaches the parent's flex
    /// solver, squeezing every sibling. A vertical scroller over 800px of
    /// content used to shrink a fixed 40px header beside it to 29px.
    #[test]
    fn the_scrollbar_wrapper_does_not_resize_its_siblings() {
        use lumina::{AlignItems, Overflow, ViewTree};

        for axis in [
            ScrollAxis::Vertical,
            ScrollAxis::Horizontal,
            ScrollAxis::Both,
        ] {
            let mut measured = Vec::new();
            for with_scrollbar in [false, true] {
                let controller =
                    ScrollController::both(280.0, 900.0, 300.0, 800.0).key_prefix("probe");
                let content = View::new().style(Style::new().width(900.0).height(800.0));
                let sv = scroll_view(content)
                    .fill()
                    .axis(axis)
                    .controller(&controller)
                    .show_scrollbar(with_scrollbar)
                    .build();
                let root = View::new()
                    .style(
                        Style::new()
                            .column()
                            .width(280.0)
                            .height(600.0)
                            .align(AlignItems::Stretch),
                    )
                    .children([
                        View::new().key("hdr").style(Style::new().height(40.0)),
                        View::new()
                            .key("pane")
                            .style(
                                Style::new()
                                    .column()
                                    .flex_grow(1.0)
                                    .min_height(0.0)
                                    .overflow(Overflow::Hidden),
                            )
                            .child(sv),
                    ]);
                let mut tree = ViewTree::new(root).expect("tree");
                tree.compute_layout(280.0, 600.0).expect("layout");
                let rect = |k: &str| tree.view_by_key(k).map(|(_, l)| (l.y, l.height));
                measured.push((
                    rect("hdr"),
                    rect("pane"),
                    rect("probe-scroll-with-scrollbar"),
                ));
            }
            assert_eq!(
                measured[0], measured[1],
                "{axis:?}: adding the scrollbar wrapper moved the layout"
            );
            assert_eq!(
                measured[0].0,
                Some((0.0, 40.0)),
                "{axis:?}: the fixed header keeps its height"
            );
        }
    }

    /// Tagging the `View` returned by `scroll_view(...).build()` with `.key(...)`
    /// is standard across Lumina widgets. Because the viewport sits inside an
    /// unconditional wrapper, `.key(...)` tags the wrapper and leaves the
    /// registered `{prefix}-scroll-viewport` intact — so `drive_bounds` still
    /// measures the viewport and content on the first frame even when the
    /// controller started at `(0.0, 0.0)` or scrollbars are hidden.
    #[test]
    fn keying_the_built_scroll_view_does_not_clobber_the_viewport_registration() {
        use lumina::InteractionContext;
        use lumina::ViewTree;
        use lumina::api::events::ScrollEvent;

        for (prefix, show_scrollbar) in [("keyed-bars", true), ("keyed-nobars", false)] {
            let controller = ScrollController::new(0.0, 0.0).key_prefix(prefix);
            let content = View::new().style(Style::new().width(300.0).height(1200.0));
            let sv = scroll_view(content)
                .controller(&controller)
                .show_scrollbar(show_scrollbar)
                .build()
                .key("caller-pane-key");
            let root = View::new()
                .style(Style::new().column().width(300.0).height(300.0))
                .child(sv);
            let mut tree = ViewTree::new(root).expect("tree");
            tree.compute_layout(300.0, 300.0).expect("layout");
            crate::scroll_registry::drive_bounds(&tree);

            assert!(
                tree.id_for_key("caller-pane-key").is_some(),
                "caller key preserved on wrapper ({prefix})"
            );
            assert!(
                tree.id_for_key(&format!("{prefix}-scroll-viewport"))
                    .is_some(),
                "internal viewport key preserved ({prefix})"
            );

            let state = controller.scroll_signal().get_untracked();
            assert!(
                (state.viewport_height() - 300.0).abs() < 1.0,
                "viewport_height measured ({prefix}): {}",
                state.viewport_height()
            );
            assert!(
                (state.content_height() - 1200.0).abs() < 1.0,
                "content_height measured ({prefix}): {}",
                state.content_height()
            );

            let mut ctx = InteractionContext::new();
            let consumed =
                tree.handle_scroll_event(&mut ctx, ScrollEvent::new(150.0, 150.0, 0.0, -2.0));
            assert!(consumed, "wheel event consumed ({prefix})");
            assert!(
                controller.offset() > 0.0,
                "offset advanced ({prefix}): {}",
                controller.offset()
            );
        }
    }

    /// The returned root key stays `{prefix}-scroll-with-scrollbar` before
    /// overflow is measured, after overflow is measured, and with scrollbars
    /// disabled — so the viewport never changes parent on its first layout.
    #[test]
    fn the_root_key_is_stable_before_and_after_overflow_is_measured() {
        let controller = ScrollController::new(0.0, 0.0).key_prefix("stable");
        let build = |show_scrollbar| {
            scroll_view(View::new().style(Style::new().width(300.0).height(1200.0)))
                .controller(&controller)
                .show_scrollbar(show_scrollbar)
                .build()
        };

        assert_eq!(
            build(true).get_key(),
            Some("stable-scroll-with-scrollbar"),
            "root key before measurement"
        );
        assert_eq!(
            build(false).get_key(),
            Some("stable-scroll-with-scrollbar"),
            "root key with scrollbars hidden"
        );

        controller.scroll_signal().update(|s| {
            s.set_vertical_bounds(1200.0, 300.0);
        });
        assert_eq!(
            build(true).get_key(),
            Some("stable-scroll-with-scrollbar"),
            "root key after overflow is measured"
        );
    }

    #[test]
    fn stable_gutter_keeps_viewport_and_scrollbar_disjoint() {
        use lumina::ViewTree;

        let controller = ScrollController::new(300.0, 1200.0).key_prefix("gutter");
        let mut bar = controller.scrollbar_signal().get();
        bar.opacity = 1.0;
        controller.scrollbar_signal().set(bar);

        let child = View::new()
            .key("gutter-child")
            .style(Style::new().width_percent(100.0).height(1200.0));
        let sv = scroll_view(child)
            .controller(&controller)
            .scrollbar_gutter(ScrollbarGutter::Stable)
            .build();
        let root = View::new()
            .style(Style::new().column().width(300.0).height(300.0))
            .child(sv);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(300.0, 300.0).expect("layout");

        let (_, wrapper) = tree
            .view_by_key("gutter-scroll-with-scrollbar")
            .expect("wrapper");
        let (_, viewport) = tree
            .view_by_key("gutter-scroll-viewport")
            .expect("viewport");
        let (_, bar_rect) = tree.view_by_key("gutter-scrollbar").expect("scrollbar");
        let (_, child_rect) = tree.view_by_key("gutter-child").expect("child");

        assert!(
            viewport.x + viewport.width <= bar_rect.x + 0.5,
            "viewport right ({}) must not overlap scrollbar left ({})",
            viewport.x + viewport.width,
            bar_rect.x
        );
        assert!(
            child_rect.x + child_rect.width <= bar_rect.x + 0.5,
            "full-width child right ({}) must not overlap scrollbar left ({})",
            child_rect.x + child_rect.width,
            bar_rect.x
        );
        assert!(
            (bar_rect.x + bar_rect.width - (wrapper.x + wrapper.width)).abs() < 0.5,
            "scrollbar right ({}) must sit flush at wrapper right ({})",
            bar_rect.x + bar_rect.width,
            wrapper.x + wrapper.width
        );
    }

    #[test]
    fn stable_gutter_reserves_both_axes_when_axis_is_both() {
        use lumina::ViewTree;

        let cfg = ScrollbarConfig::from_theme(&*ThemeContext::current_theme());
        let gutter = cfg.width + cfg.padding * 2.0;

        let controller = ScrollController::both(0.0, 0.0, 0.0, 0.0).key_prefix("both");
        let child = View::new().style(Style::new().width(800.0).height(800.0));
        let sv = scroll_view(child)
            .axis(ScrollAxis::Both)
            .controller(&controller)
            .scrollbar_gutter(ScrollbarGutter::Stable)
            .build();
        let root = View::new()
            .style(Style::new().column().width(300.0).height(200.0))
            .child(sv);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(300.0, 200.0).expect("layout");

        let (_, viewport) = tree.view_by_key("both-scroll-viewport").expect("viewport");
        assert!(
            (viewport.width - (300.0 - gutter)).abs() < 0.5,
            "expected viewport width {}, got {}",
            300.0 - gutter,
            viewport.width
        );
        assert!(
            (viewport.height - (200.0 - gutter)).abs() < 0.5,
            "expected viewport height {}, got {}",
            200.0 - gutter,
            viewport.height
        );
    }

    #[test]
    fn stable_both_edges_centers_viewport_and_aligns_bars() {
        use lumina::ViewTree;

        let cfg = ScrollbarConfig::from_theme(&*ThemeContext::current_theme());
        let gutter = cfg.width + cfg.padding * 2.0;

        // Vertical: viewport is inset symmetrically on left and right, disjoint from the bar.
        let v_ctrl = ScrollController::new(300.0, 1200.0).key_prefix("sym-v");
        let child = View::new()
            .key("sym-child")
            .style(Style::new().width(100.0).height(1200.0));
        let centered = View::new()
            .style(
                Style::new()
                    .column()
                    .width_percent(100.0)
                    .align(AlignItems::Center),
            )
            .child(child);
        let sv = scroll_view(centered)
            .controller(&v_ctrl)
            .scrollbar_gutter(ScrollbarGutter::StableBothEdges)
            .build();
        let root = View::new()
            .style(Style::new().column().width(400.0).height(300.0))
            .child(sv);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");

        let (_, viewport) = tree.view_by_key("sym-v-scroll-viewport").expect("viewport");
        let (_, bar) = tree.view_by_key("sym-v-scrollbar").expect("scrollbar");
        let (_, child_rect) = tree.view_by_key("sym-child").expect("child");
        assert!((viewport.x - gutter).abs() < 0.5, "leading gutter on left");
        assert!(
            (viewport.width - (400.0 - 2.0 * gutter)).abs() < 0.5,
            "viewport reserves gutter on both left and right"
        );
        assert!(
            viewport.x + viewport.width <= bar.x + 0.5,
            "viewport stays clear of vertical scrollbar"
        );
        assert!(
            (child_rect.x - 150.0).abs() < 0.5,
            "centered child lands dead-center in 400px window, got x={}",
            child_rect.x
        );

        // Both axes: leading gutters shift the tracks so they stay aligned with the viewport.
        let b_ctrl =
            ScrollController::both(300.0 - 2.0 * gutter, 800.0, 200.0 - 2.0 * gutter, 800.0)
                .key_prefix("sym-b");
        let content = View::new().style(Style::new().width(800.0).height(800.0));
        let sv_both = scroll_view(content)
            .axis(ScrollAxis::Both)
            .controller(&b_ctrl)
            .scrollbar_gutter(ScrollbarGutter::StableBothEdges)
            .fill()
            .build();
        let root_both = View::new()
            .style(Style::new().column().width(300.0).height(200.0))
            .child(sv_both);
        let mut tree_both = ViewTree::new(root_both).expect("tree");
        tree_both.compute_layout(300.0, 200.0).expect("layout");

        let (_, vp_b) = tree_both
            .view_by_key("sym-b-scroll-viewport")
            .expect("viewport");
        let (_, v_bar) = tree_both.view_by_key("sym-b-scrollbar").expect("v bar");
        let (_, h_bar) = tree_both.view_by_key("sym-b-scrollbar-h").expect("h bar");
        assert!((vp_b.x - gutter).abs() < 0.5 && (vp_b.y - gutter).abs() < 0.5);
        assert!(
            (v_bar.y - vp_b.y).abs() < 0.5,
            "vertical bar aligns with viewport top"
        );
        assert!(
            (h_bar.x - vp_b.x).abs() < 0.5,
            "horizontal bar aligns with viewport left"
        );
        assert!(
            (h_bar.width - vp_b.width).abs() < 0.5,
            "horizontal bar matches viewport width ({} vs {})",
            h_bar.width,
            vp_b.width
        );
    }

    #[test]
    fn auto_gutter_follows_effective_auto_hide_from_theme_and_controller() {
        use crate::theme::{FrostedTheme, VistaTheme};
        use lumina::{Direction, ViewTree};

        struct ThemeReset;
        impl Drop for ThemeReset {
            fn drop(&mut self) {
                ThemeContext::set_current(ThemeContext::system());
            }
        }
        let _guard = ThemeReset;

        let frosted = FrostedTheme::new();
        let frosted_cfg = ScrollbarConfig::from_theme(&frosted);
        let frosted_gutter = frosted_cfg.width + frosted_cfg.padding * 2.0;

        let vista = VistaTheme::new();
        let vista_cfg = ScrollbarConfig::from_theme(&vista);
        let vista_gutter = vista_cfg.width + vista_cfg.padding * 2.0;

        // 1. Overlay theme (Frosted, auto_hide: true): default Auto reserves zero gutter
        //    so centered cards land dead-center and full-width children fill edge-to-edge.
        ThemeContext::set_current(ThemeContext::new(frosted.clone(), frosted.clone()));
        let ctrl_overlay = ScrollController::new(400.0, 1200.0).key_prefix("auto-ov");
        let centered = View::new()
            .style(
                Style::new()
                    .column()
                    .width_percent(100.0)
                    .align(AlignItems::Center),
            )
            .child(
                View::new()
                    .key("auto-ov-card")
                    .style(Style::new().width(100.0).height(1200.0)),
            );
        let mut tree = ViewTree::new(
            View::new()
                .style(Style::new().column().width(400.0).height(300.0))
                .child(scroll_view(centered).controller(&ctrl_overlay).build()),
        )
        .expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let (_, vp) = tree
            .view_by_key("auto-ov-scroll-viewport")
            .expect("viewport");
        let (_, card) = tree.view_by_key("auto-ov-card").expect("card");
        assert!(
            (vp.width - 400.0).abs() < 0.5,
            "overlay theme default viewport should span full 400px, got {}",
            vp.width
        );
        assert!(
            (card.x - 150.0).abs() < 0.5,
            "overlay theme centered card must land dead-center at x=150, got {}",
            card.x
        );

        // 2. Explicit .theme(&vista) overrides ambient FrostedTheme auto_hide: true -> reserves gutter.
        let ctrl_explicit_theme = ScrollController::new(400.0, 1200.0).key_prefix("auto-et");
        let mut tree = ViewTree::new(
            View::new()
                .style(Style::new().column().width(400.0).height(300.0))
                .child(
                    scroll_view(
                        View::new().style(Style::new().width_percent(100.0).height(1200.0)),
                    )
                    .controller(&ctrl_explicit_theme)
                    .theme(&vista)
                    .build(),
                ),
        )
        .expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let (_, vp) = tree
            .view_by_key("auto-et-scroll-viewport")
            .expect("viewport");
        assert!(
            (vp.width - (400.0 - vista_gutter)).abs() < 0.5,
            "explicit persistent .theme() must reserve {vista_gutter}px, got viewport width {}",
            vp.width
        );

        // 3. Explicit controller.set_auto_hide(false) on FrostedTheme -> reserves Frosted gutter.
        let mut ctrl_always = ScrollController::new(400.0, 1200.0).key_prefix("auto-c0");
        ctrl_always.set_auto_hide(false);
        let mut tree = ViewTree::new(
            View::new()
                .style(Style::new().column().width(400.0).height(300.0))
                .child(
                    scroll_view(
                        View::new().style(Style::new().width_percent(100.0).height(1200.0)),
                    )
                    .controller(&ctrl_always)
                    .build(),
                ),
        )
        .expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let (_, vp) = tree
            .view_by_key("auto-c0-scroll-viewport")
            .expect("viewport");
        assert!(
            (vp.width - (400.0 - frosted_gutter)).abs() < 0.5,
            "controller.set_auto_hide(false) must reserve {frosted_gutter}px, got viewport width {}",
            vp.width
        );

        // 4. Persistent ambient theme (Vista, auto_hide: false): default Auto reserves trailing rail,
        //    and flips to the left edge under RTL.
        ThemeContext::set_current(ThemeContext::new(vista.clone(), vista.clone()));
        let ctrl_vista = ScrollController::new(400.0, 1200.0).key_prefix("auto-vis");
        let mut tree = ViewTree::new(
            View::new()
                .style(Style::new().column().width(400.0).height(300.0))
                .child(
                    scroll_view(
                        View::new().style(Style::new().width_percent(100.0).height(1200.0)),
                    )
                    .controller(&ctrl_vista)
                    .build(),
                ),
        )
        .expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let (_, vp) = tree
            .view_by_key("auto-vis-scroll-viewport")
            .expect("viewport");
        assert!(
            vp.x.abs() < 0.5 && (vp.width - (400.0 - vista_gutter)).abs() < 0.5,
            "persistent theme LTR must reserve {vista_gutter}px on right, got {:?}",
            vp
        );

        let ctrl_vista_rtl = ScrollController::new(400.0, 1200.0).key_prefix("auto-vis-rtl");
        let mut rtl_tree = ViewTree::new(
            View::new()
                .style(
                    Style::new()
                        .column()
                        .width(400.0)
                        .height(300.0)
                        .direction(Direction::Rtl),
                )
                .child(
                    scroll_view(
                        View::new().style(Style::new().width_percent(100.0).height(1200.0)),
                    )
                    .controller(&ctrl_vista_rtl)
                    .build(),
                ),
        )
        .expect("tree");
        rtl_tree.compute_layout(400.0, 300.0).expect("layout");
        let (_, vp_rtl) = rtl_tree
            .view_by_key("auto-vis-rtl-scroll-viewport")
            .expect("viewport");
        assert!(
            (vp_rtl.x - vista_gutter).abs() < 0.5
                && (vp_rtl.width - (400.0 - vista_gutter)).abs() < 0.5,
            "persistent theme RTL must reserve {vista_gutter}px on left, got {:?}",
            vp_rtl
        );

        // 5. Controller override set_auto_hide(true) on VistaTheme -> 0px overlay gutter.
        let mut ctrl_hide = ScrollController::new(400.0, 1200.0).key_prefix("auto-c1");
        ctrl_hide.set_auto_hide(true);
        let mut tree = ViewTree::new(
            View::new()
                .style(Style::new().column().width(400.0).height(300.0))
                .child(
                    scroll_view(
                        View::new().style(Style::new().width_percent(100.0).height(1200.0)),
                    )
                    .controller(&ctrl_hide)
                    .build(),
                ),
        )
        .expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let (_, vp) = tree
            .view_by_key("auto-c1-scroll-viewport")
            .expect("viewport");
        assert!(
            (vp.width - 400.0).abs() < 0.5,
            "controller.set_auto_hide(true) on Vista must use 0px overlay gutter, got {}",
            vp.width
        );

        // 6. Explicit ScrollbarGutter::Overlay on VistaTheme -> 0px inset.
        let ctrl_ov_exp = ScrollController::new(400.0, 1200.0).key_prefix("auto-ov-exp");
        let mut tree = ViewTree::new(
            View::new()
                .style(Style::new().column().width(400.0).height(300.0))
                .child(
                    scroll_view(
                        View::new().style(Style::new().width_percent(100.0).height(1200.0)),
                    )
                    .controller(&ctrl_ov_exp)
                    .scrollbar_gutter(ScrollbarGutter::Overlay)
                    .build(),
                ),
        )
        .expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let (_, vp) = tree
            .view_by_key("auto-ov-exp-scroll-viewport")
            .expect("viewport");
        assert!(
            (vp.width - 400.0).abs() < 0.5,
            "explicit Overlay on persistent theme must use 0px inset, got {}",
            vp.width
        );
    }

    #[test]
    fn scroll_view_defaults_to_ambient_theme_scrollbar_config() {
        use crate::theme::{FrostedTheme, ObsidianTheme, SolsticeTheme};

        // Solstice has scrollbar_width: 6.0 and transparent track — distinct
        // from ScrollbarConfig::light()'s hardcoded 8.0 / 0.1-alpha track.
        ThemeContext::set_current(ThemeContext::new(
            SolsticeTheme::new(),
            SolsticeTheme::new(),
        ));
        let expected = ScrollbarConfig::from_theme(&SolsticeTheme::new());
        let controller = ScrollController::new(300.0, 1200.0).key_prefix("ambient");
        let content = View::new().style(Style::new().height(1200.0));
        let sv = scroll_view(content).controller(&controller).build();
        let tree = lumina::ViewTree::new(
            View::new()
                .style(Style::new().column().width(300.0).height(300.0))
                .child(sv),
        )
        .expect("tree");

        let track_id = tree.id_for_key("ambient-scrollbar-track").expect("track");
        let track_bg = tree.get_style(track_id).map(|s| s.background);
        assert_eq!(
            track_bg,
            Some(expected.track_color),
            "default scroll_view should pick up ambient theme track_color"
        );
        let bar_id = tree.id_for_key("ambient-scrollbar").expect("bar");
        let bar_w = tree.get_style(bar_id).map(|s| s.width);
        assert_eq!(
            bar_w,
            Some(lumina::Dimension::Px(
                expected.width + expected.padding * 2.0
            )),
            "default scroll_view should pick up ambient theme scrollbar width"
        );
        // Restore default ambient context for other tests on this thread.
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));
    }

    #[test]
    fn scroll_view_stick_to_bottom_tracks_measured_and_explicit_growth() {
        use lumina::ViewTree;

        // Measured extent path: growing content pins on drive_bounds_and_sync,
        // and scrolling up unpins until the user returns to the bottom.
        let scroll = Signal::new(ScrollState::new());
        let build_measured = |content_h: f32| {
            let content = View::new().style(Style::new().width_percent(100.0).height(content_h));
            let sv = scroll_view(content)
                .scroll(&scroll)
                .key_prefix("sv-sticky")
                .stick_to_bottom(true)
                .build();
            let root = View::new()
                .style(Style::new().column().width(300.0).height(200.0))
                .child(sv);
            let mut tree = ViewTree::new(root).expect("tree");
            tree.compute_layout(300.0, 200.0).expect("layout");
            tree
        };

        let mut tree = build_measured(600.0);
        crate::scroll_registry::drive_bounds_and_sync(&mut tree);
        assert_eq!(scroll.get().offset(), 400.0);
        let viewport_id = tree
            .id_for_key("sv-sticky-scroll-viewport")
            .expect("viewport");
        assert_eq!(tree.scroll_offset(viewport_id), Some((0.0, -400.0)));

        // Scroll up -> unpinned while more content arrives.
        scroll.update(|s| s.scroll_to(100.0, false));
        let mut tree = build_measured(900.0);
        crate::scroll_registry::drive_bounds_and_sync(&mut tree);
        assert_eq!(scroll.get().offset(), 100.0);

        // Return to bottom (900 - 200 = 700) -> re-pinned on next growth.
        scroll.update(|s| s.scroll_to(700.0, false));
        let mut tree = build_measured(1100.0);
        crate::scroll_registry::drive_bounds_and_sync(&mut tree);
        assert_eq!(scroll.get().offset(), 900.0);

        // Explicit content_height path: pinning also works directly in build().
        let fixed_scroll = Signal::new(ScrollState::new());
        let _ = scroll_view(View::new())
            .scroll(&fixed_scroll)
            .key_prefix("sv-sticky-fixed")
            .viewport_height(200.0)
            .content_height(500.0)
            .stick_to_bottom(true)
            .build();
        assert_eq!(fixed_scroll.get().offset(), 300.0);

        let _ = scroll_view(View::new())
            .scroll(&fixed_scroll)
            .key_prefix("sv-sticky-fixed")
            .viewport_height(200.0)
            .content_height(750.0)
            .stick_to_bottom(true)
            .build();
        assert_eq!(fixed_scroll.get().offset(), 550.0);
    }

    #[test]
    fn key_prefix_before_controller_is_preserved() {
        let controller = ScrollController::new(0.0, 0.0);
        let view = scroll_view(View::new())
            .key_prefix("sidebar")
            .controller(&controller)
            .fill()
            .build();
        let mut tree = lumina::ViewTree::new(view).expect("build scroll view tree");
        tree.compute_layout(300.0, 400.0).expect("layout");
        assert!(
            tree.view_by_key("sidebar-scroll-viewport").is_some(),
            "builder key_prefix must not be overwritten by a controller with no prefix"
        );
        assert!(
            tree.view_by_key("scroll-viewport").is_none(),
            "default unprefixed viewport key must not appear when builder set key_prefix"
        );
    }

    #[test]
    fn content_padding_insets_content_inside_viewport_and_preserves_gutter() {
        let controller = ScrollController::new(0.0, 0.0);
        let cfg = ScrollbarConfig::default();
        let gutter = cfg.width + cfg.padding * 2.0;

        // Short content: padding insets the child inside the full-bleed viewport
        // without creating false vertical or horizontal scroll overflow.
        let short_child = View::new()
            .key("short-child")
            .style(Style::new().width_percent(100.0).height(100.0));
        let short_view = scroll_view(short_child)
            .key_prefix("pad-short")
            .controller(&controller)
            .scrollbar_config(cfg.clone())
            .scrollbar_gutter(ScrollbarGutter::Stable)
            .content_padding_edges(
                Space::Px(8.0),
                Space::Px(24.0),
                Space::Px(16.0),
                Space::Px(20.0),
            )
            .fill()
            .build();
        let mut tree = lumina::ViewTree::new(short_view).expect("short tree");
        tree.compute_layout(400.0, 300.0).expect("short layout");

        let (vp_id, vp_bounds) = tree.view_by_key("pad-short-scroll-viewport").expect("vp");
        let (_, child_bounds) = tree.view_by_key("short-child").expect("child");

        assert!(
            vp_bounds.x.abs() < 0.5 && vp_bounds.y.abs() < 0.5,
            "viewport clip stays flush at outer origin: {vp_bounds:?}"
        );
        assert!(
            (vp_bounds.width - (400.0 - gutter)).abs() < 0.5,
            "Stable gutter reservation must remain intact: vp={vp_bounds:?}, gutter={gutter}"
        );
        assert!(
            (child_bounds.x - 20.0).abs() < 0.5 && (child_bounds.y - 8.0).abs() < 0.5,
            "child must be inset by content_padding left/top: {child_bounds:?}"
        );
        assert!(
            (child_bounds.width - (vp_bounds.width - 20.0 - 24.0)).abs() < 0.5,
            "child width must respect horizontal content_padding: child={child_bounds:?}, vp={vp_bounds:?}"
        );
        let (_, short_content_h) = tree.content_size(vp_id).expect("short content_size");
        assert!(
            short_content_h <= 300.5,
            "short content + padding must not cause false vertical overflow: {short_content_h}"
        );

        // Tall content: measured vertical extent includes both top and bottom padding.
        let tall_child = View::new()
            .key("tall-child")
            .style(Style::new().width_percent(100.0).height(600.0));
        let tall_view = scroll_view(tall_child)
            .key_prefix("pad-tall")
            .controller(&controller)
            .scrollbar_gutter(ScrollbarGutter::Overlay)
            .content_padding_edges(
                Space::Px(12.0),
                Space::Px(24.0),
                Space::Px(28.0),
                Space::Px(24.0),
            )
            .fill()
            .build();
        let mut tall_tree = lumina::ViewTree::new(tall_view).expect("tall tree");
        tall_tree.compute_layout(400.0, 300.0).expect("tall layout");
        let (tall_vp_id, _) = tall_tree
            .view_by_key("pad-tall-scroll-viewport")
            .expect("tall vp");
        let (tall_w, tall_h) = tall_tree
            .content_size(tall_vp_id)
            .expect("tall content_size");
        assert!(
            (tall_w - 400.0).abs() < 0.5,
            "border-box content_padding must not create horizontal overflow: {tall_w}"
        );
        assert!(
            (tall_h - (600.0 + 12.0 + 28.0)).abs() < 0.5,
            "vertical scroll extent must include top + bottom content_padding: {tall_h}"
        );
    }

    #[test]
    fn nested_scroll_view_chrome_is_excluded_from_outer_scroll_cache() {
        use std::collections::HashSet;

        let outer_ctrl = ScrollController::new(300.0, 900.0).key_prefix("nested-outer");
        let inner_ctrl = ScrollController::new(140.0, 600.0).key_prefix("nested-inner");
        // Make inner scrollbar visible so its bar + thumb build.
        inner_ctrl
            .scrollbar_signal()
            .update(|s| s.on_scroll_activity());

        let inner_content = View::new().style(
            Style::new()
                .width_percent(100.0)
                .height(600.0)
                .background(Color::srgb(0.1, 0.1, 0.15)),
        );
        let inner = scroll_view(inner_content)
            .controller(&inner_ctrl)
            .overscroll(ScrollOverscroll::Glow)
            .viewport_height(140.0)
            .content_height(600.0)
            .cache_content(true)
            .build();

        let outer_content = View::new()
            .style(Style::new().column().width_percent(100.0).height(900.0))
            .children([
                View::new().style(Style::new().width_percent(100.0).height(40.0)),
                inner,
            ]);
        let outer = scroll_view(outer_content)
            .controller(&outer_ctrl)
            .viewport_height(300.0)
            .content_height(900.0)
            .cache_content(true)
            .build();

        assert!(find_by_key(&outer, "nested-inner-scroll-bars").is_some());
        assert!(find_by_key(&outer, "nested-inner-scroll-glow").is_some());

        let mut tree = lumina::ViewTree::new(outer).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        crate::component::sync_components(&tree);
        crate::scroll_registry::snap_offsets(&mut tree);
        crate::scroll_registry::drive_fades(&mut tree);

        // Scroll inner + drive thumb/fade and verify the inner scrollbar still
        // emits in the main pass (`scroll_container_key == None`) at z=10 when
        // both outer and inner cached containers are skipped.
        inner_ctrl.scroll_signal().update(|s| s.set_offset(180.0));
        crate::scroll_registry::snap_offsets(&mut tree);
        crate::scroll_registry::drive_fades(&mut tree);

        let interaction = lumina::InteractionContext::new();
        let cached: HashSet<String> = [
            "nested-outer-scroll-viewport",
            "nested-inner-scroll-viewport",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let scene = tree.generate_clipped_scene_with_cache(&interaction, 1.0, &cached);
        assert!(
            scene
                .quad_groups
                .iter()
                .any(|g| g.scroll_container_key.is_none()
                    && g.quads.iter().any(|q| (q.position[2] - 10.0).abs() < 1e-3)),
            "inner scrollbar must emit in main pass at z=10 even when outer and inner are cached"
        );

        // Triggering an isolated patch on `nested-inner-scroll-bars` (e.g. hover
        // state flip) must not advance `nested-outer-scroll-viewport`'s content epoch.
        let outer_epoch_before = tree.content_epoch_for_key("nested-outer-scroll-viewport");
        inner_ctrl.scrollbar_signal().update(|s| s.hovered = true);
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("partial update failed for {k}: {e:?}")
        });
        assert!(
            patched > 0,
            "inner scrollbar hover should patch its component"
        );
        assert_eq!(
            tree.content_epoch_for_key("nested-outer-scroll-viewport"),
            outer_epoch_before,
            "patching nested scrollbar chrome must not invalidate outer scroll RTT epoch"
        );
    }

    #[test]
    fn unprefixed_scroll_views_isolate_keys_across_scopes_and_siblings() {
        crate::widgets::reset_widget_keys();

        let s1 = Signal::new(ScrollState::new());
        let s2 = Signal::new(ScrollState::new());
        let s3 = Signal::new(ScrollState::new());

        let page_a = crate::component("nav-entry-1", {
            let s1 = s1.clone();
            move || scroll_view(View::new()).scroll(&s1).build()
        });
        let page_b = crate::component("nav-entry-2", {
            let s2 = s2.clone();
            let s3 = s3.clone();
            move || {
                View::new()
                    .child(scroll_view(View::new()).scroll(&s2).build())
                    .child(scroll_view(View::new()).scroll(&s3).build())
            }
        });

        let collect_viewports = |root: &View| -> Vec<String> {
            let mut out = Vec::new();
            let mut stack = vec![root];
            while let Some(v) = stack.pop() {
                if let Some(k) = v.get_key()
                    && k.ends_with("scroll-viewport")
                {
                    out.push(k.to_string());
                }
                stack.extend(v.child_views().iter());
            }
            out
        };

        let a_keys = collect_viewports(&page_a);
        let b_keys = collect_viewports(&page_b);
        assert_eq!(a_keys.len(), 1);
        assert_eq!(b_keys.len(), 2);
        assert_ne!(
            a_keys[0], "scroll-viewport",
            "component-scoped scroll view must not claim the global bare key"
        );
        assert!(
            a_keys[0].starts_with("nav-entry-1::"),
            "component-scoped scroll view must carry its component prefix, got {}",
            a_keys[0]
        );
        assert_ne!(a_keys[0], b_keys[0]);
        assert_ne!(a_keys[0], b_keys[1]);
        assert_ne!(
            b_keys[0], b_keys[1],
            "sibling unprefixed scroll views in the same scope must get distinct viewport keys"
        );
    }

    #[test]
    fn overscroll_glow_views_are_scoped_per_scroll_view_and_a11y_hidden() {
        crate::widgets::reset_widget_keys();

        let make_glowing_state = || {
            let mut s = ScrollState::new();
            s.set_vertical_bounds(1000.0, 200.0);
            s.set_overscroll_mode(lumina::OverscrollMode::Glow);
            // Overscroll past top edge (negative delta at offset 0) to activate top glow.
            s.apply_delta(-60.0, false, lumina::ScrollPhase::Unknown);
            assert!(s.glow_vertical().0 > 0.0, "expected active top glow");
            Signal::new(s)
        };

        let s1 = make_glowing_state();
        let s2 = make_glowing_state();

        let root = View::new()
            .child(
                scroll_view(View::new())
                    .scroll(&s1)
                    .overscroll(ScrollOverscroll::Glow)
                    .key_prefix("left-pane")
                    .build(),
            )
            .child(
                scroll_view(View::new())
                    .scroll(&s2)
                    .overscroll(ScrollOverscroll::Glow)
                    .key_prefix("right-pane")
                    .build(),
            );

        let mut glow_keys = Vec::new();
        let mut stack = vec![&root];
        while let Some(v) = stack.pop() {
            if let Some(k) = v.get_key()
                && k.ends_with("-scroll-glow-top")
            {
                assert!(
                    v.a11y().hidden,
                    "decorative overscroll glow view {k} should be a11y_hidden"
                );
                glow_keys.push(k.to_string());
            }
            stack.extend(v.child_views().iter());
        }
        glow_keys.sort();
        assert_eq!(
            glow_keys,
            vec!["left-pane-scroll-glow-top", "right-pane-scroll-glow-top"]
        );
    }

    #[test]
    fn bare_scroll_view_scrolls_on_wheel_and_keys_and_persists_across_rebuilds() {
        use lumina::api::events::{KeyEvent, ScrollEvent, ScrollPhase};
        use lumina::{InteractionContext, Key, Modifiers, ViewTree};

        let build = || {
            let content = View::new().style(Style::new().width(300.0).height(1200.0));
            scroll_view(content)
                .key_prefix("auto-wheel")
                .viewport_height(200.0)
                .content_height(1200.0)
                .build()
        };

        let view = build();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(300.0, 200.0).expect("layout");
        let mut ctx = InteractionContext::new();

        let wheel = ScrollEvent::new(150.0, 100.0, 0.0, -120.0).with_phase(ScrollPhase::Moved);
        assert!(
            tree.handle_scroll_event(&mut ctx, wheel),
            "bare scroll_view must consume wheel events without an explicit controller"
        );

        let sig_before =
            crate::scroll_registry::scroll_container_signal("auto-wheel-scroll-viewport")
                .expect("auto-managed scroll view registers in scroll_registry");
        let offset_after_wheel = sig_before.get_untracked().offset();
        assert!(
            offset_after_wheel > 0.0,
            "wheel scroll should advance offset, got {offset_after_wheel}"
        );

        // Keyboard PageDown scrolls the same auto-managed signal when focused.
        ctx.set_focused(Some("auto-wheel-scroll-viewport"));
        assert!(
            tree.handle_key_event(
                &mut ctx,
                KeyEvent::down(Key::PageDown, Modifiers::default()),
            ),
            "bare scroll_view must support keyboard scrolling"
        );
        let offset_after_key = sig_before.get_untracked().offset();
        assert!(
            offset_after_key > offset_after_wheel,
            "PageDown should advance offset past {offset_after_wheel}, got {offset_after_key}"
        );

        // Rebuilding the same bare scroll_view reuses its auto-managed controller
        // and preserves the offset across rebuilds.
        let _rebuilt = build();
        let sig_after =
            crate::scroll_registry::scroll_container_signal("auto-wheel-scroll-viewport")
                .expect("still registered");
        assert_eq!(
            sig_before.id(),
            sig_after.id(),
            "rebuild must reuse the same auto-managed scroll signal"
        );
        assert!(
            (sig_after.get_untracked().offset() - offset_after_key).abs() < 0.01,
            "scroll offset must survive rebuild"
        );
    }

    #[test]
    fn auto_managed_scroll_view_evicts_on_unmount_and_restarts_clean() {
        let content = View::new().style(Style::new().width(300.0).height(1200.0));
        let view = scroll_view(content)
            .key_prefix("auto-churn")
            .viewport_height(200.0)
            .content_height(1200.0)
            .build();
        let tree = lumina::ViewTree::new(view).expect("tree");
        crate::component::sync_components(&tree);

        let sig = crate::scroll_registry::scroll_container_signal("auto-churn-scroll-viewport")
            .expect("registered while mounted");
        sig.update(|s| s.set_offset(180.0));
        assert!((sig.get_untracked().offset() - 180.0).abs() < 0.01);

        // Unmount: syncing against a tree without the scroll view evicts it.
        let empty = lumina::ViewTree::new(View::new()).expect("empty tree");
        crate::component::sync_components(&empty);
        assert!(
            crate::scroll_registry::scroll_container_signal("auto-churn-scroll-viewport").is_none(),
            "unmounted auto-managed scroll view must be evicted from scroll_registry"
        );

        // Remounting starts with a fresh controller at offset 0.
        let _remounted = scroll_view(View::new().style(Style::new().width(300.0).height(1200.0)))
            .key_prefix("auto-churn")
            .viewport_height(200.0)
            .content_height(1200.0)
            .build();
        let fresh = crate::scroll_registry::scroll_container_signal("auto-churn-scroll-viewport")
            .expect("re-registered");
        assert_ne!(sig.id(), fresh.id());
        assert_eq!(fresh.get_untracked().offset(), 0.0);
    }

    #[test]
    fn auto_managed_scroll_view_never_hijacks_external_controller_and_resets_on_axis_change() {
        let external = ScrollController::new(200.0, 1000.0).key_prefix("auto-handoff");
        external.scroll_signal().update(|s| s.set_offset(250.0));
        let _controlled = scroll_view(View::new()).controller(&external).build();

        // Switching the same key_prefix to an uncontrolled scroll_view must not
        // reuse or mutate the caller-owned external controller.
        let _uncontrolled = scroll_view(View::new())
            .key_prefix("auto-handoff")
            .viewport_height(200.0)
            .content_height(1000.0)
            .build();
        let auto_sig =
            crate::scroll_registry::scroll_container_signal("auto-handoff-scroll-viewport")
                .expect("auto registered");
        assert_ne!(
            auto_sig.id(),
            external.scroll_signal().id(),
            "auto-managed scroll_view must never hijack a caller-owned controller"
        );
        assert_eq!(auto_sig.get_untracked().offset(), 0.0);
        auto_sig.update(|s| s.set_offset(90.0));
        assert_eq!(
            external.scroll_signal().get_untracked().offset(),
            250.0,
            "mutating the auto-managed signal must leave external controller untouched"
        );

        // Changing scroll axis on the same key_prefix creates a fresh controller
        // for the new axis instead of reusing the mismatched one.
        let _horizontal = scroll_view(View::new())
            .key_prefix("auto-handoff")
            .axis(ScrollAxis::Horizontal)
            .viewport_width(200.0)
            .content_width(1000.0)
            .build();
        let horiz =
            crate::scroll_registry::scroll_container_controller("auto-handoff-scroll-viewport")
                .expect("horizontal registered");
        assert_eq!(horiz.axis(), ScrollAxis::Horizontal);
        assert_ne!(horiz.scroll_signal().id(), auto_sig.id());
    }

    #[test]
    fn scroll_view_static_is_non_interactive_and_does_not_register() {
        use lumina::api::events::{ScrollEvent, ScrollPhase};
        use lumina::{InteractionContext, ViewTree};

        let content = View::new().style(Style::new().width(300.0).height(1200.0));
        let view = scroll_view_static(content)
            .key_prefix("static-preview")
            .viewport_height(200.0)
            .content_height(1200.0)
            .build();

        assert!(
            crate::scroll_registry::scroll_container_signal("static-preview-scroll-viewport")
                .is_none(),
            "scroll_view_static must not register in scroll_registry"
        );
        assert!(
            find_by_key(&view, "static-preview-scrollbar").is_some(),
            "scroll_view_static should still render its static scrollbar"
        );

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(300.0, 200.0).expect("layout");
        let mut ctx = InteractionContext::new();
        let wheel = ScrollEvent::new(150.0, 100.0, 0.0, -120.0).with_phase(ScrollPhase::Moved);
        assert!(
            !tree.handle_scroll_event(&mut ctx, wheel),
            "scroll_view_static must let wheel events propagate to outer canvases"
        );
    }
}
