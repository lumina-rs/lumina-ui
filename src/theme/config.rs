//! Serializable theme configuration (`ThemeConfig`) and data-driven [`CustomTheme`].
//!
//! Enables loading and exporting complete `lumina-ui` themes — including
//! colors, spacing/radius/type scales, platform abstractions, per-widget
//! sub-themes, and rich optical [`MaterialConfig`] surfaces — from TOML or JSON.
//!
//! # Sparse Inheritance
//!
//! Theme files may set `base = "obsidian"` (or any other built-in theme name)
//! and override only the fields they want to change. Any omitted section or
//! field is inherited from the base theme.
//!
//! # Palette & Material References
//!
//! - Colors accept `"#RGB"`, `"#RRGGBB"`, `"#RRGGBBAA"`, `"rgb(r, g, b)"`,
//!   `"rgba(r, g, b, a)"`, `"transparent"`, linear `{ r, g, b, a }` maps (for
//!   HDR), or `"$name"` references into top-level `[palette]` / `[colors]`.
//! - Optical surface fields (`panel.material`, `menu.material`,
//!   `tooltip.material`) accept an inline `MaterialConfig` table or `"$name"`
//!   referencing an entry in top-level `[materials.<name>]`.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::time::Duration;

use lumina::{Color, MaterialConfig};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::ContextMenuTheme;
use super::color_math::{
    Oklch, ThemeColorRole, ThemePolarity, best_ink, derive_focus_ring, derive_hover,
    derive_pressed, derive_semantic_harmonics, derive_surface_ramp, retint_hue,
};
use super::{
    AdwaitaTheme, AquaTheme, BadgeTheme, BreadcrumbTheme, BreezeTheme, ButtonOrder, ButtonTheme,
    CalendarTheme, CheckboxTheme, ControlShape, DefaultTheme, Density, DialogTheme, DragTheme,
    ElevationStyle, EmberTheme, FocusRingTheme, FrostedTheme, GlassTheme, HighContrastTheme,
    IconButtonMetrics, InteractionFeedback, LabelTheme, ListTheme, MarkdownTheme, MenuBarTheme,
    MenuTheme, MotionProfile, ObsidianTheme, PanelTheme, PopoverTheme, ProgressTheme, RadioTheme,
    RadiusScale, ScrollOverscroll, ScrollViewTheme, SegmentedControlTheme, SelectTheme,
    SeparatorStyle, ShadowLevel, ShadowPreset, ShortcutTheme, SliderTheme, SolsticeTheme,
    SpacingScale, SplitViewTheme, StatusBarTheme, TableTheme, TabsTheme, TextFieldVariant,
    TextInputTheme, Theme, ThemeColors, ThemeTiming, ToastTheme, ToggleTheme, ToolbarTheme,
    TooltipTheme, TypeScale, VistaTheme, Win11Theme, system_font_family,
    system_monospace_font_family,
};

// =============================================================================
// Errors
// =============================================================================

/// Errors returned when parsing, resolving, or serializing a [`ThemeConfig`].
#[derive(Debug)]
#[non_exhaustive]
pub enum ThemeError {
    /// Failed to parse TOML syntax.
    TomlParse(String),
    /// Failed to parse JSON syntax or deserialize theme fields.
    JsonParse(String),
    /// Failed to serialize a theme to TOML.
    TomlSerialize(String),
    /// Failed to serialize a theme to JSON.
    JsonSerialize(String),
    /// `base = "..."` did not match any built-in theme name.
    UnknownBaseTheme(String),
    /// A `"$name"` color reference was not found in `[palette]` or `[colors]`.
    UnknownPaletteColor(String),
    /// A `"$name"` material reference was not found in `[materials]`.
    UnknownMaterial(String),
    /// Failed to read or write a theme file on disk.
    #[cfg(not(target_arch = "wasm32"))]
    Io(std::io::Error),
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TomlParse(e) => write!(f, "invalid theme TOML: {e}"),
            Self::JsonParse(e) => write!(f, "invalid theme JSON: {e}"),
            Self::TomlSerialize(e) => write!(f, "failed to serialize theme to TOML: {e}"),
            Self::JsonSerialize(e) => write!(f, "failed to serialize theme to JSON: {e}"),
            Self::UnknownBaseTheme(name) => write!(
                f,
                "unknown base theme \"{name}\" (expected one of: {})",
                BUILTIN_THEME_NAMES.join(", ")
            ),
            Self::UnknownPaletteColor(name) => {
                write!(f, "unknown palette color reference \"${name}\"")
            }
            Self::UnknownMaterial(name) => {
                write!(f, "unknown material reference \"${name}\"")
            }
            #[cfg(not(target_arch = "wasm32"))]
            Self::Io(e) => write!(f, "theme I/O error: {e}"),
        }
    }
}

impl std::error::Error for ThemeError {}

#[cfg(not(target_arch = "wasm32"))]
impl From<std::io::Error> for ThemeError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Canonical names accepted by `base = "..."` and [`resolve_builtin_theme`].
pub const BUILTIN_THEME_NAMES: &[&str] = &[
    "frosted",
    "obsidian",
    "glass_light",
    "glass_dark",
    "default",
    "ember",
    "solstice",
    "aqua",
    "aqua_graphite",
    "vista",
    "vista_graphite",
    "win11_light",
    "win11_dark",
    "breeze_light",
    "breeze_dark",
    "adwaita_light",
    "adwaita_dark",
    "high_contrast",
    "high_contrast_dark",
];

/// Resolves a built-in theme by canonical name (case-insensitive; spaces and
/// hyphens normalize to underscores).
pub fn resolve_builtin_theme(name: &str) -> Option<Box<dyn Theme>> {
    let normalized: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '-' | ' ' => '_',
            other => other.to_ascii_lowercase(),
        })
        .collect();
    match normalized.as_str() {
        "frosted" => Some(Box::new(FrostedTheme::new())),
        "obsidian" => Some(Box::new(ObsidianTheme::new())),
        "glass" | "glass_light" => Some(Box::new(GlassTheme::light())),
        "glass_dark" => Some(Box::new(GlassTheme::dark())),
        "default" => Some(Box::new(DefaultTheme::new())),
        "ember" => Some(Box::new(EmberTheme::new())),
        "solstice" => Some(Box::new(SolsticeTheme::new())),
        "aqua" => Some(Box::new(AquaTheme::new())),
        "aqua_graphite" => Some(Box::new(AquaTheme::graphite())),
        "vista" => Some(Box::new(VistaTheme::new())),
        "vista_graphite" => Some(Box::new(VistaTheme::graphite())),
        "win11" | "win11_light" => Some(Box::new(Win11Theme::new())),
        "win11_dark" => Some(Box::new(Win11Theme::dark())),
        "breeze" | "breeze_light" => Some(Box::new(BreezeTheme::new())),
        "breeze_dark" => Some(Box::new(BreezeTheme::dark())),
        "adwaita" | "adwaita_light" => Some(Box::new(AdwaitaTheme::new())),
        "adwaita_dark" => Some(Box::new(AdwaitaTheme::dark())),
        "high_contrast" | "high_contrast_light" => Some(Box::new(HighContrastTheme::new())),
        "high_contrast_dark" => Some(Box::new(HighContrastTheme::dark())),
        _ => None,
    }
}

// =============================================================================
// Serde Helpers: Colors, Durations, Materials
// =============================================================================

/// Human-friendly sRGB/CSS/HDR color serialization for theme files.
pub(crate) mod theme_color {
    use lumina::Color;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum ColorRepr {
        Str(String),
        Linear { r: f32, g: f32, b: f32, a: f32 },
        Array([f32; 4]),
    }

