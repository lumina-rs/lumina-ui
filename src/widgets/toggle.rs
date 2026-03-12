//! View-based toggle/switch widget for boolean values.
//!
//! Provides a `toggle()` function that returns a pill-shaped switch with
//! an animated knob, proper accessibility, and interactive states.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::toggle;
//! use lumina::{Signal, EventResult};
//!
//! let dark_mode = Signal::new(false);
//!
//! let view = toggle(dark_mode.get(), "Dark mode")
//!     .build()
//!     .on_click({
//!         let dark_mode = dark_mode.clone();
//!         move |_| {
//!             dark_mode.update(|v| *v = !*v);
//!             EventResult::Consume
//!         }
//!     });
//! ```

use lumina::{AlignItems, Color, CursorStyle, Position, Style, StyleOverride, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{
    FocusIndicatorStyle, FrostedTheme, InteractionFeedback, ObsidianTheme, Theme,
};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of theme data extracted for toggle rendering.
#[derive(Debug, Clone)]
struct ToggleThemeColors {
    // Track colors
    on_color: Color,
    off_color: Color,
    off_hover_color: Color,
    on_hover_color: Color,

    // Knob
    knob_color: Color,

    // Label
    text_primary: Color,
    text_disabled: Color,

    // Dimensions from theme
    track_width: f32,
    track_height: f32,
    knob_size: f32,
    knob_inset: f32,
    label_gap: f32,
    font_size: f32,
    font_family: String,

    // Platform abstractions
    interaction_feedback: InteractionFeedback,
    density_scale: f32,
    spring_response: f32,
    spring_damping: f32,

    // Focus
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl ToggleThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let tg = theme.toggle();
        let focus = theme.focus_ring();
        let motion = theme.motion_profile();
        let density = theme.density();

        let on_color = tg.on_color.unwrap_or(colors.primary);
        let off_color = tg.off_color.unwrap_or(colors.border);

        Self {
            on_color,
            off_color,
            off_hover_color: tg
                .off_hover_color
                .unwrap_or(colors.hover_overlay),
            on_hover_color: Color::from_linear_rgb(
                on_color.r * 0.9,
                on_color.g * 0.9,
                on_color.b * 0.9,
            ),
            knob_color: tg.knob_color.unwrap_or(Color::WHITE),
            text_primary: colors.text,
            text_disabled: colors.text_secondary,
            track_width: tg.track_width,
            track_height: tg.track_height,
            knob_size: tg.knob_size,
            knob_inset: tg.knob_inset,
            label_gap: tg.label_gap,
            font_size: tg.font_size,
            font_family: theme.font_family().to_string(),

            interaction_feedback: theme.interaction_feedback(),
            density_scale: density.scale,
            spring_response: motion.spring_response,
            spring_damping: motion.spring_damping,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
        }
    }
}

// =============================================================================
// Toggle Builder
// =============================================================================

/// A toggle/switch builder that creates a `View` when finalized.
///
/// Use `toggle(enabled, label)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct Toggle {
    enabled: bool,
    label: String,
    disabled: bool,
    focused: bool,
    colors: ToggleThemeColors,
}

impl Toggle {
    fn new(enabled: bool, label: impl Into<String>) -> Self {
        let default_theme = FrostedTheme::new();
        Self {
            enabled,
            label: label.into(),
            disabled: false,
            focused: false,
            colors: ToggleThemeColors::from_theme(&default_theme),
        }
    }

    /// Sets the theme for this toggle.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = ToggleThemeColors::from_theme(theme);
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = ToggleThemeColors::from_theme(&ObsidianTheme::new());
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

