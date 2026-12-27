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
//! let mut icons = EmbeddedIconSet::new();
//! icons.register("file",     include_bytes!("icons/lucide/file.svg"));
//! icons.register("folder",   include_bytes!("icons/lucide/folder.svg"));
//! icons.register("search",   include_bytes!("icons/lucide/search.svg"));
//! icons.register("settings", include_bytes!("icons/lucide/settings.svg"));
//!
//! // 2. Use in any widget that accepts IconSource — each icon rasterizes
//! //    at the size it is displayed at, so any .size() is crisp.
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

#[cfg(feature = "svg")]
use std::collections::HashMap;

use lumina::{Color, Radius, Shortcut, TextureId, View};

use crate::alignment::Alignment;
use crate::theme::{
    ControlSize, ControlSizeSet, FocusIndicatorStyle, Theme, ThemeContext, current_control_size,
};

// =============================================================================
// Icon Source
// =============================================================================

/// Source for an icon's visual content.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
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
    /// crisp at any size.
    #[cfg(feature = "svg")]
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
}

impl IconThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        Self {
            text: theme.colors().text,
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
    mirror_in_rtl: bool,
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
        mirror_in_rtl: false,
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

    /// Mirrors this icon horizontally when built inside an RTL direction scope.
    ///
    /// Use for directional semantics (back/forward arrows, chevrons, list
    /// indent, sidebar toggles). Non-directional icons (checkmarks, clocks,
    /// media playback controls) should leave this `false` (default).
    pub fn mirror_in_rtl(mut self, mirror: bool) -> Self {
        self.mirror_in_rtl = mirror;
        self
    }

    /// Builds the icon into a [`View`].
    pub fn build(self) -> View {
        let theme_colors = self
            .theme_colors
            .unwrap_or_else(|| IconThemeColors::from_theme(&*ThemeContext::current_theme()));
        let color = self.color.unwrap_or(theme_colors.text);
        let flip_rtl = self.mirror_in_rtl && crate::current_direction().is_rtl();

        match self.source {
            IconSource::Glyph(ch) => {
                let ch = if flip_rtl {
                    mirror_directional_glyph(ch)
                } else {
                    ch
                };
                View::new()
                    .text(ch.to_string())
                    .font_size(self.size)
                    .text_color(color)
                    .text_centered()
                    .with_style(|s| s.height(self.size))
            }
            IconSource::Texture(texture_id) => {
                View::new().image_template(texture_id).with_style(|s| {
                    let s = s.width(self.size).height(self.size).background(color);
                    if flip_rtl {
                        s.scale_3d(-1.0, 1.0, 1.0)
                    } else {
                        s
                    }
                })
            }
            #[cfg(feature = "svg")]
            IconSource::Svg(svg_bytes) => View::new()
                .svg_image(white_filled(svg_bytes), true)
                .with_style(|s| {
                    let s = s.width(self.size).height(self.size).background(color);
                    if flip_rtl {
                        s.scale_3d(-1.0, 1.0, 1.0)
                    } else {
                        s
                    }
                }),
        }
    }
}

/// Mirrors common directional Unicode icon glyphs for RTL layouts.
pub(crate) fn mirror_directional_glyph(ch: char) -> char {
    match ch {
        '←' => '→',
        '→' => '←',
        '‹' => '›',
        '›' => '‹',
        '«' => '»',
        '»' => '«',
        '▸' => '◂',
        '◂' => '▸',
        '▶' => '◀',
        '◀' => '▶',
        '►' => '◄',
        '◄' => '►',
        '↩' => '↪',
        '↪' => '↩',
        '<' => '>',
        '>' => '<',
        '[' => ']',
        ']' => '[',
        '(' => ')',
        ')' => '(',
        other => other,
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
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    tooltip: Option<String>,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    tooltip_shortcut: Option<String>,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    tooltip_placement: Option<Alignment>,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    suppress_tooltip: bool,
    active: bool,
    disabled: bool,
    on_click: Option<Box<dyn Fn() + 'static>>,
    has_explicit_color: bool,
    has_explicit_size: bool,
    control_size: Option<ControlSize>,
    theme_colors: Option<IconButtonThemeColors>,
}

#[derive(Debug, Clone)]
struct IconButtonThemeColors {
    primary: Color,
    hover_overlay: Color,
    press_overlay: Color,
    focus_style: FocusIndicatorStyle,
    focus_ring: Color,
    focus_width: f32,
    focus_offset: f32,
    button_height: f32,
    density_scale: f32,
    sizes: ControlSizeSet,
}

impl IconButtonThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let focus = theme.focus_ring();
        let button = theme.button();
        Self {
            primary: colors.primary,
            hover_overlay: colors.hover_overlay,
            press_overlay: colors.press_overlay,
            focus_style: focus.style,
            focus_ring: focus.color,
            focus_width: focus.width,
            focus_offset: focus.offset,
            button_height: button.height,
            density_scale: theme.density().scale,
            sizes: ControlSizeSet::from_theme(theme, button.text),
        }
    }
}