    pub(crate) fn parse_color_str(raw: &str) -> Result<Color, String> {
        let s = raw.trim();
        if s.eq_ignore_ascii_case("transparent") {
            return Ok(Color::TRANSPARENT);
        }
        if let Some(hex) = s.strip_prefix('#') {
            return parse_hex(hex);
        }
        if let Some(inner) = s
            .strip_prefix("rgba(")
            .or_else(|| s.strip_prefix("RGBA("))
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return parse_rgba_func(inner, true);
        }
        if let Some(inner) = s
            .strip_prefix("rgb(")
            .or_else(|| s.strip_prefix("RGB("))
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return parse_rgba_func(inner, false);
        }
        Err(format!(
            "invalid color \"{raw}\" (expected #RGB, #RRGGBB, #RRGGBBAA, rgb(...), rgba(...), or transparent)"
        ))
    }

    fn parse_hex(hex: &str) -> Result<Color, String> {
        let bytes = hex.as_bytes();
        let nibble = |b: u8| -> Result<u8, String> {
            match b {
                b'0'..=b'9' => Ok(b - b'0'),
                b'a'..=b'f' => Ok(b - b'a' + 10),
                b'A'..=b'F' => Ok(b - b'A' + 10),
                _ => Err(format!("invalid hex digit in \"#{hex}\"")),
            }
        };
        let byte = |hi: u8, lo: u8| -> Result<u8, String> { Ok((nibble(hi)? << 4) | nibble(lo)?) };
        let (r, g, b, a) = match bytes.len() {
            3 => (
                nibble(bytes[0])? * 17,
                nibble(bytes[1])? * 17,
                nibble(bytes[2])? * 17,
                255,
            ),
            4 => (
                nibble(bytes[0])? * 17,
                nibble(bytes[1])? * 17,
                nibble(bytes[2])? * 17,
                nibble(bytes[3])? * 17,
            ),
            6 => (
                byte(bytes[0], bytes[1])?,
                byte(bytes[2], bytes[3])?,
                byte(bytes[4], bytes[5])?,
                255,
            ),
            8 => (
                byte(bytes[0], bytes[1])?,
                byte(bytes[2], bytes[3])?,
                byte(bytes[4], bytes[5])?,
                byte(bytes[6], bytes[7])?,
            ),
            _ => {
                return Err(format!(
                    "hex color \"#{hex}\" must have 3, 4, 6, or 8 digits"
                ));
            }
        };
        Ok(Color::srgba(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            f32::from(a) / 255.0,
        ))
    }

    fn parse_rgba_func(inner: &str, expect_alpha: bool) -> Result<Color, String> {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        let expected = if expect_alpha { 4 } else { 3 };
        if parts.len() != expected {
            return Err(format!(
                "expected {expected} comma-separated components in color function"
            ));
        }
        let parse_chan = |s: &str| -> Result<f32, String> {
            let v: f32 = s
                .parse()
                .map_err(|_| format!("invalid color channel \"{s}\""))?;
            Ok((v / 255.0).clamp(0.0, 1.0))
        };
        let r = parse_chan(parts[0])?;
        let g = parse_chan(parts[1])?;
        let b = parse_chan(parts[2])?;
        let a = if expect_alpha {
            parts[3]
                .parse::<f32>()
                .map_err(|_| format!("invalid alpha value \"{}\"", parts[3]))?
                .clamp(0.0, 1.0)
        } else {
            1.0
        };
        Ok(Color::srgba(r, g, b, a))
    }

    fn to_repr(c: Color) -> ColorRepr {
        let sdr = c.linear_r().is_finite()
            && c.linear_g().is_finite()
            && c.linear_b().is_finite()
            && c.alpha().is_finite()
            && (0.0..=1.0).contains(&c.linear_r())
            && (0.0..=1.0).contains(&c.linear_g())
            && (0.0..=1.0).contains(&c.linear_b())
            && (0.0..=1.0).contains(&c.alpha());
        if !sdr {
            return ColorRepr::Linear {
                r: c.linear_r(),
                g: c.linear_g(),
                b: c.linear_b(),
                a: c.alpha(),
            };
        }
        let s = c.to_srgba();
        let r = (s[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (s[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (s[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = (s[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        if a == 255 {
            ColorRepr::Str(format!("#{r:02X}{g:02X}{b:02X}"))
        } else {
            ColorRepr::Str(format!("#{r:02X}{g:02X}{b:02X}{a:02X}"))
        }
    }

    fn from_repr(repr: ColorRepr) -> Result<Color, String> {
        match repr {
            ColorRepr::Str(s) => parse_color_str(&s),
            ColorRepr::Linear { r, g, b, a } => Ok(Color::linear(r, g, b, a)),
            ColorRepr::Array([r, g, b, a]) => Ok(Color::linear(r, g, b, a)),
        }
    }

    /// Wrapper type carrying `theme_color` serde for nested collections/tuples.
    #[derive(Clone, Copy)]
    pub(crate) struct ThemeColor(pub(crate) Color);

    impl Serialize for ThemeColor {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            to_repr(self.0).serialize(serializer)
        }
    }

    impl<'de> Deserialize<'de> for ThemeColor {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            let repr = ColorRepr::deserialize(deserializer)?;
            from_repr(repr).map(Self).map_err(serde::de::Error::custom)
        }
    }

    pub(crate) fn serialize<S: Serializer>(
        color: &Color,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        ThemeColor(*color).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Color, D::Error> {
        ThemeColor::deserialize(deserializer).map(|c| c.0)
    }

    pub(crate) mod opt {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            color: &Option<Color>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            color.map(ThemeColor).serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<Color>, D::Error> {
            Option::<ThemeColor>::deserialize(deserializer).map(|o| o.map(|c| c.0))
        }
    }

    pub(crate) mod width_color {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            pair: &(f32, Color),
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            (pair.0, ThemeColor(pair.1)).serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<(f32, Color), D::Error> {
            let (w, c) = <(f32, ThemeColor)>::deserialize(deserializer)?;
            Ok((w, c.0))
        }
    }

    pub(crate) mod opt_width_color {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            pair: &Option<(f32, Color)>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            pair.map(|(w, c)| (w, ThemeColor(c))).serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<(f32, Color)>, D::Error> {
            Option::<(f32, ThemeColor)>::deserialize(deserializer).map(|o| o.map(|(w, c)| (w, c.0)))
        }
    }

    pub(crate) mod opt_color_width {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            pair: &Option<(Color, f32)>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            pair.map(|(c, w)| (ThemeColor(c), w)).serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<(Color, f32)>, D::Error> {
            Option::<(ThemeColor, f32)>::deserialize(deserializer).map(|o| o.map(|(c, w)| (c.0, w)))
        }
    }

    pub(crate) mod opt_text_shadow {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            val: &Option<(Color, [f32; 2], f32)>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            val.map(|(c, off, blur)| (ThemeColor(c), off, blur))
                .serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<(Color, [f32; 2], f32)>, D::Error> {
            Option::<(ThemeColor, [f32; 2], f32)>::deserialize(deserializer)
                .map(|o| o.map(|(c, off, blur)| (c.0, off, blur)))
        }
    }

    pub(crate) mod stops {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            stops: &[(Color, f32)],
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            let wrapped: Vec<(ThemeColor, f32)> =
                stops.iter().map(|&(c, p)| (ThemeColor(c), p)).collect();
            wrapped.serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Vec<(Color, f32)>, D::Error> {
            let wrapped = Vec::<(ThemeColor, f32)>::deserialize(deserializer)?;
            Ok(wrapped.into_iter().map(|(c, p)| (c.0, p)).collect())
        }
    }

    pub(crate) mod opt_stops {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            stops: &Option<Vec<(Color, f32)>>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            let wrapped = stops.as_ref().map(|v| {
                v.iter()
                    .map(|&(c, p)| (ThemeColor(c), p))
                    .collect::<Vec<_>>()
            });
            wrapped.serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<Vec<(Color, f32)>>, D::Error> {
            let wrapped = Option::<Vec<(ThemeColor, f32)>>::deserialize(deserializer)?;
            Ok(wrapped.map(|v| v.into_iter().map(|(c, p)| (c.0, p)).collect()))
        }
    }

    pub(crate) mod map {
        use std::collections::BTreeMap;

        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            map: &BTreeMap<String, Color>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            let wrapped: BTreeMap<&String, ThemeColor> =
                map.iter().map(|(k, &v)| (k, ThemeColor(v))).collect();
            wrapped.serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<BTreeMap<String, Color>, D::Error> {
            let wrapped = BTreeMap::<String, ThemeColor>::deserialize(deserializer)?;
            Ok(wrapped.into_iter().map(|(k, v)| (k, v.0)).collect())
        }
    }
}

/// Millisecond serialization for `std::time::Duration` fields in theme files.
///
/// Serializes as integer milliseconds (e.g. `200`). Deserializes from integer
/// or float milliseconds, or from serde's `{ secs, nanos }` object format.
pub(crate) mod duration_ms {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum DurationRepr {
        Millis(u64),
        MillisFloat(f64),
        Std { secs: u64, nanos: u32 },
    }

    pub(crate) fn serialize<S: Serializer>(
        dur: &Duration,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let ms = u64::try_from(dur.as_millis()).unwrap_or(u64::MAX);
        ms.serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Duration, D::Error> {
        match DurationRepr::deserialize(deserializer)? {
            DurationRepr::Millis(ms) => Ok(Duration::from_millis(ms)),
            DurationRepr::MillisFloat(ms) => {
                if !ms.is_finite() || ms < 0.0 {
                    return Err(serde::de::Error::custom(
                        "duration in milliseconds must be finite and non-negative",
                    ));
                }
                Ok(Duration::from_secs_f64(ms / 1000.0))
            }
            DurationRepr::Std { secs, nanos } => Ok(Duration::new(secs, nanos)),
        }
    }
}

/// Canonical `MaterialConfig` serialization for `Option<Material>` theme slots.
pub(crate) mod serde_material {
    use lumina::{Material, MaterialConfig};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(crate) mod opt {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            mat: &Option<Material>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            mat.as_ref().map(Material::to_config).serialize(serializer)
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<Material>, D::Error> {
            Option::<MaterialConfig>::deserialize(deserializer)
                .map(|opt| opt.as_ref().map(Material::from_config))
        }
    }
}

// =============================================================================
// ShadowScale & MotionConfig
// =============================================================================

/// Concrete shadow parameters for all six [`ShadowLevel`] elevations.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct ShadowScale {
    /// No shadow (`ShadowLevel::None`).
    pub none: ShadowPreset,
    /// Extra-small shadow (`ShadowLevel::Xs`).
    pub xs: ShadowPreset,
    /// Small shadow (`ShadowLevel::Sm`).
    pub sm: ShadowPreset,
    /// Medium shadow (`ShadowLevel::Md`).
    pub md: ShadowPreset,
    /// Large shadow (`ShadowLevel::Lg`).
    pub lg: ShadowPreset,
    /// Extra-large shadow (`ShadowLevel::Xl`).
    pub xl: ShadowPreset,
}

impl Default for ShadowScale {
    fn default() -> Self {
        Self::from_theme(&DefaultTheme::new())
    }
}

impl ShadowScale {
    /// Captures all six elevation presets from any [`Theme`].
    pub fn from_theme(theme: &dyn Theme) -> Self {
        Self {
            none: theme.shadow_preset(ShadowLevel::None),
            xs: theme.shadow_preset(ShadowLevel::Xs),
            sm: theme.shadow_preset(ShadowLevel::Sm),
            md: theme.shadow_preset(ShadowLevel::Md),
            lg: theme.shadow_preset(ShadowLevel::Lg),
            xl: theme.shadow_preset(ShadowLevel::Xl),
        }
    }

    /// Returns the preset for the given elevation `level`.
    pub const fn get(&self, level: ShadowLevel) -> ShadowPreset {
        match level {
            ShadowLevel::None => self.none,
            ShadowLevel::Xs => self.xs,
            ShadowLevel::Sm => self.sm,
            ShadowLevel::Md => self.md,
            ShadowLevel::Lg => self.lg,
            ShadowLevel::Xl => self.xl,
        }
    }
}

/// Serializable spring motion config (using milliseconds for `spring_duration`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct MotionSerde {
    #[serde(with = "duration_ms")]
    spring_duration: Duration,
    spring_bounce: f32,
}

impl Default for MotionSerde {
    fn default() -> Self {
        let d = MotionProfile::default();
        Self {
            spring_duration: d.spring_duration,
            spring_bounce: d.spring_bounce,
        }
    }
}

mod motion_serde {
    use super::*;

    pub(crate) fn serialize<S: Serializer>(
        profile: &MotionProfile,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        MotionSerde {
            spring_duration: profile.spring_duration,
            spring_bounce: profile.spring_bounce,
        }
        .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<MotionProfile, D::Error> {
        let m = MotionSerde::deserialize(deserializer)?;
        Ok(MotionProfile::build(|p| {
            p.spring_duration = m.spring_duration;
            p.spring_bounce = m.spring_bounce;
        }))
    }
}

// =============================================================================
// ThemeSeed (Parametric DNA)
// =============================================================================

/// High-level perceptual parameters ("Theme DNA") that synthesize a cohesive
/// palette, surface ramp, and geometry/spacing/type scaling before explicit
/// token and widget overrides are applied.
///
/// Serialized as an optional `[seed]` table inside [`ThemeConfig`]. Any
/// semantic token or widget field explicitly specified alongside `[seed]`
/// takes precedence over the synthesized value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct ThemeSeed {
    /// Light or dark polarity (drives surface ramp and hover/press direction).
    pub polarity: ThemePolarity,
    /// OKLCH hue in degrees (`0.0..360.0`) for neutral grays.
    pub neutral_hue: f32,
    /// OKLCH chroma (`0.0..=0.04`) tinting neutral surfaces (`0.0` = pure gray).
    pub neutral_chroma: f32,
    /// Elevation stepping multiplier between `background`, `surface`, and
    /// `surface_elevated` (`0.5..=2.0`, default `1.0`).
    pub surface_contrast: f32,
    /// Primary brand/accent color.
    #[serde(with = "theme_color")]
    pub accent: Color,
    /// Optional explicit success color (`None` auto-harmonizes from `accent` and `polarity`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "theme_color::opt"
    )]
    pub success: Option<Color>,
    /// Optional explicit warning color (`None` auto-harmonizes from `accent` and `polarity`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "theme_color::opt"
    )]
    pub warning: Option<Color>,
    /// Optional explicit error color (`None` auto-harmonizes from `accent` and `polarity`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "theme_color::opt"
    )]
    pub error: Option<Color>,
    /// Multiplier applied to the base [`RadiusScale`] (`0.0..=2.5`, default `1.0`).
    pub radius_scale: f32,
    /// Multiplier applied to the base [`SpacingScale`] (`0.75..=1.5`, default `1.0`).
    pub spacing_scale: f32,
    /// Multiplier applied to the base [`TypeScale`] ramp (`0.8..=1.35`, default `1.0`).
    pub type_scale_factor: f32,
}

impl Default for ThemeSeed {
    fn default() -> Self {
        Self {
            polarity: ThemePolarity::Light,
            neutral_hue: 250.0,
            neutral_chroma: 0.0,
            surface_contrast: 1.0,
            accent: Color::hex(0x0070E8),
            success: None,
            warning: None,
            error: None,
            radius_scale: 1.0,
            spacing_scale: 1.0,
            type_scale_factor: 1.0,
        }
    }
}

impl ThemeSeed {
    /// Infers a starting [`ThemeSeed`] from any existing [`Theme`].
    pub fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let polarity = ThemePolarity::from_background(colors.background);
        let bg_ok = Oklch::from_color(colors.background);
        let surf_ok = Oklch::from_color(colors.surface);
        let step_ref = if polarity.is_dark() { 0.048 } else { 0.028 };
        let diff = (surf_ok.l - bg_ok.l).abs();
        let surface_contrast = if diff < 1e-4 {
            1.0
        } else {
            (diff / step_ref).clamp(0.5, 2.0)
        };
        let neutral_chroma = surf_ok.c.min(0.04);
        let neutral_hue = if neutral_chroma < 1e-4 {
            Oklch::from_color(colors.primary).h
        } else {
            surf_ok.h
        };
        Self {
            polarity,
            neutral_hue,
            neutral_chroma,
            surface_contrast,
            accent: colors.primary,
            success: Some(colors.success),
            warning: Some(colors.warning),
            error: Some(colors.error),
            radius_scale: 1.0,
            spacing_scale: 1.0,
            type_scale_factor: 1.0,
        }
    }
}

// =============================================================================
// ThemeConfig
// =============================================================================

