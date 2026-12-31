//! Theming system for consistent widget styling.
//!
//! Themes define colors, spacing, typography, and other visual properties
//! that widgets use for rendering. The default theme provides a clean,
//! accessible baseline that can be customized.
//!
//! # Available Themes
//!
//! | Theme | Description |
//! |-------|-------------|
//! | [`FrostedTheme`] | Light mode with glassmorphism |
//! | [`ObsidianTheme`] | Dark mode with vibrancy and depth |
//! | [`GlassTheme`] | Measured backdrop-blurred glass — Light and Dark |
//! | [`EmberTheme`] | Warm dark mode with tonal depth |
//! | [`SolsticeTheme`] | Nocturnal precision with geometric clarity |
//! | [`AquaTheme`] | Mac OS X gel controls over pinstriped gray |
//! | [`VistaTheme`] | Windows Aero glass over two-tone glossy controls |
//! | [`Win11Theme`] | Windows 11 Fluent 2 / WinUI 3 — Light and Dark |
//! | [`BreezeTheme`] | KDE Plasma flat controls — Breeze Light and Dark |
//! | [`AdwaitaTheme`] | GNOME / libadwaita tonal controls — Adwaita Light and Dark |
//! | [`DefaultTheme`] | Clean, accessible baseline theme |
//!
//! # Choosing a Theme
//!
//! ```ignore
//! use lumina_ui::{FrostedTheme, ObsidianTheme};
//!
//! // Light mode
//! let light = FrostedTheme::new();
//!
//! // Dark mode
//! let dark = ObsidianTheme::new();
//!
//! // Use with widgets
//! let btn = button("Save").theme(&dark).build();
//! ```
//!
//! # Widget-Specific Theming
//!
//! Each widget type has its own theme configuration, allowing fine-grained
//! customization without creating custom widget implementations:
//!
//! ```ignore
//! use lumina_ui::{FrostedTheme, ButtonTheme};
//! use lumina::Color;
//!
//! // Use Frosted theme for light glassmorphic UI
//! let theme = FrostedTheme::new();
//!
//! // Or customize the default theme
//! let theme = DefaultTheme::build(|t| {
//!     t.button = ButtonTheme::build(|b| {
//!         b.corner_radius = 20.0; // Pill-shaped buttons
//!         b.primary_background = Some(Color::hex(0x7C3AED)); // Purple
//!     });
//! });
//! ```

/// Generates ergonomic `::build(|v| ...)` and `.with(|v| ...)` helpers for
/// `#[non_exhaustive]` configuration and theme structs, replacing struct-update
/// syntax (`..Default::default()`) across crate boundaries.
macro_rules! impl_config_builders {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl $ty {
                /// Constructs a value from [`Default::default`] and applies `f` to customize fields.
                ///
                /// Use this in place of struct-update syntax (`..Default::default()`),
                /// which `#[non_exhaustive]` reserves for forward-compatible field additions.
                #[inline]
                #[must_use]
                pub fn build(f: impl FnOnce(&mut Self)) -> Self {
                    let mut value = Self::default();
                    f(&mut value);
                    value
                }

                /// Applies `f` to `self` in place and returns the updated value.
                #[inline]
                #[must_use]
                pub fn with(mut self, f: impl FnOnce(&mut Self)) -> Self {
                    f(&mut self);
                    self
                }
            }
        )+
    };
    (@with_only $($ty:ty),+ $(,)?) => {
        $(
            impl $ty {
                /// Applies `f` to `self` in place and returns the updated value.
                #[inline]
                #[must_use]
                pub fn with(mut self, f: impl FnOnce(&mut Self)) -> Self {
                    f(&mut self);
                    self
                }
            }
        )+
    };
}

pub(crate) use impl_config_builders;

mod adwaita;
mod aqua;
mod breeze;
pub mod color_math;
#[cfg(feature = "serde")]
mod config;
mod control_size;
mod ember;
mod frosted;
mod glass;
mod high_contrast;
mod obsidian;
mod solstice;
mod vista;
mod win11;

pub use adwaita::{AdwaitaTheme, palette as adwaita_palette};
pub use aqua::{AquaTheme, palette as aqua_palette};
pub use breeze::{BreezeTheme, palette as breeze_palette};
pub use color_math::{
    ContrastGrade, Oklch, SurfaceRamp, ThemeColorRole, ThemePolarity, TintedSurface,
    accessible_ink, best_ink, composite_over, composite_over_srgb, contrast_ratio,
    derive_focus_ring, derive_hover, derive_pressed, derive_semantic_harmonics,
    derive_surface_ramp, nudge_for_contrast, nudge_lightness_for_contrast, retint_hue,
    tinted_surface,
};
#[cfg(feature = "serde")]
pub use config::{
    BUILTIN_THEME_NAMES, CustomTheme, ShadowScale, ThemeConfig, ThemeError, ThemeSeed,
    resolve_builtin_theme,
};
pub use control_size::{ControlSize, ControlSizeMetrics, current_control_size, with_control_size};
pub(crate) use control_size::{ControlSizeSet, enter_control_size};
pub use ember::{EmberTheme, palette as ember_palette};
pub use frosted::{FrostedTheme, palette as frosted_palette};
pub use glass::{GlassTheme, dark_palette as glass_dark_palette, palette as glass_palette};
pub use high_contrast::{HighContrastTheme, palette as high_contrast_palette};
pub use obsidian::{ObsidianTheme, palette as obsidian_palette};
pub use solstice::{SolsticeTheme, palette as solstice_palette};
pub use vista::{VistaTheme, palette as vista_palette};
pub use win11::{Win11Theme, palette as win11_palette};

use std::rc::Rc;
use std::time::Duration;

use lumina::{
    Color, ColorScheme, ContrastPreference, Material, Shadow, Signal, SystemPreferences, View,
};

pub use lumina::{
    Density, DesignTokens, MotionProfile, Radius, RadiusScale, Space, SpacingScale, TextDensity,
    TextMetrics, TextTier, TextTierStyle, TextWeightRole, TypeRamp, TypeScale,
    font_weight_from_u16,
};

// =============================================================================
// Platform Font Detection
// =============================================================================

/// Returns the system UI font family for the current platform.
///
/// - **macOS**: `Helvetica Neue`
/// - **Windows**: `Segoe UI`
/// - **Linux/other**: `sans-serif`
///
/// Returns the default font family for UI text.
///
/// With lumina's `default-fonts` feature (enabled by default), Inter is
/// bundled on all platforms, so we use it everywhere. Apps that disable
/// `default-fonts` and don't load Inter will fall through to fontdb's
/// `SansSerif` generic family — the same behavior as the old Linux path.
pub fn system_font_family() -> &'static str {
    "Inter"
}

/// Returns the default monospace font family for code blocks and inline code
/// spans.
///
/// Uses the CSS generic `"monospace"` family, which `lumina-engine`'s
/// `TextRenderer` resolves dynamically to the platform's installed monospace
/// typeface (such as Menlo, Cascadia Mono, Consolas, DejaVu Sans Mono, or
/// Liberation Mono) and falls back cleanly to sans-serif when only bundled
/// fonts are loaded.
pub fn system_monospace_font_family() -> &'static str {
    "monospace"
}

/// The OpenType features text in [`system_font_family`] is shaped with
/// unless a run sets the tag itself: a slashed zero and a tailed
/// lowercase l, so `0`/`O` and `l`/`I`/`1` never read as the same glyph.
///
/// `cv05` is Inter's tag for the tailed l — character-variant tags are
/// font-specific, which is why this rides alongside the family name and
/// the runner registers the pair together. A run opts out per tag with
/// `FontFeatures::new().disable(b"zero")`.
pub fn system_font_features() -> lumina::FontFeatures {
    lumina::FontFeatures::new().slashed_zero().set(b"cv05", 1)
}

// =============================================================================
// Theme Context (Runtime Switching)
// =============================================================================

#[derive(Clone)]
struct AdaptedThemeCache {
    base: Rc<dyn Theme>,
    text_scale_bits: u32,
    accent: Option<Color>,
    adapted: Rc<dyn Theme>,
}

/// Accent-tinted copies of the 14 widget/token sub-structs touched by
/// [`apply_accent_to`].
struct AccentOverrides {
    colors: ThemeColors,
    focus_ring: FocusRingTheme,
    button: ButtonTheme,
    text_input: TextInputTheme,
    checkbox: CheckboxTheme,
    slider: SliderTheme,
    list: ListTheme,
    tabs: TabsTheme,
    menu: MenuTheme,
    toggle: ToggleTheme,
    radio: RadioTheme,
    progress: ProgressTheme,
    split_view: SplitViewTheme,
    table: TableTheme,
}

impl AccentOverrides {
    fn from_theme(inner: &dyn Theme, accent: Color) -> Self {
        let is_dark =
            ThemePolarity::from_background(inner.colors().background) == ThemePolarity::Dark;
        let mut overrides = Self {
            colors: inner.colors().clone(),
            focus_ring: inner.focus_ring().clone(),
            button: inner.button().clone(),
            text_input: inner.text_input().clone(),
            checkbox: inner.checkbox().clone(),
            slider: inner.slider().clone(),
            list: inner.list().clone(),
            tabs: inner.tabs().clone(),
            menu: inner.menu().clone(),
            toggle: inner.toggle().clone(),
            radio: inner.radio().clone(),
            progress: inner.progress().clone(),
            split_view: inner.split_view().clone(),
            table: inner.table().clone(),
        };
        apply_accent_to(
            accent,
            is_dark,
            &mut overrides.colors,
            &mut overrides.focus_ring,
            &mut overrides.button,
            &mut overrides.text_input,
            &mut overrides.checkbox,
            &mut overrides.slider,
            &mut overrides.list,
            &mut overrides.tabs,
            &mut overrides.menu,
            &mut overrides.toggle,
            &mut overrides.radio,
            &mut overrides.progress,
            &mut overrides.split_view,
            &mut overrides.table,
        );
        overrides
    }
}

/// Lightweight [`Theme`] decorator applying `SystemPreferences::text_scale`
/// and/or `SystemPreferences::accent_color` over any inner theme.
struct AdaptedTheme {
    inner: Rc<dyn Theme>,
    text_scale: f32,
    accent: Option<Box<AccentOverrides>>,
}

impl AdaptedTheme {
    fn new(inner: Rc<dyn Theme>, text_scale: f32, accent: Option<Color>) -> Self {
        let accent = accent.map(|color| Box::new(AccentOverrides::from_theme(&*inner, color)));
        Self {
            inner,
            text_scale,
            accent,
        }
    }
}

impl Theme for AdaptedTheme {
    fn colors(&self) -> &ThemeColors {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.colors(), |a| &a.colors)
    }

    fn spacing(&self) -> &SpacingScale {
        self.inner.spacing()
    }

    fn radii(&self) -> &RadiusScale {
        self.inner.radii()
    }

    fn timing(&self) -> &ThemeTiming {
        self.inner.timing()
    }

    fn focus_ring(&self) -> &FocusRingTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.focus_ring(), |a| &a.focus_ring)
    }

    fn button(&self) -> &ButtonTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.button(), |a| &a.button)
    }

    fn text_input(&self) -> &TextInputTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.text_input(), |a| &a.text_input)
    }

    fn selection_handles(&self) -> HandleTheme {
        self.inner.selection_handles()
    }

    fn selection_magnifier(&self) -> MagnifierTheme {
        self.inner.selection_magnifier()
    }

    fn checkbox(&self) -> &CheckboxTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.checkbox(), |a| &a.checkbox)
    }

    fn slider(&self) -> &SliderTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.slider(), |a| &a.slider)
    }

    fn label(&self) -> &LabelTheme {
        self.inner.label()
    }

    fn panel(&self) -> &PanelTheme {
        self.inner.panel()
    }

    fn list(&self) -> &ListTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.list(), |a| &a.list)
    }

    fn select(&self) -> &SelectTheme {
        self.inner.select()
    }

    fn scroll_view(&self) -> &ScrollViewTheme {
        self.inner.scroll_view()
    }

    fn tabs(&self) -> &TabsTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.tabs(), |a| &a.tabs)
    }

    fn menu(&self) -> &MenuTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.menu(), |a| &a.menu)
    }

    fn context_menu(&self) -> ContextMenuTheme {
        self.inner.context_menu()
    }

    fn menu_bar(&self) -> &MenuBarTheme {
        self.inner.menu_bar()
    }

    fn toast(&self) -> &ToastTheme {
        self.inner.toast()
    }

    fn toggle(&self) -> &ToggleTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.toggle(), |a| &a.toggle)
    }

    fn radio(&self) -> &RadioTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.radio(), |a| &a.radio)
    }

    fn progress(&self) -> &ProgressTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.progress(), |a| &a.progress)
    }

    fn split_view(&self) -> &SplitViewTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.split_view(), |a| &a.split_view)
    }

    fn table(&self) -> &TableTheme {
        self.accent
            .as_deref()
            .map_or_else(|| self.inner.table(), |a| &a.table)
    }

    fn badge(&self) -> BadgeTheme {
        self.inner.badge()
    }

    fn toolbar(&self) -> ToolbarTheme {
        self.inner.toolbar()
    }

    fn breadcrumb(&self) -> BreadcrumbTheme {
        self.inner.breadcrumb()
    }

    fn segmented_control(&self) -> SegmentedControlTheme {
        self.inner.segmented_control()
    }

    fn status_bar(&self) -> StatusBarTheme {
        self.inner.status_bar()
    }

    fn tooltip_theme(&self) -> TooltipTheme {
        self.inner.tooltip_theme()
    }

    fn popover_theme(&self) -> PopoverTheme {
        self.inner.popover_theme()
    }

    fn shortcut(&self) -> ShortcutTheme {
        self.inner.shortcut()
    }

    fn drag(&self) -> DragTheme {
        self.inner.drag()
    }

    fn dialog(&self) -> DialogTheme {
        self.inner.dialog()
    }

    fn markdown(&self) -> MarkdownTheme {
        self.inner.markdown()
    }

    fn calendar(&self) -> CalendarTheme {
        self.inner.calendar()
    }

    fn code_editor(&self) -> CodeEditorTheme {
        self.inner.code_editor()
    }

    fn icon_button(&self) -> &IconButtonMetrics {
        self.inner.icon_button()
    }

    fn widget_icons(&self) -> Option<crate::icons::WidgetIcons> {
        self.inner.widget_icons()
    }

    fn interaction_feedback(&self) -> InteractionFeedback {
        self.inner.interaction_feedback()
    }

    fn density(&self) -> Density {
        self.inner.density()
    }

    fn control_size_metrics(&self, size: ControlSize) -> ControlSizeMetrics {
        self.inner.control_size_metrics(size)
    }

    fn control_shape(&self) -> ControlShape {
        self.inner.control_shape()
    }

    fn elevation_style(&self) -> ElevationStyle {
        self.inner.elevation_style()
    }

    fn scroll_overscroll(&self) -> ScrollOverscroll {
        self.inner.scroll_overscroll()
    }

    fn button_order(&self) -> ButtonOrder {
        self.inner.button_order()
    }

    fn separator_style(&self) -> SeparatorStyle {
        self.inner.separator_style()
    }

    fn text_field_variant(&self) -> TextFieldVariant {
        self.inner.text_field_variant()
    }

    fn type_scale(&self) -> TypeScale {
        self.inner.type_scale().scaled(self.text_scale)
    }

    fn motion_profile(&self) -> MotionProfile {
        self.inner.motion_profile()
    }

    fn shadow_preset(&self, level: ShadowLevel) -> ShadowPreset {
        self.inner.shadow_preset(level)
    }

    fn font_family(&self) -> &str {
        self.inner.font_family()
    }

    fn monospace_font_family(&self) -> &str {
        self.inner.monospace_font_family()
    }

    fn font_features(&self) -> Option<lumina::FontFeatures> {
        self.inner.font_features()
    }
}

/// The themes an app shows, and which of them is in effect.
///
/// A context holds a light and a dark theme and, optionally, the pair shown
/// to a user who asks for more contrast. Which one is in effect follows the
/// user's display [preferences](crate::preferences): the colour scheme picks
/// light or dark, increased contrast picks the high-contrast pair of a
/// context that has one, `text_scale` scales [`Theme::type_scale`] by default
/// (opt out with [`follow_system_text_scale(false)`](Self::follow_system_text_scale)),
/// and [`ThemeContext::system`] follows `accent_color` by default (preserving
/// high-contrast palettes under increased contrast; opt in on named contexts
/// with [`follow_system_accent(true)`](Self::follow_system_accent)). Nothing
/// switches it by hand, and a context is in step from the moment it is made.
///
/// To choose for the user (an appearance menu, "always dark"), set the
/// preference, not the theme:
/// [`set_preference_overrides`](crate::set_preference_overrides) reaches the
/// renderer too, so glass and motion follow the same answer.
///
/// Use [`with_dark_theme`] / [`with_light_theme`] (or [`with_theme`]) to build
/// a subtree against a specific theme from the pair without touching the global
/// context.
///
/// # Snapshot Semantics
///
/// Themes wrapped in `Rc<dyn Theme>` are immutable snapshots. Mutating
/// the original data after wrapping in `Rc` does not propagate. To update
/// a theme at runtime, create a new `Rc<dyn Theme>` and call
/// [`set()`](Self::set).
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::{EmberTheme, HighContrastTheme, SolsticeTheme, ThemeContext};
///
/// // In `on_setup`: the app's own pair, and what it shows under increased
/// // contrast. From here on the theme follows the system.
/// ThemeContext::set_current(
///     ThemeContext::new(SolsticeTheme::new(), EmberTheme::new())
///         .with_high_contrast(HighContrastTheme::new(), HighContrastTheme::dark()),
/// );
/// ```
#[derive(Clone)]
pub struct ThemeContext {
    light: Rc<dyn Theme>,
    dark: Rc<dyn Theme>,
    /// The light and dark themes shown under increased contrast.
    high_contrast: Option<(Rc<dyn Theme>, Rc<dyn Theme>)>,
    /// The colour scheme shown whatever the user prefers.
    held_scheme: Option<ColorScheme>,
    /// Whether `type_scale()` follows `SystemPreferences::text_scale`.
    follow_text_scale: bool,
    /// Whether non-high-contrast themes follow `SystemPreferences::accent_color`.
    follow_accent: bool,
    /// A theme [`set`](Self::set) directly, shown in place of every member.
    chosen: Signal<Option<Rc<dyn Theme>>>,
    /// 1-slot memoized adapted theme so repeated `current_theme()` calls within
    /// a frame reuse the same `Rc<dyn Theme>` without re-running accent math.
    adapted_cache: Rc<RefCell<Option<AdaptedThemeCache>>>,
}

impl ThemeContext {
    /// A context showing `light` or `dark` as the user's colour scheme asks.
    ///
    /// It has no high-contrast pair, so increased contrast changes nothing:
    /// add one with [`with_high_contrast`](Self::with_high_contrast). By
    /// default it follows [`SystemPreferences::text_scale`] and keeps its own
    /// designed accent colour; opt into the OS accent with
    /// [`follow_system_accent(true)`](Self::follow_system_accent) or opt out of
    /// text scaling with [`follow_system_text_scale(false)`](Self::follow_system_text_scale).
    /// An app with one theme passes it twice.
    pub fn new(light: impl Theme + 'static, dark: impl Theme + 'static) -> Self {
        Self::from_pair(Rc::new(light), Rc::new(dark))
    }

    /// Creates a theme context from boxed light/dark themes.
    pub fn from_boxed(light: Box<dyn Theme>, dark: Box<dyn Theme>) -> Self {
        Self::from_pair(Rc::from(light), Rc::from(dark))
    }

    fn from_pair(light: Rc<dyn Theme>, dark: Rc<dyn Theme>) -> Self {
        Self {
            light,
            dark,
            high_contrast: None,
            held_scheme: None,
            follow_text_scale: true,
            follow_accent: false,
            chosen: Signal::new(None),
            adapted_cache: Rc::new(RefCell::new(None)),
        }
    }

    /// Controls whether this context scales [`Theme::type_scale`] by
    /// [`SystemPreferences::text_scale`] (default `true`).
    #[must_use]
    pub fn follow_system_text_scale(mut self, follow: bool) -> Self {
        self.follow_text_scale = follow;
        self
    }

    /// Controls whether this context re-tints its non-high-contrast themes with
    /// [`SystemPreferences::accent_color`] (default `true` on
    /// [`ThemeContext::system`], `false` on explicit/named contexts).
    ///
    /// When increased contrast selects the context's high-contrast pair, the OS
    /// accent is never applied so WCAG high-contrast invariants remain intact.
    #[must_use]
    pub fn follow_system_accent(mut self, follow: bool) -> Self {
        self.follow_accent = follow;
        self
    }

    /// Returns whether this context follows [`SystemPreferences::text_scale`].
    pub fn follows_system_text_scale(&self) -> bool {
        self.follow_text_scale
    }

    /// Returns whether this context follows [`SystemPreferences::accent_color`].
    pub fn follows_system_accent(&self) -> bool {
        self.follow_accent
    }

    /// Returns the effective text scale factor applied by this context
    /// (`preferences().text_scale` when [`follows_system_text_scale`](Self::follows_system_text_scale)
    /// is enabled, otherwise `1.0`). Reactive when read inside an `Effect` or
    /// build closure.
    pub fn effective_text_scale(&self) -> f32 {
        if self.follow_text_scale {
            crate::preferences().text_scale
        } else {
            1.0
        }
    }

    /// Returns the effective system accent colour applied by this context, or
    /// `None` when accent following is disabled, a theme was pinned via
    /// [`set`](Self::set), high contrast is active, or the OS reports no accent.
    /// Reactive when read inside an `Effect` or build closure.
    pub fn effective_accent_color(&self) -> Option<Color> {
        let chosen = self.chosen.get();
        let prefs = crate::preferences();
        let is_high_contrast =
            chosen.is_none() && self.high_contrast.is_some() && prefs.contrast.prefers_more();
        if self.follow_accent && chosen.is_none() && !is_high_contrast {
            prefs.accent_color
        } else {
            None
        }
    }

    /// Sets the pair shown while the user asks for more contrast, in place
    /// of the light and dark themes.
    #[must_use]
    pub fn with_high_contrast(
        mut self,
        light: impl Theme + 'static,
        dark: impl Theme + 'static,
    ) -> Self {
        self.high_contrast = Some((Rc::new(light), Rc::new(dark)));
        self
    }

    /// The context an app gets when it sets none: [`FrostedTheme`] (light)
    /// and [`ObsidianTheme`] (dark), and [`HighContrastTheme`] in the same
    /// scheme under increased contrast.
    ///
    /// Follows [`SystemPreferences::text_scale`] and
    /// [`SystemPreferences::accent_color`] by default (preserving
    /// [`HighContrastTheme`] colours under increased contrast).
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::theme::ThemeContext;
    ///
    /// let ctx = ThemeContext::system();
    /// ```
    pub fn system() -> Self {
        Self::new(FrostedTheme::new(), ObsidianTheme::new())
            .with_high_contrast(HighContrastTheme::new(), HighContrastTheme::dark())
            .follow_system_accent(true)
    }

    /// Measured glass theme pair: [`GlassTheme::light`] and
    /// [`GlassTheme::dark`], switching to [`HighContrastTheme`] under
    /// increased contrast (while the engine swaps glass materials to their
    /// solid fallbacks under reduced transparency).
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::theme::ThemeContext;
    ///
    /// ThemeContext::set_current(ThemeContext::glass());
    /// ```
    pub fn glass() -> Self {
        Self::new(GlassTheme::light(), GlassTheme::dark())
            .with_high_contrast(HighContrastTheme::new(), HighContrastTheme::dark())
    }

    /// High contrast whatever the user's contrast preference:
    /// [`HighContrastTheme`], light or dark by the colour scheme.
    ///
    /// The theme meets WCAG AAA (7:1) contrast ratios, uses 2px+ borders,
    /// 3px focus rings, and no transparency or blur effects. A
    /// [`system`](Self::system) context shows it on its own when the user
    /// asks for more contrast.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::theme::ThemeContext;
    ///
    /// ThemeContext::set_current(ThemeContext::high_contrast());
    /// ```
    pub fn high_contrast() -> Self {
        Self::new(HighContrastTheme::new(), HighContrastTheme::dark())
    }

    /// The [`system`](Self::system) context held at `scheme`, whatever
    /// colour scheme the user prefers: a scene that must look one way, such
    /// as a screenshot or a test.
    ///
    /// An app choosing a scheme for its user sets the preference instead
    /// ([`set_preference_overrides`](crate::set_preference_overrides)), which
    /// the renderer follows too.
    pub fn from_color_scheme(scheme: ColorScheme) -> Self {
        Self {
            held_scheme: Some(scheme),
            ..Self::system()
        }
    }

    /// The member for `scheme` under `contrast`, plus whether it came from the
    /// high-contrast pair.
    fn member(&self, scheme: ColorScheme, contrast: ContrastPreference) -> (Rc<dyn Theme>, bool) {
        let ((light, dark), is_high_contrast) = match &self.high_contrast {
            Some((light, dark)) if contrast.prefers_more() => ((light, dark), true),
            _ => ((&self.light, &self.dark), false),
        };
        let theme = match scheme {
            ColorScheme::Light => light.clone(),
            ColorScheme::Dark => dark.clone(),
        };
        (theme, is_high_contrast)
    }

    /// Wraps `base` with `text_scale` and/or `accent` when active, reusing the
    /// 1-slot cache when inputs are unchanged. Returns `base` untouched when
    /// `text_scale == 1.0 && accent.is_none()`.
    fn adapt(
        &self,
        base: Rc<dyn Theme>,
        allow_accent: bool,
        preferences: SystemPreferences,
    ) -> Rc<dyn Theme> {
        let text_scale = if self.follow_text_scale {
            preferences.text_scale
        } else {
            1.0
        };
        let accent = if self.follow_accent && allow_accent {
            preferences.accent_color
        } else {
            None
        };
        if text_scale == 1.0 && accent.is_none() {
            return base;
        }
        let scale_bits = text_scale.to_bits();
        if let Some(cached) = self.adapted_cache.borrow().as_ref()
            && Rc::ptr_eq(&cached.base, &base)
            && cached.text_scale_bits == scale_bits
            && cached.accent == accent
        {
            return cached.adapted.clone();
        }
        let adapted: Rc<dyn Theme> = Rc::new(AdaptedTheme::new(base.clone(), text_scale, accent));
        *self.adapted_cache.borrow_mut() = Some(AdaptedThemeCache {
            base,
            text_scale_bits: scale_bits,
            accent,
            adapted: adapted.clone(),
        });
        adapted
    }

    /// The theme in effect under `preferences`.
    fn in_effect(
        &self,
        chosen: Option<Rc<dyn Theme>>,
        preferences: SystemPreferences,
    ) -> Rc<dyn Theme> {
        match chosen {
            Some(theme) => self.adapt(theme, false, preferences),
            None => {
                let (base, is_high_contrast) = self.member(
                    self.held_scheme.unwrap_or(preferences.color_scheme),
                    preferences.contrast,
                );
                self.adapt(base, !is_high_contrast, preferences)
            }
        }
    }

    /// Returns the theme in effect, tracking this read for reactive updates.
    ///
    /// When called inside an `Effect`, the effect will re-run when the
    /// user's preferences change which theme that is, or when one is
    /// [`set()`](Self::set).
    ///
    /// # Usage with widgets
    ///
    /// ```ignore
    /// let theme = ctx.get();
    /// let btn = button("OK").theme(&*theme).build();
    /// ```
    pub fn get(&self) -> Rc<dyn Theme> {
        self.in_effect(self.chosen.get(), crate::preferences())
    }

    /// Returns the theme in effect without tracking dependencies.
    ///
    /// Use in event handlers where you don't want to create a reactive dependency.
    pub fn get_untracked(&self) -> Rc<dyn Theme> {
        self.in_effect(
            self.chosen.get_untracked(),
            crate::preferences::preferences_untracked(),
        )
    }

    /// Returns this context's light theme: its high-contrast one while the
    /// user asks for more contrast.
    pub fn light_theme(&self) -> Rc<dyn Theme> {
        let prefs = crate::preferences::preferences_untracked();
        let (base, is_high_contrast) = self.member(ColorScheme::Light, prefs.contrast);
        self.adapt(base, !is_high_contrast, prefs)
    }

    /// Returns this context's dark theme: its high-contrast one while the
    /// user asks for more contrast.
    pub fn dark_theme(&self) -> Rc<dyn Theme> {
        let prefs = crate::preferences::preferences_untracked();
        let (base, is_high_contrast) = self.member(ColorScheme::Dark, prefs.contrast);
        self.adapt(base, !is_high_contrast, prefs)
    }

    /// Shows `theme` whatever the user's preferences, notifying all reactive
    /// observers: a theme picked by name is the theme.
    ///
    /// The light and dark themes stay as they were for [`with_light_theme`] /
    /// [`with_dark_theme`].
    pub fn set(&self, theme: impl Theme + 'static) {
        self.set_rc(Rc::new(theme));
    }

    /// [`set`](Self::set) from an `Rc<dyn Theme>`.
    ///
    /// Useful when you already have a boxed theme (e.g., from a theme registry).
    pub fn set_rc(&self, theme: Rc<dyn Theme>) {
        self.chosen.set_unchecked(Some(theme));
    }

    // =========================================================================
    // Ambient (thread-local) theme
    // =========================================================================

    /// Sets the ambient theme context for the current thread and notifies
    /// reactive observers.
    ///
    /// Once set, all widgets created on this thread automatically use this
    /// theme — no `.theme()` calls needed. Calling this at runtime (from a
    /// click handler, shortcut, or state transition) automatically rebuilds
    /// the running application and re-runs any [`Effect`](lumina::Effect)
    /// that read [`current_theme()`](Self::current_theme).
    ///
    /// Call this during startup or inside event/state handlers — not inside a
    /// view build closure.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let icons = WidgetIcons::builtin();
    /// let light = FrostedTheme::new().with_widget_icons(icons);
    /// let dark = ObsidianTheme::new().with_widget_icons(icons);
    /// ThemeContext::set_current(ThemeContext::new(light, dark));
    ///
    /// // All widgets now use this theme automatically:
    /// let view = select(&["A", "B"], &sig).build(); // SVG chevron, correct colors
    /// ```
    pub fn set_current(ctx: ThemeContext) {
        AMBIENT_THEME.with(|cell| {
            *cell.borrow_mut() = Some(ctx);
        });
        // `AMBIENT_THEME` borrow is dropped above so reactive effects notified
        // synchronously below can read `current_theme()` without re-entering.
        let version = ambient_theme_version();
        version.set(version.get_untracked().wrapping_add(1));
    }

    /// Replaces the ambient thread-local theme context and returns the previous
    /// value, enabling RAII restoration in [`crate::testing::TestHarness`].
    #[cfg(feature = "test-harness")]
    pub(crate) fn swap_current(ctx: Option<ThemeContext>) -> Option<ThemeContext> {
        let prev = AMBIENT_THEME.with(|cell| std::mem::replace(&mut *cell.borrow_mut(), ctx));
        let version = ambient_theme_version();
        version.set(version.get_untracked().wrapping_add(1));
        prev
    }

    /// Sets the [`system`](Self::system) context if no ambient theme has
    /// been set yet.
    ///
    /// Called by the app runner to ensure a theme is always available.
    pub fn ensure_current() {
        AMBIENT_THEME.with(|cell| {
            if cell.borrow().is_none() {
                *cell.borrow_mut() = Some(ThemeContext::system());
            }
        });
    }

    /// Reads the ambient context: the one [`set_current`](Self::set_current)
    /// set, or a [`system`](Self::system) context made once per thread.
    fn with_current<T>(read: impl FnOnce(&ThemeContext) -> T) -> T {
        AMBIENT_THEME.with(|cell| match cell.borrow().as_ref() {
            Some(ctx) => read(ctx),
            None => DEFAULT_THEME.with(|default| read(default.get_or_init(ThemeContext::system))),
        })
    }

    /// Returns the ambient theme in effect, tracking this read for reactive
    /// updates.
    ///
    /// Inside [`with_theme`], [`with_dark_theme`], or [`with_light_theme`],
    /// returns the active scoped theme. Otherwise returns the theme from
    /// [`set_current()`](Self::set_current) or a [`system`](Self::system)
    /// context and subscribes the current [`Effect`](lumina::Effect) to
    /// [`set_current()`](Self::set_current), [`set()`](Self::set), and display
    /// [`preferences`](crate::preferences).
    ///
    /// Widget constructors call this internally — you rarely need to call
    /// it directly.
    pub fn current_theme() -> Rc<dyn Theme> {
        if let Some(scoped) = current_scoped_theme() {
            return scoped;
        }
        let _ = ambient_theme_version().get();
        Self::with_current(Self::get)
    }

    /// Returns the ambient theme in effect without recording a reactive
    /// dependency.
    ///
    /// Use in event handlers or render-time queries that should not subscribe
    /// an enclosing [`Effect`](lumina::Effect).
    pub fn current_theme_untracked() -> Rc<dyn Theme> {
        if let Some(scoped) = current_scoped_theme() {
            return scoped;
        }
        Self::with_current(Self::get_untracked)
    }

    /// Returns the ambient context's [dark theme](Self::dark_theme).
    ///
    /// [`with_dark_theme`] reads this internally.
    pub fn current_dark() -> Rc<dyn Theme> {
        Self::with_current(Self::dark_theme)
    }

    /// Returns the ambient context's [light theme](Self::light_theme).
    ///
    /// [`with_light_theme`] reads this internally.
    pub fn current_light() -> Rc<dyn Theme> {
        Self::with_current(Self::light_theme)
    }
}

use std::cell::{OnceCell, RefCell};
use std::sync::Arc;

thread_local! {
    static AMBIENT_THEME: RefCell<Option<ThemeContext>> = const { RefCell::new(None) };
    static AMBIENT_THEME_VERSION: OnceCell<Signal<u64>> = const { OnceCell::new() };
    static DEFAULT_THEME: OnceCell<ThemeContext> = const { OnceCell::new() };
    static THEME_SCOPE_STACK: RefCell<Vec<Rc<dyn Theme>>> = const { RefCell::new(Vec::new()) };
    static SELECTION_INK_STACK: RefCell<Vec<SelectionInks>> = const { RefCell::new(Vec::new()) };
}

/// Primary and WCAG-AA-legible secondary text inks for content rendered inside
/// a selected collection row (`ListView`, `TreeView`, `Table`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SelectionInks {
    pub(crate) primary: Color,
    pub(crate) secondary: Color,
}

/// RAII guard that pops a pushed [`SelectionInks`] scope on drop (including on panic).
pub(crate) struct SelectionInkScopeGuard {
    _priv: (),
}

