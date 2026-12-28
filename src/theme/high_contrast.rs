//! High Contrast Theme — WCAG AAA accessible theme.
//!
//! Designed for users with low vision or who prefer maximum contrast.
//! All text meets WCAG AAA (7:1) contrast ratios against its background.
//! No transparency, no blur, no subtle shadows — borders and solid colors only.
//!
//! The theme comes light ([`HighContrastTheme::new`], black on white) and
//! dark ([`HighContrastTheme::dark`], white on black). The dark palette is
//! the light one mirrored: each colour keeps its hue and its role, and is
//! lightened until it stands at least as far from black as the 7:1 the light
//! one keeps from white.
//!
//! # Color Palette
//!
//! | Token | Light | vs white | Dark | vs black | Purpose |
//! |-------|-------|----------|------|----------|---------|
//! | Text | #000000 | 21:1 | #FFFFFF | 21:1 | Primary text |
//! | Text Secondary | #1A1A1A | 17.4:1 | #E5E5E5 | 16.7:1 | Secondary text |
//! | Primary | #0000CC | 11.2:1 | #99BBFF | 10.9:1 | Accent / interactive |
//! | Error | #990000 | 8.9:1 | #FF8080 | 8.7:1 | Error states |
//! | Success | #006600 | 7.2:1 | #33CC33 | 9.8:1 | Success states |
//! | Warning | #6B4C00 | 7.9:1 | #E6B333 | 10.9:1 | Warning states |
//! | Disabled Text | #555555 | 7.5:1 | #AAAAAA | 9.0:1 | Disabled content |
//! | Background | #FFFFFF | — | #000000 | — | App background |

use std::time::Duration;

use lumina::Color;

use super::{
    BadgeTheme, ButtonTheme, CheckboxTheme, ControlShape, DialogTheme, ElevationStyle,
    FocusIndicatorStyle, FocusRingTheme, IconButtonMetrics, InteractionFeedback, InteractionStates,
    LabelTheme, ListTheme, MenuBarTheme, MenuTheme, MotionProfile, PanelTheme, PopoverTheme,
    ProgressTheme, RadioTheme, RadiusScale, ScrollOverscroll, ScrollViewTheme, SelectTheme,
    SliderTheme, SpacingScale, SpinnerStyle, SplitViewTheme, StatusBarTheme, TableTheme, TabsTheme,
    TextInputTheme, Theme, ThemeColors, ThemeTiming, ThumbMaterial, ThumbVisuals, ToastTheme,
    ToggleTheme, ToolbarTheme, TooltipTheme,
};

/// Every border this theme draws, wherever a widget's default would be thinner.
const BORDER_WIDTH: f32 = 2.0;

