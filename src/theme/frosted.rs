//! Frosted Theme - Light mode with glassmorphism.
//!
//! A light theme featuring frosted glass effects, subtle shadows,
//! and a warm neutral palette designed for legibility and clarity.
//!
//! # Color Palette
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #007AFF | Primary accent (blue) |
//! | Success | #34C759 | Success states (green) |
//! | Warning | #FF9500 | Warning states (orange) |
//! | Error | #FF3B30 | Error states (red) |
//! | Text Primary | #1D1D1F | Primary text |
//! | Text Secondary | #6E6E73 | Secondary text |
//! | Background | #E4E4E7 | App background |
//! | Surface | #F2F2F7 | Cards, panels |

use lumina::Color;

use super::{
    ButtonTheme, CheckboxTheme, FocusRingTheme, IconButtonMetrics,
    InteractionStates, LabelTheme, ListTheme, MenuBarTheme, MenuTheme, PanelTheme, ProgressTheme,
    RadioTheme, ScrollViewTheme, SelectTheme, SliderTheme, SplitViewTheme, TabsTheme,
    TextInputTheme, Theme, ThemeAnimation, ThemeColors, ThemeRadii, ThemeSpacing, ThumbMaterial,
    TableTheme, ThumbVisuals, ToastTheme, ToggleTheme,
};

