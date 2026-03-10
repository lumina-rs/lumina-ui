//! Icon widget for displaying vector icons, glyphs, and textures.
//!
//! Icons can come from three sources:
//! - **SVG bytes**: Rasterized at the requested size via `resvg` (requires lumina `svg` feature)
//! - **Glyphs**: Unicode characters from the current font
//! - **Textures**: Pre-loaded GPU textures from [`TextureManager`](lumina::TextureManager)
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{icon, IconSource};
//! use lumina::TextureId;
//!
//! // Glyph icon (always available, no SVG dependency)
//! let close = icon(IconSource::glyph('✕'))
//!     .size(16.0)
//!     .build();
//!
//! // Texture icon (pre-loaded via TextureManager)
//! let settings = icon(IconSource::Texture(settings_texture_id))
//!     .size(24.0)
//!     .build();
//! ```

use lumina::{Color, TextureId, View};

use crate::theme::{FrostedTheme, Theme};

// =============================================================================
// Icon Source
// =============================================================================

/// Source for an icon's visual content.
#[derive(Debug, Clone)]
pub enum IconSource {
    /// A Unicode glyph character (e.g., '✕', '⚙', '★').
    ///
    /// Uses the current font. Simple and always available, but limited
    /// to characters in the font and inconsistent sizing across fonts.
    Glyph(char),

    /// A pre-loaded GPU texture from [`TextureManager`](lumina::TextureManager).
    ///
    /// Use this when you've already rasterized an SVG or loaded an image.
    Texture(TextureId),

    /// Raw SVG bytes to be rasterized at display time.
    ///
    /// Requires the lumina `svg` feature. The SVG is rasterized once
    /// and cached as a texture.
    Svg(&'static [u8]),
}

impl IconSource {
    /// Creates a glyph icon source from a character.
    pub fn glyph(ch: char) -> Self {
        Self::Glyph(ch)
    }
}

// =============================================================================
// Theme Colors
// =============================================================================

#[derive(Debug, Clone)]
struct IconThemeColors {
    text: Color,
    font_family: String,
}

impl IconThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        Self {
            text: theme.colors().text,
            font_family: theme.font_family().to_string(),
        }
    }
}

// =============================================================================
// Icon Builder
// =============================================================================

/// Builder for icon widgets.
///
/// Created via [`icon()`]. Configure with `.size()`, `.color()`, `.theme()`,
/// then call `.build()` to produce a [`View`].
pub struct Icon {
    source: IconSource,
    size: f32,
    color: Option<Color>,
    theme_colors: IconThemeColors,
}

/// Creates an icon widget builder.
///
/// # Example
///
/// ```ignore
/// let close_icon = icon(IconSource::glyph('✕'))
///     .size(16.0)
///     .color(Color::WHITE)
///     .build();
/// ```
pub fn icon(source: IconSource) -> Icon {
    Icon {
        source,
        size: 24.0,
        color: None,
        theme_colors: IconThemeColors::from_theme(&FrostedTheme::new()),
    }
}

impl Icon {
    /// Sets the icon size in logical pixels (both width and height).
    ///
    /// Default is 24.0.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Sets the icon tint color.
    ///
    /// For glyph icons, this is the text color. For texture/SVG icons,
    /// this would be applied as a tint overlay (future enhancement).
    ///
    /// Default uses the theme's text color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the theme for styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_colors = IconThemeColors::from_theme(theme);
        self
    }

    /// Builds the icon into a [`View`].
    pub fn build(self) -> View {
        let color = self.color.unwrap_or(self.theme_colors.text);

        match self.source {
            IconSource::Glyph(ch) => {
                View::new()
                    .text(ch.to_string())
                    .font_size(self.size)
                    .text_color(color)
                    .font_family(self.theme_colors.font_family)
                    .with_style(|s| s
                        .width(self.size)
                        .height(self.size)
                        .justify(lumina::JustifyContent::Center)
                        .align(lumina::AlignItems::Center))
            }
            IconSource::Texture(texture_id) => {
                View::new()
                    .image(texture_id)
                    .with_style(|s| s
                        .width(self.size)
                        .height(self.size))
            }
            IconSource::Svg(_svg_bytes) => {
                // SVG icons require pre-rasterization via TextureManager::load_svg()
                // before creating the View. This variant exists to allow the source
                // enum to carry the data, but users should rasterize first and use
                // IconSource::Texture instead.
                //
                // A future API will accept a &TextureManager to do this automatically.
                View::new()
                    .with_style(|s| s
                        .width(self.size)
                        .height(self.size)
                        .background(color.with_alpha(0.2)))
            }
        }
    }
}

