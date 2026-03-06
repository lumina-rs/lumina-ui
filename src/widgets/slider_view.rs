//! View-based slider widget for numeric value selection.
//!
//! The slider handles pointer events internally — click anywhere on the track
//! to seek, or drag the thumb to scrub. Thumb appearance changes based on
//! interaction state as defined by the theme (e.g., macOS glass-on-press).
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::slider;
//! use lumina::Signal;
//!
//! let volume = Signal::new(50.0_f32);
//!
//! let view = slider(&volume)
//!     .range(0.0, 100.0)
//!     .build();
//! ```

use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, PointerEvent, Position, Signal,
    Style, StyleOverride, Transition, View,
};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{
    FrostedTheme, InteractionStates, ObsidianTheme, Theme, ThumbMaterial, ThumbVisuals,
};

// =============================================================================
// Theme Data (deferred resolution)
// =============================================================================

#[derive(Debug, Clone)]
struct SliderThemeData {
    track_height: f32,
    track_radius: f32,
    track_bg: Color,
    track_fill: Color,
    thumb_states: InteractionStates<ThumbVisuals>,
    focus_ring_color: Color,
    focus_ring_width: f32,
    focus_ring_offset: f32,
}

impl SliderThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let slider = theme.slider();
        let focus = theme.focus_ring();

        Self {
            track_height: slider.track_height,
            track_radius: slider.track_radius,
            track_bg: slider.track_background.unwrap_or(colors.border),
            track_fill: slider.track_fill.unwrap_or(colors.primary),
            thumb_states: slider.thumb.clone(),
            focus_ring_color: focus.color,
            focus_ring_width: focus.width,
            focus_ring_offset: focus.offset,
        }
    }
}

// =============================================================================
// Helpers
// =============================================================================

/// Normalize a value to 0.0..1.0 within a range.
fn normalize(value: f32, min: f32, max: f32) -> f32 {
    if (max - min).abs() < f32::EPSILON {
        0.0
    } else {
        ((value - min) / (max - min)).clamp(0.0, 1.0)
    }
}

/// Linear interpolation between two f32 values.
#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Linear interpolation between two colors.
#[inline]
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: lerp(a.r, b.r, t),
        g: lerp(a.g, b.g, t),
        b: lerp(a.b, b.b, t),
        a: lerp(a.a, b.a, t),
    }
}

/// Convert a local_x position within the slider container to a value.
fn value_from_pointer(local_x: f32, view_width: f32, thumb_radius: f32, min: f32, max: f32, step: f32) -> f32 {
    // Track spans from thumb_radius to (view_width - thumb_radius)
    let track_start = thumb_radius;
    let track_end = view_width - thumb_radius;
    let track_width = track_end - track_start;

    if track_width <= 0.0 {
        return min;
    }

    let norm = ((local_x - track_start) / track_width).clamp(0.0, 1.0);
    let mut val = min + norm * (max - min);

    if step > 0.0 {
        val = ((val - min) / step).round() * step + min;
    }

    val.clamp(min, max)
}

// =============================================================================
// Slider Builder
// =============================================================================

/// A slider builder that creates an interactive `View` when finalized.
///
/// The slider handles pointer drag internally and updates the bound
/// `Signal<f32>` in real time.
pub struct Slider {
    value: Signal<f32>,
    min: f32,
    max: f32,
    step: f32,
    hovered: bool,
    pressed: bool,
    disabled: bool,
    focused: bool,
    press_progress: Option<f32>,
    on_change: Option<Box<dyn Fn(f32) + 'static>>,
    theme_data: SliderThemeData,
    key: String,
}

impl Slider {
    fn new(value: &Signal<f32>) -> Self {
        Self {
            value: value.clone(),
            min: 0.0,
            max: 100.0,
            step: 0.0,
            hovered: false,
            pressed: false,
            disabled: false,
            focused: false,
            press_progress: None,
            on_change: None,
            theme_data: SliderThemeData::from_theme(&FrostedTheme::new()),
            key: String::from("slider"),
        }
    }

