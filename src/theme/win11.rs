//! Windows 11 Theme — Fluent 2 / WinUI 3: soft Mica layers, directional
//! control elevation borders, and calm rounded geometry.
//!
//! Fluent 2 is built around quiet layered surfaces rather than heavy chrome:
//! a softly tinted neutral base (`#F3F3F3` Light / `#202020` Dark), `8px`
//! rounded layer cards, `4px` rounded controls, and WinUI 3's signature
//! **Control Elevation Border** — a hairline `1px` rim whose bottom edge
//! deepens slightly in Light mode (and whose top edge brightens slightly in
//! Dark mode) so buttons, combo boxes, and text fields feel gently top-lit
//! without glossy gradients or heavy drop shadows.
//!
//! Accent polarity flips cleanly between modes: `#005FB8` with white ink in
//! Light mode, and `#60CDFF` with black ink in Dark mode — across accent
//! buttons, checked checkboxes, solid-disc radio buttons, toggled switches,
//! and the expanding/contracting double-ring slider thumb.
//!
//! Two modes are provided as a native light/dark pair that slots directly into
//! [`ThemeContext`](super::ThemeContext):
//!
//! - [`Win11Theme::new`] — **Windows 11 Light**.
//! - [`Win11Theme::dark`] — **Windows 11 Dark**.
//!
//! Materials for translucent surfaces are exposed as
//! [`Win11Theme::mica_material`] (window chrome backdrop) and
//! [`Win11Theme::acrylic_material`] (flyouts, menus, and popovers).
//!
//! # Color Palette (WinUI 3 / Fluent 2)
//!
//! | Token | Light | Dark |
//! |-------|-------|------|
//! | Accent | #005FB8 (white ink) | #60CDFF (black ink) |
//! | Window base (Mica fallback) | #F3F3F3 | #202020 |
//! | Layer / card surface | #FFFFFF | #2B2B2B |
//! | Control fill | #FBFBFB | #2D2D2D |
//! | Text / secondary | #1A1A1A / #5C5C5C | #FFFFFF / #C5C5C5 |
//! | Strong stroke (controls) | #767676 | #9A9A9A |
//! | Error / warning / success | #C42B1C / #9D5D00 / #0F7B0F | #FF99A4 / #FCE100 / #6CCB5F |

use std::time::Duration;

use lumina::{BackdropConfig, Color, Material, Shadow};

use super::{
    ButtonOrder, ButtonSurface, ButtonTheme, CheckboxTheme, ControlShape, DialogTheme,
    FocusRingTheme, Gloss, IconButtonMetrics, InteractionStates, LabelTheme, ListTheme,
    MenuBarTheme, MenuTheme, MotionProfile, PanelTheme, PopoverTheme, ProgressTheme, RadioTheme,
    RadiusScale, ScrollOverscroll, ScrollViewTheme, SelectTheme, SeparatorStyle, SliderTheme,
    SpacingScale, SplitViewTheme, TableTheme, TabsTheme, TextFieldVariant, TextInputTheme,
    TextTier, Theme, ThemeColors, ThemeTiming, ThumbMaterial, ThumbVisuals, ToastTheme,
    ToggleTheme, TooltipTheme, TypeRamp, TypeScale,
};

