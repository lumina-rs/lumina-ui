//! Vista Theme — Windows Aero: glass chrome over two-tone glossy controls.
//!
//! Aero's control language is one shape repeated everywhere: a face split
//! hard across its middle into a lighter upper half and a darker lower half, a
//! one-pixel white hairline just inside the top edge, and a one-pixel dark rim
//! around everything. Pointer states do not merely lighten that face — they
//! *recolor* it, flooding the neutral gray with blue. That hue change is the
//! signature, and it is why the surfaces here carry
//! [`hover_fill`](super::ButtonSurface::hover_fill) and
//! [`pressed_fill`](super::ButtonSurface::pressed_fill) rather than a
//! brightness delta.
//!
//! Window chrome is the other half: a heavily blurred, tinted, faintly noisy
//! pane with a bright inner edge. That lives on [`PanelTheme::material`] and
//! needs something behind it worth blurring — the demo paints a wallpaper.
//!
//! Two appearances are provided, following the same reasoning as
//! [`AquaTheme`](super::AquaTheme): Vista predates dark modes, and its
//! alternate color schemes retinted the *glass*, not the window body. Neither
//! is a dark theme.
//!
//! - [`VistaTheme::new`] — **Aero Blue**, the default appearance.
//! - [`VistaTheme::graphite`] — **Graphite**, the slate color scheme.
//!
//! # Color Palette (Aero Blue)
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #3C7FB1 | Hot borders, focus glow, selection |
//! | Background | #F0F0F0 | Window body |
//! | Surface | #FFFFFF | Fields, content areas |
//! | Button face | #F2F2F2 → #CFCFCF | Two-tone command button |
//! | Hot face | #EAF6FD → #A7D9F5 | The blue hover wash |
//! | Progress | #CFF0C0 → #7ACB5C | The glossy green bar |
//! | Text | #1B1B1B | Near-black body text |
//!
//! Aero shipped on Segoe UI at 9pt. The theme keeps the toolkit's bundled
//! font — Segoe UI is absent on most machines this renders on, and a silent
//! fallback would misreport the metrics the rest of these values are tuned to
//! — but holds Vista's compact control heights.

use lumina::{BackdropConfig, Color, Material, Shadow};

use super::{
    ButtonSurface, ButtonTheme, CheckboxTheme, ControlShape, FocusRingTheme, Gloss,
    IconButtonMetrics, InteractionStates, LabelTheme, ListTheme, MenuBarTheme, MenuTheme,
    PanelTheme, ProgressTheme, RadioTheme, RadiusScale, ScrollViewTheme, SelectTheme, SliderTheme,
    SpacingScale, SplitViewTheme, TableTheme, TabsTheme, TextInputTheme, TextTier, Theme,
    ThemeColors, ThemeTiming, ThumbMaterial, ThumbVisuals, ToastTheme, ToggleTheme, TypeRamp,
    TypeScale,
};

/// Vista theme color palette.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    /// Aero's "hot" blue — the border a control takes under the pointer, and
    /// the color of the default button's glow.
    pub const AERO: Color = Color::hex(0x3C7FB1);
    /// The pressed rim, one shade deeper than [`AERO`].
    pub const AERO_DEEP: Color = Color::hex(0x2C628B);
    /// Graphite's alternate accent — the same role, desaturated to slate.
    pub const GRAPHITE: Color = Color::hex(0x6E7A85);
    pub const GRAPHITE_DEEP: Color = Color::hex(0x4E5A65);

    // Window body and content. Vista dialogs sat on #F0F0F0; content was white.
    pub const BACKGROUND: Color = Color::hex(0xF0F0F0);
    pub const SURFACE: Color = Color::hex(0xF7F7F7);
    pub const SURFACE_ELEVATED: Color = Color::WHITE;

    // Text.
    pub const TEXT_PRIMARY: Color = Color::hex(0x1B1B1B);
    pub const TEXT_SECONDARY: Color = Color::hex(0x5A5A5A);
    pub const TEXT_TERTIARY: Color = Color::hex(0x8A8A8A);

    /// The rim around every resting control.
    pub const RIM: Color = Color::hex(0x707070);
    /// The rim around fields, a shade lighter than a button's.
    pub const FIELD_RIM: Color = Color::hex(0xABADB3);
    pub const DIVIDER: Color = Color::hex(0xD8D8D8);

    // Semantic. Vista's success green is the progress bar's; the warning
    // amber and error red come from its notification icons.
    pub const SUCCESS: Color = Color::hex(0x3E9E28);
    pub const WARNING: Color = Color::hex(0xE8A317);
    pub const ERROR: Color = Color::hex(0xC33A3A);

    // Explorer's list selection: a pale blue gradient inside a #7DA2CE rim.
    pub const SELECT_RIM: Color = Color::hex(0x7DA2CE);

    pub const HOVER_OVERLAY: Color = Color::hex(0x3C7FB1).with_alpha(0.10);
    pub const PRESS_OVERLAY: Color = Color::hex(0x3C7FB1).with_alpha(0.20);

    pub const DISABLED_BG: Color = Color::hex(0xEFEFEF);
    pub const DISABLED_TEXT: Color = Color::hex(0xA0A0A0);
}