impl Drop for SelectionInkScopeGuard {
    fn drop(&mut self) {
        let _ = SELECTION_INK_STACK.try_with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

/// Pushes `inks` onto the thread-local selection-ink stack until the returned
/// guard drops, so `Label::caption()`, `Label::secondary()`, and `RichLabel`
/// inside a selected row adapt their ink to stay legible over `selected_bg`.
pub(crate) fn enter_selection_ink_scope(inks: SelectionInks) -> SelectionInkScopeGuard {
    SELECTION_INK_STACK.with(|stack| stack.borrow_mut().push(inks));
    SelectionInkScopeGuard { _priv: () }
}

/// Returns the active selected-row ink pair when building inside a selected
/// `ListView`, `TreeView`, or `Table` row.
pub(crate) fn current_selection_inks() -> Option<SelectionInks> {
    SELECTION_INK_STACK.with(|stack| stack.borrow().last().copied())
}

fn ambient_theme_version() -> Signal<u64> {
    AMBIENT_THEME_VERSION.with(|cell| cell.get_or_init(|| Signal::new(0)).clone())
}

/// RAII guard that pops a pushed scoped [`Theme`] on drop (including on panic).
pub(crate) struct ThemeScopeGuard {
    _priv: (),
}

impl Drop for ThemeScopeGuard {
    fn drop(&mut self) {
        let _ = THEME_SCOPE_STACK.try_with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

/// Pushes `theme` onto the ambient theme scope stack until the returned guard drops.
pub(crate) fn enter_theme_scope(theme: Rc<dyn Theme>) -> ThemeScopeGuard {
    THEME_SCOPE_STACK.with(|stack| stack.borrow_mut().push(theme));
    ThemeScopeGuard { _priv: () }
}

/// Returns the active [`with_theme`] override, or `None` when no theme scope
/// is pushed (so callers can preserve ambient reactivity when un-scoped).
pub(crate) fn current_scoped_theme() -> Option<Rc<dyn Theme>> {
    THEME_SCOPE_STACK.with(|stack| stack.borrow().last().cloned())
}

/// Returns the active scoped theme's `font_family` when a [`with_theme`] scope
/// is active and its font family differs from the outer ambient theme.
pub(crate) fn scoped_font_family_override() -> Option<Arc<str>> {
    let scoped = current_scoped_theme()?;
    let scoped_family = scoped.font_family();
    let ambient = ThemeContext::with_current(ThemeContext::get_untracked);
    if scoped_family != ambient.font_family() {
        Some(Arc::from(scoped_family))
    } else {
        None
    }
}

/// Returns the active scoped theme's `font_features` override when a
/// [`with_theme`] scope is active and its feature set differs from the outer
/// ambient theme. Returns `Some(FontFeatures::new())` when the scoped theme
/// clears features set on the ambient theme so outer features do not leak in.
pub(crate) fn scoped_font_features_override() -> Option<lumina::FontFeatures> {
    let scoped = current_scoped_theme()?;
    let scoped_features = scoped.font_features();
    let ambient = ThemeContext::with_current(ThemeContext::get_untracked);
    if scoped_features != ambient.font_features() {
        Some(scoped_features.unwrap_or_default())
    } else {
        None
    }
}

/// Returns the active scoped theme's primary text color when a [`with_theme`]
/// scope is active and its primary text color differs from the outer ambient
/// theme (for example, a light specimen preview inside a dark app shell).
pub(crate) fn scoped_text_color_override() -> Option<Color> {
    let scoped = current_scoped_theme()?;
    let scoped_text = scoped.label().color.unwrap_or(scoped.colors().text);
    let ambient = ThemeContext::with_current(ThemeContext::get_untracked);
    let ambient_text = ambient.label().color.unwrap_or(ambient.colors().text);
    if scoped_text != ambient_text {
        Some(scoped_text)
    } else {
        None
    }
}

/// Seeds inheritable theme defaults (`font_family`, `font_features`, and
/// `text_color`) from an active [`with_theme`] override when they differ from
/// the outer ambient theme, leaving explicit values untouched.
pub(crate) fn apply_scoped_theme_defaults(mut style: lumina::Style) -> lumina::Style {
    if style.font_family.is_none()
        && let Some(family) = scoped_font_family_override()
    {
        style.font_family = Some(family);
    }
    if style.inherited_font_features().is_none()
        && let Some(features) = scoped_font_features_override()
    {
        style = style.font_features(features);
    }
    if style.text_color.is_none()
        && let Some(text_color) = scoped_text_color_override()
    {
        style.text_color = Some(text_color);
    }
    style
}

/// Builds a subtree with `theme` as the ambient [`Theme`].
///
/// Every widget built inside `f` — including nested
/// [`component`](crate::component()) subtrees (across both initial and partial
/// rebuilds) and overlays opened from inside the subtree — inherits `theme`
/// unless it sets an explicit `.theme(...)` override.
///
/// The previous theme scope is restored automatically when `f` returns or
/// unwinds.
pub fn with_theme<R>(theme: Rc<dyn Theme>, f: impl FnOnce() -> R) -> R {
    let _guard = enter_theme_scope(theme);
    f()
}

/// Builds a subtree using the ambient context's [dark theme](ThemeContext::current_dark).
pub fn with_dark_theme<R>(f: impl FnOnce() -> R) -> R {
    with_theme(ThemeContext::current_dark(), f)
}

/// Builds a subtree using the ambient context's [light theme](ThemeContext::current_light).
pub fn with_light_theme<R>(f: impl FnOnce() -> R) -> R {
    with_theme(ThemeContext::current_light(), f)
}

impl std::fmt::Debug for ThemeContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThemeContext").finish_non_exhaustive()
    }
}

// =============================================================================
// Interaction State System
// =============================================================================

/// Per-interaction-state visuals for a widget element.
///
/// Widgets look different when idle, hovered, pressed, or disabled.
/// This struct holds the visual properties for each state. `None` means
/// "fall back to `idle`."
///
/// # Resolution Priority
///
/// [`resolve()`](Self::resolve) checks states in this fixed order:
///
/// **disabled > pressed > hover > focused > idle**
///
/// The first matching state with a `Some` value wins. If it's `None`,
/// `idle` is used. This is the single source of truth for all widget
/// visual states.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::{InteractionStates, ThumbVisuals};
///
/// // Minimal: just an idle state, everything else falls back
/// let simple = InteractionStates::uniform(ThumbVisuals::solid(16.0, Color::WHITE));
///
/// // Glass-on-press: thumb grows and becomes glass when pressed
/// let glass_on_press = InteractionStates {
///     idle: ThumbVisuals::solid(20.0, Color::WHITE),
///     hover: None,
///     pressed: Some(ThumbVisuals {
///         size: 26.0,
///         material: ThumbMaterial::Glass {
///             blur_radius: 10.0,
///             tint: Color::srgba(1.0, 1.0, 1.0, 0.3),
///         },
///         ..ThumbVisuals::solid(26.0, Color::TRANSPARENT)
///     }),
///     disabled: None,
///     focused: None,
/// };
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct InteractionStates<T: Clone> {
    /// Default/resting appearance.
    pub idle: T,
    /// Appearance when the pointer is over the widget. Falls back to `idle`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hover: Option<T>,
    /// Appearance when the widget is being pressed/dragged. Falls back to `idle`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub pressed: Option<T>,
    /// Appearance when the widget is disabled. Falls back to `idle`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub disabled: Option<T>,
    /// Appearance when the widget has keyboard focus. Falls back to `idle`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub focused: Option<T>,
}

impl<T: Clone> InteractionStates<T> {
    /// Creates states where all interaction states fall back to `idle`.
    pub fn uniform(idle: T) -> Self {
        Self {
            idle,
            hover: None,
            pressed: None,
            disabled: None,
            focused: None,
        }
    }

    /// Applies `f` to `self` in place and returns the updated states.
    #[inline]
    #[must_use]
    pub fn with(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }

    /// Resolves the visuals for the current interaction state.
    ///
    /// Priority: disabled > pressed > hover > focused > idle.
    pub fn resolve(&self, hovered: bool, pressed: bool, disabled: bool, focused: bool) -> &T {
        if disabled {
            self.disabled.as_ref().unwrap_or(&self.idle)
        } else if pressed {
            self.pressed.as_ref().unwrap_or(&self.idle)
        } else if hovered {
            self.hover.as_ref().unwrap_or(&self.idle)
        } else if focused {
            self.focused.as_ref().unwrap_or(&self.idle)
        } else {
            &self.idle
        }
    }
}

// =============================================================================
// Slider Thumb Visuals
// =============================================================================

/// Material type for a slider thumb.
///
/// Most themes use `Solid` — the thumb is an opaque circle. Glass themes
/// can use `Glass` to make the thumb translucent when pressed, revealing the
/// track beneath it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ThumbMaterial {
    /// Solid opaque fill.
    #[default]
    Solid,
    /// Glass/frosted effect — the thumb becomes translucent.
    ///
    /// When active, the thumb shows the track through a blurred, tinted surface,
    /// letting the user see the precise track position under their finger.
    Glass {
        /// Backdrop blur radius in pixels.
        blur_radius: f32,
        /// Tint color overlay on the blurred backdrop.
        #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
        tint: Color,
    },
}

/// Visual properties for a slider thumb in a specific interaction state.
///
/// Each field describes the thumb's appearance. Different interaction states
/// (idle, hover, pressed) can use different `ThumbVisuals` to create effects
/// like a slider handle that grows and becomes glass on press.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ThumbVisuals {
    /// Thumb diameter in logical pixels.
    pub size: f32,
    /// Thumb fill color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub color: Color,
    /// Thumb border width.
    pub border_width: f32,
    /// Thumb border color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub border_color: Color,
    /// Shadow blur radius (0 = no shadow).
    pub shadow_softness: f32,
    /// Shadow color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub shadow_color: Color,
    /// Shadow offset [x, y].
    pub shadow_offset: [f32; 2],
    /// Material type (solid or glass).
    pub material: ThumbMaterial,
}

impl Default for ThumbVisuals {
    fn default() -> Self {
        Self::solid(16.0, Color::WHITE)
    }
}

impl ThumbVisuals {
    /// Creates a solid thumb with sensible defaults.
    pub fn solid(size: f32, color: Color) -> Self {
        Self {
            size,
            color,
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
            shadow_softness: 4.0,
            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.2),
            shadow_offset: [0.0, 1.0],
            material: ThumbMaterial::Solid,
        }
    }

    /// Creates a translucent glass thumb for pressed state.
    pub fn glass(size: f32, blur_radius: f32, tint: Color) -> Self {
        Self {
            size,
            color: Color::TRANSPARENT,
            border_width: 0.5,
            border_color: Color::srgba(1.0, 1.0, 1.0, 0.3),
            shadow_softness: 6.0,
            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.25),
            shadow_offset: [0.0, 2.0],
            material: ThumbMaterial::Glass { blur_radius, tint },
        }
    }
}

// =============================================================================
// Glossy Control Faces
// =============================================================================

/// A control face painted as a vertical gradient with a shadow stack, for
/// themes whose controls are glossy rather than flat.
///
/// Every widget that accepts a `Gloss` takes it as `Option<Gloss>` defaulting
/// to `None`, where the widget paints its solid background exactly as before.
/// When set, the gloss *replaces* that background: the gradient becomes the
/// fill and the shadows are painted with it. Outer and inset shadows mix
/// freely, so one `Gloss` can carry a face gradient, an inner top hairline
/// (`inset`, zero blur, `[0, 1]` offset), a sunken crease, and a drop shadow.
///
/// This is the flat-widget counterpart to [`ButtonSurface`], which adds
/// blurred highlight layers, label ink, and per-state deltas on top of the
/// same fill-plus-shadows anatomy.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::Gloss;
/// use lumina::{Color, Shadow};
///
/// // A sunken field: pale face, dark crease along the inside top edge.
/// let field = Gloss::new(vec![
///     (Color::hex(0xF2F5F8), 0.0),
///     (Color::WHITE, 0.45),
/// ])
/// .shadows(vec![Shadow {
///     offset: [0.0, 1.0],
///     blur: 2.0,
///     spread: 0.0,
///     color: Color::BLACK.with_alpha(0.16),
///     inset: true,
/// }]);
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Gloss {
    /// Vertical gradient stops `(color, position 0..=1)`, top → bottom.
    /// Two stops at the same position give the hard mid-split of a classic
    /// two-tone glass control.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color::stops"))]
    pub fill: Vec<(Color, f32)>,
    /// Shadow stack painted with the face, in paint order.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub shadows: Vec<Shadow>,
}

impl Gloss {
    /// Creates a gloss from its vertical gradient stops, with no shadows.
    pub fn new(fill: impl Into<Vec<(Color, f32)>>) -> Self {
        Self {
            fill: fill.into(),
            shadows: Vec::new(),
        }
    }

    /// Sets the shadow stack painted with the face.
    pub fn shadows(mut self, shadows: impl Into<Vec<Shadow>>) -> Self {
        self.shadows = shadows.into();
        self
    }

    /// Builds the face's gradient definition (top → bottom).
    pub(crate) fn gradient(&self) -> lumina::GradientDefinition {
        directed_gradient(&self.fill, 90.0, 0.0)
    }

    /// Builds the face's gradient definition rotated across a horizontal axis
    /// (left → right), for vertical cylindrical controls such as a vertical
    /// scrollbar track or thumb.
    pub(crate) fn horizontal_gradient(&self) -> lumina::GradientDefinition {
        directed_gradient(&self.fill, 0.0, 0.0)
    }

    /// Paints this face onto `style`, replacing whatever flat background it
    /// carries.
    ///
    /// A gloss with fewer than two stops cannot describe a gradient; it is
    /// dropped rather than rendered as an arbitrary single color.
    /// `Theme::debug_validate` catches that case at theme construction in
    /// debug builds.
    pub fn apply(&self, style: lumina::Style) -> lumina::Style {
        if self.fill.len() < 2 {
            return style;
        }
        let style = style.inline_gradient(self.gradient());
        if self.shadows.is_empty() {
            style
        } else {
            style.box_shadow(self.shadows.clone())
        }
    }

    /// Paints this face rotated 90° so the gradient runs left → right and
    /// shadow offsets transpose `[x, y] → [y, x]`. Used by vertical scrollbars
    /// so one cross-sectional [`Gloss`] shades across both vertical and
    /// horizontal tracks and thumbs.
    pub(crate) fn apply_horizontal(&self, style: lumina::Style) -> lumina::Style {
        if self.fill.len() < 2 {
            return style;
        }
        let style = style.inline_gradient(self.horizontal_gradient());
        if self.shadows.is_empty() {
            style
        } else {
            let shadows: Vec<_> = self
                .shadows
                .iter()
                .map(|s| Shadow {
                    offset: [s.offset[1], s.offset[0]],
                    ..*s
                })
                .collect();
            style.box_shadow(shadows)
        }
    }

    /// Applies this face onto a [`StyleOverride`](lumina::StyleOverride) so a
    /// control can spring between flat and glossy (or two glossy) states.
    pub(crate) fn apply_override(&self, style: lumina::StyleOverride) -> lumina::StyleOverride {
        if self.fill.len() < 2 {
            return style;
        }
        let style = style.inline_gradient(self.gradient());
        if self.shadows.is_empty() {
            style
        } else {
            style.box_shadow(self.shadows.clone())
        }
    }

    /// Returns a copy with every color's alpha multiplied by `opacity`, so a
    /// glossy face can take part in a fade (an auto-hiding scrollbar) the same
    /// way a flat color does.
    pub(crate) fn with_opacity(&self, opacity: f32) -> Self {
        if opacity >= 1.0 {
            return self.clone();
        }
        Self {
            fill: self
                .fill
                .iter()
                .map(|&(c, p)| (c.with_alpha(c.alpha() * opacity), p))
                .collect(),
            shadows: self
                .shadows
                .iter()
                .map(|s| Shadow {
                    color: s.color.with_alpha(s.color.alpha() * opacity),
                    ..*s
                })
                .collect(),
        }
    }

    /// Returns a copy with every geometric quantity — shadow offsets, blurs,
    /// spreads — multiplied by `k`, mirroring [`ButtonSurface::scaled`].
    /// Colors and stop positions are untouched.
    pub(crate) fn scaled(&self, k: f32) -> Self {
        if k == 1.0 {
            return self.clone();
        }
        Self {
            fill: self.fill.clone(),
            shadows: self
                .shadows
                .iter()
                .map(|s| Shadow {
                    offset: [s.offset[0] * k, s.offset[1] * k],
                    blur: s.blur * k,
                    spread: s.spread * k,
                    ..*s
                })
                .collect(),
        }
    }
}

/// Builds a multi-stop linear gradient at `angle_deg` (`90.0` = top → bottom,
/// `0.0` = left → right) with a static brightness adjustment baked in.
pub(crate) fn directed_gradient(
    stops: &[(Color, f32)],
    angle_deg: f32,
    brightness: f32,
) -> lumina::GradientDefinition {
    let mut gradient = lumina::Gradient::linear(angle_deg);
    for &(color, position) in stops {
        gradient = gradient.stop(brighten(color, brightness), position);
    }
    gradient.build()
}

/// Builds a top→bottom multi-stop gradient from `(color, position)` stops,
/// with a static brightness adjustment baked in.
pub(crate) fn vertical_gradient(
    stops: &[(Color, f32)],
    brightness: f32,
) -> lumina::GradientDefinition {
    directed_gradient(stops, 90.0, brightness)
}

/// Lightens (`adj > 0`) or darkens (`adj < 0`) a color toward white/black,
/// preserving alpha — the static twin of `StyleOverride::brightness`.
pub(crate) fn brighten(color: Color, adj: f32) -> Color {
    if adj == 0.0 {
        return color;
    }
    let target = if adj > 0.0 { 1.0 } else { 0.0 };
    let t = adj.abs();
    let [r, g, b, a] = color.to_linear_rgba();
    Color::linear(
        r + (target - r) * t,
        g + (target - g) * t,
        b + (target - b) * t,
        a,
    )
}

/// `color` with each sRGB channel scaled by `factor` and clamped, its alpha
/// kept: a swatch darkened (`factor < 1`) or brightened on the encoded values
/// a colour picker shows. `Color` holds linear light, so this goes through
/// [`Color::to_srgba`] rather than its fields.
pub(crate) fn scale_srgb(color: Color, factor: f32) -> Color {
    let [r, g, b, a] = color.to_srgba();
    let scaled = |c: f32| (c * factor).min(1.0);
    Color::srgba(scaled(r), scaled(g), scaled(b), a)
}

/// `base` mixed `t` of the way to `toward` on the encoded sRGB channels, as
/// CSS `color-mix(in srgb)` and design tools mix opaque colours; `base`'s
/// alpha is kept.
pub(crate) fn mix_srgb(base: Color, toward: Color, t: f32) -> Color {
    let ([r0, g0, b0, a], [r1, g1, b1, _]) = (base.to_srgba(), toward.to_srgba());
    let mix = |from: f32, to: f32| from + (to - from) * t;
    Color::srgba(mix(r0, r1), mix(g0, g1), mix(b0, b1), a)
}

/// Gives `root` the theme's default text colour, font family, and OpenType font
/// features unless `root` sets its own.
///
/// Text takes its colour, font family, and font features from the nearest
/// ancestor that sets them. Every tree lumina-ui builds (the app root, each
/// overlay, a devtools panel) is seeded here so plain text and widgets inherit
/// the theme without stamping typography defaults on every leaf.
#[cfg(any(feature = "app-runner", feature = "overlays", feature = "test-harness"))]
pub(crate) fn seed_theme_defaults(root: View, theme: &dyn Theme) -> View {
    let color = theme.colors().text;
    let font_family = theme.font_family();
    let font_features = theme.font_features();
    root.with_style(|mut s| {
        if s.text_color.is_none() {
            s.text_color = Some(color);
        }
        if s.font_family.is_none() {
            s.font_family = Some(Arc::from(font_family));
        }
        if s.inherited_font_features().is_none()
            && let Some(features) = font_features
        {
            s = s.font_features(features);
        }
        s
    })
}

// =============================================================================
// Button Surfaces (gel)
// =============================================================================

/// Vertical anchor for a [`SurfaceHighlight`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum HighlightAnchor {
    /// Offset from the button's top edge, logical px.
    Top(f32),
    /// Offset from the button's bottom edge, logical px.
    Bottom(f32),
}

/// A decorative blurred layer composited over a button's fill — the top
/// shine or bottom glow of a gel button.
///
/// Highlights are blurred first, then clipped by the button's shape: a
/// button with highlights renders with `Overflow::Hidden`, so the blurred
/// gradient dissolves against the button edge instead of bleeding past it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct SurfaceHighlight {
    /// Horizontal inset from each side edge, logical px. The highlight's
    /// width follows the button's content-driven width minus both insets.
    pub inset_x: f32,
    /// Band height, logical px.
    pub height: f32,
    /// Vertical position.
    pub anchor: HighlightAnchor,
    /// Corner radii `[top-left, top-right, bottom-right, bottom-left]` — raw
    /// values; the engine's border-radius overlap rule scales down radii that
    /// exceed the band, so oversized "capsule" radii are fine as written.
    pub corner_radii: [f32; 4],
    /// Vertical gradient stops `(color, position 0..=1)`, top → bottom.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color::stops"))]
    pub fill: Vec<(Color, f32)>,
    /// Gaussian blur radius, logical px. `0.0` renders the band sharp.
    pub blur: f32,
    /// Render above the button's label so the blur washes the glyph tops
    /// (the classic gel shine). `false` renders beneath the label.
    pub above_label: bool,
}

impl SurfaceHighlight {
    /// Creates a sharp highlight band anchored beneath the button's label.
    ///
    /// Chain [`.with(...)`](Self::with) to configure `corner_radii`, `blur`,
    /// or `above_label`.
    #[inline]
    #[must_use]
    pub fn new(
        inset_x: f32,
        height: f32,
        anchor: HighlightAnchor,
        fill: impl Into<Vec<(Color, f32)>>,
    ) -> Self {
        Self {
            inset_x,
            height,
            anchor,
            corner_radii: [0.0; 4],
            fill: fill.into(),
            blur: 0.0,
            above_label: false,
        }
    }
}

/// Label ink treatment for a [`ButtonSurface`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct SurfaceLabel {
    /// Outline color and width, logical px. The outline grows outward from
    /// the glyph edge.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_color_width"
        )
    )]
    pub outline: Option<(Color, f32)>,
    /// Blurred text shadow: color, `[x, y]` offset, blur radius.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_text_shadow"
        )
    )]
    pub shadow: Option<(Color, [f32; 2], f32)>,
    /// Letter spacing, logical px.
    pub letter_spacing: f32,
}

/// A complete decorated button surface — a gel button.
///
/// When a variant's surface is set on [`ButtonTheme`], the button builds a
/// gradient-filled, shadow-stacked pill with blurred highlight layers instead
/// of the flat color path. All geometry is in logical px, designed against the
/// theme's button height; the widget applies density scaling.
///
/// Interaction states are expressed as deltas the engine can animate:
/// brightness on hover/press (applied to the gradient fill), an optional
/// pressed shadow stack, and a focus glow appended to the resting stack.
///
/// Surfaces are incompatible with [`ControlShape::Squircle`], which renders
/// through an inline material — an inline material suppresses the style-level
/// shadows and gradients a surface is made of. The widget skips corner
/// smoothing when a surface is active.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ButtonSurface {
    /// Vertical fill gradient stops `(color, position 0..=1)`, top → bottom.
    /// Translucent stops are intentional — classic gel fills sit around 62%
    /// alpha and pick up the surface behind them.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color::stops"))]
    pub fill: Vec<(Color, f32)>,
    /// Resting shadow stack in paint order; outer and inset shadows mix freely.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub shadows: Vec<Shadow>,
    /// Blurred decorative layers (shine, glow).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub highlights: Vec<SurfaceHighlight>,
    /// Glow shadow appended to the stack on keyboard focus. When set, this
    /// halo *is* the focus indicator: the focus ring is not drawn.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub focus_shadow: Option<Shadow>,
    /// Fill gradient on hover, replacing [`fill`](Self::fill) rather than
    /// washing it. Brightness can only move a fill toward white or black; a
    /// state that changes *hue* — Aero's neutral button flooding blue under
    /// the pointer — has to restate the stops. Blends stop-wise with `fill`
    /// when the stop counts match.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_stops"
        )
    )]
    pub hover_fill: Option<Vec<(Color, f32)>>,
    /// Fill gradient while pressed. See [`hover_fill`](Self::hover_fill).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_stops"
        )
    )]
    pub pressed_fill: Option<Vec<(Color, f32)>>,
    /// Brightness delta on hover (`0.0` = none, positive lightens). Applied on
    /// top of [`hover_fill`](Self::hover_fill) when both are set.
    #[cfg_attr(feature = "serde", serde(default))]
    pub hover_brightness: f32,
    /// Brightness delta while pressed (typically negative — gel darkens).
    #[cfg_attr(feature = "serde", serde(default))]
    pub pressed_brightness: f32,
    /// Hover-state shadow stack. Brightness alone can only wash a fill toward
    /// white or black; a surface whose hover state changes *hue* — Aero's blue
    /// inner glow blooming inside a neutral button — needs to restate the
    /// stack. Same length as `shadows` animates element-wise; a different
    /// length swaps at the transition midpoint.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hover_shadows: Option<Vec<Shadow>>,
    /// Pressed-state shadow stack (e.g. a deepened inset crease). The same
    /// length as `shadows` animates element-wise; a different length swaps at
    /// the transition midpoint.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub pressed_shadows: Option<Vec<Shadow>>,
    /// Label ink treatment.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub label: Option<SurfaceLabel>,
}

impl ButtonSurface {
    /// Creates a decorated button surface from its resting vertical gradient
    /// stops, with empty shadow/highlight stacks and neutral interaction
    /// deltas.
    ///
    /// Chain [`.with(...)`](Self::with) to populate `shadows`, `highlights`,
    /// `focus_shadow`, per-state fills, brightness deltas, or `label`.
    #[inline]
    #[must_use]
    pub fn new(fill: impl Into<Vec<(Color, f32)>>) -> Self {
        Self {
            fill: fill.into(),
            shadows: Vec::new(),
            highlights: Vec::new(),
            focus_shadow: None,
            hover_fill: None,
            pressed_fill: None,
            hover_brightness: 0.0,
            pressed_brightness: 0.0,
            hover_shadows: None,
            pressed_shadows: None,
            label: None,
        }
    }

    /// Returns a copy with every geometric quantity — shadow offsets, blurs,
    /// spreads, highlight boxes, label metrics — multiplied by `k`. Colors
    /// and stop positions are untouched. The button widget uses this to apply
    /// the theme's density scale, mirroring how flat buttons scale height and
    /// padding.
    pub(crate) fn scaled(&self, k: f32) -> Self {
        if k == 1.0 {
            return self.clone();
        }
        let scale_shadow = |s: &Shadow| Shadow {
            offset: [s.offset[0] * k, s.offset[1] * k],
            blur: s.blur * k,
            spread: s.spread * k,
            ..*s
        };
        Self {
            fill: self.fill.clone(),
            shadows: self.shadows.iter().map(scale_shadow).collect(),
            highlights: self
                .highlights
                .iter()
                .map(|h| SurfaceHighlight {
                    inset_x: h.inset_x * k,
                    height: h.height * k,
                    anchor: match h.anchor {
                        HighlightAnchor::Top(o) => HighlightAnchor::Top(o * k),
                        HighlightAnchor::Bottom(o) => HighlightAnchor::Bottom(o * k),
                    },
                    corner_radii: h.corner_radii.map(|r| r * k),
                    fill: h.fill.clone(),
                    blur: h.blur * k,
                    above_label: h.above_label,
                })
                .collect(),
            focus_shadow: self.focus_shadow.as_ref().map(scale_shadow),
            hover_fill: self.hover_fill.clone(),
            pressed_fill: self.pressed_fill.clone(),
            hover_brightness: self.hover_brightness,
            pressed_brightness: self.pressed_brightness,
            hover_shadows: self
                .hover_shadows
                .as_ref()
                .map(|v| v.iter().map(scale_shadow).collect()),
            pressed_shadows: self
                .pressed_shadows
                .as_ref()
                .map(|v| v.iter().map(scale_shadow).collect()),
            label: self.label.map(|l| SurfaceLabel {
                outline: l.outline.map(|(c, w)| (c, w * k)),
                shadow: l
                    .shadow
                    .map(|(c, off, blur)| (c, [off[0] * k, off[1] * k], blur * k)),
                letter_spacing: l.letter_spacing * k,
            }),
        }
    }
}

/// Theme colors for widget rendering.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ThemeColors {
    /// Primary brand color (buttons, selections).
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub primary: Color,
    /// Secondary/accent color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub secondary: Color,
    /// Background color for the page / app chrome.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub background: Color,
    /// Surface background for cards, panels, sidebars.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub surface: Color,
    /// Elevated surface background for popovers, dropdowns, modals.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub surface_elevated: Color,
    /// Primary text color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub text: Color,
    /// Secondary/muted text color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub text_secondary: Color,
    /// Tertiary text color for placeholders, timestamps, hints.
    /// Should meet WCAG 3:1 minimum on `background`.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub text_tertiary: Color,
    /// Disabled element color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub disabled: Color,
    /// Error/danger color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub error: Color,
    /// Success/positive color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub success: Color,
    /// Warning color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub warning: Color,
    /// Border color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub border: Color,
    /// Divider/separator color — thinner, lower-contrast than `border`.
    /// Used for horizontal rules, list separators, and internal panel divisions.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub divider: Color,
    /// Focus ring color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub focus_ring: Color,
    /// Selection background for text or items (typically accent at low alpha).
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub selection: Color,
    /// Hover overlay color (typically semi-transparent).
    ///
    /// Apply via [`lumina::StyleOverride::background_overlay`] so the tint
    /// composites monotonically over any resting fill (transparent, opaque, or
    /// translucent panels). Only pass it to [`lumina::StyleOverride::background`]
    /// on transparent views; for a pre-composited concrete color over a known
    /// fill, use [`hover_on`](Self::hover_on).
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub hover_overlay: Color,
    /// Press overlay color.
    ///
    /// Apply via [`lumina::StyleOverride::background_overlay`] (or
    /// [`press_on`](Self::press_on) for a pre-composited color over a known
    /// fill).
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub press_overlay: Color,
    /// The tint every other row of a striped list or table takes. A list or
    /// table theme's own `stripe_color` overrides it.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub row_stripe: Color,
}

/// Semantic text/ink color role resolved against [`ThemeColors`].
///
/// Use with [`Label::color_role`](crate::layout::Label::color_role) (or its
/// shorthands `.secondary()` / `.tertiary()`) and
/// [`ThemeColors::resolve_text_role`] instead of pulling raw color fields off
/// the ambient theme manually.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextColorRole {
    /// Primary body/heading ink (`colors.text`).
    Primary,
    /// Secondary muted ink (`colors.text_secondary`).
    Secondary,
    /// Tertiary placeholder/metadata ink (`colors.text_tertiary`).
    Tertiary,
    /// Accent/brand ink (`colors.primary`).
    Accent,
    /// Destructive/error semantic ink (`colors.error`).
    Error,
    /// Caution/warning semantic ink (`colors.warning`).
    Warning,
    /// Positive/success semantic ink (`colors.success`).
    Success,
    /// Disabled ink (muted `colors.text` at reduced alpha for legibility on both polarities).
    Disabled,
    /// High-contrast ink suited for text drawn over `colors.primary` (`best_ink(colors.primary)`).
    OnPrimary,
}

impl ThemeColors {
    /// Resolves a schema [`ThemeColorRole`] token directly against this palette.
    #[inline]
    pub const fn resolve_role(&self, role: ThemeColorRole) -> Color {
        role.get(self)
    }

    /// Resolves a semantic [`TextColorRole`] against this palette.
    pub fn resolve_text_role(&self, role: TextColorRole) -> Color {
        match role {
            TextColorRole::Primary => self.text,
            TextColorRole::Secondary => self.text_secondary,
            TextColorRole::Tertiary => self.text_tertiary,
            TextColorRole::Accent => self.primary,
            TextColorRole::Error => self.error,
            TextColorRole::Warning => self.warning,
            TextColorRole::Success => self.success,
            TextColorRole::Disabled => self.text.with_alpha(self.text.alpha() * 0.45),
            TextColorRole::OnPrimary => best_ink(self.primary),
        }
    }

    /// Returns the hover background over `base` by compositing
    /// [`hover_overlay`](Self::hover_overlay) over `base` in sRGB space.
    ///
    /// Passing [`Color::TRANSPARENT`] returns `hover_overlay` unchanged;
    /// passing an opaque fill keeps the hover target opaque so spring
    /// transitions stay monotonic in `BlendSpace::Srgb`.
    pub fn hover_on(&self, base: Color) -> Color {
        composite_over_srgb(self.hover_overlay, base)
    }

    /// Returns the pressed background over `base` by compositing
    /// [`press_overlay`](Self::press_overlay) over `base` in sRGB space.
    pub fn press_on(&self, base: Color) -> Color {
        composite_over_srgb(self.press_overlay, base)
    }
}

impl Default for ThemeColors {
    fn default() -> Self {
        Self {
            // Modern, accessible defaults
            primary: Color::hex(0x0066FF),                     // Blue
            secondary: Color::hex(0x6B7280),                   // Gray
            background: Color::hex(0xFFFFFF),                  // White
            surface: Color::hex(0xF9FAFB),                     // Light gray — cards, panels
            surface_elevated: Color::hex(0xFFFFFF),            // White — popovers, modals
            text: Color::hex(0x111827),                        // Near black
            text_secondary: Color::hex(0x6B7280),              // Medium gray
            text_tertiary: Color::hex(0x768499),               // Slate — >= 3.5:1 placeholders
            disabled: Color::hex(0xD1D5DB),                    // Light gray
            error: Color::hex(0xDC2626),                       // Red-600
            success: Color::hex(0x047857),                     // Emerald-700
            warning: Color::hex(0xB45309),                     // Amber-700
            border: Color::hex(0xE5E7EB),                      // Light border
            divider: Color::hex(0xF3F4F6),                     // Very subtle separator
            focus_ring: Color::hex(0x0066FF).with_alpha(0.85), // Blue with >= 3:1 focus contrast
            selection: Color::hex(0x0066FF).with_alpha(0.25),  // Blue tint
            hover_overlay: Color::BLACK.with_alpha(0.04),
            press_overlay: Color::BLACK.with_alpha(0.08),
            row_stripe: Color::BLACK.with_alpha(0.02),
        }
    }
}

