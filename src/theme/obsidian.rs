//! Obsidian Theme - Dark mode with vibrancy and depth.
//!
//! A dark theme featuring elevated accent colors for visibility,
//! subtle vibrancy effects, and strong shadow depth cues.
//!
//! # Color Palette
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #0A84FF | Primary accent (elevated blue) |
//! | Success | #30D158 | Success states (elevated green) |
//! | Warning | #FF9F0A | Warning states (elevated orange) |
//! | Error | #FF453A | Error states (elevated red) |
//! | Text Primary | #FFFFFF | Primary text |
//! | Text Secondary | #98989D | Secondary text |
//! | Background | #000000 | App background |
//! | Surface | #1C1C1E | Cards, panels |

use lumina::Color;

use super::{
    ButtonTheme, CheckboxTheme, ControlPlacement, FocusRingTheme, IconButtonMetrics,
    InteractionStates, LabelTheme, ListTheme, MenuBarTheme, MenuTheme, PanelTheme,
    ScrollViewTheme, SelectTheme, SliderTheme, TabsTheme, TextInputTheme, Theme, ThemeAnimation,
    ThemeColors, ThemeRadii, ThemeSpacing, ThumbMaterial, ThumbVisuals, ToastTheme,
};

/// Obsidian theme color palette.
///
/// Colors are elevated (brighter) compared to the Frosted palette for
/// legibility against dark backgrounds.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent colors (elevated for dark mode visibility)
    pub const ACCENT: Color = Color::from_rgb(0.161, 0.475, 1.0); // #2979FF
    pub const ACCENT_HOVER: Color = Color::from_rgb(0.318, 0.576, 1.0); // #5193FF
    pub const ACCENT_PRESSED: Color = Color::from_rgb(0.098, 0.369, 0.808); // #195ECE

    // Semantic colors (elevated for dark mode)
    pub const SUCCESS: Color = Color::from_rgb(0.188, 0.82, 0.345); // #30D158
    pub const WARNING: Color = Color::from_rgb(1.0, 0.624, 0.039); // #FF9F0A
    pub const ERROR: Color = Color::from_rgb(1.0, 0.15, 0.15); // #FF2626
    pub const INFO: Color = Color::from_rgb(0.392, 0.824, 1.0); // #64D2FF

    // Text colors
    pub const TEXT_PRIMARY: Color = Color::WHITE;
    pub const TEXT_SECONDARY: Color = Color::from_rgb(0.596, 0.596, 0.616); // #98989D
    pub const TEXT_TERTIARY: Color = Color::from_rgb(0.388, 0.388, 0.4); // #636366
    // Backgrounds (soft dark gray, not pure black)
    pub const BACKGROUND: Color = Color::from_rgb(0.07, 0.07, 0.08); // #121214
    pub const SURFACE: Color = Color::from_rgb(0.11, 0.11, 0.118); // #1C1C1E
    pub const SURFACE_ELEVATED: Color = Color::from_rgb(0.173, 0.173, 0.18); // #2C2C2E

    // Borders (white-based for dark mode)
    pub const BORDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.15);
    pub const BORDER_FOCUSED: Color = ACCENT;
    pub const DIVIDER: Color = Color::from_rgb(0.22, 0.22, 0.227); // #38383A

    // Focus (higher alpha for visibility)
    pub const FOCUS_RING: Color = Color::from_rgba(0.039, 0.518, 1.0, 0.8);

    // Selection
    pub const SELECTION: Color = Color::from_rgba(0.039, 0.518, 1.0, 0.35);
    pub const SELECTION_INACTIVE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.1);

    // Overlays (white-based for dark mode)
    pub const HOVER_OVERLAY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.05);
    pub const PRESS_OVERLAY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.1);

    // Disabled — DISABLED_BG must differ from SURFACE_ELEVATED so disabled
    // buttons remain visible on panels.
    pub const DISABLED_BG: Color = Color::from_rgb(0.20, 0.20, 0.208); // #333335
    pub const DISABLED_TEXT: Color = Color::from_rgb(0.388, 0.388, 0.4); // #636366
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
    colors: ThemeColors,
    spacing: ThemeSpacing,
    radii: ThemeRadii,
    animation: ThemeAnimation,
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
    icon_button: IconButtonMetrics,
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
            colors: ThemeColors {
                primary: palette::ACCENT,
                secondary: palette::TEXT_SECONDARY,
                background: palette::BACKGROUND,
                surface: palette::SURFACE_ELEVATED,
                text: palette::TEXT_PRIMARY,
                text_secondary: palette::TEXT_SECONDARY,
                disabled: palette::DISABLED_BG,
                error: palette::ERROR,
                success: palette::SUCCESS,
                warning: palette::WARNING,
                border: palette::BORDER,
                focus_ring: palette::FOCUS_RING,
                hover_overlay: palette::HOVER_OVERLAY,
                press_overlay: palette::PRESS_OVERLAY,
            },
            spacing: ThemeSpacing {
                xs: 2.0,
                sm: 4.0,
                md: 8.0,
                lg: 16.0,
                xl: 24.0,
                xxl: 32.0,
            },
            radii: ThemeRadii {
                none: 0.0,
                sm: 4.0,
                md: 6.0,  // Small controls
                lg: 8.0,  // Standard controls
                xl: 12.0, // Cards
                full: 9999.0,
            },
            animation: ThemeAnimation {
                fast: 0.1,
                normal: 0.2,
                slow: 0.3,
                spring_stiffness: 300.0,
                spring_damping: 1.0, // Critically damped
            },
            focus_ring: FocusRingTheme {
                style: super::FocusIndicatorStyle::Ring,
                width: 3.0,
                offset: 0.0,
                color: palette::FOCUS_RING,
                corner_radius_offset: 2.0,
                danger_color: palette::ERROR.with_alpha(0.5),
                keyboard_only: true,
            },
            button: ButtonTheme {
                height: 36.0,
                padding_horizontal: 16.0,
                padding_vertical: 8.0,
                corner_radius: 8.0,
                border_width: 1.0,
                primary_background: Some(palette::ACCENT),
                primary_hover: Some(palette::ACCENT_HOVER),
                primary_pressed: Some(palette::ACCENT_PRESSED),
                primary_text: Some(Color::WHITE),
                secondary_background: Some(Color::TRANSPARENT),
                secondary_text: Some(palette::ACCENT),
                ghost_hover_background: Some(palette::HOVER_OVERLAY),
                disabled_background: Some(palette::DISABLED_BG),
                disabled_text: Some(palette::DISABLED_TEXT),
                font_size: 14.0,
                gradient_strength: 0.0,
            },
            text_input: TextInputTheme {
                height: 36.0,
                padding_horizontal: 12.0,
                padding_vertical: 8.0,
                corner_radius: 8.0,
                border_width: 1.0,
                // One step above card surface (#3A3A3C)
                background: Some(Color::from_rgb(0.227, 0.227, 0.235)),
                border_color: Some(palette::BORDER),
                focus_border_color: Some(palette::ACCENT),
                text_color: Some(palette::TEXT_PRIMARY),
                placeholder_color: Some(palette::TEXT_TERTIARY),
                selection_color: Some(palette::SELECTION),
                cursor_color: Some(palette::ACCENT),
                cursor_width: 2.0,
                cursor_blink_ms: 530,
                font_size: 14.0,
            },
            checkbox: CheckboxTheme {
                size: 18.0,
                corner_radius: 4.0,
                border_width: 2.0,
                label_gap: 8.0,
                unchecked_background: Some(palette::SURFACE),
                unchecked_border: Some(palette::TEXT_SECONDARY),
                checked_background: Some(palette::ACCENT),
                check_color: Some(Color::WHITE),
                hover_background: Some(palette::HOVER_OVERLAY),
                font_size: 14.0,
            },
            slider: SliderTheme {
                track_height: 4.0,
                track_radius: 2.0,
                track_background: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.1)),
                track_fill: Some(palette::ACCENT),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 20.0,
                        color: Color::WHITE,
                        border_width: 0.5,
                        border_color: Color::from_rgba(0.0, 0.0, 0.0, 0.2),
                        shadow_softness: 4.0,
                        shadow_color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: None,
                    pressed: Some(ThumbVisuals {
                        size: 26.0,
                        color: Color::TRANSPARENT,
                        border_width: 0.5,
                        border_color: Color::from_rgba(1.0, 1.0, 1.0, 0.15),
                        shadow_softness: 6.0,
                        shadow_color: Color::from_rgba(0.0, 0.0, 0.0, 0.4),
                        shadow_offset: [0.0, 2.0],
                        material: ThumbMaterial::Glass {
                            blur_radius: 10.0,
                            tint: Color::from_rgba(1.0, 1.0, 1.0, 0.15),
                        },
                    }),
                    disabled: Some(ThumbVisuals {
                        size: 20.0,
                        color: Color::from_rgba(0.3, 0.3, 0.3, 1.0),
                        border_width: 0.5,
                        border_color: Color::from_rgba(1.0, 1.0, 1.0, 0.05),
                        shadow_softness: 2.0,
                        shadow_color: Color::from_rgba(0.0, 0.0, 0.0, 0.15),
                        shadow_offset: [0.0, 0.5],
                        material: ThumbMaterial::Solid,
                    }),
                    focused: None,
                },
                show_tooltip: true,
            },
            label: LabelTheme {
                font_size: 14.0,
                heading_size: 28.0,
                subheading_size: 20.0,
                small_size: 12.0,
                color: Some(palette::TEXT_PRIMARY),
                secondary_color: Some(palette::TEXT_SECONDARY),
                line_height: 1.4,
            },
            panel: PanelTheme {
                padding: 16.0,
                gap: 8.0,
                corner_radius: 12.0,
                border_width: 1.0,
                background: Some(palette::SURFACE_ELEVATED),
                border_color: Some(palette::BORDER),
                shadow: 8.0,
                // Darker shadows for dark theme
                shadow_color: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.3)),
                glass_blur: 0.0,
            },
            list: ListTheme {
                item_height: 44.0,
                item_padding: 16.0,
                gap: 0.0,
                item_radius: 0.0, // Full-width items
                highlight_inset: 0.0,
                hover_background: Some(palette::HOVER_OVERLAY),
                selected_background: Some(palette::ACCENT),
                selected_text: Some(Color::WHITE),
                striped: false,
                stripe_color: None,
            },
            menu: MenuTheme {
                corner_radius: 8.0,
                border_width: 0.5,
                padding: 4.0,
                min_width: 180.0,
                shadow: 12.0,
                shadow_color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                background: Some(palette::SURFACE),
                border_color: Some(palette::BORDER),

                item_height: 28.0,
                item_padding: 12.0,
                item_radius: 4.0,
                highlight_inset: 4.0,
                hover_background: Some(palette::ACCENT),
                selected_background: Some(palette::ACCENT),
                selected_text: Some(Color::WHITE),

                shortcut_color: Some(palette::TEXT_SECONDARY),
                selected_shortcut_color: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.7)),

                chevron_color: Some(palette::TEXT_SECONDARY),
                selected_chevron_color: Some(Color::WHITE),

                separator_height: 1.0,
                separator_color: Some(palette::DIVIDER),
                separator_inset: 12.0,
                separator_padding: 4.0,

                section_font_size: 11.0,
                section_color: Some(palette::TEXT_SECONDARY),
                section_padding_top: 8.0,

                checkmark_glyph: '\u{2713}',
            },
            menu_bar: MenuBarTheme {
                height: 24.0,
                background: Some(Color::from_rgba(0.12, 0.12, 0.14, 0.9)),
                border_width: 0.5,
                border_color: Some(palette::BORDER),
                title_padding_horizontal: 12.0,
                title_font_size: 13.0,
                title_color: Some(palette::TEXT_PRIMARY),
                active_background: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.12)),
                active_text: Some(palette::TEXT_PRIMARY),
                hover_background: Some(palette::HOVER_OVERLAY),
                gap: 0.0,
            },
            select: SelectTheme {
                menu_corner_radius: 8.0,
                menu_border_width: 0.5,
                menu_padding: 4.0,
                menu_min_width: 160.0,
                menu_shadow: 12.0,
                menu_shadow_color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                menu_background: Some(palette::SURFACE),
                menu_border_color: Some(palette::BORDER),
            },
            scroll_view: ScrollViewTheme {
                scrollbar_width: 8.0,
                min_thumb_height: 32.0,
                scrollbar_radius: 4.0,
                track_color: Some(Color::TRANSPARENT),
                // Lighter scrollbar for dark backgrounds
                thumb_color: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.3)),
                thumb_hover_color: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.5)),
                auto_hide: true,
                fade_duration: 0.3,
            },
            tabs: TabsTheme {
                height: 40.0,
                padding_horizontal: 16.0,
                gap: 0.0,
                indicator_height: 2.0,
                indicator_color: Some(palette::ACCENT),
                active_text: Some(palette::ACCENT),
                inactive_text: Some(palette::TEXT_SECONDARY),
                hover_background: Some(palette::HOVER_OVERLAY),
                border_width: 1.0,
                border_color: Some(palette::BORDER),
                indicator_radius: 1.0,
                font_size: 14.0,
            },
            toast: ToastTheme {
                min_height: 44.0,
                padding_horizontal: 16.0,
                padding_vertical: 12.0,
                corner_radius: 12.0,
                background: Some(palette::SURFACE_ELEVATED),
                text_color: Some(palette::TEXT_PRIMARY),
                shadow: 12.0,
                shadow_color: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.4)),
                font_size: 14.0,
                max_width: 360.0,
                dismiss_placement: ControlPlacement::Inline,
                dismiss_inset: 8.0,
                info_background: Some(Color::from_rgb(0.13, 0.16, 0.26)),    // dark blue tint
                success_background: Some(Color::from_rgb(0.11, 0.19, 0.13)), // dark green tint
                warning_background: Some(Color::from_rgb(0.24, 0.19, 0.10)), // dark amber tint
                error_background: Some(Color::from_rgb(0.26, 0.12, 0.12)),   // dark red tint
            },
            icon_button: IconButtonMetrics {
                visual_size: 24.0,
                corner_radius: 12.0, // Circular
                glyph_size: 11.0,
                hover_opacity: 0.10, // Slightly brighter on dark backgrounds
            },
        }
    }

    /// Creates an Obsidian theme with custom accent color.
    pub fn with_accent(accent: Color) -> Self {
        let mut theme = Self::new();
        theme.colors.primary = accent;
        theme.colors.focus_ring = accent.with_alpha(0.5);
        theme.button.primary_background = Some(accent);
        theme.button.secondary_text = Some(accent);
        theme.checkbox.checked_background = Some(accent);
        theme.slider.track_fill = Some(accent);
        theme.text_input.focus_border_color = Some(accent);
        theme.text_input.cursor_color = Some(accent);
        theme.list.selected_background = Some(accent);
        theme
    }
}

