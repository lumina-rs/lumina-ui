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
//! | [`EmberTheme`] | Warm dark mode with tonal depth |
//! | [`SolsticeTheme`] | Nocturnal precision with geometric clarity |
//! | [`AquaTheme`] | Mac OS X gel controls over pinstriped gray |
//! | [`VistaTheme`] | Windows Aero glass over two-tone glossy controls |
//! | [`BreezeTheme`] | KDE Plasma flat controls — Breeze Light and Dark |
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
//! let theme = DefaultTheme {
//!     button: ButtonTheme {
//!         corner_radius: 20.0,  // Pill-shaped buttons
//!         primary_background: Some(Color::hex(0x7C3AED)),  // Purple
//!         ..Default::default()
//!     },
//!     ..Default::default()
//! };
//! ```

mod aqua;
mod breeze;
mod ember;
mod frosted;
mod glass;
mod high_contrast;
mod obsidian;
mod solstice;
mod vista;

pub use aqua::{AquaTheme, palette as aqua_palette};
pub use breeze::{BreezeTheme, palette as breeze_palette};
pub use ember::{EmberTheme, palette as ember_palette};
pub use frosted::{FrostedTheme, palette as frosted_palette};
pub use glass::{GlassTheme, palette as glass_palette};
pub use high_contrast::{HighContrastTheme, palette as high_contrast_palette};
pub use obsidian::{ObsidianTheme, palette as obsidian_palette};
pub use solstice::{SolsticeTheme, palette as solstice_palette};
pub use vista::{VistaTheme, palette as vista_palette};

use std::rc::Rc;
use std::time::Duration;

use lumina::{Color, ColorScheme, FontWeight, Material, Shadow, Signal, Transition, View};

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

/// Reactive theme provider for runtime theme switching.
///
/// Stores a light/dark theme pair and an active theme signal. When the
/// color scheme changes, the active theme switches to the appropriate
/// pair member. Widget `.dark()` / `.light()` methods resolve against
/// this pair, so custom themes are respected everywhere.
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
/// use lumina_ui::theme::{ThemeContext, FrostedTheme, ObsidianTheme};
/// use lumina::{Signal, Effect};
///
/// let ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
///
/// // Build UI reactively — re-runs when theme changes
/// let effect = Effect::new({
///     let ctx = ctx.clone();
///     move || {
///         let theme = ctx.get();
///         let btn = button("Save").theme(&*theme).build();
///         // ... use btn in ViewTree
///     }
/// });
///
/// // Switch to dark mode — effect re-runs automatically
/// ctx.apply_color_scheme(ColorScheme::Dark);
/// ```
#[derive(Clone)]
pub struct ThemeContext {
    light: Rc<dyn Theme>,
    dark: Rc<dyn Theme>,
    signal: Signal<Rc<dyn Theme>>,
    /// Tracks the last applied color scheme to avoid redundant theme switches.
    scheme: Signal<Option<ColorScheme>>,
}

impl ThemeContext {
    /// Creates a new theme context with a light/dark pair, defaulting to the light variant.
    pub fn new(light: impl Theme + 'static, dark: impl Theme + 'static) -> Self {
        let light = Rc::new(light) as Rc<dyn Theme>;
        let dark = Rc::new(dark) as Rc<dyn Theme>;
        Self {
            signal: Signal::new(light.clone()),
            light,
            dark,
            scheme: Signal::new(None),
        }
    }

    /// Creates a theme context from boxed light/dark themes.
    pub fn from_boxed(light: Box<dyn Theme>, dark: Box<dyn Theme>) -> Self {
        let light: Rc<dyn Theme> = Rc::from(light);
        let dark: Rc<dyn Theme> = Rc::from(dark);
        Self {
            signal: Signal::new(light.clone()),
            light,
            dark,
            scheme: Signal::new(None),
        }
    }

    /// Creates a theme context matching the system color scheme.
    ///
    /// Calls [`ColorScheme::detect()`] to query the OS preference and
    /// returns a context with [`FrostedTheme`] (light) or [`ObsidianTheme`] (dark).
    ///
    /// To track runtime changes, call [`apply_color_scheme()`](Self::apply_color_scheme)
    /// with [`Renderer::color_scheme()`] after handling events.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::theme::ThemeContext;
    ///
    /// let ctx = ThemeContext::system();
    /// ```
    pub fn system() -> Self {
        Self::from_color_scheme(ColorScheme::detect())
    }

    /// Creates a high contrast theme context for maximum accessibility.
    ///
    /// Uses [`HighContrastTheme`] for both light and dark slots. This theme
    /// meets WCAG AAA (7:1) contrast ratios, uses 2px+ borders, 3px focus
    /// rings, and no transparency or blur effects.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::theme::ThemeContext;
    ///
    /// let ctx = ThemeContext::high_contrast();
    /// ThemeContext::set_current(ctx);
    /// ```
    pub fn high_contrast() -> Self {
        let hc = Rc::new(HighContrastTheme::new()) as Rc<dyn Theme>;
        Self {
            signal: Signal::new(hc.clone()),
            light: hc.clone(),
            dark: hc,
            scheme: Signal::new(Some(ColorScheme::Light)),
        }
    }

    /// Creates a theme context from an explicit color scheme.
    ///
    /// Uses [`FrostedTheme`] / [`ObsidianTheme`] as the light/dark pair.
    pub fn from_color_scheme(scheme: ColorScheme) -> Self {
        let light = Rc::new(FrostedTheme::new()) as Rc<dyn Theme>;
        let dark = Rc::new(ObsidianTheme::new()) as Rc<dyn Theme>;
        let active = match scheme {
            ColorScheme::Light => light.clone(),
            ColorScheme::Dark => dark.clone(),
        };
        Self {
            signal: Signal::new(active),
            light,
            dark,
            scheme: Signal::new(Some(scheme)),
        }
    }

    /// Switches the active theme to match the given color scheme.
    ///
    /// Uses the stored light/dark pair — if you registered custom themes,
    /// those are what get activated. Only updates the signal if the scheme
    /// actually changed, avoiding unnecessary reactive updates.
    ///
    /// # Example
    ///
    /// ```ignore
    /// // In your event loop, after dispatch_event:
    /// ctx.apply_color_scheme(renderer.color_scheme());
    /// ```
    pub fn apply_color_scheme(&self, scheme: ColorScheme) {
        if self.scheme.get_untracked() == Some(scheme) {
            return;
        }
        tracing::info!(?scheme, "theme: color scheme changed");
        self.scheme.set(Some(scheme));
        match scheme {
            ColorScheme::Light => self.signal.set_unchecked(self.light.clone()),
            ColorScheme::Dark => self.signal.set_unchecked(self.dark.clone()),
        }
    }

    /// Returns the active theme, tracking this read for reactive updates.
    ///
    /// When called inside an `Effect`, the effect will re-run when the
    /// theme is changed via [`apply_color_scheme()`](Self::apply_color_scheme)
    /// or [`set()`](Self::set).
    ///
    /// # Usage with widgets
    ///
    /// ```ignore
    /// let theme = ctx.get();
    /// let btn = button("OK").theme(&*theme).build();
    /// ```
    pub fn get(&self) -> Rc<dyn Theme> {
        self.signal.get()
    }

    /// Returns the active theme without tracking dependencies.
    ///
    /// Use in event handlers where you don't want to create a reactive dependency.
    pub fn get_untracked(&self) -> Rc<dyn Theme> {
        self.signal.get_untracked()
    }

    /// Returns the light theme from this context's pair.
    pub fn light_theme(&self) -> Rc<dyn Theme> {
        self.light.clone()
    }

    /// Returns the dark theme from this context's pair.
    pub fn dark_theme(&self) -> Rc<dyn Theme> {
        self.dark.clone()
    }

    /// Switches to a new theme directly, notifying all reactive observers.
    ///
    /// This overrides the active theme without changing the stored pair.
    /// Use [`apply_color_scheme()`](Self::apply_color_scheme) to switch
    /// between the light/dark pair instead.
    pub fn set(&self, theme: impl Theme + 'static) {
        self.signal.set_unchecked(Rc::new(theme) as Rc<dyn Theme>);
    }

    /// Switches to a new theme from an `Rc<dyn Theme>`.
    ///
    /// Useful when you already have a boxed theme (e.g., from a theme registry).
    pub fn set_rc(&self, theme: Rc<dyn Theme>) {
        self.signal.set_unchecked(theme);
    }

    /// Returns a reference to the underlying signal.
    ///
    /// Useful for creating `Computed` values or passing to framework APIs.
    pub fn signal(&self) -> &Signal<Rc<dyn Theme>> {
        &self.signal
    }

    // =========================================================================
    // Ambient (thread-local) theme
    // =========================================================================

    /// Sets the ambient theme context for the current thread.
    ///
    /// Once set, all widgets created on this thread automatically use this
    /// theme — no `.theme()` calls needed. Call this once at app startup
    /// after creating your theme.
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
    }

    /// Sets the system-detected theme if no ambient theme has been set yet.
    ///
    /// Called by the app runner to ensure a theme is always available.
    pub fn ensure_current() {
        AMBIENT_THEME.with(|cell| {
            if cell.borrow().is_none() {
                *cell.borrow_mut() = Some(ThemeContext::system());
            }
        });
    }

    /// Returns the current ambient theme.
    ///
    /// If [`set_current()`](Self::set_current) has been called, returns that
    /// theme. Otherwise returns a cached `FrostedTheme` fallback (allocated
    /// once per thread).
    ///
    /// Widget constructors call this internally — you rarely need to call
    /// it directly.
    pub fn current_theme() -> Rc<dyn Theme> {
        AMBIENT_THEME.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|ctx| ctx.get_untracked())
                .unwrap_or_else(|| cached_default_light())
        })
    }

    /// Returns the dark theme from the ambient context's pair.
    ///
    /// Falls back to a cached [`ObsidianTheme`] if no ambient context is set.
    /// Widget `.dark()` methods call this internally.
    pub fn current_dark() -> Rc<dyn Theme> {
        AMBIENT_THEME.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|ctx| ctx.dark_theme())
                .unwrap_or_else(|| cached_default_dark())
        })
    }

    /// Returns the light theme from the ambient context's pair.
    ///
    /// Falls back to a cached [`FrostedTheme`] if no ambient context is set.
    /// Widget `.light()` methods call this internally.
    pub fn current_light() -> Rc<dyn Theme> {
        AMBIENT_THEME.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|ctx| ctx.light_theme())
                .unwrap_or_else(|| cached_default_light())
        })
    }
}

use std::cell::RefCell;

thread_local! {
    static AMBIENT_THEME: RefCell<Option<ThemeContext>> = const { RefCell::new(None) };
    static DEFAULT_LIGHT: RefCell<Option<Rc<dyn Theme>>> = const { RefCell::new(None) };
    static DEFAULT_DARK: RefCell<Option<Rc<dyn Theme>>> = const { RefCell::new(None) };
}