/// Windows 11 (Fluent 2 / WinUI 3) color palette, both modes.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent — AccentFillColorDefault in WinUI 3 Light and Dark.
    pub const LIGHT_ACCENT: Color = Color::hex(0x005FB8);
    pub const LIGHT_ACCENT_HOVER: Color = Color::hex(0x196EC0);
    pub const LIGHT_ACCENT_PRESSED: Color = Color::hex(0x327EC8);

    pub const DARK_ACCENT: Color = Color::hex(0x60CDFF);
    pub const DARK_ACCENT_HOVER: Color = Color::hex(0x59BCEB);
    pub const DARK_ACCENT_PRESSED: Color = Color::hex(0x50A9D3);

    // Light surfaces (Mica base + Layer cards + Control fills).
    pub const LIGHT_BACKGROUND: Color = Color::hex(0xF3F3F3);
    pub const LIGHT_SURFACE: Color = Color::WHITE;
    pub const LIGHT_SURFACE_ALT: Color = Color::hex(0xF9F9F9);
    pub const LIGHT_SURFACE_ELEVATED: Color = Color::WHITE;
    pub const LIGHT_CONTROL_FILL: Color = Color::hex(0xFBFBFB);
    pub const LIGHT_CONTROL_HOVER: Color = Color::hex(0xF4F4F4);
    pub const LIGHT_CONTROL_PRESSED: Color = Color::hex(0xEEEEEE);
    pub const LIGHT_SUBTLE_HOVER: Color = Color::hex(0xEAEAEA);
    pub const LIGHT_SUBTLE_PRESSED: Color = Color::hex(0xE3E3E3);
    pub const LIGHT_DISABLED_BG: Color = Color::hex(0xEFEFEF);

    // Dark surfaces (Mica Dark base + Layer cards + Control fills).
    pub const DARK_BACKGROUND: Color = Color::hex(0x202020);
    pub const DARK_SURFACE: Color = Color::hex(0x2B2B2B);
    pub const DARK_SURFACE_ALT: Color = Color::hex(0x262626);
    pub const DARK_SURFACE_ELEVATED: Color = Color::hex(0x2C2C2C);
    pub const DARK_CONTROL_FILL: Color = Color::hex(0x2D2D2D);
    pub const DARK_CONTROL_HOVER: Color = Color::hex(0x323232);
    pub const DARK_CONTROL_PRESSED: Color = Color::hex(0x272727);
    pub const DARK_SUBTLE_HOVER: Color = Color::hex(0x2E2E2E);
    pub const DARK_SUBTLE_PRESSED: Color = Color::hex(0x282828);
    pub const DARK_DISABLED_BG: Color = Color::hex(0x2A2A2A);

    // Strokes & Control Elevation Borders.
    pub const LIGHT_CARD_STROKE: Color = Color::hex(0xE5E5E5);
    pub const LIGHT_BORDER: Color = Color::hex(0xDCDCDC);
    pub const LIGHT_ELEVATION_BEVEL: Color = Color::hex(0xC2C2C2);
    pub const LIGHT_FIELD_BOTTOM: Color = Color::hex(0x868686);
    pub const LIGHT_STRONG_STROKE: Color = Color::hex(0x767676);

    pub const DARK_CARD_STROKE: Color = Color::hex(0x353535);
    pub const DARK_BORDER: Color = Color::hex(0x383838);
    pub const DARK_ELEVATION_BEVEL: Color = Color::hex(0x474747);
    pub const DARK_FIELD_BOTTOM: Color = Color::hex(0x9A9A9A);
    pub const DARK_STRONG_STROKE: Color = Color::hex(0x9A9A9A);

    // Text.
    pub const LIGHT_TEXT: Color = Color::hex(0x1A1A1A);
    pub const LIGHT_TEXT_SECONDARY: Color = Color::hex(0x5C5C5C);
    pub const LIGHT_TEXT_TERTIARY: Color = Color::hex(0x767676);
    pub const LIGHT_TEXT_DISABLED: Color = Color::hex(0x9E9E9E);

    pub const DARK_TEXT: Color = Color::WHITE;
    pub const DARK_TEXT_SECONDARY: Color = Color::hex(0xC5C5C5);
    pub const DARK_TEXT_TERTIARY: Color = Color::hex(0x9A9A9A);
    pub const DARK_TEXT_DISABLED: Color = Color::hex(0x717171);

    // Semantic (WinUI 3 SystemFillColor).
    pub const LIGHT_ERROR: Color = Color::hex(0xC42B1C);
    pub const LIGHT_WARNING: Color = Color::hex(0x9D5D00);
    pub const LIGHT_SUCCESS: Color = Color::hex(0x0F7B0F);

    pub const DARK_ERROR: Color = Color::hex(0xFF99A4);
    pub const DARK_WARNING: Color = Color::hex(0xFCE100);
    pub const DARK_SUCCESS: Color = Color::hex(0x6CCB5F);

    // Tracks, knobs, and scrollbars.
    pub const LIGHT_SLIDER_TRACK: Color = Color::hex(0x868686);
    pub const DARK_SLIDER_TRACK: Color = Color::hex(0x9A9A9A);
    pub const LIGHT_PROGRESS_TRACK: Color = Color::hex(0xD6D6D6);
    pub const DARK_PROGRESS_TRACK: Color = Color::hex(0x424242);
    pub const LIGHT_THUMB_RING: Color = Color::WHITE;
    pub const DARK_THUMB_RING: Color = Color::hex(0x454545);
    pub const LIGHT_TOGGLE_OFF_KNOB: Color = Color::hex(0x5D5D5D);
    pub const DARK_TOGGLE_OFF_KNOB: Color = Color::hex(0xCECECE);
    pub const LIGHT_SCROLL_THUMB: Color = Color::hex(0x8A8A8A);
    pub const LIGHT_SCROLL_THUMB_HOVER: Color = Color::hex(0x616161);
    pub const DARK_SCROLL_THUMB: Color = Color::hex(0x7A7A7A);
    pub const DARK_SCROLL_THUMB_HOVER: Color = Color::hex(0x9E9E9E);

    // Translucent material tints.
    pub const LIGHT_MICA_TINT: Color = Color::hex(0xF3F3F3).with_alpha(0.84);
    pub const DARK_MICA_TINT: Color = Color::hex(0x202020).with_alpha(0.84);
    pub const LIGHT_ACRYLIC_TINT: Color = Color::hex(0xFCFCFC).with_alpha(0.76);
    pub const DARK_ACRYLIC_TINT: Color = Color::hex(0x2C2C2C).with_alpha(0.78);
}

// =============================================================================
// Mode scheme & Fluent 2 control elevation surfaces
// =============================================================================

