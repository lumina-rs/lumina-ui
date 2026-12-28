//! Frosted Theme - Light mode with glassmorphism.
//!
//! A light theme featuring frosted glass effects, subtle shadows,
//! and a warm neutral palette designed for legibility and clarity.
//!
//! # Color Palette
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #0066D6 | Primary accent (blue) |
//! | Success | #197A32 | Success states (green) |
//! | Warning | #9C5A00 | Warning states (amber) |
//! | Error | #C8231A | Error states (red) |
//! | Text Primary | #1D1D1F | Primary text |
//! | Text Secondary | #6E6E73 | Secondary text |
//! | Background | #E4E4E7 | App background |
//! | Surface | #F2F2F7 | Cards, panels |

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

/// Frosted theme color palette.
///
/// A balanced light-mode palette with strong text contrast and subtle
/// interactive overlays.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent colors — WCAG AA both with white text (>= 5.4:1) and on light surfaces (>= 4.5:1)
    pub const ACCENT: Color = Color::hex(0x0066D6);
    pub const ACCENT_HOVER: Color = Color::hex(0x005CC4);
    pub const ACCENT_PRESSED: Color = Color::hex(0x004FA8);

    // Semantic colors — WCAG AA (>= 4.5:1) on light surfaces
    pub const SUCCESS: Color = Color::hex(0x197A32);
    pub const WARNING: Color = Color::hex(0x9C5A00);
    pub const ERROR: Color = Color::hex(0xC8231A);
    pub const INFO: Color = Color::hex(0x5AC8FA);

    // Text colors
    pub const TEXT_PRIMARY: Color = Color::hex(0x1D1D1F);
    pub const TEXT_SECONDARY: Color = Color::hex(0x6E6E73);
    pub const TEXT_TERTIARY: Color = Color::hex(0x8A8A8F);

    // Backgrounds — gray page so white cards pop
    pub const BACKGROUND: Color = Color::hex(0xE4E4E7);
    pub const SURFACE: Color = Color::hex(0xF2F2F7);
    pub const SURFACE_ELEVATED: Color = Color::WHITE;

    // Borders
    pub const BORDER: Color = Color::BLACK.with_alpha(0.18);
    pub const BORDER_FOCUSED: Color = ACCENT;
    pub const DIVIDER: Color = Color::BLACK.with_alpha(0.12);

    // Focus — accent @ 90% alpha (>= 3.0:1 non-text contrast over light surface)
    pub const FOCUS_RING: Color = Color::hex(0x0066D6).with_alpha(0.90);

    // Selection — accent @ 25% alpha
    pub const SELECTION: Color = Color::hex(0x0066D6).with_alpha(0.25);
    pub const SELECTION_INACTIVE: Color = Color::BLACK.with_alpha(0.1);

    // Overlays
    pub const HOVER_OVERLAY: Color = Color::BLACK.with_alpha(0.04);
    pub const PRESS_OVERLAY: Color = Color::BLACK.with_alpha(0.08);

    // Disabled
    pub const DISABLED_BG: Color = Color::hex(0xE8E8E8);
    pub const DISABLED_TEXT: Color = Color::hex(0x7C7C80);
}

/// Frosted theme - Light mode with glassmorphism.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::FrostedTheme;
///
/// let theme = FrostedTheme::new();
/// let btn = button("Save").build_with_theme(&theme);
/// ```
#[derive(Debug, Clone)]
pub struct FrostedTheme {
    fields: super::ThemeFields,
}

