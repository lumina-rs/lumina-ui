//! View-based slider widget for numeric value selection.
//!
//! Provides a `slider()` function that returns a `View` with proper
//! styling, accessibility, and interaction-state-dependent thumb visuals.
//!
//! The slider supports macOS-style interaction where the thumb can grow
//! and switch to a glass material when pressed, then revert when released.
//! This behavior is controlled entirely through the theme's
//! [`InteractionStates<ThumbVisuals>`](crate::theme::InteractionStates).
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::slider;
//! use lumina::{Signal, EventResult};
//!
//! let volume = Signal::new(0.5_f32);
//!
//! let view = slider(volume.get())
//!     .range(0.0, 1.0)
//!     .build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, JustifyContent, Position, Style, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{
    FrostedTheme, InteractionStates, ObsidianTheme, Theme, ThumbMaterial, ThumbVisuals,
};

// =============================================================================
// Theme Data (deferred resolution)
// =============================================================================

/// Theme data captured from a Theme, resolved lazily in `build()`.
///
/// Track/focus colors are captured eagerly (they don't vary by interaction state).
/// Thumb visuals are stored as `InteractionStates<ThumbVisuals>` and resolved
/// in `build()` using the final interaction state booleans.
#[derive(Debug, Clone)]
struct SliderThemeData {
    // Track
    track_height: f32,
    track_radius: f32,
    track_bg: Color,
    track_fill: Color,

    // Thumb (deferred — resolved per interaction state in build())
    thumb_states: InteractionStates<ThumbVisuals>,

    // Focus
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
// Slider Builder
// =============================================================================

/// A slider builder that creates a `View` when finalized.
///
/// Use `slider(value)` to create a builder, configure it, then call
/// `.build()` to produce the `View`.
///
/// Interaction state setters (`.hovered()`, `.pressed()`, etc.) can be called
/// in any order relative to `.theme()` — thumb visuals are resolved lazily
/// in `build()`.
pub struct Slider {
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    hovered: bool,
    pressed: bool,
    disabled: bool,
    focused: bool,
    theme_data: SliderThemeData,
}

impl Slider {
    fn new(value: f32) -> Self {
        Self {
            value,
            min: 0.0,
            max: 100.0,
            step: 0.0,
            hovered: false,
            pressed: false,
            disabled: false,
            focused: false,
            theme_data: SliderThemeData::from_theme(&FrostedTheme::new()),
        }
    }

    /// Sets the theme for this slider.
    ///
    /// The theme controls track colors, thumb visuals, and interaction-state
    /// changes (e.g., macOS-style thumb grow + glass on press).
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = SliderThemeData::from_theme(theme);
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.theme_data = SliderThemeData::from_theme(&ObsidianTheme::new());
        self
    }

    /// Sets the value range.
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

    /// Sets the hovered state.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Sets the pressed/dragging state.
    ///
    /// When pressed, the theme may change thumb size and material
    /// (e.g., macOS-style glass thumb).
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the focused state.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Get normalized value (0.0 to 1.0).
    fn normalized(&self) -> f32 {
        if (self.max - self.min).abs() < f32::EPSILON {
            0.0
        } else {
            ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        }
    }

