//! Aqua Theme — glossy gel controls over pinstriped light gray.
//!
//! A light theme built around translucent "gel" push buttons: a three-stop
//! gradient body, a four-shadow stack (drop shadow, tight rim, inset crease,
//! inset bloom), a blurred top shine that washes the label's glyph tops, and a
//! blurred bottom glow — all clipped by the capsule. Keyboard focus is a soft
//! halo pushed onto the same shadow stack rather than a ring.
//!
//! The gel recipe is carried by [`ButtonSurface`](super::ButtonSurface); the
//! reference values live in `docs/completed/AQUA_THEME_PLAN.md` and are proven
//! pixel-for-pixel by lumina's `gel` visual fixtures.
//!
//! Two appearances are provided:
//!
//! - [`AquaTheme::new`] — **Blue** (the default appearance).
//! - [`AquaTheme::graphite`] — **Graphite**, the desaturated-gray variant.
//!   Aqua predates dark modes, so Graphite — not a dark theme — fills the
//!   alternate slot in a [`ThemeContext`](super::ThemeContext) pair.
//!
//! # Color Palette (Blue)
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #3A78D4 | Selection, focus, checkboxes |
//! | Background | #ECECEC | Window body (pinstriped by the demo) |
//! | Surface | #FFFFFF | Fields, cards |
//! | Text Primary | #1A1A1A | Near-black body text |
//! | Error | #E5503D | Destructive actions |

use lumina::{Color, Shadow};

use super::{
    ButtonSurface, ButtonTheme, CheckboxTheme, ControlShape, FocusRingTheme, Gloss,
    HighlightAnchor, IconButtonMetrics, InteractionStates, LabelTheme, ListTheme, MenuBarTheme,
    MenuTheme, PanelTheme, ProgressTheme, RadioTheme, RadiusScale, ScrollViewTheme,
    SegmentedControlStyle, SegmentedControlTheme, SelectTheme, SliderTheme, SpacingScale,
    SpinnerStyle, SplitViewTheme, SurfaceHighlight, SurfaceLabel, TableTheme, TabsTheme,
    TextInputTheme, TextTier, Theme, ThemeColors, ThemeTiming, ThumbMaterial, ThumbVisuals,
    ToastTheme, ToggleTheme, TypeRamp, TypeScale,
};

/// Aqua theme color palette.
///
/// Two accent families — Blue and Graphite — over a shared light, near-neutral
/// set of surfaces, text, and borders.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Aqua selection / accent blue — used for highlights, focus, checkboxes.
    pub const AQUA: Color = Color::hex(0x3A78D4);

    /// Blue drop shadow under the gel button's label (`rgba(30,77,161,.5)`).
    pub const GEL_TEXT_SHADOW: Color = Color::hex(0x1E4DA1);

    /// Silver body base for regular (non-default) gel push buttons.
    pub const SILVER: Color = Color::hex(0xD8D8DC);

    // Graphite — the desaturated alternate appearance.
    pub const GRAPHITE: Color = Color::hex(0x8A8A8F);

    // Semantic (error warmed slightly to read against the light chrome).
    pub const SUCCESS: Color = Color::hex(0x34C759);
    pub const WARNING: Color = Color::hex(0xFF9500);
    pub const ERROR: Color = Color::hex(0xE5503D);

    // Text — Aqua leaned near-black.
    pub const TEXT_PRIMARY: Color = Color::hex(0x1A1A1A);
    pub const TEXT_SECONDARY: Color = Color::hex(0x5A5A5E);
    pub const TEXT_TERTIARY: Color = Color::hex(0x909096);

    // Backgrounds — light window gray; white surfaces sit on top.
    pub const BACKGROUND: Color = Color::hex(0xECECEC);
    pub const SURFACE: Color = Color::hex(0xF6F6F6);
    pub const SURFACE_ELEVATED: Color = Color::WHITE;

    // Borders — Aqua had defined gray edges, stronger than a frosted hairline.
    pub const BORDER: Color = Color::BLACK.with_alpha(0.28);
    pub const DIVIDER: Color = Color::BLACK.with_alpha(0.12);

    // Overlays
    pub const HOVER_OVERLAY: Color = Color::BLACK.with_alpha(0.05);
    pub const PRESS_OVERLAY: Color = Color::BLACK.with_alpha(0.10);

    // Disabled
    pub const DISABLED_BG: Color = Color::hex(0xE2E2E4);
    pub const DISABLED_TEXT: Color = Color::hex(0x9A9A9E);
}

// =============================================================================
// Gel Surfaces
// =============================================================================
//
// Geometry is the CSS reference (1em = 48px, button 84px tall) scaled to
// Aqua's 32px control height: every length × 32/84 ≈ 0.381. The derivation
// table lives in docs/completed/AQUA_THEME_PLAN.md Part B. (At the theme's 13px font
// the reference proportion 1.75em would be 23px; 32px matches the toolkit's
// control scale instead, with the gel scaled to fit.)

/// Colors that vary between the blue, graphite, and silver gels; the geometry
/// is shared.
struct GelColors {
    /// Body gradient: top, middle (at 50%), bottom.
    fill: [Color; 3],
    /// Outer drop shadow.
    drop: Color,
    /// Tight outer rim shadow hugging the bottom edge.
    rim: Color,
    /// Dark inset crease along the top.
    crease: Color,
    /// Wide inset bloom (rendered with spread).
    bloom: Color,
    /// Focus halo.
    focus: Color,
    /// Blurred label shadow (`None` = plain label).
    label_shadow: Option<Color>,
}

