//! Scrollbar visuals and state shared by every scroll container.
//!
//! [`ScrollbarState`] tracks visibility, fade timing, and drag state;
//! [`ScrollbarConfig`] carries the themed appearance; [`scrollbar_view`] and
//! [`scrollbar_view_horizontal`] render a scrollbar whose single parent view
//! handles all pointer input (the "unified controller" pattern).

use lumina::a11y::{Role, ScrollAxis as A11yScrollAxis};
use lumina::{Color, Computed, CursorStyle, EventResult, Position, Radius, Signal, Style, View};

use crate::scroll_registry::{BarFade, ThumbDrive};
use crate::theme::{Gloss, Theme};
use crate::widgets::scroll_controller::{ScrollAxis, ScrollState};

/// Joins an optional instance prefix onto a scrollbar part's key.
fn part_key(key_prefix: Option<&str>, part: &str) -> String {
    match key_prefix {
        Some(prefix) => format!("{prefix}-{part}"),
        None => part.to_owned(),
    }
}

// =============================================================================
// Scrollbar State
// =============================================================================

/// State for scrollbar visibility and animation.
///
/// Tracks hover state, visibility timing, and drag state for scrollbars.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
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

impl Default for ScrollbarState {
    /// A scrollbar nobody has scrolled yet, hidden.
    ///
    /// `time_since_activity` starts at infinity rather than zero, which is
    /// the difference between "has not been used" and "was just used". At
    /// zero every scrollbar in the window is inside its hide delay the
    /// moment it exists, so it fades itself in at launch, holds for a
    /// second, and fades out — announcing a control the user never touched,
    /// and holding the frame loop open at full rate for the ~1.7 seconds it
    /// takes. That is paid even by the scroll container the app runner
    /// registers for the window root, which draws no scrollbar at all.
    fn default() -> Self {
        Self {
            visible: false,
            opacity: 0.0,
            hovered: false,
            dragging: false,
            time_since_activity: f32::INFINITY,
            drag_start_y: 0.0,
            drag_start_x: 0.0,
            drag_start_offset: 0.0,
        }
    }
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

/// Everything a build needs from a scrollbar's state.
///
/// Deliberately excludes `opacity`, which the fade moves every tick: the
/// opacity reaches the screen through
/// [`drive_fades`](crate::scroll_registry::drive_fades) instead. What the fade
/// does decide here is `interactive` — a bar nobody can see must not hit-test
/// or claim the cursor — and that flips twice per fade rather than every tick.
#[derive(Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct BarBuildState {
    /// Whether the bar answers the pointer.
    ///
    /// A bar is in the tree whenever there is something to scroll, so a
    /// screen reader can read the position from it at any time; a faded-out
    /// one is transparent to the pointer instead of absent.
    pub interactive: bool,
    /// Whether the pointer is over the thumb.
    pub hovered: bool,
    /// Whether the thumb is being dragged.
    pub dragging: bool,
}

/// A scrollbar's state as the build reads it, through a change-only
/// [`Computed`](lumina::Computed): a fade re-runs the build only on the tick
/// the bar appears or disappears, not on each of the ~36 ticks in between.
/// Fully visible and idle without a signal.
pub fn bar_build_state(scrollbar: Option<&Signal<ScrollbarState>>) -> BarBuildState {
    let Some(scrollbar) = scrollbar else {
        return BarBuildState {
            interactive: true,
            hovered: false,
            dragging: false,
        };
    };
    Computed::new({
        let scrollbar = scrollbar.clone();
        move || {
            let bar = scrollbar.get();
            BarBuildState {
                interactive: bar.opacity > 0.001,
                hovered: bar.hovered,
                dragging: bar.dragging,
            }
        }
    })
    .get()
}

// =============================================================================
// Scrollbar Rendering
// =============================================================================

/// Configuration for scrollbar rendering.
#[derive(Debug, Clone)]
#[non_exhaustive]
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

crate::theme::impl_config_builders!(ScrollbarState, ScrollbarConfig);

/// One built scrollbar: the view, plus the two handles that let the app
/// runner move and fade it without a rebuild.
#[non_exhaustive]
pub struct ScrollbarParts {
    /// The scrollbar's container view, built fully opaque.
    pub view: View,
    /// How far to translate the thumb holder per unit of scroll.
    pub thumb: ThumbDrive,
    /// Which bar to fade, and on which axis.
    pub fade: BarFade,
}

