//! Perceptual color math (OKLCH), WCAG 2.1 contrast evaluation, and harmonic
//! token derivation helpers for theming.
//!
//! All conversions operate directly on [`lumina::Color`]'s linear sRGB channels
//! with zero external dependencies and gamut-preserving chroma clamping.

use lumina::Color;

use super::ThemeColors;

/// Semantic color role within [`ThemeColors`], used for token cascade and
/// editor provenance inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ThemeColorRole {
    /// Primary brand/accent color (`colors.primary`).
    Primary,
    /// Secondary supporting ink/accent (`colors.secondary`).
    Secondary,
    /// Root canvas/window background (`colors.background`).
    Background,
    /// Card and panel surface (`colors.surface`).
    Surface,
    /// Elevated popover, menu, and dialog surface (`colors.surface_elevated`).
    SurfaceElevated,
    /// Primary text ink (`colors.text`).
    Text,
    /// Secondary muted text ink (`colors.text_secondary`).
    TextSecondary,
    /// Tertiary placeholder and metadata ink (`colors.text_tertiary`).
    TextTertiary,
    /// Disabled control fill (`colors.disabled`).
    Disabled,
    /// Destructive/error semantic color (`colors.error`).
    Error,
    /// Positive/success semantic color (`colors.success`).
    Success,
    /// Caution/warning semantic color (`colors.warning`).
    Warning,
    /// Structural control/container border (`colors.border`).
    Border,
    /// Hairline section divider (`colors.divider`).
    Divider,
    /// Keyboard focus indicator color (`colors.focus_ring`).
    FocusRing,
    /// Active text/row selection wash (`colors.selection`).
    Selection,
    /// Subtle pointer hover tint (`colors.hover_overlay`).
    HoverOverlay,
    /// Subtle pointer press tint (`colors.press_overlay`).
    PressOverlay,
    /// Alternating table/list row stripe (`colors.row_stripe`).
    RowStripe,
}

