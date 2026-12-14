//! Glass Theme — Dark mode with true backdrop-blurred glass surfaces.
//!
//! Where [`FrostedTheme`](super::FrostedTheme) and [`ObsidianTheme`](super::ObsidianTheme)
//! suggest glass through translucent fills, this theme actually uses Lumina's
//! backdrop-blur material on every elevated surface — cards, popovers, menus,
//! and dropdowns all sample what's behind them through a Gaussian blur.
//!
//! For the effect to be visible, the page background needs to have something
//! to blur. The [`widgets_demo`](crate::example_scenes::widgets_demo) example
//! paints a vibrant gradient wallpaper when this theme is active.
//!
//! # Color Palette
//!
//! | Token | Value | Purpose |
//! |-------|-------|---------|
//! | Accent | `#0A74E6` | Elevated dark-mode blue |
//! | Background | `#0E0E13` | Deep neutral fallback (gradient drawn on top in demos) |
//! | Surface | `rgba(28, 28, 36, 0.55)` | Translucent card |
//! | Surface Elevated | `rgba(40, 40, 48, 0.72)` | Translucent popover / menu |
//! | Border | `rgba(255, 255, 255, 0.12)` | Hairline edge highlight |
//! | Text | `#FFFFFF` | Primary text |
//! | Text Secondary | `rgba(255, 255, 255, 0.65)` | Muted text |
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::theme::GlassTheme;
//!
//! let theme = GlassTheme::new();
//! let card = panel().theme(&theme).build(vec![/* ... */]);
//! ```

use lumina::{Color, Material};
use lumina::{ColorScheme, GlassVariant};

use super::{
    ButtonTheme, CheckboxTheme, ControlShape, ElevationStyle, FocusRingTheme, IconButtonMetrics,
    InteractionStates, LabelTheme, ListTheme, MenuBarTheme, MenuTheme, PanelTheme, ProgressTheme,
    RadioTheme, RadiusScale, ScrollViewTheme, SelectTheme, ShadowLevel, ShadowPreset, SliderTheme,
    SpacingScale, SplitViewTheme, TableTheme, TabsTheme, TextInputTheme, Theme, ThemeColors,
    ThemeTiming, ThumbMaterial, ThumbVisuals, ToastTheme, ToggleTheme, TooltipTheme,
};

/// Glass theme color palette.
///
/// Translucent, dark, with white-based hairline borders. Surfaces are designed
/// to be composited over a vibrant background via backdrop blur.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent — elevated dark-mode blue (>= 4.5:1 with white button text)
    pub const ACCENT: Color = Color::hex(0x0A74E6);
    pub const ACCENT_HOVER: Color = Color::hex(0x1680F2);
    pub const ACCENT_PRESSED: Color = Color::hex(0x0868D1);

    // Semantic colors — elevated for dark mode
    pub const SUCCESS: Color = Color::hex(0x30D158);
    pub const WARNING: Color = Color::hex(0xFF9F0A);
    pub const ERROR: Color = Color::hex(0xFF453A);
    pub const INFO: Color = Color::hex(0x64D2FF);

    // Text — pure white with alpha tiers for hierarchy
    pub const TEXT_PRIMARY: Color = Color::WHITE;
    pub const TEXT_SECONDARY: Color = Color::WHITE.with_alpha(0.65);
    pub const TEXT_TERTIARY: Color = Color::WHITE.with_alpha(0.42);

    // Backgrounds — solid dark fallback (the demo paints a gradient wallpaper on top).
    pub const BACKGROUND: Color = Color::hex(0x0E0E13);

    // Translucent surfaces — these are the heart of the theme.
    // SURFACE is the softer, more transparent layer for cards;
    // SURFACE_ELEVATED is denser for popovers / menus that need more legibility.
    pub const SURFACE: Color = Color::hex(0x1C1C24).with_alpha(0.55);
    pub const SURFACE_ELEVATED: Color = Color::hex(0x282830).with_alpha(0.72);

    // Inputs — slightly darker than surface so they recede inside cards.
    pub const INPUT_SURFACE: Color = Color::hex(0x14141C).with_alpha(0.60);

    // Hairline borders — white at low alpha for the inner edge highlight.
    pub const BORDER: Color = Color::WHITE.with_alpha(0.12);
    pub const BORDER_STRONG: Color = Color::WHITE.with_alpha(0.18);
    pub const DIVIDER: Color = Color::WHITE.with_alpha(0.08);

    // Focus — accent at high alpha (>= 3.0:1 over dark glass surface)
    pub const FOCUS_RING: Color = Color::hex(0x0A74E6).with_alpha(0.85);

    // Selection — accent at moderate alpha.
    pub const SELECTION: Color = Color::hex(0x0A74E6).with_alpha(0.30);

    // Hover background — solid accent blue. Items being pointed at need to
    // read at a glance over translucent glass; a faint white wash didn't.
    pub const HOVER_BACKGROUND: Color = ACCENT;
    // Press overlay still composites on top, so a translucent wash is fine.
    pub const PRESS_OVERLAY: Color = Color::WHITE.with_alpha(0.13);

    // Disabled states.
    pub const DISABLED_BG: Color = Color::WHITE.with_alpha(0.06);
    pub const DISABLED_TEXT: Color = Color::WHITE.with_alpha(0.30);
}