struct Scheme {
    dark_mode: bool,
    accent: Color,
    accent_hover: Color,
    accent_pressed: Color,
    on_accent: Color,
    accent_bevel_edge: Color,
    background: Color,
    surface: Color,
    surface_alt: Color,
    surface_elevated: Color,
    control_fill: Color,
    control_hover: Color,
    control_pressed: Color,
    subtle_hover: Color,
    subtle_pressed: Color,
    disabled_bg: Color,
    card_stroke: Color,
    border: Color,
    elevation_bevel: Color,
    field_bottom: Color,
    strong_stroke: Color,
    text: Color,
    text_secondary: Color,
    text_tertiary: Color,
    text_disabled: Color,
    error: Color,
    danger_hover: Color,
    danger_pressed: Color,
    on_danger: Color,
    warning: Color,
    success: Color,
    slider_track: Color,
    progress_track: Color,
    thumb_ring: Color,
    toggle_off_bg: Color,
    toggle_off_knob: Color,
    scroll_thumb: Color,
    scroll_thumb_hover: Color,
    focus_ring: Color,
    mica_tint: Color,
    acrylic_tint: Color,
}

fn light() -> Scheme {
    Scheme {
        dark_mode: false,
        accent: palette::LIGHT_ACCENT,
        accent_hover: palette::LIGHT_ACCENT_HOVER,
        accent_pressed: palette::LIGHT_ACCENT_PRESSED,
        on_accent: Color::WHITE,
        accent_bevel_edge: Color::BLACK.with_alpha(0.32),
        background: palette::LIGHT_BACKGROUND,
        surface: palette::LIGHT_SURFACE,
        surface_alt: palette::LIGHT_SURFACE_ALT,
        surface_elevated: palette::LIGHT_SURFACE_ELEVATED,
        control_fill: palette::LIGHT_CONTROL_FILL,
        control_hover: palette::LIGHT_CONTROL_HOVER,
        control_pressed: palette::LIGHT_CONTROL_PRESSED,
        subtle_hover: palette::LIGHT_SUBTLE_HOVER,
        subtle_pressed: palette::LIGHT_SUBTLE_PRESSED,
        disabled_bg: palette::LIGHT_DISABLED_BG,
        card_stroke: palette::LIGHT_CARD_STROKE,
        border: palette::LIGHT_BORDER,
        elevation_bevel: palette::LIGHT_ELEVATION_BEVEL,
        field_bottom: palette::LIGHT_FIELD_BOTTOM,
        strong_stroke: palette::LIGHT_STRONG_STROKE,
        text: palette::LIGHT_TEXT,
        text_secondary: palette::LIGHT_TEXT_SECONDARY,
        text_tertiary: palette::LIGHT_TEXT_TERTIARY,
        text_disabled: palette::LIGHT_TEXT_DISABLED,
        error: palette::LIGHT_ERROR,
        danger_hover: super::mix_srgb(palette::LIGHT_ERROR, Color::WHITE, 0.10),
        danger_pressed: super::mix_srgb(palette::LIGHT_ERROR, Color::WHITE, 0.20),
        on_danger: Color::WHITE,
        warning: palette::LIGHT_WARNING,
        success: palette::LIGHT_SUCCESS,
        slider_track: palette::LIGHT_SLIDER_TRACK,
        progress_track: palette::LIGHT_PROGRESS_TRACK,
        thumb_ring: palette::LIGHT_THUMB_RING,
        toggle_off_bg: palette::LIGHT_BACKGROUND,
        toggle_off_knob: palette::LIGHT_TOGGLE_OFF_KNOB,
        scroll_thumb: palette::LIGHT_SCROLL_THUMB,
        scroll_thumb_hover: palette::LIGHT_SCROLL_THUMB_HOVER,
        focus_ring: Color::BLACK,
        mica_tint: palette::LIGHT_MICA_TINT,
        acrylic_tint: palette::LIGHT_ACRYLIC_TINT,
    }
}

