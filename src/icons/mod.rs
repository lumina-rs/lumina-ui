//! Built-in SVG icons for widget chrome.
//!
//! Provides pre-rasterized icon textures for standard widget elements like
//! chevrons, close buttons, and checkmarks. Icons are rasterized once at
//! application startup via [`WidgetIcons::load()`] and referenced by
//! [`TextureId`](lumina::TextureId) during widget building.
//!
//! # Usage
//!
//! ```ignore
//! // At app init, after renderer is ready:
//! let icons = WidgetIcons::load(&mut renderer, 24);
//!
//! // Use in widgets — color is applied at render time:
//! let close_view = icon(IconSource::Texture(icons.close))
//!     .size(16.0)
//!     .color(Color::WHITE)
//!     .build();
//! ```
//!
//! # Tinting
//!
//! Icons are rasterized in white and tinted at render time via Lumina's
//! template rendering mode. The texture alpha acts as a stencil for the
//! fill color set on the view. This means a single set of textures works
//! with any theme — color is applied dynamically via `icon().color()`.

use lumina::TextureId;

// =============================================================================
// SVG Data (embedded at compile time)
// =============================================================================

/// Chevron pointing down — used for select dropdowns, collapsible sections.
pub const CHEVRON_DOWN_SVG: &[u8] = include_bytes!("chevron_down.svg");

/// Chevron pointing right — used for tree view collapsed nodes.
pub const CHEVRON_RIGHT_SVG: &[u8] = include_bytes!("chevron_right.svg");

/// Close/dismiss X — used for toast dismiss, dialog close, tag removal.
pub const CLOSE_SVG: &[u8] = include_bytes!("close.svg");

/// Checkmark — used for menu checked items, checkbox indicator.
pub const CHECKMARK_SVG: &[u8] = include_bytes!("checkmark.svg");

/// Disclosure triangle pointing right — smaller chevron for tree items and submenus.
pub const DISCLOSURE_RIGHT_SVG: &[u8] = include_bytes!("disclosure_right.svg");

/// Disclosure triangle pointing down — for expanded tree items.
pub const DISCLOSURE_DOWN_SVG: &[u8] = include_bytes!("disclosure_down.svg");

/// Sort ascending arrow — compact upward chevron for table column headers.
pub const SORT_ASC_SVG: &[u8] = include_bytes!("sort_asc.svg");

/// Sort descending arrow — compact downward chevron for table column headers.
pub const SORT_DESC_SVG: &[u8] = include_bytes!("sort_desc.svg");

// =============================================================================
// Widget Icons
// =============================================================================

/// Pre-loaded textures for standard widget icons.
///
/// Created via [`WidgetIcons::load()`], which rasterizes embedded SVGs
/// in white at the renderer's current DPI scale. All fields are [`TextureId`]
/// values ready for use with [`IconSource::Texture`](crate::IconSource).
///
/// # Tinting
///
/// Icons are rasterized in white and tinted at render time via template
/// rendering. Set the desired color with `icon(source).color(my_color)`.
/// A single set of textures works across all themes.
#[derive(Debug, Clone, Copy)]
pub struct WidgetIcons {
    /// Chevron pointing down (select triggers, collapsible headers).
    pub chevron_down: TextureId,
    /// Chevron pointing right (collapsed tree nodes).
    pub chevron_right: TextureId,
    /// Close X (toast dismiss, dialog close).
    pub close: TextureId,
    /// Checkmark (menu checked state).
    pub checkmark: TextureId,
    /// Small disclosure arrow pointing right (submenus, collapsed items).
    pub disclosure_right: TextureId,
    /// Small disclosure arrow pointing down (expanded items).
    pub disclosure_down: TextureId,
    /// Sort ascending arrow (table column headers).
    pub sort_asc: TextureId,
    /// Sort descending arrow (table column headers).
    pub sort_desc: TextureId,
}

impl WidgetIcons {
    /// Rasterizes all built-in icons in white at the given size.
    ///
    /// Call this once after the renderer is initialized. Icons are rasterized
    /// in white and tinted at render time via template rendering — a single
    /// set of textures works with any theme.
    ///
    /// `size` is in logical pixels; the actual texture is scaled by DPI.
    ///
    /// Requires the `svg` feature.
    #[cfg(feature = "svg")]
    pub fn load(
        renderer: &mut lumina::Renderer,
        size: u32,
    ) -> Option<Self> {
        let scale = renderer.scale_factor();

        Some(Self {
            chevron_down: load_white_svg_renderer(renderer, CHEVRON_DOWN_SVG, size, scale)?,
            chevron_right: load_white_svg_renderer(renderer, CHEVRON_RIGHT_SVG, size, scale)?,
            close: load_white_svg_renderer(renderer, CLOSE_SVG, size, scale)?,
            checkmark: load_white_svg_renderer(renderer, CHECKMARK_SVG, size, scale)?,
            disclosure_right: load_white_svg_renderer(renderer, DISCLOSURE_RIGHT_SVG, size, scale)?,
            disclosure_down: load_white_svg_renderer(renderer, DISCLOSURE_DOWN_SVG, size, scale)?,
            sort_asc: load_white_svg_renderer(renderer, SORT_ASC_SVG, size, scale)?,
            sort_desc: load_white_svg_renderer(renderer, SORT_DESC_SVG, size, scale)?,
        })
    }