/// Glass theme — dark vibrancy with real backdrop-blurred surfaces.
#[derive(Debug, Clone)]
pub struct GlassTheme {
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

impl Default for GlassTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl GlassTheme {
    /// Creates a new Glass theme.
    pub fn new() -> Self {
        let radii = RadiusScale {
            none: 0.0,
            sm: 4.0,
            md: 6.0,
            lg: 10.0,
            xl: 14.0,
            full: 9999.0,
        };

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
                hover_overlay: palette::HOVER_BACKGROUND,
                press_overlay: palette::PRESS_OVERLAY,
                row_stripe: Color::srgba(1.0, 1.0, 1.0, 0.025),
            },
            spacing: SpacingScale::default(),
            radii,
            timing: ThemeTiming::default(),
            focus_ring: FocusRingTheme {
                color: palette::FOCUS_RING,
                danger_color: palette::ERROR.with_alpha(0.55),
                width: 2.5,
                ..Default::default()
            },
            button: ButtonTheme {
                corner_radius: radii.lg,
                primary_background: Some(palette::ACCENT),
                primary_hover: Some(palette::ACCENT_HOVER),
                primary_pressed: Some(palette::ACCENT_PRESSED),
                primary_text: Some(Color::WHITE),
                // Secondary buttons are translucent pills over the glass surface.
                secondary_background: Some(Color::srgba(1.0, 1.0, 1.0, 0.10)),
                secondary_text: Some(Color::WHITE),
                ghost_text_color: Some(palette::TEXT_PRIMARY),
                ghost_hover_background: Some(palette::HOVER_BACKGROUND),
                disabled_background: Some(palette::DISABLED_BG),
                disabled_text: Some(palette::DISABLED_TEXT),
                ..Default::default()
            },
            text_input: TextInputTheme {
                corner_radius: radii.md,
                background: Some(palette::INPUT_SURFACE),
                border_color: Some(palette::BORDER),
                focus_border_color: Some(palette::ACCENT),
                text_color: Some(palette::TEXT_PRIMARY),
                placeholder_color: Some(palette::TEXT_TERTIARY),
                selection_color: Some(palette::SELECTION),
                cursor_color: Some(palette::ACCENT),
                ..Default::default()
            },
            checkbox: CheckboxTheme {
                unchecked_background: Some(Color::srgba(1.0, 1.0, 1.0, 0.08)),
                unchecked_border: Some(palette::BORDER_STRONG),
                checked_background: Some(palette::ACCENT),
                check_color: Some(Color::WHITE),
                hover_background: Some(palette::HOVER_BACKGROUND),
                ..Default::default()
            },
            slider: SliderTheme {
                track_height: 4.0,
                track_radius: 2.0,
                track_background: Some(Color::srgba(1.0, 1.0, 1.0, 0.15)),
                track_fill: Some(palette::ACCENT),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 20.0,
                        color: Color::WHITE,
                        border_width: 0.5,
                        border_color: Color::srgba(0.0, 0.0, 0.0, 0.20),
                        shadow_softness: 5.0,
                        shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.35),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: None,
                    // On press, the thumb grows and becomes glass — you can see the
                    // track value through it.
                    pressed: Some(ThumbVisuals {
                        size: 26.0,
                        color: Color::TRANSPARENT,
                        border_width: 0.5,
                        border_color: Color::srgba(1.0, 1.0, 1.0, 0.25),
                        shadow_softness: 8.0,
                        shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.45),
                        shadow_offset: [0.0, 2.0],
                        material: ThumbMaterial::Glass {
                            blur_radius: 12.0,
                            tint: Color::srgba(1.0, 1.0, 1.0, 0.20),
                        },
                    }),
                    disabled: Some(ThumbVisuals {
                        size: 20.0,
                        color: Color::srgba(1.0, 1.0, 1.0, 0.20),
                        border_width: 0.5,
                        border_color: Color::srgba(1.0, 1.0, 1.0, 0.05),
                        shadow_softness: 2.0,
                        shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.20),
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
            // Cards are the measured regular glass, which draws no border
            // and no shadow at rest; the widget layers whatever is declared
            // here onto the material, so both stay zero.
            panel: PanelTheme {
                corner_radius: radii.xl,
                border_width: 0.0,
                background: Some(palette::SURFACE),
                border_color: Some(palette::BORDER),
                shadow: 0.0,
                shadow_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.40)),
                material: Some(Material::glass(GlassVariant::Regular, ColorScheme::Dark)),
                ..Default::default()
            },
            list: ListTheme {
                hover_background: Some(palette::HOVER_BACKGROUND),
                selected_background: Some(palette::ACCENT_PRESSED),
                selected_text: Some(Color::WHITE),
                ..Default::default()
            },
            // Menus are the measured menu surface: its own fill, a lighter
            // blur than a card, and (light appearance) a rim inside the
            // edge, all in the preset. The reference draws no outline and
            // no shadow around a menu, so none is declared here.
            // The highlight sits 5 px inside the menu and its corners are
            // concentric with the menu's: radius = 12.75 − 5. A hovered
            // item's shortcut goes fully white, like its label.
            menu: MenuTheme {
                corner_radius: 12.75,
                border_width: 0.0,
                padding: 5.0,
                shadow: 0.0,
                shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.50),
                background: Some(palette::SURFACE_ELEVATED),
                border_color: Some(palette::BORDER),
                material: Some(Material::glass(GlassVariant::Menu, ColorScheme::Dark)),

                item_height: 28.0,
                item_padding: 12.0,
                item_radius: 7.75,
                highlight_inset: 5.0,
                hover_background: Some(palette::HOVER_BACKGROUND),
                selected_background: Some(palette::ACCENT_PRESSED),
                selected_text: Some(Color::WHITE),

                shortcut_color: Some(palette::TEXT_TERTIARY),
                selected_shortcut_color: Some(Color::WHITE),
                chevron_color: Some(palette::TEXT_TERTIARY),
                selected_chevron_color: Some(Color::WHITE),

                separator_color: Some(palette::DIVIDER),
                section_color: Some(palette::TEXT_SECONDARY),
                ..Default::default()
            },
            // Menu bar: transparent strip; the active item gets a translucent pill.
            menu_bar: MenuBarTheme {
                background: Some(Color::TRANSPARENT),
                border_width: 0.0,
                title_color: Some(palette::TEXT_PRIMARY),
                active_background: Some(palette::ACCENT_PRESSED),
                active_text: Some(palette::TEXT_PRIMARY),
                hover_background: Some(palette::HOVER_BACKGROUND),
                ..Default::default()
            },
            // Select dropdowns reuse MenuThemeColors so they get the menu blur for free,
            // but Select also exposes its own background; mirror it for consistency.
            select: SelectTheme {
                ..Default::default()
            },
            scroll_view: ScrollViewTheme {
                track_color: Some(Color::TRANSPARENT),
                thumb_color: Some(Color::srgba(1.0, 1.0, 1.0, 0.30)),
                thumb_hover_color: Some(Color::srgba(1.0, 1.0, 1.0, 0.50)),
                ..Default::default()
            },
            tabs: TabsTheme {
                indicator_color: Some(palette::ACCENT),
                active_text: Some(palette::ACCENT),
                inactive_text: Some(palette::TEXT_SECONDARY),
                hover_background: Some(palette::HOVER_BACKGROUND),
                border_bottom: Some((1.0, palette::BORDER)),
                ..Default::default()
            },
            toast: ToastTheme {
                background: Some(palette::SURFACE_ELEVATED),
                text_color: Some(palette::TEXT_PRIMARY),
                shadow_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.50)),
                ..Default::default()
            },
            toggle: ToggleTheme {
                on_color: Some(palette::ACCENT),
                off_color: Some(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                knob_color: Some(Color::WHITE),
                track_border_width: 1.0,
                off_border_color: Some(palette::BORDER),
                ..Default::default()
            },
            radio: RadioTheme {
                unchecked_border: Some(palette::BORDER_STRONG),
                checked_border: Some(palette::ACCENT),
                dot_color: Some(Color::WHITE),
                ..Default::default()
            },
            progress: ProgressTheme {
                track_color: Some(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                fill_color: Some(palette::ACCENT),
                spinner_color: Some(palette::ACCENT),
                ..Default::default()
            },
            split_view: SplitViewTheme {
                divider_color: Some(palette::DIVIDER),
                divider_hover_color: Some(palette::ACCENT.with_alpha(0.35)),
                divider_drag_color: Some(palette::ACCENT),
                handle_color: Some(palette::TEXT_TERTIARY),
                ..Default::default()
            },
            table: TableTheme {
                // Table headers ride on top of the panel glass, so they want
                // their own subtle tint to separate from the body.
                header_background: Some(Color::srgba(1.0, 1.0, 1.0, 0.05)),
                header_text_color: Some(palette::TEXT_SECONDARY),
                border_color: Some(palette::DIVIDER),
                resize_handle_color: Some(palette::ACCENT.with_alpha(0.45)),
                sort_indicator_color: Some(palette::TEXT_SECONDARY),
                ..Default::default()
            },
            icon_button: IconButtonMetrics {
                hover_opacity: 0.12, // Brighter on dark glass
                ..Default::default()
            },
            widget_icons: None,
        }
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }
}

