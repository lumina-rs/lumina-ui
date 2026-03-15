//! Text rendering helpers for widgets.
//!
//! This module provides utilities for text layout and positioning within widgets.
//! Actual text rendering (shaping, atlas management) is handled by Lumina's
//! [`TextRenderer`](lumina::text::TextRenderer).
//!
//! # Architecture
//!
//! Widgets don't directly create final `TextInstance` objects because those require
//! UV coordinates from the glyph atlas. Instead, widgets can:
//!
//! 1. Use [`TextLayout`] to describe text that needs rendering
//! 2. Use positioning helpers to calculate where text should appear
//! 3. Return [`TextInstance`] objects when provided by external text rendering
//!
//! # Example
//!
//! ```ignore
//! use lumina_widgets::text::{TextLayout, TextAlign, position_text_centered};
//!
//! // Describe text for a button
//! let layout = TextLayout::new("Click Me")
//!     .font_size(14.0)
//!     .color([1.0, 1.0, 1.0, 1.0])
//!     .align(TextAlign::Center);
//!
//! // Calculate centered position within bounds
//! let text_pos = position_text_centered(
//!     bounds,           // [x, y, w, h]
//!     text_width,       // from TextRenderer::measure()
//!     text_height,      // from TextRenderer::measure()
//! );
//! ```

use lumina::{Color, TextInstance};

/// Horizontal text alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    /// Align text to the left edge.
    #[default]
    Left,
    /// Center text horizontally.
    Center,
    /// Align text to the right edge.
    Right,
}

/// Vertical text alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextVerticalAlign {
    /// Align text to the top edge.
    Top,
    /// Center text vertically.
    #[default]
    Middle,
    /// Align text to the bottom edge.
    Bottom,
}

/// Describes text layout requirements for a widget.
///
/// This is a declarative description of text that needs to be rendered.
/// The actual rendering (shaping, atlas lookup) is performed by the
/// application layer using Lumina's `TextRenderer`.
#[derive(Debug, Clone)]
pub struct TextLayout {
    /// The text content to render.
    pub content: String,
    /// Font size in logical pixels.
    pub font_size: f32,
    /// Line height in logical pixels.
    pub line_height: f32,
    /// Text color.
    pub color: [f32; 4],
    /// Horizontal alignment within bounds.
    pub align: TextAlign,
    /// Vertical alignment within bounds.
    pub vertical_align: TextVerticalAlign,
    /// Maximum width for wrapping (None = no wrapping).
    pub max_width: Option<f32>,
    /// Whether to truncate with ellipsis if text overflows.
    pub truncate: bool,
}

impl TextLayout {
    /// Creates a new text layout with default settings.
    ///
    /// Defaults:
    /// - Font size: 14.0
    /// - Line height: 1.2x font size (16.8)
    /// - Color: white (1, 1, 1, 1)
    /// - Align: Left
    /// - Vertical align: Middle
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            font_size: 14.0,
            line_height: 16.8,
            color: [1.0, 1.0, 1.0, 1.0],
            align: TextAlign::Left,
            vertical_align: TextVerticalAlign::Middle,
            max_width: None,
            truncate: false,
        }
    }

    /// Sets the font size in logical pixels.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        // Update line height to maintain 1.2x ratio by default
        self.line_height = size * 1.2;
        self
    }

    /// Sets the line height in logical pixels.
    pub fn line_height(mut self, height: f32) -> Self {
        self.line_height = height;
        self
    }

    /// Sets the text color from RGBA components.
    pub fn color(mut self, rgba: [f32; 4]) -> Self {
        self.color = rgba;
        self
    }

    /// Sets the text color from a `Color`.
    pub fn color_value(mut self, color: Color) -> Self {
        self.color = [color.r, color.g, color.b, color.a];
        self
    }

    /// Sets the horizontal text alignment.
    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Sets the vertical text alignment.
    pub fn vertical_align(mut self, align: TextVerticalAlign) -> Self {
        self.vertical_align = align;
        self
    }

    /// Sets the maximum width for text wrapping.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width);
        self
    }

    /// Enables truncation with ellipsis when text overflows.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }
}

/// Creates a [`TextInstance`] with sensible defaults.
///
/// This is a convenience function for creating text instances when you have
/// the position, size, UV coordinates, and color.
///
/// # Arguments
/// * `position` - Top-left position [x, y] in logical pixels
/// * `size` - Size [width, height] in logical pixels
/// * `uv` - UV coordinates [u0, v0, u1, v1] from glyph atlas
/// * `color` - Text color [r, g, b, a]
#[inline]
pub fn text_instance(
    position: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    color: [f32; 4],
) -> TextInstance {
    TextInstance::new(position, size, uv, color)
}