/// Assembles a gel [`ButtonSurface`] from a color family.
fn gel_surface(colors: GelColors) -> ButtonSurface {
    ButtonSurface {
        fill: vec![
            (colors.fill[0], 0.0),
            (colors.fill[1], 0.5),
            (colors.fill[2], 1.0),
        ],
        shadows: vec![
            // 0 .375em .5em — the drop shadow.
            Shadow {
                offset: [0.0, 6.9],
                blur: 9.1,
                spread: 0.0,
                color: colors.drop,
                inset: false,
            },
            // 0 .125em .125em — the tight rim.
            Shadow {
                offset: [0.0, 2.3],
                blur: 2.3,
                spread: 0.0,
                color: colors.rim,
                inset: false,
            },
            // inset 0 .25em .5em — the dark crease under the top edge.
            Shadow {
                offset: [0.0, 4.6],
                blur: 9.1,
                spread: 0.0,
                color: colors.crease,
                inset: true,
            },
            // inset 0 .375em .5em .25em — the wide bloom.
            Shadow {
                offset: [0.0, 6.9],
                blur: 9.1,
                spread: 4.6,
                color: colors.bloom,
                inset: true,
            },
        ],
        highlights: vec![
            // :before — the top shine. Radii 2em 2em .5em .5em; the overlap
            // rule turns the oversized top arcs into tangent side-arcs.
            SurfaceHighlight {
                inset_x: 8.0,
                height: 10.6,
                anchor: HighlightAnchor::Top(1.6),
                corner_radii: [36.6, 36.6, 9.1, 9.1],
                fill: vec![
                    (Color::rgba(255, 255, 255, 230), 0.0),
                    (Color::rgba(255, 255, 255, 77), 1.0),
                ],
                blur: 0.4,
                above_label: true,
            },
            // :after — the bottom glow, a soft capsule of bounced light.
            SurfaceHighlight {
                inset_x: 11.4,
                height: 10.6,
                anchor: HighlightAnchor::Bottom(3.2),
                corner_radii: [13.7; 4],
                fill: vec![
                    (Color::rgba(255, 255, 255, 51), 0.0),
                    (Color::rgba(255, 255, 255, 128), 1.0),
                ],
                blur: 1.1,
                above_label: false,
            },
        ],
        // :focus — one more glow on the stack.
        focus_shadow: Some(Shadow {
            offset: [0.0, 0.0],
            blur: 9.1,
            spread: 0.0,
            color: colors.focus,
            inset: false,
        }),
        hover_brightness: 0.05,
        pressed_brightness: -0.10,
        hover_fill: None,
        pressed_fill: None,
        hover_shadows: None,
        pressed_shadows: None,
        label: Some(SurfaceLabel {
            outline: None,
            // 0 .25em .2em at the 13px label font.
            shadow: colors.label_shadow.map(|c| (c, [0.0, 3.25], 2.6)),
            // .0375em tracking.
            letter_spacing: 0.5,
        }),
    }
}

/// The blue gel — the CSS reference's colors, verbatim.
fn blue_gel() -> ButtonSurface {
    gel_surface(GelColors {
        fill: [
            Color::rgba(0, 65, 184, 159),
            Color::rgba(45, 115, 199, 159),
            Color::rgba(33, 160, 196, 159),
        ],
        drop: Color::rgba(0, 0, 0, 77),
        rim: Color::rgba(0, 78, 187, 128),
        crease: Color::rgba(0, 17, 49, 204),
        bloom: Color::rgba(0, 78, 187, 191),
        focus: Color::rgba(52, 106, 227, 128),
        label_shadow: Some(palette::GEL_TEXT_SHADOW.with_alpha(0.5)),
    })
}

/// The danger gel — the blue family's relationships transposed to the
/// `ERROR` red: deep saturated top, the base red at the waist, an
/// orange-shifted bottom (red's analog of blue's cyan drift), with rim and
/// bloom sharing one darker red the way the blue gel's do.
fn danger_gel() -> ButtonSurface {
    gel_surface(GelColors {
        fill: [
            Color::rgba(166, 24, 12, 159),
            Color::rgba(210, 72, 50, 159),
            Color::rgba(226, 128, 74, 159),
        ],
        drop: Color::rgba(0, 0, 0, 77),
        rim: Color::rgba(178, 44, 28, 128),
        crease: Color::rgba(56, 9, 4, 204),
        bloom: Color::rgba(178, 44, 28, 191),
        focus: palette::ERROR.with_alpha(0.5),
        label_shadow: Some(Color::hex(0x7A1B10).with_alpha(0.5)),
    })
}

/// The graphite gel — the blue family desaturated to warm grays.
fn graphite_gel() -> ButtonSurface {
    gel_surface(GelColors {
        fill: [
            Color::rgba(75, 75, 85, 159),
            Color::rgba(110, 110, 120, 159),
            Color::rgba(135, 140, 148, 159),
        ],
        drop: Color::rgba(0, 0, 0, 77),
        rim: Color::rgba(90, 90, 100, 128),
        crease: Color::rgba(15, 15, 25, 204),
        bloom: Color::rgba(90, 90, 100, 191),
        focus: palette::GRAPHITE.with_alpha(0.55),
        label_shadow: Some(Color::BLACK.with_alpha(0.3)),
    })
}