impl Theme for ObsidianTheme {
    fn colors(&self) -> &ThemeColors {
        &self.colors
    }

    fn spacing(&self) -> &ThemeSpacing {
        &self.spacing
    }

    fn radii(&self) -> &ThemeRadii {
        &self.radii
    }

    fn animation(&self) -> &ThemeAnimation {
        &self.animation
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

    fn icon_button(&self) -> &IconButtonMetrics {
        &self.icon_button
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obsidian_theme_creates() {
        let theme = ObsidianTheme::new();
        assert_eq!(theme.colors().primary.r, palette::ACCENT.r);
    }

    #[test]
    fn obsidian_theme_with_accent() {
        let purple = Color::from_rgb(0.5, 0.0, 0.5);
        let theme = ObsidianTheme::with_accent(purple);
        assert_eq!(theme.colors().primary.r, purple.r);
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
        let luminance = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;
        assert!(luminance < 0.1, "Dark theme background should have low luminance");

        // Text should be very light (near white)
        let text = theme.colors().text;
        let text_luminance = 0.2126 * text.r + 0.7152 * text.g + 0.0722 * text.b;
        assert!(text_luminance > 0.9, "Dark theme text should have high luminance");
    }

    #[test]
    fn obsidian_has_good_contrast() {
        let theme = ObsidianTheme::new();
        let text = theme.colors().text;
        let bg = theme.colors().background;

        // Compute relative luminance
        let text_lum = 0.2126 * text.r + 0.7152 * text.g + 0.0722 * text.b;
        let bg_lum = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;

        // Contrast ratio = (L1 + 0.05) / (L2 + 0.05) where L1 > L2
        let contrast = (text_lum + 0.05) / (bg_lum + 0.05);

        // WCAG AA requires 4.5:1 for normal text
        assert!(contrast > 4.5, "Contrast ratio {} should be > 4.5", contrast);
    }
}