fn dark() -> Scheme {
    Scheme {
        dark_mode: true,
        accent: palette::DARK_ACCENT,
        accent_hover: palette::DARK_ACCENT_HOVER,
        accent_pressed: palette::DARK_ACCENT_PRESSED,
        on_accent: Color::BLACK,
        accent_bevel_edge: Color::WHITE.with_alpha(0.32),
        background: palette::DARK_BACKGROUND,
        surface: palette::DARK_SURFACE,
        surface_alt: palette::DARK_SURFACE_ALT,
        surface_elevated: palette::DARK_SURFACE_ELEVATED,
        control_fill: palette::DARK_CONTROL_FILL,
        control_hover: palette::DARK_CONTROL_HOVER,
        control_pressed: palette::DARK_CONTROL_PRESSED,
        subtle_hover: palette::DARK_SUBTLE_HOVER,
        subtle_pressed: palette::DARK_SUBTLE_PRESSED,
        disabled_bg: palette::DARK_DISABLED_BG,
        card_stroke: palette::DARK_CARD_STROKE,
        border: palette::DARK_BORDER,
        elevation_bevel: palette::DARK_ELEVATION_BEVEL,
        field_bottom: palette::DARK_FIELD_BOTTOM,
        strong_stroke: palette::DARK_STRONG_STROKE,
        text: palette::DARK_TEXT,
        text_secondary: palette::DARK_TEXT_SECONDARY,
        text_tertiary: palette::DARK_TEXT_TERTIARY,
        text_disabled: palette::DARK_TEXT_DISABLED,
        error: palette::DARK_ERROR,
        danger_hover: super::mix_srgb(palette::DARK_ERROR, Color::BLACK, 0.08),
        danger_pressed: super::mix_srgb(palette::DARK_ERROR, Color::BLACK, 0.16),
        on_danger: Color::BLACK,
        warning: palette::DARK_WARNING,
        success: palette::DARK_SUCCESS,
        slider_track: palette::DARK_SLIDER_TRACK,
        progress_track: palette::DARK_PROGRESS_TRACK,
        thumb_ring: palette::DARK_THUMB_RING,
        toggle_off_bg: palette::DARK_BACKGROUND,
        toggle_off_knob: palette::DARK_TOGGLE_OFF_KNOB,
        scroll_thumb: palette::DARK_SCROLL_THUMB,
        scroll_thumb_hover: palette::DARK_SCROLL_THUMB_HOVER,
        focus_ring: Color::WHITE,
        mica_tint: palette::DARK_MICA_TINT,
        acrylic_tint: palette::DARK_ACRYLIC_TINT,
    }
}

/// 1px inset hairline rim around a control.
fn rim(color: Color) -> Shadow {
    Shadow {
        offset: [0.0, 0.0],
        blur: 0.0,
        spread: 1.0,
        color,
        inset: true,
    }
}

/// Directional 1px WinUI 3 Control Elevation edge: darker along the bottom
/// edge in Light mode (`offset_y = -1`), brighter along the top edge in Dark
/// mode (`offset_y = +1`).
fn elevation_edge(dark_mode: bool, color: Color) -> Shadow {
    Shadow {
        offset: [0.0, if dark_mode { 1.0 } else { -1.0 }],
        blur: 0.0,
        spread: 0.0,
        color,
        inset: true,
    }
}

/// Flat 2-stop gradient helper for `ButtonSurface` / `Gloss` entries that use
/// solid WinUI 3 fills paired with directional inset border shadows.
fn solid_fill(color: Color) -> Vec<(Color, f32)> {
    vec![(color, 0.0), (color, 1.0)]
}

/// WinUI 3 directional Control Elevation button surface (standard, accent, or
/// danger). Pressed flattens the directional bevel to a uniform 1px rim while
/// keeping identical shadow stack lengths across rest, hover, and pressed.
fn fluent_button(
    dark_mode: bool,
    rest_fill: Color,
    hover_fill: Color,
    pressed_fill: Color,
    rim_color: Color,
    bevel_color: Color,
) -> ButtonSurface {
    let rest_shadows = vec![rim(rim_color), elevation_edge(dark_mode, bevel_color)];
    let hover_shadows = rest_shadows.clone();
    let pressed_shadows = vec![
        rim(rim_color),
        elevation_edge(dark_mode, Color::TRANSPARENT),
    ];
    ButtonSurface {
        fill: solid_fill(rest_fill),
        shadows: rest_shadows,
        highlights: Vec::new(),
        focus_shadow: None,
        hover_fill: Some(solid_fill(hover_fill)),
        pressed_fill: Some(solid_fill(pressed_fill)),
        hover_brightness: 0.0,
        pressed_brightness: 0.0,
        hover_shadows: Some(hover_shadows),
        pressed_shadows: Some(pressed_shadows),
        label: None,
    }
}

/// WinUI 3 ComboBox / Select trigger gloss: flat control fill with the
/// directional 1px Control Elevation Border.
fn select_trigger_gloss(s: &Scheme) -> Gloss {
    Gloss::new(solid_fill(s.control_fill)).shadows(vec![
        rim(s.border),
        elevation_edge(s.dark_mode, s.elevation_bevel),
    ])
}

/// WinUI 3 TextBox / NumberBox field gloss: flat surface with the subtle
/// bottom accent-anchor hairline (`TextControlElevationBorder`) that sits
/// inside the 1px outer border.
fn field_gloss(s: &Scheme) -> Gloss {
    let bg = if s.dark_mode {
        s.control_fill
    } else {
        s.surface
    };
    Gloss::new(solid_fill(bg)).shadows(vec![Shadow {
        offset: [0.0, -1.0],
        blur: 0.0,
        spread: 0.0,
        color: s.field_bottom,
        inset: true,
    }])
}

/// Flush spin-button face for `NumberInput` in WinUI 3: matches the field
/// surface with a quiet hairline rim, tinting softly on press.
fn stepper_gloss(s: &Scheme, pressed: bool) -> Gloss {
    let fill = if pressed {
        s.control_pressed
    } else {
        s.control_fill
    };
    Gloss::new(solid_fill(fill)).shadows(vec![rim(s.border)])
}

