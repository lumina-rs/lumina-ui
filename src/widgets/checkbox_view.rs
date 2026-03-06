//! View-based checkbox widget for boolean values.
//!
//! Provides a `checkbox()` function that returns a `View` with proper
//! styling, accessibility, and interactive states.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::checkbox;
//! use lumina::{Signal, EventResult};
//!
//! let enabled = Signal::new(false);
//!
//! let view = checkbox(enabled.get(), "Enable notifications")
//!     .build()
//!     .on_click({
//!         let enabled = enabled.clone();
//!         move |_| {
//!             enabled.update(|v| *v = !*v);
//!             EventResult::Consume
//!         }
//!     });
//! ```

use lumina::{AlignItems, Color, CursorStyle, Position, Style, StyleOverride, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{frosted_palette, obsidian_palette, Theme};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of colors extracted from a theme for checkbox rendering.
#[derive(Debug, Clone)]
struct CheckboxThemeColors {
    // Box colors
    unchecked_bg: Color,
    unchecked_border: Color,
    checked_bg: Color,
    check_color: Color,
    hover_bg: Color,

    // Label
    text_primary: Color,
    text_disabled: Color,

    // Focus
    focus_ring: Color,

    // Dimensions from theme
    size: f32,
    corner_radius: f32,
    border_width: f32,
    label_gap: f32,
    font_size: f32,
}

impl CheckboxThemeColors {
    fn frosted() -> Self {
        Self {
            unchecked_bg: Color::WHITE,
            unchecked_border: frosted_palette::TEXT_SECONDARY,
            checked_bg: frosted_palette::ACCENT,
            check_color: Color::WHITE,
            hover_bg: frosted_palette::HOVER_OVERLAY,
            text_primary: frosted_palette::TEXT_PRIMARY,
            text_disabled: frosted_palette::TEXT_DISABLED,
            focus_ring: frosted_palette::FOCUS_RING,
            size: 18.0,
            corner_radius: 4.0,
            border_width: 2.0,
            label_gap: 8.0,
            font_size: 14.0,
        }
    }

    fn obsidian() -> Self {
        Self {
            unchecked_bg: obsidian_palette::SURFACE,
            unchecked_border: obsidian_palette::TEXT_SECONDARY,
            checked_bg: obsidian_palette::ACCENT,
            check_color: Color::WHITE,
            hover_bg: obsidian_palette::HOVER_OVERLAY,
            text_primary: obsidian_palette::TEXT_PRIMARY,
            text_disabled: obsidian_palette::TEXT_DISABLED,
            focus_ring: obsidian_palette::FOCUS_RING,
            size: 18.0,
            corner_radius: 4.0,
            border_width: 2.0,
            label_gap: 8.0,
            font_size: 14.0,
        }
    }

    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let cb = theme.checkbox();

        Self {
            unchecked_bg: cb.unchecked_background.unwrap_or(colors.background),
            unchecked_border: cb.unchecked_border.unwrap_or(colors.border),
            checked_bg: cb.checked_background.unwrap_or(colors.primary),
            check_color: cb.check_color.unwrap_or(colors.background),
            hover_bg: cb.hover_background.unwrap_or(colors.hover_overlay),
            text_primary: colors.text,
            text_disabled: colors.text_secondary,
            focus_ring: colors.focus_ring,
            size: cb.size,
            corner_radius: cb.corner_radius,
            border_width: cb.border_width,
            label_gap: cb.label_gap,
            font_size: cb.font_size,
        }
    }
}

// =============================================================================
// Checkbox Builder
// =============================================================================

/// A checkbox builder that creates a `View` when finalized.
///
/// Use `checkbox(checked, label)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct Checkbox {
    checked: bool,
    label: String,
    disabled: bool,
    focused: bool,
    colors: CheckboxThemeColors,
}

impl Checkbox {
    fn new(checked: bool, label: impl Into<String>) -> Self {
        Self {
            checked,
            label: label.into(),
            disabled: false,
            focused: false,
            colors: CheckboxThemeColors::frosted(),
        }
    }

    /// Sets the theme for this checkbox.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = CheckboxThemeColors::from_theme(theme);
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = CheckboxThemeColors::obsidian();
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

