//! Obsidian Theme - Dark mode with vibrancy and depth.
//!
//! A dark theme featuring elevated accent colors for visibility,
//! subtle vibrancy effects, and strong shadow depth cues.
//!
//! # Color Palette
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #0A74E6 | Primary accent (elevated blue) |
//! | Success | #30D158 | Success states (elevated green) |
//! | Warning | #FF9F0A | Warning states (elevated orange) |
//! | Error | #FF453A | Error states (elevated red) |
//! | Text Primary | #FFFFFF | Primary text |
//! | Text Secondary | #98989D | Secondary text |
//! | Background | #121214 | App background |
//! | Surface | #1C1C1E | Cards, panels |

use std::time::Duration;

use lumina::Color;

use super::{
    ButtonOrder, ButtonTheme, CheckboxTheme, ControlShape, DialogTheme, FocusRingTheme,
    IconButtonMetrics, InteractionStates, LabelTheme, ListTheme, MenuBarTheme, MenuTheme,
    MotionProfile, PanelTheme, PopoverTheme, ProgressTheme, RadioTheme, RadiusScale,
    ScrollOverscroll, ScrollViewTheme, SelectTheme, SeparatorStyle, ShadowLevel, SliderTheme,
    SpacingScale, SplitViewTheme, StatusBarTheme, TableTheme, TabsTheme, TextFieldVariant,
    TextInputTheme, Theme, ThemeColors, ThemeTiming, ThumbMaterial, ThumbVisuals, ToastTheme,
    ToggleTheme, ToolbarTheme, TooltipTheme,
};

/// Obsidian theme color palette.
///
/// Colors are elevated (brighter) compared to the Frosted palette for
/// legibility against dark backgrounds.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent colors — WCAG AA dark-mode blue (>= 4.5:1 with white text)
    pub const ACCENT: Color = Color::hex(0x0A74E6);
    pub const ACCENT_HOVER: Color = Color::hex(0x1680F2);
    pub const ACCENT_PRESSED: Color = Color::hex(0x0868D1);

    // Semantic colors — elevated for dark mode
    pub const SUCCESS: Color = Color::hex(0x30D158);
    pub const WARNING: Color = Color::hex(0xFF9F0A);
    pub const ERROR: Color = Color::hex(0xFF453A);
    pub const INFO: Color = Color::hex(0x64D2FF);

    // Text colors
    pub const TEXT_PRIMARY: Color = Color::WHITE;
    pub const TEXT_SECONDARY: Color = Color::hex(0x98989D);
    pub const TEXT_TERTIARY: Color = Color::hex(0x68686C);

    // Backgrounds — soft dark gray, not pure black
    pub const BACKGROUND: Color = Color::hex(0x121214);
    pub const SURFACE: Color = Color::hex(0x1C1C1E);
    pub const SURFACE_ELEVATED: Color = Color::hex(0x2C2C2E);

    // Borders (white-based for dark mode)
    pub const BORDER: Color = Color::WHITE.with_alpha(0.15);
    pub const BORDER_FOCUSED: Color = ACCENT;
    pub const DIVIDER: Color = Color::hex(0x38383A);

    // Focus — accent @ 80% alpha (>= 3.0:1 non-text contrast over dark surface)
    pub const FOCUS_RING: Color = Color::hex(0x0A74E6).with_alpha(0.80);

    // Selection — accent @ 30% alpha
    pub const SELECTION: Color = Color::hex(0x0A74E6).with_alpha(0.30);
    pub const SELECTION_INACTIVE: Color = Color::WHITE.with_alpha(0.1);

    // Overlays (white-based for dark mode)
    pub const HOVER_OVERLAY: Color = Color::WHITE.with_alpha(0.05);
    pub const PRESS_OVERLAY: Color = Color::WHITE.with_alpha(0.1);

    // Disabled — DISABLED_BG must differ from SURFACE_ELEVATED so disabled
    // buttons remain visible on panels.
    pub const DISABLED_BG: Color = Color::hex(0x333335);
    pub const DISABLED_TEXT: Color = Color::hex(0x68686C);
}

/// Obsidian theme - Dark mode with vibrancy and depth.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::ObsidianTheme;
///
/// let theme = ObsidianTheme::new();
/// let btn = button("Save").theme(&theme).build();
/// ```
#[derive(Debug, Clone)]
pub struct ObsidianTheme {
    fields: super::ThemeFields,
}