/// Returns a cached `FrostedTheme`, allocating once per thread.
///
/// Called when no ambient `ThemeContext` is set. The first call allocates;
/// subsequent calls return a clone of the cached `Rc`. In production apps,
/// prefer calling [`ThemeContext::set_current()`] at startup.
fn cached_default_light() -> Rc<dyn Theme> {
    DEFAULT_LIGHT.with(|cell| {
        let mut borrow = cell.borrow_mut();
        borrow
            .get_or_insert_with(|| Rc::new(FrostedTheme::new()))
            .clone()
    })
}

/// Returns a cached `ObsidianTheme`, allocating once per thread.
fn cached_default_dark() -> Rc<dyn Theme> {
    DEFAULT_DARK.with(|cell| {
        let mut borrow = cell.borrow_mut();
        borrow
            .get_or_insert_with(|| Rc::new(ObsidianTheme::new()))
            .clone()
    })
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
/// // macOS-style: thumb grows and becomes glass when pressed
/// let macos = InteractionStates {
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
pub struct InteractionStates<T: Clone> {
    /// Default/resting appearance.
    pub idle: T,
    /// Appearance when the pointer is over the widget. Falls back to `idle`.
    pub hover: Option<T>,
    /// Appearance when the widget is being pressed/dragged. Falls back to `idle`.
    pub pressed: Option<T>,
    /// Appearance when the widget is disabled. Falls back to `idle`.
    pub disabled: Option<T>,
    /// Appearance when the widget has keyboard focus. Falls back to `idle`.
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
/// Most themes use `Solid` — the thumb is an opaque circle. macOS-style themes
/// can use `Glass` to make the thumb translucent when pressed, revealing the
/// track beneath it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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
        tint: Color,
    },
}

/// Visual properties for a slider thumb in a specific interaction state.
///
/// Each field describes the thumb's appearance. Different interaction states
/// (idle, hover, pressed) can use different `ThumbVisuals` to create effects
/// like the macOS slider handle that grows and becomes glass on press.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThumbVisuals {
    /// Thumb diameter in logical pixels.
    pub size: f32,
    /// Thumb fill color.
    pub color: Color,
    /// Thumb border width.
    pub border_width: f32,
    /// Thumb border color.
    pub border_color: Color,
    /// Shadow blur radius (0 = no shadow).
    pub shadow_softness: f32,
    /// Shadow color.
    pub shadow_color: Color,
    /// Shadow offset [x, y].
    pub shadow_offset: [f32; 2],
    /// Material type (solid or glass).
    pub material: ThumbMaterial,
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

    /// Creates a glass thumb for macOS-style pressed state.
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
pub struct Gloss {
    /// Vertical gradient stops `(color, position 0..=1)`, top → bottom.
    /// Two stops at the same position give the hard mid-split of a classic
    /// two-tone glass control.
    pub fill: Vec<(Color, f32)>,
    /// Shadow stack painted with the face, in paint order.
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

