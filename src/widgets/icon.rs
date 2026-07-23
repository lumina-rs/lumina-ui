//! Icon widget for displaying vector icons, glyphs, and textures.
//!
//! Icons can come from three sources:
//! - **SVG bytes**: Rasterized at the laid-out display size (requires the `svg` feature)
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
//!
//! # Using Third-Party Icon Sets (Lucide, Material, etc.)
//!
//! Use [`EmbeddedIconSet`] to bundle SVG icons from any icon library. Download
//! the SVG files into your project and register them at compile time:
//!
//! ```ignore
//! use lumina_ui::widgets::EmbeddedIconSet;
//!
//! // 1. Create the set and register SVGs (at compile time via include_bytes!)
//! let mut icons = EmbeddedIconSet::new(24); // 24×24 default size
//! icons.register("file",     include_bytes!("icons/lucide/file.svg"));
//! icons.register("folder",   include_bytes!("icons/lucide/folder.svg"));
//! icons.register("search",   include_bytes!("icons/lucide/search.svg"));
//! icons.register("settings", include_bytes!("icons/lucide/settings.svg"));
//!
//! // 2. Rasterize to GPU textures (once, after renderer init)
//! icons.load(&mut renderer);
//!
//! // 3. Use in any widget that accepts IconSource
//! let search_icon = icons.get("search").unwrap();
//! let view = icon(search_icon).size(20.0).color(Color::WHITE).build();
//!
//! // Works with icon_button, MenuItem::icon(), Button::icon(), etc.
//! let btn = icon_button(icons.get("settings").unwrap(), "Settings").build();
//! ```
//!
//! For **Material Icons**, **Lucide**, **Heroicons**, or **Tabler Icons**:
//! download the SVG files from the icon set's repository, place them in your
//! project (e.g., `src/icons/`), and register each with `include_bytes!`.
//! Template rendering tints the icons to match your theme automatically.

use std::collections::HashMap;

use lumina::{Color, TextureId, View};

use crate::theme::{Theme, ThemeContext};

// =============================================================================
// Icon Source
// =============================================================================

/// Source for an icon's visual content.
#[derive(Debug, Clone, Copy)]
pub enum IconSource {
    /// A Unicode glyph character (e.g., '✕', '⚙', '★').
    ///
    /// Uses the current font. Simple and always available, but limited
    /// to characters in the font and inconsistent sizing across fonts.
    Glyph(char),

    /// A pre-loaded GPU texture from [`TextureManager`](lumina::TextureManager).
    ///
    /// Use this when you've already rasterized an SVG or loaded an image.
    /// The texture blurs if displayed larger than it was rasterized —
    /// prefer [`Svg`](Self::Svg) for resolution independence.
    Texture(TextureId),

    /// Raw SVG bytes rasterized at the icon's laid-out size.
    ///
    /// Requires the `svg` feature. The SVG rasterizes after layout at the
    /// displayed size × DPI and is cached by content and size, so it is
    /// crisp at any size. Without the feature it renders a placeholder.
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
    theme_colors: Option<IconThemeColors>,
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
        theme_colors: None,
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
    /// For glyph icons, this is the text color. For texture icons,
    /// template rendering is used to tint the texture's alpha channel
    /// with this color (requires textures rasterized in white).
    ///
    /// Default uses the theme's text color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the theme for styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_colors = Some(IconThemeColors::from_theme(theme));
        self
    }

    /// Builds the icon into a [`View`].
    pub fn build(self) -> View {
        let theme_colors = self
            .theme_colors
            .unwrap_or_else(|| IconThemeColors::from_theme(&*ThemeContext::current_theme()));
        let color = self.color.unwrap_or(theme_colors.text);

        match self.source {
            IconSource::Glyph(ch) => View::new()
                .text(ch.to_string())
                .font_size(self.size)
                .text_color(color)
                .font_family(theme_colors.font_family)
                .text_centered()
                .with_style(|s| s.height(self.size)),
            IconSource::Texture(texture_id) => View::new()
                .image_template(texture_id)
                .with_style(|s| s.width(self.size).height(self.size).background(color)),
            #[cfg(feature = "svg")]
            IconSource::Svg(svg_bytes) => View::new()
                .svg_image(white_filled(svg_bytes), true)
                .with_style(|s| s.width(self.size).height(self.size).background(color)),
            #[cfg(not(feature = "svg"))]
            IconSource::Svg(_) => View::new().with_style(|s| {
                s.width(self.size)
                    .height(self.size)
                    .background(color.with_alpha(0.2))
            }),
        }
    }
}