impl ThemeColorRole {
    /// All semantic color roles in canonical display order.
    pub const ALL: &'static [Self] = &[
        Self::Primary,
        Self::Secondary,
        Self::Background,
        Self::Surface,
        Self::SurfaceElevated,
        Self::Text,
        Self::TextSecondary,
        Self::TextTertiary,
        Self::Disabled,
        Self::Error,
        Self::Success,
        Self::Warning,
        Self::Border,
        Self::Divider,
        Self::FocusRing,
        Self::Selection,
        Self::HoverOverlay,
        Self::PressOverlay,
        Self::RowStripe,
    ];

    /// Exact TOML/JSON field name inside `[colors]`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Background => "background",
            Self::Surface => "surface",
            Self::SurfaceElevated => "surface_elevated",
            Self::Text => "text",
            Self::TextSecondary => "text_secondary",
            Self::TextTertiary => "text_tertiary",
            Self::Disabled => "disabled",
            Self::Error => "error",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Border => "border",
            Self::Divider => "divider",
            Self::FocusRing => "focus_ring",
            Self::Selection => "selection",
            Self::HoverOverlay => "hover_overlay",
            Self::PressOverlay => "press_overlay",
            Self::RowStripe => "row_stripe",
        }
    }

    /// Human-readable display label for theme editors and contrast audits.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Primary => "Primary Accent",
            Self::Secondary => "Secondary",
            Self::Background => "Background",
            Self::Surface => "Surface",
            Self::SurfaceElevated => "Elevated Surface",
            Self::Text => "Primary Text",
            Self::TextSecondary => "Secondary Text",
            Self::TextTertiary => "Tertiary Text",
            Self::Disabled => "Disabled",
            Self::Error => "Error",
            Self::Success => "Success",
            Self::Warning => "Warning",
            Self::Border => "Border",
            Self::Divider => "Divider",
            Self::FocusRing => "Focus Ring",
            Self::Selection => "Selection",
            Self::HoverOverlay => "Hover Overlay",
            Self::PressOverlay => "Press Overlay",
            Self::RowStripe => "Row Stripe",
        }
    }

    /// Reads this role's color from `colors`.
    pub const fn get(self, colors: &ThemeColors) -> Color {
        match self {
            Self::Primary => colors.primary,
            Self::Secondary => colors.secondary,
            Self::Background => colors.background,
            Self::Surface => colors.surface,
            Self::SurfaceElevated => colors.surface_elevated,
            Self::Text => colors.text,
            Self::TextSecondary => colors.text_secondary,
            Self::TextTertiary => colors.text_tertiary,
            Self::Disabled => colors.disabled,
            Self::Error => colors.error,
            Self::Success => colors.success,
            Self::Warning => colors.warning,
            Self::Border => colors.border,
            Self::Divider => colors.divider,
            Self::FocusRing => colors.focus_ring,
            Self::Selection => colors.selection,
            Self::HoverOverlay => colors.hover_overlay,
            Self::PressOverlay => colors.press_overlay,
            Self::RowStripe => colors.row_stripe,
        }
    }

    /// Writes `value` into this role's field on `colors`.
    pub fn set(self, colors: &mut ThemeColors, value: Color) {
        match self {
            Self::Primary => colors.primary = value,
            Self::Secondary => colors.secondary = value,
            Self::Background => colors.background = value,
            Self::Surface => colors.surface = value,
            Self::SurfaceElevated => colors.surface_elevated = value,
            Self::Text => colors.text = value,
            Self::TextSecondary => colors.text_secondary = value,
            Self::TextTertiary => colors.text_tertiary = value,
            Self::Disabled => colors.disabled = value,
            Self::Error => colors.error = value,
            Self::Success => colors.success = value,
            Self::Warning => colors.warning = value,
            Self::Border => colors.border = value,
            Self::Divider => colors.divider = value,
            Self::FocusRing => colors.focus_ring = value,
            Self::Selection => colors.selection = value,
            Self::HoverOverlay => colors.hover_overlay = value,
            Self::PressOverlay => colors.press_overlay = value,
            Self::RowStripe => colors.row_stripe = value,
        }
    }

    /// Returns the dotted `ThemeConfig` paths automatically derived from this
    /// semantic color role when not explicitly overridden.
    pub const fn consumers(self) -> &'static [&'static str] {
        match self {
            Self::Primary => &[
                "button.primary_background",
                "button.primary_hover",
                "button.primary_pressed",
                "button.primary_text",
                "button.secondary_text",
                "text_input.focus_border_color",
                "text_input.cursor_color",
                "checkbox.checked_background",
                "checkbox.check_color",
                "slider.track_fill",
                "list.selected_background",
                "list.selected_text",
                "menu.hover_background",
                "menu.selected_background",
                "menu.selected_text",
                "tabs.indicator_color",
                "tabs.active_text",
                "toggle.on_color",
                "radio.checked_border",
                "progress.fill_color",
                "progress.spinner_color",
                "split_view.divider_hover_color",
                "split_view.divider_drag_color",
                "table.resize_handle_color",
                "toolbar.active_background",
                "toolbar.active_text",
                "colors.focus_ring",
                "colors.selection",
            ],
            Self::Secondary => &[],
            Self::Background => &[
                "scroll_view.thumb_color",
                "scroll_view.thumb_hover_color",
                "slider.track_background",
                "progress.track_color",
                "toggle.off_color",
            ],
            Self::Surface => &[
                "panel.background",
                "menu_bar.background",
                "toolbar.background",
                "status_bar.background",
                "table.header_background",
                "checkbox.unchecked_background",
                "text_input.background",
            ],
            Self::SurfaceElevated => &[
                "menu.background",
                "toast.background",
                "popover.background",
                "dialog.background",
                "tooltip.background",
            ],
            Self::Text => &[
                "label.color",
                "text_input.text_color",
                "menu_bar.title_color",
                "menu_bar.active_text",
                "toast.text_color",
                "dialog.title_color",
                "tooltip.text_color",
                "button.ghost_text_color",
            ],
            Self::TextSecondary => &[
                "label.secondary_color",
                "checkbox.unchecked_border",
                "menu.shortcut_color",
                "menu.chevron_color",
                "menu.section_color",
                "tabs.inactive_text",
                "dialog.body_color",
                "table.header_text_color",
                "table.sort_indicator_color",
            ],
            Self::TextTertiary => &[
                "text_input.placeholder_color",
                "split_view.handle_color",
                "button.disabled_text",
            ],
            Self::Disabled => &["button.disabled_background"],
            Self::Error => &[
                "focus_ring.danger_color",
                "button.danger_background",
                "button.danger_hover",
                "button.danger_pressed",
                "button.danger_text",
                "toast.error_background",
            ],
            Self::Success => &["toast.success_background"],
            Self::Warning => &["toast.warning_background"],
            Self::Border => &[
                "panel.border_color",
                "text_input.border_color",
                "menu.border_color",
                "menu_bar.border_color",
                "popover.border_color",
                "dialog.border_color",
                "tooltip.border_color",
                "toolbar.border_color",
                "tabs.border_bottom",
            ],
            Self::Divider => &[
                "menu.separator_color",
                "toolbar.separator_color",
                "split_view.divider_color",
                "table.border_color",
            ],
            Self::FocusRing => &["focus_ring.color"],
            Self::Selection => &["text_input.selection_color"],
            Self::HoverOverlay => &[
                "button.ghost_hover_background",
                "checkbox.hover_background",
                "list.hover_background",
                "menu_bar.hover_background",
                "tabs.hover_background",
            ],
            Self::PressOverlay => &[],
            Self::RowStripe => &["table.stripe_color", "list.stripe_color"],
        }
    }
}

/// Light or dark polarity for a theme's surface hierarchy and state shading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum ThemePolarity {
    /// Light background with dark ink.
    #[default]
    Light,
    /// Dark background with light ink.
    Dark,
}

impl ThemePolarity {
    /// Infers polarity from a background color's relative luminance.
    ///
    /// Threshold `0.18` sits at the WCAG perceptual midpoint between pure
    /// black and pure white (roughly sRGB `#767676`).
    #[inline]
    pub fn from_background(background: Color) -> Self {
        if background.luminance() < 0.18 {
            Self::Dark
        } else {
            Self::Light
        }
    }

    /// Returns `true` for [`Self::Dark`].
    #[inline]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// Perceptual color coordinates in Björn Ottosson's OKLCH cylindrical space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklch {
    /// Perceptual lightness in `[0.0, 1.0]`.
    pub l: f32,
    /// Perceptual chroma (`>= 0.0`, typically `0.0..=0.33` within sRGB).
    pub c: f32,
    /// Hue angle in degrees `[0.0, 360.0)`.
    pub h: f32,
}