/// High contrast color palette — WCAG AAA compliant.
///
/// Every foreground color achieves at least 7:1 contrast against `BACKGROUND` (#FFFFFF).
/// No alpha-blended or semi-transparent colors; everything is fully opaque.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent — strong blue, 11:1 contrast on white
    pub const ACCENT: Color = Color::hex(0x0000CC);
    pub const ACCENT_HOVER: Color = Color::hex(0x0000AA);
    pub const ACCENT_PRESSED: Color = Color::hex(0x000088);

    // Semantic colors — all ≥ 7:1 on white
    pub const SUCCESS: Color = Color::hex(0x006600);
    pub const WARNING: Color = Color::hex(0x6B4C00);
    pub const ERROR: Color = Color::hex(0x990000);
    pub const INFO: Color = Color::hex(0x0000CC);

    // Text colors — black and near-black for maximum contrast
    pub const TEXT_PRIMARY: Color = Color::hex(0x000000);
    pub const TEXT_SECONDARY: Color = Color::hex(0x1A1A1A);
    pub const TEXT_TERTIARY: Color = Color::hex(0x333333);

    // Backgrounds — pure white, no tinting
    pub const BACKGROUND: Color = Color::WHITE;
    pub const SURFACE: Color = Color::WHITE;
    pub const SURFACE_ELEVATED: Color = Color::WHITE;

    // Borders — fully opaque black, 2px minimum in widget themes
    pub const BORDER: Color = Color::hex(0x000000);
    pub const BORDER_FOCUSED: Color = ACCENT;
    pub const DIVIDER: Color = Color::hex(0x000000);

    // Focus ring — accent at full opacity for maximum visibility
    pub const FOCUS_RING: Color = ACCENT;

    // Selection — solid light blue background (black text on top gives ~10:1)
    pub const SELECTION: Color = Color::hex(0xB3D4FF);

    // Overlays — solid colors, no alpha
    pub const HOVER_OVERLAY: Color = Color::hex(0xE0E0E0);
    pub const PRESS_OVERLAY: Color = Color::hex(0xC0C0C0);

    // Disabled — still meets 7:1 on white
    pub const DISABLED_BG: Color = Color::hex(0xD0D0D0);
    pub const DISABLED_TEXT: Color = Color::hex(0x555555);

    // Interactive tracks (slider, toggle off, progress, scrollbar):
    // >= 3:1 against both white page (3.36:1) and accent fill (3.34:1),
    // and >= 6:1 against black knob/thumb (6.25:1).
    pub const TRACK_BG: Color = Color::hex(0x8C8C8C);

    // Alternating table rows
    pub const ROW_STRIPE: Color = Color::hex(0xF0F0F0);

    // What is drawn on a filled control, accent or error: a primary or
    // danger button's label, a check mark
    pub const ON_FILL: Color = Color::WHITE;

    // The dark theme: the same roles on black. Accent and semantic colours
    // are all ≥ 7:1 on black, and the accent's hover and pressed steps move
    // away from the background as the light theme's do.
    pub const DARK_ACCENT: Color = Color::hex(0x99BBFF);
    pub const DARK_ACCENT_HOVER: Color = Color::hex(0xADC8FF);
    pub const DARK_ACCENT_PRESSED: Color = Color::hex(0xC2D6FF);
    pub const DARK_ON_FILL: Color = Color::BLACK;

    pub const DARK_SUCCESS: Color = Color::hex(0x33CC33);
    pub const DARK_WARNING: Color = Color::hex(0xE6B333);
    pub const DARK_ERROR: Color = Color::hex(0xFF8080);

    pub const DARK_TEXT_PRIMARY: Color = Color::WHITE;
    pub const DARK_TEXT_SECONDARY: Color = Color::hex(0xE5E5E5);
    pub const DARK_TEXT_TERTIARY: Color = Color::hex(0xCCCCCC);

    pub const DARK_BACKGROUND: Color = Color::BLACK;
    pub const DARK_BORDER: Color = Color::WHITE;

    // Solid deep blue (white text on top gives ~11.8:1)
    pub const DARK_SELECTION: Color = Color::hex(0x003380);

    pub const DARK_HOVER_OVERLAY: Color = Color::hex(0x1F1F1F);
    pub const DARK_PRESS_OVERLAY: Color = Color::hex(0x3F3F3F);

    pub const DARK_DISABLED_BG: Color = Color::hex(0x2F2F2F);
    pub const DARK_DISABLED_TEXT: Color = Color::hex(0xAAAAAA);

    // Interactive tracks on black: >= 3:1 against both black page (3.39:1)
    // and dark accent fill (3.22:1), and >= 6:1 against white knob/thumb (6.19:1).
    pub const DARK_TRACK_BG: Color = Color::hex(0x616161);

    pub const DARK_ROW_STRIPE: Color = Color::hex(0x0F0F0F);
}

/// The colours one scheme of the theme is built from: one per role, so the
/// light and dark themes differ in nothing else.
struct Palette {
    accent: Color,
    accent_hover: Color,
    accent_pressed: Color,
    on_fill: Color,
    success: Color,
    warning: Color,
    error: Color,
    text: Color,
    text_secondary: Color,
    text_tertiary: Color,
    background: Color,
    border: Color,
    selection: Color,
    hover: Color,
    press: Color,
    disabled_bg: Color,
    disabled_text: Color,
    track_bg: Color,
    row_stripe: Color,
}

const LIGHT: Palette = Palette {
    accent: palette::ACCENT,
    accent_hover: palette::ACCENT_HOVER,
    accent_pressed: palette::ACCENT_PRESSED,
    on_fill: palette::ON_FILL,
    success: palette::SUCCESS,
    warning: palette::WARNING,
    error: palette::ERROR,
    text: palette::TEXT_PRIMARY,
    text_secondary: palette::TEXT_SECONDARY,
    text_tertiary: palette::TEXT_TERTIARY,
    background: palette::BACKGROUND,
    border: palette::BORDER,
    selection: palette::SELECTION,
    hover: palette::HOVER_OVERLAY,
    press: palette::PRESS_OVERLAY,
    disabled_bg: palette::DISABLED_BG,
    disabled_text: palette::DISABLED_TEXT,
    track_bg: palette::TRACK_BG,
    row_stripe: palette::ROW_STRIPE,
};