impl From<Icon> for View {
    fn from(icon: Icon) -> Self {
        icon.build()
    }
}

/// Replaces `currentColor` with white so the rasterized alpha+white output
/// works as a template stencil tinted by the view's background color.
/// Same content always produces the same bytes, so the engine's content+size
/// cache still deduplicates across builds.
#[cfg(feature = "svg")]
fn white_filled(svg: &[u8]) -> Vec<u8> {
    match std::str::from_utf8(svg) {
        Ok(s) => s.replace("currentColor", "#ffffff").into_bytes(),
        Err(_) => svg.to_vec(),
    }
}

// =============================================================================
// Icon Button
// =============================================================================

/// Builder for icon buttons (icon with hover/press feedback and accessibility).
pub struct IconButton {
    icon: Icon,
    label: String,
    theme_colors: Option<IconButtonThemeColors>,
}

#[derive(Debug, Clone)]
struct IconButtonThemeColors {
    hover_overlay: Color,
    press_overlay: Color,
    focus_ring: Color,
    focus_width: f32,
    focus_offset: f32,
}

impl IconButtonThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let focus = theme.focus_ring();
        Self {
            hover_overlay: colors.hover_overlay,
            press_overlay: colors.press_overlay,
            focus_ring: colors.focus_ring,
            focus_width: focus.width,
            focus_offset: focus.offset,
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
///     .on_click(|| {});
/// ```
pub fn icon_button(source: IconSource, label: impl Into<String>) -> IconButton {
    IconButton {
        icon: icon(source),
        label: label.into(),
        theme_colors: None,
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
        self.theme_colors = Some(IconButtonThemeColors::from_theme(theme));
        self
    }

    /// Builds the icon button into a [`View`].
    pub fn build(self) -> View {
        let theme_colors = self
            .theme_colors
            .unwrap_or_else(|| IconButtonThemeColors::from_theme(&*ThemeContext::current_theme()));
        let padding = (self.icon.size * 0.25).max(4.0);
        let total_size = self.icon.size + padding * 2.0;

        let icon_view = self.icon.build();

        let mut view = View::new()
            .child(icon_view)
            .with_style(|s| {
                s.width(total_size)
                    .height(total_size)
                    .corner_radius(total_size * 0.25)
                    .justify(lumina::JustifyContent::Center)
                    .align(lumina::AlignItems::Center)
                    .cursor(lumina::CursorStyle::Pointer)
            })
            .hover_style(lumina::StyleOverride::new().background(theme_colors.hover_overlay))
            .pressed_style(lumina::StyleOverride::new().background(theme_colors.press_overlay))
            .focusable(true)
            .focused_style(
                lumina::StyleOverride::new()
                    .outline(theme_colors.focus_width, theme_colors.focus_ring)
                    .outline_offset(theme_colors.focus_offset),
            )
            .transition(lumina::Transition::SNAPPY);

        {
            view = view.role(lumina::Role::Button).label(&self.label);
        }

        let _ = &self.label; // suppress unused warning when a11y is disabled

        view
    }
}

impl From<IconButton> for View {
    fn from(button: IconButton) -> Self {
        button.build()
    }
}

// =============================================================================
// Icon Set
// =============================================================================

/// Named icon lookup.
///
/// Provides a mapping from string names to [`IconSource`] values.
/// Use [`EmbeddedIconSet`] for SVG icon sets compiled into the binary.
///
/// # Example
///
/// ```ignore
/// fn toolbar(icons: &dyn IconSet) -> View {
///     let save_icon = icons.get("save").unwrap_or(IconSource::glyph('?'));
///     icon(save_icon).size(20.0).build()
/// }
/// ```
pub trait IconSet {
    /// Returns the icon source for the given name, or `None` if not found.
    fn get(&self, name: &str) -> Option<IconSource>;
}

// =============================================================================
// Embedded Icon Set
// =============================================================================

/// An icon set of SVGs embedded in the binary, rasterized to textures at load time.
///
/// # Usage
///
/// ```ignore
/// // 1. Create and register icons
/// let mut icons = EmbeddedIconSet::new(24);
/// icons.register("save", include_bytes!("icons/save.svg"));
/// icons.register("edit", include_bytes!("icons/edit.svg"));
///
/// // 2. Load textures once the renderer is available
/// icons.load(&mut renderer);
///
/// // 3. Use in widgets
/// if let Some(src) = icons.get("save") {
///     let view = icon(src).size(20.0).build();
/// }
/// ```
pub struct EmbeddedIconSet {
    default_size: u32,
    pending: Vec<IconEntry>,
    loaded: HashMap<&'static str, TextureId>,
}

// Consumed by the svg rasterization path; inert metadata without it.
#[cfg_attr(not(feature = "svg"), allow(dead_code))]
struct IconEntry {
    name: &'static str,
    svg_data: &'static [u8],
    size: u32,
}

impl EmbeddedIconSet {
    /// Creates a new icon set with the given default rasterization size.
    ///
    /// Icons are rasterized as square textures at `size × size` logical pixels,
    /// scaled by the renderer's DPI factor during [`load()`](Self::load).
    pub fn new(default_size: u32) -> Self {
        Self {
            default_size,
            pending: Vec::new(),
            loaded: HashMap::new(),
        }
    }

    /// Registers an SVG icon by name.
    ///
    /// The icon is not rasterized until [`load()`](Self::load) is called.
    pub fn register(&mut self, name: &'static str, svg_data: &'static [u8]) -> &mut Self {
        self.pending.push(IconEntry {
            name,
            svg_data,
            size: self.default_size,
        });
        self
    }

    /// Registers an SVG icon with a custom rasterization size.
    pub fn register_sized(
        &mut self,
        name: &'static str,
        svg_data: &'static [u8],
        size: u32,
    ) -> &mut Self {
        self.pending.push(IconEntry {
            name,
            svg_data,
            size,
        });
        self
    }

    /// Rasterizes all registered SVGs to GPU textures.
    ///
    /// Call this once after the renderer is initialized. Icons that fail
    /// to load are skipped with a warning printed to stderr.
    ///
    /// Returns the number of successfully loaded icons.
    #[cfg(feature = "svg")]
    pub fn load(&mut self, renderer: &mut lumina::Renderer) -> usize {
        let scale = renderer.scale_factor();
        let mut count = 0;

        for entry in self.pending.drain(..) {
            match renderer.load_svg_texture(
                entry.svg_data,
                entry.size,
                entry.size,
                scale,
                Some(entry.name),
            ) {
                Some(Ok(id)) => {
                    self.loaded.insert(entry.name, id);
                    count += 1;
                }
                Some(Err(e)) => {
                    eprintln!("lumina-ui: failed to load icon '{}': {e}", entry.name);
                }
                None => {
                    eprintln!("lumina-ui: renderer not ready for icon '{}'", entry.name);
                }
            }
        }

        count
    }

    /// Returns the number of loaded icons.
    pub fn len(&self) -> usize {
        self.loaded.len()
    }

    /// Returns true if no icons have been loaded.
    pub fn is_empty(&self) -> bool {
        self.loaded.is_empty()
    }
}

impl IconSet for EmbeddedIconSet {
    fn get(&self, name: &str) -> Option<IconSource> {
        self.loaded.get(name).copied().map(IconSource::Texture)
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

    // IconSet / EmbeddedIconSet tests

    #[test]
    fn embedded_icon_set_register() {
        let mut set = EmbeddedIconSet::new(24);
        set.register("save", b"<svg></svg>");
        set.register("edit", b"<svg></svg>");
        assert!(set.is_empty()); // not loaded yet
    }

    #[test]
    fn embedded_icon_set_get_before_load() {
        let set = EmbeddedIconSet::new(24);
        assert!(set.get("save").is_none());
    }

    #[test]
    fn embedded_icon_set_register_sized() {
        let mut set = EmbeddedIconSet::new(24);
        set.register_sized("large", b"<svg></svg>", 48);
        assert!(set.is_empty());
    }

    #[test]
    fn icon_set_trait_object() {
        let set = EmbeddedIconSet::new(24);
        let dyn_set: &dyn IconSet = &set;
        assert!(dyn_set.get("missing").is_none());
    }
}