// =============================================================================
// The Aero face
// =============================================================================
//
// Every glossy control here is the same four-stop gradient: two stops for the
// upper half, two more starting at the same 0.5 position for the lower. The
// duplicated position is what produces Aero's hard midline — a three-stop
// gradient would blur it into a ramp.
//
// All three faces of a button (rest, hot, pressed) share that stop count and
// geometry, which is what lets `StyleOverride` blend them stop-wise instead of
// cutting between them.

/// Accent-varying colors for Aero Blue and Graphite so every hot, pressed,
/// selected, and tinted face stays cohesive across both appearances.
struct VistaAccentPalette {
    accent: Color,
    deep: Color,
    mark_ink: Color,
    glass_fill: Color,
    hot_face: [Color; 4],
    pressed_face: [Color; 4],
    selection_face: [Color; 4],
    selection_rim: Color,
    tab_border: Color,
    hover_bg: Color,
    selection_bg: Color,
    slider_fill: [Color; 4],
    toggle_on_sunken: [Color; 4],
}

fn aero_blue_palette() -> VistaAccentPalette {
    VistaAccentPalette {
        accent: palette::AERO,
        deep: palette::AERO_DEEP,
        mark_ink: Color::hex(0x1E5B8C),
        glass_fill: Color::linear(0.86, 0.91, 0.97, 0.56),
        hot_face: [
            Color::hex(0xEAF6FD),
            Color::hex(0xD9F0FC),
            Color::hex(0xBEE6FD),
            Color::hex(0xA7D9F5),
        ],
        pressed_face: [
            Color::hex(0xE5F4FC),
            Color::hex(0xC4E5F6),
            Color::hex(0x98D1EF),
            Color::hex(0x68B3DB),
        ],
        selection_face: [
            Color::hex(0xE7F3FD),
            Color::hex(0xD4EAFB),
            Color::hex(0xCBE4F9),
            Color::hex(0xBDDCF6),
        ],
        selection_rim: palette::SELECT_RIM,
        tab_border: Color::hex(0x9EB6CE),
        hover_bg: Color::hex(0xEAF6FD),
        selection_bg: Color::hex(0xCBE4F9),
        slider_fill: [
            Color::hex(0x6AB4E8),
            Color::hex(0x4592CD),
            Color::hex(0x327CB5),
            Color::hex(0x529FD6),
        ],
        toggle_on_sunken: [
            Color::hex(0x2B638F),
            Color::hex(0x3574A6),
            Color::hex(0x4689BD),
            Color::hex(0x5EA1D4),
        ],
    }
}

fn graphite_palette() -> VistaAccentPalette {
    VistaAccentPalette {
        accent: palette::GRAPHITE,
        deep: palette::GRAPHITE_DEEP,
        mark_ink: Color::hex(0x3E4954),
        glass_fill: Color::linear(0.88, 0.89, 0.91, 0.58),
        hot_face: [
            Color::hex(0xF1F4F7),
            Color::hex(0xE3E8EE),
            Color::hex(0xCED6DF),
            Color::hex(0xBCC6D1),
        ],
        pressed_face: [
            Color::hex(0xEAEFF4),
            Color::hex(0xD1DAE3),
            Color::hex(0xB3C0CD),
            Color::hex(0x93A3B3),
        ],
        selection_face: [
            Color::hex(0xEEF1F5),
            Color::hex(0xDFE5EC),
            Color::hex(0xD6DEE7),
            Color::hex(0xC8D2DE),
        ],
        selection_rim: Color::hex(0x8E9BA8),
        tab_border: Color::hex(0x9BA4AE),
        hover_bg: Color::hex(0xEEF1F5),
        selection_bg: Color::hex(0xD6DEE7),
        slider_fill: [
            Color::hex(0x9AA5B0),
            Color::hex(0x7A8692),
            Color::hex(0x636F7B),
            Color::hex(0x828E9A),
        ],
        toggle_on_sunken: [
            Color::hex(0x505B66),
            Color::hex(0x616D78),
            Color::hex(0x74818D),
            Color::hex(0x8996A2),
        ],
    }
}

/// A four-stop Aero face from its two upper and two lower colors.
fn face(top: Color, upper: Color, lower: Color, bottom: Color) -> Vec<(Color, f32)> {
    vec![(top, 0.0), (upper, 0.5), (lower, 0.5), (bottom, 1.0)]
}

fn face_from(stops: [Color; 4]) -> Vec<(Color, f32)> {
    face(stops[0], stops[1], stops[2], stops[3])
}

/// The resting neutral command button.
fn face_rest() -> Vec<(Color, f32)> {
    face(
        Color::hex(0xF2F2F2),
        Color::hex(0xEBEBEB),
        Color::hex(0xDDDDDD),
        Color::hex(0xCFCFCF),
    )
}

/// A one-pixel ring painted just inside the control's edge. Aero draws its
/// outline this way rather than with a border so the surface owns its whole
/// appearance — a border would sit outside the shadow stack the states swap.
fn rim(color: Color) -> Shadow {
    Shadow {
        offset: [0.0, 0.0],
        blur: 0.0,
        spread: 1.0,
        color,
        inset: true,
    }
}

/// The bright hairline along the inside of the top edge — the highlight that
/// makes an Aero control read as lit from above.
fn hairline(alpha: f32) -> Shadow {
    Shadow {
        offset: [0.0, 1.0],
        blur: 0.0,
        spread: 0.0,
        color: Color::WHITE.with_alpha(alpha),
        inset: true,
    }
}