/// How long the interface waits before something happens.
///
/// Timing is not motion. [`MotionProfile`] governs how a value travels once it
/// starts moving; this governs the pause before it starts at all — a submenu
/// that opens on hover, a tooltip that appears when the pointer settles. The
/// three steps are a scale a theme tunes as one personality: a patient theme
/// stretches all three, a decisive one tightens them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ThemeTiming {
    /// Barely a pause — a hint that the interface waited at all.
    #[cfg_attr(feature = "serde", serde(with = "config::duration_ms"))]
    pub fast: Duration,
    /// The default hesitation before a hover commits, as a submenu opens.
    #[cfg_attr(feature = "serde", serde(with = "config::duration_ms"))]
    pub normal: Duration,
    /// A forgiving pause, long enough to cross a gap without losing what you left.
    #[cfg_attr(feature = "serde", serde(with = "config::duration_ms"))]
    pub slow: Duration,
    /// How long the pointer must rest on a trigger before its tooltip appears.
    ///
    /// Off the fast/normal/slow scale on purpose: a tooltip waits far longer
    /// than any other delay, because it must not fire on a pointer passing
    /// through.
    #[cfg_attr(feature = "serde", serde(with = "config::duration_ms"))]
    pub tooltip_delay: Duration,
}

impl Default for ThemeTiming {
    fn default() -> Self {
        Self {
            fast: Duration::from_millis(100),
            normal: Duration::from_millis(200),
            slow: Duration::from_millis(300),
            tooltip_delay: Duration::from_millis(500),
        }
    }
}

/// Focus ring style configuration.
///
/// Controls the appearance of keyboard focus indicators across widgets.
/// Focus rings are critical for accessibility, making it clear which
/// element has keyboard focus.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::FocusRingTheme;
/// use lumina::Color;
///
/// let focus = FocusRingTheme::build(|f| {
///     f.width = 3.0;
///     f.offset = 2.0;
///     f.color = Color::hex(0x007AFF).with_alpha(0.5);
/// });
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct FocusRingTheme {
    /// How the focus indicator is rendered.
    pub style: FocusIndicatorStyle,
    /// Width of the focus ring border (or underline thickness).
    pub width: f32,
    /// Offset from the element edge (positive = outward). Only used for `Ring`.
    pub offset: f32,
    /// Color of the focus indicator.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub color: Color,
    /// Color for destructive/danger elements (e.g., delete buttons).
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub danger_color: Color,
    /// Whether focus indicator should only show on keyboard navigation.
    /// When true, clicking an element won't show the indicator.
    pub keyboard_only: bool,
}

impl Default for FocusRingTheme {
    fn default() -> Self {
        Self {
            style: FocusIndicatorStyle::Ring,
            width: 3.0,
            offset: 1.0,
            color: Color::hex(0x007AFF).with_alpha(0.5),
            danger_color: Color::hex(0xFF3B30).with_alpha(0.4),
            keyboard_only: true,
        }
    }
}

/// How the focus indicator is rendered around/below focused elements.
///
/// macOS and GNOME use outline rings; KDE Breeze and some Windows controls
/// use a bottom underline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum FocusIndicatorStyle {
    /// Outline ring around the element (macOS, GNOME).
    #[default]
    Ring,
    /// Horizontal line below the element (KDE Breeze, some Fluent controls).
    Underline,
}

// =============================================================================
// Cross-Cutting Platform Abstractions
// =============================================================================

/// How hover/press/focus interactions visually manifest.
///
/// macOS darkens on press, iOS scales down, Android ripples from the touch
/// point, Windows uses a reveal highlight. Widgets read this to decide how
/// to render interactive feedback.
///
/// # Widget Support
///
/// All five modes (Tint, Scale, Ripple, Reveal, None) are handled by the
/// core interactive widgets: button, checkbox, radio, toggle, and tabs.
/// Ripple and Reveal use Lumina's View-level shader effects. Widgets that
/// don't explicitly match a mode (e.g. slider, list) only respond to Tint
/// and None.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum InteractionFeedback {
    /// Darken or lighten the background on hover/press (macOS/Windows default).
    #[default]
    Tint,
    /// Scale down slightly on press.
    Scale {
        /// Scale factor on press (e.g., 0.97).
        factor: f32,
    },
    /// Radial ripple from the touch/click point (Material/Android style).
    Ripple,
    /// Cursor-tracking radial light that follows the pointer across surfaces
    /// (Windows Fluent "reveal highlight"). The light is a soft radial gradient
    /// centered on the pointer, visible on hover over interactive elements.
    Reveal,
    /// No visual interaction feedback.
    None,
}

impl InteractionFeedback {
    /// Applies view-level feedback effects (`Ripple` / `Reveal`) to `view` and
    /// augments `pressed` with any press-scale transform (`Scale`, or
    /// `tint_scale` under `Tint` for compact controls like checkboxes, toggles,
    /// and radios).
    ///
    /// Returns `(view, pressed)` so callers can attach `pressed` directly via
    /// [`View::pressed_style`](lumina::View::pressed_style) or through a row
    /// interaction group.
    pub fn apply_to(
        self,
        mut view: lumina::View,
        mut pressed: lumina::StyleOverride,
        ink: Color,
        tint_scale: Option<f32>,
    ) -> (lumina::View, lumina::StyleOverride) {
        match self {
            Self::Scale { factor } => {
                pressed = pressed.scale(factor);
            }
            Self::Tint => {
                if let Some(factor) = tint_scale {
                    pressed = pressed.scale(factor);
                }
            }
            Self::Ripple => {
                view = view.ripple(ink.with_alpha(0.12));
            }
            Self::Reveal => {
                view = view.reveal_highlight(ink.with_alpha(0.08));
            }
            Self::None => {}
        }
        (view, pressed)
    }
}

/// Shape language for controls beyond simple corner radius.
///
/// macOS uses rounded rectangles, iOS uses pill/capsule shapes, Material uses
/// a shape token system, and some designs use sharp corners or superellipses.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ControlShape {
    /// Fixed corner radius in logical pixels.
    Rounded {
        /// Corner radius.
        radius: f32,
    },
    /// Corner radius = half the control height (capsule/pill shape).
    Pill,
    /// No rounding — sharp 90° corners.
    Sharp,
    /// Superellipse (continuous-curvature corners — smoother than circular arcs).
    Squircle {
        /// Approximate corner radius.
        radius: f32,
    },
}

impl ControlShape {
    /// Resolves the corner radius for a single-row control of `height`.
    ///
    /// `Pill` resolves to `fallback.min(height * 0.5)` (pass `height * 0.5`
    /// for a full capsule, or a scaled token radius to cap pill rounding on
    /// inputs). `Sharp` resolves to `0.0`.
    pub fn control_radius(self, height: f32, fallback: f32) -> f32 {
        match self {
            Self::Rounded { radius } | Self::Squircle { radius } => radius,
            Self::Pill => fallback.min(height * 0.5),
            Self::Sharp => 0.0,
        }
    }

    /// Resolves the corner radius for a container or multi-line surface
    /// (panels, dialogs, text areas) where `Pill` rounding would distort the
    /// shape and therefore falls back to `fallback`.
    pub fn container_radius(self, fallback: f32) -> f32 {
        match self {
            Self::Rounded { radius } | Self::Squircle { radius } => radius,
            Self::Pill => fallback,
            Self::Sharp => 0.0,
        }
    }
}

impl Default for ControlShape {
    fn default() -> Self {
        Self::Rounded { radius: 8.0 }
    }
}

/// How depth and elevation are visually expressed.
///
/// macOS uses drop shadows, Material 3 uses tonal surface tints,
/// Windows uses acrylic/mica blur, and some designs are intentionally flat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ElevationStyle {
    /// Drop shadow with softness and offset.
    #[default]
    Shadow,
    /// Higher elevation = lighter surface tint, no shadow (Material 3).
    Tonal,
    /// Background blur / vibrancy (macOS vibrancy, Windows acrylic).
    Blur,
    /// No visual elevation — completely flat.
    Flat,
}

/// Standardized shadow depth levels for consistent elevation across widgets.
///
/// Each level maps to a [`ShadowPreset`] via [`Theme::shadow_preset()`].
/// Themes define their own shadow parameters per level — for example,
/// `FrostedTheme` uses subtle shadows while `HighContrastTheme` uses none.
///
/// # Levels
///
/// | Level | Typical softness | Use case |
/// |-------|-----------------|----------|
/// | `None` | 0 | Flat elements, high-contrast mode |
/// | `Xs` | ~2px | Subtle indicators, pressed states |
/// | `Sm` | ~4px | Cards, panels, toggle knobs |
/// | `Md` | ~8px | Menus, toasts, elevated panels |
/// | `Lg` | ~12px | Dialogs, dropdowns, popovers |
/// | `Xl` | ~16px | Dialogs, inspector panels, large overlays |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ShadowLevel {
    /// No shadow.
    #[default]
    None,
    /// Extra-small shadow — subtle indicators, pressed states.
    Xs,
    /// Small shadow — cards, panels, toggle knobs.
    Sm,
    /// Medium shadow — menus, toasts, elevated panels.
    Md,
    /// Large shadow — dialogs, dropdowns, popovers.
    Lg,
    /// Extra-large shadow — inspector panels, large overlays.
    Xl,
}

/// Concrete shadow parameters for a given [`ShadowLevel`].
///
/// Returned by [`Theme::shadow_preset()`]. Apply to a `Style` via:
///
/// ```ignore
/// let preset = theme.shadow_preset(ShadowLevel::Md);
/// style.shadow(preset.softness, preset.color, preset.offset)
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ShadowPreset {
    /// Blur radius in logical pixels.
    pub softness: f32,
    /// Shadow color (typically black at varying alpha).
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub color: Color,
    /// Offset `[x, y]` in logical pixels.
    pub offset: [f32; 2],
}

impl Default for ShadowPreset {
    fn default() -> Self {
        Self::NONE
    }
}

impl ShadowPreset {
    /// No shadow (zero softness, transparent color).
    pub const NONE: Self = Self {
        softness: 0.0,
        color: Color::TRANSPARENT,
        offset: [0.0, 0.0],
    };

    /// Creates a shadow preset from blur softness, color, and `[x, y]` offset.
    #[inline]
    #[must_use]
    pub const fn new(softness: f32, color: Color, offset: [f32; 2]) -> Self {
        Self {
            softness,
            color,
            offset,
        }
    }
}

/// Behavior when scrolling past content boundaries.
///
/// macOS/iOS use rubber-band bounce, Android shows an edge glow, and Windows
/// clamps to a hard stop. This is the scroll-physics behavior enum, owned by
/// Lumina as [`lumina::OverscrollMode`] (where the [`Scroller`](lumina::Scroller)
/// primitive consumes it) and re-exported here under the theme's name so
/// `Theme::scroll_overscroll` and the per-theme overrides read naturally.
pub use lumina::OverscrollMode as ScrollOverscroll;

/// Ordering of action buttons in dialogs and confirmation bars.
///
/// macOS puts the confirm/primary button on the trailing (right) end,
/// Windows puts it on the leading (left) end, and iOS stacks buttons
/// vertically with destructive actions last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ButtonOrder {
    /// Confirm/primary on the trailing end (macOS).
    #[default]
    ConfirmTrailing,
    /// Confirm/primary on the leading end (Windows).
    ConfirmLeading,
    /// Buttons stacked vertically, destructive last (iOS alerts).
    Stacked,
}

/// How list/table separators are rendered.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum SeparatorStyle {
    /// Full-width line (Android, Windows).
    #[default]
    FullWidth,
    /// Inset from the leading edge.
    Inset {
        /// Leading inset in logical pixels (typically 16–20).
        leading: f32,
    },
    /// No visible separator.
    None,
}

/// Structural variant for text input fields.
///
/// macOS uses bordered rectangles, Windows Fluent uses underlined inputs,
/// and Material offers both outlined and filled variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum TextFieldVariant {
    /// Bordered rectangle.
    #[default]
    Outlined,
    /// Bottom border only (Windows Fluent).
    Underlined,
    /// Filled background with no visible border (Material filled).
    Filled,
}

mod styled_text_sealed {
    pub trait Sealed {}
    impl Sealed for lumina::View {}
    impl Sealed for crate::layout::Label {}
}

/// Applies a resolved [`TextMetrics`] in a [`View`] builder chain.
///
/// ```ignore
/// View::new().text("Save").typography(theme.text_style(TextTier::Control))
/// ```
pub trait StyledText: styled_text_sealed::Sealed + Sized {
    /// Sets font size, line height, weight, and letter spacing from `style`.
    fn typography(self, style: TextMetrics) -> Self;

    /// Sets the text's tier in the type ramp, resolved at layout against the
    /// tokens the runner installs from the theme.
    ///
    /// The reason a bare `font_size` is never the convenient choice.
    ///
    /// ```ignore
    /// View::new().text("Save").text_tier(TextTier::Control)
    /// ```
    fn text_tier(self, tier: TextTier) -> Self;
}

impl StyledText for View {
    fn typography(self, style: TextMetrics) -> Self {
        style.apply(self)
    }

    fn text_tier(self, tier: TextTier) -> Self {
        View::text_tier(self, tier)
    }
}

// =============================================================================
// Utility Functions
// =============================================================================

/// Computes a tonal surface color at the given elevation.
///
/// Uses the Material 3 logarithmic formula: `alpha = (4.5 × ln(dp + 1) + 2) / 100`.
/// The `tint` color (typically the theme's primary color) is composited over
/// `surface` at the computed alpha.
///
/// Reference values:
///   0dp → 0%,  1dp → 5.1%,  2dp → 6.9%,  3dp → 8.2%,
///   4dp → 9.2%,  6dp → 10.8%,  8dp → 11.9%,  12dp → 13.5%,  24dp → 16.5%
pub fn tonal_surface(surface: Color, tint: Color, elevation_dp: f32) -> Color {
    if elevation_dp <= 0.0 {
        return surface;
    }
    let alpha = ((4.5 * (elevation_dp + 1.0).ln()) + 2.0) / 100.0;
    mix_srgb(surface, tint, alpha)
}

// =============================================================================
// Theme Validation Helpers
// =============================================================================

/// Assert that f32 fields are finite and positive (> 0).
macro_rules! assert_positive {
    ($($field:expr),+ $(,)?) => {
        $(debug_assert!(
            $field > 0.0 && $field.is_finite(),
            concat!(stringify!($field), " must be positive and finite, got {}"),
            $field,
        );)+
    };
}

/// Assert that f32 fields are finite and non-negative (>= 0).
macro_rules! assert_non_negative {
    ($($field:expr),+ $(,)?) => {
        $(debug_assert!(
            $field >= 0.0 && $field.is_finite(),
            concat!(stringify!($field), " must be non-negative and finite, got {}"),
            $field,
        );)+
    };
}

/// Assert that f32 fields are in the unit range [0.0, 1.0].
macro_rules! assert_unit {
    ($($field:expr),+ $(,)?) => {
        $(debug_assert!(
            (0.0..=1.0).contains(&$field) && $field.is_finite(),
            concat!(stringify!($field), " must be in 0.0..=1.0, got {}"),
            $field,
        );)+
    };
}

// =============================================================================
// Widget-Specific Theme Configurations
// =============================================================================

/// Button widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ButtonTheme {
    /// Button height in logical pixels.
    pub height: f32,
    /// Horizontal padding inside buttons.
    pub padding_horizontal: f32,
    /// Vertical padding inside buttons.
    pub padding_vertical: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Border width.
    pub border_width: f32,
    /// Primary variant background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub primary_background: Option<Color>,
    /// Primary variant hover background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub primary_hover: Option<Color>,
    /// Primary variant pressed background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub primary_pressed: Option<Color>,
    /// Primary variant text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub primary_text: Option<Color>,
    /// Primary variant border: `(width, color)`. `None` = no border (solid
    /// fill, the default idiom). For the "accent-rimmed face" idiom — the
    /// default-button style KDE Breeze uses — see `BreezeTheme`.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub primary_border: Option<(f32, Color)>,
    /// Secondary variant background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub secondary_background: Option<Color>,
    /// Secondary variant text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub secondary_text: Option<Color>,
    /// Secondary variant hover background. `None` = the rest face darkened
    /// 6% (default).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub secondary_hover: Option<Color>,
    /// Secondary variant pressed background. `None` = the rest face darkened
    /// 12% (default).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub secondary_pressed: Option<Color>,
    /// Secondary variant border. `None` = accent border at `border_width`
    /// (default).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub secondary_border: Option<(f32, Color)>,
    /// Danger variant background. `None` = solid error fill (default).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub danger_background: Option<Color>,
    /// Danger variant hover background. `None` = the rest face adjusted
    /// 10% toward the light/dark side (default).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub danger_hover: Option<Color>,
    /// Danger variant pressed background. `None` = the rest face darkened
    /// 20% (default).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub danger_pressed: Option<Color>,
    /// Danger variant text color. `None` = contrast text on the background
    /// (default).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub danger_text: Option<Color>,
    /// Danger variant border. `None` = no border (default).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub danger_border: Option<(f32, Color)>,
    /// Ghost variant text color (defaults to theme text color).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub ghost_text_color: Option<Color>,
    /// Ghost variant hover background.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub ghost_hover_background: Option<Color>,
    /// Ghost variant border color at rest (defaults to transparent — no border).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub ghost_border_color: Option<Color>,
    /// Disabled background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub disabled_background: Option<Color>,
    /// Disabled text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub disabled_text: Option<Color>,
    /// Ramp tier for the label.
    pub text: TextTier,
    /// Subtle vertical gradient strength on button backgrounds.
    ///
    /// `0.0` = flat solid color (macOS, Material). Positive values lighten the
    /// top edge relative to the background color (KDE Breeze style ~0.03).
    pub gradient_strength: f32,
    /// Decorated (gel) surface for the Primary variant. `None` = flat colors.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub primary_surface: Option<ButtonSurface>,
    /// Decorated (gel) surface for the Secondary variant. `None` = flat colors.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub secondary_surface: Option<ButtonSurface>,
    /// Decorated (gel) surface for the Danger variant. `None` = flat colors.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub danger_surface: Option<ButtonSurface>,
}

impl Default for ButtonTheme {
    fn default() -> Self {
        Self {
            height: 36.0,
            padding_horizontal: 16.0,
            padding_vertical: 8.0,
            corner_radius: 8.0,
            border_width: 1.0,
            primary_background: None, // Uses theme.colors.primary
            primary_hover: None,      // Auto-derived from primary
            primary_pressed: None,    // Auto-derived from primary
            primary_text: None,       // Uses theme.colors.background
            primary_border: None,     // No border (solid fill)
            secondary_background: None,
            secondary_text: None,
            secondary_hover: None,   // Auto-derived (face darkened 6%)
            secondary_pressed: None, // Auto-derived (face darkened 12%)
            secondary_border: None,  // Accent border at border_width
            danger_background: None, // Solid error fill
            danger_hover: None,      // Auto-derived from the fill
            danger_pressed: None,    // Auto-derived from the fill
            danger_text: None,       // Contrast text on the fill
            danger_border: None,     // No border
            ghost_text_color: None,
            ghost_hover_background: None,
            ghost_border_color: None,
            disabled_background: None,
            disabled_text: None,
            text: TextTier::Control,
            gradient_strength: 0.0,
            primary_surface: None,
            secondary_surface: None,
            danger_surface: None,
        }
    }
}

/// Text input widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct TextInputTheme {
    /// Input height in logical pixels.
    pub height: f32,
    /// Horizontal padding.
    pub padding_horizontal: f32,
    /// Vertical padding.
    pub padding_vertical: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Border width.
    pub border_width: f32,
    /// Background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Border color when unfocused.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Border color when focused.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub focus_border_color: Option<Color>,
    /// Text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub text_color: Option<Color>,
    /// Placeholder text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub placeholder_color: Option<Color>,
    /// Selection background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selection_color: Option<Color>,
    /// Cursor color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub cursor_color: Option<Color>,
    /// Cursor width.
    pub cursor_width: f32,
    /// Cursor blink interval in milliseconds (0 = no blink). Default: 530ms.
    pub cursor_blink_ms: u64,
    /// Ramp tier for the field text.
    pub text: TextTier,
    /// Line height multiplier for multi-line text areas.
    /// `None` uses the [`TextTier::Body`] leading.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub line_height_multiplier: Option<f32>,
    /// Width of number input stepper buttons.
    pub stepper_width: f32,
    /// Glossy face for the field, replacing [`background`](Self::background).
    /// A sunken field is this gloss carrying an inset crease along its top
    /// inside edge.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub field_gloss: Option<Gloss>,
    /// Glossy resting face for number-input stepper buttons (`▲`/`▼`).
    /// When `None`, steppers render as transparent icon buttons with a flat
    /// hover wash.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub stepper_gloss: Option<Gloss>,
    /// Glossy pressed face for the active number-input stepper half (e.g.
    /// Aqua's blue/graphite gel on press).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub stepper_pressed_gloss: Option<Gloss>,
    /// What a password field draws for each character of its text. • (U+2022,
    /// WebKit's and Flutter's) by default; ● (U+25CF) is Windows' and Qt's.
    pub password_mask: char,
}

impl Default for TextInputTheme {
    fn default() -> Self {
        Self {
            height: 36.0,
            padding_horizontal: 12.0,
            padding_vertical: 8.0,
            corner_radius: 8.0,
            border_width: 1.0,
            background: None,
            border_color: None,
            focus_border_color: None,
            text_color: None,
            placeholder_color: None,
            selection_color: None,
            cursor_color: None,
            cursor_width: 2.0,
            cursor_blink_ms: 530,
            text: TextTier::Control,
            line_height_multiplier: None,
            stepper_width: 32.0,
            field_gloss: None,
            stepper_gloss: None,
            stepper_pressed_gloss: None,
            password_mask: '\u{2022}',
        }
    }
}

/// Semantic syntax-highlighting token overrides for [`CodeEditorTheme`].
///
/// Unset (`None`) slots derive polarity- and contrast-aware colors from the
/// active theme's semantic palette (`primary`, `success`, `warning`, `error`,
/// `text_tertiary`) via OKLCH hue rotation and contrast nudging.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct SyntaxPalette {
    /// Language keywords (`fn`, `let`, `if`, `match`, `pub`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub keyword: Option<Color>,
    /// String and character literals.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub string: Option<Color>,
    /// Numeric literals.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub number: Option<Color>,
    /// Line and block comments.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub comment: Option<Color>,
    /// Type, struct, enum, and trait names.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub type_name: Option<Color>,
    /// Function and method identifiers.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub function: Option<Color>,
    /// Operators (`+`, `->`, `::`, `=>`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub operator: Option<Color>,
    /// Constants, booleans, and enum variants.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub constant: Option<Color>,
    /// Attributes, macros, and annotations (`#[derive]`, `println!`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub attribute: Option<Color>,
    /// Punctuation and delimiters.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub punctuation: Option<Color>,
}

/// Theme tokens for the virtualized [`code_editor`](crate::widgets::code_editor) widget.
///
/// Every `Option<Color>` field falls back to the active theme's semantic
/// palette when `None`, so editors look intentional across every built-in and
/// custom theme with zero configuration.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct CodeEditorTheme {
    /// Editor surface background (`None` → `colors.background`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Gutter column background (`None` → `colors.surface`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub gutter_background: Option<Color>,
    /// Inactive gutter line-number color (`None` → `colors.text_tertiary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub gutter_text: Option<Color>,
    /// Active line-number color (`None` → `colors.text`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub gutter_active_text: Option<Color>,
    /// Divider separating the gutter from code content (`None` → `colors.divider`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub gutter_border: Option<Color>,
    /// Highlight tint on the primary caret's line (`None` → subtle primary/hover tint).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_line_background: Option<Color>,
    /// Unfocused outer border (`None` → `colors.border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Focused outer border (`None` → `colors.primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub focus_border_color: Option<Color>,
    /// Primary selection fill (`None` → `colors.selection`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selection_color: Option<Color>,
    /// Secondary multi-cursor selection fill (`None` → softer `colors.selection`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub secondary_selection_color: Option<Color>,
    /// Caret color (`None` → `colors.primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub caret_color: Option<Color>,
    /// Caret width in logical pixels.
    pub caret_width: f32,
    /// Caret blink interval in milliseconds (`0` disables blinking).
    pub caret_blink_ms: u64,
    /// Matching bracket pair highlight (`None` → subtle `colors.primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub matching_bracket_background: Option<Color>,
    /// Background highlight for inactive search matches (`None` → subtle `colors.warning`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub search_match_background: Option<Color>,
    /// Background highlight for the active search match (`None` → stronger `colors.warning`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_search_match_background: Option<Color>,
    /// Diagnostic underline/marker color for errors (`None` → `colors.error`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub diagnostic_error: Option<Color>,
    /// Diagnostic underline/marker color for warnings (`None` → `colors.warning`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub diagnostic_warning: Option<Color>,
    /// Diagnostic underline/marker color for info (`None` → `colors.primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub diagnostic_info: Option<Color>,
    /// Diagnostic underline/marker color for hints (`None` → `colors.text_tertiary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub diagnostic_hint: Option<Color>,
    /// Outer border width in logical pixels.
    pub border_width: f32,
    /// Outer corner radius (`None` → `theme.radii().md`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub corner_radius: Option<f32>,
    /// Typography tier for editor code text.
    pub text: TextTier,
    /// Optional line-height multiplier override (`None` → `1.45`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub line_height_multiplier: Option<f32>,
    /// Horizontal padding inside the gutter column (logical pixels).
    pub gutter_padding_h: f32,
    /// Horizontal padding inside the code viewport (logical pixels).
    pub content_padding_h: f32,
    /// Vertical padding at the top/bottom of the code viewport (logical pixels).
    pub content_padding_v: f32,
    /// Syntax-highlighting token overrides.
    pub syntax: SyntaxPalette,
}

impl Default for CodeEditorTheme {
    fn default() -> Self {
        Self {
            background: None,
            gutter_background: None,
            gutter_text: None,
            gutter_active_text: None,
            gutter_border: None,
            active_line_background: None,
            border_color: None,
            focus_border_color: None,
            selection_color: None,
            secondary_selection_color: None,
            caret_color: None,
            caret_width: 2.0,
            caret_blink_ms: 530,
            matching_bracket_background: None,
            search_match_background: None,
            active_search_match_background: None,
            diagnostic_error: None,
            diagnostic_warning: None,
            diagnostic_info: None,
            diagnostic_hint: None,
            border_width: 1.0,
            corner_radius: None,
            text: TextTier::Control,
            line_height_multiplier: Some(1.45),
            gutter_padding_h: 10.0,
            content_padding_h: 12.0,
            content_padding_v: 6.0,
            syntax: SyntaxPalette::default(),
        }
    }
}

/// Visual geometry and interaction style for touch text-selection handles.
///
/// The handle style controls both how handles are drawn and the default
/// long-press gesture inside editable text:
/// - [`Lollipop`](Self::Lollipop): circular knob mounted on a thin vertical
///   stem (top-left for start, bottom-right for end); long-press places the
///   caret under a live magnifier loupe.
/// - [`Teardrop`](Self::Teardrop): droplet hanging below the line (mirrored
///   for start/end, symmetric for insertion); long-press selects the word
///   under the finger and reveals handles and the edit menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum HandleStyle {
    /// Circular knob on a thin stem along the selection edge.
    Lollipop,
    /// Droplet hanging beneath the selection edge.
    #[default]
    Teardrop,
}

/// Theme tokens for touch text-selection handles.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct HandleTheme {
    /// Visual handle shape and touch-selection gesture idiom.
    pub style: HandleStyle,
    /// Handle fill color (`None` falls back to `theme.colors().primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub color: Option<Color>,
    /// Vertical stem thickness in logical pixels (used by [`HandleStyle::Lollipop`]).
    pub stem_width: f32,
    /// Visual knob / droplet diameter in logical pixels.
    pub knob_size: f32,
    /// Optional contrasting outline width around the handle (used e.g. in high-contrast themes).
    pub border_width: f32,
    /// Optional outline color (`None` falls back to `theme.colors().background`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Minimum touch hit target size in logical pixels (also floored by `Density::min_target_size`).
    pub target_size: f32,
}

impl HandleTheme {
    /// Lollipop handle preset (12px knob, 2px stem, 44px touch target).
    pub fn lollipop() -> Self {
        Self {
            style: HandleStyle::Lollipop,
            color: None,
            stem_width: 2.0,
            knob_size: 12.0,
            border_width: 0.0,
            border_color: None,
            target_size: 44.0,
        }
    }

    /// Teardrop handle preset (18px drop, 44px touch target).
    pub fn teardrop() -> Self {
        Self {
            style: HandleStyle::Teardrop,
            color: None,
            stem_width: 2.0,
            knob_size: 18.0,
            border_width: 0.0,
            border_color: None,
            target_size: 44.0,
        }
    }
}

impl Default for HandleTheme {
    fn default() -> Self {
        Self::teardrop()
    }
}

/// Visual shape of the floating touch text-selection magnifier loupe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum MagnifierStyle {
    /// Circular/oval loupe centered above the finger.
    Round,
    /// Rounded horizontal bar loupe above the finger.
    #[default]
    Bar,
}

/// Theme tokens for the touch text-selection magnifier loupe.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct MagnifierTheme {
    /// Loupe geometry (`Round` ellipse or `Bar` rounded rectangle).
    pub style: MagnifierStyle,
    /// Loupe width in logical pixels.
    pub width: f32,
    /// Loupe height in logical pixels.
    pub height: f32,
    /// Magnification factor (`1.25` = 125%, `1.5` = 150%).
    pub zoom: f32,
    /// Vertical clearance above the sampled text point in logical pixels.
    pub vertical_offset: f32,
    /// Corner radius in logical pixels for [`MagnifierStyle::Bar`].
    pub corner_radius: f32,
    /// Border width around the loupe frame in logical pixels.
    pub border_width: f32,
    /// Border color (`None` falls back to `theme.colors().border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Shadow elevation level for the floating loupe.
    pub shadow_level: ShadowLevel,
}

impl MagnifierTheme {
    /// Round loupe preset (92x92 ellipse, 1.5x zoom, 66px offset).
    pub fn round() -> Self {
        Self {
            style: MagnifierStyle::Round,
            width: 92.0,
            height: 92.0,
            zoom: 1.5,
            vertical_offset: 66.0,
            corner_radius: 46.0,
            border_width: 1.5,
            border_color: None,
            shadow_level: ShadowLevel::Lg,
        }
    }

    /// Horizontal bar loupe preset (108x48, 1.25x zoom, 50px offset).
    pub fn bar(corner_radius: f32) -> Self {
        Self {
            style: MagnifierStyle::Bar,
            width: 108.0,
            height: 48.0,
            zoom: 1.25,
            vertical_offset: 50.0,
            corner_radius,
            border_width: 1.5,
            border_color: None,
            shadow_level: ShadowLevel::Lg,
        }
    }
}

impl Default for MagnifierTheme {
    fn default() -> Self {
        Self::bar(8.0)
    }
}

/// Checkbox widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct CheckboxTheme {
    /// Size of the checkbox box.
    pub size: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Border width when unchecked.
    pub border_width: f32,
    /// Gap between checkbox and label.
    pub label_gap: f32,
    /// Unchecked background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub unchecked_background: Option<Color>,
    /// Unchecked border color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub unchecked_border: Option<Color>,
    /// Checked background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub checked_background: Option<Color>,
    /// Check mark color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub check_color: Option<Color>,
    /// Hover background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_background: Option<Color>,
    /// Glossy face for the unchecked box, replacing
    /// [`unchecked_background`](Self::unchecked_background).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub unchecked_gloss: Option<Gloss>,
    /// Glossy face for the checked box, replacing
    /// [`checked_background`](Self::checked_background).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub checked_gloss: Option<Gloss>,
    /// Ramp tier for the label.
    pub text: TextTier,
}

impl Default for CheckboxTheme {
    fn default() -> Self {
        Self {
            size: 18.0,
            corner_radius: 4.0,
            border_width: 2.0,
            label_gap: 8.0,
            unchecked_background: None,
            unchecked_border: None,
            checked_background: None, // Uses theme.colors.primary
            check_color: None,        // Uses theme.colors.background
            hover_background: None,
            unchecked_gloss: None,
            checked_gloss: None,
            text: TextTier::Control,
        }
    }
}

/// Toggle/Switch widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ToggleTheme {
    /// Track width.
    pub track_width: f32,
    /// Track height.
    pub track_height: f32,
    /// Knob width.
    pub knob_width: f32,
    /// Knob height.
    pub knob_height: f32,
    /// Padding between track edge and knob edge.
    pub knob_inset: f32,
    /// Gap between toggle and label text.
    pub label_gap: f32,
    /// Ramp tier for the label.
    pub text: TextTier,
    /// Track color when on.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub on_color: Option<Color>,
    /// Track color when off.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub off_color: Option<Color>,
    /// Knob color (used in both states unless `on_knob_color` overrides the on state).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub knob_color: Option<Color>,
    /// Knob color when toggled on. `None` = reuse `knob_color`.
    /// Useful when a dark theme pairs a dark off-track with a bright accent on-track.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub on_knob_color: Option<Color>,
    /// Track hover overlay color when off.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub off_hover_color: Option<Color>,
    /// Track hover color when on. `None` = auto-darken `on_color * 0.9`.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub on_hover_color: Option<Color>,
    /// Knob shadow blur radius. `0.0` disables the shadow entirely.
    pub knob_shadow_softness: f32,
    /// Knob shadow color.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub knob_shadow_color: Color,
    /// Knob shadow offset `[x, y]`.
    pub knob_shadow_offset: [f32; 2],
    /// Track corner radius. `None` = pill shape (`height / 2`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub track_radius: Option<f32>,
    /// Knob corner radius. `None` = pill (`knob_height / 2`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub knob_radius: Option<f32>,
    /// Track border width. `0.0` = no border.
    pub track_border_width: f32,
    /// Track border color when off (e.g. Windows 11 toggle border).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub off_border_color: Option<Color>,
    /// Track border color when on.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub on_border_color: Option<Color>,
    /// Glossy face for the track when off, replacing [`off_color`](Self::off_color).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub off_gloss: Option<Gloss>,
    /// Glossy face for the track when on, replacing [`on_color`](Self::on_color).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub on_gloss: Option<Gloss>,
    /// Glossy face for the sliding knob, replacing [`knob_color`](Self::knob_color).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub knob_gloss: Option<Gloss>,
}