/// Complete, serializable configuration for a [`Theme`].
///
/// Captures every visual token, platform abstraction, elevation preset, and
/// widget sub-theme queried through [`Theme`]. Load from TOML or JSON with
/// [`ThemeConfig::from_toml`] / [`ThemeConfig::from_json`], or export any live
/// theme with [`ThemeConfig::from_theme`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct ThemeConfig {
    /// Optional human-readable display name for this theme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Optional built-in theme name used as the inheritance base when loading.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// Optional parametric seed synthesizing core tokens before explicit
    /// `[colors]`, scale, and widget overrides are applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<ThemeSeed>,
    /// Optional named color palette referenced via `"$name"` in color fields.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        with = "theme_color::map"
    )]
    pub palette: BTreeMap<String, Color>,
    /// Optional named optical materials referenced via `"$name"` in widget
    /// `material` fields (`panel.material`, `menu.material`, `tooltip.material`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub materials: BTreeMap<String, MaterialConfig>,
    /// Optional explicit font family (`None` uses the platform system UI font).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,

    // Core tokens
    /// Semantic color palette.
    pub colors: ThemeColors,
    /// Spacing scale.
    pub spacing: SpacingScale,
    /// Border radius scale.
    pub radii: RadiusScale,
    /// Hover/tooltip delay timings (milliseconds).
    pub timing: ThemeTiming,
    /// Keyboard focus indicator styling.
    pub focus_ring: FocusRingTheme,
    /// Elevation shadow presets (`none` through `xl`).
    pub shadows: ShadowScale,

    // Platform abstractions
    /// How hover/press interactions manifest.
    pub interaction_feedback: InteractionFeedback,
    /// Spacing and type density.
    pub density: Density,
    /// Control corner shape language.
    pub control_shape: ControlShape,
    /// Elevation rendering idiom.
    pub elevation_style: ElevationStyle,
    /// Scroll boundary overscroll physics.
    pub scroll_overscroll: ScrollOverscroll,
    /// Dialog action button ordering.
    pub button_order: ButtonOrder,
    /// List and table separator style.
    pub separator_style: SeparatorStyle,
    /// Structural variant for text inputs.
    pub text_field_variant: TextFieldVariant,
    /// Font weights and ten-tier type ramp.
    pub type_scale: TypeScale,
    /// Default spring motion personality.
    #[serde(with = "motion_serde")]
    pub motion_profile: MotionProfile,

    // Widget sub-themes
    /// Button styling.
    pub button: ButtonTheme,
    /// Text input and number input styling.
    pub text_input: TextInputTheme,
    /// Checkbox styling.
    pub checkbox: CheckboxTheme,
    /// Slider styling.
    pub slider: SliderTheme,
    /// Label styling.
    pub label: LabelTheme,
    /// Panel / card styling.
    pub panel: PanelTheme,
    /// List view styling.
    pub list: ListTheme,
    /// Select dropdown trigger styling.
    pub select: SelectTheme,
    /// Scrollbar styling.
    pub scroll_view: ScrollViewTheme,
    /// Tab bar styling.
    pub tabs: TabsTheme,
    /// Popup / dropdown menu styling.
    pub menu: MenuTheme,
    /// Context menu positioning and flip behavior.
    pub context_menu: ContextMenuTheme,
    /// Top / sidebar menu bar styling.
    pub menu_bar: MenuBarTheme,
    /// Toast notification styling.
    pub toast: ToastTheme,
    /// Toggle switch styling.
    pub toggle: ToggleTheme,
    /// Radio group styling.
    pub radio: RadioTheme,
    /// Progress bar and spinner styling.
    pub progress: ProgressTheme,
    /// Resizable split view divider styling.
    pub split_view: SplitViewTheme,
    /// Table / data grid styling.
    pub table: TableTheme,
    /// Badge and chip styling.
    pub badge: BadgeTheme,
    /// Toolbar styling.
    pub toolbar: ToolbarTheme,
    /// Breadcrumb styling.
    pub breadcrumb: BreadcrumbTheme,
    /// Segmented control styling.
    pub segmented_control: SegmentedControlTheme,
    /// Status bar styling.
    pub status_bar: StatusBarTheme,
    /// Tooltip styling.
    pub tooltip: TooltipTheme,
    /// Popover panel styling.
    pub popover: PopoverTheme,
    /// Shortcut label and overlay styling.
    pub shortcut: ShortcutTheme,
    /// Drag-and-drop highlight styling.
    pub drag: DragTheme,
    /// Modal dialog styling.
    pub dialog: DialogTheme,
    /// Markdown document rendering styling.
    pub markdown: MarkdownTheme,
    /// Calendar and date-picker styling.
    pub calendar: CalendarTheme,
    /// Inline icon button sizing.
    pub icon_button: IconButtonMetrics,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::from_theme(&DefaultTheme::new())
    }
}

crate::theme::impl_config_builders!(ShadowScale, ThemeSeed, ThemeConfig);

impl ThemeConfig {
    /// Captures a complete, serializable snapshot of any [`Theme`].
    pub fn from_theme(theme: &dyn Theme) -> Self {
        let family = theme.font_family();
        let font_family = if family == system_font_family() {
            None
        } else {
            Some(family.to_string())
        };
        Self {
            name: None,
            base: None,
            seed: None,
            palette: BTreeMap::new(),
            materials: BTreeMap::new(),
            font_family,
            colors: theme.colors().clone(),
            spacing: *theme.spacing(),
            radii: *theme.radii(),
            timing: *theme.timing(),
            focus_ring: theme.focus_ring().clone(),
            shadows: ShadowScale::from_theme(theme),
            interaction_feedback: theme.interaction_feedback(),
            density: theme.density(),
            control_shape: theme.control_shape(),
            elevation_style: theme.elevation_style(),
            scroll_overscroll: theme.scroll_overscroll(),
            button_order: theme.button_order(),
            separator_style: theme.separator_style(),
            text_field_variant: theme.text_field_variant(),
            type_scale: theme.type_scale(),
            motion_profile: theme.motion_profile(),
            button: theme.button().clone(),
            text_input: theme.text_input().clone(),
            checkbox: theme.checkbox().clone(),
            slider: theme.slider().clone(),
            label: theme.label().clone(),
            panel: theme.panel().clone(),
            list: theme.list().clone(),
            select: theme.select().clone(),
            scroll_view: theme.scroll_view().clone(),
            tabs: theme.tabs().clone(),
            menu: theme.menu().clone(),
            context_menu: theme.context_menu(),
            menu_bar: theme.menu_bar().clone(),
            toast: theme.toast().clone(),
            toggle: theme.toggle().clone(),
            radio: theme.radio().clone(),
            progress: theme.progress().clone(),
            split_view: theme.split_view().clone(),
            table: theme.table().clone(),
            badge: theme.badge(),
            toolbar: theme.toolbar(),
            breadcrumb: theme.breadcrumb(),
            segmented_control: theme.segmented_control(),
            status_bar: theme.status_bar(),
            tooltip: theme.tooltip_theme(),
            popover: theme.popover_theme(),
            shortcut: theme.shortcut(),
            drag: theme.drag(),
            dialog: theme.dialog(),
            markdown: theme.markdown(),
            calendar: theme.calendar(),
            icon_button: theme.icon_button().clone(),
        }
    }

    /// Snapshots a built-in theme by name (see [`BUILTIN_THEME_NAMES`]).
    pub fn from_builtin(name: &str) -> Option<Self> {
        let theme = resolve_builtin_theme(name)?;
        let mut cfg = Self::from_theme(theme.as_ref());
        cfg.name = Some(name.to_string());
        Some(cfg)
    }

    /// Parses a theme from TOML, applying `base` inheritance and `$palette` /
    /// `$material` references.
    pub fn from_toml(input: &str) -> Result<Self, ThemeError> {
        let raw: serde_json::Value =
            toml::from_str(input).map_err(|e| ThemeError::TomlParse(e.to_string()))?;
        Self::from_json_value(raw)
    }

    /// Parses a theme from JSON, applying `base` inheritance and `$palette` /
    /// `$material` references.
    pub fn from_json(input: &str) -> Result<Self, ThemeError> {
        let raw: serde_json::Value =
            serde_json::from_str(input).map_err(|e| ThemeError::JsonParse(e.to_string()))?;
        Self::from_json_value(raw)
    }

    /// Parses either JSON or TOML based on an optional file path/extension
    /// hint or leading `{`.
    pub fn from_str_auto(input: &str, path_hint: Option<&str>) -> Result<Self, ThemeError> {
        let is_json = path_hint
            .and_then(|p| p.rsplit('.').next())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            || input.trim_start().starts_with('{');
        if is_json {
            Self::from_json(input)
        } else {
            Self::from_toml(input)
        }
    }

    /// Serializes this theme to pretty-printed TOML.
    pub fn to_toml(&self) -> Result<String, ThemeError> {
        toml::to_string_pretty(self).map_err(|e| ThemeError::TomlSerialize(e.to_string()))
    }

    /// Serializes this theme to pretty-printed JSON.
    pub fn to_json(&self) -> Result<String, ThemeError> {
        serde_json::to_string_pretty(self).map_err(|e| ThemeError::JsonSerialize(e.to_string()))
    }

    /// Builds a resolved [`ThemeConfig`] directly from an optional built-in
    /// `base_name` and a parametric [`ThemeSeed`] without round-tripping
    /// through JSON or TOML.
    pub fn from_seed(base_name: Option<&str>, seed: ThemeSeed) -> Result<Self, ThemeError> {
        let base_cfg = match base_name {
            Some(name) => {
                let theme = resolve_builtin_theme(name)
                    .ok_or_else(|| ThemeError::UnknownBaseTheme(name.to_string()))?;
                Self::from_theme(theme.as_ref())
            }
            None => Self::default(),
        };
        let mut cfg = base_cfg.clone();
        cfg.base = base_name.map(str::to_string);
        cfg.seed = Some(seed);
        apply_seed_and_cascade(&mut cfg, &base_cfg, &HashSet::new());
        Ok(cfg)
    }

    /// Resolves a sparse JSON overlay value using `base` inheritance, optional
    /// `[seed]` synthesis, semantic-to-widget cascading, and `$palette` /
    /// `$material` reference expansion.
    pub fn from_overlay_value(overlay: serde_json::Value) -> Result<Self, ThemeError> {
        Self::from_json_value(overlay)
    }

    /// Returns the dotted `ThemeConfig` sub-theme paths automatically derived
    /// from `role` when not explicitly overridden.
    pub const fn role_consumers(role: ThemeColorRole) -> &'static [&'static str] {
        role.consumers()
    }

    /// Converts this configuration into a live [`CustomTheme`].
    pub fn into_theme(self) -> CustomTheme {
        CustomTheme::from_config(self)
    }

    /// Clones this configuration into a live [`CustomTheme`].
    pub fn to_theme(&self) -> CustomTheme {
        CustomTheme::from_config(self.clone())
    }

    fn from_json_value(overlay: serde_json::Value) -> Result<Self, ThemeError> {
        let mut explicit_paths = HashSet::new();
        collect_explicit_paths(&overlay, "", &mut explicit_paths);

        let (base_cfg, mut merged) =
            if let Some(base_name) = overlay.get("base").and_then(|v| v.as_str()) {
                let base_theme = resolve_builtin_theme(base_name)
                    .ok_or_else(|| ThemeError::UnknownBaseTheme(base_name.to_string()))?;
                let base_cfg = Self::from_theme(base_theme.as_ref());
                let mut base_val = serde_json::to_value(&base_cfg)
                    .map_err(|e| ThemeError::JsonSerialize(e.to_string()))?;
                deep_merge(&mut base_val, overlay);
                (base_cfg, base_val)
            } else {
                (Self::default(), overlay)
            };

        resolve_references(&mut merged)?;

        let mut cfg: Self =
            serde_json::from_value(merged).map_err(|e| ThemeError::JsonParse(e.to_string()))?;
        apply_seed_and_cascade(&mut cfg, &base_cfg, &explicit_paths);
        Ok(cfg)
    }
}

/// Collects every dotted leaf path explicitly authored in a sparse overlay.
fn collect_explicit_paths(value: &serde_json::Value, prefix: &str, out: &mut HashSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            if map.is_empty() && !prefix.is_empty() {
                out.insert(prefix.to_string());
                return;
            }
            for (k, v) in map {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                collect_explicit_paths(v, &next, out);
            }
        }
        _ => {
            if !prefix.is_empty() {
                out.insert(prefix.to_string());
            }
        }
    }
}

/// Returns `true` if `path` or any nested field beneath `path` was explicitly
/// authored in the sparse overlay.
fn is_explicit(paths: &HashSet<String>, path: &str) -> bool {
    if paths.contains(path) {
        return true;
    }
    let prefix = format!("{path}.");
    paths.iter().any(|p| p.starts_with(&prefix))
}

fn color_approx_eq(a: Color, b: Color) -> bool {
    const EPS: f32 = 2e-3;
    (a.linear_r() - b.linear_r()).abs() < EPS
        && (a.linear_g() - b.linear_g()).abs() < EPS
        && (a.linear_b() - b.linear_b()).abs() < EPS
        && (a.alpha() - b.alpha()).abs() < EPS
}

/// Retints every chromatic stop and shadow of a [`Gloss`] toward `target`
/// while leaving neutral highlights and drop shadows untouched.
fn retint_gloss(gloss: &mut super::Gloss, target: Color) {
    for (c, _) in &mut gloss.fill {
        *c = retint_hue(*c, target);
    }
    for s in &mut gloss.shadows {
        s.color = retint_hue(s.color, target);
    }
}

