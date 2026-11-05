//! High Contrast Theme — WCAG AAA accessible theme.
//!
//! Designed for users with low vision or who prefer maximum contrast.
//! All text meets WCAG AAA (7:1) contrast ratios against its background.
//! No transparency, no blur, no subtle shadows — borders and solid colors only.
//!
//! # Color Palette
//!
//! | Token | Hex | Contrast vs BG | Purpose |
//! |-------|-----|----------------|---------|
//! | Text | #000000 | 21:1 | Primary text |
//! | Text Secondary | #1A1A1A | ~16:1 | Secondary text |
//! | Primary | #0000CC | ~11:1 | Accent / interactive |
//! | Error | #990000 | ~8.7:1 | Error states |
//! | Success | #006600 | ~7.2:1 | Success states |
//! | Warning | #6B4C00 | ~7.7:1 | Warning states |
//! | Background | #FFFFFF | — | App background |
//! | Disabled Text | #555555 | ~7.5:1 | Disabled content |

use lumina::Color;

use super::{
    BadgeTheme, ButtonTheme, CheckboxTheme, ControlShape, DialogTheme, ElevationStyle,
    FocusIndicatorStyle, FocusRingTheme, IconButtonMetrics, InteractionFeedback, InteractionStates,
    LabelTheme, ListTheme, MenuBarTheme, MenuTheme, PanelTheme, PopoverTheme, ProgressTheme,
    RadioTheme, RadiusScale, ScrollViewTheme, SelectTheme, SliderTheme, SpacingScale, SpinnerStyle,
    SplitViewTheme, StatusBarTheme, TableTheme, TabsTheme, TextInputTheme, Theme, ThemeColors,
    ThemeTiming, ThumbMaterial, ThumbVisuals, ToastTheme, ToggleTheme, ToolbarTheme, TooltipTheme,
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
}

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
}