impl Default for ToggleTheme {
    fn default() -> Self {
        Self {
            track_width: 38.0,
            track_height: 18.0,
            knob_width: 22.0,
            knob_height: 14.0,
            knob_inset: 2.0,
            label_gap: 8.0,
            text: TextTier::Control,
            on_color: None,   // Falls back to theme.colors.primary
            off_color: None,  // Falls back to theme.colors.border
            knob_color: None, // Falls back to Color::WHITE
            on_knob_color: None,
            off_hover_color: None,
            on_hover_color: None,
            knob_shadow_softness: 2.0,
            knob_shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.12),
            knob_shadow_offset: [0.0, 1.0],
            track_radius: None,
            knob_radius: None,
            track_border_width: 0.0,
            off_border_color: None,
            on_border_color: None,
            off_gloss: None,
            on_gloss: None,
            knob_gloss: None,
        }
    }
}

/// Radio group widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct RadioTheme {
    /// Outer circle diameter.
    pub circle_size: f32,
    /// Inner dot diameter when selected.
    pub dot_size: f32,
    /// Outer circle border width.
    pub border_width: f32,
    /// Gap between radio button and label text.
    pub label_gap: f32,
    /// Gap between radio options in a group.
    pub group_gap: f32,
    /// Ramp tier for the label.
    pub text: TextTier,
    /// Unselected circle border color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub unchecked_border: Option<Color>,
    /// Selected circle border color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub checked_border: Option<Color>,
    /// Selected circle background fill color. `None` = outline-only circle
    /// (default). Set to the theme accent alongside a white [`dot_color`](Self::dot_color)
    /// for solid-disc radio buttons (e.g. GNOME Adwaita).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub checked_background: Option<Color>,
    /// Inner dot color when selected.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub dot_color: Option<Color>,
    /// Hover background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_color: Option<Color>,
    /// Corner radius for the outer shape. `None` = fully round (`circle_size / 2`).
    ///
    /// Set to `Some(2.0)` for square/geometric radio buttons that match a sharp
    /// design language, or leave `None` for the standard circular shape.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub corner_radius: Option<f32>,
    /// Corner radius for the inner dot. `None` = fully round (`dot_size / 2`).
    ///
    /// Typically matches the outer shape language — square outer → square dot.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub dot_corner_radius: Option<f32>,
    /// Glossy face for the outer circle when unselected (and when selected if
    /// [`checked_gloss`](Self::checked_gloss) is `None`). The radio has no
    /// background color field to replace — it is transparent by default — so a
    /// gloss here fills a circle that was previously outline-only.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub circle_gloss: Option<Gloss>,
    /// Glossy face for the outer circle when selected (e.g. Aqua's blue gel
    /// orb with a dark center dot). When `None`, the selected circle keeps
    /// [`circle_gloss`](Self::circle_gloss).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub checked_gloss: Option<Gloss>,
}

impl Default for RadioTheme {
    fn default() -> Self {
        Self {
            circle_size: 20.0,
            dot_size: 10.0,
            border_width: 2.0,
            label_gap: 8.0,
            group_gap: 8.0,
            text: TextTier::Control,
            unchecked_border: None, // Falls back to theme.colors.border
            checked_border: None,   // Falls back to theme.colors.primary
            checked_background: None,
            dot_color: None, // Falls back to theme.colors.primary
            hover_color: None,
            corner_radius: None, // Fully round by default
            dot_corner_radius: None,
            circle_gloss: None,
            checked_gloss: None,
        }
    }
}

/// Visual style of the indeterminate spinner.
///
/// Different platforms use fundamentally different spinner shapes:
/// - macOS/iOS: discrete fading dots arranged in a circle
/// - Material/Windows/web: a partial arc that rotates continuously
///
/// This enum lets themes select the appropriate idiom.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum SpinnerStyle {
    /// Discrete dots arranged in a circle with a fading trail (macOS/iOS).
    Dots {
        /// Number of dots. Default: 8.
        count: usize,
    },
    /// Continuous arc that rotates (Material/Windows/web).
    ///
    /// Uses Lumina's `Shape::arc` SDF for crisp, anti-aliased rendering.
    Arc {
        /// Arc sweep as a fraction of the full circle (0.0–1.0). Default: 0.75.
        sweep: f32,
        /// When true, the arc uses a conic gradient that fades from transparent
        /// at the trailing edge to full color at the leading edge.
        gradient: bool,
    },
}

impl Default for SpinnerStyle {
    fn default() -> Self {
        Self::Arc {
            sweep: 0.75,
            gradient: true,
        }
    }
}

/// Progress bar and spinner widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ProgressTheme {
    /// Height of the progress bar track.
    pub bar_height: f32,
    /// Corner radius of the progress bar.
    pub bar_radius: f32,
    /// Track (unfilled) background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub track_color: Option<Color>,
    /// Fill (progress) color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub fill_color: Option<Color>,
    /// Glossy face for the track, replacing [`track_color`](Self::track_color).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub track_gloss: Option<Gloss>,
    /// Glossy face for the filled portion, replacing
    /// [`fill_color`](Self::fill_color).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub fill_gloss: Option<Gloss>,
    /// Optional translucent pattern composited over the filled portion (e.g.
    /// Aqua's repeating horizontal gel water-wave bands). Clipped by the fill's
    /// rounded bounds.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub fill_overlay: Option<lumina::GradientDefinition>,
    /// Border drawn around the track. `0.0` width = no border.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color::width_color"))]
    pub track_border: (f32, Color),
    /// Spinner diameter.
    pub spinner_size: f32,
    /// Spinner stroke width (dot diameter for [`SpinnerStyle::Dots`],
    /// ring thickness for [`SpinnerStyle::Arc`]).
    pub spinner_stroke_width: f32,
    /// Spinner color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub spinner_color: Option<Color>,
    /// Spinner visual style.
    pub spinner_style: SpinnerStyle,
}

impl Default for ProgressTheme {
    fn default() -> Self {
        Self {
            bar_height: 6.0,
            bar_radius: 3.0,
            track_color: None, // Falls back to theme.colors.border
            fill_color: None,  // Falls back to theme.colors.primary
            track_gloss: None,
            fill_gloss: None,
            fill_overlay: None,
            track_border: (0.0, Color::TRANSPARENT),
            spinner_size: 24.0,
            spinner_stroke_width: 3.0,
            spinner_color: None, // Falls back to theme.colors.primary
            spinner_style: SpinnerStyle::default(),
        }
    }
}

/// Slider widget theme configuration.
///
/// The thumb uses [`InteractionStates<ThumbVisuals>`] to support per-state
/// visual changes. For example, a glass theme can make the thumb grow
/// and switch to a glass material when the user presses it.
///
/// # Simple Usage
///
/// ```ignore
/// // Flat theme: same thumb in all states
/// SliderTheme::build(|s| {
///     s.thumb = InteractionStates::uniform(ThumbVisuals::solid(16.0, Color::WHITE));
/// })
/// ```
///
/// # Glass-on-Press
///
/// ```ignore
/// // Thumb grows and becomes glass on press
/// SliderTheme::build(|s| {
///     s.thumb = InteractionStates::uniform(ThumbVisuals::solid(20.0, Color::WHITE)).with(|t| {
///         t.pressed = Some(ThumbVisuals::glass(26.0, 10.0, Color::srgba(1.0, 1.0, 1.0, 0.3)));
///     });
/// })
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct SliderTheme {
    /// Track height.
    pub track_height: f32,
    /// Track corner radius.
    pub track_radius: f32,
    /// Track background color (unfilled portion).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub track_background: Option<Color>,
    /// Track fill color (filled portion).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub track_fill: Option<Color>,
    /// Thumb visuals for each interaction state.
    pub thumb: InteractionStates<ThumbVisuals>,
    /// Glossy face for the unfilled track, replacing
    /// [`track_background`](Self::track_background).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub track_gloss: Option<Gloss>,
    /// Glossy face for the filled portion of the track, replacing
    /// [`track_fill`](Self::track_fill).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub fill_gloss: Option<Gloss>,
    /// Glossy face for the resting thumb, replacing the idle thumb's flat fill
    /// and single shadow.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub thumb_gloss: Option<Gloss>,
    /// Glossy face for the pressed thumb when [`thumb_gloss`](Self::thumb_gloss)
    /// is set.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub thumb_pressed_gloss: Option<Gloss>,
}

impl Default for SliderTheme {
    fn default() -> Self {
        Self {
            track_height: 4.0,
            track_radius: 2.0,
            track_background: None,
            track_fill: None, // Uses theme.colors.primary
            thumb: InteractionStates::uniform(ThumbVisuals::solid(16.0, Color::WHITE)),
            track_gloss: None,
            fill_gloss: None,
            thumb_gloss: None,
            thumb_pressed_gloss: None,
        }
    }
}

/// Label widget theme configuration.
///
/// Sizes come from the theme's [`TypeScale`] ramp; this struct carries only
/// the colors a theme may pin instead of deriving from [`ThemeColors`].
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct LabelTheme {
    /// Primary text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub color: Option<Color>,
    /// Secondary/muted text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub secondary_color: Option<Color>,
}

/// Panel/Card widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct PanelTheme {
    /// Default padding.
    pub padding: f32,
    /// Default gap between children (0 = no gap).
    pub gap: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Border width.
    pub border_width: f32,
    /// Background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Border color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Shadow softness (0 = no shadow).
    pub shadow: f32,
    /// Shadow color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub shadow_color: Option<Color>,
    /// Glass blur amount (0 = no blur).
    pub glass_blur: f32,
    /// Optional surface material for the panel.
    ///
    /// When `Some`, the panel widget draws this material (e.g.
    /// [`Material::glass`]) in place of the style-level
    /// background and backdrop blur, and layers the theme's `border_width`,
    /// `border_color`, `shadow` and `shadow_color` onto it. A theme whose
    /// material carries its own rim or shadow declares those as zero.
    ///
    /// Leave as `None` for the default flat-blur / shadow synthesis path.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub material: Option<Material>,
    /// Optional lighter, more transparent surface material for
    /// [`PanelVariant::Clear`](crate::widgets::PanelVariant::Clear) panels
    /// (floating palettes, media overlays, translucent chrome). Falls back to
    /// [`material`](Self::material) when `None`.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub clear_material: Option<Material>,
    /// Optional dense transient surface material for
    /// [`PanelVariant::Elevated`](crate::widgets::PanelVariant::Elevated)
    /// panels (command palettes, floating sheets, detached popovers). Falls
    /// back to [`material`](Self::material) when `None`.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub elevated_material: Option<Material>,
    /// Optional flat background for nested/content-layer panels
    /// ([`PanelVariant::Content`](crate::widgets::PanelVariant::Content) or
    /// `ShadowLevel::None`/`ShadowLevel::Xs`) so they stay flat instead of
    /// stacking glass on glass. Falls back to `background` /
    /// `ThemeColors::surface`.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub content_background: Option<Color>,
    /// Optional border width for flat content-layer panels when
    /// `border_width` is `0.0` (because the glass material draws its own edge).
    /// Falls back to `border_width`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub content_border_width: Option<f32>,
}

impl Default for PanelTheme {
    fn default() -> Self {
        Self {
            padding: 16.0,
            gap: 8.0,
            corner_radius: 12.0,
            border_width: 1.0,
            background: None, // Uses theme.colors.surface
            border_color: None,
            shadow: 8.0,
            shadow_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.1)),
            glass_blur: 0.0,
            material: None,
            clear_material: None,
            elevated_material: None,
            content_background: None,
            content_border_width: None,
        }
    }
}

/// List widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ListTheme {
    /// Item height.
    pub item_height: f32,
    /// Item padding.
    pub item_padding: f32,
    /// Gap between items.
    pub gap: f32,
    /// Item corner radius.
    pub item_radius: f32,
    /// Horizontal inset for hover/selection highlight.
    ///
    /// When non-zero, the highlight pill is inset from the row edges
    /// by this many logical pixels on each side (inset pill lists use ~4px).
    /// Set to `0.0` for full-bleed highlights.
    pub highlight_inset: f32,
    /// Item background on hover.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_background: Option<Color>,
    /// Selected item background.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selected_background: Option<Color>,
    /// Glossy face for the selected item, replacing
    /// [`selected_background`](Self::selected_background).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub selected_gloss: Option<Gloss>,
    /// Selected item text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selected_text: Option<Color>,
    /// Whether lists stripe alternate rows when the list doesn't say.
    pub striped: bool,
    /// Stripe colour, overriding [`ThemeColors::row_stripe`].
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub stripe_color: Option<Color>,
}

impl ListTheme {
    /// Resolves the selected row's `(background, text)` pair across all
    /// collection widgets (`ListView`, `TreeView`, `Table`).
    ///
    /// When `selected_background` is `None`, falls back to `colors.primary`.
    /// When `selected_text` is `None`, picks high-contrast ink via
    /// [`color_math::best_ink`] over the effective fill (compositing translucent
    /// selection tints over `colors.surface`).
    pub(crate) fn resolved_selection(&self, colors: &ThemeColors) -> (Color, Color) {
        let bg = self.selected_background.unwrap_or(colors.primary);
        let effective = if bg.alpha() < 1.0 {
            color_math::composite_over(bg, colors.surface)
        } else {
            bg
        };
        let text = self
            .selected_text
            .unwrap_or_else(|| color_math::best_ink(effective));
        (bg, text)
    }

    /// Resolves `(background, primary_ink, secondary_ink)` for a selected row,
    /// deriving `secondary_ink` from `primary_ink` at muted opacity (`0.80`)
    /// raised toward `1.0` as needed to keep WCAG AA (4.5:1) contrast over the
    /// effective selection background.
    pub(crate) fn resolved_selection_with_secondary(
        &self,
        colors: &ThemeColors,
    ) -> (Color, SelectionInks) {
        const TARGET_CONTRAST: f32 = 4.5;
        const BASE_ALPHA: f32 = 0.80;

        let (bg, primary) = self.resolved_selection(colors);
        let effective_bg = if bg.alpha() < 1.0 {
            color_math::composite_over(bg, colors.surface)
        } else {
            bg
        };

        let contrast_at = |alpha: f32| -> f32 {
            let fg = color_math::composite_over(primary.with_alpha(alpha), effective_bg);
            color_math::contrast_ratio(fg, effective_bg)
        };

        let secondary = if contrast_at(BASE_ALPHA) >= TARGET_CONTRAST {
            primary.with_alpha(BASE_ALPHA)
        } else if contrast_at(1.0) <= TARGET_CONTRAST {
            primary
        } else {
            let mut lo = BASE_ALPHA;
            let mut hi = 1.0_f32;
            for _ in 0..12 {
                let mid = 0.5 * (lo + hi);
                if contrast_at(mid) >= TARGET_CONTRAST {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            primary.with_alpha(hi)
        };

        (bg, SelectionInks { primary, secondary })
    }
}

impl Default for ListTheme {
    fn default() -> Self {
        Self {
            item_height: 44.0,
            item_padding: 16.0,
            gap: 0.0,
            item_radius: 0.0,
            highlight_inset: 0.0,
            hover_background: None,
            selected_background: None,
            selected_gloss: None,
            selected_text: None,
            striped: false,
            stripe_color: None,
        }
    }
}

/// Menu widget theme configuration.
///
/// Controls the visual appearance of standalone menus, dropdown menus,
/// and context menus. The menu is a vertical list of items with optional
/// shortcuts, checkmarks, separators, and section headers.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct MenuTheme {
    // Container
    /// Corner radius of the menu container.
    pub corner_radius: f32,
    /// Border width of the menu container.
    pub border_width: f32,
    /// Vertical padding inside the menu container.
    pub padding: f32,
    /// Minimum width of the menu.
    pub min_width: f32,
    /// Shadow softness for the menu.
    pub shadow: f32,
    /// Shadow color for the menu.
    #[cfg_attr(feature = "serde", serde(with = "config::theme_color"))]
    pub shadow_color: Color,
    /// Menu background color (falls back to `ThemeColors::surface`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Optional multi-stop gradient rendered as the menu container's inline
    /// gradient — e.g. Aqua's pinstripes via a px-period repeating gradient.
    ///
    /// Composes with the theme border and shadow (unlike [`Self::material`],
    /// which takes over the whole surface treatment). Painted over
    /// [`Self::background`], so an opaque gradient replaces it visually.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub background_gradient: Option<lumina::GradientDefinition>,
    /// Menu border color (falls back to `ThemeColors::border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Backdrop blur radius for the menu container (`0.0` = no blur).
    ///
    /// When non-zero, the menu container samples the layer behind it through a
    /// Gaussian blur, producing a frosted-glass effect. The menu background
    /// should be semi-transparent (alpha < 1.0) so the blur shows through.
    /// Typical values: 16–32. Used by glass / vibrancy themes.
    pub glass_blur: f32,
    /// Optional surface material for the menu.
    ///
    /// When `Some`, the menu widget draws this material (e.g.
    /// [`Material::glass`]) in place of the style-level background
    /// and backdrop blur, and layers the theme's `border_width`,
    /// `border_color`, `shadow` and `shadow_color` onto it. A theme whose
    /// material carries its own rim or shadow declares those as zero.
    ///
    /// Leave as `None` for the default flat-blur synthesis path.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub material: Option<Material>,

    // Items
    /// Height of each menu item.
    pub item_height: f32,
    /// Horizontal padding inside each menu item.
    pub item_padding: f32,
    /// Corner radius of the item highlight.
    pub item_radius: f32,
    /// Horizontal inset for hover/selection highlight.
    ///
    /// When non-zero, the highlight pill is inset from the menu edges
    /// by this many logical pixels on each side (inset pill menus use ~4px).
    /// Set to `0.0` for full-bleed highlights.
    pub highlight_inset: f32,
    /// Item background on hover (falls back to `ThemeColors::hover_overlay`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_background: Option<Color>,
    /// Item text color when hovered or keyboard-highlighted.
    ///
    /// When `None`: adopts [`Self::selected_text`] when [`Self::hover_background`]
    /// matches [`Self::selected_background`] or `ThemeColors::primary`; otherwise
    /// keeps `ThemeColors::text` (falling back to a contrasting ink if the hover
    /// fill flips lightness relative to the menu background).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_text: Option<Color>,
    /// Selected/active item background (falls back to `ThemeColors::primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selected_background: Option<Color>,
    /// Selected/active item text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selected_text: Option<Color>,

    // Shortcut text
    /// Color for right-aligned shortcut text (falls back to `ThemeColors::text_secondary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub shortcut_color: Option<Color>,
    /// Shortcut text color when hovered or keyboard-highlighted.
    ///
    /// When `None`: follows [`Self::selected_shortcut_color`] if hover shares the
    /// selected fill, [`Self::shortcut_color`] if hover keeps the menu's normal
    /// text color, or `hover_text` at 70% alpha otherwise.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_shortcut_color: Option<Color>,
    /// Shortcut text color when the item is selected.
    /// Falls back to `selected_text` at 70% alpha.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selected_shortcut_color: Option<Color>,

    // Chevron
    /// Color for submenu chevron indicator in normal state (falls back to `shortcut_color`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub chevron_color: Option<Color>,
    /// Chevron color when hovered, keyboard-highlighted, or its submenu is open.
    ///
    /// When `None`: follows [`Self::selected_chevron_color`] if hover shares the
    /// selected fill, [`Self::chevron_color`] if hover keeps the menu's normal
    /// text color, or `hover_text` otherwise.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_chevron_color: Option<Color>,
    /// Chevron color when the item is selected (falls back to `selected_text`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selected_chevron_color: Option<Color>,

    // Separator
    /// Height of separator lines.
    pub separator_height: f32,
    /// Separator color (falls back to `ThemeColors::border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub separator_color: Option<Color>,
    /// Horizontal margin for separator lines.
    pub separator_inset: f32,
    /// Vertical padding above and below separator lines.
    pub separator_padding: f32,

    // Items
    /// Ramp tier for item labels and shortcuts.
    pub item_text: TextTier,

    // Section header
    /// Ramp tier for section header text.
    pub section_text: TextTier,
    /// Section header text color (falls back to `ThemeColors::text_secondary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub section_color: Option<Color>,
    /// Extra top padding above section headers.
    pub section_padding_top: f32,

    // Checkmark
    /// Glyph used for checked items.
    pub checkmark_glyph: char,
}

impl Default for MenuTheme {
    fn default() -> Self {
        Self {
            corner_radius: 8.0,
            border_width: 0.5,
            padding: 4.0,
            min_width: 180.0,
            shadow: 12.0,
            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.2),
            background: None,
            background_gradient: None,
            border_color: None,
            glass_blur: 0.0,
            material: None,

            item_height: 28.0,
            item_padding: 12.0,
            item_radius: 4.0,
            highlight_inset: 4.0,
            hover_background: None,
            hover_text: None,
            selected_background: None,
            selected_text: None,

            shortcut_color: None,
            hover_shortcut_color: None,
            selected_shortcut_color: None,

            chevron_color: None,
            hover_chevron_color: None,
            selected_chevron_color: None,

            separator_height: 1.0,
            separator_color: None,
            separator_inset: 12.0,
            separator_padding: 4.0,

            item_text: TextTier::Control,
            section_text: TextTier::Footnote,
            section_color: None,
            section_padding_top: 8.0,

            checkmark_glyph: '\u{2713}', // ✓
        }
    }
}

/// Context menu positioning and behavior theme configuration.
///
/// Controls where a context menu appears relative to the right-click position
/// and how it interacts with viewport edges. Visual styling (colors, fonts,
/// item dimensions) is inherited from [`MenuTheme`].
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ContextMenuTheme {
    /// Preferred placement relative to the click position.
    ///
    /// `BottomStart` (default) opens the menu with the cursor at the top-left
    /// corner, matching standard desktop behavior. Use `BottomEnd` for RTL layouts.
    pub placement: crate::Alignment,

    /// Offset from the click position in pixels (default: 0.0).
    pub offset: f32,

    /// Whether to flip placement when clipped by the viewport (default: true).
    pub flip: bool,
}

impl Default for ContextMenuTheme {
    fn default() -> Self {
        Self {
            placement: crate::Alignment::BottomStart,
            offset: 0.0,
            flip: false,
        }
    }
}

/// Menu bar theme configuration.
///
/// Controls the horizontal (or vertical) bar of menu titles. Each title
/// opens a dropdown menu when clicked, with "armed" hover-to-switch behavior.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct MenuBarTheme {
    /// Height of the menu bar.
    pub height: f32,
    /// Background color (falls back to `ThemeColors::surface`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Width of the border on the edge facing the content: a horizontal
    /// bar's bottom, a vertical bar's trailing edge.
    pub border_width: f32,
    /// Color of that border (falls back to `ThemeColors::border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Horizontal padding per title.
    pub title_padding_horizontal: f32,
    /// Ramp tier for title labels.
    pub title_text: TextTier,
    /// Title text color (falls back to `ThemeColors::text`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub title_color: Option<Color>,
    /// Background color when the title's menu is open.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_background: Option<Color>,
    /// Text color when the title's menu is open.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_text: Option<Color>,
    /// Background color on hover (falls back to `ThemeColors::hover_overlay`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_background: Option<Color>,
    /// Gap between title items.
    pub gap: f32,
    /// Size of an icon title in a horizontal bar, whose cell is a square of
    /// the bar's `height`.
    pub icon_size: f32,
    /// Width of a vertical bar, and the side of each of its square title
    /// cells.
    pub sidebar_width: f32,
    /// Size of an icon title in a vertical bar.
    pub sidebar_icon_size: f32,
}

impl Default for MenuBarTheme {
    fn default() -> Self {
        Self {
            height: 24.0,
            background: None,
            border_width: 0.5,
            border_color: None,
            title_padding_horizontal: 12.0,
            title_text: TextTier::Callout,
            title_color: None,
            active_background: None,
            active_text: None,
            hover_background: None,
            gap: 0.0,
            // 4 px clear of a 24 px bar's edges.
            icon_size: 16.0,
            // VS Code's activity bar: 48 px cells holding 24 px icons.
            sidebar_width: 48.0,
            sidebar_icon_size: 24.0,
        }
    }
}

/// Select (dropdown) widget theme configuration.
///
/// The trigger button takes its field chrome (height, border, padding) from
/// [`TextInputTheme`] and the menu items theirs from [`ListTheme`]; this
/// holds what is the select's own.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct SelectTheme {
    /// Minimum width of the trigger in its field form, so a short value
    /// still reads as a field beside the inputs around it. A trigger built
    /// for a toolbar ignores this and sizes to its value.
    pub trigger_min_width: f32,
    /// Glossy face for the field-dressed trigger, replacing the field's flat
    /// background. Ignored in toolbar and status-bar dresses.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub trigger_gloss: Option<Gloss>,
    /// Optional glossy endcap rendered flush on the trailing edge around the
    /// chevron in field dress (e.g. Aqua's blue gel pop-up cap).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub chevron_cap_gloss: Option<Gloss>,
    /// Chevron glyph color inside [`chevron_cap_gloss`](Self::chevron_cap_gloss).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub chevron_cap_color: Option<Color>,
}

impl Default for SelectTheme {
    fn default() -> Self {
        Self {
            trigger_min_width: 180.0,
            trigger_gloss: None,
            chevron_cap_gloss: None,
            chevron_cap_color: None,
        }
    }
}

/// Tabs widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct TabsTheme {
    /// Tab bar height.
    pub height: f32,
    /// Horizontal padding per tab.
    pub padding_horizontal: f32,
    /// Gap between tabs.
    pub gap: f32,
    /// Active indicator height (bottom bar).
    pub indicator_height: f32,
    /// Active indicator color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub indicator_color: Option<Color>,
    /// Active tab text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_text: Option<Color>,
    /// Inactive tab text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub inactive_text: Option<Color>,
    /// Tab hover background.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_background: Option<Color>,
    /// Top edge border for the tab bar container.
    ///
    /// `Some((width, color))` draws a rule along that edge; `None` draws nothing.
    /// The default leaves all four edges unset, producing the clean
    /// VSCode-style look where the active indicator strip carries the structure
    /// on its own. Themes that want a divider beneath the bar should set
    /// [`border_bottom`](Self::border_bottom); themes that want a full
    /// enclosing box can set all four edges.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub border_top: Option<(f32, Color)>,
    /// Right edge border for the tab bar container. See [`border_top`](Self::border_top).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub border_right: Option<(f32, Color)>,
    /// Bottom edge border for the tab bar container. See [`border_top`](Self::border_top).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub border_bottom: Option<(f32, Color)>,
    /// Left edge border for the tab bar container. See [`border_top`](Self::border_top).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub border_left: Option<(f32, Color)>,
    /// Corner radius for the indicator.
    pub indicator_radius: f32,
    /// Glossy face for the active tab, drawn behind its label.
    ///
    /// Tabs are bodyless by default — the indicator strip carries the active
    /// state on its own. A theme that gives the active tab a raised body sets
    /// this together with [`tab_corner_radii`](Self::tab_corner_radii) and
    /// [`active_border`](Self::active_border), and usually zeroes
    /// [`indicator_height`](Self::indicator_height).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub active_gloss: Option<Gloss>,
    /// Glossy face for inactive tabs (e.g. Aqua's silver gel tabs sitting
    /// beside the active blue gel tab). Uses [`tab_corner_radii`](Self::tab_corner_radii).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub inactive_gloss: Option<Gloss>,
    /// Open-bottom border `(width, color)` drawn around the top, left and
    /// right edges of a raised active tab so the tab body opens seamlessly
    /// through the tab bar's bottom border into its pane.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub active_border: Option<(f32, Color)>,
    /// Per-corner radii `[top-left, top-right, bottom-right, bottom-left]` for
    /// a tab body. Only consulted when [`active_gloss`](Self::active_gloss) or
    /// [`inactive_gloss`](Self::inactive_gloss) is set; a folder-tab look
    /// rounds the top two and leaves the bottom square.
    pub tab_corner_radii: [f32; 4],
    /// Ramp tier for tab labels.
    pub text: TextTier,
}

impl Default for TabsTheme {
    fn default() -> Self {
        Self {
            height: 40.0,
            padding_horizontal: 16.0,
            gap: 0.0,
            indicator_height: 2.0,
            indicator_color: None, // Uses theme.colors.primary
            active_text: None,     // Uses theme.colors.primary
            inactive_text: None,   // Uses theme.colors.text_secondary
            hover_background: None,
            border_top: None,
            border_right: None,
            border_bottom: None,
            border_left: None,
            indicator_radius: 1.0,
            active_gloss: None,
            inactive_gloss: None,
            active_border: None,
            tab_corner_radii: [0.0; 4],
            text: TextTier::Control,
        }
    }
}

/// Toast notification theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ToastTheme {
    /// Toast height (minimum).
    pub min_height: f32,
    /// Horizontal padding.
    pub padding_horizontal: f32,
    /// Vertical padding.
    pub padding_vertical: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Background color (used when no variant-specific background is set).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Text color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub text_color: Option<Color>,
    /// Shadow softness.
    pub shadow: f32,
    /// Shadow color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub shadow_color: Option<Color>,
    /// Ramp tier for the message.
    pub text: TextTier,
    /// Max width (0 = auto).
    pub max_width: f32,
    /// Where to place the dismiss button.
    pub dismiss_placement: ControlPlacement,
    /// Distance from the corner/edge for non-inline dismiss placement.
    pub dismiss_inset: f32,
    /// Background for info variant (None = use `background`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub info_background: Option<Color>,
    /// Background for success variant (None = use `background`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub success_background: Option<Color>,
    /// Background for warning variant (None = use `background`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub warning_background: Option<Color>,
    /// Background for error variant (None = use `background`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub error_background: Option<Color>,
    /// Border width around the toast card (`0.0` for material-only rims).
    pub border_width: f32,
    /// Optional surface material for the toast card. When `Some`, replaces the
    /// flat background fill and layers `border_width` and `shadow` onto it.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub material: Option<Material>,
}

impl Default for ToastTheme {
    fn default() -> Self {
        Self {
            min_height: 44.0,
            padding_horizontal: 16.0,
            padding_vertical: 12.0,
            corner_radius: 12.0,
            background: None, // Uses theme.colors.surface_elevated
            text_color: None, // Uses theme.colors.text
            shadow: 12.0,
            shadow_color: None,
            text: TextTier::Body,
            max_width: 360.0,
            dismiss_placement: ControlPlacement::Inline,
            dismiss_inset: 8.0,
            info_background: None,
            success_background: None,
            warning_background: None,
            error_background: None,
            border_width: 1.0,
            material: None,
        }
    }
}

/// ScrollView widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ScrollViewTheme {
    /// Scrollbar width.
    pub scrollbar_width: f32,
    /// Minimum scrollbar thumb height.
    pub min_thumb_height: f32,
    /// Scrollbar corner radius.
    pub scrollbar_radius: f32,
    /// Track color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub track_color: Option<Color>,
    /// Thumb color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub thumb_color: Option<Color>,
    /// Thumb color on hover.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub thumb_hover_color: Option<Color>,
    /// Glossy face for the track, replacing [`track_color`](Self::track_color).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub track_gloss: Option<Gloss>,
    /// Glossy face for the thumb, replacing [`thumb_color`](Self::thumb_color).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub thumb_gloss: Option<Gloss>,
    /// Glossy face for the thumb on hover, replacing
    /// [`thumb_hover_color`](Self::thumb_hover_color). Falls back to
    /// [`thumb_gloss`](Self::thumb_gloss) when unset.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub thumb_hover_gloss: Option<Gloss>,
    /// Auto-hide scrollbar when not scrolling.
    pub auto_hide: bool,
    /// Fade-out duration for auto-hide (seconds).
    pub fade_duration: f32,
}

impl Default for ScrollViewTheme {
    fn default() -> Self {
        Self {
            scrollbar_width: 8.0,
            min_thumb_height: 32.0,
            scrollbar_radius: 4.0,
            track_color: None,
            thumb_color: None,
            thumb_hover_color: None,
            track_gloss: None,
            thumb_gloss: None,
            thumb_hover_gloss: None,
            auto_hide: true,
            fade_duration: 0.3,
        }
    }
}

/// Anchor position for placing a control within its parent container.
///
/// Used by widget themes to let users customize where controls like dismiss
/// buttons or window action buttons are positioned. Widgets translate these
/// to concrete `Style` properties (absolute positioning, insets, etc.).
///
/// Uses Start/End instead of Left/Right so widgets can respect RTL layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ControlPlacement {
    /// Flows inline with content (e.g., at the end of a row).
    #[default]
    Inline,
    /// Absolutely positioned at the top-start corner (top-left in LTR).
    TopStart,
    /// Absolutely positioned at the center of the top edge.
    TopCenter,
    /// Absolutely positioned at the top-end corner (top-right in LTR).
    TopEnd,
    /// Absolutely positioned at the bottom-start corner (bottom-left in LTR).
    BottomStart,
    /// Absolutely positioned at the center of the bottom edge.
    BottomCenter,
    /// Absolutely positioned at the bottom-end corner (bottom-right in LTR).
    BottomEnd,
}

/// Split view / resizable pane theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct SplitViewTheme {
    /// Width of the divider bar in logical pixels.
    pub divider_width: f32,
    /// Divider background color.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub divider_color: Option<Color>,
    /// Divider color when hovered.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub divider_hover_color: Option<Color>,
    /// Divider color when being dragged.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub divider_drag_color: Option<Color>,
    /// Whether to show a grab handle (dots/lines) on the divider.
    pub show_handle: bool,
    /// Color of the handle indicator dots/line.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub handle_color: Option<Color>,
    /// Handle length (height for horizontal divider, width for vertical).
    pub handle_length: f32,
    /// Pointer reaction zone width along the split axis in logical pixels.
    ///
    /// Decoupled from [`divider_width`](Self::divider_width) so thin dividers
    /// stay comfortable to grab via hit slop. Values smaller than the visual
    /// width clamp up to the visual width. Defaults to `8.0`.
    pub divider_hit_width: f32,
    /// Cross-axis inset applied to both ends of the divider bar in logical
    /// pixels (`0.0` = full span).
    ///
    /// When greater than `0.0`, the divider bar stops cleanly short of rounded
    /// pane corners and uses pill-rounded end caps. Defaults to `0.0`.
    pub divider_inset: f32,
}

impl Default for SplitViewTheme {
    fn default() -> Self {
        Self {
            divider_width: 4.0,
            divider_color: None,       // Falls back to theme.colors.divider
            divider_hover_color: None, // Falls back to theme.colors.primary.with_alpha(0.3)
            divider_drag_color: None,  // Falls back to theme.colors.primary
            show_handle: true,
            handle_color: None, // Falls back to theme.colors.text_secondary
            handle_length: 24.0,
            divider_hit_width: 8.0,
            divider_inset: 0.0,
        }
    }
}

