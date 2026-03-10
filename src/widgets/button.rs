//! View-based button widget.
//!
//! Provides a `button()` function that returns a `lumina::View` with proper
//! styling, accessibility, text content, and event handling.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::button;
//! use lumina_ui::{FrostedTheme, ObsidianTheme};
//! use lumina::Signal;
//!
//! let count = Signal::new(0);
//!
//! // Simple button (uses FrostedTheme by default)
//! let btn = button("Click me")
//!     .build()
//!     .on_click({
//!         let count = count.clone();
//!         move |_| {
//!             count.update(|c| *c += 1);
//!             EventResult::Consume
//!         }
//!     });
//!
//! // Dark theme button
//! let dark = ObsidianTheme::new();
//! let dark_btn = button("Dark Mode")
//!     .theme(&dark)
//!     .build();
//!
//! // Styled button with focus ring
//! let danger_btn = button("Delete")
//!     .variant(ButtonVariant::Danger)
//!     .focused(true)  // Shows focus ring
//!     .build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, JustifyContent, Position, Style, StyleOverride, TextOverflow, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{FrostedTheme, ObsidianTheme, Theme};
use crate::widgets::icon::{icon, IconSource};

// =============================================================================
// Button Variant
// =============================================================================

/// Visual style variants for buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// Primary action button - filled with accent color, high emphasis.
    #[default]
    Primary,
    /// Secondary action button - outlined, medium emphasis.
    Secondary,
    /// Ghost/text button - minimal styling, low emphasis.
    Ghost,
    /// Danger/destructive action - red, warns user of destructive action.
    Danger,
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of colors extracted from a theme for button rendering.
///
/// This avoids storing theme references and enables efficient color lookup.
#[derive(Debug, Clone)]
struct ButtonThemeColors {
    // Accent colors
    accent: Color,
    accent_hover: Color,
    accent_pressed: Color,

    // Text colors
    text_primary: Color,

    // Semantic
    error: Color,

    // Interactive overlays
    hover_overlay: Color,
    press_overlay: Color,

    // Focus
    focus_ring: Color,

    // Disabled
    disabled_bg: Color,
    disabled_text: Color,

    // Whether this is a dark theme (affects some calculations)
    is_dark: bool,

    // Font family
    font_family: String,
}

impl ButtonThemeColors {
    /// Creates colors from a Theme implementation.
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let button = theme.button();

        // Determine if dark theme by checking background luminance
        let bg = colors.background;
        let luminance = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;
        let is_dark = luminance < 0.5;

        let accent = button.primary_background.unwrap_or(colors.primary);

        // Derive hover/pressed from theme or auto-adjust from accent
        let accent_hover = button.primary_hover.unwrap_or_else(|| {
            if is_dark {
                Color::from_rgb(
                    (accent.r * 1.15).min(1.0),
                    (accent.g * 1.15).min(1.0),
                    (accent.b * 1.15).min(1.0),
                )
            } else {
                Color::from_rgb(accent.r * 0.85, accent.g * 0.85, accent.b * 0.85)
            }
        });

        let accent_pressed = button.primary_pressed.unwrap_or_else(|| {
            Color::from_rgb(accent.r * 0.75, accent.g * 0.75, accent.b * 0.75)
        });

        Self {
            accent,
            accent_hover,
            accent_pressed,
            text_primary: colors.text,
            error: colors.error,
            hover_overlay: colors.hover_overlay,
            press_overlay: colors.press_overlay,
            focus_ring: colors.focus_ring,
            disabled_bg: button.disabled_background.unwrap_or(colors.disabled),
            disabled_text: button.disabled_text.unwrap_or(colors.text_secondary),
            is_dark,
            font_family: theme.font_family().to_string(),
        }
    }
}

// =============================================================================
// Text Info for Rendering
// =============================================================================

/// Text rendering information for the button.
///
/// This struct contains all the information needed for the render layer
/// to draw the button's text using lumina's TextRenderer.
#[derive(Debug, Clone)]
pub struct ButtonTextInfo {
    /// The button label text.
    pub text: String,
    /// Text color.
    pub color: Color,
    /// Font size in points.
    pub font_size: f32,
    /// Whether text should be centered.
    pub centered: bool,
}

// =============================================================================
// Button Styling Constants
// =============================================================================

/// Corner radius for buttons (8px - standard control size).
const CORNER_RADIUS: f32 = 8.0;