    /// Builds the face's gradient definition.
    pub(crate) fn gradient(&self) -> lumina::GradientDefinition {
        vertical_gradient(&self.fill, 0.0)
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
                .map(|&(c, p)| (c.with_alpha(c.a * opacity), p))
                .collect(),
            shadows: self
                .shadows
                .iter()
                .map(|s| Shadow {
                    color: s.color.with_alpha(s.color.a * opacity),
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

/// Builds a top→bottom multi-stop gradient from `(color, position)` stops,
/// with a static brightness adjustment baked in.
pub(crate) fn vertical_gradient(
    stops: &[(Color, f32)],
    brightness: f32,
) -> lumina::GradientDefinition {
    let mut gradient = lumina::Gradient::linear(90.0);
    for &(color, position) in stops {
        gradient = gradient.stop(brighten(color, brightness), position);
    }
    gradient.build()
}

/// Lightens (`adj > 0`) or darkens (`adj < 0`) a color toward white/black,
/// preserving alpha — the static twin of `StyleOverride::brightness`.
pub(crate) fn brighten(color: Color, adj: f32) -> Color {
    if adj == 0.0 {
        return color;
    }
    let target = if adj > 0.0 { 1.0 } else { 0.0 };
    let t = adj.abs();
    let mut color = color;
    color.r += (target - color.r) * t;
    color.g += (target - color.g) * t;
    color.b += (target - color.b) * t;
    color
}

// =============================================================================
// Button Surfaces (gel)
// =============================================================================

/// Vertical anchor for a [`SurfaceHighlight`].
#[derive(Debug, Clone, Copy, PartialEq)]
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
    pub fill: Vec<(Color, f32)>,
    /// Gaussian blur radius, logical px. `0.0` renders the band sharp.
    pub blur: f32,
    /// Render above the button's label so the blur washes the glyph tops
    /// (the classic gel shine). `false` renders beneath the label.
    pub above_label: bool,
}

/// Label ink treatment for a [`ButtonSurface`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceLabel {
    /// Outline color and width, logical px. The outline grows outward from
    /// the glyph edge.
    pub outline: Option<(Color, f32)>,
    /// Blurred text shadow: color, `[x, y]` offset, blur radius.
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
pub struct ButtonSurface {
    /// Vertical fill gradient stops `(color, position 0..=1)`, top → bottom.
    /// Translucent stops are intentional — classic gel fills sit around 62%
    /// alpha and pick up the surface behind them.
    pub fill: Vec<(Color, f32)>,
    /// Resting shadow stack in paint order; outer and inset shadows mix freely.
    pub shadows: Vec<Shadow>,
    /// Blurred decorative layers (shine, glow).
    pub highlights: Vec<SurfaceHighlight>,
    /// Glow shadow appended to the stack on keyboard focus. When set, this
    /// halo *is* the focus indicator: the focus ring is not drawn.
    pub focus_shadow: Option<Shadow>,
    /// Fill gradient on hover, replacing [`fill`](Self::fill) rather than
    /// washing it. Brightness can only move a fill toward white or black; a
    /// state that changes *hue* — Aero's neutral button flooding blue under
    /// the pointer — has to restate the stops. Blends stop-wise with `fill`
    /// when the stop counts match.
    pub hover_fill: Option<Vec<(Color, f32)>>,
    /// Fill gradient while pressed. See [`hover_fill`](Self::hover_fill).
    pub pressed_fill: Option<Vec<(Color, f32)>>,
    /// Brightness delta on hover (`0.0` = none, positive lightens). Applied on
    /// top of [`hover_fill`](Self::hover_fill) when both are set.
    pub hover_brightness: f32,
    /// Brightness delta while pressed (typically negative — gel darkens).
    pub pressed_brightness: f32,
    /// Hover-state shadow stack. Brightness alone can only wash a fill toward
    /// white or black; a surface whose hover state changes *hue* — Aero's blue
    /// inner glow blooming inside a neutral button — needs to restate the
    /// stack. Same length as `shadows` animates element-wise; a different
    /// length swaps at the transition midpoint.
    pub hover_shadows: Option<Vec<Shadow>>,
    /// Pressed-state shadow stack (e.g. a deepened inset crease). The same
    /// length as `shadows` animates element-wise; a different length swaps at
    /// the transition midpoint.
    pub pressed_shadows: Option<Vec<Shadow>>,
    /// Label ink treatment.
    pub label: Option<SurfaceLabel>,
}

impl ButtonSurface {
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
pub struct ThemeColors {
    /// Primary brand color (buttons, selections).
    pub primary: Color,
    /// Secondary/accent color.
    pub secondary: Color,
    /// Background color for the page / app chrome.
    pub background: Color,
    /// Surface background for cards, panels, sidebars.
    pub surface: Color,
    /// Elevated surface background for popovers, dropdowns, modals.
    pub surface_elevated: Color,
    /// Primary text color.
    pub text: Color,
    /// Secondary/muted text color.
    pub text_secondary: Color,
    /// Tertiary text color for placeholders, timestamps, hints.
    /// Should meet WCAG 3:1 minimum on `background`.
    pub text_tertiary: Color,
    /// Disabled element color.
    pub disabled: Color,
    /// Error/danger color.
    pub error: Color,
    /// Success/positive color.
    pub success: Color,
    /// Warning color.
    pub warning: Color,
    /// Border color.
    pub border: Color,
    /// Divider/separator color — thinner, lower-contrast than `border`.
    /// Used for horizontal rules, list separators, and internal panel divisions.
    pub divider: Color,
    /// Focus ring color.
    pub focus_ring: Color,
    /// Selection background for text or items (typically accent at low alpha).
    pub selection: Color,
    /// Hover overlay color (typically semi-transparent).
    pub hover_overlay: Color,
    /// Press overlay color.
    pub press_overlay: Color,
}

impl Default for ThemeColors {
    fn default() -> Self {
        Self {
            // Modern, accessible defaults
            primary: Color::hex(0x0066FF),                    // Blue
            secondary: Color::hex(0x6B7280),                  // Gray
            background: Color::hex(0xFFFFFF),                 // White
            surface: Color::hex(0xF9FAFB),                    // Light gray — cards, panels
            surface_elevated: Color::hex(0xFFFFFF),           // White — popovers, modals
            text: Color::hex(0x111827),                       // Near black
            text_secondary: Color::hex(0x6B7280),             // Medium gray
            text_tertiary: Color::hex(0x9CA3AF),              // Light gray — placeholders
            disabled: Color::hex(0xD1D5DB),                   // Light gray
            error: Color::hex(0xFF3B30),                      // Red — Apple system red
            success: Color::hex(0x34C759),                    // Green — Apple system green
            warning: Color::hex(0xFF9500),                    // Orange — Apple system orange
            border: Color::hex(0xE5E7EB),                     // Light border
            divider: Color::hex(0xF3F4F6),                    // Very subtle separator
            focus_ring: Color::hex(0x0066FF).with_alpha(0.5), // Blue with alpha
            selection: Color::hex(0x0066FF).with_alpha(0.25), // Blue tint
            hover_overlay: Color::BLACK.with_alpha(0.04),
            press_overlay: Color::BLACK.with_alpha(0.08),
        }
    }
}

/// Theme spacing values (in logical pixels).
#[derive(Debug, Clone)]
pub struct ThemeSpacing {
    /// Extra small spacing (2px).
    pub xs: f32,
    /// Small spacing (4px).
    pub sm: f32,
    /// Medium spacing (8px).
    pub md: f32,
    /// Large spacing (16px).
    pub lg: f32,
    /// Extra large spacing (24px).
    pub xl: f32,
    /// Extra extra large spacing (32px).
    pub xxl: f32,
}

impl Default for ThemeSpacing {
    fn default() -> Self {
        Self {
            xs: 2.0,
            sm: 4.0,
            md: 8.0,
            lg: 16.0,
            xl: 24.0,
            xxl: 32.0,
        }
    }
}

/// A step on the theme's spacing scale, named rather than measured.
///
/// Every variant but [`Space::Px`] resolves through the active theme's
/// [`ThemeSpacing`] when the view is built, so a layout written in steps
/// re-scales with the theme instead of pinning itself to one theme's pixels.
///
/// There is deliberately no `From<f32>`: a measured value is spelled
/// `Space::Px(3.0)`, so it is longer than the step it declines to use and it
/// greps as an exception rather than hiding as ordinary arithmetic.
///
/// ```ignore
/// vstack(rows).gap(Space::Lg).build();     // 16px under the default scale
/// vstack(rows).gap(Space::Px(3.0)).build(); // exactly 3px, whatever the theme
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Space {
    /// The `xs` step: separation inside a single control.
    Xs,
    /// The `sm` step: a label and the thing it labels.
    Sm,
    /// The `md` step: siblings in a group. The default gap for a stack.
    Md,
    /// The `lg` step: a container's inset, or the gap between groups.
    Lg,
    /// The `xl` step: separation between the regions of a page.
    Xl,
    /// The `xxl` step: the widest separation on the scale.
    Xxl,
    /// An exact measure in logical pixels, for the value the scale has no
    /// step for. Use it where the number is doing something the scale cannot,
    /// such as aligning to a fixed asset.
    Px(f32),
}

impl Space {
    /// Resolves the step against a theme: its spacing scale, scaled by its
    /// [`Density`].
    ///
    /// A named step is theme identity times the running density, so asking an
    /// app for a compact layout tightens the space between controls by the
    /// same factor it tightens the controls. [`Space::Px`] is exempt: it means
    /// exactly that many pixels, which is the whole point of the escape hatch.
    pub fn resolve(self, theme: &dyn Theme) -> f32 {
        if let Space::Px(px) = self {
            return px;
        }
        let spacing = theme.spacing();
        let step = match self {
            Space::Xs => spacing.xs,
            Space::Sm => spacing.sm,
            Space::Md => spacing.md,
            Space::Lg => spacing.lg,
            Space::Xl => spacing.xl,
            Space::Xxl => spacing.xxl,
            Space::Px(px) => px,
        };
        step * theme.density().scale
    }

    /// Resolves the step against the ambient theme.
    pub fn resolve_current(self) -> f32 {
        match self {
            Space::Px(px) => px,
            step => step.resolve(&*ThemeContext::current_theme()),
        }
    }
}

/// Theme border radii (in logical pixels).
#[derive(Debug, Clone)]
pub struct ThemeRadii {
    /// No rounding.
    pub none: f32,
    /// Small rounding (2px).
    pub sm: f32,
    /// Medium rounding (4px).
    pub md: f32,
    /// Large rounding (8px).
    pub lg: f32,
    /// Extra large rounding (12px).
    pub xl: f32,
    /// Full/pill rounding (9999px).
    pub full: f32,
}

impl Default for ThemeRadii {
    fn default() -> Self {
        Self {
            none: 0.0,
            sm: 4.0,
            md: 6.0,
            lg: 8.0,
            xl: 12.0,
            full: 9999.0,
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
pub struct ThemeTiming {
    /// Barely a pause — a hint that the interface waited at all.
    pub fast: Duration,
    /// The default hesitation before a hover commits, as a submenu opens.
    pub normal: Duration,
    /// A forgiving pause, long enough to cross a gap without losing what you left.
    pub slow: Duration,
    /// How long the pointer must rest on a trigger before its tooltip appears.
    ///
    /// Off the fast/normal/slow scale on purpose: a tooltip waits far longer
    /// than any other delay, because it must not fire on a pointer passing
    /// through.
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
/// let focus = FocusRingTheme {
///     width: 3.0,
///     offset: 2.0,
///     color: Color::hex(0x007AFF).with_alpha(0.5),
///     corner_radius_offset: 2.0,
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone)]
pub struct FocusRingTheme {
    /// How the focus indicator is rendered.
    pub style: FocusIndicatorStyle,
    /// Width of the focus ring border (or underline thickness).
    pub width: f32,
    /// Offset from the element edge (positive = outward). Only used for `Ring`.
    pub offset: f32,
    /// Color of the focus indicator.
    pub color: Color,
    /// Color for destructive/danger elements (e.g., delete buttons).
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
pub enum InteractionFeedback {
    /// Darken or lighten the background on hover/press (macOS/Windows default).
    #[default]
    Tint,
    /// Scale down slightly on press (iOS style).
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

/// Spacing density and minimum touch/click target sizing.
///
/// - **`scale`** is advisory: widgets apply it selectively to padding, gap,
///   and min-height. Not all dimensions should scale uniformly — compact
///   menus differ from dialog buttons.
/// - **`min_target_size`** is an accessibility requirement (WCAG 2.5.8 Target
///   Size (Minimum)). Interactive widgets floor their root view at this size
///   in both dimensions with `min_width`/`min_height`, which guarantees it
///   rather than checking for it: a control's laid-out size is not known
///   until after `build()` returns. The floor goes on the row that carries
///   the click, not on the drawn control, so a 18px checkbox still draws at
///   18px inside a 24px target. `tests/target_size.rs` lays each interactive
///   widget out and proves the floor holds.
///
/// iOS requires 44pt touch targets, Android 48dp, macOS is comfortable at 24px,
/// and Windows has compact/normal/expanded modes. The `scale` multiplier adjusts
/// padding, gap, and min-height proportionally.
///
/// Text has its own axis, [`text`](Self::text), because spacing and type
/// density are independent decisions: a theme can pack controls tighter
/// without shrinking type, or shrink control text without changing spacing.
/// Each [`TextTier`] declares how far it moves per step, so compact takes
/// body 14 → 13 while a page title stays at 22.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Density {
    /// Multiplier applied to padding, gap, and min-height (1.0 = default).
    pub scale: f32,
    /// Minimum interactive target size in logical pixels.
    pub min_target_size: f32,
    /// How the type ramp steps.
    pub text: TextDensity,
}

impl Default for Density {
    fn default() -> Self {
        Self {
            scale: 1.0,
            min_target_size: 24.0,
            text: TextDensity::Standard,
        }
    }
}

/// How far the type ramp steps from its authored sizes.
///
/// A tier moves by its [`density_step`](TextTierStyle::density_step) per
/// step, in the direction named here; pinned tiers do not move at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextDensity {
    /// One step smaller: dense tables, tool palettes, inspector panels.
    Compact,
    /// The sizes as the theme wrote them.
    #[default]
    Standard,
    /// One step larger: reading-heavy or touch-first surfaces.
    Comfortable,
}

impl TextDensity {
    /// The signed step count: −1, 0, or +1.
    pub fn step(self) -> f32 {
        match self {
            TextDensity::Compact => -1.0,
            TextDensity::Standard => 0.0,
            TextDensity::Comfortable => 1.0,
        }
    }
}

/// Shape language for controls beyond simple corner radius.
///
/// macOS uses rounded rectangles, iOS uses pill/capsule shapes, Material uses
/// a shape token system, and some designs use sharp corners or superellipses.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// Superellipse (Apple's actual shape — smoother than circular arcs).
    Squircle {
        /// Approximate corner radius.
        radius: f32,
    },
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
pub enum ElevationStyle {
    /// Drop shadow with softness and offset (macOS default).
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
pub struct ShadowPreset {
    /// Blur radius in logical pixels.
    pub softness: f32,
    /// Shadow color (typically black at varying alpha).
    pub color: Color,
    /// Offset `[x, y]` in logical pixels.
    pub offset: [f32; 2],
}

impl ShadowPreset {
    /// No shadow (zero softness, transparent color).
    pub const NONE: Self = Self {
        softness: 0.0,
        color: Color::TRANSPARENT,
        offset: [0.0, 0.0],
    };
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
pub enum SeparatorStyle {
    /// Full-width line (Android, Windows).
    #[default]
    FullWidth,
    /// Inset from the leading edge (iOS style).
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
pub enum TextFieldVariant {
    /// Bordered rectangle (macOS default).
    #[default]
    Outlined,
    /// Bottom border only (Windows Fluent).
    Underlined,
    /// Filled background with no visible border (Material filled).
    Filled,
}

/// A role in the type ramp.
///
/// Tiers are named for what the text *is*, not how big it is, so a theme can
/// reshape every size while widgets and labels keep asking for the same
/// thing. From largest to smallest at the neutral ramp:
///
/// | Tier | Role | Neutral size |
/// |------|------|-------------:|
/// | `Display` | Hero numbers, splash screens | 28 |
/// | `Title` | Page title, one per screen | 22 |
/// | `Subtitle` | Dialog and sheet titles, card leads | 18 |
/// | `Heading` | Section heading | 16 |
/// | `Subheading` | Emphasized body: row titles, form group labels | 14 |
/// | `Body` | Reading text | 14 |
/// | `Control` | Text inside controls: buttons, fields, tabs | 14 |
/// | `Callout` | Chrome one step under body: toolbars, table headers, chips | 13 |
/// | `Caption` | Secondary description, tooltips, status text | 12 |
/// | `Footnote` | Smallest legible label: badges, menu section headers | 11 |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextTier {
    /// Hero numbers, splash screens.
    Display,
    /// Page title, one per screen.
    Title,
    /// Dialog and sheet titles, card leads.
    Subtitle,
    /// Section heading.
    Heading,
    /// Emphasized body: row titles, form group labels.
    Subheading,
    /// Reading text.
    Body,
    /// Text inside controls: buttons, fields, tabs.
    Control,
    /// Chrome one step under body: toolbars, table headers, chips.
    Callout,
    /// Secondary description, tooltips, status text.
    Caption,
    /// Smallest legible label: badges, menu section headers.
    Footnote,
}

impl TextTier {
    /// Every tier, largest first.
    pub const ALL: [TextTier; 10] = [
        TextTier::Display,
        TextTier::Title,
        TextTier::Subtitle,
        TextTier::Heading,
        TextTier::Subheading,
        TextTier::Body,
        TextTier::Control,
        TextTier::Callout,
        TextTier::Caption,
        TextTier::Footnote,
    ];

    /// The tier's name in lowercase, as used in docs and demos.
    pub fn name(self) -> &'static str {
        match self {
            TextTier::Display => "display",
            TextTier::Title => "title",
            TextTier::Subtitle => "subtitle",
            TextTier::Heading => "heading",
            TextTier::Subheading => "subheading",
            TextTier::Body => "body",
            TextTier::Control => "control",
            TextTier::Callout => "callout",
            TextTier::Caption => "caption",
            TextTier::Footnote => "footnote",
        }
    }
}

/// Which of a theme's three weights a tier uses.
///
/// Tiers name a role rather than a number so a theme that only changes
/// `heading_weight` still gets every heading tier it expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextWeightRole {
    /// [`TypeScale::body_weight`].
    Body,
    /// [`TypeScale::heading_weight`].
    Heading,
    /// [`TypeScale::label_weight`].
    Label,
}

/// One tier of the ramp as a theme writes it, before density is applied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextTierStyle {
    /// Font size in logical pixels at standard text density.
    pub size: f32,
    /// Which theme weight the tier uses.
    pub weight: TextWeightRole,
    /// Line height as a multiple of the font size.
    pub line_height: f32,
    /// Letter spacing in logical pixels (negative tightens).
    pub letter_spacing: f32,
    /// Pixels the size moves per step of [`TextDensity`]. `0.0` pins the
    /// tier: large text has no reason to follow control density, and the
    /// smallest tier is already at the legibility floor.
    pub density_step: f32,
}

impl TextTierStyle {
    /// A tier at `size` with the given weight role, 1.2 line height, no
    /// tracking, and a 1px density step.
    pub const fn new(size: f32, weight: TextWeightRole) -> Self {
        Self {
            size,
            weight,
            line_height: 1.2,
            letter_spacing: 0.0,
            density_step: 1.0,
        }
    }

    /// Sets the line-height multiplier.
    pub const fn line_height(mut self, multiplier: f32) -> Self {
        self.line_height = multiplier;
        self
    }

    /// Sets the letter spacing in logical pixels.
    pub const fn letter_spacing(mut self, px: f32) -> Self {
        self.letter_spacing = px;
        self
    }

    /// Sets the pixels moved per density step; `0.0` pins the tier.
    pub const fn density_step(mut self, px: f32) -> Self {
        self.density_step = px;
        self
    }

    /// Pins the tier so density leaves it alone.
    pub const fn fixed(self) -> Self {
        self.density_step(0.0)
    }
}

/// A tier resolved against the theme's weights and density: the values a
/// widget hands to [`View`](lumina::View).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    /// Font size in logical pixels.
    pub size: f32,
    /// Font weight.
    pub weight: FontWeight,
    /// Line height in logical pixels.
    pub line_height: f32,
    /// Letter spacing in logical pixels.
    pub letter_spacing: f32,
}

impl TextStyle {
    /// Applies size, line height, weight, and letter spacing to a text view.
    pub fn apply(&self, view: View) -> View {
        let view = view
            .font_size(self.size)
            .line_height(self.line_height)
            .text_weight(self.weight);
        if self.letter_spacing != 0.0 {
            view.letter_spacing(self.letter_spacing)
        } else {
            view
        }
    }

    /// The same style at another size, leading scaled to match.
    ///
    /// This is what a widget's `.font_size()` override resolves through, so
    /// an app that asks for a 12px button label keeps the control tier's
    /// rhythm rather than a bare size.
    pub fn with_size(self, size: f32) -> Self {
        let ratio = if self.size > 0.0 {
            self.line_height / self.size
        } else {
            1.2
        };
        Self {
            size,
            line_height: size * ratio,
            ..self
        }
    }
}

/// Applies a resolved [`TextStyle`] in a [`View`] builder chain.
///
/// ```ignore
/// View::new().text("Save").typography(theme.text_style(TextTier::Control))
/// ```
pub trait StyledText: Sized {
    /// Sets font size, line height, weight, and letter spacing from `style`.
    fn typography(self, style: TextStyle) -> Self;

    /// Sets the typography of a tier of the ambient theme's ramp.
    ///
    /// The short form of `typography(theme.text_style(tier))`, and the reason
    /// a bare `font_size` is never the convenient choice.
    ///
    /// ```ignore
    /// View::new().text("Save").text_tier(TextTier::Control)
    /// ```
    fn text_tier(self, tier: TextTier) -> Self {
        let style = ThemeContext::current_theme().text_style(tier);
        self.typography(style)
    }
}

impl StyledText for View {
    fn typography(self, style: TextStyle) -> Self {
        style.apply(self)
    }
}

/// The ten tiers of a theme's ramp, indexed by [`TextTier`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeRamp([TextTierStyle; 10]);

impl TypeRamp {
    /// The neutral ramp shared by the built-in themes that have no platform
    /// metrics of their own.
    ///
    /// Leading loosens as text gets smaller and denser (display 1.15 →
    /// body 1.4) except inside controls, which stay at 1.2 so a label never
    /// pads its button. Large tiers are tracked slightly tight, footnote
    /// slightly loose, following what the eye reads as even spacing at each
    /// size.
    pub const fn neutral() -> Self {
        use TextWeightRole::{Body, Heading, Label};
        Self([
            TextTierStyle::new(28.0, Heading)
                .line_height(1.15)
                .letter_spacing(-0.5)
                .fixed(),
            TextTierStyle::new(22.0, Heading)
                .line_height(1.2)
                .letter_spacing(-0.25)
                .fixed(),
            TextTierStyle::new(18.0, Heading).line_height(1.25).fixed(),
            TextTierStyle::new(16.0, Heading).line_height(1.25),
            TextTierStyle::new(14.0, Label).line_height(1.4),
            TextTierStyle::new(14.0, Body).line_height(1.4),
            TextTierStyle::new(14.0, Body).line_height(1.2),
            TextTierStyle::new(13.0, Body).line_height(1.3),
            TextTierStyle::new(12.0, Body).line_height(1.35),
            TextTierStyle::new(11.0, Label)
                .line_height(1.3)
                .letter_spacing(0.3)
                .fixed(),
        ])
    }

    /// Returns the ramp with one tier replaced.
    pub const fn with(mut self, tier: TextTier, style: TextTierStyle) -> Self {
        self.0[tier as usize] = style;
        self
    }

    /// Returns the ramp with one tier's size replaced, keeping its weight
    /// role, leading, tracking, and density step.
    pub const fn with_size(mut self, tier: TextTier, size: f32) -> Self {
        self.0[tier as usize].size = size;
        self
    }
}

impl Default for TypeRamp {
    fn default() -> Self {
        Self::neutral()
    }
}

impl std::ops::Index<TextTier> for TypeRamp {
    type Output = TextTierStyle;

    fn index(&self, tier: TextTier) -> &TextTierStyle {
        &self.0[tier as usize]
    }
}

impl std::ops::IndexMut<TextTier> for TypeRamp {
    fn index_mut(&mut self, tier: TextTier) -> &mut TextTierStyle {
        &mut self.0[tier as usize]
    }
}

/// Font weights and the size ramp that vary by platform.
///
/// macOS favors medium/semibold weights, Windows uses regular/bold,
/// and mobile platforms support dynamic type scaling. The ramp carries a
/// [`TextTierStyle`] per [`TextTier`]; widgets and [`Label`](crate::layout::Label)
/// presets ask for a tier and receive a [`TextStyle`] resolved against the
/// theme's [`Density`] via [`TypeScale::resolve`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeScale {
    /// Font weight for body text (400 = regular, 500 = medium).
    pub body_weight: u16,
    /// Font weight for headings (600 = semibold, 700 = bold).
    pub heading_weight: u16,
    /// Font weight for labels and captions.
    pub label_weight: u16,
    /// Size, leading, tracking, and density response per tier.
    pub ramp: TypeRamp,
}

impl Default for TypeScale {
    fn default() -> Self {
        Self {
            body_weight: 400,
            heading_weight: 600,
            label_weight: 500,
            ramp: TypeRamp::neutral(),
        }
    }
}

impl TypeScale {
    /// The numeric weight a role maps to in this scale.
    pub fn weight(&self, role: TextWeightRole) -> u16 {
        match role {
            TextWeightRole::Body => self.body_weight,
            TextWeightRole::Heading => self.heading_weight,
            TextWeightRole::Label => self.label_weight,
        }
    }

    /// Resolves a tier against `density`: size stepped by the tier's
    /// `density_step`, line height in pixels, weight as a [`FontWeight`].
    pub fn resolve(&self, tier: TextTier, density: &Density) -> TextStyle {
        let t = self.ramp[tier];
        let size = t.size + t.density_step * density.text.step();
        TextStyle {
            size,
            weight: font_weight_from_u16(self.weight(t.weight)),
            line_height: size * t.line_height,
            letter_spacing: t.letter_spacing,
        }
    }
}

/// Converts a numeric font weight (100–900) to the nearest [`FontWeight`].
pub fn font_weight_from_u16(w: u16) -> FontWeight {
    match w {
        0..=150 => FontWeight::Thin,
        151..=250 => FontWeight::ExtraLight,
        251..=350 => FontWeight::Light,
        351..=450 => FontWeight::Normal,
        451..=550 => FontWeight::Medium,
        551..=650 => FontWeight::SemiBold,
        651..=750 => FontWeight::Bold,
        751..=850 => FontWeight::ExtraBold,
        _ => FontWeight::Black,
    }
}

/// Animation personality — how motion feels across the theme.
///
/// iOS uses responsive springs, Material uses emphasized easing,
/// and some UIs need snappier or more restrained motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionProfile {
    /// Spring response time in seconds (lower = snappier).
    pub spring_response: f32,
    /// Spring damping ratio (0–1, where 1.0 = critically damped).
    pub spring_damping: f32,
}

impl Default for MotionProfile {
    fn default() -> Self {
        Self {
            spring_response: 0.3,
            spring_damping: 1.0,
        }
    }
}

impl MotionProfile {
    /// The spring every interactive view animates with unless it sets its own.
    ///
    /// The app runner installs this as the renderer's default transition, so
    /// widgets never thread motion by hand; a view calls `.transition()` only
    /// to depart from the design language.
    pub fn transition(&self) -> Transition {
        Transition::response(self.spring_response, self.spring_damping)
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
    Color::srgba(
        surface.r + (tint.r - surface.r) * alpha,
        surface.g + (tint.g - surface.g) * alpha,
        surface.b + (tint.b - surface.b) * alpha,
        surface.a,
    )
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
    pub primary_background: Option<Color>,
    /// Primary variant hover background color.
    pub primary_hover: Option<Color>,
    /// Primary variant pressed background color.
    pub primary_pressed: Option<Color>,
    /// Primary variant text color.
    pub primary_text: Option<Color>,
    /// Primary variant border: `(width, color)`. `None` = no border (solid
    /// fill, the default idiom). For the "accent-rimmed face" idiom — the
    /// default-button style KDE Breeze uses — see `BreezeTheme`.
    pub primary_border: Option<(f32, Color)>,
    /// Secondary variant background color.
    pub secondary_background: Option<Color>,
    /// Secondary variant text color.
    pub secondary_text: Option<Color>,
    /// Secondary variant hover background. `None` = the rest face darkened
    /// 6% (default).
    pub secondary_hover: Option<Color>,
    /// Secondary variant pressed background. `None` = the rest face darkened
    /// 12% (default).
    pub secondary_pressed: Option<Color>,
    /// Secondary variant border. `None` = accent border at `border_width`
    /// (default).
    pub secondary_border: Option<(f32, Color)>,
    /// Danger variant background. `None` = solid error fill (default).
    pub danger_background: Option<Color>,
    /// Danger variant hover background. `None` = the rest face adjusted
    /// 10% toward the light/dark side (default).
    pub danger_hover: Option<Color>,
    /// Danger variant pressed background. `None` = the rest face darkened
    /// 20% (default).
    pub danger_pressed: Option<Color>,
    /// Danger variant text color. `None` = contrast text on the background
    /// (default).
    pub danger_text: Option<Color>,
    /// Danger variant border. `None` = no border (default).
    pub danger_border: Option<(f32, Color)>,
    /// Ghost variant text color (defaults to theme text color).
    pub ghost_text_color: Option<Color>,
    /// Ghost variant hover background.
    pub ghost_hover_background: Option<Color>,
    /// Ghost variant border color at rest (defaults to transparent — no border).
    pub ghost_border_color: Option<Color>,
    /// Disabled background color.
    pub disabled_background: Option<Color>,
    /// Disabled text color.
    pub disabled_text: Option<Color>,
    /// Ramp tier for the label.
    pub text: TextTier,
    /// Subtle vertical gradient strength on button backgrounds.
    ///
    /// `0.0` = flat solid color (macOS, Material). Positive values lighten the
    /// top edge relative to the background color (KDE Breeze style ~0.03).
    pub gradient_strength: f32,
    /// Decorated (gel) surface for the Primary variant. `None` = flat colors.
    pub primary_surface: Option<ButtonSurface>,
    /// Decorated (gel) surface for the Secondary variant. `None` = flat colors.
    pub secondary_surface: Option<ButtonSurface>,
    /// Decorated (gel) surface for the Danger variant. `None` = flat colors.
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
    pub background: Option<Color>,
    /// Border color when unfocused.
    pub border_color: Option<Color>,
    /// Border color when focused.
    pub focus_border_color: Option<Color>,
    /// Text color.
    pub text_color: Option<Color>,
    /// Placeholder text color.
    pub placeholder_color: Option<Color>,
    /// Selection background color.
    pub selection_color: Option<Color>,
    /// Cursor color.
    pub cursor_color: Option<Color>,
    /// Cursor width.
    pub cursor_width: f32,
    /// Cursor blink interval in milliseconds (0 = no blink). Default: 530ms (macOS).
    pub cursor_blink_ms: u64,
    /// Ramp tier for the field text.
    pub text: TextTier,
    /// Line height multiplier for multi-line text areas.
    /// `None` uses the [`TextTier::Body`] leading.
    pub line_height_multiplier: Option<f32>,
    /// Width of number input stepper buttons.
    pub stepper_width: f32,
    /// Glossy face for the field, replacing [`background`](Self::background).
    /// A sunken field is this gloss carrying an inset crease along its top
    /// inside edge.
    pub field_gloss: Option<Gloss>,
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
        }
    }
}

/// Checkbox widget theme configuration.
#[derive(Debug, Clone)]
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
    pub unchecked_background: Option<Color>,
    /// Unchecked border color.
    pub unchecked_border: Option<Color>,
    /// Checked background color.
    pub checked_background: Option<Color>,
    /// Check mark color.
    pub check_color: Option<Color>,
    /// Hover background color.
    pub hover_background: Option<Color>,
    /// Glossy face for the unchecked box, replacing
    /// [`unchecked_background`](Self::unchecked_background).
    pub unchecked_gloss: Option<Gloss>,
    /// Glossy face for the checked box, replacing
    /// [`checked_background`](Self::checked_background).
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
    pub on_color: Option<Color>,
    /// Track color when off.
    pub off_color: Option<Color>,
    /// Knob color.
    pub knob_color: Option<Color>,
    /// Track hover overlay color when off.
    pub off_hover_color: Option<Color>,
    /// Track hover color when on. `None` = auto-darken `on_color * 0.9`.
    pub on_hover_color: Option<Color>,
    /// Knob shadow blur radius. `0.0` disables the shadow entirely.
    pub knob_shadow_softness: f32,
    /// Knob shadow color.
    pub knob_shadow_color: Color,
    /// Knob shadow offset `[x, y]`.
    pub knob_shadow_offset: [f32; 2],
    /// Track corner radius. `None` = pill shape (`height / 2`).
    pub track_radius: Option<f32>,
    /// Knob corner radius. `None` = pill (`knob_height / 2`).
    pub knob_radius: Option<f32>,
    /// Track border width. `0.0` = no border.
    pub track_border_width: f32,
    /// Track border color when off (e.g. Windows 11 toggle border).
    pub off_border_color: Option<Color>,
    /// Track border color when on.
    pub on_border_color: Option<Color>,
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
        }
    }
}