/// Applies optional [`ThemeSeed`] synthesis and cascades changed semantic
/// tokens (`colors`, `radii`, `control_shape`) into un-overridden widget
/// sub-themes while respecting every explicitly authored path in `explicit`.
fn apply_seed_and_cascade(cfg: &mut ThemeConfig, base: &ThemeConfig, explicit: &HashSet<String>) {
    let base_polarity = ThemePolarity::from_background(base.colors.background);

    // Stage 1: Synthesize core tokens from `[seed]` for any un-overridden fields.
    if let Some(seed) = cfg.seed.clone() {
        let ramp = derive_surface_ramp(
            seed.polarity,
            seed.neutral_hue,
            seed.neutral_chroma,
            seed.surface_contrast,
        );
        let (harm_success, harm_warning, harm_error) =
            derive_semantic_harmonics(seed.accent, seed.polarity);

        let seed_colors = [
            (ThemeColorRole::Primary, seed.accent),
            (ThemeColorRole::Secondary, ramp.text_secondary),
            (ThemeColorRole::Background, ramp.background),
            (ThemeColorRole::Surface, ramp.surface),
            (ThemeColorRole::SurfaceElevated, ramp.surface_elevated),
            (ThemeColorRole::Text, ramp.text),
            (ThemeColorRole::TextSecondary, ramp.text_secondary),
            (ThemeColorRole::TextTertiary, ramp.text_tertiary),
            (ThemeColorRole::Disabled, ramp.disabled),
            (ThemeColorRole::Error, seed.error.unwrap_or(harm_error)),
            (
                ThemeColorRole::Success,
                seed.success.unwrap_or(harm_success),
            ),
            (
                ThemeColorRole::Warning,
                seed.warning.unwrap_or(harm_warning),
            ),
            (ThemeColorRole::Border, ramp.border),
            (ThemeColorRole::Divider, ramp.divider),
            (
                ThemeColorRole::FocusRing,
                derive_focus_ring(seed.accent, ramp.surface),
            ),
            (ThemeColorRole::Selection, seed.accent.with_alpha(0.30)),
            (ThemeColorRole::HoverOverlay, ramp.hover_overlay),
            (ThemeColorRole::PressOverlay, ramp.press_overlay),
            (ThemeColorRole::RowStripe, ramp.row_stripe),
        ];

        for (role, color) in seed_colors {
            let path = format!("colors.{}", role.key());
            if !is_explicit(explicit, &path) {
                role.set(&mut cfg.colors, color);
            }
        }

        let r_mul = if seed.radius_scale.is_finite() {
            seed.radius_scale.clamp(0.0, 2.5)
        } else {
            1.0
        };
        if (r_mul - 1.0).abs() > 1e-4 {
            if !is_explicit(explicit, "radii.sm") {
                cfg.radii.sm = (base.radii.sm * r_mul).round();
            }
            if !is_explicit(explicit, "radii.md") {
                cfg.radii.md = (base.radii.md * r_mul).round();
            }
            if !is_explicit(explicit, "radii.lg") {
                cfg.radii.lg = (base.radii.lg * r_mul).round();
            }
            if !is_explicit(explicit, "radii.xl") {
                cfg.radii.xl = (base.radii.xl * r_mul).round();
            }
        }

        let s_mul = if seed.spacing_scale.is_finite() {
            seed.spacing_scale.clamp(0.75, 1.5)
        } else {
            1.0
        };
        if (s_mul - 1.0).abs() > 1e-4 {
            if !is_explicit(explicit, "spacing.xs") {
                cfg.spacing.xs = (base.spacing.xs * s_mul).round();
            }
            if !is_explicit(explicit, "spacing.sm") {
                cfg.spacing.sm = (base.spacing.sm * s_mul).round();
            }
            if !is_explicit(explicit, "spacing.md") {
                cfg.spacing.md = (base.spacing.md * s_mul).round();
            }
            if !is_explicit(explicit, "spacing.lg") {
                cfg.spacing.lg = (base.spacing.lg * s_mul).round();
            }
            if !is_explicit(explicit, "spacing.xl") {
                cfg.spacing.xl = (base.spacing.xl * s_mul).round();
            }
            if !is_explicit(explicit, "spacing.xxl") {
                cfg.spacing.xxl = (base.spacing.xxl * s_mul).round();
            }
        }

        let t_mul = if seed.type_scale_factor.is_finite() {
            seed.type_scale_factor.clamp(0.8, 1.35)
        } else {
            1.0
        };
        if (t_mul - 1.0).abs() > 1e-4 && !is_explicit(explicit, "type_scale.ramp") {
            cfg.type_scale.ramp = base.type_scale.ramp.scaled(t_mul);
        }

        if seed.polarity != base_polarity && !is_explicit(explicit, "shadows") {
            cfg.shadows = match seed.polarity {
                ThemePolarity::Dark => ShadowScale::from_theme(&ObsidianTheme::new()),
                ThemePolarity::Light => ShadowScale::from_theme(&FrostedTheme::new()),
            };
        }
    }

    // Stage 2: Cross-derive dependent core tokens when `[colors].primary` changed.
    let polarity = cfg
        .seed
        .as_ref()
        .map(|s| s.polarity)
        .unwrap_or_else(|| ThemePolarity::from_background(cfg.colors.background));
    let polarity_changed = polarity != base_polarity;

    let primary_changed = !color_approx_eq(cfg.colors.primary, base.colors.primary);
    if primary_changed && cfg.seed.is_none() {
        if !is_explicit(explicit, "colors.focus_ring") {
            cfg.colors.focus_ring = derive_focus_ring(cfg.colors.primary, cfg.colors.surface);
        }
        if !is_explicit(explicit, "colors.selection") {
            cfg.colors.selection = cfg.colors.primary.with_alpha(0.30);
        }
    }

    let role_changed = |role: ThemeColorRole| -> bool {
        !color_approx_eq(role.get(&cfg.colors), role.get(&base.colors))
    };

    // Stage 3: Cascade changed semantic tokens into un-overridden widget sub-themes.
    if primary_changed {
        let accent = cfg.colors.primary;
        let accent_hover = derive_hover(accent, polarity);
        let accent_pressed = derive_pressed(accent, polarity);
        let on_accent = best_ink(accent);

        let base_button_uses_surface =
            base.button.primary_surface.is_some() && base.button.primary_background.is_none();
        let base_button_uses_solid_primary = !base_button_uses_surface
            && base
                .button
                .primary_background
                .is_none_or(|bg| color_approx_eq(bg, base.colors.primary));

        if base_button_uses_solid_primary {
            if !is_explicit(explicit, "button.primary_background") {
                cfg.button.primary_background = Some(accent);
            }
            if !is_explicit(explicit, "button.primary_hover") {
                cfg.button.primary_hover = Some(accent_hover);
            }
            if !is_explicit(explicit, "button.primary_pressed") {
                cfg.button.primary_pressed = Some(accent_pressed);
            }
            if !is_explicit(explicit, "button.primary_text") {
                cfg.button.primary_text = Some(on_accent);
            }
        } else if !base_button_uses_surface {
            // Non-solid button faces (e.g. Breeze's lightly tinted default button):
            // preserve the face's lightness/character by retinting its hue instead
            // of replacing it with a solid accent block.
            if !is_explicit(explicit, "button.primary_background")
                && let Some(bg) = base.button.primary_background
            {
                cfg.button.primary_background = Some(retint_hue(bg, accent));
            }
            if !is_explicit(explicit, "button.primary_hover")
                && let Some(bg) = base.button.primary_hover
            {
                cfg.button.primary_hover = Some(retint_hue(bg, accent));
            }
            if !is_explicit(explicit, "button.primary_pressed")
                && let Some(bg) = base.button.primary_pressed
            {
                cfg.button.primary_pressed = Some(retint_hue(bg, accent));
            }
            if !is_explicit(explicit, "button.primary_text")
                && let Some(fg) = base.button.primary_text
                && color_approx_eq(fg, base.colors.primary)
            {
                cfg.button.primary_text = Some(accent);
            }
            if !is_explicit(explicit, "button.primary_border")
                && let Some((w, border_c)) = base.button.primary_border
            {
                cfg.button.primary_border = Some((w, retint_hue(border_c, accent)));
            }
        }
        if !is_explicit(explicit, "button.secondary_text")
            && base
                .button
                .secondary_text
                .is_none_or(|fg| color_approx_eq(fg, base.colors.primary))
        {
            cfg.button.secondary_text = Some(accent);
        }
        if !is_explicit(explicit, "button.primary_surface")
            && let Some(ref mut surf) = cfg.button.primary_surface
        {
            for (c, _) in &mut surf.fill {
                *c = retint_hue(*c, accent);
            }
            if let Some(ref mut hover_fill) = surf.hover_fill {
                for (c, _) in hover_fill {
                    *c = retint_hue(*c, accent_hover);
                }
            }
            if let Some(ref mut pressed_fill) = surf.pressed_fill {
                for (c, _) in pressed_fill {
                    *c = retint_hue(*c, accent_pressed);
                }
            }
            if let Some(ref mut focus_shadow) = surf.focus_shadow {
                focus_shadow.color = retint_hue(focus_shadow.color, accent);
            }
        }
        if !is_explicit(explicit, "text_input.focus_border_color") {
            cfg.text_input.focus_border_color = Some(accent);
        }
        if !is_explicit(explicit, "text_input.stepper_pressed_gloss")
            && let Some(ref mut gloss) = cfg.text_input.stepper_pressed_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "text_input.cursor_color")
            && base
                .text_input
                .cursor_color
                .is_none_or(|c| color_approx_eq(c, base.colors.primary))
        {
            cfg.text_input.cursor_color = Some(accent);
        }
        if !is_explicit(explicit, "checkbox.checked_background") {
            cfg.checkbox.checked_background = Some(accent);
        }
        if !is_explicit(explicit, "checkbox.checked_gloss")
            && let Some(ref mut gloss) = cfg.checkbox.checked_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "checkbox.check_color") && base.checkbox.checked_gloss.is_none() {
            cfg.checkbox.check_color = Some(on_accent);
        }
        if !is_explicit(explicit, "slider.track_fill") {
            cfg.slider.track_fill = Some(accent);
        }
        if !is_explicit(explicit, "slider.fill_gloss")
            && let Some(ref mut gloss) = cfg.slider.fill_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "slider.thumb_pressed_gloss")
            && let Some(ref mut gloss) = cfg.slider.thumb_pressed_gloss
        {
            retint_gloss(gloss, accent);
        }
        let base_list_uses_solid_primary = base
            .list
            .selected_background
            .is_none_or(|bg| color_approx_eq(bg, base.colors.primary));
        if base_list_uses_solid_primary {
            if !is_explicit(explicit, "list.selected_background") {
                cfg.list.selected_background = Some(accent);
            }
            if !is_explicit(explicit, "list.selected_text") {
                cfg.list.selected_text = Some(on_accent);
            }
        } else if !is_explicit(explicit, "list.selected_background")
            && let Some(bg) = base.list.selected_background
        {
            cfg.list.selected_background = Some(retint_hue(bg, accent));
        }
        if !is_explicit(explicit, "list.selected_gloss")
            && let Some(ref mut gloss) = cfg.list.selected_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "menu.hover_background")
            && base
                .menu
                .hover_background
                .is_none_or(|bg| color_approx_eq(bg, base.colors.primary))
        {
            cfg.menu.hover_background = Some(accent);
        }
        let base_menu_uses_solid_primary = base
            .menu
            .selected_background
            .is_none_or(|bg| color_approx_eq(bg, base.colors.primary));
        if base_menu_uses_solid_primary {
            if !is_explicit(explicit, "menu.selected_background") {
                cfg.menu.selected_background = Some(accent);
            }
            if !is_explicit(explicit, "menu.selected_text") {
                cfg.menu.selected_text = Some(on_accent);
            }
        } else if !is_explicit(explicit, "menu.selected_background")
            && let Some(bg) = base.menu.selected_background
        {
            cfg.menu.selected_background = Some(retint_hue(bg, accent));
        }
        if !is_explicit(explicit, "tabs.indicator_color") {
            cfg.tabs.indicator_color = Some(accent);
        }
        if !is_explicit(explicit, "tabs.active_gloss")
            && let Some(ref mut gloss) = cfg.tabs.active_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "tabs.active_text") && base.tabs.active_gloss.is_none() {
            cfg.tabs.active_text = Some(accent);
        }
        if !is_explicit(explicit, "segmented_control.active_gloss")
            && let Some(ref mut gloss) = cfg.segmented_control.active_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "segmented_control.active_border")
            && let Some(border) = base.segmented_control.active_border
        {
            cfg.segmented_control.active_border = Some(retint_hue(border, accent));
        }
        if !is_explicit(explicit, "segmented_control.active_background")
            && let Some(bg) = base.segmented_control.active_background
        {
            cfg.segmented_control.active_background = Some(retint_hue(bg, accent));
        }
        if !is_explicit(explicit, "toggle.on_color") {
            cfg.toggle.on_color = Some(accent);
        }
        if !is_explicit(explicit, "toggle.on_gloss")
            && let Some(ref mut gloss) = cfg.toggle.on_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "radio.checked_border") {
            cfg.radio.checked_border = Some(accent);
        }
        if !is_explicit(explicit, "radio.checked_background")
            && base.radio.checked_background.is_some()
        {
            cfg.radio.checked_background = Some(accent);
        }
        if !is_explicit(explicit, "radio.dot_color") && base.radio.checked_background.is_some() {
            cfg.radio.dot_color = Some(on_accent);
        }
        if !is_explicit(explicit, "radio.checked_gloss")
            && let Some(ref mut gloss) = cfg.radio.checked_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "progress.fill_color") {
            cfg.progress.fill_color = Some(accent);
        }
        if !is_explicit(explicit, "progress.fill_gloss")
            && base
                .progress
                .fill_color
                .is_none_or(|c| color_approx_eq(c, base.colors.primary))
            && let Some(ref mut gloss) = cfg.progress.fill_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "progress.spinner_color")
            && base
                .progress
                .spinner_color
                .is_none_or(|c| color_approx_eq(c, base.colors.primary))
        {
            cfg.progress.spinner_color = Some(accent);
        }
        if !is_explicit(explicit, "scroll_view.thumb_gloss")
            && let Some(ref mut gloss) = cfg.scroll_view.thumb_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "scroll_view.thumb_hover_gloss")
            && let Some(ref mut gloss) = cfg.scroll_view.thumb_hover_gloss
        {
            retint_gloss(gloss, accent_hover);
        }
        if !is_explicit(explicit, "select.chevron_cap_gloss")
            && let Some(ref mut gloss) = cfg.select.chevron_cap_gloss
        {
            retint_gloss(gloss, accent);
        }
        if !is_explicit(explicit, "split_view.divider_hover_color") {
            cfg.split_view.divider_hover_color = Some(accent.with_alpha(0.3));
        }
        if !is_explicit(explicit, "split_view.divider_drag_color") {
            cfg.split_view.divider_drag_color = Some(accent);
        }
        if !is_explicit(explicit, "table.resize_handle_color") {
            cfg.table.resize_handle_color = Some(accent.with_alpha(0.4));
        }
        if !is_explicit(explicit, "toolbar.active_background") {
            cfg.toolbar.active_background = Some(accent.with_alpha(0.18));
        }
        if !is_explicit(explicit, "toolbar.active_text") {
            cfg.toolbar.active_text = Some(accent);
        }
    }

    if (primary_changed || role_changed(ThemeColorRole::FocusRing))
        && !is_explicit(explicit, "focus_ring.color")
    {
        cfg.focus_ring.color = cfg.colors.focus_ring;
    }

    if (primary_changed || role_changed(ThemeColorRole::Selection))
        && !is_explicit(explicit, "text_input.selection_color")
    {
        cfg.text_input.selection_color = Some(cfg.colors.selection);
    }

    if role_changed(ThemeColorRole::Error) {
        let err = cfg.colors.error;
        if !is_explicit(explicit, "focus_ring.danger_color") {
            cfg.focus_ring.danger_color = err.with_alpha(0.5);
        }
        if !is_explicit(explicit, "button.danger_background") {
            cfg.button.danger_background = Some(err);
        }
        if !is_explicit(explicit, "button.danger_hover") {
            cfg.button.danger_hover = Some(derive_hover(err, polarity));
        }
        if !is_explicit(explicit, "button.danger_pressed") {
            cfg.button.danger_pressed = Some(derive_pressed(err, polarity));
        }
        if !is_explicit(explicit, "button.danger_text") {
            cfg.button.danger_text = Some(best_ink(err));
        }
        if cfg.toast.error_background.is_some() && !is_explicit(explicit, "toast.error_background")
        {
            cfg.toast.error_background = Some(err);
        }
    }

    if role_changed(ThemeColorRole::Success)
        && cfg.toast.success_background.is_some()
        && !is_explicit(explicit, "toast.success_background")
    {
        cfg.toast.success_background = Some(cfg.colors.success);
    }

    if role_changed(ThemeColorRole::Warning)
        && cfg.toast.warning_background.is_some()
        && !is_explicit(explicit, "toast.warning_background")
    {
        cfg.toast.warning_background = Some(cfg.colors.warning);
    }

    if role_changed(ThemeColorRole::Surface) {
        let surf = cfg.colors.surface;
        if !is_explicit(explicit, "panel.background") {
            let alpha = base.panel.background.map_or(1.0, |c| c.alpha());
            cfg.panel.background = Some(surf.with_alpha(alpha));
        }
        if !is_explicit(explicit, "menu_bar.background") {
            let alpha = base.menu_bar.background.map_or(1.0, |c| c.alpha());
            cfg.menu_bar.background = Some(surf.with_alpha(alpha));
        }
        if !is_explicit(explicit, "toolbar.background") {
            cfg.toolbar.background = Some(surf);
        }
        if !is_explicit(explicit, "status_bar.background") {
            cfg.status_bar.background = Some(surf);
        }
        if !is_explicit(explicit, "table.header_background") {
            cfg.table.header_background = Some(surf);
        }
        if !is_explicit(explicit, "checkbox.unchecked_background") {
            cfg.checkbox.unchecked_background = Some(surf);
        }
        if !is_explicit(explicit, "text_input.background") {
            let step = if polarity.is_dark() { 0.04 } else { 0.02 };
            let input_bg = Oklch::from_color(surf)
                .shift_lightness(step)
                .to_color_clamped(1.0);
            cfg.text_input.background = Some(input_bg);
        }
    }

    if role_changed(ThemeColorRole::SurfaceElevated) {
        let elev = cfg.colors.surface_elevated;
        if !is_explicit(explicit, "menu.background") {
            let alpha = base.menu.background.map_or(1.0, |c| c.alpha());
            cfg.menu.background = Some(elev.with_alpha(alpha));
        }
        if !is_explicit(explicit, "toast.background") {
            cfg.toast.background = Some(elev);
        }
        if !is_explicit(explicit, "popover.background") {
            cfg.popover.background = Some(elev);
        }
        if !is_explicit(explicit, "dialog.background") {
            cfg.dialog.background = Some(elev);
        }
        if !is_explicit(explicit, "tooltip.background") {
            cfg.tooltip.background = Some(elev);
        }
    }

    if polarity_changed || role_changed(ThemeColorRole::Background) {
        let subtle_track = if polarity.is_dark() {
            Color::WHITE.with_alpha(0.11)
        } else {
            Color::BLACK.with_alpha(0.11)
        };
        if !is_explicit(explicit, "slider.track_background") {
            cfg.slider.track_background = Some(subtle_track);
        }
        if !is_explicit(explicit, "progress.track_color") {
            cfg.progress.track_color = Some(subtle_track);
        }
        if !is_explicit(explicit, "toggle.off_color") {
            cfg.toggle.off_color = Some(subtle_track);
        }
        if polarity_changed {
            if !is_explicit(explicit, "scroll_view.thumb_color") {
                cfg.scroll_view.thumb_color = Some(if polarity.is_dark() {
                    Color::WHITE.with_alpha(0.30)
                } else {
                    Color::BLACK.with_alpha(0.28)
                });
            }
            if !is_explicit(explicit, "scroll_view.thumb_hover_color") {
                cfg.scroll_view.thumb_hover_color = Some(if polarity.is_dark() {
                    Color::WHITE.with_alpha(0.50)
                } else {
                    Color::BLACK.with_alpha(0.45)
                });
            }
        }
    }

    if role_changed(ThemeColorRole::Text) {
        let text = cfg.colors.text;
        if !is_explicit(explicit, "label.color") {
            cfg.label.color = Some(text);
        }
        if !is_explicit(explicit, "text_input.text_color") {
            cfg.text_input.text_color = Some(text);
        }
        if !is_explicit(explicit, "menu_bar.title_color") {
            cfg.menu_bar.title_color = Some(text);
        }
        if !is_explicit(explicit, "menu_bar.active_text") {
            cfg.menu_bar.active_text = Some(text);
        }
        if !is_explicit(explicit, "toast.text_color") {
            cfg.toast.text_color = Some(text);
        }
        if !is_explicit(explicit, "dialog.title_color") {
            cfg.dialog.title_color = Some(text);
        }
        if !is_explicit(explicit, "tooltip.text_color") {
            cfg.tooltip.text_color = Some(text);
        }
        if cfg.button.ghost_text_color.is_some()
            && !is_explicit(explicit, "button.ghost_text_color")
        {
            cfg.button.ghost_text_color = Some(text);
        }
    }

    if role_changed(ThemeColorRole::TextSecondary) {
        let sec = cfg.colors.text_secondary;
        if !is_explicit(explicit, "label.secondary_color") {
            cfg.label.secondary_color = Some(sec);
        }
        if !is_explicit(explicit, "checkbox.unchecked_border") {
            cfg.checkbox.unchecked_border = Some(sec);
        }
        if !is_explicit(explicit, "menu.shortcut_color") {
            cfg.menu.shortcut_color = Some(sec);
        }
        if !is_explicit(explicit, "menu.chevron_color") {
            cfg.menu.chevron_color = Some(sec);
        }
        if !is_explicit(explicit, "menu.section_color") {
            cfg.menu.section_color = Some(sec);
        }
        if !is_explicit(explicit, "tabs.inactive_text") {
            cfg.tabs.inactive_text = Some(sec);
        }
        if !is_explicit(explicit, "segmented_control.inactive_text")
            && base.segmented_control.inactive_text.is_some()
            && base.segmented_control.inactive_gloss.is_none()
        {
            cfg.segmented_control.inactive_text = Some(sec);
        }
        if !is_explicit(explicit, "dialog.body_color") {
            cfg.dialog.body_color = Some(sec);
        }
        if !is_explicit(explicit, "table.header_text_color") {
            cfg.table.header_text_color = Some(sec);
        }
        if !is_explicit(explicit, "table.sort_indicator_color") {
            cfg.table.sort_indicator_color = Some(sec);
        }
    }

    if role_changed(ThemeColorRole::TextTertiary) {
        let tert = cfg.colors.text_tertiary;
        if !is_explicit(explicit, "text_input.placeholder_color") {
            cfg.text_input.placeholder_color = Some(tert);
        }
        if !is_explicit(explicit, "split_view.handle_color") {
            cfg.split_view.handle_color = Some(tert);
        }
        if !is_explicit(explicit, "button.disabled_text") {
            cfg.button.disabled_text = Some(tert);
        }
    }

    if role_changed(ThemeColorRole::Disabled)
        && !is_explicit(explicit, "button.disabled_background")
    {
        cfg.button.disabled_background = Some(cfg.colors.disabled);
    }

    if role_changed(ThemeColorRole::Border) {
        let border = cfg.colors.border;
        if !is_explicit(explicit, "panel.border_color") {
            cfg.panel.border_color = Some(border);
        }
        if !is_explicit(explicit, "text_input.border_color") {
            cfg.text_input.border_color = Some(border);
        }
        if !is_explicit(explicit, "menu.border_color") {
            cfg.menu.border_color = Some(border);
        }
        if !is_explicit(explicit, "menu_bar.border_color") {
            cfg.menu_bar.border_color = Some(border);
        }
        if !is_explicit(explicit, "popover.border_color") {
            cfg.popover.border_color = Some(border);
        }
        if !is_explicit(explicit, "dialog.border_color") {
            cfg.dialog.border_color = Some(border);
        }
        if !is_explicit(explicit, "tooltip.border_color") {
            cfg.tooltip.border_color = Some(border);
        }
        if !is_explicit(explicit, "toolbar.border_color") {
            cfg.toolbar.border_color = Some(border);
        }
        if !is_explicit(explicit, "tabs.border_bottom")
            && let Some((width, _)) = cfg.tabs.border_bottom
        {
            cfg.tabs.border_bottom = Some((width, border));
        }
    }

    if role_changed(ThemeColorRole::Divider) {
        let divider = cfg.colors.divider;
        if !is_explicit(explicit, "menu.separator_color") {
            cfg.menu.separator_color = Some(divider);
        }
        if !is_explicit(explicit, "toolbar.separator_color") {
            cfg.toolbar.separator_color = Some(divider);
        }
        if !is_explicit(explicit, "split_view.divider_color") {
            cfg.split_view.divider_color = Some(divider);
        }
        if !is_explicit(explicit, "table.border_color") {
            cfg.table.border_color = Some(divider);
        }
    }

    if role_changed(ThemeColorRole::HoverOverlay) {
        let hover = cfg.colors.hover_overlay;
        if !is_explicit(explicit, "button.ghost_hover_background") {
            cfg.button.ghost_hover_background = Some(hover);
        }
        if !is_explicit(explicit, "checkbox.hover_background") {
            cfg.checkbox.hover_background = Some(hover);
        }
        if !is_explicit(explicit, "list.hover_background") {
            cfg.list.hover_background = Some(hover);
        }
        if !is_explicit(explicit, "menu_bar.hover_background") {
            cfg.menu_bar.hover_background = Some(hover);
        }
        if !is_explicit(explicit, "tabs.hover_background") {
            cfg.tabs.hover_background = Some(hover);
        }
    }

    if role_changed(ThemeColorRole::RowStripe) {
        let stripe = cfg.colors.row_stripe;
        if !is_explicit(explicit, "table.stripe_color") {
            cfg.table.stripe_color = Some(stripe);
        }
        if !is_explicit(explicit, "list.stripe_color") {
            cfg.list.stripe_color = Some(stripe);
        }
    }

    let radii_changed = cfg.radii != base.radii;
    let shape_changed = cfg.control_shape != base.control_shape;
    if radii_changed || shape_changed {
        let (control_radius, is_sharp) = match cfg.control_shape {
            ControlShape::Sharp => (0.0, true),
            ControlShape::Pill => (999.0, false),
            ControlShape::Rounded { radius } | ControlShape::Squircle { radius } => {
                if shape_changed {
                    (radius, false)
                } else {
                    (cfg.radii.md, false)
                }
            }
        };
        if !is_explicit(explicit, "button.corner_radius") {
            cfg.button.corner_radius = if matches!(cfg.control_shape, ControlShape::Pill) {
                cfg.button.height * 0.5
            } else {
                control_radius
            };
        }
        if !is_explicit(explicit, "text_input.corner_radius") {
            cfg.text_input.corner_radius = if matches!(cfg.control_shape, ControlShape::Pill) {
                cfg.text_input.height * 0.5
            } else {
                control_radius
            };
        }
        if !is_explicit(explicit, "checkbox.corner_radius") {
            cfg.checkbox.corner_radius = if is_sharp { 0.0 } else { cfg.radii.sm.min(6.0) };
        }
        if !is_explicit(explicit, "panel.corner_radius") {
            cfg.panel.corner_radius = if is_sharp { 0.0 } else { cfg.radii.lg };
        }
        if !is_explicit(explicit, "menu.corner_radius") {
            cfg.menu.corner_radius = if is_sharp { 0.0 } else { cfg.radii.lg };
        }
        if !is_explicit(explicit, "toast.corner_radius") {
            cfg.toast.corner_radius = if is_sharp { 0.0 } else { cfg.radii.lg };
        }
        if !is_explicit(explicit, "popover.corner_radius") {
            cfg.popover.corner_radius = if is_sharp { 0.0 } else { cfg.radii.lg };
        }
        if !is_explicit(explicit, "dialog.corner_radius") {
            cfg.dialog.corner_radius = if is_sharp { 0.0 } else { cfg.radii.xl };
        }
        if !is_explicit(explicit, "tooltip.corner_radius") {
            cfg.tooltip.corner_radius = if is_sharp { 0.0 } else { cfg.radii.sm };
        }
        if !is_explicit(explicit, "list.item_radius") {
            cfg.list.item_radius = if is_sharp { 0.0 } else { cfg.radii.sm };
        }
        if !is_explicit(explicit, "menu.item_radius") {
            cfg.menu.item_radius = if is_sharp { 0.0 } else { cfg.radii.sm };
        }
    }
}

