//! Managed scroll state: axis configuration and [`ScrollController`].
//!
//! The physics live in [`lumina::Scroller`]; this module is the widget-side
//! owner of one scroller plus its scrollbar signals, ticking both and
//! detecting when a manual render loop needs a rebuild.

use lumina::Signal;

use crate::theme::{ScrollOverscroll, ThemeContext};
use crate::widgets::scrollbar::ScrollbarState;

/// Default scroll sensitivity.
pub const DEFAULT_SCROLL_SENSITIVITY: f32 = 40.0;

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

/// The physics unit of one scroll container: the Scroller signal, both
/// scrollbar signals, the axis, and the fade knobs.
///
/// Under the app runner a controller needs no wiring: the container that
/// binds it registers it (see [`crate::scroll_registry`]) and the runner ticks
/// physics and fades every frame. A headless or custom loop calls
/// [`tick`](Self::tick) itself.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::ScrollController;
///
/// // Create vertical scroll controller
/// let scroll = ScrollController::new(400.0, 1200.0);
///
/// // Or horizontal scroll controller
/// let hscroll = ScrollController::horizontal(600.0, 2000.0);
///
/// // Or both axes
/// let scroll2d = ScrollController::both(600.0, 2000.0, 400.0, 1200.0);
///
/// let ui = scroll_view(content).controller(&scroll).build();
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
    /// of the default `"scroll-content"`.
    key_prefix: Option<String>,
    /// Viewport width in pixels
    viewport_width: f32,
    /// Viewport height in pixels
    viewport_height: f32,
    /// Content width in pixels
    content_width: f32,
    /// Content height in pixels
    content_height: f32,
    /// User override for auto-hide. `None` means follow the ambient theme's
    /// `ScrollViewTheme::auto_hide`; `Some(v)` is an explicit caller choice.
    auto_hide_override: Option<bool>,
    /// Delay before scrollbar starts fading (seconds)
    hide_delay: f32,
    /// User override for fade duration. `None` means follow the ambient theme's
    /// `ScrollViewTheme::fade_duration`; `Some(v)` is an explicit caller choice.
    fade_duration_override: Option<f32>,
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
            auto_hide_override: None,
            hide_delay: 1.0,
            fade_duration_override: None,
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
            auto_hide_override: None,
            hide_delay: 1.0,
            fade_duration_override: None,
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
            auto_hide_override: None,
            hide_delay: 1.0,
            fade_duration_override: None,
        }
    }

    /// A controller around signals a widget already holds — a `scroll_view`
    /// bound with `.scroll(&signal)`, or the runner's root scroll. Scrollbar
    /// signals not supplied are created fresh; the bounds the signal carries
    /// are left as they are, and no viewport or content size counts as
    /// configured — the runner measures them.
    pub fn from_signals(
        scroll: &Signal<ScrollState>,
        scrollbar: Option<&Signal<ScrollbarState>>,
        scrollbar_h: Option<&Signal<ScrollbarState>>,
        axis: ScrollAxis,
    ) -> Self {
        Self {
            scroll: scroll.clone(),
            scrollbar: scrollbar
                .cloned()
                .unwrap_or_else(|| Signal::new(ScrollbarState::new())),
            scrollbar_h: scrollbar_h
                .cloned()
                .unwrap_or_else(|| Signal::new(ScrollbarState::new())),
            axis,
            key_prefix: None,
            viewport_width: 0.0,
            viewport_height: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            auto_hide_override: None,
            hide_delay: 1.0,
            fade_duration_override: None,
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
    /// [`ScrollViewBuilder::controller`](crate::widgets::ScrollViewBuilder::controller).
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
        }
    }

    /// Sets the viewport width.
    pub fn set_viewport_width(&mut self, width: f32) {
        if (self.viewport_width - width).abs() > 0.5 {
            self.viewport_width = width;
            let mut state = self.scroll.get();
            state.set_horizontal_bounds(state.content_width(), width);
            self.scroll.set(state);
        }
    }

    /// Sets the content height.
    pub fn set_content_height(&mut self, height: f32) {
        if (self.content_height - height).abs() > 0.5 {
            self.content_height = height;
            let mut state = self.scroll.get();
            state.set_vertical_bounds(height, state.viewport_height());
            self.scroll.set(state);
        }
    }

    /// Sets the content width.
    pub fn set_content_width(&mut self, width: f32) {
        if (self.content_width - width).abs() > 0.5 {
            self.content_width = width;
            let mut state = self.scroll.get();
            state.set_horizontal_bounds(width, state.viewport_width());
            self.scroll.set(state);
        }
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

    /// Returns the explicit auto-hide override if one was set via
    /// [`set_auto_hide`](Self::set_auto_hide), or `None` when following the theme.
    pub(crate) fn auto_hide_override(&self) -> Option<bool> {
        self.auto_hide_override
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
    }

    /// Scrolls to ensure the item at the given index is visible, with smooth animation.
    ///
    /// Uses spring physics for a smooth scroll transition.
    pub fn scroll_to_item_animated(&mut self, index: usize, item_height: f32) {
        let mut state = self.scroll.get();
        state.scroll_to_item_ex(index, item_height, self.viewport_height, true);
        self.scroll.set(state);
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
    }

    /// Scrolls to an arbitrary horizontal offset, optionally with animation.
    ///
    /// When `animated` is true, uses spring physics for a smooth transition.
    /// The target is clamped to valid scroll bounds.
    pub fn scroll_to_x(&mut self, x: f32, animated: bool) {
        let mut state = self.scroll.get();
        state.scroll_to_x(x, animated);
        self.scroll.set(state);
    }

    /// Scrolls to an arbitrary 2D offset, optionally with animation.
    ///
    /// Both axes animate independently when `animated` is true.
    pub fn scroll_to_xy(&mut self, x: f32, y: f32, animated: bool) {
        let mut state = self.scroll.get();
        state.scroll_to_xy(x, y, animated);
        self.scroll.set(state);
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

    /// Whether the next tick has work: the Scroller is not at rest, or a
    /// scrollbar is visible and due to fade under auto-hide (the fade timer
    /// only advances when ticked). A loop that wakes only for work keeps
    /// ticking while this holds.
    pub fn is_animating(&self) -> bool {
        if !self.scroll.get_untracked().is_at_rest() {
            return true;
        }
        if !self.auto_hide() {
            return false;
        }
        let fading = |bar: &Signal<ScrollbarState>| {
            let bar = bar.get_untracked();
            bar.opacity > 0.0 && !bar.hovered && !bar.dragging
        };
        match self.axis {
            ScrollAxis::Vertical => fading(&self.scrollbar),
            ScrollAxis::Horizontal => fading(&self.scrollbar_h),
            ScrollAxis::Both => fading(&self.scrollbar) || fading(&self.scrollbar_h),
        }
    }

    /// Returns true if either scrollbar is being dragged.
    pub fn is_dragging(&self) -> bool {
        self.scrollbar.get().dragging || self.scrollbar_h.get().dragging
    }

    /// Advances scroll physics and scrollbar fading by `dt` seconds.
    ///
    /// The app runner calls this for every registered container inside its
    /// fixed-rate tick loop; an app under the runner must not call it too, or
    /// the scroll integrates twice per tick. Headless and custom loops call it
    /// at their physics rate.
    pub fn tick(&self, dt: f32) {
        let mut scroll = self.scroll.get_untracked();

        let old_offset = scroll.offset();
        let old_offset_x = scroll.offset_x();
        let old_velocity = scroll.velocity();
        let old_velocity_x = scroll.velocity_x();
        let old_glow_v = scroll.glow_vertical();
        let old_glow_h = scroll.glow_horizontal();

        // Advance physics. The Scroller ticks both axes from its stored bounds
        // (set by the constructor, the registry driver, or the setters); an axis with no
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
    }

    /// Returns viewport height (from shared scroll state).
    pub fn viewport_height(&self) -> f32 {
        self.scroll.get().viewport_height()
    }

    /// The viewport height the controller was built or configured with, or
    /// zero when the runner measures it. Unlike [`viewport_height`](Self::viewport_height)
    /// this never reflects a measurement, so a `scroll_view` can size itself
    /// from it without feeding layout back into layout.
    pub fn configured_viewport_height(&self) -> f32 {
        self.viewport_height
    }

    /// The configured viewport width; see [`configured_viewport_height`](Self::configured_viewport_height).
    pub fn configured_viewport_width(&self) -> f32 {
        self.viewport_width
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

#[cfg(test)]
mod tests {
    /// A scroll container nobody has touched must not report itself as
    /// animating. `is_animating` is ORed into the runner's animations-active
    /// input, so a controller that never settles holds the frame loop open at
    /// full rate — including the one the app runner registers for the window
    /// root, which draws no scrollbar at all and used to cost every app about
    /// 1800 frames at launch.
    #[test]
    fn a_controller_nobody_has_scrolled_is_not_animating() {
        let controller = ScrollController::new(0.0, 0.0);
        assert!(!controller.is_animating());

        // And stays that way however long the loop ticks it.
        for _ in 0..600 {
            controller.tick(1.0 / 120.0);
        }
        assert!(!controller.is_animating());
        assert_eq!(controller.scrollbar_signal().get_untracked().opacity, 0.0);
    }

    /// Scrolling still brings the scrollbar up and lets it fade back out.
    #[test]
    fn scroll_activity_shows_the_scrollbar_then_hides_it() {
        let controller = ScrollController::new(2000.0, 400.0);
        controller
            .scrollbar_signal()
            .update(|bar| bar.on_scroll_activity());
        assert!(controller.is_animating());

        // Past the hide delay and the fade that follows it.
        for _ in 0..600 {
            controller.tick(1.0 / 120.0);
        }
        assert_eq!(controller.scrollbar_signal().get_untracked().opacity, 0.0);
        assert!(!controller.is_animating());
    }

    use super::*;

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
        let controller = ScrollController::new(200.0, 1000.0);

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