/// Creates a vertical scrollbar View with drag support using the unified controller pattern.
///
/// The thumb is not placed by this function: it sits at the track start
/// inside a keyed holder, and the returned [`ThumbDrive`] tells the app runner
/// how far to translate that holder per unit of scroll. Register it on the
/// container's [`ScrollContainer`](crate::ScrollContainer) so the thumb moves
/// at render time, without a rebuild.
///
/// The bar is built fully opaque. Its fade is a render-time channel too —
/// the returned [`BarFade`], driven by
/// [`drive_fades`](crate::scroll_registry::drive_fades) — so auto-hide costs
/// no rebuild. `None` here means only that there is nothing to scroll.
///
/// # Unified Controller Pattern
///
/// Instead of splitting handlers across thumb and track views, a single parent
/// "controller" view handles all pointer events and uses simple math to determine
/// intent (drag thumb vs. click track). This eliminates hit-box conflicts where
/// the thumb accidentally blocks track clicks.
///
/// # Arguments
/// * `content_height` - Total height of scrollable content
/// * `viewport_height` - Height of the visible viewport
/// * `bar` - What the build reads of the bar's state ([`bar_build_state`])
/// * `config` - Scrollbar visual configuration
/// * `scroll_signal` - Optional signal for scroll state (enables dragging)
/// * `scrollbar_signal` - Optional signal for scrollbar state (enables dragging)
/// * `key_prefix` - Instance prefix for the scrollbar's keys, `None` for the bare names
pub fn scrollbar_view(
    content_height: f32,
    viewport_height: f32,
    bar: BarBuildState,
    config: &ScrollbarConfig,
    scroll_signal: Option<Signal<ScrollState>>,
    scrollbar_signal: Option<Signal<ScrollbarState>>,
    key_prefix: Option<&str>,
) -> Option<ScrollbarParts> {
    // Don't render if content fits in viewport
    let max_scroll = content_height - viewport_height;
    if max_scroll <= 0.0 {
        return None;
    }

    // Calculate thumb dimensions
    let visible_ratio = (viewport_height / content_height).min(1.0);
    let track_height = viewport_height - config.padding * 2.0;
    let thumb_height = (track_height * visible_ratio).max(config.min_thumb_height);
    let thumb_travel = track_height - thumb_height;

    let track_color = config.track_color;
    let thumb_color = if bar.hovered {
        config.thumb_hover_color
    } else {
        config.thumb_color
    };
    let track_gloss = config.track_gloss.clone();
    let thumb_gloss = if bar.hovered {
        config.thumb_hover_gloss.clone()
    } else {
        config.thumb_gloss.clone()
    };

    // === Visual-only children (no handlers, pointer_events disabled) ===

    // Track visual - background for the scrollbar
    // pointer_events_none() lets clicks pass through to parent
    let track_base = Style::new()
        .position(Position::Absolute)
        .inset_inline_end(config.padding)
        .top(config.padding)
        .width(config.width)
        .height(track_height)
        .corner_radius(Radius::Px(config.radius))
        .pointer_events_none();
    let track_visual = View::new()
        .key(part_key(key_prefix, "scrollbar-track"))
        .style(match &track_gloss {
            Some(gloss) => gloss.apply_horizontal(track_base),
            None => track_base.background(track_color),
        })
        .a11y_hidden(true);

    // Thumb visual inside its keyed holder. The holder rests at the track
    // start; the runner translates it to the scroll position each frame.
    // pointer_events_none() on both lets clicks pass through to parent.
    let thumb_base = Style::new()
        .width_percent(100.0)
        .height_percent(100.0)
        .corner_radius(Radius::Px(config.radius))
        .pointer_events_none();
    let thumb_visual = View::new().style(match &thumb_gloss {
        Some(gloss) => gloss.apply_horizontal(thumb_base),
        None => thumb_base.background(thumb_color),
    });
    let holder_key = part_key(key_prefix, "scrollbar-thumb");
    let thumb_holder = View::new()
        .key(holder_key.clone())
        .style(
            Style::new()
                .position(Position::Absolute)
                .inset_inline_end(config.padding)
                .top(config.padding)
                .width(config.width)
                .height(thumb_height)
                .pointer_events_none(),
        )
        // Track and thumb are how the bar looks; the bar is the one thing a
        // reader has any use for.
        .a11y_hidden(true)
        .child(thumb_visual);

    // === Unified Controller ===
    // The scrollbar container handles ALL events and uses math to determine intent.
    // Children have pointer_events_none() so events reach this parent controller.

    let cursor = if bar.dragging {
        CursorStyle::Grabbing
    } else if bar.hovered {
        CursorStyle::Grab
    } else {
        CursorStyle::Pointer
    };

    // Scrollbar container - handles all events, children are visual-only
    let mut scrollbar = View::new()
        .key(part_key(key_prefix, "scrollbar"))
        .style(
            Style::new()
                .position(Position::Absolute)
                .inset_inline_end(0.0)
                .top(0.0)
                .width(config.width + config.padding * 2.0)
                .height(viewport_height)
                .z_index(10.0)
                .cursor(cursor)
                // A bar nobody can see must not swallow a click meant for the
                // content beneath it, nor claim the cursor over it.
                .pointer_events(bar.interactive),
        )
        .children([track_visual, thumb_holder])
        .role(Role::ScrollBar)
        .label("Vertical scrollbar")
        // The range is the distance there is to scroll; the position comes
        // from the content's live offset when the tree is published, because
        // scrolling costs no rebuild and a number baked in here would never
        // move.
        .a11y_number(
            scroll_signal
                .as_ref()
                .map(|s| s.get_untracked().offset())
                .unwrap_or(0.0) as f64,
            0.0..=max_scroll as f64,
        )
        .a11y_scroll_position(
            part_key(key_prefix, "scroll-viewport"),
            A11yScrollAxis::Vertical,
        );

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

    Some(ScrollbarParts {
        view: scrollbar,
        thumb: ThumbDrive {
            holder_key,
            axis: ScrollAxis::Vertical,
            travel: thumb_travel,
        },
        fade: BarFade {
            bar_key: part_key(key_prefix, "scrollbar"),
            axis: ScrollAxis::Vertical,
        },
    })
}