const DARK: Palette = Palette {
    accent: palette::DARK_ACCENT,
    accent_hover: palette::DARK_ACCENT_HOVER,
    accent_pressed: palette::DARK_ACCENT_PRESSED,
    on_fill: palette::DARK_ON_FILL,
    success: palette::DARK_SUCCESS,
    warning: palette::DARK_WARNING,
    error: palette::DARK_ERROR,
    text: palette::DARK_TEXT_PRIMARY,
    text_secondary: palette::DARK_TEXT_SECONDARY,
    text_tertiary: palette::DARK_TEXT_TERTIARY,
    background: palette::DARK_BACKGROUND,
    border: palette::DARK_BORDER,
    selection: palette::DARK_SELECTION,
    hover: palette::DARK_HOVER_OVERLAY,
    press: palette::DARK_PRESS_OVERLAY,
    disabled_bg: palette::DARK_DISABLED_BG,
    disabled_text: palette::DARK_DISABLED_TEXT,
    track_bg: palette::DARK_TRACK_BG,
    row_stripe: palette::DARK_ROW_STRIPE,
};

/// High Contrast theme — WCAG AAA accessible.
///
/// Key characteristics:
/// - All text ≥ 7:1 contrast ratio against background
/// - 2px minimum border widths
/// - 3px focus ring at full opacity
/// - No transparency, blur, glass, or shadow effects
/// - Borders used instead of shadows for elevation
/// - Thicker, more visible interactive state changes
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::HighContrastTheme;
///
/// let theme = HighContrastTheme::new();
/// let btn = button("Save").theme(&theme).build();
/// ```
#[derive(Debug, Clone)]
pub struct HighContrastTheme {
    fields: super::ThemeFields,
}

impl Default for HighContrastTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl HighContrastTheme {
    /// The light theme: black on white.
    pub fn new() -> Self {
        Self::from_palette(&LIGHT)
    }

    /// The dark theme: white on black, for a user who asks for more
    /// contrast and a dark colour scheme.
    pub fn dark() -> Self {
        Self::from_palette(&DARK)
    }