/// The soft contact shadow a raised control casts.
fn lift(alpha: f32) -> Shadow {
    Shadow {
        offset: [0.0, 1.0],
        blur: 2.0,
        spread: 0.0,
        color: Color::BLACK.with_alpha(alpha),
        inset: false,
    }
}

/// The dark crease a pressed control sinks into, replacing the hairline.
fn crease() -> Shadow {
    Shadow {
        offset: [0.0, 1.0],
        blur: 3.0,
        spread: 0.0,
        color: Color::BLACK.with_alpha(0.22),
        inset: true,
    }
}

/// The permanent halo around the default button. Wide and faint: at a tighter
/// blur the same color reads as a second, darker border rather than light
/// coming off the control.
fn glow(color: Color, alpha: f32) -> Shadow {
    Shadow {
        offset: [0.0, 0.0],
        blur: 9.0,
        spread: 0.0,
        color: color.with_alpha(alpha),
        inset: false,
    }
}

/// The halo keyboard focus raises — the default button's glow, pushed out far
/// enough to be unmistakable next to an unfocused sibling that already glows.
fn focus_halo(color: Color) -> Shadow {
    Shadow {
        offset: [0.0, 0.0],
        blur: 11.0,
        spread: 1.5,
        color: color.with_alpha(0.75),
        inset: false,
    }
}

/// The neutral command button: Aero's workhorse.
///
/// `resting_glow` carries the default button's permanent halo. Vista marked
/// the default action with a pulsing blue glow rather than a filled accent
/// color, so the primary and secondary variants differ only by this — their
/// faces are identical. The stacks are kept the same length across states so
/// every shadow animates element-wise instead of swapping at the midpoint.
fn aero_button(p: &VistaAccentPalette, resting_glow: Option<Color>) -> ButtonSurface {
    let mut rest = vec![lift(0.10), rim(palette::RIM), hairline(0.85)];
    let mut hot = vec![lift(0.12), rim(p.accent), hairline(0.80)];
    let mut pressed = vec![lift(0.04), rim(p.deep), crease()];

    if let Some(color) = resting_glow {
        rest.insert(0, glow(color, 0.45));
        hot.insert(0, glow(color, 0.60));
        pressed.insert(0, glow(color, 0.28));
    }

    ButtonSurface {
        fill: face_rest(),
        shadows: rest,
        highlights: Vec::new(),
        // Focus has to be a halo on both variants: with no `focus_shadow` the
        // button falls back to the theme's focus *ring*, and a hard rectangle
        // beside a glowing sibling reads as two design languages at once.
        focus_shadow: Some(focus_halo(p.accent)),
        hover_fill: Some(face_from(p.hot_face)),
        pressed_fill: Some(face_from(p.pressed_face)),
        hover_brightness: 0.0,
        pressed_brightness: 0.0,
        hover_shadows: Some(hot),
        pressed_shadows: Some(pressed),
        label: None,
    }
}

/// The destructive variant. Vista had no red command button; this reuses the
/// window close button's red family in the command button's anatomy, so it
/// reads as part of the same design language rather than an import.
fn danger_button() -> ButtonSurface {
    ButtonSurface {
        fill: face(
            Color::hex(0xE99A9A),
            Color::hex(0xDC7676),
            Color::hex(0xC94F4F),
            Color::hex(0xBC3E3E),
        ),
        shadows: vec![lift(0.10), rim(Color::hex(0x8F2A2A)), hairline(0.55)],
        highlights: Vec::new(),
        focus_shadow: Some(focus_halo(palette::ERROR)),
        hover_fill: Some(face(
            Color::hex(0xF3B4B4),
            Color::hex(0xE98D8D),
            Color::hex(0xDA6060),
            Color::hex(0xCC4A4A),
        )),
        pressed_fill: Some(face(
            Color::hex(0xCF6C6C),
            Color::hex(0xBE5555),
            Color::hex(0xA83E3E),
            Color::hex(0x983333),
        )),
        hover_brightness: 0.0,
        pressed_brightness: 0.0,
        hover_shadows: Some(vec![lift(0.12), rim(Color::hex(0x7E2222)), hairline(0.60)]),
        pressed_shadows: Some(vec![lift(0.04), rim(Color::hex(0x6E1B1B)), crease()]),
        label: None,
    }
}

// =============================================================================
// Glossy faces for the flat widgets
// =============================================================================

/// A field, checkbox, or radio face: near-white, very slightly dished.
fn field_gloss(rim_color: Color) -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xFBFBFB), 0.0),
        (Color::WHITE, 0.35),
        (Color::WHITE, 1.0),
    ])
    .shadows(vec![
        rim(rim_color),
        Shadow {
            offset: [0.0, 1.0],
            blur: 2.0,
            spread: 0.0,
            color: Color::BLACK.with_alpha(0.14),
            inset: true,
        },
    ])
}

/// Vista Aero's checkbox and radio interior: a crisp white-to-pale-gray dished
/// well inside a `#8E8F8F` rim with a soft top-left bevel shadow. In
/// `aero.msstyles`, checked checkboxes and selected radios keep this dished
/// white well at rest and carry the state in their dark navy-teal mark.
fn checkbox_dished_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xE8E8E8), 0.0),
        (Color::hex(0xFBFBFB), 0.28),
        (Color::WHITE, 0.65),
        (Color::hex(0xF2F2F2), 1.0),
    ])
    .shadows(vec![
        rim(Color::hex(0x8E8F8F)),
        Shadow {
            offset: [0.0, 1.0],
            blur: 2.0,
            spread: 0.0,
            color: Color::BLACK.with_alpha(0.16),
            inset: true,
        },
    ])
}