/// Table / data grid theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct TableTheme {
    /// Background color for the header row.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub header_background: Option<Color>,
    /// Text color for header labels.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub header_text_color: Option<Color>,
    /// Ramp tier for header labels.
    pub header_text: TextTier,
    /// Ramp tier for cell text.
    pub cell_text: TextTier,
    /// Height of the header row.
    pub header_height: f32,
    /// Height of each data row.
    pub row_height: f32,
    /// Horizontal padding inside cells.
    pub cell_padding_h: f32,
    /// Vertical padding inside cells.
    pub cell_padding_v: f32,
    /// Border color between cells/rows.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Border width for grid lines.
    pub border_width: f32,
    /// Whether to stripe alternate rows.
    pub striped: bool,
    /// Stripe colour for alternate rows, overriding
    /// [`ThemeColors::row_stripe`].
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub stripe_color: Option<Color>,
    /// Width of the invisible resize handle between header columns.
    pub resize_handle_width: f32,
    /// Color of the resize handle on hover.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub resize_handle_color: Option<Color>,
    /// Color of sort direction indicator arrows.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub sort_indicator_color: Option<Color>,
}

impl Default for TableTheme {
    fn default() -> Self {
        Self {
            header_background: None,
            header_text_color: None,
            header_text: TextTier::Callout,
            cell_text: TextTier::Body,
            header_height: 36.0,
            row_height: 40.0,
            cell_padding_h: 12.0,
            cell_padding_v: 8.0,
            border_color: None,
            border_width: 1.0,
            striped: false,
            stripe_color: None,
            resize_handle_width: 6.0,
            resize_handle_color: None,
            sort_indicator_color: None,
        }
    }
}

/// Drag-and-drop theme configuration.
///
/// Controls the visual feedback for drag sources, drop targets, and drag previews.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct DragTheme {
    /// Opacity of the drag preview overlay (0.0–1.0).
    pub preview_opacity: f32,
    /// Border color applied to valid drop targets when a drag hovers over them.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub drop_highlight_color: Option<Color>,
    /// Border width for the drop target highlight.
    pub drop_highlight_border_width: f32,
    /// Background alpha multiplier for drop target highlight.
    pub drop_highlight_background_alpha: f32,
    /// Glow softness for the drop target highlight shadow.
    pub drop_highlight_glow: f32,
    /// Color used to indicate an invalid drop target or cancelled drag.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub invalid_indicator_color: Option<Color>,
    /// Scale applied to the drag source while being dragged (e.g., 0.95 for shrink).
    pub source_drag_scale: f32,
    /// Opacity applied to the drag source while being dragged.
    pub source_drag_opacity: f32,
}

impl Default for DragTheme {
    fn default() -> Self {
        Self {
            preview_opacity: 0.75,
            drop_highlight_color: None, // Falls back to theme.colors.primary
            drop_highlight_border_width: 2.0,
            drop_highlight_background_alpha: 0.12,
            drop_highlight_glow: 8.0,
            invalid_indicator_color: None, // Falls back to theme.colors.error
            source_drag_scale: 0.97,
            source_drag_opacity: 0.6,
        }
    }
}

/// Dialog widget theme configuration.
///
/// Controls the layout and sizing of dialog content panels (title, body, action buttons).
/// Button ordering comes from the theme's [`ButtonOrder`] via `button_order()`.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct DialogTheme {
    /// Dialog panel width.
    pub width: f32,
    /// Internal padding.
    pub padding: f32,
    /// Ramp tier for the title.
    pub title_text: TextTier,
    /// Ramp tier for the body.
    pub body_text: TextTier,
    /// Corner radius.
    pub corner_radius: f32,
    /// Gap between action buttons.
    pub button_gap: f32,
    /// Gap between title, body, and actions sections.
    pub section_gap: f32,
    /// Shadow softness.
    pub shadow: f32,
    /// Background color override (None = surface_elevated).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Title text color override (None = text).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub title_color: Option<Color>,
    /// Body text color override (None = text_secondary).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub body_color: Option<Color>,
    /// Border color override (None = border).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Border width.
    pub border_width: f32,
    /// Optional surface material for the dialog panel. When `Some`, replaces
    /// the flat background fill and layers `border_width` and `shadow` onto it.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub material: Option<Material>,
}

impl Default for DialogTheme {
    fn default() -> Self {
        Self {
            width: 420.0,
            padding: 24.0,
            title_text: TextTier::Subtitle,
            body_text: TextTier::Body,
            corner_radius: 12.0,
            button_gap: 8.0,
            section_gap: 16.0,
            shadow: 16.0,
            background: None,
            title_color: None,
            body_color: None,
            border_color: None,
            border_width: 1.0,
            material: None,
        }
    }
}

/// Markdown document rendering configuration.
///
/// Controls typography tier mapping, block rhythm, inline code spans, fenced
/// code blocks, blockquotes, list indentation, horizontal rules, and GFM
/// tables. Color and spacing fields default to `None` and fall back to the
/// active theme's [`ThemeColors`], [`SpacingScale`], and [`RadiusScale`] so
/// every built-in theme renders harmoniously without per-theme overrides.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct MarkdownTheme {
    /// Text tiers for headings H1 through H6 (`heading_tiers[0]` = H1,
    /// `heading_tiers[5]` = H6).
    pub heading_tiers: [TextTier; 6],
    /// Maximum heading level (1–6, or 0 for none) that renders a subtle bottom
    /// hairline rule. Defaults to `2` (H1 and H2).
    pub heading_divider_max_level: u8,
    /// Text tier for body paragraphs, list items, and table body cells.
    pub body_text: TextTier,
    /// Text tier for inline code spans and fenced code blocks.
    pub code_text: TextTier,
    /// Text tier for GFM table header cells.
    pub table_header_text: TextTier,
    /// Optional monospace font family override for inline code and fenced code
    /// blocks (`None` = [`system_monospace_font_family`]).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub code_font_family: Option<String>,
    /// Vertical gap between top-level blocks (`None` = `spacing.md`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub block_gap: Option<f32>,
    /// Extra top margin above headings when not the first block (`None` = `spacing.sm`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub heading_top_gap: Option<f32>,
    /// Vertical gap between sibling list items (`None` = `spacing.xs`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub list_item_gap: Option<f32>,
    /// Indentation per nesting level for lists (`None` = `spacing.xl`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub list_indent: Option<f32>,
    /// Inline-start accent border width for blockquotes.
    pub blockquote_border_width: f32,
    /// Blockquote inline-start bar color override (`None` = `colors.border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub blockquote_border_color: Option<Color>,
    /// Blockquote background fill override (`None` = subtle surface tint).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub blockquote_background: Option<Color>,
    /// Blockquote text color override (`None` = `colors.text_secondary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub blockquote_text_color: Option<Color>,
    /// Hyperlink text color override (`None` = `colors.primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub link_color: Option<Color>,
    /// Whether hyperlinks render with an underline by default.
    pub link_underline: bool,
    /// Inline code background fill override (`None` = subtle surface tint).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub inline_code_background: Option<Color>,
    /// Inline code text color override (`None` = `colors.text`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub inline_code_color: Option<Color>,
    /// Fenced code block background fill override (`None` = `colors.surface`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub code_block_background: Option<Color>,
    /// Fenced code block header bar background override (`None` = elevated/tinted surface).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub code_block_header_background: Option<Color>,
    /// Fenced code block border color override (`None` = `colors.border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub code_block_border_color: Option<Color>,
    /// Fenced code block border width.
    pub code_block_border_width: f32,
    /// Fenced code block corner radius override (`None` = `radii.md`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub code_block_radius: Option<f32>,
    /// Fenced code block internal padding override (`None` = `spacing.md`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub code_block_padding: Option<f32>,
    /// Horizontal rule thickness in logical pixels.
    pub rule_thickness: f32,
    /// Horizontal rule color override (`None` = `colors.divider`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub rule_color: Option<Color>,
    /// GFM table border color override (`None` = `colors.border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub table_border_color: Option<Color>,
    /// GFM table header row background override (`None` = `colors.surface`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub table_header_background: Option<Color>,
    /// Alternating GFM table body row stripe override (`None` = `colors.row_stripe`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub table_stripe_background: Option<Color>,
    /// GFM table corner radius override (`None` = `radii.md`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub table_radius: Option<f32>,
    /// GFM table horizontal cell padding override (`None` = `spacing.md`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub table_cell_padding_h: Option<f32>,
    /// GFM table vertical cell padding override (`None` = `spacing.sm`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub table_cell_padding_v: Option<f32>,
}

impl Default for MarkdownTheme {
    fn default() -> Self {
        Self {
            heading_tiers: [
                TextTier::Title,
                TextTier::Subtitle,
                TextTier::Heading,
                TextTier::Subheading,
                TextTier::Callout,
                TextTier::Caption,
            ],
            heading_divider_max_level: 2,
            body_text: TextTier::Body,
            code_text: TextTier::Callout,
            table_header_text: TextTier::Callout,
            code_font_family: None,
            block_gap: None,
            heading_top_gap: None,
            list_item_gap: None,
            list_indent: None,
            blockquote_border_width: 3.0,
            blockquote_border_color: None,
            blockquote_background: None,
            blockquote_text_color: None,
            link_color: None,
            link_underline: true,
            inline_code_background: None,
            inline_code_color: None,
            code_block_background: None,
            code_block_header_background: None,
            code_block_border_color: None,
            code_block_border_width: 1.0,
            code_block_radius: None,
            code_block_padding: None,
            rule_thickness: 1.0,
            rule_color: None,
            table_border_color: None,
            table_header_background: None,
            table_stripe_background: None,
            table_radius: None,
            table_cell_padding_h: None,
            table_cell_padding_v: None,
        }
    }
}

/// Visual layout for consecutive selected days in a
/// [`Calendar`](crate::widgets::Calendar) date range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum CalendarRangeStyle {
    /// Consecutive days in a range join into one seamless horizontal ribbon per
    /// week row with zero gap between cells, while preserving vertical week
    /// spacing and visual horizontal spacing between unselected day tiles.
    #[default]
    Connected,
    /// Every day cell in the range renders as an individual rounded tile
    /// separated by [`CalendarTheme::cell_gap`].
    Separated,
}

/// Calendar and date-picker widget theme configuration.
///
/// Unspecified colors and dimensions (`None`) resolve against the active
/// theme's semantic palette, spacing scale, and radii so calendars match every
/// built-in and custom theme automatically.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct CalendarTheme {
    /// Typography tier for the month/year navigation title.
    pub header_text: TextTier,
    /// Typography tier for the weekday column header abbreviations.
    pub weekday_text: TextTier,
    /// Typography tier for day, month, and year grid cells.
    pub day_text: TextTier,
    /// Base day cell width and height in logical pixels (scaled by density and control size).
    pub cell_size: f32,
    /// Gap between adjacent grid cells in logical pixels.
    pub cell_gap: f32,
    /// Day cell corner radius override (`None` = derived from `control_shape()` / `radii.sm`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub cell_radius: Option<f32>,
    /// Standalone calendar container padding override (`None` = `spacing.md`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub container_padding: Option<f32>,
    /// Standalone calendar container corner radius override (`None` = `radii.md`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub container_radius: Option<f32>,
    /// Standalone calendar surface background override (`None` = `colors.surface_elevated`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Standalone calendar border color override (`None` = `colors.divider`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Standalone calendar border width in logical pixels.
    pub border_width: f32,
    /// Selected day / range endpoint fill color override (`None` = `colors.primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selected_background: Option<Color>,
    /// Selected day / range endpoint text color override (`None` = `best_ink(selected_background)`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub selected_text: Option<Color>,
    /// Interior range highlight fill color override (`None` = `colors.selection`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub range_background: Option<Color>,
    /// Interior range highlight text color override (`None` = `colors.text`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub range_text: Option<Color>,
    /// Today indicator ring border color override (`None` = `colors.primary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub today_border_color: Option<Color>,
    /// Day cell hover background override (`None` = `colors.hover_overlay`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub hover_background: Option<Color>,
    /// Leading/trailing outside-month day text color override (`None` = `colors.text_tertiary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub outside_month_text: Option<Color>,
    /// Weekday column header text color override (`None` = `colors.text_secondary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub weekday_color: Option<Color>,
    /// Opacity applied to disabled (out-of-bounds or predicate-rejected) day cells.
    pub disabled_opacity: f32,
    /// Visual style for consecutive selected days in a date range
    /// (default: [`CalendarRangeStyle::Connected`]).
    #[cfg_attr(feature = "serde", serde(default))]
    pub range_style: CalendarRangeStyle,
}

impl Default for CalendarTheme {
    fn default() -> Self {
        Self {
            header_text: TextTier::Subheading,
            weekday_text: TextTier::Caption,
            day_text: TextTier::Callout,
            cell_size: 32.0,
            cell_gap: 2.0,
            cell_radius: None,
            container_padding: None,
            container_radius: None,
            background: None,
            border_color: None,
            border_width: 1.0,
            selected_background: None,
            selected_text: None,
            range_background: None,
            range_text: None,
            today_border_color: None,
            hover_background: None,
            outside_month_text: None,
            weekday_color: None,
            disabled_opacity: 0.38,
            range_style: CalendarRangeStyle::Connected,
        }
    }
}

/// Badge and chip widget theme configuration.
///
/// Badges are small inline labels for counts and status. Chips are interactive
/// tags for filters and selections. They share a theme struct because they have
/// similar sizing properties.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct BadgeTheme {
    /// Badge height.
    pub height: f32,
    /// Horizontal padding.
    pub padding_horizontal: f32,
    /// Corner radius. `None` = pill shape (`height / 2`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub corner_radius: Option<f32>,
    /// Ramp tier for badge text.
    pub text: TextTier,
    /// Border width.
    pub border_width: f32,

    /// Chip height (slightly larger than badge).
    pub chip_height: f32,
    /// Chip horizontal padding.
    pub chip_padding_horizontal: f32,
    /// Chip corner radius. `None` = pill shape.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub chip_corner_radius: Option<f32>,
    /// Ramp tier for chip text.
    pub chip_text: TextTier,
    /// Chip border width.
    pub chip_border_width: f32,
}

impl Default for BadgeTheme {
    fn default() -> Self {
        Self {
            height: 20.0,
            padding_horizontal: 8.0,
            corner_radius: None,
            text: TextTier::Footnote,
            border_width: 0.0,

            chip_height: 32.0,
            chip_padding_horizontal: 12.0,
            chip_corner_radius: None,
            chip_text: TextTier::Callout,
            chip_border_width: 1.0,
        }
    }
}

/// Toolbar widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ToolbarTheme {
    /// Toolbar height.
    pub height: f32,
    /// Background color (falls back to `ThemeColors::surface`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Bottom border width.
    pub border_width: f32,
    /// Bottom border color (falls back to `ThemeColors::border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Gap between items.
    pub item_gap: f32,
    /// Horizontal padding of the bar.
    pub padding_horizontal: f32,
    /// Separator line color (falls back to `ThemeColors::divider`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub separator_color: Option<Color>,
    /// Separator line width.
    pub separator_width: f32,
    /// Vertical margin above/below separator.
    pub separator_margin: f32,
    /// Icon size for icon buttons.
    pub icon_size: f32,
    /// Ramp tier for text-only buttons.
    pub text: TextTier,
    /// Horizontal padding inside each text button.
    pub item_padding: f32,
    /// Corner radius for button hover highlight.
    pub item_radius: f32,
    /// Background behind an engaged toggle item (falls back to
    /// `ThemeColors::selection`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_background: Option<Color>,
    /// Label color of an engaged toggle item (falls back to
    /// `ThemeColors::text`, which suits the low-alpha default fill; a theme
    /// filling with a solid accent wants its own contrasting color here).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_text: Option<Color>,
    /// Optional surface material for the toolbar strip. When `Some`, replaces
    /// the flat background fill and layers `border_width` as a bottom border
    /// onto the material.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub material: Option<Material>,
}

impl Default for ToolbarTheme {
    fn default() -> Self {
        Self {
            height: 40.0,
            background: None,
            border_width: 1.0,
            border_color: None,
            item_gap: 2.0,
            padding_horizontal: 8.0,
            separator_color: None,
            separator_width: 1.0,
            separator_margin: 8.0,
            icon_size: 18.0,
            text: TextTier::Callout,
            item_padding: 8.0,
            item_radius: 4.0,
            active_background: None,
            active_text: None,
            material: None,
        }
    }
}

/// Status bar widget theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct StatusBarTheme {
    /// Bar height.
    pub height: f32,
    /// Background color (falls back to `ThemeColors::surface`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Top border width.
    pub border_width: f32,
    /// Top border color (falls back to `ThemeColors::border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Text color (falls back to `ThemeColors::text_secondary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub text_color: Option<Color>,
    /// Horizontal padding.
    pub padding_horizontal: f32,
    /// Ramp tier for status text.
    pub text: TextTier,
    /// Gap between items in a section.
    pub item_gap: f32,
    /// Optional surface material for the status bar strip. When `Some`,
    /// replaces the flat background fill and layers `border_width` as a top
    /// border onto the material.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub material: Option<Material>,
}

impl Default for StatusBarTheme {
    fn default() -> Self {
        Self {
            height: 24.0,
            background: None,
            border_width: 1.0,
            border_color: None,
            text_color: None,
            padding_horizontal: 8.0,
            text: TextTier::Caption,
            item_gap: 12.0,
            material: None,
        }
    }
}

/// Tooltip theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct TooltipTheme {
    /// Background color (falls back to `ThemeColors::surface_elevated`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Text color (falls back to `ThemeColors::text`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub text_color: Option<Color>,
    /// Ramp tier for tooltip text.
    pub text: TextTier,
    /// Horizontal padding.
    pub padding_horizontal: f32,
    /// Vertical padding.
    pub padding_vertical: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Shadow level.
    pub shadow_level: ShadowLevel,
    /// Arrow size (width of the triangle base). `0.0` = no arrow.
    pub arrow_size: f32,
    /// Border width.
    pub border_width: f32,
    /// Border color (falls back to `ThemeColors::border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Base width of the callout pointer, or `None` for one and a half
    /// times `arrow_size`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub arrow_width: Option<f32>,
    /// When `Some`, the tooltip draws this material (e.g.
    /// [`Material::glass`]) in place of the style-level background and
    /// layers the theme's border and shadow onto it, as menus and panels
    /// do; the callout shape masks the material's backdrop like any other.
    /// A theme whose material carries its own rim or shadow declares those
    /// as zero.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub material: Option<Material>,
}

impl Default for TooltipTheme {
    fn default() -> Self {
        Self {
            background: None,
            text_color: None,
            text: TextTier::Caption,
            padding_horizontal: 8.0,
            padding_vertical: 4.0,
            corner_radius: 6.0,
            shadow_level: ShadowLevel::Md,
            arrow_size: 6.0,
            border_width: 0.0,
            border_color: None,
            arrow_width: None,
            material: None,
        }
    }
}

/// Popover panel theme configuration.
///
/// A popover is a floating, trigger-anchored panel hosting a non-menu
/// control (color picker, xy pad, date grid). This struct defines the
/// shared panel chrome so every popover in the app reads as one surface —
/// see [`Popover`](crate::overlay::Popover) and
/// [`PopoverSurface::Themed`](crate::overlay::PopoverSurface).
///
/// Visually a popover is a small panel, sibling to a tooltip rather than
/// to a control — hence the tooltip-scale corner radius and a shadow
/// (not a border) as the primary depth cue.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct PopoverTheme {
    /// Background color (falls back to `ThemeColors::surface_elevated`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub background: Option<Color>,
    /// Border width. `0.0` = no border; the shadow carries depth alone.
    pub border_width: f32,
    /// Border color (falls back to `ThemeColors::border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub border_color: Option<Color>,
    /// Corner radius.
    pub corner_radius: f32,
    /// Shadow level.
    pub shadow_level: ShadowLevel,
    /// Inner padding around the content.
    pub padding: f32,
    /// Minimum panel width. `0.0` = intrinsic content width.
    pub min_width: f32,
    /// Optional surface material for the popover panel. When `Some`, replaces
    /// the flat background fill and layers `border_width` and `shadow_level`
    /// onto it.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::serde_material::opt"
        )
    )]
    pub material: Option<Material>,
}

impl Default for PopoverTheme {
    fn default() -> Self {
        Self {
            background: None,
            border_width: 1.0,
            border_color: None,
            corner_radius: 6.0,
            shadow_level: ShadowLevel::Md,
            padding: 8.0,
            min_width: 0.0,
            material: None,
        }
    }
}

/// Keyboard shortcut display theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct ShortcutTheme {
    /// Ramp tier for shortcut labels.
    pub text: TextTier,
    /// Ramp tier for the shortcut overlay's title.
    pub overlay_title: TextTier,
    /// Text color for shortcut labels (falls back to `ThemeColors::text_secondary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub text_color: Option<Color>,
    /// Width of the shortcut overlay panel.
    pub overlay_width: f32,
    /// Internal padding of the overlay panel.
    pub overlay_padding: f32,
    /// Height of each row in the overlay.
    pub overlay_row_height: f32,
    /// Gap between rows in the overlay.
    pub overlay_row_gap: f32,
}

impl Default for ShortcutTheme {
    fn default() -> Self {
        Self {
            text: TextTier::Caption,
            overlay_title: TextTier::Subtitle,
            text_color: None,
            overlay_width: 360.0,
            overlay_padding: 24.0,
            overlay_row_height: 28.0,
            overlay_row_gap: 2.0,
        }
    }
}

/// Breadcrumb navigation theme configuration.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct BreadcrumbTheme {
    /// Ramp tier for segments.
    pub text: TextTier,
    /// Separator glyph between segments.
    pub separator: String,
    /// Gap between segments and separators.
    pub gap: f32,
}

impl Default for BreadcrumbTheme {
    fn default() -> Self {
        Self {
            text: TextTier::Callout,
            separator: "/".to_string(),
            gap: 2.0,
        }
    }
}

/// Visual layout of a [`SegmentedControl`](crate::widgets::SegmentedControl).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum SegmentedControlStyle {
    /// Recessed outer track with inset segments and a sliding active pill
    /// (the default across modern themes).
    #[default]
    Track,
    /// Flush edge-to-edge joined segments forming one continuous capsule or
    /// rounded bar with shared internal hairlines and no recessed trough.
    Joined,
}

/// Segmented control theme configuration.
///
/// Leaving every field at its default preserves the recessed-track layout with
/// a sliding active pill (colors derived from [`ThemeColors`] and height from
/// [`ButtonTheme`]). Themes with joined, troughless controls — such as classic
/// Aqua's gel capsule — set [`style`](Self::style) to
/// [`SegmentedControlStyle::Joined`], provide [`active_gloss`](Self::active_gloss)
/// and [`inactive_gloss`](Self::inactive_gloss), and define a 1px
/// [`divider`](Self::divider) between resting segments.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct SegmentedControlTheme {
    /// Structural layout: recessed track + sliding pill, or flush joined segments.
    pub style: SegmentedControlStyle,
    /// Horizontal padding per segment before density scaling (`None` derives
    /// from `button.padding_horizontal`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub padding_horizontal: Option<f32>,
    /// Border width in logical pixels (`None` falls back to `button.border_width`
    /// in [`SegmentedControlStyle::Track`] or `1.0` in
    /// [`SegmentedControlStyle::Joined`]).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub border_width: Option<f32>,
    /// Inset padding between the outer track edge and segments in
    /// [`SegmentedControlStyle::Track`] mode, before density scaling (`None`
    /// defaults to `2.0`). Ignored in [`SegmentedControlStyle::Joined`] mode.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub track_padding: Option<f32>,
    /// Gap between adjacent segments in [`SegmentedControlStyle::Track`] mode,
    /// before density scaling (`None` matches [`track_padding`](Self::track_padding)).
    /// Ignored in [`SegmentedControlStyle::Joined`] mode.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub segment_gap: Option<f32>,
    /// Internal vertical hairline `(width, color)` separating adjacent resting
    /// segments in [`SegmentedControlStyle::Joined`] mode (`None` falls back to
    /// [`border_width`](Self::border_width) and [`track_border`](Self::track_border)).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt_width_color"
        )
    )]
    pub divider: Option<(f32, Color)>,
    /// Flat background color for the outer track container (`None` falls back to
    /// `text_input.background` on translucent themes, otherwise `colors.background`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub track_background: Option<Color>,
    /// Outer border color for the track or resting joined segments (`None` falls
    /// back to `colors.border`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub track_border: Option<Color>,
    /// Flat background color for the active segment or sliding indicator (`None`
    /// falls back to `colors.selection`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_background: Option<Color>,
    /// Border color for the active segment or sliding indicator (`None` falls
    /// back to `colors.primary` at 55% alpha).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_border: Option<Color>,
    /// Text and icon color on the active segment (`None` falls back to `colors.text`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub active_text: Option<Color>,
    /// Text and icon color on inactive segments (`None` falls back to `colors.text_secondary`).
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "config::theme_color::opt"
        )
    )]
    pub inactive_text: Option<Color>,
    /// Glossy face for the outer track container (`None` = flat
    /// [`track_background`](Self::track_background)).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub track_gloss: Option<Gloss>,
    /// Glossy face for inactive segments (`None` = transparent over the track).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub inactive_gloss: Option<Gloss>,
    /// Glossy face for the active segment or sliding pill (`None` = flat
    /// [`active_background`](Self::active_background)).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub active_gloss: Option<Gloss>,
    /// Outer shadow stack applied to the control shell (e.g. a unified drop
    /// shadow beneath a joined capsule).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub track_shadows: Vec<Shadow>,
}

/// Metrics for small icon buttons (close, clear, disclosure chevrons).
///
/// Used for inline action buttons that display a single glyph rather than text.
/// The visual size should be proportional to surrounding content — do NOT inflate
/// to touch-target minimums (44pt is for mobile touch interfaces, not desktop).
///
/// On hover, the visible area gets a subtle circular background. The glyph is
/// centered within `visual_size`.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
pub struct IconButtonMetrics {
    /// Visual size of the button (width and height).
    pub visual_size: f32,
    /// Corner radius (half of `visual_size` for circular).
    pub corner_radius: f32,
    /// Hover background opacity (applied to theme text color).
    pub hover_opacity: f32,
}

impl Default for IconButtonMetrics {
    fn default() -> Self {
        Self {
            visual_size: 24.0,
            corner_radius: 12.0,
            hover_opacity: 0.08,
        }
    }
}

// =============================================================================
// Theme Struct Validation
// =============================================================================
//
// Each widget theme struct gets a `debug_validate()` method that checks
// f32 fields for NaN, Infinity, and out-of-range values. These are
// debug-only (`debug_assert!`) so they compile to nothing in release.

impl ButtonTheme {
    /// Checks all numeric fields for NaN/Infinity/out-of-range in debug builds.
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.height);
        assert_non_negative!(
            self.padding_horizontal,
            self.padding_vertical,
            self.corner_radius,
            self.border_width,
            self.gradient_strength,
        );
        for border in [
            &self.primary_border,
            &self.secondary_border,
            &self.danger_border,
        ]
        .into_iter()
        .flatten()
        {
            assert_non_negative!(border.0);
        }
        for surface in [
            &self.primary_surface,
            &self.secondary_surface,
            &self.danger_surface,
        ]
        .into_iter()
        .flatten()
        {
            surface.debug_validate();
        }
    }
}

impl ButtonSurface {
    /// Checks surface geometry for NaN/Infinity/out-of-range in debug builds.
    pub(crate) fn debug_validate(&self) {
        debug_assert!(
            self.fill.len() >= 2,
            "ButtonSurface.fill needs at least 2 gradient stops, got {}",
            self.fill.len()
        );
        for (name, fill) in [
            ("hover_fill", &self.hover_fill),
            ("pressed_fill", &self.pressed_fill),
        ] {
            if let Some(fill) = fill {
                debug_assert!(
                    fill.len() >= 2,
                    "ButtonSurface.{name} needs at least 2 gradient stops, got {}",
                    fill.len()
                );
            }
        }
        for highlight in &self.highlights {
            assert_positive!(highlight.height);
            assert_non_negative!(highlight.inset_x, highlight.blur);
            debug_assert!(
                highlight.fill.len() >= 2,
                "SurfaceHighlight.fill needs at least 2 gradient stops, got {}",
                highlight.fill.len()
            );
        }
    }
}

impl Gloss {
    /// Checks that the face can actually describe a gradient, and that its
    /// shadow geometry is finite.
    pub(crate) fn debug_validate(&self) {
        debug_assert!(
            self.fill.len() >= 2,
            "Gloss.fill needs at least 2 gradient stops, got {}",
            self.fill.len()
        );
        for shadow in &self.shadows {
            assert_non_negative!(shadow.blur);
            debug_assert!(
                shadow.offset[0].is_finite()
                    && shadow.offset[1].is_finite()
                    && shadow.spread.is_finite(),
                "Gloss shadow geometry must be finite"
            );
        }
    }
}

/// Validates every gloss in an iterator of optional glosses.
fn validate_glosses<'a>(glosses: impl IntoIterator<Item = &'a Option<Gloss>>) {
    for gloss in glosses.into_iter().flatten() {
        gloss.debug_validate();
    }
}

impl TextInputTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.height, self.stepper_width);
        assert_non_negative!(
            self.padding_horizontal,
            self.padding_vertical,
            self.corner_radius,
            self.border_width,
            self.cursor_width,
        );
        if let Some(lh) = self.line_height_multiplier {
            assert_positive!(lh);
        }
        validate_glosses([
            &self.field_gloss,
            &self.stepper_gloss,
            &self.stepper_pressed_gloss,
        ]);
    }
}

impl CheckboxTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.size);
        assert_non_negative!(self.corner_radius, self.border_width, self.label_gap);
        validate_glosses([&self.unchecked_gloss, &self.checked_gloss]);
    }
}

impl ToggleTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(
            self.track_width,
            self.track_height,
            self.knob_width,
            self.knob_height,
        );
        assert_non_negative!(
            self.knob_inset,
            self.label_gap,
            self.knob_shadow_softness,
            self.track_border_width,
        );
        if let Some(r) = self.track_radius {
            assert_non_negative!(r);
        }
        if let Some(r) = self.knob_radius {
            assert_non_negative!(r);
        }
        validate_glosses([&self.off_gloss, &self.on_gloss, &self.knob_gloss]);
    }
}

impl RadioTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.circle_size, self.dot_size);
        assert_non_negative!(self.border_width, self.label_gap, self.group_gap);
        if let Some(r) = self.corner_radius {
            assert_non_negative!(r);
        }
        if let Some(r) = self.dot_corner_radius {
            assert_non_negative!(r);
        }
        validate_glosses([&self.circle_gloss, &self.checked_gloss]);
    }
}

impl ProgressTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(
            self.bar_height,
            self.spinner_size,
            self.spinner_stroke_width
        );
        assert_non_negative!(self.bar_radius, self.track_border.0);
        validate_glosses([&self.track_gloss, &self.fill_gloss]);
    }
}

impl SliderTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.track_height, self.thumb.idle.size);
        assert_non_negative!(self.track_radius);
        validate_glosses([
            &self.track_gloss,
            &self.fill_gloss,
            &self.thumb_gloss,
            &self.thumb_pressed_gloss,
        ]);
    }
}

impl PanelTheme {
    pub(crate) fn debug_validate(&self) {
        assert_non_negative!(
            self.padding,
            self.gap,
            self.corner_radius,
            self.border_width,
            self.shadow,
            self.glass_blur,
            self.content_border_width.unwrap_or(0.0),
        );
    }
}

impl ListTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.item_height);
        assert_non_negative!(
            self.item_padding,
            self.gap,
            self.item_radius,
            self.highlight_inset,
        );
        validate_glosses([&self.selected_gloss]);
    }
}

#[cfg(feature = "overlays")]
impl MenuTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.item_height, self.min_width);
        assert_non_negative!(
            self.corner_radius,
            self.border_width,
            self.padding,
            self.shadow,
            self.item_padding,
            self.item_radius,
            self.highlight_inset,
            self.separator_height,
            self.separator_inset,
            self.separator_padding,
            self.section_padding_top,
            self.glass_blur,
        );
    }
}

#[cfg(feature = "overlays")]
impl MenuBarTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(
            self.height,
            self.icon_size,
            self.sidebar_width,
            self.sidebar_icon_size,
        );
        assert_non_negative!(self.border_width, self.title_padding_horizontal, self.gap,);
    }
}

#[cfg(feature = "overlays")]
impl SelectTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.trigger_min_width);
        validate_glosses([&self.trigger_gloss, &self.chevron_cap_gloss]);
    }
}

impl TabsTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.height);
        assert_non_negative!(
            self.padding_horizontal,
            self.gap,
            self.indicator_radius,
            // A theme whose active tab is a raised body carries the active
            // state in `active_gloss` and zeroes the indicator strip.
            self.indicator_height,
        );
        for radius in self.tab_corner_radii {
            assert_non_negative!(radius);
        }
        validate_glosses([&self.active_gloss, &self.inactive_gloss]);
        for (width, _) in [
            &self.border_top,
            &self.border_right,
            &self.border_bottom,
            &self.border_left,
            &self.active_border,
        ]
        .into_iter()
        .flatten()
        {
            debug_assert!(
                *width >= 0.0,
                "TabsTheme border edge width must be non-negative, got {width}",
            );
        }
    }
}

impl ToastTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.min_height);
        assert_non_negative!(
            self.padding_horizontal,
            self.padding_vertical,
            self.corner_radius,
            self.shadow,
            self.max_width,
            self.dismiss_inset,
            self.border_width,
        );
    }
}

impl ScrollViewTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.scrollbar_width, self.min_thumb_height);
        assert_non_negative!(self.scrollbar_radius, self.fade_duration);
        validate_glosses([
            &self.track_gloss,
            &self.thumb_gloss,
            &self.thumb_hover_gloss,
        ]);
    }
}

impl SplitViewTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.divider_width, self.handle_length);
        assert_non_negative!(self.divider_hit_width, self.divider_inset);
    }
}

impl TableTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(
            self.header_height,
            self.row_height,
            self.resize_handle_width,
        );
        assert_non_negative!(self.cell_padding_h, self.cell_padding_v, self.border_width,);
    }
}

impl DragTheme {
    pub(crate) fn debug_validate(&self) {
        assert_unit!(
            self.preview_opacity,
            self.drop_highlight_background_alpha,
            self.source_drag_opacity,
        );
        assert_non_negative!(self.drop_highlight_border_width, self.drop_highlight_glow);
        assert_positive!(self.source_drag_scale);
    }
}

impl DialogTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.width);
        assert_non_negative!(
            self.padding,
            self.corner_radius,
            self.button_gap,
            self.section_gap,
            self.shadow,
            self.border_width,
        );
    }
}