/// Unselected WinUI 3 radio circle: flat control fill with a crisp 1px strong
/// outline (`ControlStrongStrokeColorDefault`).
fn radio_unchecked_gloss(s: &Scheme) -> Gloss {
    Gloss::new(solid_fill(s.control_fill)).shadows(vec![rim(s.strong_stroke)])
}

/// Selected WinUI 3 radio disc: solid accent fill that frames the centered
/// white (Light) or black (Dark) inner dot.
fn radio_checked_gloss(s: &Scheme) -> Gloss {
    Gloss::new(solid_fill(s.accent)).shadows(vec![rim(s.accent)])
}

/// Fluent 2 Mica material for primary window backdrops: wide blur, high tint
/// opacity, no grain, hairline border.
fn fluent_mica_material(s: &Scheme) -> Material {
    Material::new()
        .backdrop_blur(BackdropConfig {
            blur_radius: 64.0,
            vibrancy: 1.05,
            brightness: 0.0,
            glass_fill_color: s.mica_tint,
            effect_strength: 0.90,
            noise_intensity: 0.0,
            blue_noise: false,
            ..Default::default()
        })
        .border(1.0, s.card_stroke)
        .shadow(16.0, Color::BLACK.with_alpha(0.18), [0.0, 4.0])
}

/// Fluent 2 Acrylic material for flyouts, menus, and transient overlays:
/// frosted blur, light blue-noise luminosity grain, crisp 1px stroke, and soft
/// elevation shadow.
fn fluent_acrylic_material(s: &Scheme) -> Material {
    Material::new()
        .backdrop_blur(BackdropConfig {
            blur_radius: 30.0,
            vibrancy: 1.15,
            brightness: if s.dark_mode { 0.02 } else { 0.03 },
            glass_fill_color: s.acrylic_tint,
            effect_strength: 0.85,
            noise_intensity: 0.02,
            blue_noise: true,
            ..Default::default()
        })
        .border(1.0, s.card_stroke)
        .shadow(
            18.0,
            Color::BLACK.with_alpha(if s.dark_mode { 0.38 } else { 0.16 }),
            [0.0, 6.0],
        )
}

// =============================================================================
// Theme
// =============================================================================

/// Windows 11 (Fluent 2 / WinUI 3) theme.
///
/// See the [module documentation](self) for the Light/Dark palette, Control
/// Elevation Borders, and Fluent 2 materials.
#[derive(Debug, Clone)]
pub struct Win11Theme {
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
    widget_icons: Option<crate::icons::WidgetIcons>,
    dark_mode: bool,
}

impl Default for Win11Theme {
    fn default() -> Self {
        Self::new()
    }
}

impl Win11Theme {
    /// Creates **Windows 11 Light** (Fluent 2 / WinUI 3).
    pub fn new() -> Self {
        Self::with(&light())
    }

    /// Creates **Windows 11 Dark** (Fluent 2 / WinUI 3).
    ///
    /// Pair with [`Win11Theme::new`] in a [`ThemeContext`](super::ThemeContext)
    /// for automatic light/dark switching.
    pub fn dark() -> Self {
        Self::with(&dark())
    }