/// Resting two-tone Aero control face used by combo-box triggers (`Select`),
/// spin buttons (`NumberInput`), and raised knobs.
fn aero_control_gloss(with_lift: bool) -> Gloss {
    let mut shadows = vec![rim(palette::RIM), hairline(0.85)];
    if with_lift {
        shadows.insert(0, lift(0.14));
    }
    Gloss::new(face_rest()).shadows(shadows)
}

/// Pressed two-tone Aero control face for spin buttons and slider thumbs.
fn aero_control_pressed_gloss(p: &VistaAccentPalette) -> Gloss {
    Gloss::new(face_from(p.pressed_face)).shadows(vec![rim(p.deep), crease()])
}

/// The progress trough: sunken, pale, creased along its top edge.
fn progress_track_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xD6D6D6), 0.0),
        (Color::hex(0xE9E9E9), 0.45),
        (Color::hex(0xF3F3F3), 1.0),
    ])
    .shadows(vec![Shadow {
        offset: [0.0, 1.0],
        blur: 2.0,
        spread: 0.0,
        color: Color::BLACK.with_alpha(0.20),
        inset: true,
    }])
}

/// Recessed trackbar groove for sliders and off-state toggles.
fn sunken_groove_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xD2D2D2), 0.0),
        (Color::hex(0xE7E7E7), 0.45),
        (Color::hex(0xF2F2F2), 1.0),
    ])
    .shadows(vec![
        rim(Color::hex(0xA6A6A6)),
        Shadow {
            offset: [0.0, 1.0],
            blur: 2.0,
            spread: 0.0,
            color: Color::BLACK.with_alpha(0.20),
            inset: true,
        },
    ])
}

/// Glossy Aero fill inside the slider's sunken groove.
fn slider_fill_gloss(p: &VistaAccentPalette) -> Gloss {
    Gloss::new(face_from(p.slider_fill)).shadows(vec![rim(p.deep.with_alpha(0.7)), hairline(0.45)])
}

/// Sunken accent-tinted well for the on-state toggle track.
fn toggle_on_sunken_gloss(p: &VistaAccentPalette) -> Gloss {
    Gloss::new(vec![
        (p.toggle_on_sunken[0], 0.0),
        (p.toggle_on_sunken[1], 0.30),
        (p.toggle_on_sunken[2], 0.68),
        (p.toggle_on_sunken[3], 1.0),
    ])
    .shadows(vec![
        rim(p.deep),
        Shadow {
            offset: [0.0, 1.0],
            blur: 2.5,
            spread: 0.0,
            color: Color::BLACK.with_alpha(0.28),
            inset: true,
        },
    ])
}

/// The green bar: a bright rim of light along the top, a saturated body, and a
/// lighter sheen returning at the bottom.
fn progress_fill_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xCFF0C0), 0.0),
        (Color::hex(0x78CC55), 0.18),
        (Color::hex(0x3E9E28), 0.5),
        (Color::hex(0x2E8A1C), 0.72),
        (Color::hex(0x7ACB5C), 1.0),
    ])
    .shadows(vec![hairline(0.55)])
}

/// The scrollbar track: subtle pale gradient inside a quiet gray rail edge so
/// the track separates cleanly from white document views.
fn scrollbar_track_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xE8E8E8), 0.0),
        (Color::hex(0xF4F4F4), 0.5),
        (Color::hex(0xEFEFEF), 1.0),
    ])
    .shadows(vec![rim(Color::hex(0xD4D4D4))])
}

/// The scrollbar thumb — the command button's face on a narrow box.
fn scrollbar_thumb_gloss() -> Gloss {
    Gloss::new(face_rest()).shadows(vec![rim(Color::hex(0xA0A0A0)), hairline(0.8)])
}

/// The scrollbar thumb under the pointer.
fn scrollbar_thumb_hot_gloss(p: &VistaAccentPalette) -> Gloss {
    Gloss::new(face_from(p.hot_face)).shadows(vec![rim(p.accent), hairline(0.8)])
}

/// Explorer's row selection: pale accent gloss inside a tinted rim.
fn selection_gloss(p: &VistaAccentPalette) -> Gloss {
    Gloss::new(face_from(p.selection_face)).shadows(vec![rim(p.selection_rim), hairline(0.85)])
}

/// The active tab's raised body — white at the top, settling into the window
/// body color so the tab and the pane below it read as one surface.
///
/// The open-bottom outline comes from `TabsTheme::active_border` (top, left
/// and right per-edge borders following `tab_corner_radii`), leaving the
/// bottom open to merge into the pane.
fn tab_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::WHITE, 0.0),
        (Color::hex(0xF6F6F6), 0.5),
        (Color::hex(0xEFEFEF), 0.5),
        (Color::hex(0xF0F0F0), 1.0),
    ])
    .shadows(vec![hairline(0.9)])
}

/// An inactive property-sheet tab: Vista's recessed two-tone gray folder tab
/// sitting behind the active white tab.
fn inactive_tab_gloss() -> Gloss {
    Gloss::new(vec![
        (Color::hex(0xF4F4F4), 0.0),
        (Color::hex(0xEAEAEA), 0.5),
        (Color::hex(0xDDDDDD), 0.5),
        (Color::hex(0xD5D5D5), 1.0),
    ])
    .shadows(vec![rim(Color::hex(0x8C8C8C)), hairline(0.8)])
}