/// Radio group widget theme configuration.
#[derive(Debug, Clone)]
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
    pub unchecked_border: Option<Color>,
    /// Selected circle border color.
    pub checked_border: Option<Color>,
    /// Inner dot color when selected.
    pub dot_color: Option<Color>,
    /// Hover background color.
    pub hover_color: Option<Color>,
    /// Corner radius for the outer shape. `None` = fully round (`circle_size / 2`).
    ///
    /// Set to `Some(2.0)` for square/geometric radio buttons that match a sharp
    /// design language, or leave `None` for the standard circular shape.
    pub corner_radius: Option<f32>,
    /// Corner radius for the inner dot. `None` = fully round (`dot_size / 2`).
    ///
    /// Typically matches the outer shape language — square outer → square dot.
    pub dot_corner_radius: Option<f32>,
    /// Glossy face for the outer circle. The radio has no background color
    /// field to replace — it is transparent by default — so a gloss here
    /// fills a circle that was previously outline-only.
    pub circle_gloss: Option<Gloss>,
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
            dot_color: None,        // Falls back to theme.colors.primary
            hover_color: None,
            corner_radius: None, // Fully round by default
            dot_corner_radius: None,
            circle_gloss: None,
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
pub struct ProgressTheme {
    /// Height of the progress bar track.
    pub bar_height: f32,
    /// Corner radius of the progress bar.
    pub bar_radius: f32,
    /// Track (unfilled) background color.
    pub track_color: Option<Color>,
    /// Fill (progress) color.
    pub fill_color: Option<Color>,
    /// Glossy face for the track, replacing [`track_color`](Self::track_color).
    pub track_gloss: Option<Gloss>,
    /// Glossy face for the filled portion, replacing
    /// [`fill_color`](Self::fill_color).
    pub fill_gloss: Option<Gloss>,
    /// Border drawn around the track. `0.0` width = no border.
    pub track_border: (f32, Color),
    /// Spinner diameter.
    pub spinner_size: f32,
    /// Spinner stroke width (dot diameter for [`SpinnerStyle::Dots`],
    /// ring thickness for [`SpinnerStyle::Arc`]).
    pub spinner_stroke_width: f32,
    /// Spinner color.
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
/// visual changes. For example, a macOS-style theme can make the thumb grow
/// and switch to a glass material when the user presses it.
///
/// # Simple Usage
///
/// ```ignore
/// // Flat theme: same thumb in all states
/// SliderTheme {
///     thumb: InteractionStates::uniform(ThumbVisuals::solid(16.0, Color::WHITE)),
///     ..Default::default()
/// }
/// ```
///
/// # macOS-Style
///
/// ```ignore
/// // Thumb grows and becomes glass on press
/// SliderTheme {
///     thumb: InteractionStates {
///         idle: ThumbVisuals::solid(20.0, Color::WHITE),
///         hover: None,
///         pressed: Some(ThumbVisuals::glass(26.0, 10.0, Color::srgba(1.0, 1.0, 1.0, 0.3))),
///         disabled: None,
///         focused: None,
///     },
///     ..Default::default()
/// }
/// ```
#[derive(Debug, Clone)]
pub struct SliderTheme {
    /// Track height.
    pub track_height: f32,
    /// Track corner radius.
    pub track_radius: f32,
    /// Track background color (unfilled portion).
    pub track_background: Option<Color>,
    /// Track fill color (filled portion).
    pub track_fill: Option<Color>,
    /// Thumb visuals for each interaction state.
    pub thumb: InteractionStates<ThumbVisuals>,
}

impl Default for SliderTheme {
    fn default() -> Self {
        Self {
            track_height: 4.0,
            track_radius: 2.0,
            track_background: None,
            track_fill: None, // Uses theme.colors.primary
            thumb: InteractionStates::uniform(ThumbVisuals::solid(16.0, Color::WHITE)),
        }
    }
}

/// Label widget theme configuration.
///
/// Sizes come from the theme's [`TypeScale`] ramp; this struct carries only
/// the colors a theme may pin instead of deriving from [`ThemeColors`].
#[derive(Debug, Clone, Default)]
pub struct LabelTheme {
    /// Primary text color.
    pub color: Option<Color>,
    /// Secondary/muted text color.
    pub secondary_color: Option<Color>,
}

/// Panel/Card widget theme configuration.
#[derive(Debug, Clone)]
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
    pub background: Option<Color>,
    /// Border color.
    pub border_color: Option<Color>,
    /// Shadow softness (0 = no shadow).
    pub shadow: f32,
    /// Shadow color.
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
    pub material: Option<Material>,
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
        }
    }
}