impl Theme for GlassTheme {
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
        super::HandleTheme::lollipop()
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme::round()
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

    /// Tooltips are the measured label surface: a capsule 26 px tall with
    /// circular ends, 14 px of side padding, and a pointer 18 wide by 6.5
    /// tall, its rim and its faint wide halo all in the material, so no
    /// shadow or border is layered on.
    fn tooltip_theme(&self) -> TooltipTheme {
        TooltipTheme {
            background: Some(palette::SURFACE_ELEVATED),
            text_color: Some(palette::TEXT_PRIMARY),
            padding_horizontal: 14.0,
            padding_vertical: 5.0,
            corner_radius: 13.0,
            shadow_level: ShadowLevel::None,
            arrow_size: 6.5,
            arrow_width: Some(18.0),
            border_width: 0.0,
            material: Some(Material::glass(GlassVariant::Tooltip, ColorScheme::Dark)),
            ..TooltipTheme::default()
        }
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
            .or_else(crate::icons::WidgetIcons::current)
    }

    fn set_widget_icons(&mut self, icons: crate::icons::WidgetIcons) {
        self.widget_icons = Some(icons);
    }

    /// Tells widgets that don't read `panel.glass_blur` directly to express
    /// elevation through backdrop blur. Panels still prefer the explicit
    /// `glass_blur` field but this is the right semantic answer for the theme.
    fn elevation_style(&self) -> ElevationStyle {
        ElevationStyle::Blur
    }