impl Oklch {
    /// Creates an OKLCH coordinate, normalizing `h` into `[0.0, 360.0)`.
    #[inline]
    pub fn new(l: f32, c: f32, h: f32) -> Self {
        let h_norm = if h.is_finite() {
            h.rem_euclid(360.0)
        } else {
            0.0
        };
        Self {
            l: if l.is_finite() { l } else { 0.0 },
            c: if c.is_finite() { c.max(0.0) } else { 0.0 },
            h: h_norm,
        }
    }

    /// Converts a linear sRGB [`Color`] into OKLCH.
    pub fn from_color(color: Color) -> Self {
        let r = if color.linear_r().is_finite() {
            color.linear_r()
        } else {
            0.0
        };
        let g = if color.linear_g().is_finite() {
            color.linear_g()
        } else {
            0.0
        };
        let b = if color.linear_b().is_finite() {
            color.linear_b()
        } else {
            0.0
        };

        let l = 0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_995 * b;
        let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
        let s = 0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b;

        let l_ = l.cbrt();
        let m_ = m.cbrt();
        let s_ = s.cbrt();

        let ok_l = 0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_;
        let ok_a = 1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_;
        let ok_b = 0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_;

        let c = ok_a.hypot(ok_b);
        let h = if c < 1e-6 {
            0.0
        } else {
            ok_b.atan2(ok_a).to_degrees().rem_euclid(360.0)
        };

        Self { l: ok_l, c, h }
    }

    /// Converts OKLCH directly to unclamped linear sRGB `(r, g, b)`.
    fn to_linear_rgb_unclamped(self) -> (f32, f32, f32) {
        let rad = self.h.to_radians();
        let ok_a = self.c * rad.cos();
        let ok_b = self.c * rad.sin();

        let l_ = self.l + 0.396_337_78 * ok_a + 0.215_803_76 * ok_b;
        let m_ = self.l - 0.105_561_346 * ok_a - 0.063_854_17 * ok_b;
        let s_ = self.l - 0.089_484_18 * ok_a - 1.291_485_5 * ok_b;

        let l = l_ * l_ * l_;
        let m = m_ * m_ * m_;
        let s = s_ * s_ * s_;

        let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
        let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s;
        let b = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
        (r, g, b)
    }

    /// Converts OKLCH into an in-gamut linear sRGB [`Color`] with `alpha`.
    ///
    /// When the requested `(L, C, H)` lies outside the sRGB gamut, chroma is
    /// reduced by binary search while holding lightness and hue constant so
    /// hue shifts never occur.
    pub fn to_color_clamped(self, alpha: f32) -> Color {
        let a = if alpha.is_finite() {
            alpha.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let l = if self.l.is_finite() {
            self.l.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if l <= 0.0 {
            return Color::linear(0.0, 0.0, 0.0, a);
        }
        if l >= 1.0 {
            return Color::linear(1.0, 1.0, 1.0, a);
        }

        let c_in = if self.c.is_finite() {
            self.c.max(0.0)
        } else {
            0.0
        };
        let h = if self.h.is_finite() {
            self.h.rem_euclid(360.0)
        } else {
            0.0
        };

        let in_gamut = |(r, g, b): (f32, f32, f32)| -> bool {
            const EPS: f32 = 1e-6;
            (-EPS..=1.0 + EPS).contains(&r)
                && (-EPS..=1.0 + EPS).contains(&g)
                && (-EPS..=1.0 + EPS).contains(&b)
        };

        let probe = Self { l, c: c_in, h };
        let rgb = probe.to_linear_rgb_unclamped();
        if in_gamut(rgb) {
            return Color::linear(
                rgb.0.clamp(0.0, 1.0),
                rgb.1.clamp(0.0, 1.0),
                rgb.2.clamp(0.0, 1.0),
                a,
            );
        }

        // Bisect chroma toward 0 while keeping L and H fixed.
        let mut lo = 0.0_f32;
        let mut hi = c_in;
        for _ in 0..18 {
            let mid = 0.5 * (lo + hi);
            let cand = Self { l, c: mid, h }.to_linear_rgb_unclamped();
            if in_gamut(cand) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let best = Self { l, c: lo, h }.to_linear_rgb_unclamped();
        Color::linear(
            best.0.clamp(0.0, 1.0),
            best.1.clamp(0.0, 1.0),
            best.2.clamp(0.0, 1.0),
            a,
        )
    }

    /// Returns a copy with `delta_l` added to lightness, clamped to `[0.0, 1.0]`.
    #[inline]
    pub fn shift_lightness(self, delta_l: f32) -> Self {
        Self {
            l: (self.l + delta_l).clamp(0.0, 1.0),
            ..self
        }
    }

    /// Returns a copy with hue rotated by `delta_deg` degrees.
    #[inline]
    pub fn shift_hue(self, delta_deg: f32) -> Self {
        Self::new(self.l, self.c, self.h + delta_deg)
    }
}

/// WCAG 2.1 contrast conformance grade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContrastGrade {
    /// Contrast ratio below `3.0:1`.
    Fail,
    /// Contrast ratio in `[3.0, 4.5)` — passes WCAG AA for large text & UI components.
    AaLarge,
    /// Contrast ratio in `[4.5, 7.0)` — passes WCAG AA for normal body text.
    Aa,
    /// Contrast ratio `>= 7.0:1` — passes WCAG AAA for normal body text.
    Aaa,
}

impl ContrastGrade {
    /// Classifies a WCAG 2.1 contrast ratio.
    #[inline]
    pub fn from_ratio(ratio: f32) -> Self {
        if ratio >= 7.0 {
            Self::Aaa
        } else if ratio >= 4.5 {
            Self::Aa
        } else if ratio >= 3.0 {
            Self::AaLarge
        } else {
            Self::Fail
        }
    }

    /// Short human-readable badge label (`"AAA"`, `"AA"`, `"AA Large"`, `"Fail"`).
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fail => "Fail",
            Self::AaLarge => "AA Large",
            Self::Aa => "AA",
            Self::Aaa => "AAA",
        }
    }
}