/// The silver gel for regular (non-default) push buttons: a bright white
/// gloss over light gray, with much subtler shadows than the accent gel.
fn silver_gel(focus: Color) -> ButtonSurface {
    gel_surface(GelColors {
        fill: [
            Color::rgba(255, 255, 255, 242),
            Color::rgba(238, 238, 242, 217),
            Color::rgba(216, 216, 222, 204),
        ],
        drop: Color::rgba(0, 0, 0, 51),
        rim: Color::rgba(0, 0, 0, 38),
        crease: Color::rgba(40, 40, 50, 89),
        bloom: Color::rgba(130, 130, 140, 102),
        focus,
        label_shadow: None,
    })
}

/// The menu surface's pinstripes: the wallpaper's 4px rhythm at a whisper of
/// the wallpaper's contrast (white over `SURFACE` rather than `BACKGROUND`),
/// so item text stays effortlessly readable. The px period keeps the bands
/// exactly 4px whatever height the menu's items dictate — the constraint that
/// made striped menus impossible with box-normalized stops.
fn menu_pinstripe() -> lumina::GradientDefinition {
    lumina::Gradient::linear(90.0)
        .stop(palette::SURFACE, 0.0)
        .stop(palette::SURFACE, 0.5)
        .stop(Color::WHITE, 0.5)
        .stop(Color::WHITE, 1.0)
        .repeating()
        .period_px(8.0)
        .build()
}

// =============================================================================
// Glossy Aqua Control Faces (Blue & Graphite)
// =============================================================================

/// Accent-varying colors for every glossy Aqua control beyond push buttons.
struct AquaAccentPalette {
    accent: Color,
    primary_gel: ButtonSurface,
    /// Six-stop cylindrical gel curve: top edge, bright specular highlight,
    /// upper gel body, saturated core inflection, bright bottom bounce, luminous
    /// bottom rim.
    gel_stops: [Color; 6],
    /// Brightened stops for hovered scrollbar thumbs.
    gel_hover_stops: [Color; 6],
    /// 1px inset rim around accent gel controls.
    rim: Color,
    /// Subtle dark inset crease under the lit edge.
    crease: Color,
    /// Rich glossy gradient for selected list rows (paired with white text).
    selection_stops: [Color; 4],
    selection_rim: Color,
    /// Trough tint for the progress bar's horizontal Aqua ripple bands.
    wave_trough: Color,
}

fn blue_accent() -> AquaAccentPalette {
    AquaAccentPalette {
        accent: palette::AQUA,
        primary_gel: blue_gel(),
        gel_stops: [
            Color::hex(0x4E8BE0),
            Color::hex(0xB8DFFE),
            Color::hex(0x63A8EE),
            Color::hex(0x2F7EE0),
            Color::hex(0x73C9FA),
            Color::hex(0xB2ECFF),
        ],
        gel_hover_stops: [
            Color::hex(0x5B98E8),
            Color::hex(0xCCE8FF),
            Color::hex(0x76B6F3),
            Color::hex(0x428EE8),
            Color::hex(0x86D4FC),
            Color::hex(0xC4F1FF),
        ],
        rim: Color::hex(0x1E54A3),
        crease: Color::rgba(0, 26, 77, 72),
        selection_stops: [
            Color::hex(0x5598E6),
            Color::hex(0x3D82D8),
            Color::hex(0x2F74CE),
            Color::hex(0x2665BE),
        ],
        selection_rim: Color::hex(0x1D55A4),
        wave_trough: Color::rgba(0, 48, 148, 30),
    }
}

fn graphite_accent() -> AquaAccentPalette {
    AquaAccentPalette {
        accent: palette::GRAPHITE,
        primary_gel: graphite_gel(),
        gel_stops: [
            Color::hex(0x7E848E),
            Color::hex(0xDCDEE2),
            Color::hex(0x9FA5AE),
            Color::hex(0x7A818B),
            Color::hex(0xB3B8C0),
            Color::hex(0xD5D8DD),
        ],
        gel_hover_stops: [
            Color::hex(0x8C929C),
            Color::hex(0xE6E8EC),
            Color::hex(0xADB3BC),
            Color::hex(0x89909A),
            Color::hex(0xC0C5CD),
            Color::hex(0xDFE2E6),
        ],
        rim: Color::hex(0x525760),
        crease: Color::rgba(15, 18, 25, 68),
        selection_stops: [
            Color::hex(0x9096A0),
            Color::hex(0x7A808A),
            Color::hex(0x6A707A),
            Color::hex(0x5D636D),
        ],
        selection_rim: Color::hex(0x4C515A),
        wave_trough: Color::rgba(35, 38, 46, 26),
    }
}

fn inset_rim(color: Color) -> Shadow {
    Shadow {
        offset: [0.0, 0.0],
        blur: 0.0,
        spread: 1.0,
        color,
        inset: true,
    }
}

fn soft_drop(alpha: f32) -> Shadow {
    Shadow {
        offset: [0.0, 1.0],
        blur: 1.8,
        spread: 0.0,
        color: Color::BLACK.with_alpha(alpha),
        inset: false,
    }
}

fn top_crease(color: Color, blur: f32) -> Shadow {
    Shadow {
        offset: [0.0, 1.5],
        blur,
        spread: 0.0,
        color,
        inset: true,
    }
}