#[cfg(feature = "markdown")]
impl MarkdownTheme {
    pub(crate) fn debug_validate(&self) {
        assert_non_negative!(
            self.blockquote_border_width,
            self.code_block_border_width,
            self.rule_thickness,
            self.block_gap.unwrap_or(0.0),
            self.heading_top_gap.unwrap_or(0.0),
            self.list_item_gap.unwrap_or(0.0),
            self.list_indent.unwrap_or(0.0),
            self.code_block_radius.unwrap_or(0.0),
            self.code_block_padding.unwrap_or(0.0),
            self.table_radius.unwrap_or(0.0),
            self.table_cell_padding_h.unwrap_or(0.0),
            self.table_cell_padding_v.unwrap_or(0.0),
        );
    }
}

impl CalendarTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.cell_size);
        assert_non_negative!(
            self.cell_gap,
            self.border_width,
            self.cell_radius.unwrap_or(0.0),
            self.container_padding.unwrap_or(0.0),
            self.container_radius.unwrap_or(0.0),
            self.disabled_opacity,
        );
    }
}

impl BadgeTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.height, self.chip_height);
        assert_non_negative!(
            self.padding_horizontal,
            self.border_width,
            self.chip_padding_horizontal,
            self.chip_border_width,
        );
        if let Some(r) = self.corner_radius {
            assert_non_negative!(r);
        }
        if let Some(r) = self.chip_corner_radius {
            assert_non_negative!(r);
        }
    }
}

#[cfg(feature = "overlays")]
impl ToolbarTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.height, self.icon_size);
        assert_non_negative!(
            self.border_width,
            self.item_gap,
            self.padding_horizontal,
            self.separator_width,
            self.separator_margin,
            self.item_padding,
            self.item_radius,
        );
    }
}

impl StatusBarTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.height);
        assert_non_negative!(self.border_width, self.padding_horizontal, self.item_gap,);
    }
}

#[cfg(feature = "overlays")]
impl TooltipTheme {
    pub(crate) fn debug_validate(&self) {
        assert_non_negative!(
            self.padding_horizontal,
            self.padding_vertical,
            self.corner_radius,
            self.arrow_size,
            self.arrow_width.unwrap_or(0.0),
            self.border_width,
        );
    }

    /// Base width of the callout pointer.
    pub fn pointer_width(&self) -> f32 {
        self.arrow_width.unwrap_or(self.arrow_size * 1.5)
    }
}

#[cfg(feature = "overlays")]
impl PopoverTheme {
    pub(crate) fn debug_validate(&self) {
        assert_non_negative!(
            self.border_width,
            self.corner_radius,
            self.padding,
            self.min_width,
        );
    }
}

impl ShortcutTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.overlay_width, self.overlay_row_height);
        assert_non_negative!(self.overlay_padding, self.overlay_row_gap);
    }
}

impl BreadcrumbTheme {
    pub(crate) fn debug_validate(&self) {
        assert_non_negative!(self.gap);
    }
}

impl SegmentedControlTheme {
    pub(crate) fn debug_validate(&self) {
        assert_non_negative!(
            self.padding_horizontal.unwrap_or(0.0),
            self.border_width.unwrap_or(0.0),
            self.track_padding.unwrap_or(0.0),
            self.segment_gap.unwrap_or(0.0),
            self.divider.map_or(0.0, |(w, _)| w),
        );
        validate_glosses([&self.track_gloss, &self.inactive_gloss, &self.active_gloss]);
    }
}

impl IconButtonMetrics {
    #[allow(dead_code)] // accessed piecemeal, no centralized from_theme yet
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.visual_size);
        assert_non_negative!(self.corner_radius);
        assert_unit!(self.hover_opacity);
    }
}

impl FocusRingTheme {
    #[allow(dead_code)] // validated by widgets that snapshot focus_ring in from_theme
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.width);
        assert_non_negative!(self.offset);
    }
}

/// The main theme trait.
///
/// Implement this to create custom themes. Widgets query the theme
/// for colors, spacing, and other styling properties.
///
/// # Widget-Specific Theming
///
/// Each widget type has its own configuration accessible via `button()`,
/// `text_input()`, etc. These return structs with `Option<Color>` fields
/// that, when `None`, fall back to the base [`ThemeColors`] via
/// `resolve()`. For example, `ButtonTheme::primary_background: None`
/// falls back to `ThemeColors::primary`. The `resolve()` method on each
/// widget theme struct centralizes all fallback logic — widgets consume
/// the fully-resolved result.
pub trait Theme {
    /// Get theme colors.
    fn colors(&self) -> &ThemeColors;

    /// Get theme spacing.
    fn spacing(&self) -> &SpacingScale;

    /// Get theme border radii.
    fn radii(&self) -> &RadiusScale;

    /// Get the delays before hover-driven affordances appear.
    fn timing(&self) -> &ThemeTiming;

    /// Get focus ring configuration.
    fn focus_ring(&self) -> &FocusRingTheme;

    // =========================================================================
    // Widget-Specific Theme Accessors
    // =========================================================================

    /// Get button-specific theme configuration.
    fn button(&self) -> &ButtonTheme;

    /// Get text input-specific theme configuration.
    fn text_input(&self) -> &TextInputTheme;

    /// Get touch text-selection handle configuration.
    fn selection_handles(&self) -> HandleTheme {
        HandleTheme::default()
    }

    /// Get touch text-selection magnifier loupe configuration.
    fn selection_magnifier(&self) -> MagnifierTheme {
        MagnifierTheme::default()
    }

    /// Get checkbox-specific theme configuration.
    fn checkbox(&self) -> &CheckboxTheme;

    /// Get slider-specific theme configuration.
    fn slider(&self) -> &SliderTheme;

    /// Get label-specific theme configuration.
    fn label(&self) -> &LabelTheme;

    /// Get panel-specific theme configuration.
    fn panel(&self) -> &PanelTheme;

    /// Get list-specific theme configuration.
    fn list(&self) -> &ListTheme;

    /// Get select (dropdown) specific theme configuration.
    fn select(&self) -> &SelectTheme;

    /// Get scroll view-specific theme configuration.
    fn scroll_view(&self) -> &ScrollViewTheme;

    /// Get tabs-specific theme configuration.
    fn tabs(&self) -> &TabsTheme;

    /// Get menu-specific theme configuration.
    fn menu(&self) -> &MenuTheme;

    /// Get context menu positioning and behavior configuration.
    fn context_menu(&self) -> ContextMenuTheme {
        ContextMenuTheme::default()
    }

    /// Get menu bar-specific theme configuration.
    fn menu_bar(&self) -> &MenuBarTheme;

    /// Get toast-specific theme configuration.
    fn toast(&self) -> &ToastTheme;

    /// Get toggle/switch-specific theme configuration.
    fn toggle(&self) -> &ToggleTheme;

    /// Get radio group-specific theme configuration.
    fn radio(&self) -> &RadioTheme;

    /// Get progress bar/spinner-specific theme configuration.
    fn progress(&self) -> &ProgressTheme;

    /// Get split view theme configuration.
    fn split_view(&self) -> &SplitViewTheme;

    /// Get table / data grid theme configuration.
    fn table(&self) -> &TableTheme;

    /// Get badge/chip theme configuration.
    fn badge(&self) -> BadgeTheme {
        BadgeTheme::default()
    }

    /// Get toolbar theme configuration.
    fn toolbar(&self) -> ToolbarTheme {
        ToolbarTheme::default()
    }

    /// Get breadcrumb theme configuration.
    fn breadcrumb(&self) -> BreadcrumbTheme {
        BreadcrumbTheme::default()
    }

    /// Get segmented control theme configuration.
    fn segmented_control(&self) -> SegmentedControlTheme {
        SegmentedControlTheme::default()
    }

    /// Get status bar theme configuration.
    fn status_bar(&self) -> StatusBarTheme {
        StatusBarTheme::default()
    }

    /// Get tooltip theme configuration.
    fn tooltip_theme(&self) -> TooltipTheme {
        TooltipTheme::default()
    }

    /// Get popover panel theme configuration.
    fn popover_theme(&self) -> PopoverTheme {
        PopoverTheme::default()
    }

    /// Get keyboard shortcut display theme configuration.
    fn shortcut(&self) -> ShortcutTheme {
        ShortcutTheme::default()
    }

    /// Get drag-and-drop theme configuration.
    fn drag(&self) -> DragTheme {
        DragTheme::default()
    }

    /// Get dialog-specific theme configuration.
    fn dialog(&self) -> DialogTheme {
        DialogTheme::default()
    }

    /// Get Markdown document rendering configuration.
    fn markdown(&self) -> MarkdownTheme {
        MarkdownTheme::default()
    }

    /// Get calendar and date-picker styling configuration.
    fn calendar(&self) -> CalendarTheme {
        CalendarTheme::default()
    }

    /// Get virtualized code editor styling configuration.
    fn code_editor(&self) -> CodeEditorTheme {
        CodeEditorTheme::default()
    }

    /// Get icon button metrics (close, clear, disclosure glyphs).
    fn icon_button(&self) -> &IconButtonMetrics;

    /// Widget chrome icons (chevrons, checkmarks, close, etc.).
    ///
    /// Returns `None` when no icon set has been installed on the theme —
    /// widgets fall back to Unicode glyphs in that case.
    ///
    /// A theme's own set, installed via
    /// [`with_widget_icons()`](DefaultTheme::with_widget_icons), wins; a
    /// theme without one hands back the ambient set from
    /// [`WidgetIcons::current()`](crate::WidgetIcons::current), so every
    /// widget reads one channel.
    fn widget_icons(&self) -> Option<crate::icons::WidgetIcons> {
        crate::icons::WidgetIcons::current()
    }

    /// Sets widget icons on this theme. Override in theme implementations
    /// that store icons. The default is a no-op.
    fn set_widget_icons(&mut self, _icons: crate::icons::WidgetIcons) {}

    // =========================================================================
    // Platform Abstractions (with defaults)
    // =========================================================================

    /// How hover/press interactions are visualized (tint, scale, ripple).
    fn interaction_feedback(&self) -> InteractionFeedback {
        InteractionFeedback::default()
    }

    /// Spacing density and minimum target sizing.
    fn density(&self) -> Density {
        Density::default()
    }

    /// Sizing and typography parameters for one [`ControlSize`] tier.
    fn control_size_metrics(&self, size: ControlSize) -> ControlSizeMetrics {
        ControlSizeMetrics::default_for(size)
    }

    /// Shape language for controls (rounded, pill, sharp, squircle).
    fn control_shape(&self) -> ControlShape {
        ControlShape::Rounded {
            radius: self.radii().lg,
        }
    }

    /// How depth/elevation is expressed (shadow, tonal, blur, flat).
    fn elevation_style(&self) -> ElevationStyle {
        ElevationStyle::default()
    }

    /// Scroll overscroll behavior (bounce, glow, clamp).
    fn scroll_overscroll(&self) -> ScrollOverscroll {
        ScrollOverscroll::default()
    }

    /// Button ordering in dialogs (confirm trailing/leading, stacked).
    fn button_order(&self) -> ButtonOrder {
        ButtonOrder::default()
    }

    /// List/table separator style (full-width, inset, none).
    fn separator_style(&self) -> SeparatorStyle {
        SeparatorStyle::default()
    }

    /// Text input field structural variant (outlined, underlined, filled).
    fn text_field_variant(&self) -> TextFieldVariant {
        TextFieldVariant::default()
    }

    /// Font weight and sizing conventions.
    fn type_scale(&self) -> TypeScale {
        TypeScale::default()
    }

    /// Animation personality (spring params, interruptibility).
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile::default()
    }

    /// Returns shadow parameters for a given elevation level.
    ///
    /// Override this in custom themes to change shadow appearance globally.
    /// The default maps levels to typical drop-shadow values for a light theme.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let preset = theme.shadow_preset(ShadowLevel::Md);
    /// view.style(Style::new().shadow(preset.softness, preset.color, preset.offset))
    /// ```
    fn shadow_preset(&self, level: ShadowLevel) -> ShadowPreset {
        match level {
            ShadowLevel::None => ShadowPreset::NONE,
            ShadowLevel::Xs => ShadowPreset {
                softness: 2.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.08),
                offset: [0.0, 0.5],
            },
            ShadowLevel::Sm => ShadowPreset {
                softness: 4.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.15),
                offset: [0.0, 1.0],
            },
            ShadowLevel::Md => ShadowPreset {
                softness: 8.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.20),
                offset: [0.0, 2.0],
            },
            ShadowLevel::Lg => ShadowPreset {
                softness: 12.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.20),
                offset: [0.0, 4.0],
            },
            ShadowLevel::Xl => ShadowPreset {
                softness: 16.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.25),
                offset: [0.0, 5.0],
            },
        }
    }

    // =========================================================================
    // Convenience Methods (with defaults)
    // =========================================================================

    /// Font family name for widget text.
    ///
    /// Returns the preferred font family for the current platform. Widgets use
    /// this when creating text views to ensure consistent typography.
    ///
    /// The default picks the platform's system UI font:
    /// - **macOS**: `Helvetica Neue`
    /// - **Windows**: `Segoe UI`
    /// - **Linux**: `sans-serif` (typically Cantarell, Noto Sans, or Ubuntu)
    ///
    /// Override this in custom themes to use a specific typeface:
    ///
    /// ```ignore
    /// fn font_family(&self) -> &str {
    ///     "Inter"
    /// }
    /// ```
    fn font_family(&self) -> &str {
        system_font_family()
    }

    /// Monospace font family name for code, badges, and `.monospace()` text.
    ///
    /// Defaults to [`system_monospace_font_family`] (`"monospace"`), which
    /// resolves to the platform's installed monospace typeface. Override this
    /// in custom themes to pair a specific monospace face (such as
    /// `"JetBrains Mono"` or `"SF Mono"`) with the theme's UI typeface.
    fn monospace_font_family(&self) -> &str {
        system_monospace_font_family()
    }

    /// Optional theme-wide default OpenType font features applied to text in
    /// this theme.
    ///
    /// Merged tag-by-tag on top of font-family defaults (such as Inter's
    /// slashed zero and `cv05` tailed `l`), and overridden tag-by-tag by
    /// per-widget `.font_features(...)` / `.tabular_nums()` or rich-text spans.
    /// Defaults to `None` (use each font family's defaults unchanged).
    fn font_features(&self) -> Option<lumina::FontFeatures> {
        None
    }

    /// Resolved text style for a tier at this theme's density.
    ///
    /// This is how widgets and [`Label`](crate::layout::Label) presets ask
    /// for text: the tier names the role, the theme supplies size, weight,
    /// leading, and tracking.
    fn text_style(&self, tier: TextTier) -> TextMetrics {
        self.tokens().text(tier)
    }

    /// This theme's scales, ramp, density, and motion profile as the engine's
    /// token bundle.
    fn tokens(&self) -> DesignTokens {
        DesignTokens::build(|t| {
            t.type_scale = self.type_scale();
            t.spacing = *self.spacing();
            t.radii = *self.radii();
            t.density = self.density();
            t.motion = self.motion_profile();
        })
    }

    /// Default button height.
    fn button_height(&self) -> f32 {
        self.button().height
    }

    /// Default input height.
    fn input_height(&self) -> f32 {
        self.text_input().height
    }

    /// Focus ring width.
    fn focus_ring_width(&self) -> f32 {
        self.focus_ring().width
    }

    /// Focus ring offset from element.
    fn focus_ring_offset(&self) -> f32 {
        self.focus_ring().offset
    }
}

/// Common token and widget-theme storage shared by built-in themes.
///
/// Built-in themes with private fields embed this as `fields: ThemeFields` and
/// invoke [`delegate_theme_fields!`] so all 26 forwarding methods stay in one
/// place. [`DefaultTheme`] keeps its fields `pub` directly and invokes
/// `delegate_theme_fields!(self)`.
#[derive(Debug, Clone)]
pub(crate) struct ThemeFields {
    pub colors: ThemeColors,
    pub spacing: SpacingScale,
    pub radii: RadiusScale,
    pub timing: ThemeTiming,
    pub focus_ring: FocusRingTheme,
    pub button: ButtonTheme,
    pub text_input: TextInputTheme,
    pub checkbox: CheckboxTheme,
    pub slider: SliderTheme,
    pub label: LabelTheme,
    pub panel: PanelTheme,
    pub list: ListTheme,
    pub menu: MenuTheme,
    pub menu_bar: MenuBarTheme,
    pub select: SelectTheme,
    pub scroll_view: ScrollViewTheme,
    pub tabs: TabsTheme,
    pub toast: ToastTheme,
    pub toggle: ToggleTheme,
    pub radio: RadioTheme,
    pub progress: ProgressTheme,
    pub split_view: SplitViewTheme,
    pub table: TableTheme,
    pub icon_button: IconButtonMetrics,
    pub widget_icons: Option<crate::icons::WidgetIcons>,
}

/// Shared accent propagation used by [`ThemeFields::apply_accent`] and
/// [`DefaultTheme::with_accent`].
#[allow(clippy::too_many_arguments)]
fn apply_accent_to(
    accent: Color,
    is_dark: bool,
    colors: &mut ThemeColors,
    focus_ring: &mut FocusRingTheme,
    button: &mut ButtonTheme,
    text_input: &mut TextInputTheme,
    checkbox: &mut CheckboxTheme,
    slider: &mut SliderTheme,
    list: &mut ListTheme,
    tabs: &mut TabsTheme,
    menu: &mut MenuTheme,
    toggle: &mut ToggleTheme,
    radio: &mut RadioTheme,
    progress: &mut ProgressTheme,
    split_view: &mut SplitViewTheme,
    table: &mut TableTheme,
) {
    let polarity = if is_dark {
        ThemePolarity::Dark
    } else {
        ThemePolarity::Light
    };
    let hover = derive_hover(accent, polarity);
    let pressed = derive_pressed(accent, polarity);
    let on_accent = best_ink(accent);
    let focus_color = accent.with_alpha(focus_ring.color.alpha());
    let selection_color = accent.with_alpha(colors.selection.alpha());

    colors.primary = accent;
    colors.focus_ring = focus_color;
    colors.selection = selection_color;
    focus_ring.color = focus_color;

    button.primary_background = Some(accent);
    button.primary_hover = Some(hover);
    button.primary_pressed = Some(pressed);
    button.primary_text = Some(on_accent);
    button.secondary_text = Some(accent);

    text_input.focus_border_color = Some(accent);
    text_input.cursor_color = Some(accent);
    text_input.selection_color = Some(selection_color);

    checkbox.checked_background = Some(accent);
    checkbox.check_color = Some(on_accent);
    slider.track_fill = Some(accent);

    list.selected_background = Some(accent);
    list.selected_text = Some(on_accent);
    tabs.indicator_color = Some(accent);
    tabs.active_text = Some(accent);
    menu.hover_background = Some(accent);
    menu.selected_background = Some(accent);
    menu.selected_text = Some(on_accent);
    menu.selected_shortcut_color = Some(on_accent.with_alpha(0.75));
    menu.selected_chevron_color = Some(on_accent);

    toggle.on_color = Some(accent);
    toggle.on_hover_color = Some(hover);
    toggle.on_knob_color = Some(on_accent);
    radio.checked_border = Some(accent);
    radio.dot_color = Some(accent);
    progress.fill_color = Some(accent);
    progress.spinner_color = Some(accent);

    split_view.divider_hover_color = Some(accent.with_alpha(0.30));
    split_view.divider_drag_color = Some(accent);
    table.resize_handle_color = Some(accent.with_alpha(0.40));
}

impl ThemeFields {
    /// Propagates a custom accent color across every accent-derived token and
    /// widget theme field using perceptual OKLCH hover/pressed derivation.
    pub(crate) fn apply_accent(&mut self, accent: Color, is_dark: bool) {
        apply_accent_to(
            accent,
            is_dark,
            &mut self.colors,
            &mut self.focus_ring,
            &mut self.button,
            &mut self.text_input,
            &mut self.checkbox,
            &mut self.slider,
            &mut self.list,
            &mut self.tabs,
            &mut self.menu,
            &mut self.toggle,
            &mut self.radio,
            &mut self.progress,
            &mut self.split_view,
            &mut self.table,
        );
    }
}

/// Generates the 26 standard [`Theme`] forwarding methods for a theme type.
///
/// Forms:
/// - `delegate_theme_fields!(self);` — fields live directly on `self` (e.g. `DefaultTheme`)
/// - `delegate_theme_fields!(self.fields);` — fields live in an embedded `ThemeFields`
/// - `delegate_theme_fields!(self.config, icons: widget_icons);` — fields live in `self.config`
///   and `widget_icons` lives on `self` (e.g. `CustomTheme`)
macro_rules! delegate_theme_fields {
    (self) => {
        $crate::theme::delegate_theme_fields!(@core);
        fn widget_icons(&self) -> Option<$crate::icons::WidgetIcons> {
            self.widget_icons
                .or_else($crate::icons::WidgetIcons::current)
        }
        fn set_widget_icons(&mut self, icons: $crate::icons::WidgetIcons) {
            self.widget_icons = Some(icons);
        }
    };
    (self . $field:ident) => {
        $crate::theme::delegate_theme_fields!(@core . $field);
        fn widget_icons(&self) -> Option<$crate::icons::WidgetIcons> {
            self.$field
                .widget_icons
                .or_else($crate::icons::WidgetIcons::current)
        }
        fn set_widget_icons(&mut self, icons: $crate::icons::WidgetIcons) {
            self.$field.widget_icons = Some(icons);
        }
    };
    (self . $field:ident, icons: $icons:ident) => {
        $crate::theme::delegate_theme_fields!(@core . $field);
        fn widget_icons(&self) -> Option<$crate::icons::WidgetIcons> {
            self.$icons
                .or_else($crate::icons::WidgetIcons::current)
        }
        fn set_widget_icons(&mut self, icons: $crate::icons::WidgetIcons) {
            self.$icons = Some(icons);
        }
    };
    (@core $($dot_field:tt)*) => {
        fn colors(&self) -> &$crate::theme::ThemeColors {
            &self $($dot_field)*.colors
        }
        fn spacing(&self) -> &$crate::theme::SpacingScale {
            &self $($dot_field)*.spacing
        }
        fn radii(&self) -> &$crate::theme::RadiusScale {
            &self $($dot_field)*.radii
        }
        fn timing(&self) -> &$crate::theme::ThemeTiming {
            &self $($dot_field)*.timing
        }
        fn focus_ring(&self) -> &$crate::theme::FocusRingTheme {
            &self $($dot_field)*.focus_ring
        }
        fn button(&self) -> &$crate::theme::ButtonTheme {
            &self $($dot_field)*.button
        }
        fn text_input(&self) -> &$crate::theme::TextInputTheme {
            &self $($dot_field)*.text_input
        }
        fn checkbox(&self) -> &$crate::theme::CheckboxTheme {
            &self $($dot_field)*.checkbox
        }
        fn slider(&self) -> &$crate::theme::SliderTheme {
            &self $($dot_field)*.slider
        }
        fn label(&self) -> &$crate::theme::LabelTheme {
            &self $($dot_field)*.label
        }
        fn panel(&self) -> &$crate::theme::PanelTheme {
            &self $($dot_field)*.panel
        }
        fn list(&self) -> &$crate::theme::ListTheme {
            &self $($dot_field)*.list
        }
        fn menu(&self) -> &$crate::theme::MenuTheme {
            &self $($dot_field)*.menu
        }
        fn menu_bar(&self) -> &$crate::theme::MenuBarTheme {
            &self $($dot_field)*.menu_bar
        }
        fn select(&self) -> &$crate::theme::SelectTheme {
            &self $($dot_field)*.select
        }
        fn scroll_view(&self) -> &$crate::theme::ScrollViewTheme {
            &self $($dot_field)*.scroll_view
        }
        fn tabs(&self) -> &$crate::theme::TabsTheme {
            &self $($dot_field)*.tabs
        }
        fn toast(&self) -> &$crate::theme::ToastTheme {
            &self $($dot_field)*.toast
        }
        fn toggle(&self) -> &$crate::theme::ToggleTheme {
            &self $($dot_field)*.toggle
        }
        fn radio(&self) -> &$crate::theme::RadioTheme {
            &self $($dot_field)*.radio
        }
        fn progress(&self) -> &$crate::theme::ProgressTheme {
            &self $($dot_field)*.progress
        }
        fn split_view(&self) -> &$crate::theme::SplitViewTheme {
            &self $($dot_field)*.split_view
        }
        fn table(&self) -> &$crate::theme::TableTheme {
            &self $($dot_field)*.table
        }
        fn icon_button(&self) -> &$crate::theme::IconButtonMetrics {
            &self $($dot_field)*.icon_button
        }
    };
}

pub(crate) use delegate_theme_fields;

/// The default theme implementation.
///
/// Each field can be customized individually while leaving others at defaults:
///
/// ```ignore
/// use lumina_ui::theme::{DefaultTheme, ButtonTheme, ThemeColors};
/// use lumina::Color;
///
/// let theme = DefaultTheme::build(|t| {
///     t.colors = ThemeColors::build(|c| {
///         c.primary = Color::hex(0x7C3AED); // Purple brand
///     });
///     t.button = ButtonTheme::build(|b| {
///         b.corner_radius = 20.0; // Pill-shaped buttons
///     });
/// });
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DefaultTheme {
    /// Colors for this theme.
    pub colors: ThemeColors,
    /// Spacing values.
    pub spacing: SpacingScale,
    /// Border radii.
    pub radii: RadiusScale,
    /// Delays before hover-driven affordances appear.
    pub timing: ThemeTiming,
    /// Focus ring configuration.
    pub focus_ring: FocusRingTheme,
    /// Button widget configuration.
    pub button: ButtonTheme,
    /// Text input widget configuration.
    pub text_input: TextInputTheme,
    /// Checkbox widget configuration.
    pub checkbox: CheckboxTheme,
    /// Slider widget configuration.
    pub slider: SliderTheme,
    /// Label widget configuration.
    pub label: LabelTheme,
    /// Panel widget configuration.
    pub panel: PanelTheme,
    /// List widget configuration.
    pub list: ListTheme,
    /// Menu widget configuration.
    pub menu: MenuTheme,
    /// Menu bar widget configuration.
    pub menu_bar: MenuBarTheme,
    /// Select (dropdown) widget configuration.
    pub select: SelectTheme,
    /// Scroll view widget configuration.
    pub scroll_view: ScrollViewTheme,
    /// Tabs widget configuration.
    pub tabs: TabsTheme,
    /// Toast notification configuration.
    pub toast: ToastTheme,
    /// Toggle/switch widget configuration.
    pub toggle: ToggleTheme,
    /// Radio group widget configuration.
    pub radio: RadioTheme,
    /// Progress bar/spinner widget configuration.
    pub progress: ProgressTheme,
    /// Split view widget configuration.
    pub split_view: SplitViewTheme,
    /// Table / data grid widget configuration.
    pub table: TableTheme,
    /// Touch text-selection handle configuration.
    pub selection_handles: HandleTheme,
    /// Touch text-selection magnifier configuration.
    pub selection_magnifier: MagnifierTheme,
    /// Badge and chip widget configuration.
    pub badge: BadgeTheme,
    /// Toolbar widget configuration.
    pub toolbar: ToolbarTheme,
    /// Breadcrumb navigation configuration.
    pub breadcrumb: BreadcrumbTheme,
    /// Segmented control widget configuration.
    pub segmented_control: SegmentedControlTheme,
    /// Status bar widget configuration.
    pub status_bar: StatusBarTheme,
    /// Tooltip widget configuration.
    pub tooltip: TooltipTheme,
    /// Popover panel configuration.
    pub popover: PopoverTheme,
    /// Keyboard shortcut display configuration.
    pub shortcut: ShortcutTheme,
    /// Drag-and-drop configuration.
    pub drag: DragTheme,
    /// Dialog widget configuration.
    pub dialog: DialogTheme,
    /// Markdown document rendering configuration.
    pub markdown: MarkdownTheme,
    /// Calendar and date-picker configuration.
    pub calendar: CalendarTheme,
    /// Context menu positioning and behavior configuration.
    pub context_menu: ContextMenuTheme,
    /// Icon button metrics (close, clear, disclosure).
    pub icon_button: IconButtonMetrics,
    /// Interaction feedback style.
    pub interaction_feedback: InteractionFeedback,
    /// Spacing density and minimum target size.
    pub density: Density,
    /// Control shape language.
    pub control_shape: ControlShape,
    /// Elevation/depth style.
    pub elevation_style: ElevationStyle,
    /// Scroll overscroll behavior.
    pub scroll_overscroll: ScrollOverscroll,
    /// Dialog button ordering.
    pub button_order: ButtonOrder,
    /// List separator style.
    pub separator_style: SeparatorStyle,
    /// Text field structural variant.
    pub text_field_variant: TextFieldVariant,
    /// Font weight conventions.
    pub type_scale: TypeScale,
    /// Animation personality.
    pub motion_profile: MotionProfile,
    /// Widget chrome icons. `None` until installed via
    /// [`with_widget_icons()`](Self::with_widget_icons).
    pub widget_icons: Option<crate::icons::WidgetIcons>,
}

impl Default for DefaultTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl DefaultTheme {
    /// Create a new default theme.
    ///
    /// Contemporary web design language: indigo accent, warm neutrals,
    /// shadow-based elevation (no glass — that's Frosted's identity).
    pub fn new() -> Self {
        let accent = Color::hex(0x4F46E5); // Indigo-600
        let accent_hover = Color::hex(0x4338CA); // Indigo-700
        let accent_pressed = Color::hex(0x3730A3); // Indigo-800
        let background = Color::hex(0xFAFAFA); // Off-white canvas
        let surface = Color::WHITE; // White cards on off-white
        let text = Color::hex(0x1E1E2E); // Warm near-black
        let text_secondary = Color::hex(0x64748B); // Slate-500
        let text_tertiary = Color::hex(0x768499); // Slate-450 (>= 3.5:1 on white)
        let border = Color::BLACK.with_alpha(0.12);
        let divider = Color::BLACK.with_alpha(0.06);
        let disabled_bg = Color::hex(0xE2E8F0); // Slate-200
        let disabled_text = Color::hex(0x768499);
        let hover_overlay = Color::BLACK.with_alpha(0.04);

        Self {
            colors: ThemeColors {
                primary: accent,
                secondary: text_secondary,
                background,
                surface,
                surface_elevated: Color::WHITE,
                text,
                text_secondary,
                text_tertiary,
                disabled: disabled_bg,
                error: Color::hex(0xDC2626),   // Red-600
                success: Color::hex(0x047857), // Emerald-700
                warning: Color::hex(0xB45309), // Amber-700
                border,
                divider,
                focus_ring: accent.with_alpha(0.85),
                selection: accent.with_alpha(0.25),
                hover_overlay,
                press_overlay: Color::BLACK.with_alpha(0.08),
                row_stripe: Color::BLACK.with_alpha(0.02),
            },
            spacing: SpacingScale::default(),
            radii: RadiusScale::default(),
            timing: ThemeTiming::default(),
            focus_ring: FocusRingTheme {
                color: accent.with_alpha(0.85),
                danger_color: Color::hex(0xDC2626).with_alpha(0.4),
                ..Default::default()
            },
            button: ButtonTheme {
                primary_background: Some(accent),
                primary_hover: Some(accent_hover),
                primary_pressed: Some(accent_pressed),
                primary_text: Some(Color::WHITE),
                secondary_background: Some(accent.with_alpha(0.05)),
                secondary_text: Some(accent),
                secondary_border: Some((1.0, border)),
                ghost_hover_background: Some(hover_overlay),
                disabled_background: Some(disabled_bg),
                disabled_text: Some(disabled_text),
                ..Default::default()
            },
            text_input: TextInputTheme {
                background: Some(Color::WHITE),
                border_color: Some(border),
                focus_border_color: Some(accent),
                text_color: Some(text),
                placeholder_color: Some(text_tertiary),
                selection_color: Some(accent.with_alpha(0.25)),
                cursor_color: Some(accent),
                ..Default::default()
            },
            checkbox: CheckboxTheme {
                unchecked_background: Some(Color::WHITE),
                unchecked_border: Some(text_secondary),
                checked_background: Some(accent),
                check_color: Some(Color::WHITE),
                hover_background: Some(hover_overlay),
                ..Default::default()
            },
            slider: SliderTheme {
                track_height: 4.0,
                track_radius: 2.0,
                track_background: Some(Color::BLACK.with_alpha(0.10)),
                track_fill: Some(accent),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 18.0,
                        color: Color::WHITE,
                        border_width: 1.0,
                        border_color: Color::BLACK.with_alpha(0.12),
                        shadow_softness: 4.0,
                        shadow_color: Color::BLACK.with_alpha(0.15),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: None,
                    pressed: Some(ThumbVisuals {
                        size: 20.0,
                        color: Color::WHITE,
                        border_width: 1.0,
                        border_color: Color::BLACK.with_alpha(0.15),
                        shadow_softness: 6.0,
                        shadow_color: Color::BLACK.with_alpha(0.20),
                        shadow_offset: [0.0, 2.0],
                        material: ThumbMaterial::Solid,
                    }),
                    disabled: Some(ThumbVisuals {
                        size: 18.0,
                        color: disabled_bg,
                        border_width: 1.0,
                        border_color: Color::BLACK.with_alpha(0.06),
                        shadow_softness: 2.0,
                        shadow_color: Color::BLACK.with_alpha(0.08),
                        shadow_offset: [0.0, 0.5],
                        material: ThumbMaterial::Solid,
                    }),
                    focused: None,
                },
                ..Default::default()
            },
            label: LabelTheme {
                color: Some(text),
                secondary_color: Some(text_secondary),
            },
            panel: PanelTheme {
                background: Some(Color::WHITE),
                border_color: Some(border),
                shadow: 8.0,
                shadow_color: Some(Color::BLACK.with_alpha(0.08)),
                glass_blur: 0.0, // Shadow-only elevation
                ..Default::default()
            },
            list: ListTheme {
                hover_background: Some(hover_overlay),
                selected_background: Some(accent),
                selected_text: Some(Color::WHITE),
                ..Default::default()
            },
            menu: MenuTheme {
                background: Some(Color::WHITE),
                border_color: Some(border),
                hover_background: Some(accent),
                selected_background: Some(accent),
                selected_text: Some(Color::WHITE),
                shortcut_color: Some(text_secondary),
                selected_shortcut_color: Some(Color::WHITE.with_alpha(0.7)),
                chevron_color: Some(text_secondary),
                selected_chevron_color: Some(Color::WHITE),
                separator_color: Some(divider),
                section_color: Some(text_secondary),
                ..Default::default()
            },
            menu_bar: MenuBarTheme {
                background: Some(Color::WHITE),
                border_color: Some(border),
                title_color: Some(text),
                active_background: Some(Color::BLACK.with_alpha(0.08)),
                active_text: Some(text),
                hover_background: Some(hover_overlay),
                ..Default::default()
            },
            select: SelectTheme {
                ..Default::default()
            },
            scroll_view: ScrollViewTheme {
                track_color: Some(Color::TRANSPARENT),
                thumb_color: Some(Color::BLACK.with_alpha(0.25)),
                thumb_hover_color: Some(Color::BLACK.with_alpha(0.40)),
                ..Default::default()
            },
            tabs: TabsTheme {
                indicator_color: Some(accent),
                active_text: Some(accent),
                inactive_text: Some(text_secondary),
                hover_background: Some(hover_overlay),
                border_bottom: Some((1.0, border)),
                ..Default::default()
            },
            toast: ToastTheme {
                background: Some(Color::WHITE),
                text_color: Some(text),
                shadow_color: Some(Color::BLACK.with_alpha(0.12)),
                ..Default::default()
            },
            toggle: ToggleTheme {
                on_color: Some(accent),
                off_color: Some(border),
                knob_color: Some(Color::WHITE),
                ..Default::default()
            },
            radio: RadioTheme {
                unchecked_border: Some(border),
                checked_border: Some(accent),
                dot_color: Some(accent),
                ..Default::default()
            },
            progress: ProgressTheme {
                track_color: Some(Color::BLACK.with_alpha(0.08)),
                fill_color: Some(accent),
                spinner_color: Some(accent),
                ..Default::default()
            },
            split_view: SplitViewTheme {
                divider_color: Some(divider),
                divider_hover_color: Some(accent.with_alpha(0.3)),
                divider_drag_color: Some(accent),
                handle_color: Some(text_tertiary),
                ..Default::default()
            },
            table: TableTheme {
                header_background: Some(background),
                header_text_color: Some(text_secondary),
                border_color: Some(divider),
                resize_handle_color: Some(accent.with_alpha(0.4)),
                sort_indicator_color: Some(text_secondary),
                ..Default::default()
            },
            selection_handles: HandleTheme::default(),
            selection_magnifier: MagnifierTheme::default(),
            badge: BadgeTheme::default(),
            toolbar: ToolbarTheme::default(),
            breadcrumb: BreadcrumbTheme::default(),
            segmented_control: SegmentedControlTheme::default(),
            status_bar: StatusBarTheme::default(),
            tooltip: TooltipTheme::default(),
            popover: PopoverTheme::default(),
            shortcut: ShortcutTheme::default(),
            drag: DragTheme::default(),
            dialog: DialogTheme::default(),
            markdown: MarkdownTheme::default(),
            calendar: CalendarTheme::default(),
            context_menu: ContextMenuTheme::default(),
            icon_button: IconButtonMetrics::default(),
            interaction_feedback: InteractionFeedback::default(),
            density: Density::default(),
            control_shape: ControlShape::default(),
            elevation_style: ElevationStyle::Shadow,
            scroll_overscroll: ScrollOverscroll::default(),
            button_order: ButtonOrder::default(),
            separator_style: SeparatorStyle::default(),
            text_field_variant: TextFieldVariant::default(),
            type_scale: TypeScale::default(),
            motion_profile: MotionProfile::default(),
            widget_icons: None,
        }
    }

    /// Sets pre-loaded widget icon textures on this theme.
    ///
    /// Once set, all widgets built with this theme will automatically
    /// use SVG-based icons instead of Unicode glyph fallbacks.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }

    /// Creates a DefaultTheme with a custom accent color.
    ///
    /// Propagates the accent to all accent-derived fields (button, checkbox,
    /// slider, tabs, menu, toggle, radio, progress, focus_ring, selection).
    pub fn with_accent(accent: Color) -> Self {
        let mut theme = Self::new();
        apply_accent_to(
            accent,
            false,
            &mut theme.colors,
            &mut theme.focus_ring,
            &mut theme.button,
            &mut theme.text_input,
            &mut theme.checkbox,
            &mut theme.slider,
            &mut theme.list,
            &mut theme.tabs,
            &mut theme.menu,
            &mut theme.toggle,
            &mut theme.radio,
            &mut theme.progress,
            &mut theme.split_view,
            &mut theme.table,
        );
        theme
    }
}