/// The Aero glass pane.
///
/// `glass_fill_color` is the pane's own milky body, and the vibrancy and
/// brightness under it run at 85% so the scene behind reads a little more
/// like itself than the processed blur would. Vista's glass refracted
/// nothing, so no displacement shape is
/// set: it was a straight blur. The grain is Aero's own, and it doubles as
/// dithering that keeps a 26px blur from banding across a gradient desktop.
fn aero_glass_material(fill: Color) -> Material {
    Material::new()
        .backdrop_blur(BackdropConfig {
            blur_radius: 26.0,
            vibrancy: 1.20,
            brightness: 0.04,
            glass_fill_color: fill,
            effect_strength: 0.85,
            noise_intensity: 0.035,
            blue_noise: true,
            ..Default::default()
        })
        // The bright edge that made an Aero frame read as a sheet of glass
        // rather than a hole in the window.
        .fresnel(0.35)
        .specular(0.18, 24.0)
        .light_position(0.5, -0.4)
        .border(1.0, Color::WHITE.with_alpha(0.55))
        .shadow(10.0, Color::BLACK.with_alpha(0.30), [0.0, 2.0])
}

// =============================================================================
// Theme
// =============================================================================

/// Windows Vista Aero theme.
///
/// See the [module documentation](self) for the palette and the anatomy of an
/// Aero control.
#[derive(Debug, Clone)]
pub struct VistaTheme {
    colors: ThemeColors,
    spacing: SpacingScale,
    radii: RadiusScale,
    timing: ThemeTiming,
    focus_ring: FocusRingTheme,
    button: ButtonTheme,
    text_input: TextInputTheme,
    checkbox: CheckboxTheme,
    slider: SliderTheme,
    label: LabelTheme,
    panel: PanelTheme,
    list: ListTheme,
    menu: MenuTheme,
    menu_bar: MenuBarTheme,
    select: SelectTheme,
    scroll_view: ScrollViewTheme,
    tabs: TabsTheme,
    toast: ToastTheme,
    toggle: ToggleTheme,
    radio: RadioTheme,
    progress: ProgressTheme,
    split_view: SplitViewTheme,
    table: TableTheme,
    icon_button: IconButtonMetrics,
    glass_fill: Color,
    widget_icons: Option<crate::icons::WidgetIcons>,
}

impl Default for VistaTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl VistaTheme {
    /// Creates the **Aero Blue** appearance (the default).
    pub fn new() -> Self {
        Self::with_palette(aero_blue_palette())
    }

    /// Creates the **Graphite** appearance — Vista's slate color scheme. Like
    /// Vista's own alternates it retints the glass and the hot accents; the
    /// window body stays light. Use as the alternate slot in a
    /// [`ThemeContext`](super::ThemeContext) pair.
    pub fn graphite() -> Self {
        Self::with_palette(graphite_palette())
    }