    fn with(s: &Scheme) -> Self {
        let accent = s.accent;
        let primary_surface = fluent_button(
            s.dark_mode,
            s.accent,
            s.accent_hover,
            s.accent_pressed,
            s.accent,
            s.accent_bevel_edge,
        );
        let secondary_surface = fluent_button(
            s.dark_mode,
            s.control_fill,
            s.control_hover,
            s.control_pressed,
            s.border,
            s.elevation_bevel,
        );
        let danger_surface = fluent_button(
            s.dark_mode,
            s.error,
            s.danger_hover,
            s.danger_pressed,
            s.error,
            s.accent_bevel_edge,
        );
        let thumb_shadow_alpha = if s.dark_mode { 0.42 } else { 0.22 };

        Self {
            colors: ThemeColors {
                primary: accent,
                secondary: s.text_secondary,
                background: s.background,
                surface: s.surface,
                surface_elevated: s.surface_elevated,
                text: s.text,
                text_secondary: s.text_secondary,
                text_tertiary: s.text_tertiary,
                disabled: s.disabled_bg,
                error: s.error,
                success: s.success,
                warning: s.warning,
                border: s.border,
                divider: s.card_stroke,
                focus_ring: accent,
                selection: accent,
                hover_overlay: s.subtle_hover,
                press_overlay: s.subtle_pressed,
                row_stripe: s.surface_alt,
            },
            // Fluent 2 sits on a 4px layout grid (ControlCornerRadius = 4,
            // OverlayCornerRadius = 8).
            spacing: SpacingScale::default(),
            radii: RadiusScale {
                none: 0.0,
                sm: 4.0,
                md: 4.0,
                lg: 8.0,
                xl: 8.0,
                full: 9999.0,
            },
            timing: ThemeTiming::default(),
            // WinUI 3 keyboard focus: crisp 2px high-contrast outer outline
            // (black in Light, white in Dark), keyboard-only.
            focus_ring: FocusRingTheme {
                color: s.focus_ring,
                danger_color: s.error,
                width: 2.0,
                offset: 2.0,
                keyboard_only: true,
                ..Default::default()
            },
            button: ButtonTheme {
                height: 32.0,
                padding_horizontal: 12.0,
                padding_vertical: 5.0,
                corner_radius: 4.0,
                border_width: 0.0, // directional Control Elevation Border drawn by surface
                primary_background: Some(s.accent),
                primary_hover: Some(s.accent_hover),
                primary_pressed: Some(s.accent_pressed),
                primary_text: Some(s.on_accent),
                secondary_background: Some(s.control_fill),
                secondary_hover: Some(s.control_hover),
                secondary_pressed: Some(s.control_pressed),
                secondary_text: Some(s.text),
                danger_background: Some(s.error),
                danger_hover: Some(s.danger_hover),
                danger_pressed: Some(s.danger_pressed),
                danger_text: Some(s.on_danger),
                ghost_text_color: Some(s.text),
                ghost_hover_background: Some(s.subtle_hover),
                disabled_background: Some(s.disabled_bg),
                disabled_text: Some(s.text_disabled),
                primary_surface: Some(primary_surface),
                secondary_surface: Some(secondary_surface),
                danger_surface: Some(danger_surface),
                ..Default::default()
            },
            text_input: TextInputTheme {
                height: 32.0,
                padding_horizontal: 10.0,
                padding_vertical: 5.0,
                corner_radius: 4.0,
                border_width: 1.0,
                background: Some(if s.dark_mode {
                    s.control_fill
                } else {
                    s.surface
                }),
                border_color: Some(s.border),
                focus_border_color: Some(accent),
                text_color: Some(s.text),
                placeholder_color: Some(s.text_secondary),
                selection_color: Some(accent.with_alpha(0.28)),
                cursor_color: Some(s.text),
                cursor_width: 1.0,
                stepper_width: 26.0,
                field_gloss: Some(field_gloss(s)),
                stepper_gloss: Some(stepper_gloss(s, false)),
                stepper_pressed_gloss: Some(stepper_gloss(s, true)),
                password_mask: '\u{25CF}',
                ..Default::default()
            },
            checkbox: CheckboxTheme {
                size: 18.0,
                corner_radius: 4.0,
                border_width: 1.0,
                unchecked_background: Some(s.control_fill),
                unchecked_border: Some(s.strong_stroke),
                checked_background: Some(accent),
                check_color: Some(s.on_accent),
                hover_background: Some(s.control_hover),
                ..Default::default()
            },
            // WinUI 3 double-ring slider thumb: 20px outer disc framing a 10px
            // accent inner dot that expands to 12px on hover (4px ring) and
            // contracts to 8px on press (6px ring).
            slider: SliderTheme {
                track_height: 4.0,
                track_radius: 2.0,
                track_background: Some(s.slider_track),
                track_fill: Some(accent),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 20.0,
                        color: accent,
                        border_width: 5.0,
                        border_color: s.thumb_ring,
                        shadow_softness: 3.0,
                        shadow_color: Color::BLACK.with_alpha(thumb_shadow_alpha),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: Some(ThumbVisuals {
                        size: 20.0,
                        color: s.accent_hover,
                        border_width: 4.0,
                        border_color: s.thumb_ring,
                        shadow_softness: 4.0,
                        shadow_color: Color::BLACK.with_alpha(thumb_shadow_alpha),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    }),
                    pressed: Some(ThumbVisuals {
                        size: 20.0,
                        color: s.accent_pressed,
                        border_width: 6.0,
                        border_color: s.thumb_ring,
                        shadow_softness: 2.0,
                        shadow_color: Color::BLACK.with_alpha(thumb_shadow_alpha),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    }),
                    disabled: None,
                    focused: None,
                },
                ..Default::default()
            },
            label: LabelTheme {
                color: Some(s.text),
                secondary_color: Some(s.text_secondary),
            },
            // Fluent 2 Layer card: 8px radius, soft surface over Mica base,
            // hairline 1px CardStroke.
            panel: PanelTheme {
                corner_radius: 8.0,
                background: Some(s.surface),
                border_width: 1.0,
                border_color: Some(s.card_stroke),
                shadow: 0.0,
                ..Default::default()
            },
            // WinUI 3 ListView items are inset 4px-rounded pills.
            list: ListTheme {
                item_radius: 4.0,
                highlight_inset: 4.0,
                hover_background: Some(s.subtle_hover),
                selected_background: Some(accent),
                selected_text: Some(s.on_accent),
                ..Default::default()
            },
            menu: MenuTheme {
                corner_radius: 8.0,
                border_width: 1.0,
                background: Some(s.surface_elevated),
                border_color: Some(s.card_stroke),
                item_radius: 4.0,
                highlight_inset: 4.0,
                hover_background: Some(s.subtle_hover),
                selected_background: Some(accent),
                selected_text: Some(s.on_accent),
                shortcut_color: Some(s.text_secondary),
                selected_shortcut_color: Some(s.on_accent.with_alpha(0.8)),
                chevron_color: Some(s.text_secondary),
                selected_chevron_color: Some(s.on_accent),
                separator_color: Some(s.card_stroke),
                section_color: Some(s.text_secondary),
                ..Default::default()
            },
            menu_bar: MenuBarTheme {
                border_width: 0.0,
                background: Some(s.background),
                title_color: Some(s.text),
                active_background: Some(s.subtle_pressed),
                active_text: Some(s.text),
                hover_background: Some(s.subtle_hover),
                ..Default::default()
            },
            select: SelectTheme {
                trigger_min_width: 160.0,
                trigger_gloss: Some(select_trigger_gloss(s)),
                ..Default::default()
            },
            // WinUI 3 slim pill scrollbar.
            scroll_view: ScrollViewTheme {
                scrollbar_width: 8.0,
                scrollbar_radius: 4.0,
                min_thumb_height: 32.0,
                track_color: Some(Color::TRANSPARENT),
                thumb_color: Some(s.scroll_thumb),
                thumb_hover_color: Some(s.scroll_thumb_hover),
                auto_hide: false,
                fade_duration: 0.25,
                ..Default::default()
            },
            tabs: TabsTheme {
                height: 36.0,
                padding_horizontal: 14.0,
                indicator_height: 3.0,
                indicator_radius: 1.5,
                indicator_color: Some(accent),
                active_text: Some(s.text),
                inactive_text: Some(s.text_secondary),
                hover_background: Some(s.subtle_hover),
                border_bottom: Some((1.0, s.card_stroke)),
                ..Default::default()
            },
            toast: ToastTheme {
                corner_radius: 8.0,
                background: Some(s.surface_elevated),
                text_color: Some(s.text),
                shadow: 16.0,
                shadow_color: Some(Color::BLACK.with_alpha(if s.dark_mode { 0.45 } else { 0.16 })),
                ..Default::default()
            },
            // WinUI 3 ToggleSwitch: 40x20 pill, 12px circular thumb; off is
            // outlined with a muted thumb, on fills with accent and flips the
            // thumb to white (Light) or black (Dark).
            toggle: ToggleTheme {
                track_width: 40.0,
                track_height: 20.0,
                knob_width: 12.0,
                knob_height: 12.0,
                knob_inset: 4.0,
                on_color: Some(accent),
                off_color: Some(s.toggle_off_bg),
                knob_color: Some(s.toggle_off_knob),
                on_knob_color: Some(s.on_accent),
                knob_shadow_softness: 0.0,
                track_border_width: 1.0,
                off_border_color: Some(s.strong_stroke),
                on_border_color: Some(accent),
                ..Default::default()
            },
            // WinUI 3 RadioButton: 20px circle; unselected is outlined,
            // selected fills solid accent around a centered white/black dot.
            radio: RadioTheme {
                circle_size: 20.0,
                dot_size: 8.0,
                border_width: 0.0, // drawn by circle_gloss / checked_gloss
                unchecked_border: Some(Color::TRANSPARENT),
                checked_border: Some(Color::TRANSPARENT),
                dot_color: Some(s.on_accent),
                circle_gloss: Some(radio_unchecked_gloss(s)),
                checked_gloss: Some(radio_checked_gloss(s)),
                ..Default::default()
            },
            progress: ProgressTheme {
                bar_height: 4.0,
                bar_radius: 2.0,
                track_color: Some(s.progress_track),
                fill_color: Some(accent),
                spinner_color: Some(accent),
                ..Default::default()
            },
            split_view: SplitViewTheme {
                divider_color: Some(s.card_stroke),
                divider_hover_color: Some(accent.with_alpha(0.35)),
                divider_drag_color: Some(accent),
                handle_color: Some(s.text_tertiary),
                ..Default::default()
            },
            table: TableTheme {
                header_background: Some(s.surface_alt),
                header_text_color: Some(s.text),
                border_color: Some(s.card_stroke),
                resize_handle_color: Some(accent.with_alpha(0.45)),
                sort_indicator_color: Some(s.text_secondary),
                ..Default::default()
            },
            icon_button: IconButtonMetrics::default(),
            widget_icons: None,
            dark_mode: s.dark_mode,
        }
    }

    /// Fluent 2 **Mica** material for window chrome panels (wide blur, calm
    /// neutral tint, no grain).
    pub fn mica_material(&self) -> Material {
        let s = if self.dark_mode { dark() } else { light() };
        fluent_mica_material(&s)
    }

    /// Fluent 2 **Acrylic** material for transient flyouts, menus, and
    /// overlays (30px frosted blur, subtle blue-noise grain, 1px hairline rim,
    /// soft shadow).
    pub fn acrylic_material(&self) -> Material {
        let s = if self.dark_mode { dark() } else { light() };
        fluent_acrylic_material(&s)
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }
}