// =============================================================================
// Icon Button
// =============================================================================

/// Builder for icon buttons (icon with hover/press feedback and accessibility).
pub struct IconButton {
    icon: Icon,
    label: String,
    theme_colors: IconButtonThemeColors,
}

#[derive(Debug, Clone)]
struct IconButtonThemeColors {
    hover_overlay: Color,
    press_overlay: Color,
    focus_ring: Color,
}

impl IconButtonThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        Self {
            hover_overlay: colors.hover_overlay,
            press_overlay: colors.press_overlay,
            focus_ring: colors.focus_ring,
        }
    }
}

/// Creates an icon button widget builder.
///
/// An icon button is an icon with hover/press visual feedback and an
/// accessibility label for screen readers.
///
/// # Example
///
/// ```ignore
/// let close_btn = icon_button(IconSource::glyph('✕'), "Close")
///     .size(16.0)
///     .build()
///     .on_click(|_| EventResult::Consume);
/// ```
pub fn icon_button(source: IconSource, label: impl Into<String>) -> IconButton {
    let frosted = FrostedTheme::new();
    IconButton {
        icon: icon(source).theme(&frosted),
        label: label.into(),
        theme_colors: IconButtonThemeColors::from_theme(&frosted),
    }
}

impl IconButton {
    /// Sets the icon size.
    pub fn size(mut self, size: f32) -> Self {
        self.icon = self.icon.size(size);
        self
    }

    /// Sets the icon color.
    pub fn color(mut self, color: Color) -> Self {
        self.icon = self.icon.color(color);
        self
    }

    /// Sets the theme for styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.icon = self.icon.theme(theme);
        self.theme_colors = IconButtonThemeColors::from_theme(theme);
        self
    }

    /// Builds the icon button into a [`View`].
    pub fn build(self) -> View {
        let padding = (self.icon.size * 0.25).max(4.0);
        let total_size = self.icon.size + padding * 2.0;

        let icon_view = self.icon.build();

        let mut view = View::new()
            .child(icon_view)
            .with_style(|s| s
                .width(total_size)
                .height(total_size)
                .corner_radius(total_size * 0.25)
                .justify(lumina::JustifyContent::Center)
                .align(lumina::AlignItems::Center)
                .cursor(lumina::CursorStyle::Pointer))
            .hover_style(lumina::StyleOverride::new()
                .background(self.theme_colors.hover_overlay))
            .pressed_style(lumina::StyleOverride::new()
                .background(self.theme_colors.press_overlay))
            .transition(lumina::Transition::SNAPPY);

        #[cfg(feature = "a11y")]
        {
            view = view
                .role(lumina::Role::Button)
                .label(&self.label);
        }

        let _ = &self.label; // suppress unused warning when a11y is disabled

        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_source_glyph() {
        let src = IconSource::glyph('✕');
        assert!(matches!(src, IconSource::Glyph('✕')));
    }

    #[test]
    fn icon_source_texture() {
        let src = IconSource::Texture(TextureId(1));
        assert!(matches!(src, IconSource::Texture(TextureId(1))));
    }

    #[test]
    fn icon_default_size() {
        let i = icon(IconSource::glyph('★'));
        assert_eq!(i.size, 24.0);
    }

    #[test]
    fn icon_custom_size() {
        let i = icon(IconSource::glyph('★')).size(48.0);
        assert_eq!(i.size, 48.0);
    }

    #[test]
    fn icon_custom_color() {
        let i = icon(IconSource::glyph('★')).color(Color::RED);
        assert_eq!(i.color, Some(Color::RED));
    }

    #[test]
    fn icon_build_glyph() {
        let view = icon(IconSource::glyph('✕')).size(16.0).build();
        // Should have text content
        assert!(view.text_content().is_some());
        assert_eq!(view.text_content().unwrap().text, "✕");
    }

    #[test]
    fn icon_build_texture() {
        let view = icon(IconSource::Texture(TextureId(5))).build();
        // Should have no text content (it's a texture)
        assert!(view.text_content().is_none());
    }

    #[test]
    fn icon_button_builds() {
        let view = icon_button(IconSource::glyph('✕'), "Close")
            .size(16.0)
            .build();
        // Should have one child (the icon)
        assert_eq!(view.child_views().len(), 1);
    }
}