    fn from_palette(p: &Palette) -> Self {
        Self {
            fields: super::ThemeFields {
                colors: ThemeColors {
                    primary: p.accent,
                    secondary: p.text_secondary,
                    background: p.background,
                    surface: p.background,
                    surface_elevated: p.background,
                    text: p.text,
                    text_secondary: p.text_secondary,
                    text_tertiary: p.text_tertiary,
                    disabled: p.disabled_bg,
                    error: p.error,
                    success: p.success,
                    warning: p.warning,
                    border: p.border,
                    divider: p.border,
                    focus_ring: p.accent,
                    selection: p.selection,
                    hover_overlay: p.hover,
                    press_overlay: p.press,
                    row_stripe: p.row_stripe,
                },
                // Half again the neutral scale. This theme already thickens every
                // line it draws — borders, focus ring, slider track — because low
                // vision needs edges it cannot miss. Separation carries grouping
                // the same way contrast carries legibility, so widening the space
                // is the other half of the same idea.
                spacing: SpacingScale::build(|s| {
                    s.xs = 3.0;
                    s.sm = 6.0;
                    s.md = 12.0;
                    s.lg = 24.0;
                    s.xl = 36.0;
                    s.xxl = 48.0;
                }),
                radii: RadiusScale::default(),
                timing: ThemeTiming::default(),
                focus_ring: FocusRingTheme {
                    style: FocusIndicatorStyle::Ring,
                    width: 3.0,  // Bold focus ring
                    offset: 2.0, // Wider offset for visibility
                    color: p.accent,
                    danger_color: p.error,
                    keyboard_only: false, // Always show focus — critical for accessibility
                },
                button: ButtonTheme {
                    border_width: 2.0, // Thicker borders
                    primary_background: Some(p.accent),
                    primary_hover: Some(p.accent_hover),
                    primary_pressed: Some(p.accent_pressed),
                    primary_text: Some(p.on_fill),
                    danger_text: Some(p.on_fill),
                    secondary_background: Some(Color::TRANSPARENT),
                    secondary_text: Some(p.accent),
                    ghost_hover_background: Some(p.hover),
                    disabled_background: Some(p.disabled_bg),
                    disabled_text: Some(p.disabled_text),
                    gradient_strength: 0.0,
                    ..Default::default()
                },
                text_input: TextInputTheme {
                    border_width: 2.0,
                    background: Some(p.background),
                    border_color: Some(p.border),
                    focus_border_color: Some(p.accent),
                    text_color: Some(p.text),
                    placeholder_color: Some(p.disabled_text),
                    selection_color: Some(p.selection),
                    cursor_color: Some(p.text),
                    cursor_width: 2.0,
                    ..Default::default()
                },
                checkbox: CheckboxTheme {
                    border_width: 2.0,
                    unchecked_background: Some(p.background),
                    unchecked_border: Some(p.border),
                    checked_background: Some(p.accent),
                    check_color: Some(p.on_fill),
                    hover_background: Some(p.hover),
                    ..Default::default()
                },
                slider: SliderTheme {
                    track_height: 6.0, // Thicker track for visibility
                    track_radius: 3.0,
                    track_background: Some(p.track_bg),
                    track_fill: Some(p.accent),
                    thumb: InteractionStates {
                        idle: ThumbVisuals {
                            size: 22.0,
                            color: p.background,
                            border_width: 2.0,
                            border_color: p.border,
                            shadow_softness: 0.0, // No shadows
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: ThumbMaterial::Solid,
                        },
                        hover: Some(ThumbVisuals {
                            size: 24.0,
                            color: p.background,
                            border_width: 2.0,
                            border_color: p.accent,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: ThumbMaterial::Solid,
                        }),
                        pressed: Some(ThumbVisuals {
                            size: 26.0,
                            color: p.hover,
                            border_width: 3.0,
                            border_color: p.accent,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: ThumbMaterial::Solid, // No glass
                        }),
                        disabled: Some(ThumbVisuals {
                            size: 22.0,
                            color: p.disabled_bg,
                            border_width: 2.0,
                            border_color: p.disabled_text,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: ThumbMaterial::Solid,
                        }),
                        focused: None,
                    },
                    ..Default::default()
                },
                label: LabelTheme {
                    color: Some(p.text),
                    secondary_color: Some(p.text_secondary),
                },
                panel: PanelTheme {
                    border_width: 2.0,
                    background: Some(p.background),
                    border_color: Some(p.border),
                    shadow: 0.0, // No shadows — use borders
                    shadow_color: None,
                    glass_blur: 0.0, // No blur
                    ..Default::default()
                },
                list: ListTheme {
                    hover_background: Some(p.hover),
                    selected_background: Some(p.accent),
                    selected_text: Some(p.on_fill),
                    ..Default::default()
                },
                menu: MenuTheme {
                    border_width: 2.0,
                    shadow: 0.0,
                    shadow_color: Color::TRANSPARENT,
                    background: Some(p.background),
                    border_color: Some(p.border),
                    hover_background: Some(p.accent),
                    selected_background: Some(p.accent),
                    selected_text: Some(p.on_fill),
                    shortcut_color: Some(p.text_secondary),
                    selected_shortcut_color: Some(p.on_fill),
                    chevron_color: Some(p.text_secondary),
                    selected_chevron_color: Some(p.on_fill),
                    separator_color: Some(p.border),
                    section_color: Some(p.text_secondary),
                    ..Default::default()
                },
                menu_bar: MenuBarTheme {
                    border_width: 2.0,
                    background: Some(p.background),
                    border_color: Some(p.border),
                    title_color: Some(p.text),
                    active_background: Some(p.accent),
                    active_text: Some(p.on_fill),
                    hover_background: Some(p.hover),
                    ..Default::default()
                },
                select: SelectTheme {
                    ..Default::default()
                },
                scroll_view: ScrollViewTheme {
                    scrollbar_width: 10.0, // Wider for visibility
                    track_color: Some(p.track_bg),
                    thumb_color: Some(p.text_secondary),
                    thumb_hover_color: Some(p.text),
                    auto_hide: false, // Always show scrollbars
                    ..Default::default()
                },
                tabs: TabsTheme {
                    indicator_height: 3.0, // Thicker indicator
                    indicator_color: Some(p.accent),
                    active_text: Some(p.accent),
                    inactive_text: Some(p.text_secondary),
                    hover_background: Some(p.hover),
                    border_bottom: Some((2.0, p.border)),
                    ..Default::default()
                },
                toast: ToastTheme {
                    background: Some(p.background),
                    text_color: Some(p.text),
                    shadow: 0.0,
                    shadow_color: None,
                    border_width: BORDER_WIDTH,
                    ..Default::default()
                },
                toggle: ToggleTheme {
                    on_color: Some(p.accent),
                    off_color: Some(p.track_bg),
                    knob_color: Some(p.text),
                    on_knob_color: Some(p.on_fill),
                    track_border_width: 2.0,
                    off_border_color: Some(p.border),
                    on_border_color: Some(p.accent),
                    knob_shadow_softness: 0.0, // No shadows
                    knob_shadow_color: Color::TRANSPARENT,
                    knob_shadow_offset: [0.0, 0.0],
                    ..Default::default()
                },
                radio: RadioTheme {
                    border_width: 2.0,
                    unchecked_border: Some(p.border),
                    checked_border: Some(p.accent),
                    dot_color: Some(p.accent),
                    hover_color: Some(p.hover),
                    ..Default::default()
                },
                progress: ProgressTheme {
                    bar_height: 8.0, // Thicker bar
                    bar_radius: 4.0,
                    track_color: Some(p.track_bg),
                    fill_color: Some(p.accent),
                    spinner_color: Some(p.accent),
                    spinner_style: SpinnerStyle::Arc {
                        sweep: 0.75,
                        gradient: false,
                    }, // No gradient
                    ..Default::default()
                },
                split_view: SplitViewTheme {
                    divider_width: 6.0, // Wider divider for easier grabbing
                    divider_color: Some(p.border),
                    divider_hover_color: Some(p.accent),
                    divider_drag_color: Some(p.accent_pressed),
                    handle_color: Some(p.text),
                    ..Default::default()
                },
                table: TableTheme {
                    header_background: Some(p.hover),
                    header_text_color: Some(p.text),
                    border_color: Some(p.border),
                    border_width: BORDER_WIDTH,
                    striped: true,
                    resize_handle_color: Some(p.accent),
                    sort_indicator_color: Some(p.text),
                    ..Default::default()
                },
                icon_button: IconButtonMetrics::default(),
                widget_icons: None,
            },
        }
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.fields.widget_icons = Some(icons);
        self
    }
}