    /// Builds the slider `View`.
    ///
    /// The returned view contains:
    /// - A track background (full width, unfilled color)
    /// - A track fill (proportional to value)
    /// - A thumb positioned at the current value
    /// - An optional focus ring when focused
    pub fn build(self) -> View {
        let td = &self.theme_data;
        let norm = self.normalized();

        // Resolve thumb visuals for current interaction state
        let thumb = td
            .thumb_states
            .resolve(self.hovered, self.pressed, self.disabled, self.focused);

        // The container height is the max of track height and thumb size
        let container_height = td.track_height.max(thumb.size);
        let thumb_radius = thumb.size / 2.0;

        // Container
        let cursor = if self.disabled {
            CursorStyle::Default
        } else if self.pressed {
            CursorStyle::Grabbing
        } else {
            CursorStyle::Pointer
        };

        let container_style = Style::new()
            .width_percent(100.0)
            .height(container_height)
            .position(Position::Relative)
            .cursor(cursor);

        // Track background - centered vertically, inset by thumb radius on each side
        let track_y = (container_height - td.track_height) / 2.0;

        let track_wrapper_style = Style::new()
            .position(Position::Absolute)
            .top(track_y)
            .left(0.0)
            .right(0.0)
            .height(td.track_height)
            .padding_edges(0.0, thumb_radius, 0.0, thumb_radius);

        let track_inner_bg = Style::new()
            .width_percent(100.0)
            .height(td.track_height)
            .background(td.track_bg)
            .corner_radius(td.track_radius);

        let track_bg = View::new()
            .style(track_wrapper_style)
            .child(View::new().style(track_inner_bg));

        // Track fill - proportional to value
        let fill_wrapper_style = Style::new()
            .position(Position::Absolute)
            .top(track_y)
            .left(0.0)
            .right(0.0)
            .height(td.track_height)
            .padding_edges(0.0, thumb_radius, 0.0, thumb_radius);

        let fill_color = if self.disabled {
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
            .style(fill_wrapper_style)
            .child(View::new().style(fill_inner));

        // Thumb - positioned via spacer + flex row inset by thumb_radius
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
            .size(thumb.size, thumb.size)
            .corner_radius(thumb.size / 2.0)
            .background(thumb.color)
            .shadow(
                thumb.shadow_softness,
                thumb.shadow_color,
                thumb.shadow_offset,
            )
            .cursor(cursor)
            .flex_shrink(0.0);

        if thumb.border_width > 0.0 {
            thumb_style = thumb_style.border(thumb.border_width, thumb.border_color);
        }

        // Apply glass material (backdrop blur)
        if let ThumbMaterial::Glass { blur_radius, tint } = thumb.material {
            thumb_style = thumb_style.backdrop(blur_radius).background(tint);
        }

        let thumb_view = View::new().style(thumb_style);

        let thumb_track = View::new()
            .style(thumb_track_style)
            .children(vec![View::new().style(spacer_style), thumb_view]);

        let mut children = vec![track_bg, track_fill, thumb_track];

        // Focus ring around thumb
        if self.focused && !self.disabled {
            let ring_size =
                thumb.size + td.focus_ring_offset * 2.0 + td.focus_ring_width * 2.0;

            let ring_track_style = Style::new()
                .position(Position::Absolute)
                .top(0.0)
                .left(0.0)
                .right(0.0)
                .height(container_height)
                .padding_edges(0.0, thumb_radius, 0.0, thumb_radius)
                .row()
                .align(AlignItems::Center)
                .justify(JustifyContent::Start);

            let ring_spacer = Style::new()
                .width_percent(norm * 100.0)
                .height(0.0)
                .flex_shrink(0.0);

            let ring_offset = (ring_size - thumb.size) / 2.0;
            let ring_style = Style::new()
                .size(ring_size, ring_size)
                .corner_radius(ring_size / 2.0)
                .border(td.focus_ring_width, td.focus_ring_color)
                .background(Color::TRANSPARENT)
                .margin_left(-ring_offset)
                .margin_top(-ring_offset)
                .flex_shrink(0.0);

            let ring_track = View::new()
                .style(ring_track_style)
                .children(vec![
                    View::new().style(ring_spacer),
                    View::new().style(ring_style),
                ]);

            children.push(ring_track);
        }

        #[cfg(feature = "a11y")]
        let container = View::new()
            .style(container_style)
            .children(children)
            .role(Role::Slider)
            .label(&format!("{:.1}", self.value))
            .a11y_disabled(self.disabled);

        #[cfg(not(feature = "a11y"))]
        let container = View::new()
            .style(container_style)
            .children(children);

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

/// Creates a slider builder with the given value.
///
/// The slider renders a track with a filled portion and a thumb at the
/// current value position. Thumb appearance changes based on interaction
/// state (hovered, pressed, disabled, focused) as defined by the theme.
///
/// # Interaction States
///
/// Pass the current interaction state via `.hovered()`, `.pressed()`, etc.
/// The theme's `InteractionStates<ThumbVisuals>` determines how the thumb
/// looks in each state. macOS-style themes make the thumb grow and switch
/// to glass material when pressed.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::slider;
/// use lumina::{Signal, EventResult};
///
/// let volume = Signal::new(50.0_f32);
/// let dragging = Signal::new(false);
/// let hovered = Signal::new(false);
///
/// let view = slider(volume.get())
///     .range(0.0, 100.0)
///     .hovered(hovered.get())
///     .pressed(dragging.get())
///     .build();
/// ```
pub fn slider(value: f32) -> Slider {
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
        let view = slider(50.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_with_range() {
        let view = slider(0.5).range(0.0, 1.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_with_step() {
        let view = slider(25.0).range(0.0, 100.0).step(5.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_hovered() {
        let view = slider(50.0).hovered(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_pressed_glass_thumb() {
        // Frosted theme has Glass material for pressed thumb
        let view = slider(50.0).pressed(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_disabled() {
        let view = slider(50.0).disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_focused() {
        let view = slider(50.0).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_disabled_no_focus_ring() {
        let view = slider(50.0).disabled(true).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = slider(50.0).theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn slider_dark_convenience() {
        let view = slider(50.0).dark().build();
        let _ = view.id();
    }

    #[test]
    fn slider_converts_to_view() {
        let _view: View = slider(75.0).into();
    }

    #[test]
    fn slider_min_value() {
        let view = slider(0.0).range(0.0, 100.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_max_value() {
        let view = slider(100.0).range(0.0, 100.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_value_clamped() {
        let s = Slider::new(200.0);
        assert!((s.normalized() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn slider_zero_range() {
        let s = slider(5.0).range(5.0, 5.0);
        assert!(s.normalized().abs() < f32::EPSILON);
    }

    #[test]
    fn slider_theme_resolves_pressed_visuals() {
        let frosted = FrostedTheme::new();
        let td = SliderThemeData::from_theme(&frosted);

        let idle = td.thumb_states.resolve(false, false, false, false);
        let pressed = td.thumb_states.resolve(false, true, false, false);

        // Frosted theme's pressed thumb is larger (26 vs 20)
        assert!(
            pressed.size > idle.size,
            "Pressed thumb ({}) should be larger than idle ({})",
            pressed.size,
            idle.size
        );

        // Pressed thumb should be glass material
        assert!(
            matches!(pressed.material, ThumbMaterial::Glass { .. }),
            "Pressed thumb should use Glass material"
        );
    }

    #[test]
    fn slider_theme_disabled_visuals() {
        let frosted = FrostedTheme::new();
        let td = SliderThemeData::from_theme(&frosted);

        let idle = td.thumb_states.resolve(false, false, false, false);
        let disabled = td.thumb_states.resolve(false, false, true, false);

        assert!(
            disabled.shadow_softness <= idle.shadow_softness,
            "Disabled shadow ({}) should be <= idle ({})",
            disabled.shadow_softness,
            idle.shadow_softness
        );
    }

    #[test]
    fn slider_themes_differ() {
        let light_td = SliderThemeData::from_theme(&FrostedTheme::new());
        let dark_td = SliderThemeData::from_theme(&ObsidianTheme::new());

        assert!(
            light_td.track_bg.r != dark_td.track_bg.r
                || light_td.track_bg.g != dark_td.track_bg.g
                || light_td.track_bg.a != dark_td.track_bg.a,
            "Light and dark track backgrounds should differ"
        );
    }

    #[test]
    fn slider_order_independent_state() {
        // pressed() called AFTER theme() should still resolve pressed visuals
        let frosted = FrostedTheme::new();
        let s = slider(50.0).theme(&frosted).pressed(true);

        // The thumb_states should still resolve correctly in build()
        let pressed = s
            .theme_data
            .thumb_states
            .resolve(s.hovered, s.pressed, s.disabled, s.focused);
        assert!(
            matches!(pressed.material, ThumbMaterial::Glass { .. }),
            "Pressed state set after theme() should still resolve glass material"
        );
    }
}