    /// Rasterizes all built-in icons for headless/testing contexts.
    ///
    /// Equivalent to [`load()`](Self::load) but works with a
    /// [`HeadlessContext`](lumina::backend::headless::HeadlessContext) instead
    /// of a windowed [`Renderer`](lumina::Renderer).
    ///
    /// `scale_factor` is the DPI multiplier (typically `1.0` for tests).
    ///
    /// Requires the `svg` feature.
    #[cfg(feature = "svg")]
    pub fn load_headless(
        ctx: &mut lumina::backend::headless::HeadlessContext,
        size: u32,
        scale_factor: f32,
    ) -> Option<Self> {
        tracing::debug!(size, scale_factor, "Loading widget icons (headless)");

        Some(Self {
            chevron_down: load_white_svg_headless(ctx, CHEVRON_DOWN_SVG, size, scale_factor)?,
            chevron_right: load_white_svg_headless(ctx, CHEVRON_RIGHT_SVG, size, scale_factor)?,
            close: load_white_svg_headless(ctx, CLOSE_SVG, size, scale_factor)?,
            checkmark: load_white_svg_headless(ctx, CHECKMARK_SVG, size, scale_factor)?,
            disclosure_right: load_white_svg_headless(ctx, DISCLOSURE_RIGHT_SVG, size, scale_factor)?,
            disclosure_down: load_white_svg_headless(ctx, DISCLOSURE_DOWN_SVG, size, scale_factor)?,
            sort_asc: load_white_svg_headless(ctx, SORT_ASC_SVG, size, scale_factor)?,
            sort_desc: load_white_svg_headless(ctx, SORT_DESC_SVG, size, scale_factor)?,
        })
    }
}

/// Rasterizes an SVG with `currentColor` replaced by white (windowed renderer).
#[cfg(feature = "svg")]
fn load_white_svg_renderer(
    renderer: &mut lumina::Renderer,
    svg_data: &[u8],
    size: u32,
    scale: f32,
) -> Option<TextureId> {
    let svg_str = std::str::from_utf8(svg_data).ok()?;
    let colored = svg_str.replace("currentColor", "#ffffff");

    renderer
        .load_svg_texture(colored.as_bytes(), size, size, scale, None)?
        .ok()
}

/// Rasterizes an SVG with `currentColor` replaced by white (headless context).
#[cfg(feature = "svg")]
fn load_white_svg_headless(
    ctx: &mut lumina::backend::headless::HeadlessContext,
    svg_data: &[u8],
    size: u32,
    scale: f32,
) -> Option<TextureId> {
    let svg_str = std::str::from_utf8(svg_data).ok()?;
    let colored = svg_str.replace("currentColor", "#ffffff");

    ctx.load_svg_texture(colored.as_bytes(), size, size, scale, None)?
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_constants_are_valid_utf8() {
        // All SVGs must be valid UTF-8 for currentColor replacement
        assert!(std::str::from_utf8(CHEVRON_DOWN_SVG).is_ok());
        assert!(std::str::from_utf8(CHEVRON_RIGHT_SVG).is_ok());
        assert!(std::str::from_utf8(CLOSE_SVG).is_ok());
        assert!(std::str::from_utf8(CHECKMARK_SVG).is_ok());
        assert!(std::str::from_utf8(DISCLOSURE_RIGHT_SVG).is_ok());
        assert!(std::str::from_utf8(DISCLOSURE_DOWN_SVG).is_ok());
        assert!(std::str::from_utf8(SORT_ASC_SVG).is_ok());
        assert!(std::str::from_utf8(SORT_DESC_SVG).is_ok());
    }

    #[test]
    fn svg_constants_contain_current_color() {
        // All SVGs should use currentColor for tinting
        let svgs = [
            CHEVRON_DOWN_SVG,
            CHEVRON_RIGHT_SVG,
            CLOSE_SVG,
            CHECKMARK_SVG,
            DISCLOSURE_RIGHT_SVG,
            DISCLOSURE_DOWN_SVG,
            SORT_ASC_SVG,
            SORT_DESC_SVG,
        ];
        for svg in &svgs {
            let s = std::str::from_utf8(svg).unwrap();
            assert!(
                s.contains("currentColor"),
                "SVG missing currentColor: {s}"
            );
        }
    }

    #[test]
    fn widget_icons_is_copy() {
        // WidgetIcons should be Copy for easy passing around
        fn assert_copy<T: Copy>() {}
        assert_copy::<WidgetIcons>();
    }
}
