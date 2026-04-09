//! View-based panel widget for grouping content.
//!
//! Panels are container views with configurable background, border, shadow,
//! corner radius, and optional glassmorphism effect. Use them for cards,
//! sections, and grouped content areas.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::panel;
//! use lumina::{View, Color};
//!
//! // Simple card
//! let card = panel()
//!     .build(vec![
//!         View::new().text("Card content"),
//!     ]);
//!
//! // Glass panel (frosted glass effect)
//! let glass = panel()
//!     .glass(20.0)
//!     .build(vec![
//!         View::new().text("Glass content"),
//!     ]);
//!
//! // Custom styled panel
//! let custom = panel()
//!     .corner_radius(16.0)
//!     .shadow(8.0)
//!     .build(vec![
//!         View::new().text("Custom panel"),
//!     ]);
//! ```

use lumina::{BackdropConfig, Color, Material, Style, View};

use crate::theme::{tonal_surface, ControlShape, ElevationStyle, Theme, ThemeContext};

// =============================================================================
// Panel Builder
// =============================================================================

/// A panel builder that creates a container `View` when finalized.
///
/// Use `panel()` to create a builder, configure it with chained methods,
/// then call `.build(children)` to produce the `View`.
pub struct Panel {
    corner_radius: Option<f32>,
    border_width: Option<f32>,
    border_color: Option<Color>,
    background: Option<Color>,
    shadow_softness: Option<f32>,
    shadow_color: Option<Color>,
    shadow_offset: Option<[f32; 2]>,
    padding: Option<f32>,
    glass_blur: Option<f32>,
    gap: Option<f32>,
    colors: Option<PanelThemeColors>,
}

/// Snapshot of theme data for panel rendering.
#[derive(Debug, Clone)]
struct PanelThemeColors {
    surface: Color,
    primary: Color,
    border: Color,
    shadow_color: Color,
    corner_radius: f32,
    padding: f32,
    gap: f32,
    shadow_softness: f32,
    glass_blur: f32,

    // Platform abstractions
    elevation_style: ElevationStyle,
    control_shape: ControlShape,
    density_scale: f32,
}

impl PanelThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.panel().debug_validate();
        let colors = theme.colors();
        let panel = theme.panel();
        let density = theme.density();
        Self {
            surface: panel.background.unwrap_or(colors.surface),
            primary: colors.primary,
            border: panel.border_color.unwrap_or(colors.border),
            shadow_color: panel.shadow_color.unwrap_or(Color::srgba(0.0, 0.0, 0.0, 0.15)),
            corner_radius: panel.corner_radius,
            padding: panel.padding,
            gap: panel.gap,
            shadow_softness: panel.shadow,
            glass_blur: panel.glass_blur,

            elevation_style: theme.elevation_style(),
            control_shape: theme.control_shape(),
            density_scale: density.scale,
        }
    }
}

impl Panel {
    /// Creates a new panel builder.
    fn new() -> Self {
        Self {
            corner_radius: None,
            border_width: None,
            border_color: None,
            background: None,
            shadow_softness: None,
            shadow_color: None,
            shadow_offset: None,
            padding: None,
            glass_blur: None,
            gap: None,
            colors: None,
        }
    }