/// List widget theme configuration.
#[derive(Debug, Clone)]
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
    /// by this many logical pixels on each side (Apple-style menus use ~4px).
    /// Set to `0.0` for full-bleed highlights.
    pub highlight_inset: f32,
    /// Item background on hover.
    pub hover_background: Option<Color>,
    /// Selected item background.
    pub selected_background: Option<Color>,
    /// Glossy face for the selected item, replacing
    /// [`selected_background`](Self::selected_background).
    pub selected_gloss: Option<Gloss>,
    /// Selected item text color.
    pub selected_text: Option<Color>,
    /// Stripe alternate rows.
    pub striped: bool,
    /// Stripe color.
    pub stripe_color: Option<Color>,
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
    pub shadow_color: Color,
    /// Menu background color (falls back to `ThemeColors::surface`).
    pub background: Option<Color>,
    /// Optional multi-stop gradient rendered as the menu container's inline
    /// gradient — e.g. Aqua's pinstripes via a px-period repeating gradient.
    ///
    /// Composes with the theme border and shadow (unlike [`Self::material`],
    /// which takes over the whole surface treatment). Painted over
    /// [`Self::background`], so an opaque gradient replaces it visually.
    pub background_gradient: Option<lumina::GradientDefinition>,
    /// Menu border color (falls back to `ThemeColors::border`).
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
    /// by this many logical pixels on each side (Apple-style menus use ~4px).
    /// Set to `0.0` for full-bleed highlights.
    pub highlight_inset: f32,
    /// Item background on hover (falls back to `ThemeColors::hover_overlay`).
    pub hover_background: Option<Color>,
    /// Selected/active item background (falls back to `ThemeColors::primary`).
    pub selected_background: Option<Color>,
    /// Selected/active item text color.
    pub selected_text: Option<Color>,

    // Shortcut text
    /// Color for right-aligned shortcut text (falls back to `ThemeColors::text_secondary`).
    pub shortcut_color: Option<Color>,
    /// Shortcut text color when the item is highlighted (hover/selected/submenu-open).
    /// Falls back to `selected_text` at 70% alpha.
    pub selected_shortcut_color: Option<Color>,

    // Chevron
    /// Color for submenu chevron indicator in normal state (falls back to `shortcut_color`).
    pub chevron_color: Option<Color>,
    /// Chevron color when the item is highlighted (falls back to `selected_text`).
    pub selected_chevron_color: Option<Color>,

    // Separator
    /// Height of separator lines.
    pub separator_height: f32,
    /// Separator color (falls back to `ThemeColors::border`).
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
            selected_background: None,
            selected_text: None,

            shortcut_color: None,
            selected_shortcut_color: None,

            chevron_color: None,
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
#[cfg(feature = "overlays")]
#[derive(Debug, Clone)]
pub struct ContextMenuTheme {
    /// Preferred placement relative to the click position.
    ///
    /// `BottomStart` (default) opens the menu with the cursor at the top-left
    /// corner, matching macOS behavior. Use `BottomEnd` for RTL layouts.
    pub placement: crate::overlay::Alignment,