impl Default for FrostedTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl FrostedTheme {
    /// Creates a new Frosted theme.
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
                    row_stripe: Color::srgba(0.0, 0.0, 0.0, 0.02),
                },
                spacing: SpacingScale::default(),
                radii: RadiusScale::default(),
                timing: ThemeTiming::default(),
                focus_ring: FocusRingTheme {
                    color: palette::FOCUS_RING,
                    danger_color: palette::ERROR.with_alpha(0.4),
                    ..Default::default()
                },
                button: ButtonTheme {
                    primary_background: Some(palette::ACCENT),
                    primary_hover: Some(palette::ACCENT_HOVER),
                    primary_pressed: Some(palette::ACCENT_PRESSED),
                    primary_text: Some(Color::WHITE),
                    secondary_background: Some(palette::ACCENT.with_alpha(0.05)),
                    secondary_text: Some(palette::ACCENT),
                    ghost_hover_background: Some(palette::HOVER_OVERLAY),
                    disabled_background: Some(palette::DISABLED_BG),
                    disabled_text: Some(palette::DISABLED_TEXT),
                    ..Default::default()
                },
                text_input: TextInputTheme {
                    background: Some(Color::WHITE),
                    border_color: Some(palette::BORDER),
                    focus_border_color: Some(palette::ACCENT),
                    text_color: Some(palette::TEXT_PRIMARY),
                    placeholder_color: Some(palette::TEXT_TERTIARY),
                    selection_color: Some(palette::SELECTION),
                    cursor_color: Some(palette::ACCENT),
                    ..Default::default()
                },
                checkbox: CheckboxTheme {
                    unchecked_background: Some(Color::WHITE),
                    unchecked_border: Some(palette::TEXT_SECONDARY),
                    checked_background: Some(palette::ACCENT),
                    check_color: Some(Color::WHITE),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    ..Default::default()
                },
                slider: SliderTheme {
                    track_height: 4.0,
                    track_radius: 2.0,
                    track_background: Some(Color::srgba(0.0, 0.0, 0.0, 0.1)),
                    track_fill: Some(palette::ACCENT),
                    thumb: InteractionStates {
                        idle: ThumbVisuals {
                            size: 20.0,
                            color: Color::WHITE,
                            border_width: 0.5,
                            border_color: Color::srgba(0.0, 0.0, 0.0, 0.12),
                            shadow_softness: 4.0,
                            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.15),
                            shadow_offset: [0.0, 1.0],
                            material: ThumbMaterial::Solid,
                        },
                        hover: None, // Same as idle
                        pressed: Some(ThumbVisuals {
                            size: 26.0,
                            color: Color::TRANSPARENT,
                            border_width: 0.5,
                            border_color: Color::srgba(0.0, 0.0, 0.0, 0.1),
                            shadow_softness: 6.0,
                            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.2),
                            shadow_offset: [0.0, 2.0],
                            material: ThumbMaterial::Glass {
                                blur_radius: 10.0,
                                tint: Color::srgba(1.0, 1.0, 1.0, 0.35),
                            },
                        }),
                        disabled: Some(ThumbVisuals {
                            size: 20.0,
                            color: Color::hex(0xD8D8D8),
                            border_width: 0.5,
                            border_color: Color::srgba(0.0, 0.0, 0.0, 0.06),
                            shadow_softness: 2.0,
                            shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.08),
                            shadow_offset: [0.0, 0.5],
                            material: ThumbMaterial::Solid,
                        }),
                        focused: None, // Same as idle
                    },
                    ..Default::default()
                },
                label: LabelTheme {
                    color: Some(palette::TEXT_PRIMARY),
                    secondary_color: Some(palette::TEXT_SECONDARY),
                },
                panel: PanelTheme {
                    background: Some(Color::WHITE.with_alpha(0.76)),
                    content_background: Some(palette::SURFACE),
                    border_color: Some(palette::BORDER),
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
                    background: Some(Color::hex(0xF5F5FA).with_alpha(0.90)),
                    border_color: Some(palette::BORDER),
                    title_color: Some(palette::TEXT_PRIMARY),
                    active_background: Some(Color::srgba(0.0, 0.0, 0.0, 0.1)),
                    active_text: Some(palette::TEXT_PRIMARY),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    ..Default::default()
                },
                select: SelectTheme {
                    ..Default::default()
                },
                scroll_view: ScrollViewTheme {
                    track_color: Some(Color::TRANSPARENT),
                    thumb_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.3)),
                    thumb_hover_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.5)),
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
                    shadow_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.15)),
                    ..Default::default()
                },
                toggle: ToggleTheme {
                    on_color: Some(palette::ACCENT),
                    off_color: Some(Color::BLACK.with_alpha(0.06)),
                    knob_color: Some(Color::WHITE),
                    track_border_width: 1.0,
                    off_border_color: Some(Color::BLACK.with_alpha(0.20)),
                    ..Default::default()
                },
                radio: RadioTheme {
                    unchecked_border: Some(palette::BORDER),
                    checked_border: Some(palette::ACCENT),
                    dot_color: Some(palette::ACCENT),
                    ..Default::default()
                },
                progress: ProgressTheme {
                    track_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.08)),
                    fill_color: Some(palette::ACCENT),
                    spinner_color: Some(palette::ACCENT),
                    ..Default::default()
                },
                split_view: SplitViewTheme {
                    divider_color: Some(palette::DIVIDER),
                    divider_hover_color: Some(palette::ACCENT.with_alpha(0.25)),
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
                icon_button: IconButtonMetrics::default(),
                widget_icons: None,
            },
        }
    }

    /// Creates a Frosted theme with custom accent color.
    pub fn with_accent(accent: Color) -> Self {
        let mut theme = Self::new();
        theme.fields.apply_accent(accent, false);
        theme
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.fields.widget_icons = Some(icons);
        self
    }
}