impl Theme for Win11Theme {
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
        super::MagnifierTheme::bar(8.0)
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

    /// Fluent 2 rounds controls by 4px (`ControlCornerRadius`).
    fn control_shape(&self) -> ControlShape {
        ControlShape::Rounded { radius: 4.0 }
    }

    /// WinUI 3 ContentDialog: 8px overlay corner radius, elevated surface,
    /// subtle card stroke, soft shadow.
    fn dialog(&self) -> DialogTheme {
        let s = if self.dark_mode { dark() } else { light() };
        DialogTheme {
            corner_radius: 8.0,
            background: Some(s.surface_elevated),
            border_color: Some(s.card_stroke),
            border_width: 1.0,
            shadow: 24.0,
            ..DialogTheme::default()
        }
    }

    fn tooltip_theme(&self) -> TooltipTheme {
        let s = if self.dark_mode { dark() } else { light() };
        TooltipTheme {
            background: Some(s.surface_elevated),
            border_width: 1.0,
            border_color: Some(s.card_stroke),
            corner_radius: 4.0,
            ..TooltipTheme::default()
        }
    }

    fn popover_theme(&self) -> PopoverTheme {
        let s = if self.dark_mode { dark() } else { light() };
        PopoverTheme {
            background: Some(s.surface_elevated),
            border_width: 1.0,
            border_color: Some(s.card_stroke),
            corner_radius: 8.0,
            ..PopoverTheme::default()
        }
    }