/// Default button height.
const DEFAULT_HEIGHT: f32 = 36.0;

/// Horizontal padding.
const PADDING_H: f32 = 16.0;

/// Vertical padding.
const PADDING_V: f32 = 8.0;

/// Border width for outlined buttons.
const BORDER_WIDTH: f32 = 1.0;

/// Focus ring width.
const FOCUS_RING_WIDTH: f32 = 3.0;

/// Focus ring offset from button edge.
const FOCUS_RING_OFFSET: f32 = 2.0;

/// Default font size.
const FONT_SIZE: f32 = 14.0;

// =============================================================================
// Button Builder
// =============================================================================

/// A button builder that creates a `View` when finalized.
///
/// Use `button("label")` to create a builder, then chain methods to configure
/// the button, and finally use it as a `View` (it implements `Into<View>`).
///
/// # Theme Support
///
/// By default, buttons use the Frosted (light) theme. Use `.theme()` to
/// specify a different theme:
///
/// ```ignore
/// let dark = ObsidianTheme::new();
/// let btn = button("Save").theme(&dark).build();
/// ```
pub struct Button {
    label: String,
    variant: ButtonVariant,
    disabled: bool,
    hovered: bool,
    pressed: bool,
    focused: bool,
    colors: ButtonThemeColors,
    overflow: TextOverflow,
    key: Option<String>,
    icon: Option<IconSource>,
}