/// Assembles the six-stop cylindrical Aqua gel gradient shared by checkboxes,
/// radio orbs, scrollbar thumbs, progress fills, toggles, tabs, and select caps.
fn cylindrical_gel_stops(stops: [Color; 6]) -> Vec<(Color, f32)> {
    vec![
        (stops[0], 0.0),
        (stops[1], 0.14),
        (stops[2], 0.47),
        (stops[3], 0.51),
        (stops[4], 0.85),
        (stops[5], 1.0),
    ]
}

/// Glossy silver/clear Aqua gel for small resting controls (unchecked checkbox,
/// unchecked radio orb, slider thumb, toggle knob, inactive tab, select trigger).
/// Uses a smooth dome curve rather than a hard midline split so circular orbs
/// read as liquid glass.
fn silver_control_gloss(with_drop: bool) -> Gloss {
    let mut shadows = vec![
        inset_rim(Color::hex(0x7D7D85)),
        top_crease(Color::rgba(30, 30, 40, 28), 2.0),
    ];
    if with_drop {
        shadows.insert(0, soft_drop(0.18));
    }
    Gloss::new(vec![
        (Color::hex(0xE0E0E5), 0.0),
        (Color::WHITE, 0.16),
        (Color::hex(0xF6F6F8), 0.42),
        (Color::hex(0xE2E2E7), 0.58),
        (Color::hex(0xEFEFF3), 0.86),
        (Color::hex(0xFCFCFD), 1.0),
    ])
    .shadows(shadows)
}

/// Glossy silver/clear Aqua gel without an inset rim, for joined segments whose
/// outer and dividing rims are drawn as per-edge borders.
fn silver_rimless_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xE0E0E5), 0.0),
        (Color::WHITE, 0.16),
        (Color::hex(0xF6F6F8), 0.42),
        (Color::hex(0xE2E2E7), 0.58),
        (Color::hex(0xEFEFF3), 0.86),
        (Color::hex(0xFCFCFD), 1.0),
    ])
    .shadows(vec![top_crease(Color::rgba(30, 30, 40, 28), 2.0)])
}

/// Glossy accent Aqua gel (Blue or Graphite) for active/checked controls.
fn accent_control_gloss(p: &AquaAccentPalette, with_drop: bool) -> Gloss {
    let mut shadows = vec![inset_rim(p.rim), top_crease(p.crease, 2.5)];
    if with_drop {
        shadows.insert(0, soft_drop(0.20));
    }
    Gloss::new(cylindrical_gel_stops(p.gel_stops)).shadows(shadows)
}

/// Glossy accent Aqua gel without an inset rim, for controls that draw their
/// own open-bottom outline (`TabsTheme::active_border`) or sit in a thin groove.
fn accent_rimless_gloss(p: &AquaAccentPalette, rim_alpha: f32) -> Gloss {
    let mut shadows = vec![top_crease(p.crease, 2.2)];
    if rim_alpha > 0.0 {
        shadows.insert(0, inset_rim(p.rim.with_alpha(rim_alpha)));
    }
    Gloss::new(cylindrical_gel_stops(p.gel_stops)).shadows(shadows)
}

/// Glossy scrollbar thumb gel (rest or hover) — no outer drop shadow so it
/// glides cleanly inside the recessed scrollbar trough.
fn scrollbar_thumb_gloss(stops: [Color; 6], rim: Color, crease: Color) -> Gloss {
    Gloss::new(cylindrical_gel_stops(stops)).shadows(vec![inset_rim(rim), top_crease(crease, 2.0)])
}

/// Recessed silver-white trough for scrollbars, progress bars, slider grooves,
/// and off-state toggles.
fn sunken_trough_gloss(with_rim: bool) -> Gloss {
    let mut shadows = vec![top_crease(Color::BLACK.with_alpha(0.20), 2.5)];
    if with_rim {
        shadows.insert(0, inset_rim(Color::hex(0xA4A4AC)));
    }
    Gloss::new(vec![
        (Color::hex(0xC9C9CF), 0.0),
        (Color::hex(0xE8E8EC), 0.24),
        (Color::hex(0xF7F7F9), 0.58),
        (Color::hex(0xF0F0F3), 0.88),
        (Color::hex(0xDCDCE1), 1.0),
    ])
    .shadows(shadows)
}

/// Recessed accent-tinted trough for the on-state toggle track: dark inset
/// shadow along the top lip brightening smoothly into the lower basin, so the
/// convex silver orb reads as sliding inside a sunken well rather than stacked
/// on top of a second convex gel button.
fn sunken_accent_trough_gloss(p: &AquaAccentPalette) -> Gloss {
    Gloss::new(vec![
        (p.selection_stops[3], 0.0),
        (p.selection_stops[2], 0.28),
        (p.selection_stops[1], 0.68),
        (p.selection_stops[0], 1.0),
    ])
    .shadows(vec![
        inset_rim(p.selection_rim),
        top_crease(Color::BLACK.with_alpha(0.32), 3.0),
    ])
}

/// Crisp white recessed Aqua text field with inset top bevel and rim.
fn aqua_field_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xF4F4F6), 0.0),
        (Color::WHITE, 0.24),
        (Color::WHITE, 1.0),
    ])
    .shadows(vec![
        inset_rim(Color::hex(0x8A8A90)),
        top_crease(Color::BLACK.with_alpha(0.18), 2.5),
    ])
}