    /// Sets the theme for this slider.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = SliderThemeData::from_theme(theme);
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.theme_data = SliderThemeData::from_theme(&ObsidianTheme::new());
        self
    }

    /// Sets the value range (default: 0.0 to 100.0).
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// Sets the step size (0 = continuous).
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Sets a stable key for this slider (required for drag across rebuilds).
    ///
    /// Each slider in the UI should have a unique, stable key so that
    /// pointer capture is preserved when the view tree is rebuilt during drag.
    pub fn key(mut self, key: &str) -> Self {
        self.key = key.to_owned();
        self
    }

    /// Sets the hovered state (affects thumb visuals).
    ///
    /// In a reactive app, query `InteractionContext::hovered()` and compare
    /// against this slider's key to determine hover state.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Sets the pressed/dragging state (affects thumb visuals).
    ///
    /// In a reactive app, query `InteractionContext::is_pressed(key)` to
    /// determine pressed state across view tree rebuilds.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the focused state (for focus ring visibility).
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets the press animation progress (0.0 = idle, 1.0 = fully pressed).
    ///
    /// When set, the thumb visuals are smoothly interpolated between idle and
    /// pressed states. Read this from `InteractionContext::get_animation(key)`'s
    /// pressed spring position for spring-based animation.
    ///
    /// If not set, the thumb snaps instantly based on the `pressed` bool.
    pub fn press_progress(mut self, progress: f32) -> Self {
        self.press_progress = Some(progress.clamp(0.0, 1.0));
        self
    }

    /// Registers a callback invoked when the value changes.
    pub fn on_change<F: Fn(f32) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Builds the slider `View` with pointer event handlers.
    pub fn build(self) -> View {
        let td = self.theme_data;
        let value_signal = self.value;
        let min = self.min;
        let max = self.max;
        let step = self.step;
        let disabled = self.disabled;
        let focused = self.focused;
        let key = self.key;

        let is_hovered = self.hovered;
        let is_pressed = self.pressed;

        let current_value = value_signal.get_untracked();
        let norm = normalize(current_value, min, max);

        // Compute effective thumb visual properties.
        // When press_progress is set, interpolate between idle and pressed for
        // smooth spring-animated transitions. Otherwise, snap to resolved state.
        let idle_thumb = &td.thumb_states.idle;
        let (thumb_size, thumb_bg, thumb_border_w, thumb_border_c,
             thumb_shadow_s, thumb_shadow_c, thumb_shadow_o, thumb_blur) =
            if let Some(t) = self.press_progress {
                let pressed = td.thumb_states.pressed.as_ref().unwrap_or(idle_thumb);
                let size = lerp(idle_thumb.size, pressed.size, t);
                let (idle_blur, idle_bg) = match idle_thumb.material {
                    ThumbMaterial::Glass { blur_radius, tint } => (blur_radius, tint),
                    ThumbMaterial::Solid => (0.0, idle_thumb.color),
                };
                let (pressed_blur, pressed_bg) = match pressed.material {
                    ThumbMaterial::Glass { blur_radius, tint } => (blur_radius, tint),
                    ThumbMaterial::Solid => (0.0, pressed.color),
                };
                (
                    size,
                    lerp_color(idle_bg, pressed_bg, t),
                    lerp(idle_thumb.border_width, pressed.border_width, t),
                    lerp_color(idle_thumb.border_color, pressed.border_color, t),
                    lerp(idle_thumb.shadow_softness, pressed.shadow_softness, t),
                    lerp_color(idle_thumb.shadow_color, pressed.shadow_color, t),
                    [lerp(idle_thumb.shadow_offset[0], pressed.shadow_offset[0], t),
                     lerp(idle_thumb.shadow_offset[1], pressed.shadow_offset[1], t)],
                    lerp(idle_blur, pressed_blur, t),
                )
            } else {
                let thumb = td.thumb_states.resolve(is_hovered, is_pressed, disabled, focused);
                let (blur, bg) = match thumb.material {
                    ThumbMaterial::Glass { blur_radius, tint } => (blur_radius, tint),
                    ThumbMaterial::Solid => (0.0, thumb.color),
                };
                (thumb.size, bg, thumb.border_width, thumb.border_color,
                 thumb.shadow_softness, thumb.shadow_color, thumb.shadow_offset, blur)
            };
        let thumb_radius = idle_thumb.size / 2.0;

        // When focused, the container must be tall enough for the focus ring
        // so it isn't clipped by compositor bounds.
        let min_visual_size = if focused && !disabled {
            idle_thumb.size + td.focus_ring_offset * 2.0 + td.focus_ring_width * 2.0
        } else {
            idle_thumb.size
        };
        let container_height = td.track_height.max(min_visual_size);

        let cursor = if disabled {
            CursorStyle::Default
        } else if is_pressed {
            CursorStyle::Grabbing
        } else {
            CursorStyle::Pointer
        };

        let container_style = Style::new()
            .width_percent(100.0)
            .height(container_height)
            .position(Position::Relative)
            .cursor(cursor);

        // Track background
        let track_y = (container_height - td.track_height) / 2.0;

        let track_wrapper = Style::new()
            .position(Position::Absolute)
            .top(track_y)
            .left(0.0)
            .right(0.0)
            .height(td.track_height)
            .padding_edges(0.0, thumb_radius, 0.0, thumb_radius)
            .pointer_events(false);

        let track_inner_bg = Style::new()
            .width_percent(100.0)
            .height(td.track_height)
            .background(td.track_bg)
            .corner_radius(td.track_radius)
            .pointer_events(false);

        let track_bg = View::new()
            .style(track_wrapper.clone())
            .child(View::new().style(track_inner_bg));

        // Track fill
        let fill_color = if disabled {
            td.track_fill.with_alpha(td.track_fill.a * 0.4)
        } else {
            td.track_fill
        };

        let fill_inner = Style::new()
            .width_percent(norm * 100.0)
            .height(td.track_height)
            .background(fill_color)
            .corner_radius(td.track_radius);

        let track_fill = View::new()
            .style(track_wrapper)
            .child(View::new().style(fill_inner));

        // Thumb
        let thumb_track_style = Style::new()
            .position(Position::Absolute)
            .top(0.0)
            .left(0.0)
            .right(0.0)
            .height(container_height)
            .padding_edges(0.0, thumb_radius, 0.0, thumb_radius)
            .row()
            .align(AlignItems::Center);

        let spacer_style = Style::new()
            .width_percent(norm * 100.0)
            .height(0.0)
            .flex_shrink(0.0);

        let mut thumb_style = Style::new()
            .size(thumb_size, thumb_size)
            .corner_radius(thumb_size / 2.0)
            .background(thumb_bg)
            .shadow(thumb_shadow_s, thumb_shadow_c, thumb_shadow_o)
            .cursor(cursor)
            .flex_shrink(0.0)
            .margin_left(-thumb_size / 2.0);

        if thumb_border_w > 0.0 {
            thumb_style = thumb_style.border(thumb_border_w, thumb_border_c);
        }

        if thumb_blur > 0.0 {
            thumb_style = thumb_style.backdrop(thumb_blur);
        }

        // Disable hit testing on visual layers so the container gets pointer events
        let thumb_track = View::new()
            .style(thumb_track_style.pointer_events(false))
            .children(vec![
                View::new().style(spacer_style),
                View::new().style(thumb_style.pointer_events(false)),
            ]);

        let mut children = vec![
            track_bg,
            track_fill,
            thumb_track,
        ];

        // Focus ring — sized relative to idle thumb for stable positioning
        if focused && !disabled {
            let idle_size = idle_thumb.size;
            let ring_size = idle_size + td.focus_ring_offset * 2.0 + td.focus_ring_width * 2.0;

            let ring_track_style = Style::new()
                .position(Position::Absolute)
                .top(0.0).left(0.0).right(0.0)
                .height(container_height)
                .padding_edges(0.0, thumb_radius, 0.0, thumb_radius)
                .row()
                .align(AlignItems::Center)
                .justify(JustifyContent::Start)
                .pointer_events(false);

            let ring_spacer = Style::new()
                .width_percent(norm * 100.0)
                .height(0.0)
                .flex_shrink(0.0);

            let ring_offset = (ring_size - idle_size) / 2.0;
            let ring_style = Style::new()
                .size(ring_size, ring_size)
                .corner_radius(ring_size / 2.0)
                .border(td.focus_ring_width, td.focus_ring_color)
                .background(Color::TRANSPARENT)
                .margin_left(-thumb_radius - ring_offset)
                .flex_shrink(0.0)
                .pointer_events(false);

            children.push(View::new().style(ring_track_style).children(vec![
                View::new().style(ring_spacer),
                View::new().style(ring_style),
            ]));
        }

        let mut container = View::new()
            .style(container_style)
            .key(key)
            // Empty pressed_style registers this view with the animation system
            // so we can read the pressed spring position for thumb interpolation.
            .pressed_style(StyleOverride::new())
            .transition(Transition::SNAPPY)
            .children(children);

        // Wire up pointer events
        if !disabled {
            // Wrap on_change in Rc so it can be shared across closures
            let on_change: Option<Rc<dyn Fn(f32)>> =
                self.on_change.map(|f| Rc::from(f) as Rc<dyn Fn(f32)>);

            container = container
                .on_pointer_down({
                    let value_signal = value_signal.clone();
                    let on_change = on_change.clone();
                    move |e: &PointerEvent| {
                        let new_val = value_from_pointer(
                            e.local_x, e.view_width, thumb_radius, min, max, step,
                        );
                        value_signal.set(new_val);
                        if let Some(ref cb) = on_change {
                            cb(new_val);
                        }
                        EventResult::ConsumeAndCapture
                    }
                })
                .on_pointer_move({
                    let value_signal = value_signal.clone();
                    let on_change = on_change.clone();
                    move |e: &PointerEvent| {
                        // Check if left mouse button is held (survives view tree rebuilds)
                        if e.buttons_down & 1 != 0 {
                            let new_val = value_from_pointer(
                                e.local_x, e.view_width, thumb_radius, min, max, step,
                            );
                            value_signal.set(new_val);
                            if let Some(ref cb) = on_change {
                                cb(new_val);
                            }
                        }
                        EventResult::Propagate
                    }
                })
                .on_pointer_up(|_: &PointerEvent| EventResult::Release);
        }

        #[cfg(feature = "a11y")]
        {
            container = container
                .role(Role::Slider)
                .label(&format!("{:.1}", current_value))
                .a11y_disabled(disabled);
        }

        container
    }
}