impl Button {
    /// Creates a new button builder with the given label.
    fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            variant: ButtonVariant::Primary,
            disabled: false,
            hovered: false,
            pressed: false,
            focused: false,
            colors: ButtonThemeColors::from_theme(&FrostedTheme::new()),
            overflow: TextOverflow::Clip,
            key: None,
            icon: None,
        }
    }

    /// Sets the theme for this button.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::{button, ObsidianTheme};
    ///
    /// let dark = ObsidianTheme::new();
    /// let btn = button("Save").theme(&dark).build();
    /// ```
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = ButtonThemeColors::from_theme(theme);
        self
    }

    /// Uses the dark (Obsidian) theme for this button.
    ///
    /// Convenience method equivalent to `.theme(&ObsidianTheme::new())`.
    pub fn dark(mut self) -> Self {
        self.colors = ButtonThemeColors::from_theme(&ObsidianTheme::new());
        self
    }

    /// Uses the light (Frosted) theme for this button.
    ///
    /// This is the default, but can be used explicitly for clarity.
    pub fn light(mut self) -> Self {
        self.colors = ButtonThemeColors::from_theme(&FrostedTheme::new());
        self
    }

    /// Overrides the auto-derived key for this button.
    ///
    /// By default, the key is derived from the label (e.g. "Save Changes" → "save-changes").
    /// Use this when you have multiple buttons with the same label.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the button variant (visual style).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the hover state (for visual styling).
    ///
    /// In reactive UIs, you typically track hover via a Signal and pass
    /// the current value here when rebuilding the view.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Sets the pressed state (for visual styling).
    ///
    /// In reactive UIs, you typically track press via a Signal and pass
    /// the current value here when rebuilding the view.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Sets the focused state (for focus ring visibility).
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets the text overflow behavior for the button label.
    ///
    /// Useful when buttons have a fixed width constraint.
    pub fn overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Truncates the button label with ellipsis ("...") when it overflows.
    ///
    /// Shorthand for `.overflow(TextOverflow::Ellipsis)`.
    pub fn truncate(self) -> Self {
        self.overflow(TextOverflow::Ellipsis)
    }

    /// Adds a leading icon to the button.
    ///
    /// The icon appears to the left of the label text.
    ///
    /// # Example
    ///
    /// ```ignore
    /// button("Settings")
    ///     .icon(IconSource::glyph('⚙'))
    ///     .build();
    /// ```
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Returns the label text.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Returns text rendering information for this button.
    ///
    /// Use this to render the button's text via lumina's TextRenderer.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let btn = button("Save");
    /// let text_info = btn.text_info();
    ///
    /// // In render loop:
    /// let buffer = text_renderer.create_buffer(
    ///     &text_info.text,
    ///     text_info.font_size,
    ///     text_info.font_size * 1.2,
    /// );
    /// let instances = text_renderer.prepare_buffer(
    ///     &buffer, atlas, queue,
    ///     button_position,
    ///     [text_info.color.r, text_info.color.g, text_info.color.b, text_info.color.a],
    /// );
    /// ```
    pub fn text_info(&self) -> ButtonTextInfo {
        let (_, text_color, _, _) = self.compute_colors();
        ButtonTextInfo {
            text: self.label.clone(),
            color: text_color,
            font_size: FONT_SIZE,
            centered: true,
        }
    }

    /// Builds the button `View`.
    pub fn build(mut self) -> View {
        let key = self
            .key
            .take()
            .unwrap_or_else(|| self.label.to_lowercase().replace(' ', "-"));
        let (bg, text_color, border_color, border_width) = self.compute_colors();
        let (hover_bg, pressed_bg) = self.compute_interactive_colors();
        let has_icon = self.icon.is_some();

        let mut style = Style::new()
            .height(DEFAULT_HEIGHT)
            .padding_edges(PADDING_V, PADDING_H, PADDING_V, PADDING_H)
            .background(bg)
            .corner_radius(CORNER_RADIUS)
            .border(border_width, border_color)
            .center();

        // When icon is present, use row layout with gap
        if has_icon {
            style = style
                .row()
                .align(AlignItems::Center)
                .justify(JustifyContent::Center)
                .gap(6.0);
        }

        // Add pointer cursor for enabled buttons
        if !self.disabled {
            style = style.cursor(CursorStyle::Pointer);
        }

        // Build the base view — when icon present, text goes in a child
        let mut view = if has_icon {
            let icon_view = icon(self.icon.take().unwrap())
                .size(FONT_SIZE)
                .color(text_color)
                .build()
                .with_style(|s| s.pointer_events(false));

            let label_view = View::new()
                .text(&self.label)
                .font_size(FONT_SIZE)
                .line_height(FONT_SIZE * 1.2)
                .font_family(&self.colors.font_family)
                .text_color(text_color)
                .text_overflow(self.overflow)
                .with_style(|s| s.pointer_events(false));

            View::new()
                .style(style)
                .children(vec![icon_view, label_view])
        } else {
            View::new()
                .style(style)
                .text(&self.label)
                .font_size(FONT_SIZE)
                .line_height(FONT_SIZE * 1.2)
                .font_family(&self.colors.font_family)
                .text_color(text_color)
                .text_centered()
                .text_overflow(self.overflow)
        };

        #[cfg(feature = "a11y")]
        {
            view = view
                .role(Role::Button)
                .label(&self.label)
                .a11y_disabled(self.disabled);
        }

        view = view.key(key);

        // Focusable when enabled — shows focus ring via focused_style
        if !self.disabled {
            let ring_color = match self.variant {
                ButtonVariant::Danger => self.colors.error.with_alpha(0.4),
                _ => self.colors.focus_ring,
            };
            view = view
                .focusable(true)
                .hover_style(StyleOverride::new().background(hover_bg))
                .pressed_style(StyleOverride::new().background(pressed_bg).scale(0.98))
                .focused_style(
                    StyleOverride::new()
                        .outline(FOCUS_RING_WIDTH, ring_color)
                        .outline_offset(FOCUS_RING_OFFSET),
                )
                .transition(Transition::SMOOTH);
        }

        // Manual focus ring override (for programmatic .focused(true) without InteractionContext)
        if self.focused && !self.disabled {
            view = view.child(self.build_focus_ring());
        }

        view
    }

    /// Builds the focus ring as an absolutely positioned child View.
    fn build_focus_ring(&self) -> View {
        let ring_color = match self.variant {
            ButtonVariant::Danger => self.colors.error.with_alpha(0.4),
            _ => self.colors.focus_ring,
        };

        // Focus ring is slightly larger than button, positioned outside
        let offset = FOCUS_RING_OFFSET;
        let ring_style = Style::new()
            .position(Position::Absolute)
            .top(-offset)
            .left(-offset)
            .right(-offset)
            .bottom(-offset)
            .corner_radius(CORNER_RADIUS + offset)
            .border(FOCUS_RING_WIDTH, ring_color)
            .background(Color::TRANSPARENT);

        #[cfg(feature = "a11y")]
        let ring = View::new().style(ring_style).a11y_hidden(true);

        #[cfg(not(feature = "a11y"))]
        let ring = View::new().style(ring_style);

        ring
    }

    /// Computes the colors based on variant and state.
    fn compute_colors(&self) -> (Color, Color, Color, f32) {
        let colors = &self.colors;

        if self.disabled {
            return (
                colors.disabled_bg,
                colors.disabled_text,
                Color::TRANSPARENT,
                0.0,
            );
        }

        match self.variant {
            ButtonVariant::Primary => {
                let bg = if self.pressed {
                    colors.accent_pressed
                } else if self.hovered {
                    colors.accent_hover
                } else {
                    colors.accent
                };
                (bg, Color::WHITE, Color::TRANSPARENT, 0.0)
            }
            ButtonVariant::Secondary => {
                // Secondary uses accent color with alpha for hover/press states
                let alpha_pressed = if colors.is_dark { 0.2 } else { 0.15 };
                let alpha_hovered = if colors.is_dark { 0.12 } else { 0.08 };

                let bg = if self.pressed {
                    colors.accent.with_alpha(alpha_pressed)
                } else if self.hovered {
                    colors.accent.with_alpha(alpha_hovered)
                } else {
                    Color::TRANSPARENT
                };
                (bg, colors.accent, colors.accent, BORDER_WIDTH)
            }
            ButtonVariant::Ghost => {
                let bg = if self.pressed {
                    colors.press_overlay
                } else if self.hovered {
                    colors.hover_overlay
                } else {
                    Color::TRANSPARENT
                };
                (bg, colors.text_primary, Color::TRANSPARENT, 0.0)
            }
            ButtonVariant::Danger => {
                // Danger button uses error color, adjusted for hover/press
                let bg = if self.pressed {
                    // Darken the error color
                    Color::from_rgb(
                        colors.error.r * 0.8,
                        colors.error.g * 0.8,
                        colors.error.b * 0.8,
                    )
                } else if self.hovered {
                    // Slightly darken/lighten based on theme
                    if colors.is_dark {
                        Color::from_rgb(
                            (colors.error.r * 1.1).min(1.0),
                            (colors.error.g * 1.1).min(1.0),
                            (colors.error.b * 1.1).min(1.0),
                        )
                    } else {
                        Color::from_rgb(
                            colors.error.r * 0.9,
                            colors.error.g * 0.9,
                            colors.error.b * 0.9,
                        )
                    }
                } else {
                    colors.error
                };
                (bg, Color::WHITE, Color::TRANSPARENT, 0.0)
            }
        }
    }

    /// Computes hover and pressed background colors for StyleOverride.
    fn compute_interactive_colors(&self) -> (Color, Color) {
        let colors = &self.colors;

        match self.variant {
            ButtonVariant::Primary => (colors.accent_hover, colors.accent_pressed),
            ButtonVariant::Secondary => {
                let alpha_hovered = if colors.is_dark { 0.12 } else { 0.08 };
                let alpha_pressed = if colors.is_dark { 0.2 } else { 0.15 };
                (
                    colors.accent.with_alpha(alpha_hovered),
                    colors.accent.with_alpha(alpha_pressed),
                )
            }
            ButtonVariant::Ghost => (colors.hover_overlay, colors.press_overlay),
            ButtonVariant::Danger => {
                let hover = if colors.is_dark {
                    Color::from_rgb(
                        (colors.error.r * 1.1).min(1.0),
                        (colors.error.g * 1.1).min(1.0),
                        (colors.error.b * 1.1).min(1.0),
                    )
                } else {
                    Color::from_rgb(
                        colors.error.r * 0.9,
                        colors.error.g * 0.9,
                        colors.error.b * 0.9,
                    )
                };
                let pressed = Color::from_rgb(
                    colors.error.r * 0.8,
                    colors.error.g * 0.8,
                    colors.error.b * 0.8,
                );
                (hover, pressed)
            }
        }
    }
}