impl Default for ObsidianTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl ObsidianTheme {
    /// Creates a new Obsidian theme.
    pub fn new() -> Self {
        Self {
            fields: super::ThemeFields {
                colors: ThemeColors {
                    primary: palette::ACCENT,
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
                    focus_ring: palette::FOCUS_RING,
                    selection: palette::SELECTION,
                    hover_overlay: palette::HOVER_OVERLAY,
                    press_overlay: palette::PRESS_OVERLAY,
                    row_stripe: Color::srgba(1.0, 1.0, 1.0, 0.02),
                },
                spacing: SpacingScale::default(),
                radii: RadiusScale::default(),
                timing: ThemeTiming::default(),
                focus_ring: FocusRingTheme {
                    color: palette::FOCUS_RING,
                    danger_color: palette::ERROR.with_alpha(0.5),
                    ..Default::default()
                },
                button: ButtonTheme {
                    primary_background: Some(palette::ACCENT),
                    primary_hover: Some(palette::ACCENT_HOVER),
                    primary_pressed: Some(palette::ACCENT_PRESSED),
                    primary_text: Some(Color::WHITE),
                    secondary_background: Some(Color::WHITE.with_alpha(0.07)),
                    secondary_text: Some(palette::ACCENT),
                    secondary_border: Some((1.0, palette::BORDER)),
                    ghost_hover_background: Some(palette::HOVER_OVERLAY),
                    disabled_background: Some(palette::DISABLED_BG),
                    disabled_text: Some(palette::DISABLED_TEXT),
                    ..Default::default()
                },
                text_input: TextInputTheme {
                    // One step above card surface (#1C1C1E) so fields lift cleanly
                    background: Some(Color::hex(0x262629)),
                    border_color: Some(palette::BORDER),
                    focus_border_color: Some(palette::ACCENT),
                    text_color: Some(palette::TEXT_PRIMARY),
                    placeholder_color: Some(palette::TEXT_TERTIARY),
                    selection_color: Some(palette::SELECTION),
                    cursor_color: Some(palette::ACCENT),
                    ..Default::default()
                },
                checkbox: CheckboxTheme {
                    unchecked_background: Some(palette::SURFACE),
                    unchecked_border: Some(palette::TEXT_SECONDARY),
                    checked_background: Some(palette::ACCENT),
                    check_color: Some(Color::WHITE),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    ..Default::default()
                },
                slider: SliderTheme {
                    track_height: 4.0,
                    track_radius: 2.0,
                    track_background: Some(Color::srgba(1.0, 1.0, 1.0, 0.1)),
                    track_fill: Some(palette::ACCENT),
                    thumb: InteractionStates {
                        idle: ThumbVisuals {
                            size: 20.0,
                            color: Color::WHITE,
                            border_width: 0.5,
                            border_color: Color::srgba(0.0, 0.0, 0.0, 0.2),
                            shadow_softness: 4.0,
                            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.3),
                            shadow_offset: [0.0, 1.0],
                            material: ThumbMaterial::Solid,
                        },
                        hover: None,
                        pressed: Some(ThumbVisuals {
                            size: 26.0,
                            color: Color::TRANSPARENT,
                            border_width: 0.5,
                            border_color: Color::srgba(1.0, 1.0, 1.0, 0.15),
                            shadow_softness: 6.0,
                            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.4),
                            shadow_offset: [0.0, 2.0],
                            material: ThumbMaterial::Glass {
                                blur_radius: 10.0,
                                tint: Color::srgba(1.0, 1.0, 1.0, 0.15),
                            },
                        }),
                        disabled: Some(ThumbVisuals {
                            size: 20.0,
                            color: Color::hex(0x4C4C4E),
                            border_width: 0.5,
                            border_color: Color::srgba(1.0, 1.0, 1.0, 0.06),
                            shadow_softness: 2.0,
                            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.15),
                            shadow_offset: [0.0, 0.5],
                            material: ThumbMaterial::Solid,
                        }),
                        focused: None,
                    },
                    ..Default::default()
                },
                label: LabelTheme {
                    color: Some(palette::TEXT_PRIMARY),
                    secondary_color: Some(palette::TEXT_SECONDARY),
                },
                panel: PanelTheme {
                    background: Some(Color::hex(0x222225).with_alpha(0.88)),
                    content_background: Some(palette::SURFACE),
                    border_color: Some(palette::BORDER),
                    shadow_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.3)),
                    glass_blur: 12.0,
                    ..Default::default()
                },
                list: ListTheme {
                    item_radius: 6.0,
                    highlight_inset: 4.0,
                    hover_background: Some(palette::HOVER_OVERLAY),
                    selected_background: Some(palette::ACCENT),
                    selected_text: Some(Color::WHITE),
                    ..Default::default()
                },
                menu: MenuTheme {
                    shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.35),
                    background: Some(palette::SURFACE_ELEVATED),
                    border_color: Some(palette::BORDER),
                    hover_background: Some(palette::ACCENT),
                    selected_background: Some(palette::ACCENT),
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
                    background: Some(Color::hex(0x1E1E21).with_alpha(0.92)),
                    border_color: Some(palette::BORDER),
                    title_color: Some(palette::TEXT_PRIMARY),
                    active_background: Some(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                    active_text: Some(palette::TEXT_PRIMARY),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    ..Default::default()
                },
                select: SelectTheme {
                    ..Default::default()
                },
                scroll_view: ScrollViewTheme {
                    track_color: Some(Color::TRANSPARENT),
                    // Lighter scrollbar for dark backgrounds
                    thumb_color: Some(Color::srgba(1.0, 1.0, 1.0, 0.3)),
                    thumb_hover_color: Some(Color::srgba(1.0, 1.0, 1.0, 0.5)),
                    ..Default::default()
                },
                tabs: TabsTheme {
                    indicator_color: Some(palette::ACCENT),
                    active_text: Some(palette::ACCENT),
                    inactive_text: Some(palette::TEXT_SECONDARY),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    border_bottom: Some((1.0, palette::BORDER)),
                    ..Default::default()
                },
                toast: ToastTheme {
                    background: Some(palette::SURFACE_ELEVATED),
                    text_color: Some(palette::TEXT_PRIMARY),
                    shadow_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.4)),
                    ..Default::default()
                },
                toggle: ToggleTheme {
                    on_color: Some(palette::ACCENT),
                    off_color: Some(Color::WHITE.with_alpha(0.10)),
                    knob_color: Some(Color::WHITE),
                    track_border_width: 1.0,
                    off_border_color: Some(Color::WHITE.with_alpha(0.20)),
                    ..Default::default()
                },
                radio: RadioTheme {
                    unchecked_border: Some(Color::srgba(1.0, 1.0, 1.0, 0.25)),
                    checked_border: Some(palette::ACCENT),
                    dot_color: Some(palette::ACCENT),
                    ..Default::default()
                },
                progress: ProgressTheme {
                    track_color: Some(Color::srgba(1.0, 1.0, 1.0, 0.10)),
                    fill_color: Some(palette::ACCENT),
                    spinner_color: Some(palette::ACCENT),
                    ..Default::default()
                },
                split_view: SplitViewTheme {
                    divider_color: Some(palette::DIVIDER),
                    divider_hover_color: Some(palette::ACCENT.with_alpha(0.3)),
                    divider_drag_color: Some(palette::ACCENT),
                    handle_color: Some(palette::TEXT_TERTIARY),
                    ..Default::default()
                },
                table: TableTheme {
                    header_background: Some(palette::SURFACE),
                    header_text_color: Some(palette::TEXT_SECONDARY),
                    border_color: Some(palette::DIVIDER),
                    resize_handle_color: Some(palette::ACCENT.with_alpha(0.4)),
                    sort_indicator_color: Some(palette::TEXT_SECONDARY),
                    ..Default::default()
                },
                icon_button: IconButtonMetrics {
                    hover_opacity: 0.10, // Slightly brighter on dark backgrounds
                    ..Default::default()
                },
                widget_icons: None,
            },
        }
    }

    /// Creates an Obsidian theme with custom accent color.
    pub fn with_accent(accent: Color) -> Self {
        let mut theme = Self::new();
        theme.fields.apply_accent(accent, true);
        theme
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.fields.widget_icons = Some(icons);
        self
    }
}