    /// Builds a Vista theme around one accent palette and glass tint. The
    /// neutral control faces are shared; hot/pressed/selected washes, rims,
    /// and window glass follow the active palette.
    fn with_palette(p: VistaAccentPalette) -> Self {
        let accent = p.accent;
        let deep = p.deep;
        let glass_fill = p.glass_fill;
        let dished = checkbox_dished_gloss();
        let aero_flush = aero_control_gloss(false);
        let aero_raised = aero_control_gloss(true);
        let aero_pressed = aero_control_pressed_gloss(&p);

        Self {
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
                border: palette::FIELD_RIM,
                divider: palette::DIVIDER,
                focus_ring: accent,
                selection: p.selection_bg,
                hover_overlay: accent.with_alpha(0.10),
                press_overlay: accent.with_alpha(0.20),
                row_stripe: Color::hex(0xFAFAFA),
            },
            // Aero's layout spec, in the "relative pixels" column of the
            // Windows UX Guide's spacing table. Every step is a relationship
            // that table names, which is why the odd numbers: they are dialog
            // units resolved for 9pt Segoe UI at 96 dpi.
            spacing: SpacingScale {
                xs: 3.0,   // smallest space beside a non-interactive control
                sm: 5.0,   // a label and the control it labels
                md: 7.0,   // between related controls, and between buttons
                lg: 11.0,  // dialog margins, and between unrelated controls
                xl: 16.0,  // the first control down from a group box's top
                xxl: 22.0, // twice the dialog margin
            },
            // Aero rounded by three pixels and no more — enough to soften a
            // corner, never enough to read as a pill.
            radii: RadiusScale {
                none: 0.0,
                sm: 2.0,
                md: 3.0,
                lg: 4.0,
                xl: 6.0,
                full: 9999.0,
            },
            timing: ThemeTiming::default(),
            // Widgets without a surface fall back to a ring in the hot blue —
            // the same color their rim would take under the pointer.
            focus_ring: FocusRingTheme {
                color: accent,
                danger_color: palette::ERROR,
                width: 1.0,
                offset: 1.0,
                ..Default::default()
            },
            button: ButtonTheme {
                height: 26.0,
                padding_horizontal: 16.0,
                padding_vertical: 3.0,
                corner_radius: 3.0,
                border_width: 0.0, // the surface's rim shadow draws the edge
                primary_text: Some(palette::TEXT_PRIMARY),
                secondary_text: Some(palette::TEXT_PRIMARY),
                ghost_text_color: Some(palette::TEXT_PRIMARY),
                ghost_hover_background: Some(accent.with_alpha(0.10)),
                disabled_background: Some(palette::DISABLED_BG),
                disabled_text: Some(palette::DISABLED_TEXT),
                primary_surface: Some(aero_button(&p, Some(accent))),
                secondary_surface: Some(aero_button(&p, None)),
                danger_surface: Some(danger_button()),
                ..Default::default()
            },
            text_input: TextInputTheme {
                height: 24.0,
                padding_horizontal: 6.0,
                padding_vertical: 3.0,
                corner_radius: 3.0,
                border_width: 0.0, // the field gloss's rim draws the edge
                background: Some(Color::WHITE),
                border_color: Some(Color::TRANSPARENT),
                focus_border_color: Some(Color::TRANSPARENT),
                text_color: Some(palette::TEXT_PRIMARY),
                placeholder_color: Some(palette::TEXT_TERTIARY),
                selection_color: Some(p.selection_bg),
                cursor_color: Some(palette::TEXT_PRIMARY),
                cursor_width: 1.0,
                stepper_width: 24.0,
                field_gloss: Some(field_gloss(palette::FIELD_RIM)),
                stepper_gloss: Some(aero_flush.clone()),
                stepper_pressed_gloss: Some(aero_pressed.clone()),
                // The Windows edit control's and PasswordBox's mask.
                password_mask: '\u{25CF}',
                ..Default::default()
            },
            checkbox: CheckboxTheme {
                size: 14.0,
                corner_radius: 2.0,
                border_width: 0.0, // the gloss's rim draws the edge
                unchecked_background: Some(Color::WHITE),
                unchecked_border: Some(Color::TRANSPARENT),
                checked_background: Some(Color::WHITE),
                check_color: Some(p.mark_ink),
                unchecked_gloss: Some(dished.clone()),
                checked_gloss: Some(dished.clone()),
                ..Default::default()
            },
            slider: SliderTheme {
                track_height: 4.0,
                track_radius: 2.0,
                track_background: Some(Color::hex(0xD6D6D6)),
                track_fill: Some(accent),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 14.0,
                        color: Color::hex(0xE4E4E4),
                        border_width: 0.0,
                        border_color: Color::TRANSPARENT,
                        shadow_softness: 2.0,
                        shadow_color: Color::BLACK.with_alpha(0.18),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: None,
                    pressed: None,
                    disabled: None,
                    focused: None,
                },
                track_gloss: Some(sunken_groove_gloss()),
                fill_gloss: Some(slider_fill_gloss(&p)),
                thumb_gloss: Some(aero_raised.clone()),
                thumb_pressed_gloss: Some(aero_pressed),
            },
            label: LabelTheme {
                color: Some(palette::TEXT_PRIMARY),
                secondary_color: Some(palette::TEXT_SECONDARY),
            },
            // Opaque, per [`VistaTheme::glass_material`]: Aero's group boxes
            // and cards were plain, and only the frame around them was glass.
            panel: PanelTheme {
                corner_radius: 4.0,
                background: Some(Color::WHITE),
                border_width: 1.0,
                border_color: Some(palette::DIVIDER),
                shadow: 0.0,
                ..Default::default()
            },
            list: ListTheme {
                item_radius: 3.0,
                highlight_inset: 2.0,
                hover_background: Some(p.hover_bg),
                selected_background: Some(p.selection_bg),
                selected_gloss: Some(selection_gloss(&p)),
                selected_text: Some(palette::TEXT_PRIMARY),
                ..Default::default()
            },
            menu: MenuTheme {
                background: Some(Color::hex(0xF7F7F7)),
                border_color: Some(Color::hex(0xB4B4B4)),
                hover_background: Some(p.selection_bg),
                selected_background: Some(p.selection_bg),
                selected_text: Some(palette::TEXT_PRIMARY),
                shortcut_color: Some(palette::TEXT_SECONDARY),
                chevron_color: Some(palette::TEXT_SECONDARY),
                separator_color: Some(palette::DIVIDER),
                section_color: Some(palette::TEXT_SECONDARY),
                ..Default::default()
            },
            menu_bar: MenuBarTheme {
                background: Some(Color::hex(0xF0F0F0)),
                border_color: Some(palette::DIVIDER),
                title_color: Some(palette::TEXT_PRIMARY),
                active_background: Some(p.selection_bg),
                active_text: Some(palette::TEXT_PRIMARY),
                hover_background: Some(p.hover_bg),
                ..Default::default()
            },
            select: SelectTheme {
                trigger_gloss: Some(aero_flush),
                ..Default::default()
            },
            // Aero's scrollbars were always on the screen, never fading in on
            // scroll — auto-hide would read as a different decade.
            scroll_view: ScrollViewTheme {
                scrollbar_width: 15.0,
                scrollbar_radius: 2.0,
                min_thumb_height: 24.0,
                track_color: Some(Color::hex(0xF1F1F1)),
                thumb_color: Some(Color::hex(0xDDDDDD)),
                thumb_hover_color: Some(p.hot_face[2]),
                track_gloss: Some(scrollbar_track_gloss()),
                thumb_gloss: Some(scrollbar_thumb_gloss()),
                thumb_hover_gloss: Some(scrollbar_thumb_hot_gloss(&p)),
                auto_hide: false,
                ..Default::default()
            },
            tabs: TabsTheme {
                height: 28.0,
                padding_horizontal: 14.0,
                gap: 2.0,
                // The raised body carries the active state, so the strip that
                // would otherwise mark it is switched off.
                indicator_height: 0.0,
                active_text: Some(palette::TEXT_PRIMARY),
                inactive_text: Some(palette::TEXT_PRIMARY),
                hover_background: Some(p.hover_bg),
                border_bottom: Some((1.0, p.tab_border)),
                active_gloss: Some(tab_gloss()),
                inactive_gloss: Some(inactive_tab_gloss()),
                active_border: Some((1.0, p.tab_border)),
                tab_corner_radii: [4.0, 4.0, 0.0, 0.0],
                ..Default::default()
            },
            toast: ToastTheme {
                corner_radius: 4.0,
                background: Some(Color::hex(0xF7F7F7)),
                text_color: Some(palette::TEXT_PRIMARY),
                shadow_color: Some(Color::BLACK.with_alpha(0.28)),
                ..Default::default()
            },
            // Vista had no switch; dress the track as a recessed trough under
            // a raised two-tone Aero thumb so it reads as part of the same
            // control language.
            toggle: ToggleTheme {
                track_width: 36.0,
                track_height: 18.0,
                knob_width: 14.0,
                knob_height: 14.0,
                knob_inset: 2.0,
                on_color: Some(accent),
                off_color: Some(Color::hex(0xDDDDDD)),
                knob_color: Some(Color::WHITE),
                track_border_width: 0.0,
                off_border_color: Some(palette::RIM),
                on_border_color: Some(deep),
                off_gloss: Some(sunken_groove_gloss()),
                on_gloss: Some(toggle_on_sunken_gloss(&p)),
                knob_gloss: Some(aero_raised),
                ..Default::default()
            },
            radio: RadioTheme {
                circle_size: 14.0,
                dot_size: 6.0,
                border_width: 0.0, // the gloss's rim draws the edge
                unchecked_border: Some(Color::TRANSPARENT),
                checked_border: Some(Color::TRANSPARENT),
                dot_color: Some(p.mark_ink),
                circle_gloss: Some(dished),
                ..Default::default()
            },
            progress: ProgressTheme {
                bar_height: 15.0,
                bar_radius: 3.0,
                track_color: Some(Color::hex(0xE9E9E9)),
                fill_color: Some(palette::SUCCESS),
                track_gloss: Some(progress_track_gloss()),
                fill_gloss: Some(progress_fill_gloss()),
                track_border: (1.0, Color::hex(0xBCBCBC)),
                spinner_color: Some(accent),
                ..Default::default()
            },
            split_view: SplitViewTheme {
                divider_color: Some(palette::DIVIDER),
                divider_hover_color: Some(p.hot_face[2]),
                divider_drag_color: Some(accent),
                handle_color: Some(palette::TEXT_TERTIARY),
                ..Default::default()
            },
            table: TableTheme {
                header_background: Some(Color::hex(0xF3F3F3)),
                header_text_color: Some(palette::TEXT_SECONDARY),
                border_color: Some(palette::DIVIDER),
                resize_handle_color: Some(accent.with_alpha(0.4)),
                sort_indicator_color: Some(palette::TEXT_SECONDARY),
                ..Default::default()
            },
            icon_button: IconButtonMetrics::default(),
            glass_fill,
            widget_icons: None,
        }
    }

    /// The Aero glass material, for **window chrome** — a titlebar, a frame,
    /// a floating shell surface that sits over the desktop.
    ///
    /// This is deliberately not what [`Theme::panel`] returns. Vista glazed the
    /// window *frame*; the body inside it, and every card and group box within
    /// that body, stayed opaque. A content panel given this material has only
    /// the window's own light background to blur, which costs a backdrop pass
    /// to arrive at the flat color it started from.
    ///
    /// The pane needs something vibrant behind it to read as glass at all.
    pub fn glass_material(&self) -> Material {
        aero_glass_material(self.glass_fill)
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }
}