    /// Builds the checkbox `View`.
    pub fn build(self) -> View {
        let tc = &self.colors;

        // Checkbox box styling
        let (box_bg, box_border_color, box_border_width) = if self.disabled {
            (
                tc.unchecked_bg.with_alpha(0.5),
                tc.unchecked_border.with_alpha(0.3),
                tc.border_width,
            )
        } else if self.checked {
            (tc.checked_bg, tc.checked_bg, 0.0)
        } else {
            (tc.unchecked_bg, tc.unchecked_border, tc.border_width)
        };

        let box_style = Style::new()
            .size(tc.size, tc.size)
            .background(box_bg)
            .corner_radius(tc.corner_radius)
            .border(box_border_width, box_border_color);

        let mut box_view = View::new().style(box_style);

        // Check mark (centered dash indicator when checked)
        if self.checked {
            let stroke = (tc.size * 0.18).max(2.5);
            let dash_w = tc.size * 0.5;
            let check_style = Style::new()
                .position(Position::Absolute)
                .size(dash_w, stroke)
                .background(tc.check_color)
                .corner_radius(stroke / 2.0)
                .left((tc.size - dash_w) / 2.0)
                .top((tc.size - stroke) / 2.0);

            box_view = box_view.child(View::new().style(check_style));
        }

        // Hover/pressed interactive styles on the box (only if not disabled)
        if !self.disabled {
            let hover_bg = if self.checked {
                // Slightly darken the checked background
                Color::from_rgb(
                    tc.checked_bg.r * 0.9,
                    tc.checked_bg.g * 0.9,
                    tc.checked_bg.b * 0.9,
                )
            } else {
                tc.hover_bg
            };

            box_view = box_view
                .hover_style(StyleOverride::new().background(hover_bg))
                .pressed_style(StyleOverride::new().scale(0.92))
                .transition(Transition::SNAPPY);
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
            .text_color(label_color);

        // Container row
        let mut row_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .gap(tc.label_gap);

        if !self.disabled {
            row_style = row_style.cursor(CursorStyle::Pointer);
        }

        #[cfg(feature = "a11y")]
        let mut container = View::new()
            .style(row_style)
            .children(vec![box_view, label_view])
            .role(Role::Checkbox)
            .label(&self.label)
            .a11y_disabled(self.disabled);

        #[cfg(not(feature = "a11y"))]
        let mut container = View::new()
            .style(row_style)
            .children(vec![box_view, label_view]);

        // Focus ring on the checkbox box area
        if self.focused && !self.disabled {
            let offset = 2.0;
            let ring_style = Style::new()
                .position(Position::Absolute)
                .top(-offset)
                .left(-offset)
                .size(tc.size + offset * 2.0, tc.size + offset * 2.0)
                .corner_radius(tc.corner_radius + offset)
                .border(3.0, tc.focus_ring)
                .background(Color::TRANSPARENT);

            #[cfg(feature = "a11y")]
            let ring = View::new().style(ring_style).a11y_hidden(true);

            #[cfg(not(feature = "a11y"))]
            let ring = View::new().style(ring_style);

            container = container.child(ring);
        }

        container
    }
}

impl From<Checkbox> for View {
    fn from(checkbox: Checkbox) -> Self {
        checkbox.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a checkbox with the given checked state and label.
///
/// Returns a `Checkbox` builder that can be configured and converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::checkbox;
/// use lumina::{Signal, EventResult};
///
/// let notifications = Signal::new(true);
///
/// let view = checkbox(notifications.get(), "Enable notifications")
///     .build()
///     .on_click({
///         let s = notifications.clone();
///         move |_| {
///             s.update(|v| *v = !*v);
///             EventResult::Consume
///         }
///     });
/// ```
pub fn checkbox(checked: bool, label: impl Into<String>) -> Checkbox {
    Checkbox::new(checked, label)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    #[test]
    fn checkbox_creates_view() {
        let view = checkbox(false, "Test").build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_checked_state() {
        let _ = checkbox(true, "Checked").build();
        let _ = checkbox(false, "Unchecked").build();
    }

    #[test]
    fn checkbox_disabled() {
        let view = checkbox(false, "Disabled").disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_focused() {
        let view = checkbox(true, "Focused").focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_disabled_no_focus_ring() {
        let view = checkbox(false, "No ring").disabled(true).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = checkbox(true, "Dark").theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_dark_convenience() {
        let view = checkbox(false, "Dark").dark().build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_converts_to_view() {
        let _view: View = checkbox(true, "Convert").into();
    }

    #[test]
    fn checkbox_theme_colors_differ() {
        let light = CheckboxThemeColors::frosted();
        let dark = CheckboxThemeColors::obsidian();

        // Light unchecked bg should be brighter than dark
        let light_lum = 0.2126 * light.unchecked_bg.r + 0.7152 * light.unchecked_bg.g + 0.0722 * light.unchecked_bg.b;
        let dark_lum = 0.2126 * dark.unchecked_bg.r + 0.7152 * dark.unchecked_bg.g + 0.0722 * dark.unchecked_bg.b;
        assert!(light_lum > dark_lum, "Light bg should be brighter");
    }
}