impl From<Slider> for View {
    fn from(slider: Slider) -> Self {
        slider.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates an interactive slider bound to the given signal.
///
/// Click anywhere on the track to seek, or drag the thumb to scrub.
/// The signal is updated in real time during drag.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::slider;
/// use lumina::Signal;
///
/// let volume = Signal::new(50.0_f32);
///
/// let view = slider(&volume)
///     .range(0.0, 100.0)
///     .build();
/// ```
pub fn slider(value: &Signal<f32>) -> Slider {
    Slider::new(value)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    #[test]
    fn slider_creates_view() {
        let v = Signal::new(50.0);
        let view = slider(&v).build();
        let _ = view.id();
    }

    #[test]
    fn slider_with_range() {
        let v = Signal::new(0.5);
        let view = slider(&v).range(0.0, 1.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_with_step() {
        let v = Signal::new(25.0);
        let view = slider(&v).range(0.0, 100.0).step(5.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_disabled() {
        let v = Signal::new(50.0);
        let view = slider(&v).disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_focused() {
        let v = Signal::new(50.0);
        let view = slider(&v).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_dark_theme() {
        let v = Signal::new(50.0);
        let view = slider(&v).theme(&ObsidianTheme::new()).build();
        let _ = view.id();
    }

    #[test]
    fn slider_converts_to_view() {
        let v = Signal::new(75.0);
        let _view: View = slider(&v).into();
    }

    #[test]
    fn normalize_works() {
        assert!((normalize(50.0, 0.0, 100.0) - 0.5).abs() < f32::EPSILON);
        assert!((normalize(0.0, 0.0, 100.0)).abs() < f32::EPSILON);
        assert!((normalize(100.0, 0.0, 100.0) - 1.0).abs() < f32::EPSILON);
        assert!((normalize(200.0, 0.0, 100.0) - 1.0).abs() < f32::EPSILON);
        assert!((normalize(-50.0, 0.0, 100.0)).abs() < f32::EPSILON);
        assert!((normalize(5.0, 5.0, 5.0)).abs() < f32::EPSILON);
    }

    #[test]
    fn value_from_pointer_works() {
        // Container 200px wide, thumb_radius 10 → track from 10..190 (180px)
        let val = value_from_pointer(100.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!((val - 50.0).abs() < 0.1);

        // Left edge
        let val = value_from_pointer(10.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!(val.abs() < f32::EPSILON);

        // Right edge
        let val = value_from_pointer(190.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!((val - 100.0).abs() < f32::EPSILON);

        // With stepping
        let val = value_from_pointer(100.0, 200.0, 10.0, 0.0, 100.0, 10.0);
        assert!((val - 50.0).abs() < f32::EPSILON);

        // Clamped beyond edges
        let val = value_from_pointer(0.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!(val.abs() < f32::EPSILON);

        let val = value_from_pointer(300.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!((val - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn slider_theme_resolves_pressed_visuals() {
        let td = SliderThemeData::from_theme(&FrostedTheme::new());
        let idle = td.thumb_states.resolve(false, false, false, false);
        let pressed = td.thumb_states.resolve(false, true, false, false);
        assert!(pressed.size > idle.size);
        assert!(matches!(pressed.material, ThumbMaterial::Glass { .. }));
    }

    #[test]
    fn slider_themes_differ() {
        let light = SliderThemeData::from_theme(&FrostedTheme::new());
        let dark = SliderThemeData::from_theme(&ObsidianTheme::new());
        assert!(
            light.track_bg.r != dark.track_bg.r
                || light.track_bg.g != dark.track_bg.g
                || light.track_bg.a != dark.track_bg.a,
        );
    }
}