/// Deep-merges `overlay` into `target`: maps merge recursively by key, while
/// scalars, arrays, and explicit `null` values replace the base entry.
fn deep_merge(target: &mut serde_json::Value, overlay: serde_json::Value) {
    match (target, overlay) {
        (serde_json::Value::Object(dst), serde_json::Value::Object(src)) => {
            for (k, v) in src {
                if let Some(existing) = dst.get_mut(&k) {
                    deep_merge(existing, v);
                } else {
                    dst.insert(k, v);
                }
            }
        }
        (dst, src) => *dst = src,
    }
}

/// Expands `"$name"` references in color fields (against `[palette]` and
/// `[colors]`) and in `material` fields (against `[materials]`).
fn resolve_references(root: &mut serde_json::Value) -> Result<(), ThemeError> {
    let Some(obj) = root.as_object() else {
        return Ok(());
    };

    // Build lookup tables from top-level [palette], [colors], and [materials].
    // Palette is indexed first so `[colors]` entries pointing to `$palette` can
    // in turn be referenced as `$primary`, `$surface`, etc.
    let mut color_refs: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    if let Some(palette) = obj.get("palette").and_then(|v| v.as_object()) {
        for (k, v) in palette {
            if !v.as_str().is_some_and(|s| s.starts_with('$')) {
                color_refs.insert(k.clone(), v.clone());
            }
        }
    }
    if let Some(colors) = obj.get("colors").and_then(|v| v.as_object()) {
        for (k, v) in colors {
            if let Some(ref_name) = v.as_str().and_then(|s| s.strip_prefix('$')) {
                if let Some(resolved) = color_refs.get(ref_name).cloned() {
                    color_refs.entry(k.clone()).or_insert(resolved);
                }
            } else {
                color_refs.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
    }

    let mut material_refs: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    if let Some(mats) = obj.get("materials").and_then(|v| v.as_object()) {
        for (k, v) in mats {
            material_refs.insert(k.clone(), v.clone());
        }
    }

    resolve_value_tree(root, None, &color_refs, &material_refs)
}

fn resolve_value_tree(
    value: &mut serde_json::Value,
    parent_key: Option<&str>,
    colors: &BTreeMap<String, serde_json::Value>,
    materials: &BTreeMap<String, serde_json::Value>,
) -> Result<(), ThemeError> {
    match value {
        serde_json::Value::Object(map) => {
            // Leave raw definitions inside `[palette]` untouched except color expansion.
            for (k, v) in map.iter_mut() {
                if k == "name"
                    || k == "base"
                    || k == "font_family"
                    || k == "monospace_font_family"
                    || k == "font_features"
                    || k == "separator"
                {
                    continue;
                }
                resolve_value_tree(v, Some(k.as_str()), colors, materials)?;
            }
        }
        serde_json::Value::Array(items) => {
            for item in items.iter_mut() {
                resolve_value_tree(item, parent_key, colors, materials)?;
            }
        }
        serde_json::Value::String(s) => {
            if let Some(ref_name) = s.strip_prefix('$') {
                if parent_key.is_some_and(|k| k == "material" || k.ends_with("_material")) {
                    let mat = materials
                        .get(ref_name)
                        .ok_or_else(|| ThemeError::UnknownMaterial(ref_name.to_string()))?;
                    let mut expanded = mat.clone();
                    resolve_value_tree(&mut expanded, None, colors, materials)?;
                    *value = expanded;
                } else {
                    let col = colors
                        .get(ref_name)
                        .ok_or_else(|| ThemeError::UnknownPaletteColor(ref_name.to_string()))?;
                    *value = col.clone();
                }
            }
        }
        _ => {}
    }
    Ok(())
}

// =============================================================================
// CustomTheme
// =============================================================================

/// A runtime [`Theme`] constructed from a serializable [`ThemeConfig`].
///
/// Once parsed, `CustomTheme` implements [`Theme`] with the same direct field
/// access and zero runtime parsing overhead as built-in Rust themes.
#[derive(Debug, Clone)]
pub struct CustomTheme {
    config: ThemeConfig,
    widget_icons: Option<crate::icons::WidgetIcons>,
    monospace_font_family: Option<String>,
    font_features: Option<lumina::FontFeatures>,
}

impl CustomTheme {
    /// Creates a live theme from an owned [`ThemeConfig`].
    pub fn from_config(config: ThemeConfig) -> Self {
        Self {
            config,
            widget_icons: None,
            monospace_font_family: None,
            font_features: None,
        }
    }

    fn from_json_value(raw: serde_json::Value) -> Result<Self, ThemeError> {
        let mut monospace_font_family: Option<String> = None;
        let mut font_features: Option<lumina::FontFeatures> = None;
        if let Some(obj) = raw.as_object() {
            if let Some(base_name) = obj.get("base").and_then(serde_json::Value::as_str)
                && let Some(base_theme) = resolve_builtin_theme(base_name)
            {
                let mono = base_theme.monospace_font_family();
                if mono != system_monospace_font_family() {
                    monospace_font_family = Some(mono.to_string());
                }
                font_features = base_theme.font_features().filter(|f| !f.is_empty());
            }
            if let Some(val) = obj.get("monospace_font_family") {
                monospace_font_family = serde_json::from_value(val.clone()).map_err(|e| {
                    ThemeError::JsonParse(format!("invalid monospace_font_family: {e}"))
                })?;
            }
            if let Some(val) = obj.get("font_features") {
                let parsed: Option<lumina::FontFeatures> = serde_json::from_value(val.clone())
                    .map_err(|e| ThemeError::JsonParse(format!("invalid font_features: {e}")))?;
                font_features = parsed.filter(|f| !f.is_empty());
            }
        }
        let config = ThemeConfig::from_json_value(raw)?;
        Ok(Self {
            config,
            widget_icons: None,
            monospace_font_family,
            font_features,
        })
    }

    /// Parses a TOML theme document into a live [`CustomTheme`].
    pub fn from_toml(input: &str) -> Result<Self, ThemeError> {
        let raw: serde_json::Value =
            toml::from_str(input).map_err(|e| ThemeError::TomlParse(e.to_string()))?;
        Self::from_json_value(raw)
    }

    /// Parses a JSON theme document into a live [`CustomTheme`].
    pub fn from_json(input: &str) -> Result<Self, ThemeError> {
        let raw: serde_json::Value =
            serde_json::from_str(input).map_err(|e| ThemeError::JsonParse(e.to_string()))?;
        Self::from_json_value(raw)
    }

    /// Parses either JSON or TOML using an optional file path hint.
    pub fn from_str_auto(input: &str, path_hint: Option<&str>) -> Result<Self, ThemeError> {
        let is_json = path_hint
            .and_then(|p| p.rsplit('.').next())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            || input.trim_start().starts_with('{');
        if is_json {
            Self::from_json(input)
        } else {
            Self::from_toml(input)
        }
    }

    /// Loads a `.toml` or `.json` theme file from disk.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_file(path: impl AsRef<std::path::Path>) -> Result<Self, ThemeError> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)?;
        let hint = path.to_str();
        Self::from_str_auto(&content, hint)
    }

    /// Installs widget chrome icons on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }

    /// Sets an explicit monospace font family on this theme (overriding
    /// [`system_monospace_font_family`]).
    pub fn with_monospace_font_family(mut self, family: impl Into<String>) -> Self {
        self.monospace_font_family = Some(family.into());
        self
    }

    /// Sets theme-wide default OpenType font features on this theme.
    pub fn with_font_features(mut self, features: lumina::FontFeatures) -> Self {
        self.font_features = (!features.is_empty()).then_some(features);
        self
    }

    /// Returns the underlying serializable [`ThemeConfig`].
    pub fn config(&self) -> &ThemeConfig {
        &self.config
    }

    /// Returns the theme's optional display name.
    pub fn name(&self) -> Option<&str> {
        self.config.name.as_deref()
    }
}

impl Theme for CustomTheme {
    super::delegate_theme_fields!(self.config, icons: widget_icons);

    fn context_menu(&self) -> ContextMenuTheme {
        self.config.context_menu.clone()
    }

    fn badge(&self) -> BadgeTheme {
        self.config.badge.clone()
    }

    fn toolbar(&self) -> ToolbarTheme {
        self.config.toolbar.clone()
    }

    fn breadcrumb(&self) -> BreadcrumbTheme {
        self.config.breadcrumb.clone()
    }

    fn segmented_control(&self) -> SegmentedControlTheme {
        self.config.segmented_control.clone()
    }

    fn status_bar(&self) -> StatusBarTheme {
        self.config.status_bar.clone()
    }

    fn tooltip_theme(&self) -> TooltipTheme {
        self.config.tooltip.clone()
    }

    fn popover_theme(&self) -> PopoverTheme {
        self.config.popover.clone()
    }

    fn shortcut(&self) -> ShortcutTheme {
        self.config.shortcut.clone()
    }

    fn drag(&self) -> DragTheme {
        self.config.drag.clone()
    }

    fn dialog(&self) -> DialogTheme {
        self.config.dialog.clone()
    }

    fn markdown(&self) -> MarkdownTheme {
        self.config.markdown.clone()
    }

    fn calendar(&self) -> CalendarTheme {
        self.config.calendar.clone()
    }

    fn interaction_feedback(&self) -> InteractionFeedback {
        self.config.interaction_feedback
    }

    fn density(&self) -> Density {
        self.config.density
    }

    fn control_shape(&self) -> ControlShape {
        self.config.control_shape
    }

    fn elevation_style(&self) -> ElevationStyle {
        self.config.elevation_style
    }

    fn scroll_overscroll(&self) -> ScrollOverscroll {
        self.config.scroll_overscroll
    }

    fn button_order(&self) -> ButtonOrder {
        self.config.button_order
    }

    fn separator_style(&self) -> SeparatorStyle {
        self.config.separator_style
    }

    fn text_field_variant(&self) -> TextFieldVariant {
        self.config.text_field_variant
    }

    fn type_scale(&self) -> TypeScale {
        self.config.type_scale
    }

    fn motion_profile(&self) -> MotionProfile {
        self.config.motion_profile
    }

    fn shadow_preset(&self, level: ShadowLevel) -> ShadowPreset {
        self.config.shadows.get(level)
    }

    fn font_family(&self) -> &str {
        match self.config.font_family.as_deref() {
            Some(family) => family,
            None => system_font_family(),
        }
    }

    fn monospace_font_family(&self) -> &str {
        match self.monospace_font_family.as_deref() {
            Some(family) => family,
            None => system_monospace_font_family(),
        }
    }

    fn font_features(&self) -> Option<lumina::FontFeatures> {
        self.font_features.clone().filter(|f| !f.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color_close(a: Color, b: Color) -> bool {
        const EPS: f32 = 0.01;
        (a.linear_r() - b.linear_r()).abs() < EPS
            && (a.linear_g() - b.linear_g()).abs() < EPS
            && (a.linear_b() - b.linear_b()).abs() < EPS
            && (a.alpha() - b.alpha()).abs() < EPS
    }

    #[test]
    fn every_builtin_theme_roundtrips_through_toml_and_json() {
        for &name in BUILTIN_THEME_NAMES {
            let orig = resolve_builtin_theme(name).unwrap_or_else(|| panic!("missing {name}"));
            let cfg = ThemeConfig::from_theme(orig.as_ref());

            let toml_str = cfg
                .to_toml()
                .unwrap_or_else(|e| panic!("{name} to_toml failed: {e}"));
            let from_toml = CustomTheme::from_toml(&toml_str)
                .unwrap_or_else(|e| panic!("{name} from_toml failed: {e}"));

            let json_str = cfg
                .to_json()
                .unwrap_or_else(|e| panic!("{name} to_json failed: {e}"));
            let from_json = CustomTheme::from_json(&json_str)
                .unwrap_or_else(|e| panic!("{name} from_json failed: {e}"));

            for loaded in [&from_toml, &from_json] {
                assert!(
                    color_close(loaded.colors().primary, orig.colors().primary),
                    "{name}: primary mismatch"
                );
                assert!(
                    color_close(loaded.colors().background, orig.colors().background),
                    "{name}: background mismatch"
                );
                assert!(
                    color_close(loaded.colors().text, orig.colors().text),
                    "{name}: text mismatch"
                );
                assert_eq!(loaded.spacing(), orig.spacing(), "{name}: spacing");
                assert_eq!(loaded.radii(), orig.radii(), "{name}: radii");
                assert_eq!(loaded.timing(), orig.timing(), "{name}: timing");
                assert_eq!(loaded.density(), orig.density(), "{name}: density");
                assert_eq!(
                    loaded.control_shape(),
                    orig.control_shape(),
                    "{name}: control_shape"
                );
                assert_eq!(
                    loaded.elevation_style(),
                    orig.elevation_style(),
                    "{name}: elevation_style"
                );
                assert_eq!(
                    loaded.interaction_feedback(),
                    orig.interaction_feedback(),
                    "{name}: interaction_feedback"
                );
                assert_eq!(loaded.type_scale(), orig.type_scale(), "{name}: type_scale");
                assert_eq!(
                    loaded.monospace_font_family(),
                    orig.monospace_font_family(),
                    "{name}: monospace_font_family"
                );
                assert_eq!(
                    loaded.font_features(),
                    orig.font_features(),
                    "{name}: font_features"
                );
                assert_eq!(
                    loaded.motion_profile(),
                    orig.motion_profile(),
                    "{name}: motion_profile"
                );
                assert_eq!(
                    loaded.panel().material.is_some(),
                    orig.panel().material.is_some(),
                    "{name}: panel material presence"
                );
                assert_eq!(
                    loaded.panel().clear_material.is_some(),
                    orig.panel().clear_material.is_some(),
                    "{name}: panel clear_material presence"
                );
                assert_eq!(
                    loaded.panel().elevated_material.is_some(),
                    orig.panel().elevated_material.is_some(),
                    "{name}: panel elevated_material presence"
                );
                assert_eq!(
                    loaded.menu().material.is_some(),
                    orig.menu().material.is_some(),
                    "{name}: menu material presence"
                );
                assert_eq!(
                    loaded.popover_theme().material.is_some(),
                    orig.popover_theme().material.is_some(),
                    "{name}: popover material presence"
                );
                assert_eq!(
                    loaded.dialog().material.is_some(),
                    orig.dialog().material.is_some(),
                    "{name}: dialog material presence"
                );
                assert_eq!(
                    loaded.toast().material.is_some(),
                    orig.toast().material.is_some(),
                    "{name}: toast material presence"
                );
                assert_eq!(
                    loaded.toolbar().material.is_some(),
                    orig.toolbar().material.is_some(),
                    "{name}: toolbar material presence"
                );
                assert_eq!(
                    loaded.status_bar().material.is_some(),
                    orig.status_bar().material.is_some(),
                    "{name}: status_bar material presence"
                );
                assert_eq!(
                    loaded.tooltip_theme().material.is_some(),
                    orig.tooltip_theme().material.is_some(),
                    "{name}: tooltip material presence"
                );
                assert_eq!(
                    loaded.button().primary_surface.is_some(),
                    orig.button().primary_surface.is_some(),
                    "{name}: button primary surface presence"
                );
            }
        }
    }

    #[test]
    fn bare_glass_slug_defaults_to_light_and_glass_dark_resolves_dark() {
        let bare = resolve_builtin_theme("glass").expect("glass");
        let light = resolve_builtin_theme("glass_light").expect("glass_light");
        let dark = resolve_builtin_theme("glass_dark").expect("glass_dark");
        assert!(color_close(
            bare.colors().background,
            light.colors().background
        ));
        assert!(bare.colors().background.luminance() > 0.7);
        assert!(dark.colors().background.luminance() < 0.05);
    }

    #[test]
    fn sparse_toml_inherits_base_and_resolves_palette_and_material_refs() {
        let toml = r##"
name = "Midnight Amber"
base = "obsidian"

[palette]
amber = "#F1CF88"
amber_ring = "rgba(241, 207, 136, 0.5)"

[materials.panel_glass]
corner_smoothing = 0.6
specular_intensity = 0.35

[colors]
primary = "$amber"
focus_ring = "$amber_ring"

[button]
corner_radius = 12.0

[panel]
material = "$panel_glass"

[timing]
fast = 80
"##;

        let theme = CustomTheme::from_toml(toml).expect("sparse theme parses");
        let obsidian = ObsidianTheme::new();

        assert_eq!(theme.name(), Some("Midnight Amber"));
        assert!(color_close(theme.colors().primary, Color::hex(0xF1CF88)));
        assert!(color_close(
            theme.colors().background,
            obsidian.colors().background
        ));
        assert_eq!(theme.button().corner_radius, 12.0);
        assert_eq!(theme.button().height, obsidian.button().height);
        assert_eq!(theme.timing().fast, Duration::from_millis(80));
        assert_eq!(theme.timing().normal, obsidian.timing().normal);
        let panel_mat = theme
            .panel()
            .material
            .as_ref()
            .expect("panel material resolved")
            .to_config();
        assert!((panel_mat.corner_smoothing - 0.6).abs() < 1e-4);
        assert!((panel_mat.specular_intensity - 0.35).abs() < 1e-4);
    }

    #[test]
    fn unknown_base_or_ref_returns_clear_error() {
        assert!(matches!(
            ThemeConfig::from_toml(r#"base = "nonexistent""#),
            Err(ThemeError::UnknownBaseTheme(_))
        ));
        assert!(matches!(
            ThemeConfig::from_toml("[colors]\nprimary = \"$missing\"\n"),
            Err(ThemeError::UnknownPaletteColor(_))
        ));
        assert!(matches!(
            ThemeConfig::from_toml("[panel]\nmaterial = \"$missing\"\n"),
            Err(ThemeError::UnknownMaterial(_))
        ));
    }

    #[test]
    fn auto_detect_parses_both_json_and_toml() {
        let json = r##"{"name":"JsonDark","base":"obsidian","colors":{"primary":"#FF6600"}}"##;
        let from_json = CustomTheme::from_str_auto(json, None).unwrap();
        assert_eq!(from_json.name(), Some("JsonDark"));
        assert!(color_close(
            from_json.colors().primary,
            Color::hex(0xFF6600)
        ));

        let toml = "name = \"TomlLight\"\nbase = \"frosted\"\n[colors]\nprimary = \"#00AA88\"\n";
        let from_toml = CustomTheme::from_str_auto(toml, Some("custom.theme.toml")).unwrap();
        assert_eq!(from_toml.name(), Some("TomlLight"));
        assert!(color_close(
            from_toml.colors().primary,
            Color::hex(0x00AA88)
        ));
    }

    #[test]
    fn accent_change_cascades_across_widgets_and_respects_explicit_overrides() {
        let toml = r##"
base = "obsidian"

[colors]
primary = "#F1CF88"

[checkbox]
checked_background = "#22CC88"
"##;

        let theme = CustomTheme::from_toml(toml).expect("cascade theme parses");
        let obsidian = ObsidianTheme::new();
        let amber = Color::hex(0xF1CF88);
        let dark_ink = Color::hex(0x111113);

        // Un-overridden accent slots cascade automatically.
        assert!(color_close(
            theme.button().primary_background.unwrap(),
            amber
        ));
        assert!(color_close(theme.button().secondary_text.unwrap(), amber));
        assert!(color_close(theme.button().primary_text.unwrap(), dark_ink));
        assert!(color_close(theme.toggle().on_color.unwrap(), amber));
        assert!(color_close(theme.slider().track_fill.unwrap(), amber));
        assert!(color_close(theme.tabs().indicator_color.unwrap(), amber));
        assert!(color_close(theme.tabs().active_text.unwrap(), amber));
        assert!(color_close(
            theme.list().selected_background.unwrap(),
            amber
        ));
        assert!(color_close(theme.list().selected_text.unwrap(), dark_ink));
        assert!(color_close(
            theme.menu().selected_background.unwrap(),
            amber
        ));
        assert!(color_close(
            theme.text_input().focus_border_color.unwrap(),
            amber
        ));
        assert!(color_close(theme.text_input().cursor_color.unwrap(), amber));
        assert!(color_close(theme.progress().fill_color.unwrap(), amber));
        assert!(color_close(
            theme.split_view().divider_drag_color.unwrap(),
            amber
        ));
        assert!(color_close(theme.focus_ring().color, amber.with_alpha(0.7)));

        // Explicit widget override takes precedence over cascade.
        assert!(color_close(
            theme.checkbox().checked_background.unwrap(),
            Color::hex(0x22CC88)
        ));

        // Unchanged base tokens stay intact.
        assert!(color_close(
            theme.colors().background,
            obsidian.colors().background
        ));
    }

    #[test]
    fn seed_synthesizes_polarity_scales_and_honors_precedence() {
        let toml = r##"
base = "frosted"

[seed]
polarity = "dark"
neutral_hue = 240.0
neutral_chroma = 0.015
surface_contrast = 1.2
accent = "#E06C75"
radius_scale = 1.5
spacing_scale = 1.25
type_scale_factor = 1.1

[colors]
surface = "#222430"

[button]
primary_background = "#FFAA00"
"##;

        let theme = CustomTheme::from_toml(toml).expect("seeded theme parses");
        let frosted = FrostedTheme::new();
        let coral = Color::hex(0xE06C75);
        let custom_surface = Color::hex(0x222430);

        // Seed flipped polarity from light base to dark.
        assert!(theme.colors().background.luminance() < 0.18);
        assert!(theme.colors().text.luminance() > 0.5);

        // Precedence: explicit [colors].surface beats [seed] and cascades to panels.
        assert!(color_close(theme.colors().surface, custom_surface));
        assert!(color_close(
            theme.toolbar().background.unwrap(),
            custom_surface
        ));

        // Precedence: explicit [button].primary_background beats [seed].accent,
        // while un-overridden widgets still follow [seed].accent.
        assert!(color_close(
            theme.button().primary_background.unwrap(),
            Color::hex(0xFFAA00)
        ));
        assert!(color_close(theme.toggle().on_color.unwrap(), coral));
        assert!(color_close(theme.tabs().indicator_color.unwrap(), coral));

        // Scales and radii propagated.
        assert!(theme.radii().md > frosted.radii().md);
        assert!(theme.spacing().md > frosted.spacing().md);
        assert!(
            theme.type_scale().ramp[crate::TextTier::Body].size
                > frosted.type_scale().ramp[crate::TextTier::Body].size
        );
        assert_eq!(theme.panel().corner_radius, theme.radii().lg);
    }

    #[test]
    fn from_seed_matches_toml_resolution() {
        let seed = ThemeSeed {
            polarity: ThemePolarity::Dark,
            neutral_hue: 220.0,
            neutral_chroma: 0.012,
            surface_contrast: 1.0,
            accent: Color::hex(0x52C4B0),
            success: None,
            warning: None,
            error: None,
            radius_scale: 1.25,
            spacing_scale: 1.0,
            type_scale_factor: 1.0,
        };
        let direct = ThemeConfig::from_seed(Some("obsidian"), seed).expect("from_seed succeeds");
        let toml = r##"
base = "obsidian"

[seed]
polarity = "dark"
neutral_hue = 220.0
neutral_chroma = 0.012
surface_contrast = 1.0
accent = "#52C4B0"
radius_scale = 1.25
"##;
        let parsed = ThemeConfig::from_toml(toml).expect("toml parses");

        assert!(color_close(direct.colors.primary, parsed.colors.primary));
        assert!(color_close(
            direct.colors.background,
            parsed.colors.background
        ));
        assert!(color_close(direct.colors.surface, parsed.colors.surface));
        assert!(color_close(
            direct.button.primary_background.unwrap(),
            parsed.button.primary_background.unwrap()
        ));
        assert_eq!(direct.radii, parsed.radii);
        assert_eq!(direct.panel.corner_radius, parsed.panel.corner_radius);
    }

    #[test]
    fn gel_button_surface_retints_hue_on_accent_change() {
        let aqua_orig = AquaTheme::new();
        let orig_stop = aqua_orig.button().primary_surface.as_ref().unwrap().fill[0].0;
        let orig_hue = Oklch::from_color(orig_stop).h;

        let toml = r##"
base = "aqua"

[colors]
primary = "#E05A47"
"##;
        let retinted = CustomTheme::from_toml(toml).expect("aqua accent override parses");
        let new_stop = retinted.button().primary_surface.as_ref().unwrap().fill[0].0;
        let new_hue = Oklch::from_color(new_stop).h;
        let target_hue = Oklch::from_color(Color::hex(0xE05A47)).h;

        let diff_orig = ((new_hue - orig_hue + 540.0).rem_euclid(360.0) - 180.0).abs();
        let diff_target = ((new_hue - target_hue + 540.0).rem_euclid(360.0) - 180.0).abs();
        assert!(diff_orig > 90.0, "expected Aqua gel stop to shift hue");
        assert!(
            diff_target < 5.0,
            "expected retinted stop near {target_hue}°, got {new_hue}°"
        );
    }

    #[test]
    fn chained_palette_to_colors_to_widget_ref_resolves() {
        let toml = r##"
base = "obsidian"

[palette]
brand = "#F1CF88"

[colors]
primary = "$brand"

[button]
ghost_text_color = "$primary"
"##;
        let theme = CustomTheme::from_toml(toml).expect("chained ref parses");
        assert!(color_close(
            theme.button().ghost_text_color.unwrap(),
            Color::hex(0xF1CF88)
        ));
    }

    #[test]
    fn control_shape_sharp_and_pill_cascade_cleanly() {
        let sharp = CustomTheme::from_toml("base = \"obsidian\"\ncontrol_shape = \"sharp\"\n")
            .expect("sharp parses");
        assert_eq!(sharp.button().corner_radius, 0.0);
        assert_eq!(sharp.panel().corner_radius, 0.0);

        let pill = CustomTheme::from_toml("base = \"obsidian\"\ncontrol_shape = \"pill\"\n")
            .expect("pill parses");
        assert_eq!(pill.button().corner_radius, pill.button().height * 0.5);
        assert_eq!(pill.panel().corner_radius, pill.radii().lg);
    }

    #[test]
    fn role_consumers_and_roundtrip_accessors() {
        assert_eq!(ThemeColorRole::ALL.len(), 19);
        assert!(!ThemeConfig::role_consumers(ThemeColorRole::Primary).is_empty());
        assert!(!ThemeConfig::role_consumers(ThemeColorRole::Surface).is_empty());
        assert!(!ThemeConfig::role_consumers(ThemeColorRole::Border).is_empty());

        let mut colors = ObsidianTheme::new().colors().clone();
        let probe = Color::hex(0x123456);
        for &role in ThemeColorRole::ALL {
            role.set(&mut colors, probe);
            assert!(color_close(role.get(&colors), probe));
        }
    }

    #[test]
    fn cascaded_focus_ring_clears_wcag_ui_contrast_on_light_and_dark_bases() {
        use super::super::contrast_ratio;

        for (base, accent) in [
            ("frosted", "#006EE6"),
            ("obsidian", "#0A74E6"),
            ("frosted", "#FACC15"),
            ("obsidian", "#5B4AE0"),
        ] {
            let toml = format!("base = \"{base}\"\n\n[colors]\nprimary = \"{accent}\"\n");
            let theme = CustomTheme::from_toml(&toml).expect("parses");
            let ratio = contrast_ratio(theme.focus_ring().color, theme.colors().surface);
            assert!(
                ratio >= 3.0,
                "base={base} accent={accent} cascaded focus ring ratio {ratio:.2} < 3.0"
            );
        }
    }

    #[test]
    fn primary_cascade_preserves_nonsolid_widget_fills_on_breeze_and_vista() {
        // Breeze Light's primary button is a lightly tinted face, not a solid
        // accent block; changing `colors.primary` must keep it light rather
        // than overwriting it with a dark solid fill.
        let breeze_base = BreezeTheme::new();
        let breeze =
            CustomTheme::from_toml("base = \"breeze_light\"\n\n[colors]\nprimary = \"#0E71A3\"\n")
                .expect("breeze custom parses");
        let btn_bg = breeze.button().primary_background.expect("primary bg");
        assert!(
            btn_bg.luminance() > 0.65,
            "Breeze tinted primary button must stay light, got lum={:.3}",
            btn_bg.luminance()
        );
        assert!(
            color_close(breeze.button().primary_text.unwrap(), Color::hex(0x0E71A3)),
            "Breeze accent label should follow the updated primary accent"
        );
        assert!(
            color_close(
                breeze.button().secondary_text.unwrap(),
                breeze_base.button().secondary_text.unwrap()
            ),
            "Breeze neutral secondary button text must stay dark"
        );

        // Vista's primary button uses an Aero surface gradient with dark ink,
        // and its list selection is a pale tinted blue with dark ink.
        let vista_base = VistaTheme::new();
        let vista = CustomTheme::from_toml("base = \"vista\"\n\n[colors]\nprimary = \"#205888\"\n")
            .expect("vista custom parses");
        assert!(
            vista.button().primary_background.is_none(),
            "Vista gradient button should keep primary_background unset"
        );
        assert!(
            color_close(
                vista.button().primary_text.unwrap(),
                vista_base.button().primary_text.unwrap()
            ),
            "Vista Aero button text must stay dark over its light silver gradient"
        );
        let sel_bg = vista.list().selected_background.expect("list selected bg");
        assert!(
            sel_bg.luminance() > 0.60,
            "Vista pale list selection should stay light, got lum={:.3}",
            sel_bg.luminance()
        );
        assert!(
            color_close(
                vista.list().selected_text.unwrap(),
                vista_base.list().selected_text.unwrap()
            ),
            "Vista list selection text must stay dark"
        );

        // Aqua's glossy checkboxes/tabs keep dark ink over their retinted gel.
        let aqua_base = AquaTheme::new();
        let aqua = CustomTheme::from_toml("base = \"aqua\"\n\n[colors]\nprimary = \"#C83E7C\"\n")
            .expect("aqua custom parses");
        assert!(
            color_close(
                aqua.checkbox().check_color.unwrap(),
                aqua_base.checkbox().check_color.unwrap()
            ),
            "Aqua glossy checkbox checkmark must keep dark ink"
        );
        assert!(
            color_close(
                aqua.tabs().active_text.unwrap(),
                aqua_base.tabs().active_text.unwrap()
            ),
            "Aqua glossy active tab must keep dark ink"
        );
        let base_mid = aqua_base.checkbox().checked_gloss.as_ref().unwrap().fill[3].0;
        let retinted_mid = aqua.checkbox().checked_gloss.as_ref().unwrap().fill[3].0;
        assert!(
            retinted_mid.linear_r() > base_mid.linear_r(),
            "Aqua checked gloss should retint toward the custom primary hue"
        );
        let seg_base = aqua_base.segmented_control();
        let seg_retinted = aqua.segmented_control();
        assert_eq!(seg_retinted.style, crate::SegmentedControlStyle::Joined);
        assert!(
            color_close(
                seg_retinted.active_text.unwrap(),
                seg_base.active_text.unwrap()
            ),
            "Aqua glossy segmented control active text must keep dark ink"
        );
        let seg_base_mid = seg_base.active_gloss.as_ref().unwrap().fill[3].0;
        let seg_retinted_mid = seg_retinted.active_gloss.as_ref().unwrap().fill[3].0;
        assert!(
            seg_retinted_mid.linear_r() > seg_base_mid.linear_r(),
            "Aqua segmented control active gloss should retint toward custom primary hue"
        );
        let seg_base_rim = seg_base.active_border.unwrap();
        let seg_retinted_rim = seg_retinted.active_border.unwrap();
        assert!(
            seg_retinted_rim.linear_r() > seg_base_rim.linear_r(),
            "Aqua segmented control active border should retint toward custom primary hue"
        );
    }

    #[test]
    fn adwaita_primary_cascade_updates_solid_button_and_radio_disc() {
        let adw =
            CustomTheme::from_toml("base = \"adwaita_light\"\n\n[colors]\nprimary = \"#2EC27E\"\n")
                .expect("adwaita custom parses");
        assert!(color_close(
            adw.button().primary_background.unwrap(),
            Color::hex(0x2EC27E)
        ));
        assert!(color_close(
            adw.radio().checked_background.unwrap(),
            Color::hex(0x2EC27E)
        ));
        let adw_base = AdwaitaTheme::new();
        assert!(color_close(
            adw.button().secondary_text.unwrap(),
            adw_base.button().secondary_text.unwrap()
        ));
        assert_eq!(
            adw.button().secondary_border,
            Some((0.0, Color::TRANSPARENT))
        );
    }

    #[test]
    fn toml_and_json_roundtrip_monospace_family_and_font_features() {
        let toml = r#"
base = "frosted"
font_family = "Inter"
monospace_font_family = "JetBrains Mono"

[font_features]
cv11 = true
zero = true
liga = false
salt = 2
"#;
        let theme = CustomTheme::from_toml(toml).expect("parse custom theme");
        assert_eq!(theme.font_family(), "Inter");
        assert_eq!(theme.monospace_font_family(), "JetBrains Mono");
        let feats = theme.font_features().expect("font_features present");
        let val = |tag: &[u8; 4]| {
            feats
                .as_slice()
                .iter()
                .find(|f| &f.tag == tag)
                .map(|f| f.value)
        };
        assert_eq!(val(b"cv11"), Some(1));
        assert_eq!(val(b"zero"), Some(1));
        assert_eq!(val(b"liga"), Some(0));
        assert_eq!(val(b"salt"), Some(2));

        // JSON parsing and CustomTheme builders preserve monospace family and every feature tag.
        let json = r#"{
            "base": "frosted",
            "font_family": "Inter",
            "monospace_font_family": "JetBrains Mono",
            "font_features": { "cv11": true, "zero": true, "liga": false, "salt": 2 }
        }"#;
        let from_json = CustomTheme::from_json(json).expect("parse custom theme json");
        let built = CustomTheme::from_config(ThemeConfig::from_theme(&theme))
            .with_monospace_font_family("JetBrains Mono")
            .with_font_features(feats.clone());
        for loaded in [&from_json, &built] {
            assert_eq!(loaded.monospace_font_family(), "JetBrains Mono");
            assert_eq!(loaded.font_features(), theme.font_features());
        }
    }

    #[test]
    fn segmented_control_theme_round_trips_toml() {
        let toml = r##"
base = "aqua"

[segmented_control]
style = "joined"
padding_horizontal = 12.0
border_width = 1.0
divider = [1.0, "#707078"]
active_border = "#114488"
"##;
        let custom = CustomTheme::from_toml(toml).expect("segmented_control TOML parses");
        let seg = custom.segmented_control();
        assert_eq!(seg.style, crate::SegmentedControlStyle::Joined);
        assert_eq!(seg.padding_horizontal, Some(12.0));
        assert_eq!(seg.border_width, Some(1.0));
        assert!(seg.active_gloss.is_some());
        assert!(seg.inactive_gloss.is_some());
        let (div_w, div_col) = seg.divider.expect("divider parsed");
        assert_eq!(div_w, 1.0);
        assert!(color_close(div_col, Color::hex(0x707078)));
        assert!(color_close(
            seg.active_border.expect("active_border parsed"),
            Color::hex(0x114488)
        ));

        let serialized = custom.config().to_toml().expect("round-trip serialize");
        let reparsed = CustomTheme::from_toml(&serialized).expect("round-trip parse");
        assert_eq!(
            reparsed.segmented_control().style,
            crate::SegmentedControlStyle::Joined
        );
        assert_eq!(reparsed.segmented_control().padding_horizontal, Some(12.0));
    }
}