impl Default for HighContrastTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl HighContrastTheme {
    /// Creates a new High Contrast theme.
    pub fn new() -> Self {
        Self {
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
                row_stripe: Color::hex(0xF0F0F0),
            },
            // Half again the neutral scale. This theme already thickens every
            // line it draws — borders, focus ring, slider track — because low
            // vision needs edges it cannot miss. Separation carries grouping
            // the same way contrast carries legibility, so widening the space
            // is the other half of the same idea.
            spacing: SpacingScale {
                xs: 3.0,
                sm: 6.0,
                md: 12.0,
                lg: 24.0,
                xl: 36.0,
                xxl: 48.0,
            },
            radii: RadiusScale::default(),
            timing: ThemeTiming::default(),
            focus_ring: FocusRingTheme {
                style: FocusIndicatorStyle::Ring,
                width: 3.0,  // Bold focus ring
                offset: 2.0, // Wider offset for visibility
                color: palette::FOCUS_RING,
                danger_color: palette::ERROR,
                keyboard_only: false, // Always show focus — critical for accessibility
            },
            button: ButtonTheme {
                border_width: 2.0, // Thicker borders
                primary_background: Some(palette::ACCENT),
                primary_hover: Some(palette::ACCENT_HOVER),
                primary_pressed: Some(palette::ACCENT_PRESSED),
                primary_text: Some(Color::WHITE),
                secondary_background: Some(Color::TRANSPARENT),
                secondary_text: Some(palette::ACCENT),
                ghost_hover_background: Some(palette::HOVER_OVERLAY),
                disabled_background: Some(palette::DISABLED_BG),
                disabled_text: Some(palette::DISABLED_TEXT),
                gradient_strength: 0.0,
                ..Default::default()
            },
            text_input: TextInputTheme {
                border_width: 2.0,
                background: Some(Color::WHITE),
                border_color: Some(palette::BORDER),
                focus_border_color: Some(palette::ACCENT),
                text_color: Some(palette::TEXT_PRIMARY),
                placeholder_color: Some(palette::DISABLED_TEXT),
                selection_color: Some(palette::SELECTION),
                cursor_color: Some(palette::TEXT_PRIMARY),
                cursor_width: 2.0,
                ..Default::default()
            },
            checkbox: CheckboxTheme {
                border_width: 2.0,
                unchecked_background: Some(Color::WHITE),
                unchecked_border: Some(palette::BORDER),
                checked_background: Some(palette::ACCENT),
                check_color: Some(Color::WHITE),
                hover_background: Some(palette::HOVER_OVERLAY),
                ..Default::default()
            },
            slider: SliderTheme {
                track_height: 6.0, // Thicker track for visibility
                track_radius: 3.0,
                track_background: Some(palette::DISABLED_BG),
                track_fill: Some(palette::ACCENT),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 22.0,
                        color: Color::WHITE,
                        border_width: 2.0,
                        border_color: palette::BORDER,
                        shadow_softness: 0.0, // No shadows
                        shadow_color: Color::TRANSPARENT,
                        shadow_offset: [0.0, 0.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: Some(ThumbVisuals {
                        size: 24.0,
                        color: Color::WHITE,
                        border_width: 2.0,
                        border_color: palette::ACCENT,
                        shadow_softness: 0.0,
                        shadow_color: Color::TRANSPARENT,
                        shadow_offset: [0.0, 0.0],
                        material: ThumbMaterial::Solid,
                    }),
                    pressed: Some(ThumbVisuals {
                        size: 26.0,
                        color: palette::HOVER_OVERLAY,
                        border_width: 3.0,
                        border_color: palette::ACCENT,
                        shadow_softness: 0.0,
                        shadow_color: Color::TRANSPARENT,
                        shadow_offset: [0.0, 0.0],
                        material: ThumbMaterial::Solid, // No glass
                    }),
                    disabled: Some(ThumbVisuals {
                        size: 22.0,
                        color: palette::DISABLED_BG,
                        border_width: 2.0,
                        border_color: palette::DISABLED_TEXT,
                        shadow_softness: 0.0,
                        shadow_color: Color::TRANSPARENT,
                        shadow_offset: [0.0, 0.0],
                        material: ThumbMaterial::Solid,
                    }),
                    focused: None,
                },
            },
            label: LabelTheme {
                color: Some(palette::TEXT_PRIMARY),
                secondary_color: Some(palette::TEXT_SECONDARY),
            },
            panel: PanelTheme {
                border_width: 2.0,
                background: Some(Color::WHITE),
                border_color: Some(palette::BORDER),
                shadow: 0.0, // No shadows — use borders
                shadow_color: None,
                glass_blur: 0.0, // No blur
                ..Default::default()
            },
            list: ListTheme {
                hover_background: Some(palette::HOVER_OVERLAY),
                selected_background: Some(palette::ACCENT),
                selected_text: Some(Color::WHITE),
                ..Default::default()
            },
            menu: MenuTheme {
                border_width: 2.0,
                shadow: 0.0,
                shadow_color: Color::TRANSPARENT,
                background: Some(Color::WHITE),
                border_color: Some(palette::BORDER),
                hover_background: Some(palette::ACCENT),
                selected_background: Some(palette::ACCENT),
                selected_text: Some(Color::WHITE),
                shortcut_color: Some(palette::TEXT_SECONDARY),
                selected_shortcut_color: Some(Color::WHITE),
                chevron_color: Some(palette::TEXT_SECONDARY),
                selected_chevron_color: Some(Color::WHITE),
                separator_color: Some(palette::BORDER),
                section_color: Some(palette::TEXT_SECONDARY),
                ..Default::default()
            },
            menu_bar: MenuBarTheme {
                border_width: 2.0,
                background: Some(Color::WHITE),
                border_color: Some(palette::BORDER),
                title_color: Some(palette::TEXT_PRIMARY),
                active_background: Some(palette::ACCENT),
                active_text: Some(Color::WHITE),
                hover_background: Some(palette::HOVER_OVERLAY),
                ..Default::default()
            },
            select: SelectTheme {
                ..Default::default()
            },
            scroll_view: ScrollViewTheme {
                scrollbar_width: 10.0, // Wider for visibility
                track_color: Some(palette::DISABLED_BG),
                thumb_color: Some(palette::TEXT_SECONDARY),
                thumb_hover_color: Some(palette::TEXT_PRIMARY),
                auto_hide: false, // Always show scrollbars
                ..Default::default()
            },
            tabs: TabsTheme {
                indicator_height: 3.0, // Thicker indicator
                indicator_color: Some(palette::ACCENT),
                active_text: Some(palette::ACCENT),
                inactive_text: Some(palette::TEXT_SECONDARY),
                hover_background: Some(palette::HOVER_OVERLAY),
                border_bottom: Some((2.0, palette::BORDER)),
                ..Default::default()
            },
            toast: ToastTheme {
                background: Some(Color::WHITE),
                text_color: Some(palette::TEXT_PRIMARY),
                shadow: 0.0,
                shadow_color: None,
                ..Default::default()
            },
            toggle: ToggleTheme {
                on_color: Some(palette::ACCENT),
                off_color: Some(palette::DISABLED_BG),
                knob_color: Some(Color::WHITE),
                track_border_width: 2.0,
                off_border_color: Some(palette::BORDER),
                on_border_color: Some(palette::ACCENT),
                knob_shadow_softness: 0.0, // No shadows
                knob_shadow_color: Color::TRANSPARENT,
                knob_shadow_offset: [0.0, 0.0],
                ..Default::default()
            },
            radio: RadioTheme {
                border_width: 2.0,
                unchecked_border: Some(palette::BORDER),
                checked_border: Some(palette::ACCENT),
                dot_color: Some(palette::ACCENT),
                hover_color: Some(palette::HOVER_OVERLAY),
                ..Default::default()
            },
            progress: ProgressTheme {
                bar_height: 8.0, // Thicker bar
                bar_radius: 4.0,
                track_color: Some(palette::DISABLED_BG),
                fill_color: Some(palette::ACCENT),
                spinner_color: Some(palette::ACCENT),
                spinner_style: SpinnerStyle::Arc {
                    sweep: 0.75,
                    gradient: false,
                }, // No gradient
                ..Default::default()
            },
            split_view: SplitViewTheme {
                divider_width: 6.0, // Wider divider for easier grabbing
                divider_color: Some(palette::BORDER),
                divider_hover_color: Some(palette::ACCENT),
                divider_drag_color: Some(palette::ACCENT_PRESSED),
                handle_color: Some(palette::TEXT_PRIMARY),
                ..Default::default()
            },
            table: TableTheme {
                header_background: Some(palette::HOVER_OVERLAY),
                header_text_color: Some(palette::TEXT_PRIMARY),
                border_color: Some(palette::BORDER),
                border_width: 1.0,
                striped: true,
                resize_handle_color: Some(palette::ACCENT),
                sort_indicator_color: Some(palette::TEXT_PRIMARY),
                ..Default::default()
            },
            icon_button: IconButtonMetrics::default(),
            widget_icons: None,
        }
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }
}