    /// Offset from the click position in pixels (default: 0.0).
    pub offset: f32,

    /// Whether to flip placement when clipped by the viewport (default: true).
    pub flip: bool,
}

#[cfg(feature = "overlays")]
impl Default for ContextMenuTheme {
    fn default() -> Self {
        Self {
            placement: crate::overlay::Alignment::BottomStart,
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
pub struct MenuBarTheme {
    /// Height of the menu bar.
    pub height: f32,
    /// Background color (falls back to `ThemeColors::surface`).
    pub background: Option<Color>,
    /// Bottom border width.
    pub border_width: f32,
    /// Bottom border color (falls back to `ThemeColors::border`).
    pub border_color: Option<Color>,
    /// Horizontal padding per title.
    pub title_padding_horizontal: f32,
    /// Ramp tier for title labels.
    pub title_text: TextTier,
    /// Title text color (falls back to `ThemeColors::text`).
    pub title_color: Option<Color>,
    /// Background color when the title's menu is open.
    pub active_background: Option<Color>,
    /// Text color when the title's menu is open.
    pub active_text: Option<Color>,
    /// Background color on hover (falls back to `ThemeColors::hover_overlay`).
    pub hover_background: Option<Color>,
    /// Gap between title items.
    pub gap: f32,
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
        }
    }
}

/// Select (dropdown) widget theme configuration.
///
/// The trigger button takes its field chrome (height, border, padding) from
/// [`TextInputTheme`] and the menu items theirs from [`ListTheme`]; this
/// holds what is the select's own.
#[derive(Debug, Clone)]
pub struct SelectTheme {
    /// Minimum width of the trigger in its field form, so a short value
    /// still reads as a field beside the inputs around it. A trigger built
    /// for a toolbar ignores this and sizes to its value.
    pub trigger_min_width: f32,
}

impl Default for SelectTheme {
    fn default() -> Self {
        Self {
            trigger_min_width: 180.0,
        }
    }
}

/// Tabs widget theme configuration.
#[derive(Debug, Clone)]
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
    pub indicator_color: Option<Color>,
    /// Active tab text color.
    pub active_text: Option<Color>,
    /// Inactive tab text color.
    pub inactive_text: Option<Color>,
    /// Tab hover background.
    pub hover_background: Option<Color>,
    /// Top edge border for the tab bar container.
    ///
    /// `Some((width, color))` draws a rule along that edge; `None` draws nothing.
    /// The default leaves all four edges unset, producing the clean
    /// VSCode-style look where the active indicator strip carries the structure
    /// on its own. Themes that want a divider beneath the bar should set
    /// [`border_bottom`](Self::border_bottom); themes that want a full
    /// enclosing box can set all four edges.
    pub border_top: Option<(f32, Color)>,
    /// Right edge border for the tab bar container. See [`border_top`](Self::border_top).
    pub border_right: Option<(f32, Color)>,
    /// Bottom edge border for the tab bar container. See [`border_top`](Self::border_top).
    pub border_bottom: Option<(f32, Color)>,
    /// Left edge border for the tab bar container. See [`border_top`](Self::border_top).
    pub border_left: Option<(f32, Color)>,
    /// Corner radius for the indicator.
    pub indicator_radius: f32,
    /// Glossy face for the active tab, drawn behind its label.
    ///
    /// Tabs are bodyless by default — the indicator strip carries the active
    /// state on its own. A theme that gives the active tab a raised body sets
    /// this together with [`tab_corner_radii`](Self::tab_corner_radii), and
    /// usually zeroes [`indicator_height`](Self::indicator_height).
    pub active_gloss: Option<Gloss>,
    /// Per-corner radii `[top-left, top-right, bottom-right, bottom-left]` for
    /// a tab body. Only consulted when [`active_gloss`](Self::active_gloss) is
    /// set; a folder-tab look rounds the top two and leaves the bottom square.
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
            tab_corner_radii: [0.0; 4],
            text: TextTier::Control,
        }
    }
}

/// Toast notification theme configuration.
#[derive(Debug, Clone)]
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
    pub background: Option<Color>,
    /// Text color.
    pub text_color: Option<Color>,
    /// Shadow softness.
    pub shadow: f32,
    /// Shadow color.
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
    pub info_background: Option<Color>,
    /// Background for success variant (None = use `background`).
    pub success_background: Option<Color>,
    /// Background for warning variant (None = use `background`).
    pub warning_background: Option<Color>,
    /// Background for error variant (None = use `background`).
    pub error_background: Option<Color>,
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
        }
    }
}

/// ScrollView widget theme configuration.
#[derive(Debug, Clone)]
pub struct ScrollViewTheme {
    /// Scrollbar width.
    pub scrollbar_width: f32,
    /// Minimum scrollbar thumb height.
    pub min_thumb_height: f32,
    /// Scrollbar corner radius.
    pub scrollbar_radius: f32,
    /// Track color.
    pub track_color: Option<Color>,
    /// Thumb color.
    pub thumb_color: Option<Color>,
    /// Thumb color on hover.
    pub thumb_hover_color: Option<Color>,
    /// Glossy face for the track, replacing [`track_color`](Self::track_color).
    pub track_gloss: Option<Gloss>,
    /// Glossy face for the thumb, replacing [`thumb_color`](Self::thumb_color).
    pub thumb_gloss: Option<Gloss>,
    /// Glossy face for the thumb on hover, replacing
    /// [`thumb_hover_color`](Self::thumb_hover_color). Falls back to
    /// [`thumb_gloss`](Self::thumb_gloss) when unset.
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
pub struct SplitViewTheme {
    /// Width of the divider bar in logical pixels.
    pub divider_width: f32,
    /// Divider background color.
    pub divider_color: Option<Color>,
    /// Divider color when hovered.
    pub divider_hover_color: Option<Color>,
    /// Divider color when being dragged.
    pub divider_drag_color: Option<Color>,
    /// Whether to show a grab handle (dots/lines) on the divider.
    pub show_handle: bool,
    /// Color of the handle indicator dots/line.
    pub handle_color: Option<Color>,
    /// Handle length (height for horizontal divider, width for vertical).
    pub handle_length: f32,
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
        }
    }
}

/// Table / data grid theme configuration.
#[derive(Debug, Clone)]
pub struct TableTheme {
    /// Background color for the header row.
    pub header_background: Option<Color>,
    /// Text color for header labels.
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
    pub border_color: Option<Color>,
    /// Border width for grid lines.
    pub border_width: f32,
    /// Whether to stripe alternate rows.
    pub striped: bool,
    /// Stripe color for alternate rows.
    pub stripe_color: Option<Color>,
    /// Width of the invisible resize handle between header columns.
    pub resize_handle_width: f32,
    /// Color of the resize handle on hover.
    pub resize_handle_color: Option<Color>,
    /// Color of sort direction indicator arrows.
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
pub struct DragTheme {
    /// Opacity of the drag preview overlay (0.0–1.0).
    pub preview_opacity: f32,
    /// Border color applied to valid drop targets when a drag hovers over them.
    pub drop_highlight_color: Option<Color>,
    /// Border width for the drop target highlight.
    pub drop_highlight_border_width: f32,
    /// Background alpha multiplier for drop target highlight.
    pub drop_highlight_background_alpha: f32,
    /// Glow softness for the drop target highlight shadow.
    pub drop_highlight_glow: f32,
    /// Color used to indicate an invalid drop target or cancelled drag.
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
    pub background: Option<Color>,
    /// Title text color override (None = text).
    pub title_color: Option<Color>,
    /// Body text color override (None = text_secondary).
    pub body_color: Option<Color>,
    /// Border color override (None = border).
    pub border_color: Option<Color>,
    /// Border width.
    pub border_width: f32,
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
        }
    }
}

/// Badge and chip widget theme configuration.
///
/// Badges are small inline labels for counts and status. Chips are interactive
/// tags for filters and selections. They share a theme struct because they have
/// similar sizing properties.
#[derive(Debug, Clone)]
pub struct BadgeTheme {
    /// Badge height.
    pub height: f32,
    /// Horizontal padding.
    pub padding_horizontal: f32,
    /// Corner radius. `None` = pill shape (`height / 2`).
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
pub struct ToolbarTheme {
    /// Toolbar height.
    pub height: f32,
    /// Background color (falls back to `ThemeColors::surface`).
    pub background: Option<Color>,
    /// Bottom border width.
    pub border_width: f32,
    /// Bottom border color (falls back to `ThemeColors::border`).
    pub border_color: Option<Color>,
    /// Gap between items.
    pub item_gap: f32,
    /// Horizontal padding of the bar.
    pub padding_horizontal: f32,
    /// Separator line color (falls back to `ThemeColors::divider`).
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
    pub active_background: Option<Color>,
    /// Label color of an engaged toggle item (falls back to
    /// `ThemeColors::text`, which suits the low-alpha default fill; a theme
    /// filling with a solid accent wants its own contrasting color here).
    pub active_text: Option<Color>,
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
        }
    }
}

/// Status bar widget theme configuration.
#[derive(Debug, Clone)]
pub struct StatusBarTheme {
    /// Bar height.
    pub height: f32,
    /// Background color (falls back to `ThemeColors::surface`).
    pub background: Option<Color>,
    /// Top border width.
    pub border_width: f32,
    /// Top border color (falls back to `ThemeColors::border`).
    pub border_color: Option<Color>,
    /// Text color (falls back to `ThemeColors::text_secondary`).
    pub text_color: Option<Color>,
    /// Horizontal padding.
    pub padding_horizontal: f32,
    /// Ramp tier for status text.
    pub text: TextTier,
    /// Gap between items in a section.
    pub item_gap: f32,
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
        }
    }
}

/// Tooltip theme configuration.
#[derive(Debug, Clone)]
pub struct TooltipTheme {
    /// Background color (falls back to `ThemeColors::surface_elevated`).
    pub background: Option<Color>,
    /// Text color (falls back to `ThemeColors::text`).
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
    pub border_color: Option<Color>,
    /// Base width of the callout pointer, or `None` for one and a half
    /// times `arrow_size`.
    pub arrow_width: Option<f32>,
    /// When `Some`, the tooltip draws this material (e.g.
    /// [`Material::glass`]) in place of the style-level background and
    /// layers the theme's border and shadow onto it, as menus and panels
    /// do; the callout shape masks the material's backdrop like any other.
    /// A theme whose material carries its own rim or shadow declares those
    /// as zero.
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
pub struct PopoverTheme {
    /// Background color (falls back to `ThemeColors::surface_elevated`).
    pub background: Option<Color>,
    /// Border width. `0.0` = no border; the shadow carries depth alone.
    pub border_width: f32,
    /// Border color (falls back to `ThemeColors::border`).
    pub border_color: Option<Color>,
    /// Corner radius.
    pub corner_radius: f32,
    /// Shadow level.
    pub shadow_level: ShadowLevel,
    /// Inner padding around the content.
    pub padding: f32,
    /// Minimum panel width. `0.0` = intrinsic content width.
    pub min_width: f32,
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
        }
    }
}

