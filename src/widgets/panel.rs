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
//!     .corner_radius(Radius::Xl)
//!     .shadow(8.0)
//!     .build(vec![
//!         View::new().text("Custom panel"),
//!     ]);
//! ```

use lumina::{BackdropConfig, Color, Material, Radius, Space, Style, View};

use crate::theme::{ControlShape, ElevationStyle, ShadowLevel, Theme, ThemeContext, tonal_surface};

// =============================================================================
// Panel Hierarchy
// =============================================================================

/// Semantic role of a [`Panel`] in a window's surface hierarchy.
///
/// Themes with translucent or glass materials use this role to assign distinct
/// surfaces across layers and to keep nested panels from stacking glass on top
/// of glass:
///
/// - [`Content`](Self::Content) — recessed or base-layer group inside a view
///   or inside another panel (flat surface, never blurs).
/// - [`Chrome`](Self::Chrome) — primary floating structural surface (sidebars,
///   inspectors, floating cards; uses `PanelTheme::material`).
/// - [`Clear`](Self::Clear) — lighter, more transparent floating surface for
///   palettes or overlays over rich media (`PanelTheme::clear_material`,
///   falling back to `PanelTheme::material`).
/// - [`Elevated`](Self::Elevated) — denser transient surface for command
///   palettes, detached popovers, or floating sheets
///   (`PanelTheme::elevated_material`, falling back to `PanelTheme::material`).
/// - [`Default`](Self::Default) — follows [`Panel::elevation`]:
///   `ShadowLevel::None` and `ShadowLevel::Xs` behave as `Content`, while
///   `ShadowLevel::Sm` and above take the theme's panel treatment.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PanelVariant {
    /// Follows [`Panel::elevation`] (`None`/`Xs` stay flat like `Content`;
    /// `Sm`+ use the theme's panel surface).
    #[default]
    Default,
    /// Flat/recessed content group; never applies a theme glass material.
    Content,
    /// Floating structural chrome (sidebars, inspectors, elevated cards).
    Chrome,
    /// Lighter transparent glass over rich media, canvases, or wallpapers.
    Clear,
    /// Dense transient floating surface (command palettes, floating sheets).
    Elevated,
}

// =============================================================================
// Panel Builder
// =============================================================================

/// A panel builder that creates a container `View` when finalized.
///
/// Use `panel()` to create a builder, configure it with chained methods,
/// then call `.build(children)` to produce the `View`.
pub struct Panel {
    corner_radius: Option<Radius>,
    border_width: Option<f32>,
    border_color: Option<Color>,
    background: Option<Color>,
    shadow_softness: Option<f32>,
    shadow_color: Option<Color>,
    shadow_offset: Option<[f32; 2]>,
    padding: Option<Space>,
    glass_blur: Option<f32>,
    material: Option<Material>,
    gap: Option<Space>,
    elevation: ShadowLevel,
    variant: PanelVariant,
    colors: Option<PanelThemeColors>,
}