/// Subtle repeating horizontal water-wave shimmer layered over the progress
/// bar's cylindrical gel fill.
fn progress_wave_overlay(wave_trough: Color) -> lumina::GradientDefinition {
    lumina::Gradient::linear(0.0)
        .stop(Color::WHITE.with_alpha(0.0), 0.0)
        .stop(Color::WHITE.with_alpha(0.22), 0.25)
        .stop(Color::WHITE.with_alpha(0.0), 0.50)
        .stop(wave_trough, 0.75)
        .stop(Color::WHITE.with_alpha(0.0), 1.0)
        .repeating()
        .period_px(28.0)
        .build()
}

/// Glossy Aqua selection highlight bar for list rows.
fn aqua_selection_gloss(p: &AquaAccentPalette) -> Gloss {
    Gloss::new(vec![
        (p.selection_stops[0], 0.0),
        (p.selection_stops[1], 0.48),
        (p.selection_stops[2], 0.52),
        (p.selection_stops[3], 1.0),
    ])
    .shadows(vec![
        inset_rim(p.selection_rim),
        Shadow {
            offset: [0.0, 1.0],
            blur: 0.0,
            spread: 0.0,
            color: Color::WHITE.with_alpha(0.30),
            inset: true,
        },
    ])
}

/// Aqua theme — glossy gel light mode.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::{AquaTheme, ThemeContext};
///
/// // Blue with Graphite as the alternate appearance.
/// let ctx = ThemeContext::new(AquaTheme::new(), AquaTheme::graphite());
/// ThemeContext::set_current(ctx);
/// ```
#[derive(Debug, Clone)]
pub struct AquaTheme {
    fields: super::ThemeFields,
    segmented_control: SegmentedControlTheme,
}

impl Default for AquaTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl AquaTheme {
    /// Creates the **Blue** Aqua appearance (the default).
    pub fn new() -> Self {
        Self::with_palette(blue_accent())
    }

    /// Creates the **Graphite** appearance — Aqua with the blue desaturated
    /// to gray. Use as the alternate slot in a
    /// [`ThemeContext`](super::ThemeContext) pair.
    pub fn graphite() -> Self {
        Self::with_palette(graphite_accent())
    }