impl Theme for HighContrastTheme {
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

    /// A tooltip is as white as the page beneath it, so its rim is all that
    /// bounds it.
    fn tooltip_theme(&self) -> TooltipTheme {
        TooltipTheme {
            border_width: BORDER_WIDTH,
            border_color: Some(palette::BORDER),
            ..TooltipTheme::default()
        }
    }

    fn popover_theme(&self) -> PopoverTheme {
        PopoverTheme {
            border_width: BORDER_WIDTH,
            border_color: Some(palette::BORDER),
            ..PopoverTheme::default()
        }
    }

    fn toolbar(&self) -> ToolbarTheme {
        ToolbarTheme {
            border_width: BORDER_WIDTH,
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
            chip_border_width: BORDER_WIDTH,
            ..BadgeTheme::default()
        }
    }

    fn widget_icons(&self) -> Option<crate::icons::WidgetIcons> {
        self.widget_icons
            .or_else(crate::icons::WidgetIcons::current)
    }

    fn set_widget_icons(&mut self, icons: crate::icons::WidgetIcons) {
        self.widget_icons = Some(icons);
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

    fn shadow_preset(&self, _level: super::ShadowLevel) -> super::ShadowPreset {
        super::ShadowPreset::NONE // No shadows in high contrast mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_contrast_theme_creates() {
        let theme = HighContrastTheme::new();
        assert_eq!(theme.colors().primary, palette::ACCENT);
        assert_eq!(theme.colors().background, Color::WHITE);
    }

    #[test]
    fn high_contrast_theme_implements_trait() {
        let theme = HighContrastTheme::new();
        let _: &dyn Theme = &theme;
    }

    #[test]
    fn no_transparency_in_palette() {
        // All palette colors must be fully opaque
        let colors = [
            palette::ACCENT,
            palette::ACCENT_HOVER,
            palette::ACCENT_PRESSED,
            palette::SUCCESS,
            palette::WARNING,
            palette::ERROR,
            palette::TEXT_PRIMARY,
            palette::TEXT_SECONDARY,
            palette::TEXT_TERTIARY,
            palette::BACKGROUND,
            palette::SURFACE,
            palette::BORDER,
            palette::DIVIDER,
            palette::FOCUS_RING,
            palette::SELECTION,
            palette::HOVER_OVERLAY,
            palette::PRESS_OVERLAY,
            palette::DISABLED_BG,
            palette::DISABLED_TEXT,
        ];
        for color in &colors {
            assert_eq!(
                color.a, 1.0,
                "All high contrast palette colors must be fully opaque"
            );
        }
    }

    #[test]
    fn no_glass_or_blur() {
        let theme = HighContrastTheme::new();
        // Panel must not use glass blur
        assert_eq!(theme.panel().glass_blur, 0.0);
        // Panel must not use shadows
        assert_eq!(theme.panel().shadow, 0.0);
        // Slider thumb must be solid in all states
        assert!(matches!(
            theme.slider().thumb.idle.material,
            ThumbMaterial::Solid
        ));
        if let Some(ref pressed) = theme.slider().thumb.pressed {
            assert!(matches!(pressed.material, ThumbMaterial::Solid));
        }
    }

    #[test]
    fn thick_borders() {
        let theme = HighContrastTheme::new();
        assert!(
            theme.button().border_width >= 2.0,
            "Button borders must be ≥ 2px"
        );
        assert!(
            theme.text_input().border_width >= 2.0,
            "Text input borders must be ≥ 2px"
        );
        assert!(
            theme.checkbox().border_width >= 2.0,
            "Checkbox borders must be ≥ 2px"
        );
        assert!(
            theme.panel().border_width >= 2.0,
            "Panel borders must be ≥ 2px"
        );
        assert!(
            theme.menu().border_width >= 2.0,
            "Menu borders must be ≥ 2px"
        );
        let tabs_bottom = theme
            .tabs()
            .border_bottom
            .expect("High contrast tabs must have a bottom border");
        assert!(tabs_bottom.0 >= 2.0, "Tabs borders must be ≥ 2px");
        for (slot, width) in [
            ("dialog", theme.dialog().border_width),
            ("tooltip", theme.tooltip_theme().border_width),
            ("popover", theme.popover_theme().border_width),
            ("toolbar", theme.toolbar().border_width),
            ("status bar", theme.status_bar().border_width),
            ("chip", theme.badge().chip_border_width),
        ] {
            assert!(width >= 2.0, "{slot} borders must be ≥ 2px, not {width}");
        }
    }

    /// The surfaces that carry their own shadow softness rather than a
    /// `ShadowLevel` cast none.
    #[test]
    fn no_surface_casts_a_shadow() {
        let theme = HighContrastTheme::new();
        for (slot, softness) in [
            ("dialog", theme.dialog().shadow),
            ("panel", theme.panel().shadow),
            ("menu", theme.menu().shadow),
            ("toast", theme.toast().shadow),
        ] {
            assert_eq!(softness, 0.0, "the {slot} casts no shadow");
        }
    }

    #[test]
    fn bold_focus_ring() {
        let theme = HighContrastTheme::new();
        assert!(theme.focus_ring().width >= 3.0, "Focus ring must be ≥ 3px");
        assert!(
            !theme.focus_ring().keyboard_only,
            "Focus ring should always show in high contrast"
        );
        assert_eq!(
            theme.focus_ring().color.a,
            1.0,
            "Focus ring must be fully opaque"
        );
    }

    #[test]
    fn elevation_is_flat() {
        let theme = HighContrastTheme::new();
        assert_eq!(theme.elevation_style(), ElevationStyle::Flat);
    }

    #[test]
    fn scrollbars_always_visible() {
        let theme = HighContrastTheme::new();
        assert!(
            !theme.scroll_view().auto_hide,
            "Scrollbars must always be visible"
        );
    }

    #[test]
    fn default_trait_impl() {
        let theme = HighContrastTheme::default();
        assert_eq!(theme.colors().primary, palette::ACCENT);
    }

    #[test]
    fn shadow_presets_all_none() {
        use crate::{ShadowLevel, ShadowPreset};
        let theme = HighContrastTheme::new();
        let levels = [
            ShadowLevel::None,
            ShadowLevel::Xs,
            ShadowLevel::Sm,
            ShadowLevel::Md,
            ShadowLevel::Lg,
            ShadowLevel::Xl,
        ];
        for level in &levels {
            let preset = theme.shadow_preset(*level);
            assert_eq!(
                preset.softness, 0.0,
                "High contrast must have no shadows at {:?}",
                level
            );
            assert_eq!(preset.color, ShadowPreset::NONE.color);
        }
    }
}