impl Theme for FrostedTheme {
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
            border_width: 0.0,
            ..TooltipTheme::default()
        }
    }

    fn toolbar(&self) -> ToolbarTheme {
        ToolbarTheme {
            background: Some(palette::SURFACE_ELEVATED),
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

    /// Continuous-curvature superellipse corners paired with Obsidian.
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frosted_theme_creates() {
        let theme = FrostedTheme::new();
        assert_eq!(
            theme.colors().primary.linear_r(),
            palette::ACCENT.linear_r()
        );
    }

    #[test]
    fn frosted_theme_with_accent() {
        let purple = Color::srgb(0.5, 0.0, 0.5);
        let theme = FrostedTheme::with_accent(purple);
        assert_eq!(theme.colors().primary.linear_r(), purple.linear_r());
    }

    #[test]
    fn with_accent_propagates_to_all_accent_fields() {
        let purple = Color::srgb(0.5, 0.0, 0.5);
        let theme = FrostedTheme::with_accent(purple);

        // Colors
        assert_eq!(theme.colors().primary.linear_r(), purple.linear_r());
        assert_eq!(theme.colors().focus_ring.linear_r(), purple.linear_r());
        assert_eq!(theme.colors().selection.linear_r(), purple.linear_r());

        // Tabs
        assert_eq!(
            theme.tabs().indicator_color.unwrap().linear_r(),
            purple.linear_r()
        );
        assert_eq!(
            theme.tabs().active_text.unwrap().linear_r(),
            purple.linear_r()
        );

        // Menu
        assert_eq!(
            theme.menu().hover_background.unwrap().linear_r(),
            purple.linear_r()
        );
        assert_eq!(
            theme.menu().selected_background.unwrap().linear_r(),
            purple.linear_r()
        );

        // Button hover/pressed are derived, not identical to base accent
        let hover = theme.button().primary_hover.unwrap();
        let pressed = theme.button().primary_pressed.unwrap();
        assert!(
            hover.linear_r() < purple.linear_r(),
            "Hover should be darkened for light theme"
        );
        assert!(
            pressed.linear_r() < hover.linear_r(),
            "Pressed should be darker than hover"
        );
    }

    #[test]
    fn frosted_theme_implements_trait() {
        let theme = FrostedTheme::new();
        let _: &dyn Theme = &theme;
    }

    #[test]
    fn shadow_presets_increase_with_level() {
        use crate::ShadowLevel;
        let theme = FrostedTheme::new();
        let none = theme.shadow_preset(ShadowLevel::None);
        let xs = theme.shadow_preset(ShadowLevel::Xs);
        let sm = theme.shadow_preset(ShadowLevel::Sm);
        let md = theme.shadow_preset(ShadowLevel::Md);
        let lg = theme.shadow_preset(ShadowLevel::Lg);
        let xl = theme.shadow_preset(ShadowLevel::Xl);

        assert_eq!(none.softness, 0.0);
        assert!(xs.softness < sm.softness);
        assert!(sm.softness < md.softness);
        assert!(md.softness < lg.softness);
        assert!(lg.softness < xl.softness);
    }

    #[test]
    fn frosted_meets_wcag_aa_contrast_defaults() {
        use crate::theme::contrast_ratio;

        let theme = FrostedTheme::new();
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

    #[test]
    fn frosted_personality_and_surfaces_are_consistent() {
        let theme = FrostedTheme::new();
        assert_eq!(
            theme.control_shape(),
            ControlShape::Squircle {
                radius: theme.radii().lg
            }
        );
        assert_eq!(theme.motion_profile().spring_bounce, 0.08);
        assert_eq!(theme.menu().background, Some(palette::SURFACE_ELEVATED));
        assert_eq!(theme.panel().content_background, Some(palette::SURFACE));
        assert_eq!(theme.popover_theme().corner_radius, 10.0);
        assert_eq!(theme.dialog().corner_radius, 14.0);
        assert_eq!(theme.toolbar().item_radius, 6.0);
    }
}