/// Frosted theme color palette.
///
/// A balanced light-mode palette with strong text contrast and subtle
/// interactive overlays.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent colors — all derived from Apple's system blue #007AFF
    // Values are linear sRGB (pre-linearized from sRGB gamma via srgb_to_linear).
    pub const ACCENT: Color = Color::from_linear_rgb(0.0, 0.1946, 1.0); // #007AFF
    pub const ACCENT_HOVER: Color = Color::from_linear_rgb(0.0, 0.1654, 0.85); // darkened 15% in linear
    pub const ACCENT_PRESSED: Color = Color::from_linear_rgb(0.0, 0.1362, 0.70); // darkened 30% in linear

    // Semantic colors (linear sRGB)
    pub const SUCCESS: Color = Color::from_linear_rgb(0.0343, 0.5711, 0.0999); // #34C759
    pub const WARNING: Color = Color::from_linear_rgb(1.0, 0.3005, 0.0); // #FF9500
    pub const ERROR: Color = Color::from_linear_rgb(1.0, 0.0437, 0.0296); // #FF3B30
    pub const INFO: Color = Color::from_linear_rgb(0.1022, 0.5776, 0.9560); // #5AC8FA

    // Text colors (linear sRGB)
    pub const TEXT_PRIMARY: Color = Color::from_linear_rgb(0.0123, 0.0123, 0.0137); // #1D1D1F
    pub const TEXT_SECONDARY: Color = Color::from_linear_rgb(0.1559, 0.1559, 0.1714); // #6E6E73
    pub const TEXT_TERTIARY: Color = Color::from_linear_rgb(0.2705, 0.2705, 0.2918); // #8E8E93

    // Backgrounds — gray page so white cards pop (linear sRGB)
    pub const BACKGROUND: Color = Color::from_linear_rgb(0.7758, 0.7758, 0.7991); // #E4E4E7
    pub const SURFACE: Color = Color::from_linear_rgb(0.8879, 0.8879, 0.9301); // #F2F2F7
    pub const SURFACE_ELEVATED: Color = Color::WHITE;

    // Borders
    pub const BORDER: Color = Color::from_linear_rgba(0.0, 0.0, 0.0, 0.18);
    pub const BORDER_FOCUSED: Color = ACCENT;
    pub const DIVIDER: Color = Color::from_linear_rgba(0.0, 0.0, 0.0, 0.12);

    // Focus — accent @ 50% alpha (linear sRGB)
    pub const FOCUS_RING: Color = Color::from_linear_rgba(0.0, 0.1946, 1.0, 0.5);

    // Selection — accent @ 25% alpha (linear sRGB)
    pub const SELECTION: Color = Color::from_linear_rgba(0.0, 0.1946, 1.0, 0.25);
    pub const SELECTION_INACTIVE: Color = Color::from_linear_rgba(0.0, 0.0, 0.0, 0.1);

    // Overlays
    pub const HOVER_OVERLAY: Color = Color::from_linear_rgba(0.0, 0.0, 0.0, 0.04);
    pub const PRESS_OVERLAY: Color = Color::from_linear_rgba(0.0, 0.0, 0.0, 0.08);

    // Disabled (linear sRGB)
    pub const DISABLED_BG: Color = Color::from_linear_rgb(0.8070, 0.8070, 0.8070); // #E8E8E8
    pub const DISABLED_TEXT: Color = Color::from_linear_rgb(0.2016, 0.2016, 0.2159); // #7C7C80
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
    toggle: ToggleTheme,
    radio: RadioTheme,
    progress: ProgressTheme,
    split_view: SplitViewTheme,
    table: TableTheme,
    icon_button: IconButtonMetrics,
    widget_icons: Option<crate::icons::WidgetIcons>,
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
            },
            spacing: ThemeSpacing::default(),
            radii: ThemeRadii::default(),
            animation: ThemeAnimation::default(),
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
                secondary_background: Some(Color::TRANSPARENT),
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
                track_background: Some(Color::from_linear_rgba(0.0, 0.0, 0.0, 0.1)),
                track_fill: Some(palette::ACCENT),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 20.0,
                        color: Color::WHITE,
                        border_width: 0.5,
                        border_color: Color::from_linear_rgba(0.0, 0.0, 0.0, 0.12),
                        shadow_softness: 4.0,
                        shadow_color: Color::from_linear_rgba(0.0, 0.0, 0.0, 0.15),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: None, // Same as idle
                    pressed: Some(ThumbVisuals {
                        size: 26.0,
                        color: Color::TRANSPARENT,
                        border_width: 0.5,
                        border_color: Color::from_linear_rgba(0.0, 0.0, 0.0, 0.1),
                        shadow_softness: 6.0,
                        shadow_color: Color::from_linear_rgba(0.0, 0.0, 0.0, 0.2),
                        shadow_offset: [0.0, 2.0],
                        material: ThumbMaterial::Glass {
                            blur_radius: 10.0,
                            tint: Color::from_linear_rgba(1.0, 1.0, 1.0, 0.35),
                        },
                    }),
                    disabled: Some(ThumbVisuals {
                        size: 20.0,
                        color: Color::from_linear_rgba(0.6921, 0.6921, 0.6921, 1.0),
                        border_width: 0.5,
                        border_color: Color::from_linear_rgba(0.0, 0.0, 0.0, 0.04),
                        shadow_softness: 2.0,
                        shadow_color: Color::from_linear_rgba(0.0, 0.0, 0.0, 0.08),
                        shadow_offset: [0.0, 0.5],
                        material: ThumbMaterial::Solid,
                    }),
                    focused: None, // Same as idle
                },
                show_tooltip: true,
            },
            label: LabelTheme {
                color: Some(palette::TEXT_PRIMARY),
                secondary_color: Some(palette::TEXT_SECONDARY),
                ..Default::default()
            },
            panel: PanelTheme {
                background: Some(Color::from_linear_rgba(1.0, 1.0, 1.0, 0.72)),
                border_color: Some(palette::BORDER),
                glass_blur: 12.0,
                ..Default::default()
            },
            list: ListTheme {
                hover_background: Some(palette::HOVER_OVERLAY),
                selected_background: Some(palette::ACCENT),
                selected_text: Some(Color::WHITE),
                ..Default::default()
            },
            menu: MenuTheme {
                background: Some(palette::SURFACE),
                border_color: Some(palette::BORDER),
                hover_background: Some(palette::ACCENT),
                selected_background: Some(palette::ACCENT),
                selected_text: Some(Color::WHITE),
                shortcut_color: Some(palette::TEXT_SECONDARY),
                selected_shortcut_color: Some(Color::from_linear_rgba(1.0, 1.0, 1.0, 0.7)),
                chevron_color: Some(palette::TEXT_SECONDARY),
                selected_chevron_color: Some(Color::WHITE),
                separator_color: Some(palette::DIVIDER),
                section_color: Some(palette::TEXT_SECONDARY),
                ..Default::default()
            },
            menu_bar: MenuBarTheme {
                background: Some(Color::from_linear_rgba(0.9114, 0.9114, 0.9551, 0.9)),
                border_color: Some(palette::BORDER),
                title_color: Some(palette::TEXT_PRIMARY),
                active_background: Some(Color::from_linear_rgba(0.0, 0.0, 0.0, 0.1)),
                active_text: Some(palette::TEXT_PRIMARY),
                hover_background: Some(palette::HOVER_OVERLAY),
                ..Default::default()
            },
            select: SelectTheme {
                menu_background: Some(palette::SURFACE),
                menu_border_color: Some(palette::BORDER),
                ..Default::default()
            },
            scroll_view: ScrollViewTheme {
                track_color: Some(Color::TRANSPARENT),
                thumb_color: Some(Color::from_linear_rgba(0.0, 0.0, 0.0, 0.3)),
                thumb_hover_color: Some(Color::from_linear_rgba(0.0, 0.0, 0.0, 0.5)),
                ..Default::default()
            },
            tabs: TabsTheme {
                indicator_color: Some(palette::ACCENT),
                active_text: Some(palette::ACCENT),
                inactive_text: Some(palette::TEXT_SECONDARY),
                hover_background: Some(palette::HOVER_OVERLAY),
                border_color: Some(palette::BORDER),
                ..Default::default()
            },
            toast: ToastTheme {
                background: Some(palette::SURFACE_ELEVATED),
                text_color: Some(palette::TEXT_PRIMARY),
                shadow_color: Some(Color::from_linear_rgba(0.0, 0.0, 0.0, 0.15)),
                ..Default::default()
            },
            toggle: ToggleTheme {
                on_color: Some(palette::ACCENT),
                off_color: Some(palette::BORDER),
                knob_color: Some(Color::WHITE),
                ..Default::default()
            },
            radio: RadioTheme {
                unchecked_border: Some(palette::BORDER),
                checked_border: Some(palette::ACCENT),
                dot_color: Some(palette::ACCENT),
                ..Default::default()
            },
            progress: ProgressTheme {
                track_color: Some(Color::from_linear_rgba(0.0, 0.0, 0.0, 0.08)),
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
                stripe_color: Some(Color::from_linear_rgba(0.0, 0.0, 0.0, 0.02)),
                resize_handle_color: Some(palette::ACCENT.with_alpha(0.4)),
                sort_indicator_color: Some(palette::TEXT_SECONDARY),
                ..Default::default()
            },
            icon_button: IconButtonMetrics::default(),
            widget_icons: None,
        }
    }

    /// Creates a Frosted theme with custom accent color.
    pub fn with_accent(accent: Color) -> Self {
        let mut theme = Self::new();
        theme.colors.primary = accent;
        theme.colors.focus_ring = accent.with_alpha(0.4);
        theme.colors.selection = accent.with_alpha(0.25);
        theme.button.primary_background = Some(accent);
        theme.button.secondary_text = Some(accent);
        theme.checkbox.checked_background = Some(accent);
        theme.slider.track_fill = Some(accent);
        theme.text_input.focus_border_color = Some(accent);
        theme.text_input.cursor_color = Some(accent);
        theme.list.selected_background = Some(accent);

        // Tabs
        theme.tabs.indicator_color = Some(accent);
        theme.tabs.active_text = Some(accent);

        // Menu
        theme.menu.hover_background = Some(accent);
        theme.menu.selected_background = Some(accent);

        // Toggle, Radio, Progress
        theme.toggle.on_color = Some(accent);
        theme.toggle.on_hover_color = Some(Color::from_linear_rgb(
            accent.r * 0.9,
            accent.g * 0.9,
            accent.b * 0.9,
        ));
        theme.radio.checked_border = Some(accent);
        theme.radio.dot_color = Some(accent);
        theme.progress.fill_color = Some(accent);
        theme.progress.spinner_color = Some(accent);

        // Button hover/pressed (darkened for light theme)
        theme.button.primary_hover = Some(Color::from_linear_rgb(
            accent.r * 0.85,
            accent.g * 0.85,
            accent.b * 0.85,
        ));
        theme.button.primary_pressed = Some(Color::from_linear_rgb(
            accent.r * 0.70,
            accent.g * 0.70,
            accent.b * 0.70,
        ));

        theme
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }
}