    /// Builds the toggle `View`.
    pub fn build(self) -> View {
        let tc = &self.colors;
        let density = tc.density_scale;

        // Track dimensions (scaled by density)
        let tw = tc.track_width * density;
        let th = tc.track_height * density;
        let ks = tc.knob_size * density;
        let inset = tc.knob_inset * density;

        // Track background color
        let track_bg = if self.disabled {
            if self.enabled {
                tc.on_color.with_alpha(0.5)
            } else {
                tc.off_color.with_alpha(0.5)
            }
        } else if self.enabled {
            tc.on_color
        } else {
            tc.off_color
        };

        // Knob horizontal position
        let knob_left = if self.enabled {
            tw - ks - inset
        } else {
            inset
        };

        // Knob color (dimmed when disabled)
        let knob_bg = if self.disabled {
            tc.knob_color.with_alpha(0.7)
        } else {
            tc.knob_color
        };

        // Build knob (absolute-positioned circle inside track)
        let knob_style = Style::new()
            .position(Position::Absolute)
            .size(ks, ks)
            .left(knob_left)
            .top(inset)
            .corner_radius(ks / 2.0)
            .background(knob_bg)
            .shadow(4.0, Color::from_linear_rgba(0.0, 0.0, 0.0, 0.15), [0.0, 1.0])
            .pointer_events(false);

        #[cfg(feature = "a11y")]
        let knob = View::new().style(knob_style).a11y_hidden(true);

        #[cfg(not(feature = "a11y"))]
        let knob = View::new().style(knob_style);

        // Build track
        let track_style = Style::new()
            .size(tw, th)
            .corner_radius(th / 2.0)
            .background(track_bg);

        let mut track = View::new().style(track_style).child(knob);

        // Hover/pressed interactive styles (only if not disabled)
        if !self.disabled {
            let hover_bg = if self.enabled {
                tc.on_hover_color
            } else {
                tc.off_hover_color
            };

            let hover_override = StyleOverride::new().background(hover_bg);
            let mut pressed_override = StyleOverride::new();

            match tc.interaction_feedback {
                InteractionFeedback::Scale { factor } => {
                    pressed_override = pressed_override.scale(factor);
                }
                InteractionFeedback::Tint => {
                    pressed_override = pressed_override.scale(0.92);
                }
                InteractionFeedback::Ripple => {
                    track = track.ripple(tc.text_primary.with_alpha(0.12));
                }
                InteractionFeedback::Reveal => {
                    track = track.reveal_highlight(tc.text_primary.with_alpha(0.08));
                }
                InteractionFeedback::None => {}
            }

            track = track
                .hover_style(hover_override)
                .pressed_style(pressed_override)
                .transition(Transition::response(tc.spring_response, tc.spring_damping));
        }

        // Label text
        let label_color = if self.disabled {
            tc.text_disabled
        } else {
            tc.text_primary
        };

        let label_view = View::new()
            .text(&self.label)
            .font_size(tc.font_size)
            .line_height(tc.font_size * 1.4)
            .font_family(&tc.font_family)
            .text_color(label_color);

        // Container row
        let mut row_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .gap(tc.label_gap * density);

        if !self.disabled {
            row_style = row_style.cursor(CursorStyle::Pointer);
        }

        #[cfg(feature = "a11y")]
        let mut container = View::new()
            .style(row_style)
            .children(vec![track, label_view])
            .role(Role::Checkbox)
            .label(&self.label)
            .a11y_disabled(self.disabled);

        #[cfg(not(feature = "a11y"))]
        let mut container = View::new()
            .style(row_style)
            .children(vec![track, label_view]);

        // Focus indicator on the track area
        if self.focused && !self.disabled {
            let indicator_style = match tc.focus_style {
                FocusIndicatorStyle::Ring => {
                    let offset = tc.focus_offset;
                    Style::new()
                        .position(Position::Absolute)
                        .top(-offset)
                        .left(-offset)
                        .size(tw + offset * 2.0, th + offset * 2.0)
                        .corner_radius(th / 2.0 + offset)
                        .border(tc.focus_width, tc.focus_color)
                        .background(Color::TRANSPARENT)
                }
                FocusIndicatorStyle::Underline => Style::new()
                    .position(Position::Absolute)
                    .left(0.0)
                    .bottom(0.0)
                    .size(tw, tc.focus_width)
                    .background(tc.focus_color),
            };

            #[cfg(feature = "a11y")]
            let indicator = View::new().style(indicator_style).a11y_hidden(true);

            #[cfg(not(feature = "a11y"))]
            let indicator = View::new().style(indicator_style);

            container = container.child(indicator);
        }

        container
    }
}

impl From<Toggle> for View {
    fn from(toggle: Toggle) -> Self {
        toggle.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a toggle/switch with the given enabled state and label.
///
/// Returns a `Toggle` builder that can be configured and converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::toggle;
/// use lumina::{Signal, EventResult};
///
/// let dark_mode = Signal::new(false);
///
/// let view = toggle(dark_mode.get(), "Dark mode")
///     .build()
///     .on_click({
///         let s = dark_mode.clone();
///         move |_| {
///             s.update(|v| *v = !*v);
///             EventResult::Consume
///         }
///     });
/// ```
pub fn toggle(enabled: bool, label: impl Into<String>) -> Toggle {
    Toggle::new(enabled, label)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    #[test]
    fn toggle_creates_view() {
        let view = toggle(false, "Test").build();
        let _ = view.id();
    }

    #[test]
    fn toggle_enabled_state() {
        let _ = toggle(true, "Enabled").build();
        let _ = toggle(false, "Disabled state").build();
    }

    #[test]
    fn toggle_disabled() {
        let view = toggle(false, "Disabled").disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn toggle_focused() {
        let view = toggle(true, "Focused").focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn toggle_disabled_no_focus_ring() {
        let view = toggle(false, "No ring").disabled(true).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn toggle_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = toggle(true, "Dark").theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn toggle_dark_convenience() {
        let view = toggle(false, "Dark").dark().build();
        let _ = view.id();
    }

    #[test]
    fn toggle_converts_to_view() {
        let _view: View = toggle(true, "Convert").into();
    }

    #[test]
    fn toggle_theme_colors_differ() {
        let frosted = crate::theme::FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = ToggleThemeColors::from_theme(&frosted);
        let dark = ToggleThemeColors::from_theme(&obsidian);

        // Light text should be darker (lower luminance) than dark theme text (which is bright)
        let light_lum = 0.2126 * light.text_primary.r
            + 0.7152 * light.text_primary.g
            + 0.0722 * light.text_primary.b;
        let dark_lum = 0.2126 * dark.text_primary.r
            + 0.7152 * dark.text_primary.g
            + 0.0722 * dark.text_primary.b;
        assert!(
            light_lum < dark_lum,
            "Light theme text should be darker than dark theme text"
        );
    }
}