/// Creates a [`TextInstance`] with skew (for italic effect).
///
/// # Arguments
/// * `position` - Top-left position [x, y] in logical pixels
/// * `size` - Size [width, height] in logical pixels
/// * `uv` - UV coordinates [u0, v0, u1, v1] from glyph atlas
/// * `color` - Text color [r, g, b, a]
/// * `skew` - Skew factor (negative = italic left, e.g., -0.3)
#[inline]
pub fn text_instance_italic(
    position: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    color: [f32; 4],
    skew: f32,
) -> TextInstance {
    TextInstance::new(position, size, uv, color).skew(skew)
}

/// Calculates the position to center text within bounds.
///
/// # Arguments
/// * `bounds` - Container bounds [x, y, width, height]
/// * `text_width` - Measured text width (from `TextRenderer::measure()`)
/// * `text_height` - Measured text height (from `TextRenderer::measure()`)
///
/// # Returns
/// Position [x, y] for centered text.
pub fn position_text_centered(bounds: [f32; 4], text_width: f32, text_height: f32) -> [f32; 2] {
    let [x, y, w, h] = bounds;
    [
        x + (w - text_width) / 2.0,
        y + (h - text_height) / 2.0,
    ]
}

/// Calculates the position for text with specified alignment.
///
/// # Arguments
/// * `bounds` - Container bounds [x, y, width, height]
/// * `text_width` - Measured text width (from `TextRenderer::measure()`)
/// * `text_height` - Measured text height (from `TextRenderer::measure()`)
/// * `h_align` - Horizontal alignment
/// * `v_align` - Vertical alignment
/// * `padding` - Padding from edges [left, top, right, bottom]
///
/// # Returns
/// Position [x, y] for the text.
pub fn position_text(
    bounds: [f32; 4],
    text_width: f32,
    text_height: f32,
    h_align: TextAlign,
    v_align: TextVerticalAlign,
    padding: [f32; 4],
) -> [f32; 2] {
    let [x, y, w, h] = bounds;
    let [pad_left, pad_top, pad_right, pad_bottom] = padding;

    let inner_w = w - pad_left - pad_right;
    let inner_h = h - pad_top - pad_bottom;

    let text_x = match h_align {
        TextAlign::Left => x + pad_left,
        TextAlign::Center => x + pad_left + (inner_w - text_width) / 2.0,
        TextAlign::Right => x + w - pad_right - text_width,
    };

    let text_y = match v_align {
        TextVerticalAlign::Top => y + pad_top,
        TextVerticalAlign::Middle => y + pad_top + (inner_h - text_height) / 2.0,
        TextVerticalAlign::Bottom => y + h - pad_bottom - text_height,
    };

    [text_x, text_y]
}

/// Estimates text width based on character count.
///
/// This is a rough approximation for layout purposes when the actual
/// text renderer is not available. For accurate measurements, use
/// `TextRenderer::measure()`.
///
/// # Arguments
/// * `text` - The text content
/// * `font_size` - Font size in logical pixels
/// * `avg_char_width_ratio` - Average character width as a ratio of font size (default: 0.55)
///
/// # Returns
/// Estimated text width in logical pixels.
pub fn estimate_text_width(text: &str, font_size: f32, avg_char_width_ratio: f32) -> f32 {
    text.chars().count() as f32 * font_size * avg_char_width_ratio
}

/// Estimates text width using default character width ratio.
///
/// Uses 0.55 as the default average character width ratio, which works
/// reasonably well for most Latin fonts.
pub fn estimate_text_width_default(text: &str, font_size: f32) -> f32 {
    estimate_text_width(text, font_size, 0.55)
}

/// Truncates text to fit within a maximum width, adding ellipsis.
///
/// This is an estimation-based truncation for when the actual text
/// renderer is not available. For accurate truncation, use the text
/// renderer's measurement capabilities.
///
/// # Arguments
/// * `text` - The text content
/// * `font_size` - Font size in logical pixels
/// * `max_width` - Maximum width in logical pixels
/// * `avg_char_width_ratio` - Average character width ratio (default: 0.55)
///
/// # Returns
/// Truncated text with ellipsis if needed.
pub fn truncate_text(
    text: &str,
    font_size: f32,
    max_width: f32,
    avg_char_width_ratio: f32,
) -> String {
    let char_width = font_size * avg_char_width_ratio;
    let ellipsis_width = char_width * 3.0; // "..." width

    let estimated_width = estimate_text_width(text, font_size, avg_char_width_ratio);

    if estimated_width <= max_width {
        return text.to_string();
    }

    // Calculate how many characters fit
    let available_width = max_width - ellipsis_width;
    if available_width <= 0.0 {
        return "...".to_string();
    }

    let max_chars = (available_width / char_width).floor() as usize;
    let truncated: String = text.chars().take(max_chars).collect();

    format!("{}...", truncated)
}