    /// Continuous-curvature superellipse corners for glass surfaces.
    fn control_shape(&self) -> ControlShape {
        ControlShape::Squircle {
            radius: self.radii.lg,
        }
    }

    fn shadow_preset(&self, level: ShadowLevel) -> ShadowPreset {
        // Shadows are a bit deeper here because surfaces are translucent —
        // they need a darker drop to read against the wallpaper behind them.
        match level {
            ShadowLevel::None => ShadowPreset::NONE,
            ShadowLevel::Xs => ShadowPreset {
                softness: 3.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.20),
                offset: [0.0, 0.5],
            },
            ShadowLevel::Sm => ShadowPreset {
                softness: 6.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.30),
                offset: [0.0, 1.5],
            },
            ShadowLevel::Md => ShadowPreset {
                softness: 12.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.40),
                offset: [0.0, 3.0],
            },
            ShadowLevel::Lg => ShadowPreset {
                softness: 20.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.45),
                offset: [0.0, 6.0],
            },
            ShadowLevel::Xl => ShadowPreset {
                softness: 32.0,
                color: Color::srgba(0.0, 0.0, 0.0, 0.55),
                offset: [0.0, 10.0],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_theme_creates() {
        let theme = GlassTheme::new();
        assert_eq!(theme.colors().primary.r, palette::ACCENT.r);
    }

    #[test]
    fn glass_theme_implements_trait() {
        let theme = GlassTheme::new();
        let _: &dyn Theme = &theme;
    }

    #[test]
    fn glass_panel_uses_backdrop_blur() {
        let theme = GlassTheme::new();
        let material = theme
            .panel()
            .material
            .clone()
            .expect("Glass theme panels must carry a glass material");
        assert!(
            material.backdrop_blur_radius() > 0.0,
            "Glass theme panel material must have a non-zero backdrop blur"
        );
    }

    /// The highlight's corners follow the menu's: the same centre of
    /// curvature, so the two arcs read as one shape, and a hovered item's
    /// shortcut is as white as its label.
    #[test]
    fn glass_menu_highlight_is_concentric_and_its_shortcut_goes_white() {
        let theme = GlassTheme::new();
        let menu = theme.menu();
        assert_eq!(menu.item_radius, menu.corner_radius - menu.highlight_inset);
        assert_eq!(menu.padding, menu.highlight_inset);
        assert_eq!(menu.selected_shortcut_color, Some(Color::WHITE));
        assert_eq!(menu.selected_text, Some(Color::WHITE));
    }

    /// A tooltip is the measured label surface, a 26 px capsule, with
    /// nothing the widget would layer over the material's own halo.
    #[test]
    fn glass_tooltip_is_the_label_surface() {
        let theme = GlassTheme::new();
        let tooltip = theme.tooltip_theme();
        let material = tooltip.material.clone().expect("material");
        assert_eq!(
            *material.quad(),
            *Material::glass(GlassVariant::Tooltip, ColorScheme::Dark).quad()
        );
        let line = theme.text_style(tooltip.text).line_height;
        assert_eq!(
            tooltip.corner_radius * 2.0,
            (line + 2.0 * tooltip.padding_vertical).round()
        );
        assert_eq!((tooltip.pointer_width(), tooltip.arrow_size), (18.0, 6.5));
        assert_eq!(tooltip.shadow_level, ShadowLevel::None);
        assert_eq!(tooltip.border_width, 0.0);
    }

    #[test]
    fn glass_menu_uses_backdrop_blur() {
        let theme = GlassTheme::new();
        let material = theme
            .menu()
            .material
            .clone()
            .expect("Glass theme menus must carry a glass material");
        assert!(
            material.backdrop_blur_radius() > 0.0,
            "Glass theme menu material must have a non-zero backdrop blur"
        );
    }

    #[test]
    fn glass_surfaces_are_translucent() {
        let theme = GlassTheme::new();
        // Cards translucent.
        assert!(
            theme.colors().surface.a < 1.0,
            "Glass surface should be semi-transparent"
        );
        // Popover layer translucent.
        assert!(
            theme.colors().surface_elevated.a < 1.0,
            "Glass elevated surface should be semi-transparent"
        );
    }

    #[test]
    fn glass_elevation_is_blur() {
        let theme = GlassTheme::new();
        assert_eq!(theme.elevation_style(), ElevationStyle::Blur);
    }

    #[test]
    fn glass_is_dark_theme() {
        let theme = GlassTheme::new();
        // Background fallback is very dark.
        assert!(theme.colors().background.luminance() < 0.05);
        // Text is white.
        assert!(theme.colors().text.luminance() > 0.9);
    }
}