impl Theme for DefaultTheme {
    delegate_theme_fields!(self);

    fn selection_handles(&self) -> HandleTheme {
        self.selection_handles.clone()
    }

    fn selection_magnifier(&self) -> MagnifierTheme {
        self.selection_magnifier.clone()
    }

    fn context_menu(&self) -> ContextMenuTheme {
        self.context_menu.clone()
    }

    fn badge(&self) -> BadgeTheme {
        self.badge.clone()
    }

    fn toolbar(&self) -> ToolbarTheme {
        self.toolbar.clone()
    }

    fn breadcrumb(&self) -> BreadcrumbTheme {
        self.breadcrumb.clone()
    }

    fn segmented_control(&self) -> SegmentedControlTheme {
        self.segmented_control.clone()
    }

    fn status_bar(&self) -> StatusBarTheme {
        self.status_bar.clone()
    }

    fn tooltip_theme(&self) -> TooltipTheme {
        self.tooltip.clone()
    }

    fn popover_theme(&self) -> PopoverTheme {
        self.popover.clone()
    }

    fn shortcut(&self) -> ShortcutTheme {
        self.shortcut.clone()
    }

    fn drag(&self) -> DragTheme {
        self.drag.clone()
    }

    fn dialog(&self) -> DialogTheme {
        self.dialog.clone()
    }

    fn markdown(&self) -> MarkdownTheme {
        self.markdown.clone()
    }

    fn calendar(&self) -> CalendarTheme {
        self.calendar.clone()
    }

    fn interaction_feedback(&self) -> InteractionFeedback {
        self.interaction_feedback
    }

    fn density(&self) -> Density {
        self.density
    }

    fn control_shape(&self) -> ControlShape {
        self.control_shape
    }

    fn elevation_style(&self) -> ElevationStyle {
        self.elevation_style
    }

    fn scroll_overscroll(&self) -> ScrollOverscroll {
        self.scroll_overscroll
    }

    fn button_order(&self) -> ButtonOrder {
        self.button_order
    }

    fn separator_style(&self) -> SeparatorStyle {
        self.separator_style
    }

    fn text_field_variant(&self) -> TextFieldVariant {
        self.text_field_variant
    }

    fn type_scale(&self) -> TypeScale {
        self.type_scale
    }

    fn motion_profile(&self) -> MotionProfile {
        self.motion_profile
    }
}

impl_config_builders!(
    DefaultTheme,
    ThemeColors,
    ThemeTiming,
    ShadowPreset,
    IconButtonMetrics,
    ThumbVisuals,
    SurfaceLabel,
    SyntaxPalette,
    FocusRingTheme,
    ButtonTheme,
    TextInputTheme,
    CodeEditorTheme,
    HandleTheme,
    MagnifierTheme,
    CheckboxTheme,
    ToggleTheme,
    RadioTheme,
    ProgressTheme,
    SliderTheme,
    LabelTheme,
    PanelTheme,
    ListTheme,
    MenuTheme,
    ContextMenuTheme,
    MenuBarTheme,
    SelectTheme,
    TabsTheme,
    ToastTheme,
    ScrollViewTheme,
    SplitViewTheme,
    TableTheme,
    DragTheme,
    DialogTheme,
    MarkdownTheme,
    CalendarTheme,
    BadgeTheme,
    ToolbarTheme,
    StatusBarTheme,
    TooltipTheme,
    PopoverTheme,
    ShortcutTheme,
    BreadcrumbTheme,
    SegmentedControlTheme,
);

impl_config_builders!(@with_only ButtonSurface, SurfaceHighlight, Gloss);