/// Keyboard shortcut display theme configuration.
#[derive(Debug, Clone)]
pub struct ShortcutTheme {
    /// Ramp tier for shortcut labels.
    pub text: TextTier,
    /// Ramp tier for the shortcut overlay's title.
    pub overlay_title: TextTier,
    /// Text color for shortcut labels (falls back to `ThemeColors::text_secondary`).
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

/// Metrics for small icon buttons (close, clear, disclosure chevrons).
///
/// Used for inline action buttons that display a single glyph rather than text.
/// The visual size should be proportional to surrounding content — do NOT inflate
/// to touch-target minimums (44pt is for mobile touch interfaces, not desktop).
///
/// On hover, the visible area gets a subtle circular background. The glyph is
/// centered within `visual_size`.
#[derive(Debug, Clone)]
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
        validate_glosses([&self.field_gloss]);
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
        validate_glosses([&self.circle_gloss]);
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
        assert_positive!(self.height);
        assert_non_negative!(self.border_width, self.title_padding_horizontal, self.gap,);
    }
}

#[cfg(feature = "overlays")]
impl SelectTheme {
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.trigger_min_width);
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
        validate_glosses([&self.active_gloss]);
        for (width, _) in [
            &self.border_top,
            &self.border_right,
            &self.border_bottom,
            &self.border_left,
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

impl IconButtonMetrics {
    #[allow(dead_code)] // accessed piecemeal, no centralized from_theme yet
    pub(crate) fn debug_validate(&self) {
        assert_positive!(self.visual_size);
        assert_non_negative!(self.corner_radius);
        assert_unit!(self.hover_opacity);
    }
}

impl ThemeSpacing {
    #[allow(dead_code)] // accessed piecemeal, no centralized from_theme yet
    pub(crate) fn debug_validate(&self) {
        assert_non_negative!(self.xs, self.sm, self.md, self.lg, self.xl, self.xxl);
    }
}

impl ThemeRadii {
    #[allow(dead_code)] // accessed piecemeal, no centralized from_theme yet
    pub(crate) fn debug_validate(&self) {
        assert_non_negative!(self.sm, self.md, self.lg);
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
    fn spacing(&self) -> &ThemeSpacing;

    /// Get theme border radii.
    fn radii(&self) -> &ThemeRadii;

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
    #[cfg(feature = "overlays")]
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

    /// Resolved text style for a tier at this theme's density.
    ///
    /// This is how widgets and [`Label`](crate::layout::Label) presets ask
    /// for text: the tier names the role, the theme supplies size, weight,
    /// leading, and tracking.
    fn text_style(&self, tier: TextTier) -> TextStyle {
        self.type_scale().resolve(tier, &self.density())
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

/// The default theme implementation.
///
/// Each field can be customized individually while leaving others at defaults:
///
/// ```ignore
/// use lumina_widgets::{DefaultTheme, ButtonTheme, ThemeColors};
/// use lumina::Color;
///
/// let theme = DefaultTheme {
///     colors: ThemeColors {
///         primary: Color::hex(0x7C3AED),  // Purple brand
///         ..Default::default()
///     },
///     button: ButtonTheme {
///         corner_radius: 20.0,  // Pill-shaped buttons
///         ..Default::default()
///     },
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone)]
pub struct DefaultTheme {
    /// Colors for this theme.
    pub colors: ThemeColors,
    /// Spacing values.
    pub spacing: ThemeSpacing,
    /// Border radii.
    pub radii: ThemeRadii,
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
        let text_tertiary = Color::hex(0x94A3B8); // Slate-400
        let border = Color::BLACK.with_alpha(0.12);
        let divider = Color::BLACK.with_alpha(0.06);
        let disabled_bg = Color::hex(0xE2E8F0); // Slate-200
        let disabled_text = Color::hex(0x94A3B8); // Slate-400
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
                success: Color::hex(0x059669), // Emerald-600
                warning: Color::hex(0xD97706), // Amber-600
                border,
                divider,
                focus_ring: accent.with_alpha(0.5),
                selection: accent.with_alpha(0.25),
                hover_overlay,
                press_overlay: Color::BLACK.with_alpha(0.08),
            },
            spacing: ThemeSpacing::default(),
            radii: ThemeRadii::default(),
            timing: ThemeTiming::default(),
            focus_ring: FocusRingTheme {
                color: accent.with_alpha(0.5),
                danger_color: Color::hex(0xDC2626).with_alpha(0.4),
                ..Default::default()
            },
            button: ButtonTheme {
                primary_background: Some(accent),
                primary_hover: Some(accent_hover),
                primary_pressed: Some(accent_pressed),
                primary_text: Some(Color::WHITE),
                secondary_background: Some(Color::TRANSPARENT),
                secondary_text: Some(accent),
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
                stripe_color: Some(Color::BLACK.with_alpha(0.02)),
                resize_handle_color: Some(accent.with_alpha(0.4)),
                sort_indicator_color: Some(text_secondary),
                ..Default::default()
            },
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
        theme.colors.primary = accent;
        theme.colors.focus_ring = accent.with_alpha(0.5);
        theme.colors.selection = accent.with_alpha(0.25);
        theme.focus_ring.color = accent.with_alpha(0.5);
        theme.button.primary_background = Some(accent);
        theme.button.secondary_text = Some(accent);
        theme.button.primary_hover = Some(Color::linear_rgb(
            accent.r * 0.85,
            accent.g * 0.85,
            accent.b * 0.85,
        ));
        theme.button.primary_pressed = Some(Color::linear_rgb(
            accent.r * 0.70,
            accent.g * 0.70,
            accent.b * 0.70,
        ));
        theme.checkbox.checked_background = Some(accent);
        theme.slider.track_fill = Some(accent);
        theme.text_input.focus_border_color = Some(accent);
        theme.text_input.cursor_color = Some(accent);
        theme.text_input.selection_color = Some(accent.with_alpha(0.25));
        theme.list.selected_background = Some(accent);
        theme.tabs.indicator_color = Some(accent);
        theme.tabs.active_text = Some(accent);
        theme.menu.hover_background = Some(accent);
        theme.menu.selected_background = Some(accent);
        theme.toggle.on_color = Some(accent);
        theme.toggle.on_hover_color = Some(Color::linear_rgb(
            accent.r * 0.9,
            accent.g * 0.9,
            accent.b * 0.9,
        ));
        theme.radio.checked_border = Some(accent);
        theme.radio.dot_color = Some(accent);
        theme.progress.fill_color = Some(accent);
        theme.progress.spinner_color = Some(accent);
        theme
    }
}

impl Theme for DefaultTheme {
    fn colors(&self) -> &ThemeColors {
        &self.colors
    }

    fn spacing(&self) -> &ThemeSpacing {
        &self.spacing
    }

    fn radii(&self) -> &ThemeRadii {
        &self.radii
    }

    fn timing(&self) -> &ThemeTiming {
        &self.timing
    }

    fn focus_ring(&self) -> &FocusRingTheme {
        &self.focus_ring
    }

    fn button(&self) -> &ButtonTheme {
        &self.button
    }

    fn text_input(&self) -> &TextInputTheme {
        &self.text_input
    }

    fn checkbox(&self) -> &CheckboxTheme {
        &self.checkbox
    }

    fn slider(&self) -> &SliderTheme {
        &self.slider
    }

    fn label(&self) -> &LabelTheme {
        &self.label
    }

    fn panel(&self) -> &PanelTheme {
        &self.panel
    }

    fn list(&self) -> &ListTheme {
        &self.list
    }

    fn menu(&self) -> &MenuTheme {
        &self.menu
    }

    fn menu_bar(&self) -> &MenuBarTheme {
        &self.menu_bar
    }

    fn select(&self) -> &SelectTheme {
        &self.select
    }

    fn scroll_view(&self) -> &ScrollViewTheme {
        &self.scroll_view
    }

    fn tabs(&self) -> &TabsTheme {
        &self.tabs
    }

    fn toast(&self) -> &ToastTheme {
        &self.toast
    }

    fn toggle(&self) -> &ToggleTheme {
        &self.toggle
    }

    fn radio(&self) -> &RadioTheme {
        &self.radio
    }

    fn progress(&self) -> &ProgressTheme {
        &self.progress
    }

    fn split_view(&self) -> &SplitViewTheme {
        &self.split_view
    }

    fn table(&self) -> &TableTheme {
        &self.table
    }

    fn icon_button(&self) -> &IconButtonMetrics {
        &self.icon_button
    }

    fn widget_icons(&self) -> Option<crate::icons::WidgetIcons> {
        self.widget_icons
            .or_else(crate::icons::WidgetIcons::current)
    }

    fn set_widget_icons(&mut self, icons: crate::icons::WidgetIcons) {
        self.widget_icons = Some(icons);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_steps_scale_with_theme_density() {
        let mut theme = DefaultTheme::new();
        let base = theme.spacing().md;

        assert_eq!(Space::Md.resolve(&theme), base, "density 1.0 is identity");

        theme.density = Density {
            scale: 0.5,
            ..theme.density
        };
        assert_eq!(
            Space::Md.resolve(&theme),
            base * 0.5,
            "a compact app tightens the space between controls, not only the controls"
        );

        // The escape hatch means exactly what it says at any density.
        assert_eq!(Space::Px(6.0).resolve(&theme), 6.0);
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
        ] {
            assert_ne!(
                Space::Md.resolve(&*themed),
                Space::Md.resolve(&neutral),
                "theme kept the neutral spacing scale"
            );
        }
    }