impl Theme for FrostedTheme {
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

    fn widget_icons(&self) -> Option<crate::icons::WidgetIcons> {
        self.widget_icons
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frosted_theme_creates() {
        let theme = FrostedTheme::new();
        assert_eq!(theme.colors().primary.r, palette::ACCENT.r);
    }

    #[test]
    fn frosted_theme_with_accent() {
        let purple = Color::from_linear_rgb(0.5, 0.0, 0.5);
        let theme = FrostedTheme::with_accent(purple);
        assert_eq!(theme.colors().primary.r, purple.r);
    }

    #[test]
    fn with_accent_propagates_to_all_accent_fields() {
        let purple = Color::from_linear_rgb(0.5, 0.0, 0.5);
        let theme = FrostedTheme::with_accent(purple);

        // Colors
        assert_eq!(theme.colors().primary.r, purple.r);
        assert_eq!(theme.colors().focus_ring.r, purple.r);
        assert_eq!(theme.colors().selection.r, purple.r);

        // Tabs
        assert_eq!(theme.tabs().indicator_color.unwrap().r, purple.r);
        assert_eq!(theme.tabs().active_text.unwrap().r, purple.r);

        // Menu
        assert_eq!(theme.menu().hover_background.unwrap().r, purple.r);
        assert_eq!(theme.menu().selected_background.unwrap().r, purple.r);

        // Button hover/pressed are derived, not identical to base accent
        let hover = theme.button().primary_hover.unwrap();
        let pressed = theme.button().primary_pressed.unwrap();
        assert!(hover.r < purple.r, "Hover should be darkened for light theme");
        assert!(pressed.r < hover.r, "Pressed should be darker than hover");
    }

    #[test]
    fn frosted_theme_implements_trait() {
        let theme = FrostedTheme::new();
        let _: &dyn Theme = &theme;
    }
}