impl Theme for ObsidianTheme {
    super::delegate_theme_fields!(self.fields);

    fn selection_handles(&self) -> super::HandleTheme {
        super::HandleTheme::lollipop()
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme::round()
    }

    fn dialog(&self) -> DialogTheme {
        DialogTheme {
            corner_radius: 14.0,
            background: Some(palette::SURFACE_ELEVATED),
            border_color: Some(palette::BORDER),
            border_width: 1.0,
            shadow: 20.0,
            ..DialogTheme::default()
        }
    }

    fn popover_theme(&self) -> PopoverTheme {
        PopoverTheme {
            background: Some(palette::SURFACE_ELEVATED),
            border_width: 1.0,
            border_color: Some(palette::BORDER),
            corner_radius: 10.0,
            shadow_level: ShadowLevel::Md,
            padding: 10.0,
            ..PopoverTheme::default()
        }
    }

    fn tooltip_theme(&self) -> TooltipTheme {
        TooltipTheme {
            background: Some(palette::SURFACE_ELEVATED),
            text_color: Some(palette::TEXT_PRIMARY),
            corner_radius: 6.0,
            shadow_level: ShadowLevel::Md,
            border_width: 1.0,
            border_color: Some(palette::BORDER),
            ..TooltipTheme::default()
        }
    }