    /// Builds an Aqua theme around one accent family and its matching gel
    /// palette. Neutral surfaces, text, borders, and the silver gels are
    /// shared; accent-derived tokens and active gel faces vary between Blue
    /// and Graphite.
    fn with_palette(p: AquaAccentPalette) -> Self {
        let accent = p.accent;
        let primary_gel = p.primary_gel.clone();
        let silver_small = silver_control_gloss(true);
        let accent_small = accent_control_gloss(&p, true);
        let accent_flush = accent_control_gloss(&p, false);
        let silver_flush = silver_control_gloss(false);

        let segmented_control = SegmentedControlTheme {
            style: SegmentedControlStyle::Joined,
            padding_horizontal: Some(14.0),
            border_width: Some(1.0),
            track_background: Some(Color::TRANSPARENT),
            track_border: Some(Color::hex(0x7D7D85)),
            divider: Some((1.0, Color::hex(0x8C8C94))),
            active_border: Some(p.rim),
            active_text: Some(palette::TEXT_PRIMARY),
            inactive_text: Some(palette::TEXT_PRIMARY),
            active_gloss: Some(accent_rimless_gloss(&p, 0.0)),
            inactive_gloss: Some(silver_rimless_gloss()),
            track_shadows: vec![soft_drop(0.18)],
            ..Default::default()
        };

        Self {
            fields: super::ThemeFields {
                colors: ThemeColors {
                    primary: accent,
                    secondary: palette::TEXT_SECONDARY,
                    background: palette::BACKGROUND,
                    surface: palette::SURFACE,
                    surface_elevated: palette::SURFACE_ELEVATED,
                    text: palette::TEXT_PRIMARY,
                    text_secondary: palette::TEXT_SECONDARY,
                    text_tertiary: palette::TEXT_TERTIARY,
                    disabled: palette::DISABLED_BG,
                    error: palette::ERROR,
                    success: palette::SUCCESS,
                    warning: palette::WARNING,
                    border: palette::BORDER,
                    divider: palette::DIVIDER,
                    focus_ring: accent.with_alpha(0.5),
                    selection: accent.with_alpha(0.30),
                    hover_overlay: palette::HOVER_OVERLAY,
                    press_overlay: palette::PRESS_OVERLAY,
                    row_stripe: Color::srgba(0.0, 0.0, 0.0, 0.03),
                },
                // The Aqua HIG's layout chapter, regular control size. Each step
                // is a relationship that chapter names.
                spacing: SpacingScale::build(|s| {
                    s.xs = 4.0; // inside a control
                    s.sm = 8.0; // a section label and its first control
                    s.md = 12.0; // between buttons, between groups, around a separator
                    s.lg = 16.0; // a group box inset within a tab pane
                    s.xl = 20.0; // window side and bottom margin
                    s.xxl = 24.0; // an alert's side margin
                }),
                radii: RadiusScale::default(),
                timing: ThemeTiming::default(),
                // The wide translucent ring approximates the gel halo for widgets
                // without a surface (fields, checkboxes); gel buttons carry their
                // halo in the shadow stack instead.
                focus_ring: FocusRingTheme {
                    color: accent.with_alpha(0.5),
                    danger_color: palette::ERROR.with_alpha(0.4),
                    width: 3.0,
                    offset: 0.0,
                    ..Default::default()
                },
                button: ButtonTheme {
                    // Capsule push buttons; the gel geometry above is scaled to
                    // this height.
                    height: 32.0,
                    padding_horizontal: 26.0, // the reference's generous 2em
                    padding_vertical: 4.0,
                    border_width: 0.0, // the gel's rim shadow draws the edge
                    primary_text: Some(palette::TEXT_PRIMARY),
                    secondary_background: Some(palette::SILVER),
                    secondary_text: Some(palette::TEXT_PRIMARY),
                    ghost_hover_background: Some(palette::HOVER_OVERLAY),
                    disabled_background: Some(palette::DISABLED_BG),
                    disabled_text: Some(palette::DISABLED_TEXT),
                    primary_surface: Some(primary_gel),
                    secondary_surface: Some(silver_gel(accent.with_alpha(0.5))),
                    // Danger stays red in both appearances — it's semantic,
                    // not part of the blue/graphite accent family.
                    danger_surface: Some(danger_gel()),
                    ..Default::default()
                },
                text_input: TextInputTheme {
                    background: Some(Color::WHITE),
                    border_width: 0.0, // field_gloss draws the recessed bevel & rim
                    border_color: Some(Color::TRANSPARENT),
                    focus_border_color: Some(accent),
                    text_color: Some(palette::TEXT_PRIMARY),
                    placeholder_color: Some(palette::TEXT_TERTIARY),
                    selection_color: Some(accent.with_alpha(0.30)),
                    cursor_color: Some(palette::TEXT_PRIMARY),
                    corner_radius: 3.0,
                    stepper_width: 28.0,
                    field_gloss: Some(aqua_field_gloss()),
                    stepper_gloss: Some(silver_flush.clone()),
                    stepper_pressed_gloss: Some(accent_flush.clone()),
                    ..Default::default()
                },
                checkbox: CheckboxTheme {
                    size: 16.0,
                    corner_radius: 3.5,
                    border_width: 0.0, // the gel gloss's rim draws the edge
                    unchecked_background: Some(Color::WHITE),
                    unchecked_border: Some(Color::TRANSPARENT),
                    checked_background: Some(accent),
                    check_color: Some(palette::TEXT_PRIMARY),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    unchecked_gloss: Some(silver_small.clone()),
                    checked_gloss: Some(accent_small.clone()),
                    ..Default::default()
                },
                slider: SliderTheme {
                    track_height: 6.0,
                    track_radius: 3.0,
                    track_background: Some(Color::srgba(0.0, 0.0, 0.0, 0.14)),
                    track_fill: Some(accent),
                    thumb: InteractionStates {
                        idle: ThumbVisuals {
                            size: 16.0,
                            color: Color::WHITE,
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                            shadow_softness: 2.0,
                            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.22),
                            shadow_offset: [0.0, 1.0],
                            material: ThumbMaterial::Solid,
                        },
                        hover: None,
                        pressed: None,
                        disabled: None,
                        focused: None,
                    },
                    track_gloss: Some(sunken_trough_gloss(true)),
                    fill_gloss: Some(accent_rimless_gloss(&p, 0.65)),
                    thumb_gloss: Some(silver_small.clone()),
                    thumb_pressed_gloss: Some(accent_small.clone()),
                },
                label: LabelTheme {
                    color: Some(palette::TEXT_PRIMARY),
                    secondary_color: Some(palette::TEXT_SECONDARY),
                },
                panel: PanelTheme {
                    background: Some(Color::WHITE),
                    border_color: Some(palette::BORDER),
                    glass_blur: 0.0,
                    ..Default::default()
                },
                list: ListTheme {
                    hover_background: Some(palette::HOVER_OVERLAY),
                    selected_background: Some(accent),
                    selected_gloss: Some(aqua_selection_gloss(&p)),
                    selected_text: Some(Color::WHITE),
                    ..Default::default()
                },
                menu: MenuTheme {
                    background: Some(palette::SURFACE_ELEVATED),
                    background_gradient: Some(menu_pinstripe()),
                    border_color: Some(palette::BORDER),
                    hover_background: Some(accent),
                    selected_background: Some(accent),
                    selected_text: Some(Color::WHITE),
                    shortcut_color: Some(palette::TEXT_SECONDARY),
                    selected_shortcut_color: Some(Color::srgba(1.0, 1.0, 1.0, 0.7)),
                    chevron_color: Some(palette::TEXT_SECONDARY),
                    selected_chevron_color: Some(Color::WHITE),
                    separator_color: Some(palette::DIVIDER),
                    section_color: Some(palette::TEXT_SECONDARY),
                    ..Default::default()
                },
                menu_bar: MenuBarTheme {
                    background: Some(Color::srgba(0.93, 0.93, 0.95, 0.95)),
                    border_color: Some(palette::BORDER),
                    title_color: Some(palette::TEXT_PRIMARY),
                    active_background: Some(accent),
                    active_text: Some(Color::WHITE),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    ..Default::default()
                },
                select: SelectTheme {
                    trigger_gloss: Some(silver_small.clone()),
                    chevron_cap_gloss: Some(accent_flush.clone()),
                    chevron_cap_color: Some(palette::TEXT_PRIMARY),
                    ..Default::default()
                },
                // Classic Aqua scrollbars were always on screen: 15px recessed
                // troughs housing a glossy blue (or graphite) capsule thumb.
                scroll_view: ScrollViewTheme {
                    scrollbar_width: 15.0,
                    scrollbar_radius: 7.5,
                    min_thumb_height: 30.0,
                    track_color: Some(Color::hex(0xE8E8EC)),
                    thumb_color: Some(accent),
                    thumb_hover_color: Some(accent),
                    track_gloss: Some(sunken_trough_gloss(true)),
                    thumb_gloss: Some(scrollbar_thumb_gloss(p.gel_stops, p.rim, p.crease)),
                    thumb_hover_gloss: Some(scrollbar_thumb_gloss(
                        p.gel_hover_stops,
                        p.rim,
                        p.crease,
                    )),
                    auto_hide: false,
                    ..Default::default()
                },
                tabs: TabsTheme {
                    height: 28.0,
                    padding_horizontal: 14.0,
                    gap: 2.0,
                    indicator_height: 0.0,
                    indicator_color: Some(accent),
                    active_text: Some(palette::TEXT_PRIMARY),
                    inactive_text: Some(palette::TEXT_PRIMARY),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    border_bottom: Some((1.0, palette::BORDER)),
                    active_gloss: Some(accent_rimless_gloss(&p, 0.0)),
                    inactive_gloss: Some(silver_flush),
                    active_border: Some((1.0, p.rim)),
                    tab_corner_radii: [6.0, 6.0, 0.0, 0.0],
                    ..Default::default()
                },
                toast: ToastTheme {
                    background: Some(palette::SURFACE_ELEVATED),
                    text_color: Some(palette::TEXT_PRIMARY),
                    shadow_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.18)),
                    ..Default::default()
                },
                // Classic Aqua had checkboxes rather than sliding switches; dress
                // the switch track as a recessed trough so only the silver gel orb
                // reads as convex glass.
                toggle: ToggleTheme {
                    track_width: 36.0,
                    track_height: 18.0,
                    knob_width: 14.0,
                    knob_height: 14.0,
                    knob_inset: 2.0,
                    on_color: Some(accent),
                    off_color: Some(Color::hex(0xDCDCE1)),
                    knob_color: Some(Color::WHITE),
                    track_border_width: 0.0,
                    off_gloss: Some(sunken_trough_gloss(true)),
                    on_gloss: Some(sunken_accent_trough_gloss(&p)),
                    knob_gloss: Some(silver_small.clone()),
                    ..Default::default()
                },
                radio: RadioTheme {
                    circle_size: 16.0,
                    dot_size: 5.5,
                    border_width: 0.0, // the gel gloss's rim draws the edge
                    unchecked_border: Some(Color::TRANSPARENT),
                    checked_border: Some(Color::TRANSPARENT),
                    dot_color: Some(palette::TEXT_PRIMARY),
                    circle_gloss: Some(silver_small),
                    checked_gloss: Some(accent_small),
                    ..Default::default()
                },
                progress: ProgressTheme {
                    bar_height: 14.0,
                    bar_radius: 7.0,
                    track_color: Some(Color::hex(0xE8E8EC)),
                    fill_color: Some(accent),
                    track_gloss: Some(sunken_trough_gloss(false)),
                    fill_gloss: Some(accent_flush),
                    fill_overlay: Some(progress_wave_overlay(p.wave_trough)),
                    track_border: (1.0, Color::hex(0x9E9EA4)),
                    spinner_size: 20.0,
                    spinner_stroke_width: 2.5,
                    spinner_color: Some(palette::TEXT_SECONDARY),
                    spinner_style: SpinnerStyle::Dots { count: 12 },
                },
                split_view: SplitViewTheme {
                    divider_color: Some(palette::DIVIDER),
                    divider_hover_color: Some(accent.with_alpha(0.25)),
                    divider_drag_color: Some(accent),
                    handle_color: Some(palette::TEXT_TERTIARY),
                    ..Default::default()
                },
                table: TableTheme {
                    header_background: Some(palette::SURFACE),
                    header_text_color: Some(palette::TEXT_SECONDARY),
                    border_color: Some(palette::DIVIDER),
                    resize_handle_color: Some(accent.with_alpha(0.4)),
                    sort_indicator_color: Some(palette::TEXT_SECONDARY),
                    ..Default::default()
                },
                icon_button: IconButtonMetrics::default(),
                widget_icons: None,
            },
            segmented_control,
        }
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.fields.widget_icons = Some(icons);
        self
    }
}