/// Every built-in theme, for tests that must hold in each.
#[cfg(test)]
pub(crate) fn every_theme() -> Vec<(&'static str, Box<dyn Theme>)> {
    vec![
        ("Default", Box::new(DefaultTheme::new())),
        ("Frosted", Box::new(FrostedTheme::new())),
        ("Obsidian", Box::new(ObsidianTheme::new())),
        ("Aqua", Box::new(AquaTheme::new())),
        ("Aqua Graphite", Box::new(AquaTheme::graphite())),
        ("Glass Light", Box::new(GlassTheme::light())),
        ("Glass Dark", Box::new(GlassTheme::dark())),
        ("Ember", Box::new(EmberTheme::new())),
        ("Solstice", Box::new(SolsticeTheme::new())),
        ("Breeze", Box::new(BreezeTheme::new())),
        ("Breeze Dark", Box::new(BreezeTheme::dark())),
        ("Vista", Box::new(VistaTheme::new())),
        ("Vista Graphite", Box::new(VistaTheme::graphite())),
        ("Windows 11", Box::new(Win11Theme::new())),
        ("Windows 11 Dark", Box::new(Win11Theme::dark())),
        ("High Contrast", Box::new(HighContrastTheme::new())),
        ("High Contrast Dark", Box::new(HighContrastTheme::dark())),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{FontWeight, Transition};

    #[test]
    fn space_steps_scale_with_theme_density() {
        let mut theme = DefaultTheme::new();
        let base = theme.spacing().md;

        assert_eq!(
            theme.tokens().space(Space::Md),
            base,
            "density 1.0 is identity"
        );

        theme.density = theme.density.with(|d| d.scale = 0.5);
        assert_eq!(
            theme.tokens().space(Space::Md),
            base * 0.5,
            "a compact app tightens the space between controls, not only the controls"
        );

        // The escape hatch means exactly what it says at any density.
        assert_eq!(theme.tokens().space(Space::Px(6.0)), 6.0);
    }

    #[test]
    fn themes_that_declare_a_scale_differ_from_the_neutral_one() {
        // Each of these is traced to a published layout spec; if one silently
        // reverts to the shared default, its design language has been lost.
        let neutral = DefaultTheme::new();
        for themed in [
            Box::new(VistaTheme::new()) as Box<dyn Theme>,
            Box::new(AquaTheme::new()),
            Box::new(HighContrastTheme::new()),
            Box::new(HighContrastTheme::dark()),
        ] {
            assert_ne!(
                themed.tokens().space(Space::Md),
                neutral.tokens().space(Space::Md),
                "theme kept the neutral spacing scale"
            );
        }
    }

    #[test]
    fn default_theme_tokens_are_the_engine_defaults() {
        // A tree nobody installed tokens on resolves text as the default
        // theme would, so a test or tool that skips the runner still lays
        // bare text out the way the default theme renders it.
        assert_eq!(DefaultTheme::new().tokens(), DesignTokens::default());
    }

    #[test]
    fn motion_profile_transition_is_the_profile_spring() {
        assert_eq!(
            EmberTheme::new().motion_profile().transition(),
            Transition::spring(Duration::from_millis(350), 0.15)
        );
    }

    #[test]
    fn default_theme_colors_are_accessible() {
        let theme = DefaultTheme::new();

        let text = theme.colors.text;
        let bg = theme.colors.background;

        let text_lum = text.luminance();
        let bg_lum = bg.luminance();

        assert!(
            text_lum < 0.2,
            "Text luminance {} should be < 0.2",
            text_lum
        );
        assert!(
            bg_lum > 0.8,
            "Background luminance {} should be > 0.8",
            bg_lum
        );
    }

    #[test]
    fn light_dark_pair_inverts_colors() {
        let light = FrostedTheme::new();
        let dark = ObsidianTheme::new();

        let light_text_lum = light.colors().text.luminance();
        let dark_text_lum = dark.colors().text.luminance();
        let light_bg_lum = light.colors().background.luminance();
        let dark_bg_lum = dark.colors().background.luminance();

        assert!(
            light_text_lum < dark_text_lum,
            "Light text should be darker than dark theme text"
        );
        assert!(
            light_bg_lum > dark_bg_lum,
            "Light background should be lighter than dark theme background"
        );
    }

    // =========================================================================
    // InteractionStates tests
    // =========================================================================

    #[test]
    fn interaction_states_uniform_returns_idle_for_all() {
        let states = InteractionStates::uniform(42.0_f32);
        assert_eq!(*states.resolve(false, false, false, false), 42.0);
        assert_eq!(*states.resolve(true, false, false, false), 42.0);
        assert_eq!(*states.resolve(false, true, false, false), 42.0);
        assert_eq!(*states.resolve(false, false, true, false), 42.0);
        assert_eq!(*states.resolve(false, false, false, true), 42.0);
    }

    #[test]
    fn interaction_states_resolve_priority() {
        let states = InteractionStates {
            idle: 0.0_f32,
            hover: Some(1.0),
            pressed: Some(2.0),
            disabled: Some(3.0),
            focused: Some(4.0),
        };

        // Idle
        assert_eq!(*states.resolve(false, false, false, false), 0.0);
        // Hover
        assert_eq!(*states.resolve(true, false, false, false), 1.0);
        // Pressed beats hover
        assert_eq!(*states.resolve(true, true, false, false), 2.0);
        // Disabled beats everything
        assert_eq!(*states.resolve(true, true, true, false), 3.0);
        // Focused (when nothing else)
        assert_eq!(*states.resolve(false, false, false, true), 4.0);
        // Hover beats focused
        assert_eq!(*states.resolve(true, false, false, true), 1.0);
    }

    #[test]
    fn interaction_states_fallback_to_idle() {
        let states = InteractionStates {
            idle: 0.0_f32,
            hover: None,
            pressed: Some(2.0),
            disabled: None,
            focused: None,
        };

        // Hover falls back to idle
        assert_eq!(*states.resolve(true, false, false, false), 0.0);
        // Pressed uses its value
        assert_eq!(*states.resolve(false, true, false, false), 2.0);
        // Disabled falls back to idle
        assert_eq!(*states.resolve(false, false, true, false), 0.0);
    }

    // =========================================================================
    // ThumbVisuals tests
    // =========================================================================

    #[test]
    fn thumb_visuals_solid_defaults() {
        let thumb = ThumbVisuals::solid(20.0, Color::WHITE);
        assert_eq!(thumb.size, 20.0);
        assert_eq!(thumb.material, ThumbMaterial::Solid);
        assert!(thumb.shadow_softness > 0.0);
    }

    #[test]
    fn thumb_visuals_glass_constructor() {
        let thumb = ThumbVisuals::glass(26.0, 10.0, Color::srgba(1.0, 1.0, 1.0, 0.3));
        assert_eq!(thumb.size, 26.0);
        assert!(
            matches!(thumb.material, ThumbMaterial::Glass { blur_radius, .. } if blur_radius == 10.0)
        );
    }

    #[test]
    fn slider_theme_default_has_solid_thumb() {
        let theme = SliderTheme::default();
        assert_eq!(theme.thumb.idle.material, ThumbMaterial::Solid);
        assert!(theme.thumb.hover.is_none());
        assert!(theme.thumb.pressed.is_none());
    }

    #[test]
    fn slider_theme_glass_on_press() {
        // Demonstrate glass-on-press configuration: thumb grows and becomes glass on press
        let idle = ThumbVisuals::solid(20.0, Color::WHITE);
        let pressed = ThumbVisuals::glass(26.0, 10.0, Color::srgba(1.0, 1.0, 1.0, 0.3));

        let theme = SliderTheme {
            thumb: InteractionStates {
                idle,
                hover: None,
                pressed: Some(pressed),
                disabled: None,
                focused: None,
            },
            ..Default::default()
        };

        // Idle: solid, 20px
        let idle_vis = theme.thumb.resolve(false, false, false, false);
        assert_eq!(idle_vis.size, 20.0);
        assert_eq!(idle_vis.material, ThumbMaterial::Solid);

        // Pressed: glass, 26px
        let pressed_vis = theme.thumb.resolve(false, true, false, false);
        assert_eq!(pressed_vis.size, 26.0);
        assert!(matches!(pressed_vis.material, ThumbMaterial::Glass { .. }));
    }

    // =========================================================================
    // ThemeContext tests
    // =========================================================================

    #[test]
    fn theme_context_creates_with_theme() {
        let ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
        let theme = ctx.get();
        // Frosted theme background is light
        let bg = theme.colors().background;
        assert!(
            bg.luminance() > 0.5,
            "Frosted theme should have light background"
        );
    }

    #[test]
    fn theme_context_switches_theme() {
        let ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());

        // Start with light
        let light_bg = ctx.get().colors().background;

        // Switch to dark
        ctx.set(ObsidianTheme::new());
        let dark_bg = ctx.get().colors().background;

        let light_lum = light_bg.luminance();
        let dark_lum = dark_bg.luminance();

        assert!(
            light_lum > dark_lum,
            "Light bg should be brighter than dark bg"
        );
    }

    #[test]
    fn theme_context_clone_shares_state() {
        let ctx1 = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
        let ctx2 = ctx1.clone();

        // Switch via ctx1
        ctx1.set(ObsidianTheme::new());

        // ctx2 should see the change
        let bg = ctx2.get().colors().background;
        assert!(
            bg.luminance() < 0.5,
            "Cloned context should see the dark theme"
        );
    }

    #[test]
    fn theme_context_get_untracked() {
        let ctx = ThemeContext::new(DefaultTheme::new(), ObsidianTheme::new());
        // get_untracked should return the same value as get
        let tracked = ctx.get();
        let untracked = ctx.get_untracked();
        // Both should refer to the same theme (same colors)
        assert_eq!(
            tracked.colors().primary.linear_r(),
            untracked.colors().primary.linear_r()
        );
    }

    #[test]
    fn theme_context_set_rc() {
        let ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
        let dark: Rc<dyn Theme> = Rc::new(ObsidianTheme::new());
        ctx.set_rc(dark);

        let bg = ctx.get().colors().background;
        assert!(
            bg.luminance() < 0.5,
            "Should have switched to dark theme via set_rc"
        );
    }

    #[test]
    fn theme_context_debug() {
        let ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
        let debug = format!("{:?}", ctx);
        assert!(debug.contains("ThemeContext"));
    }

    #[test]
    fn theme_context_works_with_widgets() {
        // Demonstrate the ergonomics of using ThemeContext with widget builders
        let ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
        let theme = ctx.get();

        // Widget builders accept &dyn Theme, Rc<dyn Theme> derefs to &dyn Theme
        let btn_theme: &dyn Theme = &*theme;
        let _colors = btn_theme.colors();

        // Switch and rebuild
        ctx.set(ObsidianTheme::new());
        let theme = ctx.get();
        let _colors = theme.colors();
    }

    #[test]
    fn system_font_family_returns_nonempty() {
        let family = system_font_family();
        assert!(
            !family.is_empty(),
            "system_font_family() should not be empty"
        );
    }

    #[test]
    fn system_font_family_is_inter() {
        assert_eq!(
            system_font_family(),
            "Inter",
            "system_font_family() should return Inter (bundled on all platforms)"
        );
    }

    #[test]
    fn default_theme_font_family() {
        let theme = DefaultTheme::new();
        assert_eq!(
            theme.font_family(),
            system_font_family(),
            "DefaultTheme should use system_font_family()"
        );
    }

    #[test]
    fn frosted_theme_font_family() {
        let theme = FrostedTheme::new();
        assert_eq!(
            theme.font_family(),
            system_font_family(),
            "FrostedTheme should use system_font_family()"
        );
    }

    #[test]
    fn obsidian_theme_font_family() {
        let theme = ObsidianTheme::new();
        assert_eq!(
            theme.font_family(),
            system_font_family(),
            "ObsidianTheme should use system_font_family()"
        );
    }

    // =========================================================================
    // tonal_surface tests
    // =========================================================================

    #[test]
    fn tonal_surface_zero_elevation_returns_surface() {
        let surface = Color::WHITE;
        let tint = Color::srgb(0.0, 0.0, 1.0);
        let result = tonal_surface(surface, tint, 0.0);
        assert!((result.linear_r() - surface.linear_r()).abs() < f32::EPSILON);
        assert!((result.linear_g() - surface.linear_g()).abs() < f32::EPSILON);
        assert!((result.linear_b() - surface.linear_b()).abs() < f32::EPSILON);
    }

    #[test]
    fn tonal_surface_negative_elevation_returns_surface() {
        let surface = Color::WHITE;
        let tint = Color::srgb(0.0, 0.0, 1.0);
        let result = tonal_surface(surface, tint, -5.0);
        assert!((result.linear_r() - surface.linear_r()).abs() < f32::EPSILON);
    }

    /// Shading works on the bytes a colour picker shows: 90% of a swatch is
    /// 90% of each of its sRGB bytes, and a quarter of the way from white to
    /// black is the byte a quarter of the way between. Reading `Color`'s
    /// linear fields as sRGB gives neither.
    #[test]
    fn shades_work_on_srgb_bytes() {
        let swatch = Color::rgb(200, 100, 50);
        assert_eq!(scale_srgb(swatch, 0.9).to_rgba8(), [180, 90, 45, 255]);
        assert_eq!(scale_srgb(swatch, 2.0).to_rgba8(), [255, 200, 100, 255]);
        let quarter = mix_srgb(Color::rgb(255, 255, 255), Color::rgb(0, 0, 0), 0.25);
        assert_eq!(quarter.to_rgba8(), [191, 191, 191, 255]);
        let faint = Color::rgba(200, 100, 50, 128);
        assert_eq!(
            scale_srgb(faint, 0.5).alpha(),
            faint.alpha(),
            "alpha is kept"
        );
        assert_eq!(
            mix_srgb(faint, Color::BLACK, 0.5).alpha(),
            faint.alpha(),
            "alpha is kept"
        );
    }

    #[test]
    fn tonal_surface_positive_elevation_tints() {
        let surface = Color::WHITE;
        let tint = Color::srgb(0.0, 0.0, 1.0);
        let result = tonal_surface(surface, tint, 6.0);
        // At 6dp, alpha ≈ 10.8% → blue channel should increase, red/green decrease
        assert!(
            result.linear_r() < surface.linear_r(),
            "Red should decrease from white"
        );
        assert!(result.linear_b() > 0.9, "Blue should stay high");
    }

    #[test]
    fn tonal_surface_higher_elevation_more_tint() {
        let surface = Color::WHITE;
        let tint = Color::srgb(0.0, 0.0, 1.0);
        let low = tonal_surface(surface, tint, 1.0);
        let high = tonal_surface(surface, tint, 24.0);
        // Higher elevation = more tint = lower red
        assert!(
            high.linear_r() < low.linear_r(),
            "Higher elevation should have more tint"
        );
    }

    // =========================================================================
    // Theme Revamp §11 — Testing Strategy
    // =========================================================================

    /// Hue angle (0–360) from a Color.
    fn hue_angle(c: Color) -> f32 {
        let max = c.linear_r().max(c.linear_g()).max(c.linear_b());
        let min = c.linear_r().min(c.linear_g()).min(c.linear_b());
        let delta = max - min;
        if delta < 0.001 {
            return 0.0; // achromatic
        }
        let hue = if (max - c.linear_r()).abs() < 0.001 {
            60.0 * (((c.linear_g() - c.linear_b()) / delta) % 6.0)
        } else if (max - c.linear_g()).abs() < 0.001 {
            60.0 * (((c.linear_b() - c.linear_r()) / delta) + 2.0)
        } else {
            60.0 * (((c.linear_r() - c.linear_g()) / delta) + 4.0)
        };
        if hue < 0.0 { hue + 360.0 } else { hue }
    }

    /// Check if two hue angles are within tolerance degrees.
    fn hues_match(h1: f32, h2: f32, tolerance: f32) -> bool {
        let diff = (h1 - h2).abs();
        diff <= tolerance || (360.0 - diff) <= tolerance
    }

    fn all_themes() -> Vec<(&'static str, Box<dyn Theme>)> {
        vec![
            ("Default", Box::new(DefaultTheme::new())),
            ("Frosted", Box::new(FrostedTheme::new())),
            ("Obsidian", Box::new(ObsidianTheme::new())),
            ("Ember", Box::new(EmberTheme::new())),
            ("Solstice", Box::new(SolsticeTheme::new())),
            ("Breeze", Box::new(BreezeTheme::new())),
            ("Breeze-Dark", Box::new(BreezeTheme::dark())),
            ("Win11", Box::new(Win11Theme::new())),
            ("Win11-Dark", Box::new(Win11Theme::dark())),
        ]
    }

    // --- WCAG Contrast Tests ---

    #[test]
    fn wcag_contrast_text_on_background() {
        for (name, theme) in all_themes() {
            let c = theme.colors();
            let ratio = contrast_ratio(c.text, c.background);
            assert!(
                ratio >= 4.5,
                "{name}: text/background contrast {ratio:.1} < 4.5"
            );
        }
    }

    #[test]
    fn wcag_contrast_text_on_surface() {
        for (name, theme) in all_themes() {
            let c = theme.colors();
            let ratio = contrast_ratio(c.text, c.surface);
            assert!(
                ratio >= 4.5,
                "{name}: text/surface contrast {ratio:.1} < 4.5"
            );
        }
    }

    #[test]
    fn wcag_contrast_secondary_on_surface() {
        for (name, theme) in all_themes() {
            let c = theme.colors();
            let ratio = contrast_ratio(c.text_secondary, c.surface);
            assert!(
                ratio >= 3.0,
                "{name}: text_secondary/surface contrast {ratio:.1} < 3.0"
            );
        }
    }

    #[test]
    fn wcag_contrast_tertiary_on_surface() {
        // Tertiary text (placeholders, hints) — WCAG has no strict requirement
        // for "incidental" text. Using 2.0:1 as a practical readability floor.
        for (name, theme) in all_themes() {
            let c = theme.colors();
            let ratio = contrast_ratio(c.text_tertiary, c.surface);
            assert!(
                ratio >= 2.0,
                "{name}: text_tertiary/surface contrast {ratio:.1} < 2.0"
            );
        }
    }

    #[test]
    fn wcag_audit_original_builtin_themes() {
        // Original Lumina themes (excluding OS replicas Aqua/Vista/Breeze).
        let themes: Vec<(&str, Box<dyn Theme>)> = vec![
            ("Default", Box::new(DefaultTheme::new())),
            ("Frosted", Box::new(FrostedTheme::new())),
            ("Obsidian", Box::new(ObsidianTheme::new())),
            ("Glass-Light", Box::new(GlassTheme::light())),
            ("Glass-Dark", Box::new(GlassTheme::dark())),
            ("Ember", Box::new(EmberTheme::new())),
            ("Solstice", Box::new(SolsticeTheme::new())),
        ];
        for (name, theme) in themes {
            let c = theme.colors();
            let surface = if c.surface.alpha() < 0.9999 {
                composite_over(c.surface, c.background)
            } else {
                c.surface
            };
            assert!(
                contrast_ratio(c.text, surface) >= 4.5,
                "{name}: text/surface"
            );
            assert!(
                contrast_ratio(c.text_secondary, surface) >= 4.5,
                "{name}: text_secondary/surface"
            );
            assert!(
                contrast_ratio(c.text_tertiary, surface) >= 3.0,
                "{name}: text_tertiary/surface"
            );
            assert!(
                contrast_ratio(theme.focus_ring().color, surface) >= 3.0,
                "{name}: focus_ring/surface"
            );
            let btn_bg = theme.button().primary_background.unwrap_or(c.primary);
            let btn_fg = theme
                .button()
                .primary_text
                .unwrap_or_else(|| best_ink(btn_bg));
            assert!(
                contrast_ratio(btn_fg, btn_bg) >= 4.5,
                "{name}: primary button ink"
            );
            let sel_bg = theme.list().selected_background.unwrap_or(c.primary);
            let sel_fg = theme
                .list()
                .selected_text
                .unwrap_or_else(|| best_ink(sel_bg));
            assert!(
                contrast_ratio(sel_fg, sel_bg) >= 4.5,
                "{name}: list selected ink"
            );
            assert!(
                contrast_ratio(c.error, surface) >= 4.5,
                "{name}: error/surface"
            );
            assert!(
                contrast_ratio(c.success, surface) >= 4.5,
                "{name}: success/surface"
            );
            assert!(
                contrast_ratio(c.warning, surface) >= 4.5,
                "{name}: warning/surface"
            );
            let tg = theme.toggle();
            let on_bg = tg.on_color.unwrap_or(c.primary);
            let on_knob = tg.on_knob_color.or(tg.knob_color).unwrap_or(Color::WHITE);
            assert!(
                contrast_ratio(on_knob, on_bg) >= 3.0,
                "{name}: toggle on-knob contrast"
            );
        }
    }

    // --- Accent Derivation Hue Tests ---

    #[test]
    fn accent_derivation_hue_consistency() {
        for (name, theme) in all_themes() {
            let c = theme.colors();
            let primary_hue = hue_angle(c.primary);

            // focus_ring has same RGB channels as primary (just with alpha)
            let focus_hue = hue_angle(Color::linear_rgb(
                c.focus_ring.linear_r(),
                c.focus_ring.linear_g(),
                c.focus_ring.linear_b(),
            ));
            assert!(
                hues_match(primary_hue, focus_hue, 5.0),
                "{name}: primary hue {primary_hue:.1} vs focus_ring hue {focus_hue:.1}"
            );

            // selection has same RGB channels as primary (just with alpha)
            let sel_hue = hue_angle(Color::linear_rgb(
                c.selection.linear_r(),
                c.selection.linear_g(),
                c.selection.linear_b(),
            ));
            assert!(
                hues_match(primary_hue, sel_hue, 5.0),
                "{name}: primary hue {primary_hue:.1} vs selection hue {sel_hue:.1}"
            );
        }
    }

    // --- Metric Equality Tests ---

    #[test]
    fn all_themes_share_button_metrics() {
        let d = DefaultTheme::new();
        let f = FrostedTheme::new();
        let o = ObsidianTheme::new();

        assert_eq!(d.button().corner_radius, f.button().corner_radius);
        assert_eq!(f.button().corner_radius, o.button().corner_radius);
        assert_eq!(d.button().height, f.button().height);
        assert_eq!(f.button().height, o.button().height);
        assert_eq!(d.button().padding_horizontal, f.button().padding_horizontal);
        assert_eq!(d.button().text, f.button().text);
    }

    #[test]
    fn all_themes_share_text_input_metrics() {
        let d = DefaultTheme::new();
        let f = FrostedTheme::new();
        let o = ObsidianTheme::new();

        assert_eq!(d.text_input().corner_radius, f.text_input().corner_radius);
        assert_eq!(f.text_input().corner_radius, o.text_input().corner_radius);
        assert_eq!(d.text_input().height, f.text_input().height);
        assert_eq!(f.text_input().height, o.text_input().height);
    }

    #[test]
    fn all_themes_share_panel_metrics() {
        let d = DefaultTheme::new();
        let f = FrostedTheme::new();
        let o = ObsidianTheme::new();

        assert_eq!(d.panel().corner_radius, f.panel().corner_radius);
        assert_eq!(f.panel().corner_radius, o.panel().corner_radius);
        assert_eq!(d.panel().padding, f.panel().padding);
        assert_eq!(d.panel().gap, f.panel().gap);
        assert_eq!(d.panel().border_width, f.panel().border_width);
    }

    #[test]
    fn all_themes_share_menu_metrics() {
        let d = DefaultTheme::new();
        let f = FrostedTheme::new();
        let o = ObsidianTheme::new();

        assert_eq!(d.menu().corner_radius, f.menu().corner_radius);
        assert_eq!(f.menu().corner_radius, o.menu().corner_radius);
        assert_eq!(d.menu().item_height, f.menu().item_height);
        assert_eq!(f.menu().item_height, o.menu().item_height);
        assert_eq!(d.menu().min_width, f.menu().min_width);
    }

    #[test]
    fn neutral_themes_share_the_ramp() {
        let d = DefaultTheme::new();
        let f = FrostedTheme::new();
        let o = ObsidianTheme::new();

        assert_eq!(d.type_scale().ramp, TypeRamp::neutral());
        assert_eq!(f.type_scale().ramp, TypeRamp::neutral());
        assert_eq!(o.type_scale().ramp, TypeRamp::neutral());
    }

    // --- Type Ramp Tests ---

    fn density_with(text: TextDensity) -> Density {
        Density::build(|d| d.text = text)
    }

    #[test]
    fn theme_text_style_applies_the_theme_density() {
        let mut theme = DefaultTheme::new();
        theme.density = density_with(TextDensity::Compact);
        assert_eq!(theme.text_style(TextTier::Body).size, 13.0);
        assert_eq!(theme.text_style(TextTier::Title).size, 22.0);
    }

    #[test]
    fn platform_ramps_shape_the_whole_run() {
        let vista = VistaTheme::new();
        assert_eq!(vista.text_style(TextTier::Control).size, 12.0);
        assert_eq!(vista.text_style(TextTier::Body).size, 12.0);
        assert_eq!(vista.text_style(TextTier::Title).size, 20.0);

        let aqua = AquaTheme::new();
        assert_eq!(aqua.text_style(TextTier::Control).size, 13.0);
        assert_eq!(aqua.text_style(TextTier::Body).size, 13.0);
        assert_eq!(aqua.text_style(TextTier::Title).size, 22.0);
        assert_eq!(aqua.text_style(TextTier::Footnote).size, 10.0);

        let solstice = SolsticeTheme::new();
        assert_eq!(solstice.text_style(TextTier::Control).size, 13.0);
        assert_eq!(solstice.text_style(TextTier::Callout).size, 12.0);
        assert_eq!(solstice.text_style(TextTier::Footnote).size, 10.0);
        assert_eq!(solstice.text_style(TextTier::Title).letter_spacing, -0.5);

        let ember = EmberTheme::new();
        assert_eq!(ember.text_style(TextTier::Body).weight, FontWeight::Medium);
        assert!((ember.text_style(TextTier::Body).line_height - 14.0 * 1.45).abs() < 1e-4);

        let breeze = BreezeTheme::new();
        assert_eq!(breeze.text_style(TextTier::Control).size, 13.0);
        assert_eq!(breeze.text_style(TextTier::Body).size, 13.0);
        assert_eq!(breeze.text_style(TextTier::Title).size, 21.0);
    }

    #[test]
    fn every_theme_ramp_descends_and_stays_legible() {
        let themes: Vec<(&str, Box<dyn Theme>)> = vec![
            ("default", Box::new(DefaultTheme::new())),
            ("frosted", Box::new(FrostedTheme::new())),
            ("obsidian", Box::new(ObsidianTheme::new())),
            ("glass-light", Box::new(GlassTheme::light())),
            ("glass-dark", Box::new(GlassTheme::dark())),
            ("high-contrast", Box::new(HighContrastTheme::new())),
            ("high-contrast-dark", Box::new(HighContrastTheme::dark())),
            ("aqua", Box::new(AquaTheme::new())),
            ("vista", Box::new(VistaTheme::new())),
            ("win11", Box::new(Win11Theme::new())),
            ("win11-dark", Box::new(Win11Theme::dark())),
            ("breeze", Box::new(BreezeTheme::new())),
            ("breeze-dark", Box::new(BreezeTheme::dark())),
            ("adwaita", Box::new(AdwaitaTheme::new())),
            ("adwaita-dark", Box::new(AdwaitaTheme::dark())),
            ("ember", Box::new(EmberTheme::new())),
            ("solstice", Box::new(SolsticeTheme::new())),
        ];
        for (name, theme) in &themes {
            let ramp = theme.type_scale().ramp;
            for pair in TextTier::ALL.windows(2) {
                assert!(
                    ramp[pair[0]].size >= ramp[pair[1]].size,
                    "{name}: {:?} below {:?}",
                    pair[0],
                    pair[1]
                );
            }
            assert!(ramp[TextTier::Footnote].size >= 10.0, "{name}");
            assert_eq!(ramp[TextTier::Footnote].density_step, 0.0, "{name}");
        }
    }

    #[test]
    fn all_themes_share_radii() {
        let d = DefaultTheme::new();
        let f = FrostedTheme::new();
        let o = ObsidianTheme::new();

        assert_eq!(d.radii().sm, f.radii().sm);
        assert_eq!(f.radii().sm, o.radii().sm);
        assert_eq!(d.radii().md, f.radii().md);
        assert_eq!(d.radii().lg, f.radii().lg);
        assert_eq!(d.radii().xl, f.radii().xl);
    }

    #[test]
    fn all_themes_share_spacing() {
        let d = DefaultTheme::new();
        let f = FrostedTheme::new();
        let o = ObsidianTheme::new();

        assert_eq!(d.spacing().xs, f.spacing().xs);
        assert_eq!(f.spacing().xs, o.spacing().xs);
        assert_eq!(d.spacing().md, f.spacing().md);
        assert_eq!(d.spacing().lg, f.spacing().lg);
        assert_eq!(d.spacing().xl, f.spacing().xl);
    }

    // --- Dark Mode Completeness Tests ---

    #[test]
    fn dark_themes_have_appropriate_luminance() {
        for (name, theme) in [
            ("Obsidian", Box::new(ObsidianTheme::new()) as Box<dyn Theme>),
            ("Ember", Box::new(EmberTheme::new())),
            ("Solstice", Box::new(SolsticeTheme::new())),
            ("Adwaita Dark", Box::new(AdwaitaTheme::dark())),
        ] {
            let c = theme.colors();

            let bg_lum = c.background.luminance();
            assert!(
                bg_lum < 0.2,
                "{name}: dark background luminance {bg_lum:.3}"
            );

            let text_lum = c.text.luminance();
            assert!(text_lum > 0.7, "{name}: dark text luminance {text_lum:.3}");

            let surface_lum = c.surface.luminance();
            assert!(
                surface_lum > bg_lum,
                "{name}: surface should be lighter than background"
            );

            let elevated_lum = c.surface_elevated.luminance();
            assert!(
                elevated_lum > surface_lum,
                "{name}: elevated should be lighter than surface"
            );

            let primary_contrast = contrast_ratio(c.primary, c.background);
            assert!(
                primary_contrast >= 3.0,
                "{name}: primary/background contrast {primary_contrast:.1}"
            );
        }
    }

    // =========================================================================
    // Ambient ThemeContext tests
    // =========================================================================

    #[test]
    fn from_boxed_creates_working_context() {
        let boxed_light: Box<dyn Theme> = Box::new(FrostedTheme::new());
        let boxed_dark: Box<dyn Theme> = Box::new(ObsidianTheme::new());
        let ctx = ThemeContext::from_boxed(boxed_light, boxed_dark);
        let theme = ctx.get();
        let bg_lum = theme.colors().background.luminance();
        assert!(bg_lum > 0.5, "light, with no preference followed");
    }

    #[test]
    fn current_theme_returns_frosted_by_default() {
        // Clear any ambient theme that a prior test may have set
        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);

        let theme = ThemeContext::current_theme();
        // FrostedTheme has a light background
        let bg_lum = theme.colors().background.luminance();
        assert!(
            bg_lum > 0.5,
            "Default current_theme should be light (Frosted), got lum={bg_lum}"
        );
    }

    #[test]
    fn set_current_then_current_theme_returns_it() {
        let ctx = ThemeContext::new(ObsidianTheme::new(), ObsidianTheme::new());
        ThemeContext::set_current(ctx);

        let theme = ThemeContext::current_theme();
        let bg_lum = theme.colors().background.luminance();
        assert!(
            bg_lum < 0.3,
            "After set_current(Obsidian), current_theme should be dark"
        );

        // Clean up so other tests aren't affected
        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    #[test]
    fn set_current_overrides_previous() {
        ThemeContext::set_current(ThemeContext::new(
            ObsidianTheme::new(),
            ObsidianTheme::new(),
        ));
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));

        let theme = ThemeContext::current_theme();
        let bg_lum = theme.colors().background.luminance();
        assert!(bg_lum > 0.5, "Second set_current should override the first");

        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    #[test]
    fn set_current_notifies_effect_reading_current_theme() {
        ThemeContext::set_current(ThemeContext::new(
            ObsidianTheme::new(),
            ObsidianTheme::new(),
        ));

        let observed = Rc::new(RefCell::new(Vec::new()));
        let observed_clone = observed.clone();
        let _effect = lumina::Effect::new(move || {
            let bg_lum = ThemeContext::current_theme()
                .colors()
                .background
                .luminance();
            observed_clone.borrow_mut().push(bg_lum);
        });

        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));

        let lums = observed.borrow();
        assert_eq!(lums.len(), 2, "set_current must re-run observers");
        assert!(lums[0] < 0.3, "initial ambient theme should be dark");
        assert!(lums[1] > 0.5, "updated ambient theme should be light");

        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    #[test]
    fn ambient_ctx_set_notifies_effect_reading_current_theme() {
        let ctx = ThemeContext::new(FrostedTheme::new(), FrostedTheme::new());
        ThemeContext::set_current(ctx.clone());

        let observed = Rc::new(RefCell::new(Vec::new()));
        let observed_clone = observed.clone();
        let _effect = lumina::Effect::new(move || {
            let bg_lum = ThemeContext::current_theme()
                .colors()
                .background
                .luminance();
            observed_clone.borrow_mut().push(bg_lum);
        });

        ctx.set(ObsidianTheme::new());

        let lums = observed.borrow();
        assert_eq!(
            lums.len(),
            2,
            "ctx.set on ambient context must re-run observers"
        );
        assert!(lums[0] > 0.5, "initial ambient theme should be light");
        assert!(
            lums[1] < 0.3,
            "after ctx.set(Obsidian), ambient theme should be dark"
        );

        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    #[test]
    fn current_theme_untracked_does_not_subscribe_effect() {
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));

        let runs = Rc::new(std::cell::Cell::new(0usize));
        let runs_clone = runs.clone();
        let _effect = lumina::Effect::new(move || {
            let _ = ThemeContext::current_theme_untracked();
            runs_clone.set(runs_clone.get() + 1);
        });

        ThemeContext::set_current(ThemeContext::new(
            ObsidianTheme::new(),
            ObsidianTheme::new(),
        ));
        assert_eq!(
            runs.get(),
            1,
            "current_theme_untracked must not subscribe to set_current"
        );

        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    // =========================================================================
    // Theme pair tests
    // =========================================================================

    #[test]
    fn current_dark_returns_obsidian_by_default() {
        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);

        let dark = ThemeContext::current_dark();
        let bg_lum = dark.colors().background.luminance();
        assert!(
            bg_lum < 0.3,
            "Default current_dark should be Obsidian, got lum={bg_lum}"
        );
    }

    #[test]
    fn current_light_returns_frosted_by_default() {
        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);

        let light = ThemeContext::current_light();
        let bg_lum = light.colors().background.luminance();
        assert!(
            bg_lum > 0.5,
            "Default current_light should be Frosted, got lum={bg_lum}"
        );
    }

    #[test]
    fn current_dark_resolves_from_ambient_pair() {
        // Register Frosted/Ember pair — Ember is NOT the default dark (Obsidian),
        // so we can verify the pair is respected.
        let ctx = ThemeContext::new(FrostedTheme::new(), EmberTheme::new());
        ThemeContext::set_current(ctx);

        let dark = ThemeContext::current_dark();
        let dark_colors = dark.colors();
        let ember = EmberTheme::new();
        let ember_colors = ember.colors();

        assert!(
            (dark_colors.primary.linear_r() - ember_colors.primary.linear_r()).abs() < 0.01,
            "current_dark should return the registered dark theme (Ember), not ObsidianTheme. \
             Got primary.r={}, expected={}",
            dark_colors.primary.linear_r(),
            ember_colors.primary.linear_r(),
        );

        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    #[test]
    fn current_light_resolves_from_ambient_pair() {
        // Register DefaultTheme as the light variant
        let ctx = ThemeContext::new(DefaultTheme::new(), ObsidianTheme::new());
        ThemeContext::set_current(ctx);

        let light = ThemeContext::current_light();
        let light_colors = light.colors();
        let default_theme = DefaultTheme::new();
        let default_colors = default_theme.colors();

        assert!(
            (light_colors.primary.linear_r() - default_colors.primary.linear_r()).abs() < 0.01,
            "current_light should return the registered light theme (DefaultTheme), not FrostedTheme",
        );

        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    // =========================================================================
    // Following the user's preferences
    // =========================================================================

    use crate::preferences::FollowedPreferences;

    fn preferring(color_scheme: ColorScheme, contrast: ContrastPreference) -> FollowedPreferences {
        FollowedPreferences::new(
            SystemPreferences::new()
                .with_color_scheme(color_scheme)
                .with_contrast(contrast),
        )
    }

    /// Whether `theme` is the theme `expected` builds: two themes of this
    /// crate never share an accent and a page.
    fn is_theme(theme: &Rc<dyn Theme>, expected: &dyn Theme) -> bool {
        let (a, b) = (theme.colors(), expected.colors());
        a.primary == b.primary && a.background == b.background && a.text == b.text
    }

    #[test]
    fn a_pair_follows_the_colour_scheme() {
        let ctx = ThemeContext::new(FrostedTheme::new(), EmberTheme::new());
        assert!(
            is_theme(&ctx.get(), &FrostedTheme::new()),
            "light until a renderer says otherwise"
        );

        {
            let _dark = preferring(ColorScheme::Dark, ContrastPreference::NoPreference);
            assert!(
                is_theme(&ctx.get(), &EmberTheme::new()),
                "the context's own dark theme, not the default pair's"
            );
            assert!(is_theme(&ctx.get_untracked(), &EmberTheme::new()));
        }

        assert!(
            is_theme(&ctx.get(), &FrostedTheme::new()),
            "and back with the scheme"
        );
    }

    /// A context made after the preferences were followed is in step at
    /// once: nothing has to tell it.
    #[test]
    fn a_context_is_in_step_from_the_moment_it_is_made() {
        let _dark = preferring(ColorScheme::Dark, ContrastPreference::More);
        assert!(is_theme(
            &ThemeContext::system().get(),
            &HighContrastTheme::dark()
        ));
        assert!(is_theme(
            &ThemeContext::new(FrostedTheme::new(), EmberTheme::new()).get(),
            &EmberTheme::new()
        ));
    }

    #[test]
    fn the_system_context_follows_scheme_and_contrast() {
        let ctx = ThemeContext::system();
        for (scheme, contrast, expected) in [
            (
                ColorScheme::Light,
                ContrastPreference::NoPreference,
                Box::new(FrostedTheme::new()) as Box<dyn Theme>,
            ),
            (
                ColorScheme::Dark,
                ContrastPreference::NoPreference,
                Box::new(ObsidianTheme::new()),
            ),
            (
                ColorScheme::Light,
                ContrastPreference::More,
                Box::new(HighContrastTheme::new()),
            ),
            (
                ColorScheme::Dark,
                ContrastPreference::More,
                Box::new(HighContrastTheme::dark()),
            ),
            // No theme is built for less contrast: the design's own.
            (
                ColorScheme::Dark,
                ContrastPreference::Less,
                Box::new(ObsidianTheme::new()),
            ),
        ] {
            let _followed = preferring(scheme, contrast);
            assert!(
                is_theme(&ctx.get(), &*expected),
                "{scheme} with contrast {contrast}"
            );
        }
    }

    /// An app that brought its own themes and no high-contrast ones keeps
    /// them: lumina-ui does not swap another design in over the app's.
    #[test]
    fn a_pair_without_high_contrast_themes_keeps_its_own_under_more_contrast() {
        let ctx = ThemeContext::new(SolsticeTheme::new(), EmberTheme::new());
        let _more = preferring(ColorScheme::Dark, ContrastPreference::More);
        assert!(is_theme(&ctx.get(), &EmberTheme::new()));
    }

    #[test]
    fn a_pair_shows_the_high_contrast_themes_it_was_given() {
        let ctx = ThemeContext::new(SolsticeTheme::new(), EmberTheme::new())
            .with_high_contrast(HighContrastTheme::new(), HighContrastTheme::dark());
        {
            let _more = preferring(ColorScheme::Light, ContrastPreference::More);
            assert!(is_theme(&ctx.get(), &HighContrastTheme::new()));
        }
        {
            let _more = preferring(ColorScheme::Dark, ContrastPreference::More);
            assert!(is_theme(&ctx.get(), &HighContrastTheme::dark()));
        }
        assert!(
            is_theme(&ctx.get(), &SolsticeTheme::new()),
            "its own again once the preference is gone"
        );
    }

    /// `.light()` and `.dark()` on a widget ask for a scheme, not for less
    /// contrast than the user asked for.
    #[test]
    fn the_light_and_dark_themes_are_the_high_contrast_ones_under_more_contrast() {
        let ctx = ThemeContext::system();
        let _more = preferring(ColorScheme::Light, ContrastPreference::More);
        assert!(is_theme(&ctx.light_theme(), &HighContrastTheme::new()));
        assert!(is_theme(&ctx.dark_theme(), &HighContrastTheme::dark()));

        ThemeContext::set_current(ctx);
        assert!(is_theme(
            &ThemeContext::current_dark(),
            &HighContrastTheme::dark()
        ));
        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    #[test]
    fn the_high_contrast_context_follows_the_scheme_whatever_the_contrast() {
        let ctx = ThemeContext::high_contrast();
        assert!(is_theme(&ctx.get(), &HighContrastTheme::new()));
        let _dark = preferring(ColorScheme::Dark, ContrastPreference::NoPreference);
        assert!(is_theme(&ctx.get(), &HighContrastTheme::dark()));
    }

    /// A context held at a scheme shows it under any preference, and still
    /// gives the user the contrast they asked for.
    #[test]
    fn a_held_scheme_outlasts_the_users_and_keeps_their_contrast() {
        let ctx = ThemeContext::from_color_scheme(ColorScheme::Light);
        {
            let _dark = preferring(ColorScheme::Dark, ContrastPreference::NoPreference);
            assert!(is_theme(&ctx.get(), &FrostedTheme::new()));
        }
        let _more = preferring(ColorScheme::Dark, ContrastPreference::More);
        assert!(is_theme(&ctx.get(), &HighContrastTheme::new()));
    }

    #[test]
    fn a_theme_set_by_name_outlasts_every_preference() {
        let ctx = ThemeContext::system();
        ctx.set(AquaTheme::new());
        let _more = preferring(ColorScheme::Dark, ContrastPreference::More);
        assert!(is_theme(&ctx.get(), &AquaTheme::new()));
        assert!(
            is_theme(&ctx.dark_theme(), &HighContrastTheme::dark()),
            "the pair is still there for a widget's `.dark()`"
        );
    }

    #[test]
    fn the_ambient_theme_follows_with_no_context_set() {
        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
        let _dark = preferring(ColorScheme::Dark, ContrastPreference::NoPreference);
        assert!(is_theme(
            &ThemeContext::current_theme(),
            &ObsidianTheme::new()
        ));
    }

    /// What makes a running app restyle itself: an effect that reads the
    /// theme re-runs when a preference changes which theme that is.
    #[test]
    fn an_effect_reading_the_theme_reruns_when_the_preferences_change_it() {
        use std::cell::RefCell;

        let ctx = ThemeContext::system();
        let seen: Rc<RefCell<Vec<Color>>> = Rc::default();
        let _effect = lumina::Effect::new({
            let (ctx, seen) = (ctx.clone(), seen.clone());
            move || seen.borrow_mut().push(ctx.get().colors().background)
        });

        let _dark = preferring(ColorScheme::Dark, ContrastPreference::NoPreference);
        ctx.set(AquaTheme::new());

        assert_eq!(
            *seen.borrow(),
            [
                FrostedTheme::new().colors().background,
                ObsidianTheme::new().colors().background,
                AquaTheme::new().colors().background,
            ]
        );
    }

    #[test]
    fn text_scale_cascades_through_theme_context_and_supports_opt_out() {
        let base = FrostedTheme::new();
        let base_body = base.text_style(TextTier::Body);

        let system = ThemeContext::system();
        assert!(system.follows_system_text_scale());
        assert_eq!(system.effective_text_scale(), 1.0);
        assert_eq!(system.get().type_scale(), base.type_scale());

        let _scaled = FollowedPreferences::new(SystemPreferences::new().with_text_scale(1.5));
        assert_eq!(system.effective_text_scale(), 1.5);
        let themed = system.get();
        let scaled_body = themed.text_style(TextTier::Body);
        assert!((scaled_body.size - base_body.size * 1.5).abs() < 1e-4);
        assert!((scaled_body.line_height - base_body.line_height * 1.5).abs() < 1e-4);
        assert_eq!(
            themed.tokens().text(TextTier::Heading).size,
            base.text_style(TextTier::Heading).size * 1.5
        );
        assert_eq!(
            system.dark_theme().text_style(TextTier::Body).size,
            ObsidianTheme::new().text_style(TextTier::Body).size * 1.5
        );

        let fixed = ThemeContext::system().follow_system_text_scale(false);
        assert!(!fixed.follows_system_text_scale());
        assert_eq!(fixed.effective_text_scale(), 1.0);
        assert_eq!(fixed.get().type_scale(), base.type_scale());
    }

    #[test]
    fn accent_color_cascades_on_system_context_preserves_high_contrast_and_respects_named_opt_in() {
        let custom_accent = Color::hex(0xD946EF);

        let system = ThemeContext::system();
        let named = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
        let named_opt_in =
            ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()).follow_system_accent(true);

        assert!(system.follows_system_accent());
        assert!(!named.follows_system_accent());
        assert!(named_opt_in.follows_system_accent());

        {
            let _accented = FollowedPreferences::new(
                SystemPreferences::new().with_accent_color(Some(custom_accent)),
            );
            assert_eq!(system.effective_accent_color(), Some(custom_accent));
            let sys_theme = system.get();
            assert_eq!(sys_theme.colors().primary, custom_accent);
            assert_eq!(sys_theme.button().primary_background, Some(custom_accent));
            assert_eq!(sys_theme.toggle().on_color, Some(custom_accent));
            assert_eq!(
                sys_theme.focus_ring().color,
                custom_accent.with_alpha(FrostedTheme::new().focus_ring().color.alpha())
            );
            // Dark member also adopts the system accent.
            assert_eq!(system.dark_theme().colors().primary, custom_accent);

            // Named theme keeps its designed accent unless opted in.
            assert_eq!(named.effective_accent_color(), None);
            assert_eq!(
                named.get().colors().primary,
                FrostedTheme::new().colors().primary
            );
            assert_eq!(named_opt_in.effective_accent_color(), Some(custom_accent));
            assert_eq!(named_opt_in.get().colors().primary, custom_accent);
        }

        // Increased contrast protects HighContrastTheme from arbitrary OS accents,
        // while text_scale still cascades cleanly.
        {
            let _hc = FollowedPreferences::new(
                SystemPreferences::new()
                    .with_contrast(ContrastPreference::More)
                    .with_text_scale(1.25)
                    .with_accent_color(Some(custom_accent)),
            );
            assert_eq!(system.effective_accent_color(), None);
            let hc_theme = system.get();
            let expected_hc = HighContrastTheme::new();
            assert_eq!(hc_theme.colors().primary, expected_hc.colors().primary);
            assert_eq!(
                hc_theme.button().primary_background,
                expected_hc.button().primary_background
            );
            assert_eq!(
                hc_theme.text_style(TextTier::Body).size,
                expected_hc.text_style(TextTier::Body).size * 1.25
            );
        }
    }

    #[test]
    fn reactive_effect_reruns_when_text_scale_or_accent_changes() {
        use std::cell::RefCell;

        let ctx = ThemeContext::system();
        let seen: Rc<RefCell<Vec<(f32, Color)>>> = Rc::default();
        let _effect = lumina::Effect::new({
            let (ctx, seen) = (ctx.clone(), seen.clone());
            move || {
                let t = ctx.get();
                seen.borrow_mut()
                    .push((t.text_style(TextTier::Body).size, t.colors().primary));
            }
        });

        let custom_accent = Color::hex(0xE11D48);
        let _s1 = FollowedPreferences::new(SystemPreferences::new().with_text_scale(1.5));
        crate::follow_preferences(
            SystemPreferences::new()
                .with_text_scale(1.5)
                .with_accent_color(Some(custom_accent)),
        );

        let base_size = FrostedTheme::new().text_style(TextTier::Body).size;
        let base_accent = FrostedTheme::new().colors().primary;
        assert_eq!(
            *seen.borrow(),
            [
                (base_size, base_accent),
                (base_size * 1.5, base_accent),
                (base_size * 1.5, custom_accent),
            ]
        );
    }

    #[test]
    fn light_theme_and_dark_theme_accessors() {
        let ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());

        let light_lum = ctx.light_theme().colors().background.luminance();
        let dark_lum = ctx.dark_theme().colors().background.luminance();

        assert!(light_lum > 0.5, "light_theme() should be light");
        assert!(dark_lum < 0.3, "dark_theme() should be dark");
    }

    #[test]
    fn from_color_scheme_dark_activates_dark() {
        let ctx = ThemeContext::from_color_scheme(ColorScheme::Dark);
        let bg_lum = ctx.get().colors().background.luminance();
        assert!(
            bg_lum < 0.3,
            "from_color_scheme(Dark) should activate dark theme"
        );

        // But pair should still have both
        let light_lum = ctx.light_theme().colors().background.luminance();
        assert!(light_lum > 0.5, "light_theme() should still be available");
    }

    // =========================================================================
    // widget_icons() trait method tests
    // =========================================================================

    /// A theme with no icons of its own reads the ambient set, so the theme
    /// channel and `WidgetIcons::current()` are one channel.
    #[test]
    fn themes_without_icons_fall_back_to_the_ambient_set() {
        let ambient = crate::icons::WidgetIcons::current();
        assert_eq!(DefaultTheme::new().widget_icons(), ambient);
        assert_eq!(FrostedTheme::new().widget_icons(), ambient);
        assert_eq!(ObsidianTheme::new().widget_icons(), ambient);
    }

    #[test]
    fn hover_on_and_press_on_preserve_transparency_and_opacity() {
        let dark = ObsidianTheme::new();
        let c = dark.colors();

        // Over transparent, overlays pass through unchanged.
        assert_eq!(c.hover_on(Color::TRANSPARENT), c.hover_overlay);
        assert_eq!(c.press_on(Color::TRANSPARENT), c.press_overlay);

        // Over an opaque dark fill, overlays stay opaque and lighten in sRGB.
        let base = Color::hex(0x3D3B36);
        let hovered = c.hover_on(base);
        let pressed = c.press_on(base);
        assert!((hovered.alpha() - 1.0).abs() < 1e-5);
        assert!((pressed.alpha() - 1.0).abs() < 1e-5);
        assert!(hovered.luminance() > base.luminance());
        assert!(pressed.luminance() > hovered.luminance());
    }

    // =========================================================================
    // Scoped with_theme tests
    // =========================================================================

    #[test]
    fn with_theme_nests_and_unwinds_on_panic() {
        let base_bg = ThemeContext::current_theme().colors().background;
        let obsidian: Rc<dyn Theme> = Rc::new(ObsidianTheme::new());
        let ember: Rc<dyn Theme> = Rc::new(EmberTheme::new());
        let obsidian_bg = obsidian.colors().background;
        let ember_bg = ember.colors().background;

        assert!(current_scoped_theme().is_none());
        with_theme(Rc::clone(&obsidian), || {
            assert_eq!(
                ThemeContext::current_theme().colors().background,
                obsidian_bg
            );
            with_theme(Rc::clone(&ember), || {
                assert_eq!(ThemeContext::current_theme().colors().background, ember_bg);
            });
            assert_eq!(
                ThemeContext::current_theme().colors().background,
                obsidian_bg
            );
        });
        assert!(current_scoped_theme().is_none());
        assert_eq!(ThemeContext::current_theme().colors().background, base_bg);

        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_theme(obsidian, || {
                assert_eq!(
                    ThemeContext::current_theme().colors().background,
                    obsidian_bg
                );
                panic!("unwind test");
            });
        }));
        assert!(panicked.is_err());
        assert!(current_scoped_theme().is_none());
        assert_eq!(ThemeContext::current_theme().colors().background, base_bg);
    }

    #[test]
    fn with_dark_and_light_theme_resolve_ambient_pair() {
        let dark_bg = ThemeContext::current_dark().colors().background;
        let light_bg = ThemeContext::current_light().colors().background;
        assert_ne!(dark_bg, light_bg);

        with_dark_theme(|| {
            assert_eq!(ThemeContext::current_theme().colors().background, dark_bg);
            with_light_theme(|| {
                assert_eq!(ThemeContext::current_theme().colors().background, light_bg);
            });
            assert_eq!(ThemeContext::current_theme().colors().background, dark_bg);
        });
    }

    #[test]
    fn component_preserves_scoped_theme_on_partial_rebuild() {
        let ember: Rc<dyn Theme> = Rc::new(EmberTheme::new());
        let ember_primary = ember.colors().primary;
        let tick = Signal::new(0usize);

        let initial = with_theme(Rc::clone(&ember), || {
            let tick = tick.clone();
            crate::component("with-theme-partial-rebuild-test", move || {
                let n = tick.get();
                crate::widgets::button(format!("v{n}")).build()
            })
        });
        let initial_tree = lumina::layout::ViewTree::new(initial).expect("tree");
        let initial_id = initial_tree
            .id_for_key("with-theme-partial-rebuild-test")
            .expect("key");
        let initial_bg = initial_tree
            .get_style(initial_id)
            .expect("style")
            .background;
        assert_eq!(initial_bg, ember_primary);

        // Trigger partial rebuild OUTSIDE the with_theme block.
        assert!(current_scoped_theme().is_none());
        tick.set(1);
        let patched = crate::component::take_pending_view("with-theme-partial-rebuild-test")
            .expect("component should emit dirty update");
        let patched_tree = lumina::layout::ViewTree::new(patched).expect("tree");
        let patched_id = patched_tree
            .id_for_key("with-theme-partial-rebuild-test")
            .expect("key");
        let patched_bg = patched_tree
            .get_style(patched_id)
            .expect("style")
            .background;
        assert_eq!(
            patched_bg, ember_primary,
            "partial component rebuild must keep captured with_theme scope"
        );
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn overlays_inherit_scoped_theme_when_resolved() {
        use crate::overlay::{Popover, StandardResolver, Tooltip};
        use lumina::layout::{OverlayResolver, TextMeasurer, ViewTree};

        struct FixedMeasurer;
        impl TextMeasurer for FixedMeasurer {
            fn measure_text(
                &mut self,
                text: &str,
                font_size: f32,
                line_height: f32,
                _max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                (text.len() as f32 * font_size * 0.6, line_height)
            }
        }

        let ember: Rc<dyn Theme> = Rc::new(EmberTheme::new());
        let ember_primary = ember.colors().primary;
        let open = Signal::new(true);

        let popover_view = with_theme(Rc::clone(&ember), || {
            Popover::new(&open)
                .trigger(crate::widgets::button("Open").build())
                .content(|| {
                    crate::widgets::button("Inside")
                        .key("scoped-pop-btn")
                        .build()
                })
                .build()
        });

        let tooltip_view = with_theme(Rc::clone(&ember), || {
            Tooltip::new("Hint")
                .trigger(crate::widgets::button("Hover").build())
                .build()
        });

        // Popover resolves outside `with_theme`, yet its content sees Ember.
        assert!(current_scoped_theme().is_none());
        let mut tree = ViewTree::new(popover_view).expect("popover tree");
        let resolver = StandardResolver::new();
        let mut measurer = FixedMeasurer;
        tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
            .expect("layout");
        let layers = resolver.resolve(&tree, &mut measurer, (800.0, 600.0));
        assert_eq!(layers.len(), 1);
        let btn_id = layers[0]
            .tree
            .id_for_key("scoped-pop-btn")
            .expect("popover button key");
        let btn_bg = layers[0]
            .tree
            .get_style(btn_id)
            .expect("popover button style")
            .background;
        assert_eq!(
            btn_bg, ember_primary,
            "popover content must inherit the with_theme scope active at registration"
        );

        // Tooltip registration also captures the scoped theme.
        let tt_tree = ViewTree::new(tooltip_view).expect("tooltip tree");
        let (_, _, reg, _) = tt_tree
            .query_user_data::<crate::overlay::OverlayRegistration>()
            .next()
            .expect("tooltip registration");
        match reg {
            crate::overlay::OverlayRegistration::Tooltip(t) => {
                assert_eq!(
                    t.theme_scope.as_ref().map(|th| th.colors().primary),
                    Some(ember_primary)
                );
            }
            _ => panic!("expected TooltipRegistration"),
        }
    }

    #[test]
    fn all_with_accent_themes_propagate_consistently() {
        let accent = Color::srgb(0.85, 0.25, 0.55);
        let themes: [(&str, Box<dyn Theme>); 7] = [
            ("Default", Box::new(DefaultTheme::with_accent(accent))),
            ("Frosted", Box::new(FrostedTheme::with_accent(accent))),
            ("Obsidian", Box::new(ObsidianTheme::with_accent(accent))),
            ("Glass-Light", Box::new(GlassTheme::with_accent(accent))),
            ("Glass-Dark", Box::new(GlassTheme::dark_with_accent(accent))),
            ("Solstice", Box::new(SolsticeTheme::with_accent(accent))),
            ("Ember", Box::new(EmberTheme::with_accent(accent))),
        ];

        for (name, theme) in themes {
            assert_eq!(theme.colors().primary, accent, "{name}: colors.primary");
            let fr = theme.focus_ring().color;
            assert_eq!(
                (fr.linear_r(), fr.linear_g(), fr.linear_b()),
                (accent.linear_r(), accent.linear_g(), accent.linear_b()),
                "{name}: focus_ring.color RGB must match accent"
            );
            let sel = theme
                .text_input()
                .selection_color
                .expect("text_input.selection_color must be set");
            assert_eq!(
                (sel.linear_r(), sel.linear_g(), sel.linear_b()),
                (accent.linear_r(), accent.linear_g(), accent.linear_b()),
                "{name}: text_input.selection_color RGB must match accent"
            );
            assert_eq!(
                theme.radio().dot_color,
                Some(accent),
                "{name}: radio.dot_color must match accent"
            );
            assert_eq!(
                theme.tabs().active_text,
                Some(accent),
                "{name}: tabs.active_text must match accent"
            );
            let btn_fg = theme
                .button()
                .primary_text
                .expect("primary_text must be set");
            assert_eq!(
                btn_fg,
                best_ink(accent),
                "{name}: primary_text should follow best_ink(accent)"
            );
        }

        // Bright accent (amber/yellow) must flip filled-control ink to dark.
        let bright = Color::hex(0xFACC15);
        for (name, theme) in [
            (
                "Default",
                Box::new(DefaultTheme::with_accent(bright)) as Box<dyn Theme>,
            ),
            ("Frosted", Box::new(FrostedTheme::with_accent(bright))),
            ("Obsidian", Box::new(ObsidianTheme::with_accent(bright))),
            ("Ember", Box::new(EmberTheme::with_accent(bright))),
            ("Solstice", Box::new(SolsticeTheme::with_accent(bright))),
            ("Glass-Light", Box::new(GlassTheme::with_accent(bright))),
            ("Glass-Dark", Box::new(GlassTheme::dark_with_accent(bright))),
        ] {
            let fg = theme.button().primary_text.expect("primary_text");
            assert!(
                contrast_ratio(fg, bright) >= 4.5,
                "{name}: bright accent primary_text contrast {:.2} < 4.5",
                contrast_ratio(fg, bright)
            );
        }
    }

    #[test]
    fn list_theme_resolved_selection_fallback_uses_primary_and_best_ink() {
        let mut colors = DefaultTheme::new().colors().clone();
        colors.surface = Color::WHITE;
        colors.primary = Color::hex(0x0A84FF); // blue -> white ink

        let list = ListTheme::default();
        let (bg, fg) = list.resolved_selection(&colors);
        assert_eq!(bg, colors.primary);
        assert_eq!(fg, Color::WHITE);

        // Bright primary flips fallback ink to dark for contrast.
        colors.primary = Color::hex(0xFACC15);
        let (bg, fg) = list.resolved_selection(&colors);
        assert_eq!(bg, colors.primary);
        assert!(contrast_ratio(fg, bg) >= 4.5);

        // Translucent selection tint over light surface picks dark ink; over dark surface picks white.
        let tinted = ListTheme {
            selected_background: Some(Color::hex(0x0A84FF).with_alpha(0.15)),
            selected_text: None,
            ..ListTheme::default()
        };
        colors.surface = Color::WHITE;
        let (_, fg_light) = tinted.resolved_selection(&colors);
        assert_ne!(fg_light, Color::WHITE);

        colors.surface = Color::hex(0x18181B);
        let (_, fg_dark) = tinted.resolved_selection(&colors);
        assert_eq!(fg_dark, Color::WHITE);

        // Explicit overrides are preserved verbatim.
        let explicit = ListTheme {
            selected_background: Some(Color::hex(0x123456)),
            selected_text: Some(Color::hex(0xFEDCBA)),
            ..ListTheme::default()
        };
        assert_eq!(
            explicit.resolved_selection(&colors),
            (Color::hex(0x123456), Color::hex(0xFEDCBA))
        );
    }

    #[test]
    fn default_theme_exposes_subtheme_fields() {
        let mut theme = DefaultTheme::new();
        theme.dialog.width = 512.0;
        theme.popover.corner_radius = 12.0;
        theme.tooltip.border_width = 1.0;
        theme.toolbar.height = 44.0;
        theme.status_bar.height = 28.0;
        theme.badge.corner_radius = Some(4.0);

        let dyn_theme: &dyn Theme = &theme;
        assert_eq!(dyn_theme.dialog().width, 512.0);
        assert_eq!(dyn_theme.popover_theme().corner_radius, 12.0);
        assert_eq!(dyn_theme.tooltip_theme().border_width, 1.0);
        assert_eq!(dyn_theme.toolbar().height, 44.0);
        assert_eq!(dyn_theme.status_bar().height, 28.0);
        assert_eq!(dyn_theme.badge().corner_radius, Some(4.0));
    }
}