impl Theme for HighContrastTheme {
    super::delegate_theme_fields!(self.fields);

    fn selection_handles(&self) -> super::HandleTheme {
        super::HandleTheme {
            border_width: BORDER_WIDTH,
            border_color: Some(self.fields.colors.background),
            ..super::HandleTheme::teardrop()
        }
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme {
            zoom: 1.5,
            border_width: BORDER_WIDTH,
            border_color: Some(self.fields.colors.border),
            shadow_level: super::ShadowLevel::None,
            ..super::MagnifierTheme::bar(6.0)
        }
    }

    // These slots' trait defaults suit soft depth: thin rims, or none where
    // a shadow bounds the surface, and the dialog's shadow is a softness of
    // its own that `shadow_preset` doesn't reach. Here every surface is
    // bounded by a rim and casts nothing.

    fn dialog(&self) -> DialogTheme {
        DialogTheme {
            shadow: 0.0,
            border_width: BORDER_WIDTH,
            ..DialogTheme::default()
        }
    }

    /// A tooltip is the colour of the page beneath it, so its rim is all
    /// that bounds it.
    fn tooltip_theme(&self) -> TooltipTheme {
        TooltipTheme {
            border_width: BORDER_WIDTH,
            border_color: Some(self.fields.colors.border),
            ..TooltipTheme::default()
        }
    }

    fn popover_theme(&self) -> PopoverTheme {
        PopoverTheme {
            border_width: BORDER_WIDTH,
            border_color: Some(self.fields.colors.border),
            ..PopoverTheme::default()
        }
    }

    fn toolbar(&self) -> ToolbarTheme {
        ToolbarTheme {
            border_width: BORDER_WIDTH,
            separator_width: BORDER_WIDTH,
            ..ToolbarTheme::default()
        }
    }

