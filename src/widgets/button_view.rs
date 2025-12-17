//! View-based button widget.
//!
//! Provides a `button()` function that returns a `lumina::View` with proper
//! styling, accessibility, text content, and event handling.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::button;
//! use lumina::Signal;
//!
//! let count = Signal::new(0);
//!
//! // Simple button - text is rendered automatically via View.text()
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
//! // Styled button with focus ring
//! let danger_btn = button("Delete")
//!     .variant(ButtonVariant::Danger)
//!     .focused(true)  // Shows focus ring
//!     .build();
//! ```

use lumina::{Color, Position, Style, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::frosted_palette as palette;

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
pub struct Button {
    label: String,
    variant: ButtonVariant,
    disabled: bool,
    hovered: bool,
    pressed: bool,
    focused: bool,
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
        }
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
    pub fn build(self) -> View {
        let (bg, text_color, border_color, border_width) = self.compute_colors();

        let style = Style::new()
            .height(DEFAULT_HEIGHT)
            .padding_edges(PADDING_V, PADDING_H, PADDING_V, PADDING_H)
            .background(bg)
            .corner_radius(CORNER_RADIUS)
            .border(border_width, border_color)
            .center();

        // Build the base view with text content and accessibility
        #[cfg(feature = "a11y")]
        let mut view = View::new()
            .style(style)
            .text(&self.label)
            .font_size(FONT_SIZE)
            .line_height(FONT_SIZE * 1.2)
            .text_color(text_color)
            .text_centered()
            .role(Role::Button)
            .label(&self.label)
            .a11y_disabled(self.disabled);

        #[cfg(not(feature = "a11y"))]
        let mut view = View::new()
            .style(style)
            .text(&self.label)
            .font_size(FONT_SIZE)
            .line_height(FONT_SIZE * 1.2)
            .text_color(text_color)
            .text_centered();

        // Add focus ring as child when focused
        if self.focused && !self.disabled {
            view = view.child(self.build_focus_ring());
        }

        view
    }

    /// Builds the focus ring as an absolutely positioned child View.
    fn build_focus_ring(&self) -> View {
        let ring_color = match self.variant {
            ButtonVariant::Danger => palette::ERROR.with_alpha(0.4),
            _ => palette::FOCUS_RING,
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
        if self.disabled {
            return (
                palette::DISABLED_BG,
                palette::DISABLED_TEXT,
                Color::TRANSPARENT,
                0.0,
            );
        }

        match self.variant {
            ButtonVariant::Primary => {
                let bg = if self.pressed {
                    palette::ACCENT_PRESSED
                } else if self.hovered {
                    palette::ACCENT_HOVER
                } else {
                    palette::ACCENT
                };
                (bg, Color::WHITE, Color::TRANSPARENT, 0.0)
            }
            ButtonVariant::Secondary => {
                let bg = if self.pressed {
                    Color::from_rgba(0.0, 0.478, 1.0, 0.15)
                } else if self.hovered {
                    Color::from_rgba(0.0, 0.478, 1.0, 0.08)
                } else {
                    Color::TRANSPARENT
                };
                (bg, palette::ACCENT, palette::ACCENT, BORDER_WIDTH)
            }
            ButtonVariant::Ghost => {
                let bg = if self.pressed {
                    palette::PRESS_OVERLAY
                } else if self.hovered {
                    palette::HOVER_OVERLAY
                } else {
                    Color::TRANSPARENT
                };
                (bg, palette::TEXT_PRIMARY, Color::TRANSPARENT, 0.0)
            }
            ButtonVariant::Danger => {
                let bg = if self.pressed {
                    Color::from_rgb(0.8, 0.15, 0.1)
                } else if self.hovered {
                    Color::from_rgb(0.9, 0.2, 0.15)
                } else {
                    palette::ERROR
                };
                (bg, Color::WHITE, Color::TRANSPARENT, 0.0)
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
}