    #[test]
    fn motion_profile_transition_is_the_profile_spring() {
        assert_eq!(
            EmberTheme::new().motion_profile().transition(),
            Transition::response(0.35, 0.85)
        );
        assert_eq!(
            MotionProfile::default().transition(),
            Transition::response(0.3, 1.0)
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
    fn slider_theme_macos_style() {
        // Demonstrate macOS-style configuration: thumb grows and becomes glass on press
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
        assert_eq!(tracked.colors().primary.r, untracked.colors().primary.r);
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
        assert!((result.r - surface.r).abs() < f32::EPSILON);
        assert!((result.g - surface.g).abs() < f32::EPSILON);
        assert!((result.b - surface.b).abs() < f32::EPSILON);
    }

    #[test]
    fn tonal_surface_negative_elevation_returns_surface() {
        let surface = Color::WHITE;
        let tint = Color::srgb(0.0, 0.0, 1.0);
        let result = tonal_surface(surface, tint, -5.0);
        assert!((result.r - surface.r).abs() < f32::EPSILON);
    }

    #[test]
    fn tonal_surface_positive_elevation_tints() {
        let surface = Color::WHITE;
        let tint = Color::srgb(0.0, 0.0, 1.0);
        let result = tonal_surface(surface, tint, 6.0);
        // At 6dp, alpha ≈ 10.8% → blue channel should increase, red/green decrease
        assert!(result.r < surface.r, "Red should decrease from white");
        assert!(result.b > 0.9, "Blue should stay high");
    }

    #[test]
    fn tonal_surface_higher_elevation_more_tint() {
        let surface = Color::WHITE;
        let tint = Color::srgb(0.0, 0.0, 1.0);
        let low = tonal_surface(surface, tint, 1.0);
        let high = tonal_surface(surface, tint, 24.0);
        // Higher elevation = more tint = lower red
        assert!(high.r < low.r, "Higher elevation should have more tint");
    }

    // =========================================================================
    // Theme Revamp §11 — Testing Strategy
    // =========================================================================

    /// WCAG contrast ratio between two colors.
    fn contrast_ratio(c1: Color, c2: Color) -> f32 {
        let l1 = c1.luminance();
        let l2 = c2.luminance();
        let (lighter, darker) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    /// Hue angle (0–360) from a Color.
    fn hue_angle(c: Color) -> f32 {
        let max = c.r.max(c.g).max(c.b);
        let min = c.r.min(c.g).min(c.b);
        let delta = max - min;
        if delta < 0.001 {
            return 0.0; // achromatic
        }
        let hue = if (max - c.r).abs() < 0.001 {
            60.0 * (((c.g - c.b) / delta) % 6.0)
        } else if (max - c.g).abs() < 0.001 {
            60.0 * (((c.b - c.r) / delta) + 2.0)
        } else {
            60.0 * (((c.r - c.g) / delta) + 4.0)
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

    // --- Accent Derivation Hue Tests ---

    #[test]
    fn accent_derivation_hue_consistency() {
        for (name, theme) in all_themes() {
            let c = theme.colors();
            let primary_hue = hue_angle(c.primary);

            // focus_ring has same RGB channels as primary (just with alpha)
            let focus_hue = hue_angle(Color::linear_rgb(
                c.focus_ring.r,
                c.focus_ring.g,
                c.focus_ring.b,
            ));
            assert!(
                hues_match(primary_hue, focus_hue, 5.0),
                "{name}: primary hue {primary_hue:.1} vs focus_ring hue {focus_hue:.1}"
            );

            // selection has same RGB channels as primary (just with alpha)
            let sel_hue = hue_angle(Color::linear_rgb(
                c.selection.r,
                c.selection.g,
                c.selection.b,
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
        Density {
            text,
            ..Density::default()
        }
    }

    #[test]
    fn neutral_ramp_descends_largest_first() {
        let ramp = TypeRamp::neutral();
        for pair in TextTier::ALL.windows(2) {
            assert!(
                ramp[pair[0]].size >= ramp[pair[1]].size,
                "{:?} ({}) should not be smaller than {:?} ({})",
                pair[0],
                ramp[pair[0]].size,
                pair[1],
                ramp[pair[1]].size
            );
        }
        assert_eq!(ramp[TextTier::Body].size, 14.0);
        assert_eq!(ramp[TextTier::Footnote].size, 11.0);
    }

    #[test]
    fn resolve_uses_the_theme_weight_for_each_role() {
        let scale = TypeScale {
            body_weight: 300,
            heading_weight: 800,
            label_weight: 500,
            ramp: TypeRamp::neutral(),
        };
        let d = Density::default();
        assert_eq!(scale.resolve(TextTier::Body, &d).weight, FontWeight::Light);
        assert_eq!(
            scale.resolve(TextTier::Title, &d).weight,
            FontWeight::ExtraBold
        );
        assert_eq!(
            scale.resolve(TextTier::Subheading, &d).weight,
            FontWeight::Medium
        );
    }

    #[test]
    fn resolve_turns_the_leading_ratio_into_pixels() {
        let scale = TypeScale::default();
        let d = Density::default();
        for tier in TextTier::ALL {
            let t = scale.ramp[tier];
            let r = scale.resolve(tier, &d);
            assert_eq!(r.size, t.size);
            assert!(
                (r.line_height - t.size * t.line_height).abs() < 1e-4,
                "{tier:?}"
            );
            assert_eq!(r.letter_spacing, t.letter_spacing);
        }
    }

    #[test]
    fn compact_steps_only_the_stepped_tiers() {
        let scale = TypeScale::default();
        let compact = density_with(TextDensity::Compact);
        let standard = Density::default();
        for tier in TextTier::ALL {
            let step = scale.ramp[tier].density_step;
            let expected = scale.ramp[tier].size - step;
            assert_eq!(scale.resolve(tier, &compact).size, expected, "{tier:?}");
            assert_eq!(
                scale.resolve(tier, &standard).size,
                scale.ramp[tier].size,
                "{tier:?}"
            );
        }
        assert_eq!(scale.resolve(TextTier::Body, &compact).size, 13.0);
        assert_eq!(scale.resolve(TextTier::Control, &compact).size, 13.0);
        assert_eq!(scale.resolve(TextTier::Title, &compact).size, 22.0);
        assert_eq!(scale.resolve(TextTier::Display, &compact).size, 28.0);
        assert_eq!(scale.resolve(TextTier::Footnote, &compact).size, 11.0);
    }

    #[test]
    fn comfortable_mirrors_compact() {
        let scale = TypeScale::default();
        let up = density_with(TextDensity::Comfortable);
        let down = density_with(TextDensity::Compact);
        for tier in TextTier::ALL {
            let base = scale.ramp[tier].size;
            let above = scale.resolve(tier, &up).size - base;
            let below = base - scale.resolve(tier, &down).size;
            assert_eq!(above, below, "{tier:?}");
        }
    }

    #[test]
    fn stepped_leading_follows_the_stepped_size() {
        let scale = TypeScale::default();
        let compact = density_with(TextDensity::Compact);
        let r = scale.resolve(TextTier::Body, &compact);
        let ratio = scale.ramp[TextTier::Body].line_height;
        assert!((r.line_height - 13.0 * ratio).abs() < 1e-4);
    }

    #[test]
    fn with_size_replaces_one_tier_and_keeps_the_rest() {
        let ramp = TypeRamp::neutral().with_size(TextTier::Control, 12.0);
        let neutral = TypeRamp::neutral();
        for tier in TextTier::ALL {
            if tier == TextTier::Control {
                assert_eq!(ramp[tier].size, 12.0);
                assert_eq!(ramp[tier].line_height, neutral[tier].line_height);
                assert_eq!(ramp[tier].weight, neutral[tier].weight);
            } else {
                assert_eq!(ramp[tier], neutral[tier], "{tier:?}");
            }
        }
    }

    #[test]
    fn with_replaces_the_whole_tier() {
        let style = TextTierStyle::new(30.0, TextWeightRole::Label)
            .line_height(1.1)
            .letter_spacing(-1.0)
            .fixed();
        let ramp = TypeRamp::neutral().with(TextTier::Display, style);
        assert_eq!(ramp[TextTier::Display], style);
        assert_eq!(ramp[TextTier::Title], TypeRamp::neutral()[TextTier::Title]);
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
            ("glass", Box::new(GlassTheme::new())),
            ("high-contrast", Box::new(HighContrastTheme::new())),
            ("aqua", Box::new(AquaTheme::new())),
            ("vista", Box::new(VistaTheme::new())),
            ("breeze", Box::new(BreezeTheme::new())),
            ("breeze-dark", Box::new(BreezeTheme::dark())),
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
    fn font_weight_from_u16_rounds_to_the_nearest_face() {
        assert_eq!(font_weight_from_u16(100), FontWeight::Thin);
        assert_eq!(font_weight_from_u16(350), FontWeight::Light);
        assert_eq!(font_weight_from_u16(400), FontWeight::Normal);
        assert_eq!(font_weight_from_u16(450), FontWeight::Normal);
        assert_eq!(font_weight_from_u16(500), FontWeight::Medium);
        assert_eq!(font_weight_from_u16(600), FontWeight::SemiBold);
        assert_eq!(font_weight_from_u16(700), FontWeight::Bold);
        assert_eq!(font_weight_from_u16(800), FontWeight::ExtraBold);
        assert_eq!(font_weight_from_u16(900), FontWeight::Black);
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
        assert!(bg_lum > 0.5, "from_boxed should default to light theme");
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
            (dark_colors.primary.r - ember_colors.primary.r).abs() < 0.01,
            "current_dark should return the registered dark theme (Ember), not ObsidianTheme. \
             Got primary.r={}, expected={}",
            dark_colors.primary.r,
            ember_colors.primary.r,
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
            (light_colors.primary.r - default_colors.primary.r).abs() < 0.01,
            "current_light should return the registered light theme (DefaultTheme), not FrostedTheme",
        );

        AMBIENT_THEME.with(|cell| *cell.borrow_mut() = None);
    }

    #[test]
    fn apply_color_scheme_uses_stored_pair() {
        let ctx = ThemeContext::new(FrostedTheme::new(), EmberTheme::new());

        // Start with light (default)
        let light_bg = ctx.get().colors().background;
        let light_lum = light_bg.luminance();
        assert!(light_lum > 0.5, "Should start with light theme");

        // Switch to dark — should use the stored Ember, not ObsidianTheme
        ctx.apply_color_scheme(ColorScheme::Dark);
        let active_dark = ctx.get();
        let dark_bg = active_dark.colors().background;
        let ember_bg = EmberTheme::new().colors().background;
        assert!(
            (dark_bg.r - ember_bg.r).abs() < 0.01
                && (dark_bg.g - ember_bg.g).abs() < 0.01
                && (dark_bg.b - ember_bg.b).abs() < 0.01,
            "apply_color_scheme(Dark) should activate the stored dark theme (Ember), not ObsidianTheme",
        );

        // Switch back to light
        ctx.apply_color_scheme(ColorScheme::Light);
        let active_light = ctx.get();
        let light_bg_2 = active_light.colors().background;
        let frosted_bg = FrostedTheme::new().colors().background;
        assert!(
            (light_bg_2.r - frosted_bg.r).abs() < 0.01,
            "apply_color_scheme(Light) should activate the stored light theme (Frosted)",
        );
    }

    #[test]
    fn apply_color_scheme_skips_redundant_switch() {
        let ctx = ThemeContext::from_color_scheme(ColorScheme::Light);

        let bg_before = ctx.get().colors().background;
        // Apply same scheme again — should be a no-op
        ctx.apply_color_scheme(ColorScheme::Light);
        let bg_after = ctx.get().colors().background;

        assert!(
            (bg_before.r - bg_after.r).abs() < f32::EPSILON,
            "Redundant apply_color_scheme should not change the theme",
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
}