    /// Sets the theme for this panel.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(PanelThemeColors::from_theme(theme));
        self
    }

    /// Sets the corner radius.
    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = Some(radius);
        self
    }

    /// Sets the border.
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.border_width = Some(width);
        self.border_color = Some(color);
        self
    }

    /// Sets the background color.
    ///
    /// Overrides the theme's surface color.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Adds a box shadow.
    pub fn shadow(mut self, softness: f32) -> Self {
        self.shadow_softness = Some(softness);
        self
    }

    /// Sets the shadow color.
    pub fn shadow_color(mut self, color: Color) -> Self {
        self.shadow_color = Some(color);
        self
    }

    /// Sets the internal padding.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets the gap between children.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Enables glassmorphism (backdrop blur) effect.
    ///
    /// The `blur` value controls the blur radius in pixels. Typical values
    /// are 10-40. When glass is enabled, the panel background should be
    /// semi-transparent to let the blur show through.
    pub fn glass(mut self, blur: f32) -> Self {
        self.glass_blur = Some(blur);
        self
    }

    /// Builds the panel `View` with the given child views.
    pub fn build(mut self, children: Vec<View>) -> View {
        let colors = self.colors.take().unwrap_or_else(||
            PanelThemeColors::from_theme(&*ThemeContext::current_theme())
        );
        let tc = &colors;
        let density = tc.density_scale;

        // Resolve corner radius from ControlShape
        let radius = self.corner_radius.unwrap_or_else(|| match tc.control_shape {
            ControlShape::Rounded { radius } => radius,
            ControlShape::Pill => tc.corner_radius, // Pill doesn't make sense for panels; fallback
            ControlShape::Sharp => 0.0,
            ControlShape::Squircle { radius } => radius,
        });

        let pad = self.padding.unwrap_or(tc.padding) * density;
        let border_w = self.border_width.unwrap_or(0.0);
        let border_c = self.border_color.unwrap_or(tc.border);
        let shadow_s = self.shadow_softness.unwrap_or(tc.shadow_softness);
        let shadow_c = self.shadow_color.unwrap_or(tc.shadow_color);

        // Resolve background based on ElevationStyle
        let bg = self.background.unwrap_or_else(|| match tc.elevation_style {
            ElevationStyle::Tonal => {
                // Material 3 tonal elevation: tint the surface at ~1dp for cards
                tonal_surface(tc.surface, tc.primary, 1.0)
            }
            _ => tc.surface,
        });

        let mut style = Style::new()
            .column()
            .background(bg)
            .corner_radius(radius)
            .padding(pad);

        if border_w > 0.0 {
            style = style.border(border_w, border_c);
        }

        // Resolve the effective backdrop blur. Builder override > theme default >
        // ElevationStyle::Blur fallback.
        let effective_blur = self.glass_blur.unwrap_or(tc.glass_blur);
        let blur = if effective_blur > 0.0 {
            effective_blur
        } else if matches!(tc.elevation_style, ElevationStyle::Blur) {
            // Backdrop blur for vibrancy (macOS / Windows acrylic).
            20.0
        } else {
            0.0
        };

        // Drop shadow path — only when this theme expresses elevation as shadow
        // and the blur path didn't claim the surface.
        if blur == 0.0
            && matches!(tc.elevation_style, ElevationStyle::Shadow)
            && shadow_s > 0.0
        {
            let offset = self.shadow_offset.unwrap_or([0.0, shadow_s / 4.0]);
            style = style.shadow(shadow_s, shadow_c, offset);
        }

        // Build the inline material. This must be done in ONE place because
        // `Style::with_material` clobbers any previously synthesized material,
        // and the renderer's view-tree pipeline only synthesizes a material from
        // `style.backdrop` / shadow / etc. when `inline_material` is None
        // (lumina/src/layout/view_tree_render.rs ~line 1344). If we set
        // `inline_material` for one effect (e.g. squircle) and then call
        // `style.backdrop(...)` afterwards, the backdrop flag is silently
        // dropped at render time. Combine both into a single material here.
        let needs_squircle = matches!(tc.control_shape, ControlShape::Squircle { .. })
            && self.corner_radius.is_none();
        if needs_squircle || blur > 0.0 {
            let mut mat = Material::new();
            if needs_squircle {
                mat = mat.corner_smoothing(0.6);
            }
            if blur > 0.0 {
                mat = mat.backdrop_blur(BackdropConfig::default().blur_radius(blur));
                // Also set the style flag so plan / hash / cache invalidation
                // see this surface as a backdrop participant.
                style = style.backdrop(blur);
            }
            style = style.with_material(mat);
        }

        let gap = self.gap.unwrap_or(tc.gap) * density;
        if gap > 0.0 {
            style = style.gap(gap);
        }

        View::new().style(style).children(children)
    }
}

impl From<Panel> for View {
    fn from(panel: Panel) -> Self {
        panel.build(vec![])
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a panel builder.
///
/// Panels are container views with themed background, border, shadow,
/// and optional glass blur.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::panel;
/// use lumina::View;
///
/// let card = panel()
///     .shadow(8.0)
///     .build(vec![
///         View::new().text("Content"),
///     ]);
///
/// // Glass panel
/// let glass = panel()
///     .glass(20.0)
///     .background(Color::WHITE.with_alpha(0.6))
///     .build(vec![
///         View::new().text("Frosted glass content"),
///     ]);
/// ```
pub fn panel() -> Panel {
    Panel::new()
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    #[test]
    fn panel_creates_view() {
        let view = panel().build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_with_children() {
        let view = panel().build(vec![
            View::new().text("Hello"),
            View::new().text("World"),
        ]);
        let _ = view.id();
    }

    #[test]
    fn panel_with_shadow() {
        let view = panel().shadow(8.0).build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_with_glass() {
        let view = panel()
            .glass(20.0)
            .background(Color::WHITE.with_alpha(0.6))
            .build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_with_custom_styling() {
        let view = panel()
            .corner_radius(16.0)
            .border(1.0, Color::srgba(0.0, 0.0, 0.0, 0.1))
            .padding(24.0)
            .gap(12.0)
            .build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = panel().theme(&dark).build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_converts_to_view() {
        let _view: View = panel().into();
    }
}