impl Theme for AquaTheme {
    super::delegate_theme_fields!(self.fields);

    fn selection_handles(&self) -> super::HandleTheme {
        super::HandleTheme::lollipop()
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme::round()
    }

    fn segmented_control(&self) -> SegmentedControlTheme {
        self.segmented_control.clone()
    }

    /// Aqua push buttons are capsules — half-height corner radius.
    fn control_shape(&self) -> ControlShape {
        ControlShape::Pill
    }

    /// Lucida Grande at 13pt: the macOS ramp of the era, one step under
    /// neutral from body down and a shorter run at the top.
    fn type_scale(&self) -> TypeScale {
        TypeScale::build(|t| {
            t.ramp = TypeRamp::neutral()
                .with_size(TextTier::Display, 26.0)
                .with_size(TextTier::Subtitle, 17.0)
                .with_size(TextTier::Heading, 15.0)
                .with_size(TextTier::Subheading, 13.0)
                .with_size(TextTier::Body, 13.0)
                .with_size(TextTier::Control, 13.0)
                .with_size(TextTier::Callout, 12.0)
                .with_size(TextTier::Caption, 11.0)
                .with_size(TextTier::Footnote, 10.0);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aqua_theme_creates() {
        let theme = AquaTheme::new();
        assert_eq!(theme.colors().primary.linear_r(), palette::AQUA.linear_r());
    }

    #[test]
    fn graphite_desaturates_accent() {
        let blue = AquaTheme::new();
        let graphite = AquaTheme::graphite();
        // Graphite's accent is gray: its channels are near-equal, unlike blue.
        let g = graphite.colors().primary;
        assert!(
            (g.linear_r() - g.linear_b()).abs() < 0.05,
            "graphite accent should be near-neutral"
        );
        assert!(
            blue.colors().primary.linear_b() > blue.colors().primary.linear_r(),
            "blue accent is blue"
        );
    }

    #[test]
    fn both_button_variants_are_gel() {
        let theme = AquaTheme::new();
        let button = theme.button();
        let primary = button.primary_surface.as_ref().expect("blue gel");
        let secondary = button.secondary_surface.as_ref().expect("silver gel");
        // The gel anatomy: 3-stop body, 4-shadow stack, shine + glow, halo.
        for gel in [primary, secondary] {
            assert_eq!(gel.fill.len(), 3);
            assert_eq!(gel.shadows.len(), 4);
            assert_eq!(gel.highlights.len(), 2);
            assert!(gel.focus_shadow.is_some());
        }
        // The shine washes the label; the glow stays beneath it.
        assert!(primary.highlights[0].above_label);
        assert!(!primary.highlights[1].above_label);
    }

    #[test]
    fn graphite_gel_is_desaturated() {
        let gel = super::graphite_gel();
        let (top, _) = gel.fill[0];
        assert!(
            (top.linear_r() - top.linear_b()).abs() < 0.1,
            "graphite gel body should be near-neutral"
        );
    }

    #[test]
    fn push_buttons_are_capsules() {
        let theme = AquaTheme::new();
        assert!(matches!(theme.control_shape(), ControlShape::Pill));
    }

    #[test]
    fn aqua_theme_implements_trait() {
        let theme = AquaTheme::new();
        let _: &dyn Theme = &theme;
    }

    #[test]
    fn theme_validates_in_debug() {
        for theme in [AquaTheme::new(), AquaTheme::graphite()] {
            theme.button().debug_validate();
            theme.text_input().debug_validate();
            theme.checkbox().debug_validate();
            theme.radio().debug_validate();
            theme.slider().debug_validate();
            theme.toggle().debug_validate();
            theme.progress().debug_validate();
            theme.scroll_view().debug_validate();
            theme.tabs().debug_validate();
            theme.segmented_control().debug_validate();
            theme.list().debug_validate();
            #[cfg(feature = "overlays")]
            theme.select().debug_validate();
        }
    }

    #[test]
    fn aqua_controls_carry_gloss_and_classic_metrics() {
        for theme in [AquaTheme::new(), AquaTheme::graphite()] {
            assert!(theme.text_input().field_gloss.is_some());
            assert!(theme.text_input().stepper_gloss.is_some());
            assert!(theme.text_input().stepper_pressed_gloss.is_some());
            assert!(theme.checkbox().unchecked_gloss.is_some());
            assert!(theme.checkbox().checked_gloss.is_some());
            assert!(theme.checkbox().corner_radius < theme.checkbox().size / 2.0);
            assert!(theme.radio().circle_gloss.is_some());
            assert!(theme.radio().checked_gloss.is_some());
            assert!(theme.progress().track_gloss.is_some());
            assert!(theme.progress().fill_gloss.is_some());
            assert!(theme.progress().fill_overlay.is_some());
            assert!(matches!(
                theme.progress().spinner_style,
                SpinnerStyle::Dots { .. }
            ));
            assert!(!theme.scroll_view().auto_hide);
            assert!(theme.scroll_view().scrollbar_width >= 14.0);
            assert!(theme.scroll_view().track_gloss.is_some());
            assert!(theme.scroll_view().thumb_gloss.is_some());
            assert!(theme.scroll_view().thumb_hover_gloss.is_some());
            assert!(theme.slider().track_gloss.is_some());
            assert!(theme.slider().fill_gloss.is_some());
            assert!(theme.slider().thumb_gloss.is_some());
            assert!(theme.slider().thumb_pressed_gloss.is_some());
            assert!(theme.toggle().off_gloss.is_some());
            assert!(theme.toggle().on_gloss.is_some());
            assert!(theme.toggle().knob_gloss.is_some());
            assert!(theme.tabs().active_gloss.is_some());
            assert!(theme.tabs().inactive_gloss.is_some());
            let seg = theme.segmented_control();
            assert_eq!(seg.style, SegmentedControlStyle::Joined);
            assert!(seg.active_gloss.is_some());
            assert!(seg.inactive_gloss.is_some());
            assert!(seg.divider.is_some());
            assert_eq!(seg.border_width, Some(1.0));
            assert!(!seg.track_shadows.is_empty());
            assert!(theme.select().trigger_gloss.is_some());
            assert!(theme.select().chevron_cap_gloss.is_some());
            assert!(theme.list().selected_gloss.is_some());
        }
    }
}
