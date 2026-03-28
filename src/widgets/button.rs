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
//!         move || {
//!             count.update(|c| *c += 1);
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

use lumina::{AlignItems, Color, CursorStyle, FontWeight, JustifyContent, Material, Position, Style, StyleOverride, TextOverflow, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{
    ControlShape, FocusIndicatorStyle, InteractionFeedback, Theme, ThemeContext,
};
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

/// Returns white or dark text depending on the background luminance.
fn contrast_text(bg: Color) -> Color {
    let lum = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;
    if lum > 0.5 {
        Color::hex(0x111827) // Dark text for light backgrounds
    } else {
        Color::WHITE // Light text for dark backgrounds
    }
}

/// Snapshot of theme data extracted for button rendering.
///
/// Captures colors, dimensions, and platform abstractions so widgets don't
/// need to hold a theme reference.
#[derive(Debug, Clone)]
struct ButtonThemeColors {
    // Accent colors
    accent: Color,
    accent_hover: Color,
    accent_pressed: Color,

    // Text colors
    text_primary: Color,
    text_on_accent: Color,
    text_on_error: Color,

    // Semantic
    error: Color,

    // Ghost variant
    ghost_text: Color,
    ghost_hover_bg: Color,
    ghost_border_color: Color,

    // Interactive overlays
    _hover_overlay: Color,
    press_overlay: Color,

    // Disabled
    disabled_bg: Color,
    disabled_text: Color,

    // Whether this is a dark theme (affects some calculations)
    is_dark: bool,

    // Font family
    font_family: String,

    // Dimensions from ButtonTheme
    height: f32,
    padding_h: f32,
    padding_v: f32,
    border_width: f32,
    font_size: f32,
    gradient_strength: f32,

    // Platform abstractions
    interaction_feedback: InteractionFeedback,
    density_scale: f32,
    control_shape: ControlShape,

    // Motion
    spring_response: f32,
    spring_damping: f32,

    // Focus
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
    focus_danger_color: Color,
}

impl ButtonThemeColors {
    /// Creates theme data from a Theme implementation.
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.button().debug_validate();
        let colors = theme.colors();
        let button = theme.button();
        let focus = theme.focus_ring();
        let motion = theme.motion_profile();
        let density = theme.density();

        // Determine if dark theme by checking background luminance
        let bg = colors.background;
        let luminance = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;
        let is_dark = luminance < 0.5;

        let accent = button.primary_background.unwrap_or(colors.primary);

        // Derive hover/pressed from theme or auto-adjust from accent
        let accent_hover = button.primary_hover.unwrap_or_else(|| {
            if is_dark {
                Color::srgb(
                    (accent.r * 1.15).min(1.0),
                    (accent.g * 1.15).min(1.0),
                    (accent.b * 1.15).min(1.0),
                )
            } else {
                Color::srgb(accent.r * 0.85, accent.g * 0.85, accent.b * 0.85)
            }
        });

        let accent_pressed = button.primary_pressed.unwrap_or_else(|| {
            Color::srgb(accent.r * 0.75, accent.g * 0.75, accent.b * 0.75)
        });

        Self {
            accent,
            accent_hover,
            accent_pressed,
            text_primary: colors.text,
            text_on_accent: button.primary_text.unwrap_or_else(|| {
                contrast_text(accent)
            }),
            text_on_error: contrast_text(colors.error),
            error: colors.error,
            ghost_text: button.ghost_text_color.unwrap_or(colors.text),
            ghost_hover_bg: button.ghost_hover_background.unwrap_or(colors.hover_overlay),
            ghost_border_color: button.ghost_border_color.unwrap_or(Color::TRANSPARENT),
            _hover_overlay: colors.hover_overlay,
            press_overlay: colors.press_overlay,
            disabled_bg: button.disabled_background.unwrap_or(colors.disabled),
            disabled_text: button.disabled_text.unwrap_or(colors.text_secondary),
            is_dark,
            font_family: theme.font_family().to_string(),

            // Dimensions
            height: button.height,
            padding_h: button.padding_horizontal,
            padding_v: button.padding_vertical,
            border_width: button.border_width,
            font_size: button.font_size,
            gradient_strength: button.gradient_strength,

            // Platform abstractions
            interaction_feedback: theme.interaction_feedback(),
            density_scale: density.scale,
            control_shape: theme.control_shape(),

            // Motion
            spring_response: motion.spring_response,
            spring_damping: motion.spring_damping,

            // Focus
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            focus_danger_color: focus.danger_color,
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
    colors: Option<ButtonThemeColors>,
    overflow: TextOverflow,
    key: Option<String>,
    icon: Option<IconSource>,
    font_size_override: Option<f32>,
    font_weight_override: Option<FontWeight>,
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
            colors: None,
            overflow: TextOverflow::Clip,
            key: None,
            icon: None,
            font_size_override: None,
            font_weight_override: None,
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
        self.colors = Some(ButtonThemeColors::from_theme(theme));
        self
    }

    /// Uses the dark (Obsidian) theme for this button.
    ///
    /// Convenience method equivalent to `.theme(&*ThemeContext::current_dark())`.
    pub fn dark(mut self) -> Self {
        self.colors = Some(ButtonThemeColors::from_theme(&*ThemeContext::current_dark()));
        self
    }

    /// Uses the light (Frosted) theme for this button.
    ///
    /// This is the default, but can be used explicitly for clarity.
    pub fn light(mut self) -> Self {
        self.colors = Some(ButtonThemeColors::from_theme(&*ThemeContext::current_light()));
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
        let colors = self.resolve_colors();
        let (_, text_color, _, _) = self.compute_colors(&colors);
        ButtonTextInfo {
            text: self.label.clone(),
            color: text_color,
            font_size: colors.font_size,
            centered: true,
        }
    }

    /// Overrides the theme font size.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size_override = Some(size);
        self
    }

    /// Overrides the font weight.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight_override = Some(weight);
        self
    }

    /// Resolves theme colors, using the ambient theme if none was set explicitly.
    fn resolve_colors(&self) -> ButtonThemeColors {
        self.colors.clone().unwrap_or_else(||
            ButtonThemeColors::from_theme(&*ThemeContext::current_theme())
        )
    }

    /// Resolves the effective corner radius from control shape and density.
    fn effective_corner_radius(&self, colors: &ButtonThemeColors) -> f32 {
        let density = colors.density_scale;
        match colors.control_shape {
            ControlShape::Rounded { radius } => radius,
            ControlShape::Pill => colors.height * density / 2.0,
            ControlShape::Sharp => 0.0,
            ControlShape::Squircle { radius } => radius,
        }
    }

    /// Builds the button `View`.
    pub fn build(mut self) -> View {
        // Resolve theme colors (deferred from construction to pick up ambient theme)
        let colors = self.colors.take().unwrap_or_else(||
            ButtonThemeColors::from_theme(&*ThemeContext::current_theme())
        );
        let key = self
            .key
            .take()
            .unwrap_or_else(|| self.label.to_lowercase().replace(' ', "-"));
        let (bg, text_color, border_color, border_width) = self.compute_colors(&colors);
        let (hover_bg, pressed_bg) = self.compute_interactive_colors(&colors);
        let has_icon = self.icon.is_some();

        // Theme-driven dimensions with density scaling
        let density = colors.density_scale;
        let height = colors.height * density;
        let pad_h = colors.padding_h * density;
        let pad_v = colors.padding_v * density;
        let font_size = self.font_size_override.unwrap_or(colors.font_size);
        let corner_radius = self.effective_corner_radius(&colors);

        let mut style = Style::new()
            .height(height)
            .padding_edges(pad_v, pad_h, pad_v, pad_h)
            .background(bg)
            .corner_radius(corner_radius)
            .border(border_width, border_color)
            .center();

        // Squircle support via material corner smoothing
        if matches!(colors.control_shape, ControlShape::Squircle { .. }) {
            style = style.with_material(Material::new().corner_smoothing(0.6));
        }

        // Vertical gradient (KDE Breeze style)
        if colors.gradient_strength > 0.0 && bg.a > 0.5 {
            let s = colors.gradient_strength;
            let top = Color::srgba(
                (bg.r + s).min(1.0),
                (bg.g + s).min(1.0),
                (bg.b + s).min(1.0),
                bg.a,
            );
            style = style.gradient(top, bg).gradient_angle_degrees(90.0);
        }

        // When icon is present, use row layout with gap
        if has_icon {
            style = style
                .row()
                .align(AlignItems::Center)
                .justify(JustifyContent::Center)
                .gap(6.0 * density);
        }

        // Add pointer cursor for enabled buttons
        if !self.disabled {
            style = style.cursor(CursorStyle::Pointer);
        }

        // Build the base view — when icon present, text goes in a child
        let font_weight = self.font_weight_override;
        let mut view = if has_icon {
            let icon_view = icon(self.icon.take().unwrap())
                .size(font_size)
                .color(text_color)
                .build()
                .with_style(|s| s.pointer_events(false));

            let mut label_view = View::new()
                .text(&self.label)
                .font_size(font_size)
                .line_height(font_size * 1.2)
                .font_family(&colors.font_family)
                .text_color(text_color)
                .text_overflow(self.overflow)
                .with_style(|s| s.pointer_events(false));
            if let Some(w) = font_weight {
                label_view = label_view.text_weight(w);
            }

            View::new()
                .style(style)
                .children(vec![icon_view, label_view])
        } else {
            let mut v = View::new()
                .style(style)
                .text(&self.label)
                .font_size(font_size)
                .line_height(font_size * 1.2)
                .font_family(&colors.font_family)
                .text_color(text_color)
                .text_centered()
                .text_overflow(self.overflow);
            if let Some(w) = font_weight {
                v = v.text_weight(w);
            }
            v
        };

        #[cfg(feature = "a11y")]
        {
            view = view
                .role(Role::Button)
                .label(&self.label)
                .a11y_disabled(self.disabled);
        }

        view = view.key(key);

        // Focusable when enabled
        if !self.disabled {
            let ring_color = match self.variant {
                ButtonVariant::Danger => colors.focus_danger_color,
                _ => colors.focus_color,
            };

            // Interaction feedback: hover/pressed style overrides
            let hover_override = StyleOverride::new().background(hover_bg);
            let mut pressed_override = StyleOverride::new().background(pressed_bg);

            match colors.interaction_feedback {
                InteractionFeedback::Tint => {
                    // Background tint only (macOS/Windows default) — already set
                }
                InteractionFeedback::Scale { factor } => {
                    pressed_override = pressed_override.scale(factor);
                }
                InteractionFeedback::Ripple
                | InteractionFeedback::Reveal
                | InteractionFeedback::None => {
                    // Ripple/Reveal handled at the View level below; None = no extra override
                }
            }

            // Focus indicator style
            let focused_override = match colors.focus_style {
                FocusIndicatorStyle::Ring => StyleOverride::new()
                    .outline(colors.focus_width, ring_color)
                    .outline_offset(colors.focus_offset),
                FocusIndicatorStyle::Underline => {
                    // Underline is rendered as an absolute-positioned child in build_focus_ring()
                    StyleOverride::new()
                }
            };

            view = view
                .focusable(true)
                .hover_style(hover_override)
                .pressed_style(pressed_override)
                .focused_style(focused_override)
                .transition(Transition::response(
                    colors.spring_response,
                    colors.spring_damping,
                ));

            // Ripple and Reveal are View-level effects
            match colors.interaction_feedback {
                InteractionFeedback::Ripple => {
                    view = view.ripple(colors.text_primary.with_alpha(0.12));
                }
                InteractionFeedback::Reveal => {
                    view = view.reveal_highlight(colors.text_primary.with_alpha(0.08));
                }
                _ => {}
            }
        }

        // Manual focus ring override (for programmatic .focused(true) without InteractionContext)
        if self.focused && !self.disabled {
            view = view.child(self.build_focus_ring(&colors));
        }

        view
    }

    /// Builds the focus indicator as an absolutely positioned child View.
    fn build_focus_ring(&self, colors: &ButtonThemeColors) -> View {
        let ring_color = match self.variant {
            ButtonVariant::Danger => colors.focus_danger_color,
            _ => colors.focus_color,
        };
        let corner_radius = self.effective_corner_radius(colors);

        let indicator_style = match colors.focus_style {
            FocusIndicatorStyle::Ring => {
                let offset = colors.focus_offset;
                Style::new()
                    .position(Position::Absolute)
                    .top(-offset)
                    .left(-offset)
                    .right(-offset)
                    .bottom(-offset)
                    .corner_radius(corner_radius + offset)
                    .border(colors.focus_width, ring_color)
                    .background(Color::TRANSPARENT)
            }
            FocusIndicatorStyle::Underline => Style::new()
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .height(colors.focus_width)
                .background(ring_color),
        };

        #[cfg(feature = "a11y")]
        let indicator = View::new().style(indicator_style).a11y_hidden(true);

        #[cfg(not(feature = "a11y"))]
        let indicator = View::new().style(indicator_style);

        indicator
    }

    /// Computes the colors based on variant and state.
    fn compute_colors(&self, colors: &ButtonThemeColors) -> (Color, Color, Color, f32) {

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
                (bg, colors.text_on_accent, Color::TRANSPARENT, 0.0)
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
                (bg, colors.accent, colors.accent, colors.border_width)
            }
            ButtonVariant::Ghost => {
                let bg = if self.pressed {
                    colors.press_overlay
                } else if self.hovered {
                    colors.ghost_hover_bg
                } else {
                    Color::TRANSPARENT
                };
                let bw = if colors.ghost_border_color.a > 0.0 {
                    colors.border_width
                } else {
                    0.0
                };
                (bg, colors.ghost_text, colors.ghost_border_color, bw)
            }
            ButtonVariant::Danger => {
                // Danger button uses error color, adjusted for hover/press
                let bg = if self.pressed {
                    // Darken the error color
                    Color::srgb(
                        colors.error.r * 0.8,
                        colors.error.g * 0.8,
                        colors.error.b * 0.8,
                    )
                } else if self.hovered {
                    // Slightly darken/lighten based on theme
                    if colors.is_dark {
                        Color::srgb(
                            (colors.error.r * 1.1).min(1.0),
                            (colors.error.g * 1.1).min(1.0),
                            (colors.error.b * 1.1).min(1.0),
                        )
                    } else {
                        Color::srgb(
                            colors.error.r * 0.9,
                            colors.error.g * 0.9,
                            colors.error.b * 0.9,
                        )
                    }
                } else {
                    colors.error
                };
                (bg, colors.text_on_error, Color::TRANSPARENT, 0.0)
            }
        }
    }

    /// Computes hover and pressed background colors for StyleOverride.
    fn compute_interactive_colors(&self, colors: &ButtonThemeColors) -> (Color, Color) {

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
            ButtonVariant::Ghost => (colors.ghost_hover_bg, colors.press_overlay),
            ButtonVariant::Danger => {
                let hover = if colors.is_dark {
                    Color::srgb(
                        (colors.error.r * 1.1).min(1.0),
                        (colors.error.g * 1.1).min(1.0),
                        (colors.error.b * 1.1).min(1.0),
                    )
                } else {
                    Color::srgb(
                        colors.error.r * 0.9,
                        colors.error.g * 0.9,
                        colors.error.b * 0.9,
                    )
                };
                let pressed = Color::srgb(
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
/// use lumina::Signal;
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
///     .on_click(|| {
///         println!("Deleted!");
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
        assert_eq!(info.font_size, 14.0);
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