/// Snapshot of theme data for panel rendering.
#[derive(Debug, Clone)]
struct PanelThemeColors {
    surface: Color,
    content_surface: Color,
    primary: Color,
    border: Color,
    /// The theme's own border width. A panel that does not call
    /// [`Panel::border`] draws this, so a theme whose language is borders
    /// rather than shadows gets them without every call site asking.
    border_width: f32,
    content_border_width: f32,
    shadow_color: Color,
    corner_radius: f32,
    padding: f32,
    gap: f32,
    shadow_softness: f32,
    glass_blur: f32,
    material: Option<Material>,
    clear_material: Option<Material>,
    elevated_material: Option<Material>,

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
        let surface = panel.background.unwrap_or(colors.surface);
        Self {
            surface,
            content_surface: panel.content_background.unwrap_or(surface),
            primary: colors.primary,
            border: panel.border_color.unwrap_or(colors.border),
            border_width: panel.border_width,
            content_border_width: panel.content_border_width.unwrap_or(panel.border_width),
            shadow_color: panel
                .shadow_color
                .unwrap_or(Color::srgba(0.0, 0.0, 0.0, 0.15)),
            corner_radius: panel.corner_radius,
            padding: panel.padding,
            gap: panel.gap,
            shadow_softness: panel.shadow,
            glass_blur: panel.glass_blur,
            material: panel.material.clone(),
            clear_material: panel.clear_material.clone(),
            elevated_material: panel.elevated_material.clone(),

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
            material: None,
            gap: None,
            elevation: ShadowLevel::Sm,
            variant: PanelVariant::Default,
            colors: None,
        }
    }

    /// Sets the panel's semantic role in the surface hierarchy.
    ///
    /// Use [`PanelVariant::Content`] for nested or base-layer groups so they
    /// stay flat on glass themes instead of stacking glass on glass,
    /// [`PanelVariant::Chrome`] for sidebars and floating cards,
    /// [`PanelVariant::Clear`] for lighter glass over rich media, and
    /// [`PanelVariant::Elevated`] for dense transient surfaces.
    pub fn variant(mut self, variant: PanelVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets how far the panel sits above its surroundings.
    ///
    /// A panel is a base-layer card by default ([`ShadowLevel::Sm`]) and
    /// costs no backdrop-blur region even on a frosted theme, so a grid of
    /// them stays within the frame's blur budget. Raise it to
    /// [`ShadowLevel::Md`] or above for a surface that floats over content —
    /// a sidebar, an inspector, a popover body — and the theme's glass
    /// treatment applies. Lowering to [`ShadowLevel::None`] or
    /// [`ShadowLevel::Xs`] keeps the panel on the flat content tier even when
    /// the theme carries a panel material.
    pub fn elevation(mut self, level: ShadowLevel) -> Self {
        self.elevation = level;
        self
    }

    /// Whether this panel sits on the flat content tier (never takes a theme
    /// glass material or implicit backdrop blur).
    fn is_content_tier(&self) -> bool {
        match self.variant {
            PanelVariant::Content => true,
            PanelVariant::Default => matches!(self.elevation, ShadowLevel::None | ShadowLevel::Xs),
            PanelVariant::Chrome | PanelVariant::Clear | PanelVariant::Elevated => false,
        }
    }

    /// Whether this panel floats over other content rather than sitting on
    /// the base layer (used by Path B blur synthesis).
    fn is_raised(&self) -> bool {
        match self.variant {
            PanelVariant::Content => false,
            PanelVariant::Chrome | PanelVariant::Clear | PanelVariant::Elevated => true,
            PanelVariant::Default => matches!(
                self.elevation,
                ShadowLevel::Md | ShadowLevel::Lg | ShadowLevel::Xl
            ),
        }
    }

    /// Picks the theme material for this panel's variant and elevation, if any.
    fn resolve_theme_material(&self, tc: &PanelThemeColors) -> Option<Material> {
        match self.variant {
            PanelVariant::Content => None,
            PanelVariant::Default => {
                if matches!(self.elevation, ShadowLevel::None | ShadowLevel::Xs) {
                    None
                } else {
                    tc.material.clone()
                }
            }
            PanelVariant::Chrome => tc.material.clone(),
            PanelVariant::Clear => tc.clear_material.clone().or_else(|| tc.material.clone()),
            PanelVariant::Elevated => tc.elevated_material.clone().or_else(|| tc.material.clone()),
        }
    }

    /// Sets the theme for this panel.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(PanelThemeColors::from_theme(theme));
        self
    }

    /// Sets the corner radius, overriding the theme's control shape.
    pub fn corner_radius(mut self, radius: Radius) -> Self {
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

    /// Sets the internal padding, overriding the theme's panel padding.
    pub fn padding(mut self, padding: Space) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets the gap between children, overriding the theme's panel gap.
    pub fn gap(mut self, gap: Space) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Removes internal padding and child gap while keeping the theme's surface,
    /// border, elevation, and glass treatment. Useful for structured containers
    /// with edge-to-edge headers, dividers, and scroll views (e.g. dialogs and
    /// command palettes).
    pub fn flush(mut self) -> Self {
        self.padding = Some(Space::None);
        self.gap = Some(Space::None);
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

    /// Applies a full composable [`Material`] to this panel's surface.
    ///
    /// Replaces the theme's panel surface material and any `.glass(..)` blur.
    /// Explicit `.border(..)` and `.shadow(..)` calls on this builder layer on
    /// top of the material; omitted ones preserve the border and shadows the
    /// material already carries. When `.background(..)` is omitted, materials
    /// with backdrop blur use [`Color::TRANSPARENT`] so the blur shows through,
    /// while opaque optical materials (e.g. `Material::machined_metal()`) keep
    /// the theme's surface color.
    pub fn material(mut self, material: Material) -> Self {
        self.material = Some(material);
        self
    }

    /// Builds the panel `View` with the given child views.
    pub fn build(mut self, children: Vec<View>) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| PanelThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let density = tc.density_scale;

        // Resolve corner radius from ControlShape
        let radius = self.corner_radius.unwrap_or(Radius::Px(
            tc.control_shape.container_radius(tc.corner_radius),
        ));

        let content_tier = self.is_content_tier();
        let pad = self.padding.unwrap_or(Space::Px(tc.padding * density));
        let gap = self.gap.unwrap_or(Space::Px(tc.gap * density));
        let default_border_w = if content_tier {
            tc.content_border_width
        } else {
            tc.border_width
        };
        let border_w = self.border_width.unwrap_or(default_border_w);
        let border_c = self.border_color.unwrap_or(tc.border);
        let shadow_s = self.shadow_softness.unwrap_or(tc.shadow_softness);
        let shadow_c = self.shadow_color.unwrap_or(tc.shadow_color);

        // Path A0 — caller provided an explicit Material. Preserve the
        // material's own border and shadows unless this builder explicitly
        // overrides them, and only clear the background to transparent when
        // the material actually uses backdrop blur (opaque optical materials
        // like brushed metal still need a surface color underneath).
        if let Some(mut material) = self.material.take() {
            if let Some(bw) = self.border_width {
                material = material.border(bw, border_c);
            }
            if let Some(ss) = self.shadow_softness
                && ss > 0.0
            {
                let offset = self.shadow_offset.unwrap_or([0.0, ss / 4.0]);
                material = material.shadow(ss, shadow_c, offset);
            }
            let bg = self.background.unwrap_or_else(|| {
                if material.quad().backdrop_blur_enabled != 0 {
                    Color::TRANSPARENT
                } else {
                    match tc.elevation_style {
                        ElevationStyle::Tonal => tonal_surface(tc.surface, tc.primary, 1.0),
                        _ => tc.surface,
                    }
                }
            });
            let style = crate::theme::apply_scoped_theme_defaults(
                Style::new()
                    .column()
                    .background(bg)
                    .corner_radius(radius)
                    .padding(pad)
                    .gap(gap)
                    .with_material(material),
            );

            return View::new().style(style).children(children);
        }

        // Path A — the theme provides a surface material for this tier. Its
        // blur, fill and displacement replace the style-level synthesis, so
        // the background goes transparent. The border and shadow resolved
        // above still apply, layered onto the material, since a style border
        // or shadow is ignored once an inline material is set; a theme whose
        // material carries its own chrome declares them as zero.
        if let Some(mut material) = self.resolve_theme_material(tc) {
            if border_w > 0.0 {
                material = material.border(border_w, border_c);
            }
            if shadow_s > 0.0 {
                let offset = self.shadow_offset.unwrap_or([0.0, shadow_s / 4.0]);
                material = material.shadow(shadow_s, shadow_c, offset);
            }
            let style = crate::theme::apply_scoped_theme_defaults(
                Style::new()
                    .column()
                    .background(Color::TRANSPARENT)
                    .corner_radius(radius)
                    .padding(pad)
                    .gap(gap)
                    .with_material(material),
            );

            return View::new().style(style).children(children);
        }

        // Path B — synthesize from style fields (default themes, and flat
        // content-tier panels on glass themes). Here the theme's `glass_blur`
        // and the `ElevationStyle::Blur` fallback still matter: there's no
        // material to own the treatment. Both are glass for a *raised*
        // surface; a base-layer or content-tier card takes neither, so it
        // spends none of the frame's backdrop budget. An explicit `.glass(..)`
        // is honoured at any elevation.
        let raised = self.is_raised();
        let blur = match self.glass_blur {
            Some(explicit) => explicit,
            None if raised && tc.glass_blur > 0.0 => tc.glass_blur,
            // Backdrop blur for translucent elevation (vibrancy / acrylic).
            None if raised && matches!(tc.elevation_style, ElevationStyle::Blur) => 20.0,
            None => 0.0,
        };

        // Resolve background based on ElevationStyle and tier
        let base_surface = if content_tier {
            tc.content_surface
        } else {
            tc.surface
        };
        let bg = self.background.unwrap_or_else(|| match tc.elevation_style {
            ElevationStyle::Tonal => {
                // Material 3 tonal elevation: tint the surface at ~1dp for cards
                tonal_surface(base_surface, tc.primary, 1.0)
            }
            _ => base_surface,
        });

        let mut style = crate::theme::apply_scoped_theme_defaults(
            Style::new()
                .column()
                .background(bg)
                .corner_radius(radius)
                .padding(pad)
                .gap(gap),
        );

        if border_w > 0.0 {
            style = style.border(border_w, border_c);
        }

        // Drop shadow path — only when this theme expresses elevation as shadow
        // and the blur path didn't claim the surface.
        if blur == 0.0 && matches!(tc.elevation_style, ElevationStyle::Shadow) && shadow_s > 0.0 {
            let offset = self.shadow_offset.unwrap_or([0.0, shadow_s / 4.0]);
            style = style.shadow(shadow_s, shadow_c, offset);
        }

        // `Style::with_material` is a take-it-or-leave-it switch: once set,
        // the renderer skips synthesizing a material from `style.backdrop`,
        // `style.border`, `style.shadow_softness`, etc. So only reach for
        // `with_material` when we genuinely need a material-level effect
        // (corner_smoothing for Squircle themes). When the material would
        // otherwise contain only `backdrop_blur`, the auto-synthesis path in
        // `Quad::to_material` produces an equivalent material *plus* mirrors
        // border/shadow/gradient into it — losing those would leave the
        // compositor with a material whose shape/border/shadow parameters
        // don't match the SDF quad, producing the frosted/glass content-card
        // coord mismatch we saw in widgets_demo.
        let needs_squircle = matches!(tc.control_shape, ControlShape::Squircle { .. })
            && self.corner_radius.is_none();
        if needs_squircle {
            // Bundle everything the material needs to carry, because
            // with_material will silence style-based synthesis.
            let mut mat = Material::new().corner_smoothing(0.6);
            if blur > 0.0 {
                mat = mat.backdrop_blur(BackdropConfig::default().blur_radius(blur));
                style = style.backdrop(blur);
            }
            if border_w > 0.0 {
                mat = mat.border(border_w, border_c);
            }
            if blur == 0.0 && matches!(tc.elevation_style, ElevationStyle::Shadow) && shadow_s > 0.0
            {
                let offset = self.shadow_offset.unwrap_or([0.0, shadow_s / 4.0]);
                mat = mat.shadow(shadow_s, shadow_c, offset);
            }
            style = style.with_material(mat);
        } else if blur > 0.0 {
            // Non-squircle: let the renderer auto-synthesize the material
            // from `style.backdrop` + border + shadow in one go.
            style = style.backdrop(blur);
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
        let view = panel().build(vec![View::new().text("Hello"), View::new().text("World")]);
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
            .corner_radius(Radius::Px(16.0))
            .border(1.0, Color::srgba(0.0, 0.0, 0.0, 0.1))
            .padding(Space::Px(24.0))
            .gap(Space::Px(12.0))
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

    /// The panel's own quad after layout: what the renderer would draw.
    fn panel_quad(view: View) -> lumina::Quad {
        use lumina::ViewTree;
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        tree.generate_quads()
            .into_iter()
            .next()
            .expect("the panel draws a quad")
    }

    /// A base-layer panel on a glass theme costs no backdrop region: nine
    /// cards in a grid must not exhaust the frame's blur budget.
    #[test]
    fn base_panel_on_a_glass_theme_registers_no_backdrop() {
        let frosted = crate::theme::FrostedTheme::new();
        assert!(frosted.panel().glass_blur > 0.0, "the theme is glass");
        let quad = panel_quad(panel().theme(&frosted).build(vec![]));
        assert!(!quad.style.backdrop, "base tier draws flat");
    }

    /// A raised panel takes the theme's glass.
    #[test]
    fn raised_panel_on_a_glass_theme_blurs() {
        let frosted = crate::theme::FrostedTheme::new();
        let quad = panel_quad(
            panel()
                .theme(&frosted)
                .elevation(ShadowLevel::Md)
                .build(vec![]),
        );
        assert!(quad.style.backdrop, "raised tier is glass");
        assert_eq!(quad.style.backdrop_blur, frosted.panel().glass_blur);
    }

    /// An explicit `.glass(..)` applies at any elevation.
    #[test]
    fn explicit_glass_applies_on_the_base_tier() {
        let frosted = crate::theme::FrostedTheme::new();
        let quad = panel_quad(panel().theme(&frosted).glass(20.0).build(vec![]));
        assert!(quad.style.backdrop);
        assert_eq!(quad.style.backdrop_blur, 20.0);
    }

    /// An explicit backdrop material clears the base fill to transparent,
    /// activates backdrop capture, and preserves its own border and smoothing.
    #[test]
    fn explicit_backdrop_material_preserves_properties_and_blurs() {
        let frosted = crate::theme::FrostedTheme::new();
        let quad = panel_quad(
            panel()
                .theme(&frosted)
                .material(Material::refractive_glass())
                .build(vec![]),
        );
        assert_eq!(quad.style.background, Color::TRANSPARENT);
        let mat = quad
            .style
            .inline_material
            .expect("panel should carry inline material");
        assert_ne!(mat.quad().backdrop_blur_enabled, 0);
        assert_eq!(mat.quad().corner_smoothing, 0.6);
        assert_eq!(mat.quad().border_widths, [1.0; 4]);
    }

    /// An explicit opaque optical material keeps the theme's surface fill so
    /// specular highlights and bevels have a visible surface underneath.
    #[test]
    fn explicit_opaque_material_keeps_theme_surface() {
        let dark = ObsidianTheme::new();
        let expected_bg = dark.panel().background.unwrap_or(dark.colors().surface);
        let quad = panel_quad(
            panel()
                .theme(&dark)
                .material(Material::machined_metal())
                .build(vec![]),
        );
        assert!(!quad.style.backdrop);
        assert_eq!(quad.style.background, expected_bg);
        let mat = quad
            .style
            .inline_material
            .expect("panel should carry inline material");
        assert_eq!(mat.quad().backdrop_blur_enabled, 0);
        assert!(mat.quad().specular_intensity > 0.0);
    }

    /// Explicit `.border(..)` and `.background(..)` on `Panel` layer over an
    /// explicit `.material(..)`.
    #[test]
    fn explicit_material_honors_border_and_background_overrides() {
        let quad = panel_quad(
            panel()
                .material(Material::glass_subtle())
                .border(3.0, Color::RED)
                .background(Color::BLUE)
                .build(vec![]),
        );
        assert_eq!(quad.style.background, Color::BLUE);
        let mat = quad
            .style
            .inline_material
            .expect("panel should carry inline material");
        assert_eq!(mat.quad().border_widths, [3.0; 4]);
    }

    #[test]
    fn panel_background_overlay_hover_is_monotonic_without_alpha_drop() {
        use crate::theme::{FrostedTheme, composite_over_srgb};
        use lumina::{StyleOverride, layout::ViewTree};

        let themes: [(&str, Box<dyn Theme>, bool); 2] = [
            ("Obsidian", Box::new(ObsidianTheme::new()), true),
            ("Frosted", Box::new(FrostedTheme::new()), false),
        ];

        for (name, theme, expect_lighter) in themes {
            let colors = theme.colors();
            let view = panel()
                .theme(&*theme)
                .build(vec![])
                .hover_style(StyleOverride::new().background_overlay(colors.hover_overlay));
            let id = view.id();
            let hover = view
                .interactive_styles()
                .and_then(|i| i.hover().cloned())
                .expect("panel hover override");
            let tree = ViewTree::new(view).expect("tree");
            let base = tree.get_style(id).expect("style").clone();

            let mut prev_luma: Option<f32> = None;
            let mut prev_alpha = base.background.alpha();
            let mut first_luma = 0.0;
            let mut last_luma = 0.0;
            for step in 0..=20 {
                let t = step as f32 / 20.0;
                let bg = base.apply_override(&hover, t).background;
                assert!(
                    bg.alpha() + 1e-6 >= prev_alpha,
                    "{name}: panel alpha dropped at t={t:.2} ({prev_alpha} -> {})",
                    bg.alpha()
                );
                prev_alpha = bg.alpha();

                let composited = composite_over_srgb(bg, colors.background);
                let [r, g, b, _] = composited.to_srgba();
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                if step == 0 {
                    first_luma = luma;
                }
                if step == 20 {
                    last_luma = luma;
                }
                if let Some(prev) = prev_luma {
                    if expect_lighter {
                        assert!(
                            luma + 1e-5 >= prev,
                            "{name}: panel hover darkened at t={t:.2} ({prev:.5} -> {luma:.5})"
                        );
                    } else {
                        assert!(
                            luma - 1e-5 <= prev,
                            "{name}: panel hover lightened at t={t:.2} ({prev:.5} -> {luma:.5})"
                        );
                    }
                }
                prev_luma = Some(luma);
            }
            if expect_lighter {
                assert!(last_luma > first_luma + 1e-3);
            } else {
                assert!(last_luma < first_luma - 1e-3);
            }
        }
    }
}