/// Creates an icon button widget builder.
///
/// An icon button is an icon with hover/press visual feedback and an
/// accessibility label for screen readers. The label is also shown as a
/// tooltip on hover, since an icon alone rarely says what it does.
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
        tooltip: None,
        tooltip_shortcut: None,
        tooltip_placement: None,
        suppress_tooltip: false,
        active: false,
        disabled: false,
        on_click: None,
        has_explicit_color: false,
        has_explicit_size: false,
        control_size: None,
        theme_colors: None,
    }
}

impl IconButton {
    /// Sets tooltip text that differs from the accessibility label, e.g. to
    /// explain a precondition when disabled.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Displays a platform-aware keyboard shortcut hint in the button's hover
    /// tooltip (e.g. `"⌘S"` on macOS, `"Ctrl+S"` on Windows/Linux).
    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.tooltip_shortcut = Some(shortcut.display());
        self
    }

    /// Optionally displays a platform-aware keyboard shortcut hint in the
    /// button's hover tooltip.
    pub fn shortcut_opt(mut self, shortcut: Option<Shortcut>) -> Self {
        self.tooltip_shortcut = shortcut.map(|s| s.display());
        self
    }

    /// Displays a pre-formatted keyboard shortcut hint in the button's hover
    /// tooltip (e.g. `"←"` or `"Esc"`). An empty string clears the hint.
    pub fn shortcut_hint(mut self, hint: impl Into<String>) -> Self {
        let hint = hint.into();
        self.tooltip_shortcut = (!hint.is_empty()).then_some(hint);
        self
    }

    /// Sets the preferred placement for the built-in hover tooltip
    /// (default: [`Alignment::Top`]).
    pub fn tooltip_placement(mut self, placement: Alignment) -> Self {
        self.tooltip_placement = Some(placement);
        self
    }

    /// Disables the automatic hover tooltip derived from the accessibility
    /// label. Use when the icon button should show no tooltip at all (for
    /// example beside a visible text label or on a design canvas). Wrapping an
    /// `IconButton` directly in `Tooltip` already replaces the built-in tooltip
    /// in place without requiring `no_tooltip()`.
    pub fn no_tooltip(mut self) -> Self {
        self.suppress_tooltip = true;
        self
    }

    /// Sets an explicit icon size in logical pixels, overriding [`ControlSize`].
    pub fn size(mut self, size: f32) -> Self {
        self.icon = self.icon.size(size);
        self.has_explicit_size = true;
        self
    }

    /// Overrides the ambient [`ControlSize`] for this icon button.
    ///
    /// When no explicit pixel [`size`](Self::size) is set, the square button
    /// matches the row height of sibling [`Button`](super::Button) and
    /// [`Select`](super::Select) controls at the same tier.
    pub fn control_size(mut self, size: ControlSize) -> Self {
        self.control_size = Some(size);
        self
    }

    /// Sets the icon color.
    pub fn color(mut self, color: Color) -> Self {
        self.icon = self.icon.color(color);
        self.has_explicit_color = true;
        self
    }

    /// Marks this icon button as active/selected (e.g. the current navigation
    /// destination or an enabled toolbar toggle). Applies an accent pill
    /// background, accent icon tint, and `aria-checked` state.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets whether this icon button is disabled (dimmed, non-focusable, click
    /// handler suppressed).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the click handler for this icon button.
    ///
    /// Fires on pointer click as well as `Enter` / `Space` keyboard activation
    /// while focused, and is automatically suppressed when [`disabled`](Self::disabled)
    /// is `true`.
    pub fn on_click(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Sets the theme for styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.icon = self.icon.theme(theme);
        self.theme_colors = Some(IconButtonThemeColors::from_theme(theme));
        self
    }

    /// Builds the icon button into a [`View`].
    pub fn build(mut self) -> View {
        let theme_colors = self
            .theme_colors
            .unwrap_or_else(|| IconButtonThemeColors::from_theme(&*ThemeContext::current_theme()));
        let total_size = if self.has_explicit_size {
            let padding = (self.icon.size * 0.25).max(4.0);
            self.icon.size + padding * 2.0
        } else {
            let cs = self.control_size.unwrap_or_else(current_control_size);
            if cs == ControlSize::Regular {
                let padding = (self.icon.size * 0.25).max(4.0);
                self.icon.size + padding * 2.0
            } else {
                let resolved = theme_colors.sizes.get(cs);
                let box_size = resolved.metrics.resolve_row_height(
                    theme_colors.button_height,
                    resolved.font,
                    theme_colors.density_scale,
                );
                self.icon = self.icon.size((box_size * 0.55).round().max(12.0));
                box_size
            }
        };

        if self.active && !self.disabled && !self.has_explicit_color {
            self.icon = self.icon.color(theme_colors.primary);
        }
        let is_disabled = self.disabled;
        let icon_view = self.icon.build().with_style(move |s| {
            let s = s.pointer_events(false);
            if is_disabled { s.opacity(0.45) } else { s }
        });
        let slug = self.label.to_lowercase().replace(' ', "-");
        let base = if slug.is_empty() {
            "icon-button".to_string()
        } else {
            format!("icon-btn-{slug}")
        };
        let key = super::claim_scoped_key(&base, None);
        let active_bg = theme_colors.primary.with_alpha(0.16);
        let hover_bg = if self.active {
            theme_colors.primary.with_alpha(0.22)
        } else {
            theme_colors.hover_overlay
        };
        let is_active = self.active && !self.disabled;

        let mut view = View::new().key(key).child(icon_view).with_style(move |s| {
            let s = s
                .width(total_size)
                .height(total_size)
                .flex_shrink(0.0)
                .corner_radius(Radius::Px(total_size * 0.25))
                .justify(lumina::JustifyContent::Center)
                .align(lumina::AlignItems::Center);
            let s = if is_disabled {
                s
            } else {
                s.cursor(lumina::CursorStyle::Pointer)
            };
            if is_active {
                s.background(active_bg)
            } else {
                s
            }
        });

        if !self.disabled {
            view = view
                .hover_style(lumina::StyleOverride::new().background(hover_bg))
                .pressed_style(lumina::StyleOverride::new().background(theme_colors.press_overlay))
                .focusable(true)
                .transition(lumina::Transition::SNAPPY);
            view = super::focus::focus_on_itself(
                view,
                theme_colors.focus_style,
                theme_colors.focus_width,
                theme_colors.focus_ring,
                theme_colors.focus_offset,
            );
            if let Some(handler) = self.on_click.take() {
                view = view.on_click(handler);
            }
        }

        view = view
            .role(lumina::Role::Button)
            .label(&self.label)
            .a11y_disabled(self.disabled);
        if self.active {
            view = view.a11y_checked(true);
        }

        #[cfg(feature = "overlays")]
        if !self.suppress_tooltip {
            let text = self.tooltip.as_deref().unwrap_or(&self.label);
            let mut tip = crate::overlay::Tooltip::new(text).trigger(view);
            if let Some(shortcut) = self.tooltip_shortcut {
                tip = tip.shortcut(shortcut);
            }
            if let Some(placement) = self.tooltip_placement {
                tip = tip.placement(placement);
            }
            view = tip.build();
        }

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

/// An icon set of SVGs embedded in the binary.
///
/// Registration is a pure name → bytes mapping: there is no loading step, no
/// renderer access, and no rasterization size. Each icon rasterizes at the
/// size it is laid out at (× DPI) via the engine's post-layout resolve pass,
/// so it is crisp at every display size. Rendering the icons requires the
/// `svg` feature.
///
/// The set holds `&'static` bytes (`include_bytes!`); SVGs produced at
/// runtime go through [`View::svg_image`](lumina::View::svg_image) directly.
///
/// # Usage
///
/// ```ignore
/// let mut icons = EmbeddedIconSet::new();
/// icons.register("save", include_bytes!("icons/save.svg"));
/// icons.register("edit", include_bytes!("icons/edit.svg"));
///
/// if let Some(src) = icons.get("save") {
///     let view = icon(src).size(20.0).build();
/// }
/// ```
#[cfg(feature = "svg")]
#[derive(Default)]
pub struct EmbeddedIconSet {
    icons: HashMap<&'static str, &'static [u8]>,
}

#[cfg(feature = "svg")]
impl EmbeddedIconSet {
    /// Creates an empty icon set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an SVG icon by name.
    pub fn register(&mut self, name: &'static str, svg_data: &'static [u8]) -> &mut Self {
        self.icons.insert(name, svg_data);
        self
    }

    /// Returns the number of registered icons.
    pub fn len(&self) -> usize {
        self.icons.len()
    }

    /// Returns true if no icons have been registered.
    pub fn is_empty(&self) -> bool {
        self.icons.is_empty()
    }
}

#[cfg(feature = "svg")]
impl IconSet for EmbeddedIconSet {
    fn get(&self, name: &str) -> Option<IconSource> {
        self.icons.get(name).map(|bytes| IconSource::Svg(bytes))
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

    #[cfg(feature = "svg")]
    #[test]
    fn embedded_icon_set_get_returns_registered_bytes() {
        const SAVE: &[u8] = b"<svg>save</svg>";
        let mut set = EmbeddedIconSet::new();
        set.register("save", SAVE);
        set.register("edit", b"<svg>edit</svg>");
        assert_eq!(set.len(), 2);
        assert!(matches!(set.get("save"), Some(IconSource::Svg(bytes)) if bytes == SAVE));
    }

    #[cfg(feature = "svg")]
    #[test]
    fn embedded_icon_set_unknown_name_is_none() {
        let set = EmbeddedIconSet::new();
        assert!(set.is_empty());
        assert!(set.get("missing").is_none());
    }

    #[cfg(feature = "svg")]
    #[test]
    fn icon_set_trait_object() {
        let mut set = EmbeddedIconSet::new();
        set.register("save", b"<svg></svg>");
        let dyn_set: &dyn IconSet = &set;
        assert!(dyn_set.get("save").is_some());
        assert!(dyn_set.get("missing").is_none());
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn icon_button_shows_its_label_as_a_tooltip() {
        use crate::overlay::{OverlayRegistration, TooltipContent};

        let tooltip_text = |view: &View| match view.get_user_data::<OverlayRegistration>() {
            Some(OverlayRegistration::Tooltip(t)) => match &t.content {
                TooltipContent::Text(s) => s.clone(),
                TooltipContent::Custom(_) => panic!("text tooltip expected"),
            },
            _ => panic!("icon buttons register a tooltip"),
        };

        let plain = icon_button(IconSource::glyph('\u{2715}'), "Close").build();
        assert_eq!(tooltip_text(&plain), "Close");

        let custom = icon_button(IconSource::glyph('\u{2715}'), "Close")
            .tooltip("Close (Esc)")
            .build();
        assert_eq!(tooltip_text(&custom), "Close (Esc)");

        let suppressed = icon_button(IconSource::glyph('\u{2715}'), "Close")
            .no_tooltip()
            .build();
        assert!(
            suppressed
                .get_user_data::<crate::overlay::OverlayRegistration>()
                .is_none(),
            "no_tooltip() must suppress the automatic tooltip registration"
        );
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn icon_button_shortcut_and_tooltip_placement_configure_builtin_tooltip() {
        use crate::overlay::OverlayRegistration;
        use lumina::{Key, Modifier, Shortcut};

        let sc = Shortcut::new(Modifier::Primary, Key::S);
        let expected = sc.display();
        let with_shortcut = icon_button(IconSource::glyph('\u{2713}'), "Save")
            .shortcut(sc)
            .tooltip_placement(Alignment::Bottom)
            .build();
        let Some(OverlayRegistration::Tooltip(tip)) =
            with_shortcut.get_user_data::<OverlayRegistration>()
        else {
            panic!("icon button must register a tooltip");
        };
        assert_eq!(tip.shortcut.as_deref(), Some(expected.as_str()));
        assert_eq!(tip.placement, Alignment::Bottom);

        let with_hint = icon_button(IconSource::glyph('\u{25C2}'), "Previous")
            .shortcut_hint("←")
            .build();
        let Some(OverlayRegistration::Tooltip(hint_tip)) =
            with_hint.get_user_data::<OverlayRegistration>()
        else {
            panic!("icon button must register a tooltip");
        };
        assert_eq!(hint_tip.shortcut.as_deref(), Some("←"));

        let cleared_hint = icon_button(IconSource::glyph('\u{25C2}'), "Previous")
            .shortcut_hint("←")
            .shortcut_hint("")
            .build();
        let Some(OverlayRegistration::Tooltip(cleared_tip)) =
            cleared_hint.get_user_data::<OverlayRegistration>()
        else {
            panic!("icon button must register a tooltip");
        };
        assert_eq!(cleared_tip.shortcut, None);

        let opt_none = icon_button(IconSource::glyph('\u{2713}'), "Save")
            .shortcut_opt(None)
            .build();
        let Some(OverlayRegistration::Tooltip(opt_tip)) =
            opt_none.get_user_data::<OverlayRegistration>()
        else {
            panic!("icon button must register a tooltip");
        };
        assert_eq!(opt_tip.shortcut, None);
    }

    #[test]
    fn icon_button_center_hover_hits_button_and_duplicates_do_not_collide() {
        use lumina::{InteractionContext, PointerEvent, PointerEventKind, ViewTree};

        crate::widgets::reset_widget_keys();

        let close = crate::WidgetIcons::builtin().close;
        let root = crate::layout::vstack([
            icon_button(close, "Remove").size(12.0).build(),
            icon_button(close, "Remove").size(12.0).build(),
        ])
        .gap(lumina::Space::Md)
        .build();

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(100.0, 100.0).expect("layout");

        let mut buttons = Vec::new();
        tree.for_each_view(|v| {
            if v.a11y().role == lumina::Role::Button {
                buttons.push((v.id(), v.get_key().expect("keyed").to_string()));
            }
        });
        assert_eq!(buttons.len(), 2);
        assert_ne!(buttons[0].1, buttons[1].1);

        let b0 = tree.get_bounds(buttons[0].0).expect("first bounds");
        let mut ctx = InteractionContext::new();
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b0.x + b0.width * 0.5, b0.y + b0.height * 0.5),
            PointerEventKind::Move,
        );
        assert!(
            ctx.is_hovered(&buttons[0].1),
            "hovering center of icon button must hover the button, not be swallowed by its child icon"
        );
        assert!(!ctx.is_hovered(&buttons[1].1));
    }

    #[test]
    fn icon_button_active_applies_accent_background_and_checked_state() {
        let theme = crate::theme::FrostedTheme::new();
        let close = crate::WidgetIcons::builtin().close;

        let inactive = icon_button(close, "Home")
            .no_tooltip()
            .theme(&theme)
            .build();
        assert_eq!(inactive.a11y().checked, None);

        let active = icon_button(close, "Home")
            .no_tooltip()
            .theme(&theme)
            .active(true)
            .build();
        assert_eq!(active.a11y().checked, Some(true));
        let active_id = active.id();
        let tree = lumina::ViewTree::new(active).expect("tree");
        let bg = tree
            .get_style(active_id)
            .map(|s| s.background)
            .expect("active icon button style");
        assert!(bg.alpha() > 0.05 && bg.alpha() < 0.3);
    }

    #[test]
    fn icon_button_on_click_fires_on_pointer_and_keyboard_and_skips_when_disabled() {
        use std::cell::Cell;
        use std::rc::Rc;

        use lumina::{
            InteractionContext, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind, ViewTree,
        };

        crate::widgets::reset_widget_keys();

        let hits = Rc::new(Cell::new(0u32));
        let blocked = Rc::new(Cell::new(0u32));

        let root = crate::layout::vstack([
            icon_button(IconSource::glyph('\u{2715}'), "Close")
                .size(16.0)
                .on_click({
                    let hits = hits.clone();
                    move || hits.set(hits.get() + 1)
                })
                .build(),
            icon_button(IconSource::glyph('\u{2715}'), "Disabled Close")
                .size(16.0)
                .disabled(true)
                .on_click({
                    let blocked = blocked.clone();
                    move || blocked.set(blocked.get() + 1)
                })
                .build(),
        ])
        .gap(lumina::Space::Md)
        .build();

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(120.0, 120.0).expect("layout");

        let mut buttons = Vec::new();
        tree.for_each_view(|v| {
            if v.a11y().role == lumina::Role::Button {
                buttons.push((v.id(), v.get_key().expect("keyed").to_string()));
            }
        });
        assert_eq!(buttons.len(), 2);

        let b0 = tree.get_bounds(buttons[0].0).expect("enabled bounds");
        let b1 = tree.get_bounds(buttons[1].0).expect("disabled bounds");
        let mut ctx = InteractionContext::new();

        // Pointer click on enabled button fires handler.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b0.x + b0.width * 0.5, b0.y + b0.height * 0.5),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b0.x + b0.width * 0.5, b0.y + b0.height * 0.5),
            PointerEventKind::Up,
        );
        assert_eq!(hits.get(), 1);

        // Pointer click on disabled button does NOT fire handler.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b1.x + b1.width * 0.5, b1.y + b1.height * 0.5),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b1.x + b1.width * 0.5, b1.y + b1.height * 0.5),
            PointerEventKind::Up,
        );
        assert_eq!(blocked.get(), 0);

        // Keyboard focus + Enter/Space activates enabled button.
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert_eq!(ctx.focused(), Some(buttons[0].1.as_str()));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Enter, Modifiers::default()));
        assert_eq!(hits.get(), 2);
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Space, Modifiers::default()));
        assert_eq!(hits.get(), 3);
    }
}