    fn scroll_overscroll(&self) -> ScrollOverscroll {
        ScrollOverscroll::Clamp
    }

    /// Windows places the confirm action at the leading end ("OK  Cancel").
    fn button_order(&self) -> ButtonOrder {
        ButtonOrder::ConfirmLeading
    }

    fn separator_style(&self) -> SeparatorStyle {
        SeparatorStyle::FullWidth
    }

    fn text_field_variant(&self) -> TextFieldVariant {
        TextFieldVariant::Outlined
    }

    /// Fluent 2 type ramp (Segoe UI Variable sizes: 14px Body, 12px Caption,
    /// 20px Subtitle, 28px Title, 40px Display — scaled comfortably for desktop
    /// UI).
    fn type_scale(&self) -> TypeScale {
        TypeScale {
            ramp: TypeRamp::neutral()
                .with_size(TextTier::Display, 28.0)
                .with_size(TextTier::Title, 22.0)
                .with_size(TextTier::Subtitle, 18.0)
                .with_size(TextTier::Heading, 16.0)
                .with_size(TextTier::Subheading, 14.0)
                .with_size(TextTier::Body, 14.0)
                .with_size(TextTier::Control, 14.0)
                .with_size(TextTier::Callout, 12.0)
                .with_size(TextTier::Caption, 12.0)
                .with_size(TextTier::Footnote, 11.0),
            ..TypeScale::default()
        }
    }

    /// Fluent 2 uses fast, critically damped micro-transitions without bounce.
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile {
            spring_duration: Duration::from_millis(167),
            spring_bounce: 0.0,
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

    #[test]
    fn both_modes_validate() {
        for theme in [Win11Theme::new(), Win11Theme::dark()] {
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

    #[test]
    fn dark_mode_flips_accent_and_on_accent_ink() {
        let light = Win11Theme::new();
        let dark = Win11Theme::dark();
        assert_eq!(light.colors.primary, palette::LIGHT_ACCENT);
        assert_eq!(dark.colors.primary, palette::DARK_ACCENT);
        assert_eq!(light.button.primary_text, Some(Color::WHITE));
        assert_eq!(dark.button.primary_text, Some(Color::BLACK));
        assert_eq!(light.toggle.on_knob_color, Some(Color::WHITE));
        assert_eq!(dark.toggle.on_knob_color, Some(Color::BLACK));
        assert_eq!(light.radio.dot_color, Some(Color::WHITE));
        assert_eq!(dark.radio.dot_color, Some(Color::BLACK));
    }

    #[test]
    fn button_surfaces_share_shadow_stack_length_and_keep_keyboard_ring() {
        for theme in [Win11Theme::new(), Win11Theme::dark()] {
            for surface in [
                theme.button.primary_surface.as_ref().unwrap(),
                theme.button.secondary_surface.as_ref().unwrap(),
                theme.button.danger_surface.as_ref().unwrap(),
            ] {
                let n = surface.shadows.len();
                assert_eq!(surface.hover_shadows.as_ref().unwrap().len(), n);
                assert_eq!(surface.pressed_shadows.as_ref().unwrap().len(), n);
                assert!(
                    surface.focus_shadow.is_none(),
                    "Win11 buttons keep the 2px keyboard focus ring"
                );
            }
        }
    }

    #[test]
    fn slider_thumb_expands_on_hover_and_contracts_on_press() {
        for theme in [Win11Theme::new(), Win11Theme::dark()] {
            let idle = theme.slider.thumb.idle.border_width;
            let hover = theme.slider.thumb.hover.as_ref().unwrap().border_width;
            let pressed = theme.slider.thumb.pressed.as_ref().unwrap().border_width;
            assert!(hover < idle, "hover ring thins so inner dot grows");
            assert!(pressed > idle, "pressed ring thickens so inner dot shrinks");
        }
    }
}