    fn toolbar(&self) -> ToolbarTheme {
        ToolbarTheme {
            background: Some(palette::SURFACE),
            border_width: 1.0,
            border_color: Some(palette::DIVIDER),
            item_radius: 6.0,
            ..ToolbarTheme::default()
        }
    }

    fn status_bar(&self) -> StatusBarTheme {
        StatusBarTheme {
            background: Some(palette::SURFACE),
            border_width: 1.0,
            border_color: Some(palette::DIVIDER),
            text_color: Some(palette::TEXT_SECONDARY),
            ..StatusBarTheme::default()
        }
    }

    /// Continuous-curvature superellipse corners paired with Frosted.
    fn control_shape(&self) -> ControlShape {
        ControlShape::Squircle {
            radius: self.fields.radii.lg,
        }
    }

    fn scroll_overscroll(&self) -> ScrollOverscroll {
        ScrollOverscroll::Bounce
    }

    fn button_order(&self) -> ButtonOrder {
        ButtonOrder::ConfirmTrailing
    }

    fn separator_style(&self) -> SeparatorStyle {
        SeparatorStyle::Inset { leading: 12.0 }
    }

    fn text_field_variant(&self) -> TextFieldVariant {
        TextFieldVariant::Outlined
    }

    /// Crisp, lightly buoyant spring shared by the Frosted/Obsidian pair.
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile::build(|m| {
            m.spring_duration = Duration::from_millis(260);
            m.spring_bounce = 0.08;
        })
    }

    fn shadow_preset(&self, level: super::ShadowLevel) -> super::ShadowPreset {
        use super::{ShadowLevel, ShadowPreset};
        match level {
            ShadowLevel::None => ShadowPreset::NONE,
            ShadowLevel::Xs => ShadowPreset {
                softness: 2.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.15),
                offset: [0.0, 0.5],
            },
            ShadowLevel::Sm => ShadowPreset {
                softness: 4.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.30),
                offset: [0.0, 1.0],
            },
            ShadowLevel::Md => ShadowPreset {
                softness: 8.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.35),
                offset: [0.0, 2.0],
            },
            ShadowLevel::Lg => ShadowPreset {
                softness: 12.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.35),
                offset: [0.0, 4.0],
            },
            ShadowLevel::Xl => ShadowPreset {
                softness: 16.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.45),
                offset: [0.0, 5.0],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obsidian_theme_creates() {
        let theme = ObsidianTheme::new();
        assert_eq!(
            theme.colors().primary.linear_r(),
            palette::ACCENT.linear_r()
        );
    }

    #[test]
    fn obsidian_theme_with_accent() {
        let purple = Color::srgb(0.5, 0.0, 0.5);
        let theme = ObsidianTheme::with_accent(purple);
        assert_eq!(theme.colors().primary.linear_r(), purple.linear_r());
    }

    #[test]
    fn with_accent_propagates_to_all_accent_fields() {
        let accent = Color::srgb(0.5, 0.0, 0.5);
        let theme = ObsidianTheme::with_accent(accent);

        // Colors
        assert_eq!(theme.colors().primary.linear_r(), accent.linear_r());
        assert_eq!(theme.colors().focus_ring.linear_r(), accent.linear_r());
        assert_eq!(theme.colors().selection.linear_r(), accent.linear_r());

        // Tabs
        assert_eq!(
            theme.tabs().indicator_color.unwrap().linear_r(),
            accent.linear_r()
        );
        assert_eq!(
            theme.tabs().active_text.unwrap().linear_r(),
            accent.linear_r()
        );

        // Menu
        assert_eq!(
            theme.menu().hover_background.unwrap().linear_r(),
            accent.linear_r()
        );
        assert_eq!(
            theme.menu().selected_background.unwrap().linear_r(),
            accent.linear_r()
        );

        // Button hover is lightened for dark theme, pressed is darkened
        let hover = theme.button().primary_hover.unwrap();
        let pressed = theme.button().primary_pressed.unwrap();
        assert!(
            hover.linear_r() > accent.linear_r(),
            "Hover should be lightened for dark theme"
        );
        assert!(
            pressed.linear_r() < accent.linear_r(),
            "Pressed should be darkened"
        );
    }

    #[test]
    fn obsidian_theme_implements_trait() {
        let theme = ObsidianTheme::new();
        let _: &dyn Theme = &theme;
    }

    #[test]
    fn obsidian_is_dark_theme() {
        let theme = ObsidianTheme::new();
        // Background should be very dark (near black)
        let bg = theme.colors().background;
        assert!(
            bg.luminance() < 0.1,
            "Dark theme background should have low luminance"
        );

        // Text should be very light (near white)
        let text = theme.colors().text;
        assert!(
            text.luminance() > 0.9,
            "Dark theme text should have high luminance"
        );
    }

    #[test]
    fn obsidian_has_good_contrast() {
        let theme = ObsidianTheme::new();
        let text = theme.colors().text;
        let bg = theme.colors().background;

        let text_lum = text.luminance();
        let bg_lum = bg.luminance();

        // Contrast ratio = (L1 + 0.05) / (L2 + 0.05) where L1 > L2
        let contrast = (text_lum + 0.05) / (bg_lum + 0.05);

        // WCAG AA requires 4.5:1 for normal text
        assert!(
            contrast > 4.5,
            "Contrast ratio {} should be > 4.5",
            contrast
        );
    }

    #[test]
    fn obsidian_meets_wcag_aa_contrast_defaults() {
        use crate::theme::contrast_ratio;

        let theme = ObsidianTheme::new();
        let c = theme.colors();
        assert!(contrast_ratio(c.text, c.background) >= 4.5);
        assert!(contrast_ratio(c.text, c.surface) >= 4.5);
        assert!(contrast_ratio(c.text_secondary, c.surface) >= 4.5);
        assert!(contrast_ratio(c.text_tertiary, c.surface) >= 3.0);
        assert!(
            contrast_ratio(
                theme.button().primary_text.unwrap(),
                theme.button().primary_background.unwrap(),
            ) >= 4.5
        );
        assert!(
            contrast_ratio(
                theme.list().selected_text.unwrap(),
                theme.list().selected_background.unwrap(),
            ) >= 4.5
        );
        assert!(contrast_ratio(theme.focus_ring().color, c.surface) >= 3.0);
    }

    /// Regression test: Obsidian's input, panel, and menu bar surfaces must
    /// sit above the page background (never double-linearized to near-black).
    #[test]
    fn obsidian_surfaces_stay_above_background_and_share_frosted_personality() {
        let theme = ObsidianTheme::new();
        let frosted = crate::theme::FrostedTheme::new();
        let bg = theme.colors().background.luminance();
        let surf = theme.colors().surface.luminance();

        let input_bg = theme.text_input().background.expect("input bg");
        assert!(
            input_bg.luminance() > surf,
            "input background ({input_bg:?}) should sit above surface"
        );
        let panel_bg = theme.panel().background.expect("panel bg");
        assert!(
            panel_bg.luminance() > bg,
            "panel background ({panel_bg:?}) should sit above page background"
        );
        let bar_bg = theme.menu_bar().background.expect("menu bar bg");
        assert!(
            bar_bg.luminance() > bg,
            "menu bar background ({bar_bg:?}) should sit above page background"
        );
        assert_eq!(theme.menu().background, Some(palette::SURFACE_ELEVATED));
        assert!(theme.tooltip_theme().border_width >= 1.0);
        assert_eq!(theme.control_shape(), frosted.control_shape());
        assert_eq!(theme.motion_profile(), frosted.motion_profile());
    }
}