    fn status_bar(&self) -> StatusBarTheme {
        StatusBarTheme {
            border_width: BORDER_WIDTH,
            ..StatusBarTheme::default()
        }
    }

    fn badge(&self) -> BadgeTheme {
        BadgeTheme {
            border_width: BORDER_WIDTH,
            chip_border_width: BORDER_WIDTH,
            ..BadgeTheme::default()
        }
    }

    // Platform abstractions tuned for accessibility
    fn interaction_feedback(&self) -> InteractionFeedback {
        InteractionFeedback::Tint // Clear visual feedback, no motion
    }

    fn control_shape(&self) -> ControlShape {
        ControlShape::Rounded { radius: 6.0 } // Standard rounded, not pill
    }

    fn elevation_style(&self) -> ElevationStyle {
        ElevationStyle::Flat // Borders only, no shadows
    }

    fn scroll_overscroll(&self) -> ScrollOverscroll {
        ScrollOverscroll::Clamp
    }

    /// Critically damped, fast transitions with zero bounce for accessibility.
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile::build(|m| {
            m.spring_duration = Duration::from_millis(150);
            m.spring_bounce = 0.0;
        })
    }

    fn shadow_preset(&self, _level: super::ShadowLevel) -> super::ShadowPreset {
        super::ShadowPreset::NONE // No shadows in high contrast mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast_ratio;

    /// WCAG AAA for text.
    const AAA: f32 = 7.0;

    fn both() -> [(&'static str, HighContrastTheme, &'static Palette); 2] {
        [
            ("light", HighContrastTheme::new(), &LIGHT),
            ("dark", HighContrastTheme::dark(), &DARK),
        ]
    }

    #[test]
    fn the_light_theme_is_black_on_white_and_the_dark_white_on_black() {
        let light = HighContrastTheme::new();
        assert_eq!(light.colors().background, Color::WHITE);
        assert_eq!(light.colors().text, Color::BLACK);
        assert_eq!(light.colors().primary, palette::ACCENT);

        let dark = HighContrastTheme::dark();
        assert_eq!(dark.colors().background, Color::BLACK);
        assert_eq!(dark.colors().text, Color::WHITE);
        assert_eq!(dark.colors().primary, palette::DARK_ACCENT);

        assert_eq!(
            HighContrastTheme::default().colors().background,
            Color::WHITE,
            "the default is the light theme"
        );
    }

    #[test]
    fn every_foreground_is_aaa_on_its_background() {
        for (scheme, _, p) in both() {
            for (role, foreground, background) in [
                ("text", p.text, p.background),
                ("secondary text", p.text_secondary, p.background),
                ("tertiary text", p.text_tertiary, p.background),
                ("accent", p.accent, p.background),
                ("hovered accent", p.accent_hover, p.background),
                ("pressed accent", p.accent_pressed, p.background),
                ("success", p.success, p.background),
                ("warning", p.warning, p.background),
                ("error", p.error, p.background),
                ("disabled text", p.disabled_text, p.background),
                ("border", p.border, p.background),
                ("a label on the accent", p.on_fill, p.accent),
                ("a label on the error fill", p.on_fill, p.error),
                ("a label on the hovered accent", p.on_fill, p.accent_hover),
                ("a label on the pressed accent", p.on_fill, p.accent_pressed),
                ("selected text", p.text, p.selection),
                ("text on a hovered row", p.text, p.hover),
                ("text on a pressed row", p.text, p.press),
                ("text on a striped row", p.text, p.row_stripe),
            ] {
                let ratio = contrast_ratio(foreground, background);
                assert!(ratio >= AAA, "{scheme}: {role} is {ratio:.2}:1, under 7:1");
            }
        }
    }

    /// Hover and press read as steps away from the page, in both schemes.
    #[test]
    fn the_accent_steps_away_from_the_background_as_it_is_hovered_and_pressed() {
        for (scheme, _, p) in both() {
            let rest = contrast_ratio(p.accent, p.background);
            let hover = contrast_ratio(p.accent_hover, p.background);
            let pressed = contrast_ratio(p.accent_pressed, p.background);
            assert!(
                rest < hover && hover < pressed,
                "{scheme}: {rest:.2} < {hover:.2} < {pressed:.2}"
            );
        }
    }

    #[test]
    fn no_transparency_in_either_palette() {
        for (scheme, _, p) in both() {
            for color in [
                p.accent,
                p.accent_hover,
                p.accent_pressed,
                p.on_fill,
                p.success,
                p.warning,
                p.error,
                p.text,
                p.text_secondary,
                p.text_tertiary,
                p.background,
                p.border,
                p.selection,
                p.hover,
                p.press,
                p.disabled_bg,
                p.disabled_text,
                p.track_bg,
                p.row_stripe,
            ] {
                assert_eq!(color.alpha(), 1.0, "{scheme}: {color:?} is not opaque");
            }
        }
    }

    /// The dark theme is the light one in other colours: no metric differs.
    #[test]
    fn the_schemes_differ_only_in_colour() {
        let (light, dark) = (HighContrastTheme::new(), HighContrastTheme::dark());
        assert_eq!(light.spacing(), dark.spacing());
        assert_eq!(light.radii(), dark.radii());
        assert_eq!(light.focus_ring().width, dark.focus_ring().width);
        assert_eq!(light.button().border_width, dark.button().border_width);
        assert_eq!(light.slider().track_height, dark.slider().track_height);
        assert_eq!(
            light.scroll_view().scrollbar_width,
            dark.scroll_view().scrollbar_width
        );
    }

    #[test]
    fn no_glass_or_blur() {
        for (scheme, theme, _) in both() {
            assert_eq!(theme.panel().glass_blur, 0.0, "{scheme}");
            assert_eq!(theme.panel().shadow, 0.0, "{scheme}");
            let thumb = &theme.slider().thumb;
            for state in [
                Some(&thumb.idle),
                thumb.hover.as_ref(),
                thumb.pressed.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                assert!(
                    matches!(state.material, ThumbMaterial::Solid),
                    "{scheme}: the slider thumb is solid in every state"
                );
            }
        }
    }

    #[test]
    fn thick_borders() {
        for (scheme, theme, _) in both() {
            let tabs_bottom = theme
                .tabs()
                .border_bottom
                .expect("High contrast tabs must have a bottom border");
            for (slot, width) in [
                ("button", theme.button().border_width),
                ("text input", theme.text_input().border_width),
                ("checkbox", theme.checkbox().border_width),
                ("panel", theme.panel().border_width),
                ("menu", theme.menu().border_width),
                ("toast", theme.toast().border_width),
                ("table", theme.table().border_width),
                ("tabs", tabs_bottom.0),
                ("dialog", theme.dialog().border_width),
                ("tooltip", theme.tooltip_theme().border_width),
                ("popover", theme.popover_theme().border_width),
                ("toolbar", theme.toolbar().border_width),
                ("toolbar separator", theme.toolbar().separator_width),
                ("status bar", theme.status_bar().border_width),
                ("badge", theme.badge().border_width),
                ("chip", theme.badge().chip_border_width),
            ] {
                assert!(
                    width >= 2.0,
                    "{scheme}: {slot} borders must be ≥ 2px, not {width}"
                );
            }
        }
    }

    /// A tooltip and a popover are the colour of the page, so each is rimmed
    /// in its own scheme's border colour.
    #[test]
    fn floating_surfaces_are_rimmed_in_their_scheme() {
        for (scheme, theme, p) in both() {
            assert_eq!(
                theme.tooltip_theme().border_color,
                Some(p.border),
                "{scheme}"
            );
            assert_eq!(
                theme.popover_theme().border_color,
                Some(p.border),
                "{scheme}"
            );
        }
    }

    /// The surfaces that carry their own shadow softness rather than a
    /// `ShadowLevel` cast none.
    #[test]
    fn no_surface_casts_a_shadow() {
        for (scheme, theme, _) in both() {
            for (slot, softness) in [
                ("dialog", theme.dialog().shadow),
                ("panel", theme.panel().shadow),
                ("menu", theme.menu().shadow),
                ("toast", theme.toast().shadow),
            ] {
                assert_eq!(softness, 0.0, "{scheme}: the {slot} casts no shadow");
            }
        }
    }

    #[test]
    fn bold_focus_ring() {
        for (scheme, theme, p) in both() {
            let ring = theme.focus_ring();
            assert!(ring.width >= 3.0, "{scheme}: focus ring must be ≥ 3px");
            assert!(
                !ring.keyboard_only,
                "{scheme}: focus ring should always show in high contrast"
            );
            assert_eq!(ring.color, p.accent, "{scheme}: an opaque accent ring");
        }
    }

    #[test]
    fn elevation_is_flat() {
        for (scheme, theme, _) in both() {
            assert_eq!(theme.elevation_style(), ElevationStyle::Flat, "{scheme}");
        }
    }

    #[test]
    fn scrollbars_always_visible() {
        for (scheme, theme, _) in both() {
            assert!(
                !theme.scroll_view().auto_hide,
                "{scheme}: scrollbars must always be visible"
            );
        }
    }

    #[test]
    fn shadow_presets_all_none() {
        use crate::{ShadowLevel, ShadowPreset};
        for (scheme, theme, _) in both() {
            for level in [
                ShadowLevel::None,
                ShadowLevel::Xs,
                ShadowLevel::Sm,
                ShadowLevel::Md,
                ShadowLevel::Lg,
                ShadowLevel::Xl,
            ] {
                let preset = theme.shadow_preset(level);
                assert_eq!(
                    preset.softness, 0.0,
                    "{scheme}: high contrast must have no shadows at {level:?}"
                );
                assert_eq!(preset.color, ShadowPreset::NONE.color);
            }
        }
    }

    #[test]
    fn interactive_tracks_meet_wcag_non_text_contrast() {
        const NON_TEXT: f32 = 3.0;
        for (scheme, theme, p) in both() {
            let slider = theme.slider();
            let slider_track = slider.track_background.expect("slider track");
            let slider_fill = slider.track_fill.expect("slider fill");
            assert!(
                contrast_ratio(slider_track, p.background) >= NON_TEXT,
                "{scheme}: slider track vs page is {:.2}:1, under 3:1",
                contrast_ratio(slider_track, p.background)
            );
            assert!(
                contrast_ratio(slider_track, slider_fill) >= NON_TEXT,
                "{scheme}: slider track vs fill is {:.2}:1, under 3:1",
                contrast_ratio(slider_track, slider_fill)
            );

            let toggle = theme.toggle();
            let toggle_off = toggle.off_color.expect("toggle off");
            let toggle_on = toggle.on_color.expect("toggle on");
            let toggle_knob = toggle.knob_color.expect("toggle knob");
            let toggle_on_knob = toggle.on_knob_color.expect("toggle on knob");
            assert!(
                contrast_ratio(toggle_off, p.background) >= NON_TEXT,
                "{scheme}: toggle off track vs page is {:.2}:1, under 3:1",
                contrast_ratio(toggle_off, p.background)
            );
            assert!(
                contrast_ratio(toggle_knob, toggle_off) >= NON_TEXT,
                "{scheme}: toggle off knob vs track is {:.2}:1, under 3:1",
                contrast_ratio(toggle_knob, toggle_off)
            );
            assert!(
                contrast_ratio(toggle_on_knob, toggle_on) >= AAA,
                "{scheme}: toggle on knob vs track is {:.2}:1, under 7:1",
                contrast_ratio(toggle_on_knob, toggle_on)
            );

            let progress = theme.progress();
            let prog_track = progress.track_color.expect("progress track");
            let prog_fill = progress.fill_color.expect("progress fill");
            assert!(
                contrast_ratio(prog_track, p.background) >= NON_TEXT,
                "{scheme}: progress track vs page is {:.2}:1, under 3:1",
                contrast_ratio(prog_track, p.background)
            );
            assert!(
                contrast_ratio(prog_track, prog_fill) >= NON_TEXT,
                "{scheme}: progress track vs fill is {:.2}:1, under 3:1",
                contrast_ratio(prog_track, prog_fill)
            );

            let scroll = theme.scroll_view();
            let scroll_track = scroll.track_color.expect("scroll track");
            let scroll_thumb = scroll.thumb_color.expect("scroll thumb");
            assert!(
                contrast_ratio(scroll_track, p.background) >= NON_TEXT,
                "{scheme}: scrollbar track vs page is {:.2}:1, under 3:1",
                contrast_ratio(scroll_track, p.background)
            );
            assert!(
                contrast_ratio(scroll_thumb, scroll_track) >= NON_TEXT,
                "{scheme}: scrollbar thumb vs track is {:.2}:1, under 3:1",
                contrast_ratio(scroll_thumb, scroll_track)
            );
        }
    }
}