impl Theme for VistaTheme {
    fn colors(&self) -> &ThemeColors {
        &self.colors
    }

    fn spacing(&self) -> &SpacingScale {
        &self.spacing
    }

    fn radii(&self) -> &RadiusScale {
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

    fn selection_handles(&self) -> super::HandleTheme {
        super::HandleTheme::teardrop()
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme::bar(4.0)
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

    /// Aero rounded by three pixels — never a capsule.
    fn control_shape(&self) -> ControlShape {
        ControlShape::Rounded { radius: 3.0 }
    }

    /// Segoe UI at 9pt: 12px text everywhere below the headings, and a
    /// ramp two steps shorter than neutral above them.
    fn type_scale(&self) -> TypeScale {
        TypeScale {
            ramp: TypeRamp::neutral()
                .with_size(TextTier::Display, 24.0)
                .with_size(TextTier::Title, 20.0)
                .with_size(TextTier::Subtitle, 16.0)
                .with_size(TextTier::Heading, 14.0)
                .with_size(TextTier::Subheading, 12.0)
                .with_size(TextTier::Body, 12.0)
                .with_size(TextTier::Control, 12.0)
                .with_size(TextTier::Callout, 11.0)
                .with_size(TextTier::Caption, 11.0)
                .with_size(TextTier::Footnote, 10.0),
            ..TypeScale::default()
        }
    }

    fn widget_icons(&self) -> Option<crate::icons::WidgetIcons> {
        self.widget_icons
            .or_else(crate::icons::WidgetIcons::current)
    }

    fn set_widget_icons(&mut self, icons: crate::icons::WidgetIcons) {
        self.widget_icons = Some(icons);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every state of a button face has to agree on stop count, or the engine
    /// cuts between them at the transition midpoint instead of blending — and
    /// the blue wash that defines Aero would pop rather than flood.
    #[test]
    fn button_state_faces_share_a_stop_count() {
        let theme = VistaTheme::new();
        for surface in [
            theme.button.primary_surface.as_ref(),
            theme.button.secondary_surface.as_ref(),
            theme.button.danger_surface.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            let n = surface.fill.len();
            assert_eq!(surface.hover_fill.as_ref().map(Vec::len), Some(n));
            assert_eq!(surface.pressed_fill.as_ref().map(Vec::len), Some(n));
        }
    }

    /// Shadow stacks animate element-wise only at equal lengths; a mismatch
    /// makes the rim and hairline swap discretely.
    #[test]
    fn button_state_shadow_stacks_share_a_length() {
        let theme = VistaTheme::new();
        for surface in [
            theme.button.primary_surface.as_ref(),
            theme.button.secondary_surface.as_ref(),
            theme.button.danger_surface.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            let n = surface.shadows.len();
            assert_eq!(surface.hover_shadows.as_ref().map(Vec::len), Some(n));
            assert_eq!(surface.pressed_shadows.as_ref().map(Vec::len), Some(n));
        }
    }

    /// The hard midline is the whole point: two stops at the same position.
    #[test]
    fn the_aero_face_splits_hard_at_its_middle() {
        let rest = face_rest();
        assert_eq!(rest.len(), 4);
        assert_eq!(rest[1].1, 0.5);
        assert_eq!(rest[2].1, 0.5);
        assert_ne!(rest[1].0, rest[2].0);
    }

    /// The default button glows at rest and the plain one does not — that is
    /// the only thing separating them, so it has to hold.
    #[test]
    fn only_the_default_button_glows_at_rest() {
        let theme = VistaTheme::new();
        let primary = theme.button.primary_surface.as_ref().unwrap();
        let secondary = theme.button.secondary_surface.as_ref().unwrap();
        assert_eq!(primary.shadows.len(), secondary.shadows.len() + 1);
        assert_eq!(primary.fill, secondary.fill);
        // Both express focus as a halo — falling back to the theme's hard
        // focus ring on one of them would split the design language.
        assert!(primary.focus_shadow.is_some());
        assert!(secondary.focus_shadow.is_some());
    }

    /// Both appearances have to survive the debug validators, which is what
    /// catches a gloss written with a single stop or a negative blur.
    #[test]
    fn both_appearances_validate() {
        for theme in [VistaTheme::new(), VistaTheme::graphite()] {
            theme.button.debug_validate();
            theme.text_input.debug_validate();
            theme.checkbox.debug_validate();
            theme.radio.debug_validate();
            theme.slider.debug_validate();
            theme.toggle.debug_validate();
            theme.progress.debug_validate();
            theme.scroll_view.debug_validate();
            theme.tabs.debug_validate();
            theme.list.debug_validate();
            #[cfg(feature = "overlays")]
            theme.select.debug_validate();
        }
    }

    /// Graphite retints every hover/pressed/selected accent wash consistently
    /// so slate rims are never paired with Aero Blue fills.
    #[test]
    fn graphite_desaturates_hot_and_selected_faces() {
        let b = VistaTheme::new();
        let g = VistaTheme::graphite();
        let b_hot = b
            .button
            .primary_surface
            .as_ref()
            .unwrap()
            .hover_fill
            .as_ref()
            .unwrap()[3]
            .0;
        let g_hot = g
            .button
            .primary_surface
            .as_ref()
            .unwrap()
            .hover_fill
            .as_ref()
            .unwrap()[3]
            .0;
        assert!(
            (g_hot.b - g_hot.r).abs() < 0.16 && (b_hot.b - b_hot.r) > 0.40,
            "graphite hover face should be slate-neutral ({g_hot:?}) vs Aero Blue ({b_hot:?})"
        );
        let b_sel = b.list.selected_gloss.as_ref().unwrap().fill[3].0;
        let g_sel = g.list.selected_gloss.as_ref().unwrap().fill[3].0;
        assert!(
            (g_sel.b - g_sel.r).abs() < 0.16 && (b_sel.b - b_sel.r) > 0.25,
            "graphite selection gloss should be slate-neutral ({g_sel:?}) vs Aero Blue ({b_sel:?})"
        );
    }

    /// Graphite retints the glass and the accents; the window body is Vista's
    /// either way, because Vista's own color schemes never touched it.
    #[test]
    fn graphite_keeps_the_light_window_body() {
        let blue = VistaTheme::new();
        let graphite = VistaTheme::graphite();
        assert_eq!(blue.colors.background, graphite.colors.background);
        assert_eq!(blue.colors.text, graphite.colors.text);
        assert_ne!(blue.colors.primary, graphite.colors.primary);
    }

    /// Scrollbars that fade out are a later decade's idea.
    #[test]
    fn scrollbars_stay_visible() {
        assert!(!VistaTheme::new().scroll_view.auto_hide);
    }
}