/// Truncates text using default character width ratio.
pub fn truncate_text_default(text: &str, font_size: f32, max_width: f32) -> String {
    truncate_text(text, font_size, max_width, 0.55)
}

/// Converts a `Color` to an RGBA array for text rendering.
#[inline]
pub fn color_to_rgba(color: Color) -> [f32; 4] {
    [color.r, color.g, color.b, color.a]
}

/// Darkens a color by the specified factor.
///
/// A factor of 0.0 returns the original color, 1.0 returns black.
/// Typical values: 0.1 for hover, 0.2 for press.
#[inline]
pub fn darken_color(color: Color, factor: f32) -> Color {
    let factor = factor.clamp(0.0, 1.0);
    let mult = 1.0 - factor;
    Color::srgba(
        color.r * mult,
        color.g * mult,
        color.b * mult,
        color.a,
    )
}

/// Lightens a color by the specified factor.
///
/// A factor of 0.0 returns the original color, 1.0 returns white.
/// Typical values: 0.1 for subtle highlights.
#[inline]
pub fn lighten_color(color: Color, factor: f32) -> Color {
    let factor = factor.clamp(0.0, 1.0);
    Color::srgba(
        color.r + (1.0 - color.r) * factor,
        color.g + (1.0 - color.g) * factor,
        color.b + (1.0 - color.b) * factor,
        color.a,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_layout_default() {
        let layout = TextLayout::new("Hello");
        assert_eq!(layout.content, "Hello");
        assert_eq!(layout.font_size, 14.0);
        assert_eq!(layout.color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(layout.align, TextAlign::Left);
    }

    #[test]
    fn text_layout_builder() {
        let layout = TextLayout::new("Hello")
            .font_size(16.0)
            .color([1.0, 0.0, 0.0, 1.0])
            .align(TextAlign::Center);

        assert_eq!(layout.font_size, 16.0);
        assert_eq!(layout.line_height, 19.2); // 16 * 1.2
        assert_eq!(layout.color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(layout.align, TextAlign::Center);
    }

    #[test]
    fn position_centered() {
        let bounds = [0.0, 0.0, 100.0, 50.0];
        let pos = position_text_centered(bounds, 40.0, 20.0);
        assert_eq!(pos, [30.0, 15.0]);
    }

    #[test]
    fn position_with_alignment() {
        let bounds = [10.0, 20.0, 100.0, 50.0];
        let padding = [5.0, 5.0, 5.0, 5.0];

        // Left, Top
        let pos = position_text(bounds, 40.0, 20.0, TextAlign::Left, TextVerticalAlign::Top, padding);
        assert_eq!(pos, [15.0, 25.0]);

        // Center, Middle
        let pos = position_text(bounds, 40.0, 20.0, TextAlign::Center, TextVerticalAlign::Middle, padding);
        assert_eq!(pos, [40.0, 35.0]); // 10+5+(90-40)/2, 20+5+(40-20)/2

        // Right, Bottom
        let pos = position_text(bounds, 40.0, 20.0, TextAlign::Right, TextVerticalAlign::Bottom, padding);
        assert_eq!(pos, [65.0, 45.0]); // 10+100-5-40, 20+50-5-20
    }

    #[test]
    fn estimate_width() {
        // "Hello" = 5 chars, 14px font, 0.55 ratio = 5 * 14 * 0.55 = 38.5
        let width = estimate_text_width_default("Hello", 14.0);
        assert!((width - 38.5).abs() < 0.01);
    }

    #[test]
    fn truncate_short_text() {
        // Text that fits should not be truncated
        let result = truncate_text_default("Hi", 14.0, 100.0);
        assert_eq!(result, "Hi");
    }

    #[test]
    fn truncate_long_text() {
        // Very short max width should result in just ellipsis
        let result = truncate_text_default("Hello World", 14.0, 20.0);
        assert!(result.ends_with("..."));
    }
}