/// Converts the button builder into a View.
impl From<Button> for View {
    fn from(button: Button) -> Self {
        button.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a button with the given label.
///
/// Returns a `Button` builder that can be further configured and then
/// converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::button;
/// use lumina::{EventResult, Signal};
///
/// let count = Signal::new(0);
///
/// // Basic button
/// let view = button("Click me").build();
///
/// // Danger button with click handler
/// let view = button("Delete")
///     .variant(ButtonVariant::Danger)
///     .build()
///     .on_click(|_| {
///         println!("Deleted!");
///         EventResult::Consume
///     });
///
/// // Button with focus ring
/// let view = button("Tab to me")
///     .focused(true)
///     .build();
///
/// // Get text info for rendering
/// let btn = button("Render me");
/// let text_info = btn.text_info();
/// let view = btn.build();
/// ```
pub fn button(label: impl Into<String>) -> Button {
    Button::new(label)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_creates_view() {
        let view = button("Test").build();
        // View was created successfully
        let _ = view.id();
    }

    #[test]
    fn button_variants() {
        let _ = button("Primary").variant(ButtonVariant::Primary).build();
        let _ = button("Secondary").variant(ButtonVariant::Secondary).build();
        let _ = button("Ghost").variant(ButtonVariant::Ghost).build();
        let _ = button("Danger").variant(ButtonVariant::Danger).build();
    }

    #[test]
    fn button_states() {
        let _ = button("Disabled").disabled(true).build();
        let _ = button("Hovered").hovered(true).build();
        let _ = button("Pressed").pressed(true).build();
        let _ = button("Focused").focused(true).build();
    }

    #[test]
    fn button_converts_to_view() {
        let btn = button("Convert");
        let _view: View = btn.into();
    }

    #[test]
    fn button_text_info() {
        let btn = button("Test Label");
        let info = btn.text_info();
        assert_eq!(info.text, "Test Label");
        assert_eq!(info.font_size, FONT_SIZE);
        assert!(info.centered);
    }

    #[test]
    fn button_focus_ring_added_when_focused() {
        // Focused button should have focus ring child
        let view = button("Focused").focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn disabled_button_no_focus_ring() {
        // Disabled focused button should NOT have focus ring
        let view = button("Disabled").disabled(true).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn button_label_accessor() {
        let btn = button("My Label");
        assert_eq!(btn.label(), "My Label");
    }

    #[test]
    fn button_dark_theme() {
        use crate::theme::ObsidianTheme;

        let dark = ObsidianTheme::new();
        let view = button("Dark").theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn button_dark_convenience() {
        // Test the .dark() convenience method
        let view = button("Dark").dark().build();
        let _ = view.id();
    }

    #[test]
    fn button_light_convenience() {
        // Test the .light() convenience method (explicit default)
        let view = button("Light").light().build();
        let _ = view.id();
    }

    #[test]
    fn button_theme_affects_colors() {
        // Test that ghost buttons use text_primary color which differs by theme
        let light_ghost = button("Ghost").variant(ButtonVariant::Ghost);
        let dark_ghost = button("Ghost").variant(ButtonVariant::Ghost).dark();

        let light_ghost_info = light_ghost.text_info();
        let dark_ghost_info = dark_ghost.text_info();

        // Light theme text should be dark (low luminance)
        let light_lum = 0.2126 * light_ghost_info.color.r
            + 0.7152 * light_ghost_info.color.g
            + 0.0722 * light_ghost_info.color.b;

        // Dark theme text should be light (high luminance)
        let dark_lum = 0.2126 * dark_ghost_info.color.r
            + 0.7152 * dark_ghost_info.color.g
            + 0.0722 * dark_ghost_info.color.b;

        assert!(light_lum < 0.5, "Light theme ghost text should be dark");
        assert!(dark_lum > 0.5, "Dark theme ghost text should be light");
    }

    #[test]
    fn button_truncate() {
        let view = button("Very Long Button Label").truncate().build();
        let _ = view.id();
    }

    #[test]
    fn button_overflow() {
        use lumina::TextOverflow;
        let view = button("Overflow")
            .overflow(TextOverflow::Ellipsis)
            .build();
        let _ = view.id();
    }

    #[test]
    fn button_theme_sets_font_family() {
        let frosted = crate::theme::FrostedTheme::new();
        let view = button("Test").theme(&frosted).build();
        let _ = view.id();

        let obsidian = crate::theme::ObsidianTheme::new();
        let view = button("Test").theme(&obsidian).build();
        let _ = view.id();
    }

    #[test]
    fn button_with_glyph_icon() {
        let view = button("Settings")
            .icon(IconSource::glyph('⚙'))
            .build();
        // Should have two children (icon + label)
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn button_with_texture_icon() {
        let view = button("Open")
            .icon(IconSource::Texture(lumina::TextureId(1)))
            .build();
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn button_without_icon_has_no_children() {
        let view = button("Plain").build();
        // No icon means text is directly on the view, not as a child
        // (may have focus ring child if focused)
        assert!(view.child_views().is_empty());
    }
}