/// Alpha-composites `fg` over `bg` using Porter-Duff `source-over` in linear RGB.
pub fn composite_over(fg: Color, bg: Color) -> Color {
    let a_f = fg.alpha().clamp(0.0, 1.0);
    let a_b = bg.alpha().clamp(0.0, 1.0);
    let out_a = a_f + a_b * (1.0 - a_f);
    if out_a <= 1e-6 {
        return Color::TRANSPARENT;
    }
    let inv = 1.0 / out_a;
    let r = (fg.linear_r() * a_f + bg.linear_r() * a_b * (1.0 - a_f)) * inv;
    let g = (fg.linear_g() * a_f + bg.linear_g() * a_b * (1.0 - a_f)) * inv;
    let b = (fg.linear_b() * a_f + bg.linear_b() * a_b * (1.0 - a_f)) * inv;
    Color::linear(r, g, b, out_a)
}

/// Composites `fg` over `bg` in gamma-encoded sRGB space — matching
/// `lumina-ui`'s default `BlendSpace::Srgb` compositing pipeline.
pub fn composite_over_srgb(fg: Color, bg: Color) -> Color {
    let a_f = fg.alpha().clamp(0.0, 1.0);
    let a_b = bg.alpha().clamp(0.0, 1.0);
    let out_a = a_f + a_b * (1.0 - a_f);
    if out_a <= 1e-6 {
        return Color::TRANSPARENT;
    }
    let [fr, fg_c, fb, _] = fg.to_srgba();
    let [br, bg_c, bb, _] = bg.to_srgba();
    let inv = 1.0 / out_a;
    Color::srgba(
        (fr * a_f + br * a_b * (1.0 - a_f)) * inv,
        (fg_c * a_f + bg_c * a_b * (1.0 - a_f)) * inv,
        (fb * a_f + bb * a_b * (1.0 - a_f)) * inv,
        out_a,
    )
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) of `fg` over `bg`.
///
/// Translucent foreground colors (`fg.a < 1.0`) are composited over an opaque
/// projection of `bg` before evaluating relative luminance.
pub fn contrast_ratio(fg: Color, bg: Color) -> f32 {
    let opaque_bg = Color::linear(
        bg.linear_r().clamp(0.0, 1.0),
        bg.linear_g().clamp(0.0, 1.0),
        bg.linear_b().clamp(0.0, 1.0),
        1.0,
    );
    let eff_fg = if fg.alpha() < 0.9999 {
        composite_over(fg, opaque_bg)
    } else {
        Color::linear(
            fg.linear_r().clamp(0.0, 1.0),
            fg.linear_g().clamp(0.0, 1.0),
            fg.linear_b().clamp(0.0, 1.0),
            1.0,
        )
    };
    let l1 = eff_fg.luminance().max(0.0);
    let l2 = opaque_bg.luminance().max(0.0);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Picks a high-contrast readable ink color (white or deep charcoal) for `bg`.
///
/// Uses OKLCH perceptual lightness (`L >= 0.72` → dark ink, otherwise white)
/// rather than raw WCAG 2.1 linear-luminance comparison, which infamously
/// prefers black text over saturated blues like `#0A84FF` despite white ink
/// reading far more legibly to the eye.
pub fn best_ink(bg: Color) -> Color {
    let dark_ink = Color::hex(0x111113);
    if Oklch::from_color(bg).l >= 0.72 {
        dark_ink
    } else {
        Color::WHITE
    }
}

/// Minimally nudges `fg`'s OKLCH lightness away from `bg` until the pair
/// reaches `target_ratio` (preserving hue, chroma where in-gamut, and alpha).
///
/// If moving in the primary direction saturates at white/black before hitting
/// `target_ratio`, the opposite direction is tested and the higher-contrast
/// result is returned.
pub fn nudge_lightness_for_contrast(fg: Color, bg: Color, target_ratio: f32) -> Color {
    if contrast_ratio(fg, bg) >= target_ratio {
        return fg;
    }

    let fg_ok = Oklch::from_color(fg);
    let bg_ok = Oklch::from_color(bg);
    let go_lighter = bg_ok.l < 0.5;

    let search = |toward_white: bool| -> Color {
        let endpoint = if toward_white { 1.0_f32 } else { 0.0_f32 };
        let extreme = Oklch::new(endpoint, fg_ok.c, fg_ok.h).to_color_clamped(fg.alpha());
        if contrast_ratio(extreme, bg) < target_ratio {
            return extreme;
        }
        let mut lo = fg_ok.l;
        let mut hi = endpoint;
        for _ in 0..18 {
            let mid = 0.5 * (lo + hi);
            let cand = Oklch::new(mid, fg_ok.c, fg_ok.h).to_color_clamped(fg.alpha());
            if contrast_ratio(cand, bg) >= target_ratio {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Oklch::new(hi, fg_ok.c, fg_ok.h).to_color_clamped(fg.alpha())
    };

    let primary = search(go_lighter);
    if contrast_ratio(primary, bg) >= target_ratio {
        return primary;
    }
    let fallback = search(!go_lighter);
    if contrast_ratio(fallback, bg) > contrast_ratio(primary, bg) {
        fallback
    } else {
        primary
    }
}

/// Adjusts `fg` to meet `target_ratio` over `bg` while preserving hue and
/// chroma as much as possible.
///
/// For translucent colors (`fg.a < 1.0`), raises alpha toward `1.0` first so
/// translucent focus rings and borders keep their hue instead of collapsing to
/// gray/black at low opacity. If opaque `fg` still falls short of
/// `target_ratio`, falls back to [`nudge_lightness_for_contrast`] at full
/// opacity.
pub fn nudge_for_contrast(fg: Color, bg: Color, target_ratio: f32) -> Color {
    if contrast_ratio(fg, bg) >= target_ratio {
        return fg;
    }

    if fg.alpha() < 0.9999 {
        let opaque = fg.with_alpha(1.0);
        if contrast_ratio(opaque, bg) >= target_ratio {
            let mut lo = fg.alpha().clamp(0.0, 1.0);
            let mut hi = 1.0_f32;
            for _ in 0..18 {
                let mid = 0.5 * (lo + hi);
                if contrast_ratio(fg.with_alpha(mid), bg) >= target_ratio {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return fg.with_alpha(hi);
        }
        return nudge_lightness_for_contrast(opaque, bg, target_ratio);
    }

    nudge_lightness_for_contrast(fg, bg, target_ratio)
}

/// Derives an opaque foreground ink color from `accent` that meets
/// `target_ratio` against `bg`.
///
/// When opaque `accent` already clears `target_ratio` over `bg` (for example,
/// a bright accent on a dark surface), it is returned unchanged. Otherwise its
/// OKLCH lightness is minimally nudged away from `bg` via
/// [`nudge_lightness_for_contrast`] while preserving hue and chroma — turning
/// bright light-mode fill accents (such as golden amber) into legible text ink
/// on light surfaces or tinted pills without altering the theme's fill accent.
pub fn accessible_ink(accent: Color, bg: Color, target_ratio: f32) -> Color {
    let opaque = accent.with_alpha(1.0);
    if contrast_ratio(opaque, bg) >= target_ratio {
        opaque
    } else {
        nudge_lightness_for_contrast(opaque, bg, target_ratio)
    }
}

/// Coordinated translucent fill, translucent border, and WCAG AA foreground ink
/// derived from an accent color over a backing surface.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct TintedSurface {
    /// Translucent tinted background (`accent` at `bg_alpha`).
    pub background: Color,
    /// Translucent accent border (`accent` at `border_alpha`).
    pub border: Color,
    /// Opaque foreground ink derived from `accent` guaranteed to meet WCAG AA
    /// (`>= 4.5:1`) over `background` composited onto the backing surface.
    pub ink: Color,
}

/// Derives a coordinated [`TintedSurface`] (background fill, border, and WCAG AA
/// `>= 4.5:1` foreground ink) from `accent` over `surface`.
///
/// Checks contrast against both linear (`composite_over`) and gamma-encoded
/// (`composite_over_srgb`) projections of `background` over `surface`, so text
/// and icons remain legible in both color spaces.
pub fn tinted_surface(
    accent: Color,
    surface: Color,
    bg_alpha: f32,
    border_alpha: f32,
) -> TintedSurface {
    let opaque_surface = Color::linear(
        surface.linear_r().clamp(0.0, 1.0),
        surface.linear_g().clamp(0.0, 1.0),
        surface.linear_b().clamp(0.0, 1.0),
        1.0,
    );
    let background = accent.with_alpha(bg_alpha.clamp(0.0, 1.0));
    let border = accent.with_alpha(border_alpha.clamp(0.0, 1.0));
    let eff_linear = composite_over(background, opaque_surface);
    let eff_srgb = composite_over_srgb(background, opaque_surface);
    let ink = accessible_ink(accent, eff_linear, 4.5);
    let ink = accessible_ink(ink, eff_srgb, 4.5);
    TintedSurface {
        background,
        border,
        ink,
    }
}

/// Derives a keyboard focus ring color from `accent` that meets WCAG 1.4.11
/// (`>= 3.0:1`) against `surface`.
///
/// Starts at `accent.with_alpha(0.7)` (preserving translucent focus halos when
/// they already clear `3.0:1`, such as bright accents on dark surfaces) and
/// raises alpha — or nudges lightness if opaque `accent` is still too low
/// contrast — until the ring clears `3.05:1` (leaving headroom for 8-bit hex
/// serialization).
pub fn derive_focus_ring(accent: Color, surface: Color) -> Color {
    nudge_for_contrast(accent.with_alpha(0.7), surface, 3.05)
}

/// Derives a perceptually balanced hover state color from `base`.
pub fn derive_hover(base: Color, polarity: ThemePolarity) -> Color {
    let delta = match polarity {
        ThemePolarity::Dark => 0.045,
        ThemePolarity::Light => -0.045,
    };
    Oklch::from_color(base)
        .shift_lightness(delta)
        .to_color_clamped(base.alpha())
}

/// Derives a perceptually balanced pressed state color from `base`.
pub fn derive_pressed(base: Color, polarity: ThemePolarity) -> Color {
    let delta = match polarity {
        ThemePolarity::Dark => -0.055,
        ThemePolarity::Light => -0.09,
    };
    Oklch::from_color(base)
        .shift_lightness(delta)
        .to_color_clamped(base.alpha())
}

/// Derives harmonic `(success, warning, error)` colors tuned to `polarity` and
/// perceptually balanced with `accent`'s chroma.
pub fn derive_semantic_harmonics(accent: Color, polarity: ThemePolarity) -> (Color, Color, Color) {
    let accent_c = Oklch::from_color(accent).c.clamp(0.08, 0.22);
    let chroma = (0.14 + 0.35 * (accent_c - 0.14)).clamp(0.11, 0.21);
    let (l_success, l_warning, l_error) = match polarity {
        ThemePolarity::Dark => (0.74, 0.78, 0.67),
        ThemePolarity::Light => (0.56, 0.66, 0.56),
    };
    let success = Oklch::new(l_success, chroma, 146.0).to_color_clamped(1.0);
    let warning = Oklch::new(l_warning, (chroma * 0.95).min(0.19), 72.0).to_color_clamped(1.0);
    let error = Oklch::new(l_error, (chroma * 1.1).min(0.22), 27.0).to_color_clamped(1.0);
    (success, warning, error)
}

/// Neutral surface, ink, border, and overlay colors synthesized from a macro
/// polarity, neutral hue/chroma, and surface-depth contrast step.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SurfaceRamp {
    /// Root canvas/window background.
    pub background: Color,
    /// Card and panel surface.
    pub surface: Color,
    /// Elevated popover, dropdown, and modal surface.
    pub surface_elevated: Color,
    /// Primary readable ink.
    pub text: Color,
    /// Secondary muted ink.
    pub text_secondary: Color,
    /// Tertiary placeholder and metadata ink.
    pub text_tertiary: Color,
    /// Disabled control fill (distinct from `surface_elevated`).
    pub disabled: Color,
    /// Subtle structural border.
    pub border: Color,
    /// Hairline section divider.
    pub divider: Color,
    /// Subtle translucent hover tint.
    pub hover_overlay: Color,
    /// Subtle translucent press tint.
    pub press_overlay: Color,
    /// Subtle alternating table/list row stripe.
    pub row_stripe: Color,
}

/// Generates a cohesive neutral [`SurfaceRamp`] in OKLCH.
///
/// - `neutral_hue`: OKLCH hue in degrees (`0..360`).
/// - `neutral_chroma`: neutral tint saturation, clamped to `[0.0, 0.04]`.
/// - `surface_contrast`: elevation stepping multiplier, clamped to `[0.5, 2.0]` (`1.0` = balanced).
pub fn derive_surface_ramp(
    polarity: ThemePolarity,
    neutral_hue: f32,
    neutral_chroma: f32,
    surface_contrast: f32,
) -> SurfaceRamp {
    let h = if neutral_hue.is_finite() {
        neutral_hue.rem_euclid(360.0)
    } else {
        0.0
    };
    let c = if neutral_chroma.is_finite() {
        neutral_chroma.clamp(0.0, 0.04)
    } else {
        0.0
    };
    let k = if surface_contrast.is_finite() {
        surface_contrast.clamp(0.5, 2.0)
    } else {
        1.0
    };

    match polarity {
        ThemePolarity::Dark => {
            let bg_l = 0.165_f32;
            let surf_l = (bg_l + 0.048 * k).min(0.32);
            let elev_l = (bg_l + 0.108 * k).min(0.42);
            let dis_l = (bg_l + 0.142 * k).min(0.46);
            let div_l = (0.28 + 0.05 * k).min(0.45);
            SurfaceRamp {
                background: Oklch::new(bg_l, c * 0.85, h).to_color_clamped(1.0),
                surface: Oklch::new(surf_l, c, h).to_color_clamped(1.0),
                surface_elevated: Oklch::new(elev_l, c * 1.05, h).to_color_clamped(1.0),
                text: Oklch::new(0.97, c * 0.25, h).to_color_clamped(1.0),
                text_secondary: Oklch::new(0.71, c * 0.6, h).to_color_clamped(1.0),
                text_tertiary: Oklch::new(0.54, c * 0.5, h).to_color_clamped(1.0),
                disabled: Oklch::new(dis_l, c * 0.6, h).to_color_clamped(1.0),
                border: Color::WHITE.with_alpha((0.14 * k.sqrt()).clamp(0.08, 0.28)),
                divider: Oklch::new(div_l, c * 0.8, h).to_color_clamped(1.0),
                hover_overlay: Color::WHITE.with_alpha(0.06),
                press_overlay: Color::WHITE.with_alpha(0.11),
                row_stripe: Color::WHITE.with_alpha(0.025),
            }
        }
        ThemePolarity::Light => {
            let bg_l = (0.96 - 0.018 * (k - 1.0)).clamp(0.91, 0.975);
            let surf_l = (0.988 - 0.004 * (k - 1.0).max(0.0)).clamp(0.975, 0.992);
            let elev_l = 1.0_f32;
            let dis_l = (0.91 - 0.03 * k).clamp(0.80, 0.92);
            let div_l = (0.88 - 0.04 * k).clamp(0.75, 0.91);
            SurfaceRamp {
                background: Oklch::new(bg_l, c * 0.75, h).to_color_clamped(1.0),
                surface: Oklch::new(surf_l, c * 0.45, h).to_color_clamped(1.0),
                surface_elevated: Oklch::new(elev_l, 0.0, h).to_color_clamped(1.0),
                text: Oklch::new(0.20, c * 0.5, h).to_color_clamped(1.0),
                text_secondary: Oklch::new(0.45, c * 0.6, h).to_color_clamped(1.0),
                text_tertiary: Oklch::new(0.58, c * 0.5, h).to_color_clamped(1.0),
                disabled: Oklch::new(dis_l, c * 0.4, h).to_color_clamped(1.0),
                border: Color::BLACK.with_alpha((0.12 * k.sqrt()).clamp(0.08, 0.25)),
                divider: Oklch::new(div_l, c * 0.6, h).to_color_clamped(1.0),
                hover_overlay: Color::BLACK.with_alpha(0.045),
                press_overlay: Color::BLACK.with_alpha(0.09),
                row_stripe: Color::BLACK.with_alpha(0.025),
            }
        }
    }
}

/// Retints a color in OKLCH by replacing its hue with `target_hue` while
/// preserving lightness, alpha, and proportional chroma (useful for re-tinting
/// multi-stop gradients such as gel [`super::ButtonSurface`] stops).
pub fn retint_hue(color: Color, target_accent: Color) -> Color {
    let src = Oklch::from_color(color);
    if src.c < 0.015 {
        return color;
    }
    let dst = Oklch::from_color(target_accent);
    let chroma = (src.c * (dst.c / 0.16).clamp(0.4, 1.4)).min(0.32);
    Oklch::new(src.l, chroma, dst.h).to_color_clamped(color.alpha())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_color(a: Color, b: Color, eps: f32) -> bool {
        (a.linear_r() - b.linear_r()).abs() < eps
            && (a.linear_g() - b.linear_g()).abs() < eps
            && (a.linear_b() - b.linear_b()).abs() < eps
            && (a.alpha() - b.alpha()).abs() < eps
    }

    #[test]
    fn oklch_roundtrips_standard_srgb_colors() {
        let samples = [
            Color::BLACK,
            Color::WHITE,
            Color::hex(0x0A84FF),
            Color::hex(0x30D158),
            Color::hex(0xFF9F0A),
            Color::hex(0xFF453A),
            Color::hex(0xF1CF88),
            Color::hex(0x1C1C1E),
            Color::hex(0x7C3AED),
        ];
        for c in samples {
            let ok = Oklch::from_color(c);
            let back = ok.to_color_clamped(c.alpha());
            assert!(
                approx_color(c, back, 2e-3),
                "round-trip drift for {c:?}: ok={ok:?}, back={back:?}"
            );
        }
    }

    #[test]
    fn oklch_clamping_preserves_gamut_and_hue() {
        let extreme = Oklch::new(0.75, 0.45, 140.0);
        let clamped = extreme.to_color_clamped(0.8);
        assert!((0.0..=1.0).contains(&clamped.linear_r()));
        assert!((0.0..=1.0).contains(&clamped.linear_g()));
        assert!((0.0..=1.0).contains(&clamped.linear_b()));
        assert!((clamped.alpha() - 0.8).abs() < 1e-6);

        let back = Oklch::from_color(clamped);
        assert!((back.l - 0.75).abs() < 0.02, "lightness drifted: {back:?}");
        let hue_diff = ((back.h - 140.0 + 540.0).rem_euclid(360.0) - 180.0).abs();
        assert!(hue_diff < 2.0, "hue drifted: {back:?}");
    }

    #[test]
    fn wcag_contrast_and_alpha_compositing() {
        let bw = contrast_ratio(Color::WHITE, Color::BLACK);
        assert!((bw - 21.0).abs() < 0.01);
        assert_eq!(ContrastGrade::from_ratio(bw), ContrastGrade::Aaa);

        let same = contrast_ratio(Color::hex(0x445566), Color::hex(0x445566));
        assert!((same - 1.0).abs() < 0.01);
        assert_eq!(ContrastGrade::from_ratio(same), ContrastGrade::Fail);

        // Translucent white over black should have much lower contrast than opaque white.
        let translucent = contrast_ratio(Color::WHITE.with_alpha(0.25), Color::BLACK);
        assert!(translucent > 1.5 && translucent < 10.0, "got {translucent}");
    }

    #[test]
    fn best_ink_and_nudge_lightness_meet_target_contrast() {
        assert_eq!(best_ink(Color::hex(0x0A84FF)), Color::WHITE);
        assert_eq!(best_ink(Color::hex(0xF1CF88)), Color::hex(0x111113));

        let bg = Color::hex(0x1C1C1E);
        let low_contrast = Color::hex(0x444448);
        assert!(contrast_ratio(low_contrast, bg) < 4.5);
        let fixed = nudge_lightness_for_contrast(low_contrast, bg, 4.5);
        assert!(
            contrast_ratio(fixed, bg) >= 4.49,
            "fixed contrast was {}",
            contrast_ratio(fixed, bg)
        );
    }

    #[test]
    fn surface_ramps_hit_wcag_aa_for_primary_and_secondary_text() {
        for polarity in [ThemePolarity::Dark, ThemePolarity::Light] {
            for (hue, chroma, contrast) in [
                (0.0, 0.0, 1.0),
                (250.0, 0.018, 1.0),
                (60.0, 0.015, 1.5),
                (210.0, 0.01, 0.7),
            ] {
                let ramp = derive_surface_ramp(polarity, hue, chroma, contrast);
                let primary_r = contrast_ratio(ramp.text, ramp.surface);
                let secondary_r = contrast_ratio(ramp.text_secondary, ramp.surface);
                let tertiary_r = contrast_ratio(ramp.text_tertiary, ramp.surface);
                assert!(
                    primary_r >= 7.0,
                    "{polarity:?} primary text contrast {primary_r:.2} < 7.0"
                );
                assert!(
                    secondary_r >= 4.5,
                    "{polarity:?} secondary text contrast {secondary_r:.2} < 4.5"
                );
                assert!(
                    tertiary_r >= 3.0,
                    "{polarity:?} tertiary text contrast {tertiary_r:.2} < 3.0"
                );
                assert_ne!(ramp.disabled, ramp.surface_elevated);
            }
        }
    }

    #[test]
    fn nudge_for_contrast_raises_alpha_before_changing_hue_or_lightness() {
        let light_surface = Color::hex(0xF2F2F7);
        let faint_ring = Color::hex(0x0070E8).with_alpha(0.5);
        assert!(contrast_ratio(faint_ring, light_surface) < 3.0);

        let fixed = nudge_for_contrast(faint_ring, light_surface, 3.05);
        assert!(
            contrast_ratio(fixed, light_surface) >= 3.0,
            "fixed focus ring contrast was {}",
            contrast_ratio(fixed, light_surface)
        );
        // RGB channels stay identical; only alpha increased.
        assert!((fixed.linear_r() - faint_ring.linear_r()).abs() < 1e-5);
        assert!((fixed.linear_g() - faint_ring.linear_g()).abs() < 1e-5);
        assert!((fixed.linear_b() - faint_ring.linear_b()).abs() < 1e-5);
        assert!(fixed.alpha() > faint_ring.alpha());

        // Translucent black border on light surface cannot darken further, so alpha rises.
        let hairline = Color::BLACK.with_alpha(0.18);
        let stronger = nudge_for_contrast(hairline, light_surface, 1.5);
        assert!(contrast_ratio(stronger, light_surface) >= 1.49);
        assert!(stronger.alpha() > hairline.alpha());
    }

    #[test]
    fn derive_focus_ring_meets_non_text_contrast_on_light_and_dark_surfaces() {
        let light_surface = Color::hex(0xF2F2F7);
        let dark_surface = Color::hex(0x1C1C1E);

        for accent in [
            Color::hex(0x0070E8),
            Color::hex(0x0A74E6),
            Color::hex(0xF1CF88),
            Color::hex(0xFACC15),
        ] {
            for surface in [light_surface, dark_surface] {
                let ring = derive_focus_ring(accent, surface);
                let ratio = contrast_ratio(ring, surface);
                assert!(
                    ratio >= 3.0,
                    "focus ring {ring:?} for {accent:?} on {surface:?} had contrast {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn accessible_ink_preserves_passing_accents_and_nudges_light_mode_fills() {
        let light_surface = Color::hex(0xFEFDFC);
        let dark_surface = Color::hex(0x33312D);
        let light_amber = Color::hex(0xE2BA5A);
        let dark_amber = Color::hex(0xF1CF88);

        assert_eq!(accessible_ink(dark_amber, dark_surface, 4.5), dark_amber);

        let nudged = accessible_ink(light_amber, light_surface, 4.5);
        assert!(
            contrast_ratio(nudged, light_surface) >= 4.49,
            "nudged amber contrast {} < 4.5",
            contrast_ratio(nudged, light_surface)
        );
        assert_eq!(nudged.alpha(), 1.0);
        let orig_h = Oklch::from_color(light_amber).h;
        let nudged_h = Oklch::from_color(nudged).h;
        assert!(
            (orig_h - nudged_h).abs() < 5.0,
            "hue drifted from {orig_h:.1} to {nudged_h:.1}"
        );
    }

    #[test]
    fn tinted_surface_meets_wcag_aa_on_light_and_dark_surfaces() {
        let light_surface = Color::hex(0xFEFDFC);
        let dark_surface = Color::hex(0x1C1C1E);
        for accent in [
            Color::hex(0xE2BA5A), // bright amber on light
            Color::hex(0x0A84FF), // blue
            Color::hex(0x30D158), // green
            Color::hex(0xFF453A), // red
        ] {
            for (surface, bg_a, border_a) in
                [(light_surface, 0.12, 0.30), (dark_surface, 0.18, 0.36)]
            {
                let pair = tinted_surface(accent, surface, bg_a, border_a);
                assert!((pair.background.alpha() - bg_a).abs() < 1e-5);
                assert!((pair.border.alpha() - border_a).abs() < 1e-5);
                assert!((pair.ink.alpha() - 1.0).abs() < 1e-5);

                let r_linear = contrast_ratio(pair.ink, composite_over(pair.background, surface));
                let r_srgb =
                    contrast_ratio(pair.ink, composite_over_srgb(pair.background, surface));
                assert!(
                    r_linear >= 4.49 && r_srgb >= 4.49,
                    "tinted_surface contrast below 4.5 for {accent:?} on {surface:?}: linear={r_linear:.2}, srgb={r_srgb:.2}"
                );
            }
        }
    }
}