/// Creates a horizontal scrollbar view with interactive drag support.
///
/// Uses the same unified controller pattern as the vertical scrollbar:
/// - Click on thumb: start drag with pointer capture
/// - Click on track: jump to position
/// - Drag: update scroll position based on drag delta
///
/// Built fully opaque, and faded at render time through the returned
/// [`BarFade`], exactly as [`scrollbar_view`] is.
// Horizontal counterpart to `scrollbar_view`; same parameter shape.
#[allow(clippy::too_many_arguments)]
pub fn scrollbar_view_horizontal(
    content_width: f32,
    viewport_width: f32,
    bar: BarBuildState,
    config: &ScrollbarConfig,
    scroll_signal: Option<Signal<ScrollState>>,
    scrollbar_signal: Option<Signal<ScrollbarState>>,
    key_prefix: Option<&str>,
) -> Option<ScrollbarParts> {
    // Don't show if content fits
    let max_scroll = content_width - viewport_width;
    if max_scroll <= 0.0 {
        return None;
    }

    // Calculate thumb size and position
    let visible_ratio = (viewport_width / content_width).min(1.0);
    let track_width = viewport_width - config.padding * 2.0;
    let thumb_width = (track_width * visible_ratio).max(config.min_thumb_height);
    let thumb_travel = track_width - thumb_width;

    let track_color = config.track_color;
    let thumb_color = if bar.hovered {
        config.thumb_hover_color
    } else {
        config.thumb_color
    };
    let track_gloss = config.track_gloss.clone();
    let thumb_gloss = if bar.hovered {
        config.thumb_hover_gloss.clone()
    } else {
        config.thumb_gloss.clone()
    };

    // === Visual-only children (pointer_events disabled) ===

    // Track visual
    let track_base = Style::new()
        .position(Position::Absolute)
        .bottom(config.padding)
        .left(config.padding)
        .height(config.width)
        .width(track_width)
        .corner_radius(Radius::Px(config.radius))
        .pointer_events_none();
    let track_visual = View::new()
        .key(part_key(key_prefix, "scrollbar-h-track"))
        .style(match &track_gloss {
            Some(gloss) => gloss.apply(track_base),
            None => track_base.background(track_color),
        })
        .a11y_hidden(true);

    // Thumb visual inside its keyed holder, translated by the runner.
    let thumb_base = Style::new()
        .width_percent(100.0)
        .height_percent(100.0)
        .corner_radius(Radius::Px(config.radius))
        .pointer_events_none();
    let thumb_visual = View::new().style(match &thumb_gloss {
        Some(gloss) => gloss.apply(thumb_base),
        None => thumb_base.background(thumb_color),
    });
    let holder_key = part_key(key_prefix, "scrollbar-h-thumb");
    let thumb_holder = View::new()
        .key(holder_key.clone())
        .style(
            Style::new()
                .position(Position::Absolute)
                .inset_inline_start(config.padding)
                .bottom(config.padding)
                .width(thumb_width)
                .height(config.width)
                .pointer_events_none(),
        )
        .a11y_hidden(true)
        .child(thumb_visual);

    // === Unified Controller ===
    // Like the vertical scrollbar, a single parent handles ALL events.

    let cursor = if bar.dragging {
        lumina::CursorStyle::Grabbing
    } else if bar.hovered {
        lumina::CursorStyle::Grab
    } else {
        lumina::CursorStyle::Pointer
    };

    let mut container = View::new()
        .key(part_key(key_prefix, "scrollbar-h"))
        .style(
            Style::new()
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .height(config.width + config.padding * 2.0)
                .z_index(10.0)
                .cursor(cursor)
                .pointer_events(bar.interactive),
        )
        .children([track_visual, thumb_holder])
        .role(Role::ScrollBar)
        .label("Horizontal scrollbar")
        .a11y_number(
            scroll_signal
                .as_ref()
                .map(|s| s.get_untracked().offset_x())
                .unwrap_or(0.0) as f64,
            0.0..=max_scroll as f64,
        )
        .a11y_scroll_position(
            part_key(key_prefix, "scroll-viewport"),
            A11yScrollAxis::Horizontal,
        );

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

            // Calculate current thumb position from scroll state.
            // In RTL the thumb rests at the right end of the track (offset 0)
            // and travels leftward as offset increases.
            let scroll_state_now = scroll_for_down.get();
            let is_rtl = scroll_state_now.direction().is_rtl();
            let current_offset = scroll_state_now.offset_x();
            let current_ratio = (current_offset / max_scroll).clamp(0.0, 1.0);
            let current_thumb_x = if is_rtl {
                (1.0 - current_ratio) * thumb_travel
            } else {
                current_ratio * thumb_travel
            };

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

                let physical_ratio = if thumb_travel > 0.0 {
                    clamped_thumb_left / thumb_travel
                } else {
                    0.0
                };
                let new_ratio = if is_rtl {
                    1.0 - physical_ratio
                } else {
                    physical_ratio
                };
                let target_offset = (new_ratio * max_scroll).clamp(0.0, max_scroll);

                let mut scroll_state = scroll_state_now;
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
            let scroll_state_now = scroll_for_move.get();
            let is_rtl = scroll_state_now.direction().is_rtl();

            if scrollbar_state.dragging {
                // Update scroll position based on drag delta (dragging left increases
                // logical inline offset in RTL).
                let drag_delta = event.local_x - scrollbar_state.drag_start_x;
                let sign = if is_rtl { -1.0 } else { 1.0 };
                let scroll_delta = if thumb_travel > 0.0 {
                    sign * (drag_delta / thumb_travel * max_scroll)
                } else {
                    0.0
                };

                let new_offset =
                    (scrollbar_state.drag_start_offset + scroll_delta).clamp(0.0, max_scroll);
                let mut scroll_state = scroll_state_now;
                scroll_state.set_offset_x(new_offset);
                scroll_for_move.set(scroll_state);

                return EventResult::Consume;
            }

            // Update hover state based on whether pointer is over thumb
            let click_x = event.local_x - padding;
            let current_offset = scroll_state_now.offset_x();
            let current_ratio = (current_offset / max_scroll).clamp(0.0, 1.0);
            let current_thumb_x = if is_rtl {
                (1.0 - current_ratio) * thumb_travel
            } else {
                current_ratio * thumb_travel
            };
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

    Some(ScrollbarParts {
        view: container,
        thumb: ThumbDrive {
            holder_key,
            axis: ScrollAxis::Horizontal,
            travel: thumb_travel,
        },
        fade: BarFade {
            bar_key: part_key(key_prefix, "scrollbar-h"),
            axis: ScrollAxis::Horizontal,
        },
    })
}
