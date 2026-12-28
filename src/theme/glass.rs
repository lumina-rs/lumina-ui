//! Glass Theme — Light and dark modes built on measured backdrop-blurred glass surfaces.
//!
//! Where [`FrostedTheme`](super::FrostedTheme) and [`ObsidianTheme`](super::ObsidianTheme)
//! suggest glass through translucent fills, this theme maps Lumina's measured
//! [`Material::glass`] variants across the window's surface hierarchy:
//!
//! | Surface tier | Material | Role |
//! |---|---|---|
//! | Content / nested (`PanelVariant::Content`, `ShadowLevel::None \| Xs`) | Flat recessed fill (no blur) | Nested cards and grouped sections — prevents glass-on-glass stacking |
//! | Structural chrome (`PanelVariant::Default` `Sm`+, `PanelVariant::Chrome`) | [`GlassVariant::Regular`] | Sidebars, inspectors, primary floating cards |
//! | Media-overlaid chrome (`PanelVariant::Clear`, `Toolbar`, `StatusBar`) | [`GlassVariant::Clear`] | Toolbars, status bars, translucent palettes over rich content |
//! | Transient overlays (`PanelVariant::Elevated`, `Menu`, `Popover`, `Dialog`, `Toast`) | [`GlassVariant::Menu`] | Menus, popovers, dialogs, command palettes, notifications |
//! | Floating labels (`Tooltip`) | [`GlassVariant::Tooltip`] | Capsule tooltips with measured rim and soft halo |
//!
//! For the effect to be visible, the page background needs something behind
//! the glass to blur. The [`widgets_demo`](crate::example_scenes::widgets_demo)
//! example paints a gradient wallpaper behind both dark and light glass themes.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::theme::{GlassTheme, ThemeContext};
//!
//! // Follow the system's light/dark and contrast preferences automatically:
//! ThemeContext::set_current(ThemeContext::glass());
//!
//! // Or construct a specific appearance directly:
//! let dark = GlassTheme::dark();
//! let light = GlassTheme::light();
//! ```

use std::time::Duration;

use lumina::{Color, ColorScheme, GlassVariant, Material};

use super::{
    ButtonOrder, ButtonTheme, CheckboxTheme, ControlShape, DialogTheme, ElevationStyle,
    FocusRingTheme, IconButtonMetrics, InteractionStates, LabelTheme, ListTheme, MenuBarTheme,
    MenuTheme, MotionProfile, PanelTheme, PopoverTheme, ProgressTheme, RadioTheme, RadiusScale,
    ScrollOverscroll, ScrollViewTheme, SelectTheme, SeparatorStyle, ShadowLevel, ShadowPreset,
    SliderTheme, SpacingScale, SplitViewTheme, StatusBarTheme, TableTheme, TabsTheme,
    TextFieldVariant, TextInputTheme, TextTier, Theme, ThemeColors, ThemeTiming, ThumbMaterial,
    ThumbVisuals, ToastTheme, ToggleTheme, ToolbarTheme, TooltipTheme, TypeRamp, TypeScale,
    best_ink,
};

/// Light Glass theme color palette (default).
///
/// Bright translucent surfaces with crisp dark ink and subtle dark hairlines,
/// paired with `ColorScheme::Light` measured glass materials.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent — saturated light-mode blue (>= 4.5:1 with white button text and >= 3:1 on light glass)
    pub const ACCENT: Color = Color::hex(0x0066CC);
    pub const ACCENT_HOVER: Color = Color::hex(0x0058B3);
    pub const ACCENT_PRESSED: Color = Color::hex(0x004A99);

    // Semantic colors — deepened for >= 4.5:1 contrast on bright frosted surfaces
    pub const SUCCESS: Color = Color::hex(0x147A38);
    pub const WARNING: Color = Color::hex(0x9A5B00);
    pub const ERROR: Color = Color::hex(0xC81E1E);
    pub const INFO: Color = Color::hex(0x0066CC);

    // Text — high-contrast dark ink that stays legible over bright glass
    pub const TEXT_PRIMARY: Color = Color::hex(0x14141A);
    pub const TEXT_SECONDARY: Color = Color::hex(0x454552);
    pub const TEXT_TERTIARY: Color = Color::hex(0x636370);

    // Backgrounds — cool light neutral fallback when no wallpaper is present
    pub const BACKGROUND: Color = Color::hex(0xECEFF4);

    // Translucent surfaces — bright frosted fallbacks and recessed nested groups
    pub const SURFACE: Color = Color::WHITE.with_alpha(0.68);
    pub const SURFACE_ELEVATED: Color = Color::WHITE.with_alpha(0.84);
    pub const CONTENT_SURFACE: Color = Color::BLACK.with_alpha(0.045);

    // Inputs — crisp translucent wells
    pub const INPUT_SURFACE: Color = Color::WHITE.with_alpha(0.72);

    // Hairline borders — subtle dark strokes that hold edges on bright backdrops
    pub const BORDER: Color = Color::BLACK.with_alpha(0.11);
    pub const BORDER_STRONG: Color = Color::BLACK.with_alpha(0.18);
    pub const DIVIDER: Color = Color::BLACK.with_alpha(0.08);

    // Focus — accent at high alpha (>= 4.5:1 on light glass)
    pub const FOCUS_RING: Color = Color::hex(0x0066CC).with_alpha(0.85);

    // Selection — accent at gentle alpha
    pub const SELECTION: Color = Color::hex(0x0066CC).with_alpha(0.20);

    // Menu/item active highlight — solid accent blue for crisp menu focus.
    pub const HOVER_BACKGROUND: Color = ACCENT;
    // General translucent hover/press washes on bright glass
    pub const HOVER_OVERLAY: Color = Color::BLACK.with_alpha(0.06);
    pub const PRESS_OVERLAY: Color = Color::BLACK.with_alpha(0.11);

    // Disabled states
    pub const DISABLED_BG: Color = Color::BLACK.with_alpha(0.05);
    pub const DISABLED_TEXT: Color = Color::BLACK.with_alpha(0.35);
}

/// Dark Glass theme color palette.
///
/// Translucent, dark, with white-based hairline borders. Surfaces are designed
/// to be composited over a vibrant background via backdrop blur.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod dark_palette {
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

    // Backgrounds — solid dark fallback (demos paint a gradient wallpaper on top).
    pub const BACKGROUND: Color = Color::hex(0x0E0E13);

    // Translucent surfaces — fallback fills and non-blurring content groups.
    pub const SURFACE: Color = Color::hex(0x1C1C24).with_alpha(0.55);
    pub const SURFACE_ELEVATED: Color = Color::hex(0x282830).with_alpha(0.72);
    pub const CONTENT_SURFACE: Color = Color::WHITE.with_alpha(0.055);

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

    // Menu/item active highlight — solid accent blue for crisp menu focus.
    pub const HOVER_BACKGROUND: Color = ACCENT;
    // General translucent hover/press washes for toolbar items, segments,
    // ghost buttons, and rows on glass.
    pub const HOVER_OVERLAY: Color = Color::WHITE.with_alpha(0.10);
    pub const PRESS_OVERLAY: Color = Color::WHITE.with_alpha(0.16);

    // Disabled states.
    pub const DISABLED_BG: Color = Color::WHITE.with_alpha(0.06);
    pub const DISABLED_TEXT: Color = Color::WHITE.with_alpha(0.30);
}

/// Internal scheme token table shared by light and dark constructors.
struct Scheme {
    color_scheme: ColorScheme,
    accent: Color,
    accent_hover: Color,
    accent_pressed: Color,
    success: Color,
    warning: Color,
    error: Color,
    text_primary: Color,
    text_secondary: Color,
    text_tertiary: Color,
    background: Color,
    surface: Color,
    surface_elevated: Color,
    content_surface: Color,
    input_surface: Color,
    border: Color,
    border_strong: Color,
    divider: Color,
    focus_ring: Color,
    selection: Color,
    hover_overlay: Color,
    press_overlay: Color,
    disabled_bg: Color,
    disabled_text: Color,
    row_stripe: Color,
    secondary_btn_bg: Color,
    checkbox_unchecked_bg: Color,
    slider_track_bg: Color,
    toggle_off_bg: Color,
    progress_track_bg: Color,
    table_header_bg: Color,
    scrollbar_thumb: Color,
    scrollbar_thumb_hover: Color,
    shadow_color: Color,
    icon_hover_opacity: f32,
}

fn dark_scheme() -> Scheme {
    Scheme {
        color_scheme: ColorScheme::Dark,
        accent: dark_palette::ACCENT,
        accent_hover: dark_palette::ACCENT_HOVER,
        accent_pressed: dark_palette::ACCENT_PRESSED,
        success: dark_palette::SUCCESS,
        warning: dark_palette::WARNING,
        error: dark_palette::ERROR,
        text_primary: dark_palette::TEXT_PRIMARY,
        text_secondary: dark_palette::TEXT_SECONDARY,
        text_tertiary: dark_palette::TEXT_TERTIARY,
        background: dark_palette::BACKGROUND,
        surface: dark_palette::SURFACE,
        surface_elevated: dark_palette::SURFACE_ELEVATED,
        content_surface: dark_palette::CONTENT_SURFACE,
        input_surface: dark_palette::INPUT_SURFACE,
        border: dark_palette::BORDER,
        border_strong: dark_palette::BORDER_STRONG,
        divider: dark_palette::DIVIDER,
        focus_ring: dark_palette::FOCUS_RING,
        selection: dark_palette::SELECTION,
        hover_overlay: dark_palette::HOVER_OVERLAY,
        press_overlay: dark_palette::PRESS_OVERLAY,
        disabled_bg: dark_palette::DISABLED_BG,
        disabled_text: dark_palette::DISABLED_TEXT,
        row_stripe: Color::srgba(1.0, 1.0, 1.0, 0.025),
        secondary_btn_bg: Color::srgba(1.0, 1.0, 1.0, 0.11),
        checkbox_unchecked_bg: Color::srgba(1.0, 1.0, 1.0, 0.08),
        slider_track_bg: Color::srgba(1.0, 1.0, 1.0, 0.16),
        toggle_off_bg: Color::srgba(1.0, 1.0, 1.0, 0.16),
        progress_track_bg: Color::srgba(1.0, 1.0, 1.0, 0.12),
        table_header_bg: Color::srgba(1.0, 1.0, 1.0, 0.05),
        scrollbar_thumb: Color::srgba(1.0, 1.0, 1.0, 0.30),
        scrollbar_thumb_hover: Color::srgba(1.0, 1.0, 1.0, 0.50),
        shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.45),
        icon_hover_opacity: 0.12,
    }
}

fn light_scheme() -> Scheme {
    Scheme {
        color_scheme: ColorScheme::Light,
        accent: palette::ACCENT,
        accent_hover: palette::ACCENT_HOVER,
        accent_pressed: palette::ACCENT_PRESSED,
        success: palette::SUCCESS,
        warning: palette::WARNING,
        error: palette::ERROR,
        text_primary: palette::TEXT_PRIMARY,
        text_secondary: palette::TEXT_SECONDARY,
        text_tertiary: palette::TEXT_TERTIARY,
        background: palette::BACKGROUND,
        surface: palette::SURFACE,
        surface_elevated: palette::SURFACE_ELEVATED,
        content_surface: palette::CONTENT_SURFACE,
        input_surface: palette::INPUT_SURFACE,
        border: palette::BORDER,
        border_strong: palette::BORDER_STRONG,
        divider: palette::DIVIDER,
        focus_ring: palette::FOCUS_RING,
        selection: palette::SELECTION,
        hover_overlay: palette::HOVER_OVERLAY,
        press_overlay: palette::PRESS_OVERLAY,
        disabled_bg: palette::DISABLED_BG,
        disabled_text: palette::DISABLED_TEXT,
        row_stripe: Color::srgba(0.0, 0.0, 0.0, 0.025),
        secondary_btn_bg: Color::srgba(0.0, 0.0, 0.0, 0.06),
        checkbox_unchecked_bg: Color::srgba(1.0, 1.0, 1.0, 0.55),
        slider_track_bg: Color::srgba(0.0, 0.0, 0.0, 0.14),
        toggle_off_bg: Color::srgba(0.0, 0.0, 0.0, 0.15),
        progress_track_bg: Color::srgba(0.0, 0.0, 0.0, 0.10),
        table_header_bg: Color::srgba(0.0, 0.0, 0.0, 0.035),
        scrollbar_thumb: Color::srgba(0.0, 0.0, 0.0, 0.25),
        scrollbar_thumb_hover: Color::srgba(0.0, 0.0, 0.0, 0.45),
        shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.22),
        icon_hover_opacity: 0.08,
    }
}

/// Glass theme — light or dark vibrancy built on measured backdrop-blurred
/// surfaces across the panel, toolbar, overlay, and tooltip hierarchy.
#[derive(Debug, Clone)]
pub struct GlassTheme {
    fields: super::ThemeFields,
    scheme: ColorScheme,
}

impl Default for GlassTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl GlassTheme {
    /// Creates a new light Glass theme (alias for [`Self::light`]).
    pub fn new() -> Self {
        Self::light()
    }

    /// Creates a light Glass theme paired with `ColorScheme::Light` measured
    /// glass materials.
    pub fn light() -> Self {
        Self::from_scheme(light_scheme())
    }

    /// Creates a dark Glass theme paired with `ColorScheme::Dark` measured
    /// glass materials.
    pub fn dark() -> Self {
        Self::from_scheme(dark_scheme())
    }

    /// Creates a light Glass theme with a custom accent color propagated across
    /// interactive controls, focus rings, and selection states.
    pub fn with_accent(accent: Color) -> Self {
        let mut theme = Self::light();
        theme.apply_custom_accent(accent);
        theme
    }

    /// Creates a dark Glass theme with a custom accent color propagated across
    /// interactive controls, focus rings, and selection states.
    pub fn dark_with_accent(accent: Color) -> Self {
        let mut theme = Self::dark();
        theme.apply_custom_accent(accent);
        theme
    }

    /// Returns the color scheme (`Light` or `Dark`) of this glass theme.
    pub fn scheme(&self) -> ColorScheme {
        self.scheme
    }

    fn apply_custom_accent(&mut self, accent: Color) {
        let is_dark = self.scheme.is_dark();
        let text_primary = self.fields.colors.text;
        self.fields.apply_accent(accent, is_dark);
        let on_accent = best_ink(accent);
        self.fields.button.primary_text = Some(on_accent);
        // Keep secondary buttons neutral over glass instead of tinting their ink.
        self.fields.button.secondary_text = Some(text_primary);
        self.fields.list.selected_text = Some(on_accent);
        self.fields.menu.selected_text = Some(on_accent);
        self.fields.menu.selected_shortcut_color = Some(on_accent);
        self.fields.menu.selected_chevron_color = Some(on_accent);
        self.fields.menu_bar.active_background = Some(accent);
        self.fields.menu_bar.active_text = Some(on_accent);
        self.fields.checkbox.check_color = Some(on_accent);
    }

    fn from_scheme(s: Scheme) -> Self {
        let scheme = s.color_scheme;
        let is_dark = scheme.is_dark();
        let radii = RadiusScale::build(|r| {
            r.none = 0.0;
            r.sm = 4.0;
            r.md = 6.0;
            r.lg = 10.0;
            r.xl = 14.0;
            r.full = 9999.0;
        });

        let regular_glass = Material::glass(GlassVariant::Regular, scheme);
        let clear_glass = Material::glass(GlassVariant::Clear, scheme);
        let menu_glass = Material::glass(GlassVariant::Menu, scheme);

        let pressed_thumb_tint = if is_dark {
            Color::srgba(1.0, 1.0, 1.0, 0.20)
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.35)
        };
        let pressed_thumb_border = if is_dark {
            Color::srgba(1.0, 1.0, 1.0, 0.25)
        } else {
            Color::srgba(0.0, 0.0, 0.0, 0.16)
        };

        Self {
            scheme,
            fields: super::ThemeFields {
                colors: ThemeColors {
                    primary: s.accent,
                    secondary: s.text_secondary,
                    background: s.background,
                    surface: s.surface,
                    surface_elevated: s.surface_elevated,
                    text: s.text_primary,
                    text_secondary: s.text_secondary,
                    text_tertiary: s.text_tertiary,
                    disabled: s.disabled_bg,
                    error: s.error,
                    success: s.success,
                    warning: s.warning,
                    border: s.border,
                    divider: s.divider,
                    focus_ring: s.focus_ring,
                    selection: s.selection,
                    hover_overlay: s.hover_overlay,
                    press_overlay: s.press_overlay,
                    row_stripe: s.row_stripe,
                },
                spacing: SpacingScale::default(),
                radii,
                timing: ThemeTiming::default(),
                focus_ring: FocusRingTheme {
                    color: s.focus_ring,
                    danger_color: s.error.with_alpha(0.55),
                    width: 2.5,
                    ..Default::default()
                },
                button: ButtonTheme {
                    corner_radius: radii.lg,
                    primary_background: Some(s.accent),
                    primary_hover: Some(s.accent_hover),
                    primary_pressed: Some(s.accent_pressed),
                    primary_text: Some(Color::WHITE),
                    // Secondary buttons are translucent pills over the glass surface.
                    secondary_background: Some(s.secondary_btn_bg),
                    secondary_text: Some(s.text_primary),
                    ghost_text_color: Some(s.text_primary),
                    ghost_hover_background: Some(s.hover_overlay),
                    disabled_background: Some(s.disabled_bg),
                    disabled_text: Some(s.disabled_text),
                    ..Default::default()
                },
                text_input: TextInputTheme {
                    corner_radius: radii.md,
                    background: Some(s.input_surface),
                    border_color: Some(s.border),
                    focus_border_color: Some(s.accent),
                    text_color: Some(s.text_primary),
                    placeholder_color: Some(s.text_tertiary),
                    selection_color: Some(s.selection),
                    cursor_color: Some(s.accent),
                    ..Default::default()
                },
                checkbox: CheckboxTheme {
                    unchecked_background: Some(s.checkbox_unchecked_bg),
                    unchecked_border: Some(s.border_strong),
                    checked_background: Some(s.accent),
                    check_color: Some(Color::WHITE),
                    hover_background: Some(s.hover_overlay),
                    ..Default::default()
                },
                slider: SliderTheme {
                    track_height: 4.0,
                    track_radius: 2.0,
                    track_background: Some(s.slider_track_bg),
                    track_fill: Some(s.accent),
                    thumb: InteractionStates {
                        idle: ThumbVisuals {
                            size: 20.0,
                            color: Color::WHITE,
                            border_width: 0.5,
                            border_color: Color::srgba(0.0, 0.0, 0.0, 0.20),
                            shadow_softness: 5.0,
                            shadow_color: Color::srgba(
                                0.0,
                                0.0,
                                0.0,
                                if is_dark { 0.35 } else { 0.20 },
                            ),
                            shadow_offset: [0.0, 1.0],
                            material: ThumbMaterial::Solid,
                        },
                        hover: None,
                        // On press, the thumb grows and becomes glass so the track
                        // remains visible beneath the pointer.
                        pressed: Some(ThumbVisuals {
                            size: 26.0,
                            color: Color::TRANSPARENT,
                            border_width: 0.5,
                            border_color: pressed_thumb_border,
                            shadow_softness: 8.0,
                            shadow_color: Color::srgba(
                                0.0,
                                0.0,
                                0.0,
                                if is_dark { 0.45 } else { 0.25 },
                            ),
                            shadow_offset: [0.0, 2.0],
                            material: ThumbMaterial::Glass {
                                blur_radius: 12.0,
                                tint: pressed_thumb_tint,
                            },
                        }),
                        disabled: Some(ThumbVisuals {
                            size: 20.0,
                            color: s.disabled_bg,
                            border_width: 0.5,
                            border_color: s.divider,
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
                    color: Some(s.text_primary),
                    secondary_color: Some(s.text_secondary),
                },
                // Full 4-tier panel hierarchy:
                // - Content / nested (ShadowLevel::None | Xs): flat `content_surface` + 1px border (no blur)
                // - Default (Sm+) / Chrome: measured Regular glass (no border/shadow at rest)
                // - Clear: measured Clear glass for translucent overlays over rich media
                // - Elevated: measured Menu glass (denser fill + inner rim) for palettes/sheets
                panel: PanelTheme {
                    corner_radius: radii.xl,
                    border_width: 0.0,
                    background: Some(s.surface),
                    border_color: Some(s.border),
                    shadow: 0.0,
                    shadow_color: Some(s.shadow_color),
                    material: Some(regular_glass),
                    clear_material: Some(clear_glass),
                    elevated_material: Some(menu_glass.clone()),
                    content_background: Some(s.content_surface),
                    content_border_width: Some(1.0),
                    ..Default::default()
                },
                list: ListTheme {
                    item_radius: 7.0,
                    highlight_inset: 4.0,
                    hover_background: Some(s.hover_overlay),
                    selected_background: Some(s.accent_pressed),
                    selected_text: Some(Color::WHITE),
                    ..Default::default()
                },
                // Menus are the measured menu surface: its own fill, a lighter
                // blur than a card, and an inner rim band in the preset. The
                // highlight sits 5 px inside the menu with concentric corners
                // (`12.75 - 5 = 7.75`).
                menu: MenuTheme {
                    corner_radius: 12.75,
                    border_width: 0.0,
                    padding: 5.0,
                    shadow: 0.0,
                    shadow_color: s.shadow_color,
                    background: Some(s.surface_elevated),
                    border_color: Some(s.border),
                    material: Some(menu_glass.clone()),

                    item_height: 28.0,
                    item_padding: 12.0,
                    item_radius: 7.75,
                    highlight_inset: 5.0,
                    hover_background: Some(s.accent),
                    selected_background: Some(s.accent_pressed),
                    selected_text: Some(Color::WHITE),

                    shortcut_color: Some(s.text_tertiary),
                    selected_shortcut_color: Some(Color::WHITE),
                    chevron_color: Some(s.text_tertiary),
                    selected_chevron_color: Some(Color::WHITE),

                    separator_color: Some(s.divider),
                    section_color: Some(s.text_secondary),
                    ..Default::default()
                },
                // Menu bar: transparent strip; the active item gets an accent pill
                // and hovered items get a subtle glass wash.
                menu_bar: MenuBarTheme {
                    background: Some(Color::TRANSPARENT),
                    border_width: 0.0,
                    title_color: Some(s.text_primary),
                    active_background: Some(s.accent_pressed),
                    active_text: Some(Color::WHITE),
                    hover_background: Some(s.hover_overlay),
                    ..Default::default()
                },
                select: SelectTheme {
                    ..Default::default()
                },
                scroll_view: ScrollViewTheme {
                    track_color: Some(Color::TRANSPARENT),
                    thumb_color: Some(s.scrollbar_thumb),
                    thumb_hover_color: Some(s.scrollbar_thumb_hover),
                    ..Default::default()
                },
                tabs: TabsTheme {
                    indicator_color: Some(s.accent),
                    active_text: Some(s.accent),
                    inactive_text: Some(s.text_secondary),
                    hover_background: Some(s.hover_overlay),
                    border_bottom: Some((1.0, s.border)),
                    ..Default::default()
                },
                // Toasts float on the measured menu glass surface with its
                // inner rim; a soft ambient shadow separates them over busy backdrops.
                toast: ToastTheme {
                    corner_radius: radii.xl,
                    background: Some(s.surface_elevated),
                    text_color: Some(s.text_primary),
                    shadow: 12.0,
                    shadow_color: Some(s.shadow_color),
                    border_width: 0.0,
                    material: Some(menu_glass),
                    ..Default::default()
                },
                toggle: ToggleTheme {
                    on_color: Some(s.accent),
                    off_color: Some(s.toggle_off_bg),
                    knob_color: Some(Color::WHITE),
                    track_border_width: 1.0,
                    off_border_color: Some(s.border),
                    ..Default::default()
                },
                radio: RadioTheme {
                    unchecked_border: Some(s.border_strong),
                    checked_border: Some(s.accent),
                    dot_color: Some(s.accent),
                    ..Default::default()
                },
                progress: ProgressTheme {
                    track_color: Some(s.progress_track_bg),
                    fill_color: Some(s.accent),
                    spinner_color: Some(s.accent),
                    ..Default::default()
                },
                split_view: SplitViewTheme {
                    divider_color: Some(s.divider),
                    divider_hover_color: Some(s.accent.with_alpha(0.35)),
                    divider_drag_color: Some(s.accent),
                    handle_color: Some(s.text_tertiary),
                    ..Default::default()
                },
                table: TableTheme {
                    // Table headers ride on top of the panel glass, so they take
                    // a subtle tint to separate from body rows.
                    header_background: Some(s.table_header_bg),
                    header_text_color: Some(s.text_secondary),
                    border_color: Some(s.divider),
                    resize_handle_color: Some(s.accent.with_alpha(0.45)),
                    sort_indicator_color: Some(s.text_secondary),
                    ..Default::default()
                },
                icon_button: IconButtonMetrics {
                    hover_opacity: s.icon_hover_opacity,
                    ..Default::default()
                },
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

impl Theme for GlassTheme {
    super::delegate_theme_fields!(self.fields);

    fn selection_handles(&self) -> super::HandleTheme {
        super::HandleTheme::lollipop()
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme::round()
    }

    /// Tooltips are the measured label surface: a capsule 26 px tall with
    /// circular ends, 14 px of side padding, and a pointer 18 wide by 6.5
    /// tall, its rim and faint wide halo all in the material.
    fn tooltip_theme(&self) -> TooltipTheme {
        TooltipTheme {
            background: Some(self.fields.colors.surface_elevated),
            text_color: Some(self.fields.colors.text),
            padding_horizontal: 14.0,
            padding_vertical: 5.0,
            corner_radius: 13.0,
            shadow_level: ShadowLevel::None,
            arrow_size: 6.5,
            arrow_width: Some(18.0),
            border_width: 0.0,
            material: Some(Material::glass(GlassVariant::Tooltip, self.scheme)),
            ..TooltipTheme::default()
        }
    }

    /// Popovers share the measured menu glass surface and corner radius so
    /// every floating panel anchored to a control reads as one surface family.
    fn popover_theme(&self) -> PopoverTheme {
        PopoverTheme {
            background: Some(self.fields.colors.surface_elevated),
            border_width: 0.0,
            border_color: Some(self.fields.colors.border),
            corner_radius: 12.75,
            shadow_level: ShadowLevel::None,
            padding: 10.0,
            min_width: 0.0,
            material: Some(Material::glass(GlassVariant::Menu, self.scheme)),
        }
    }

    /// Dialogs float on the measured menu glass surface with its inner rim
    /// plus an ambient shadow separating the sheet from the modal scrim.
    fn dialog(&self) -> DialogTheme {
        DialogTheme {
            corner_radius: 16.0,
            background: Some(self.fields.colors.surface_elevated),
            border_color: Some(self.fields.colors.border),
            border_width: 0.0,
            shadow: 20.0,
            material: Some(Material::glass(GlassVariant::Menu, self.scheme)),
            ..DialogTheme::default()
        }
    }

    /// Toolbars use the lighter `Clear` glass variant so scrolling content
    /// remains softly legible behind the bar.
    fn toolbar(&self) -> ToolbarTheme {
        ToolbarTheme {
            background: Some(self.fields.colors.surface),
            border_width: 1.0,
            border_color: Some(self.fields.colors.divider),
            item_radius: 8.0,
            active_background: Some(self.fields.colors.selection),
            active_text: Some(self.fields.colors.text),
            material: Some(Material::glass(GlassVariant::Clear, self.scheme)),
            ..ToolbarTheme::default()
        }
    }

    /// Status bars match toolbars on the lighter `Clear` glass variant with a
    /// hairline top rule.
    fn status_bar(&self) -> StatusBarTheme {
        StatusBarTheme {
            background: Some(self.fields.colors.surface),
            border_width: 1.0,
            border_color: Some(self.fields.colors.divider),
            text_color: Some(self.fields.colors.text_secondary),
            material: Some(Material::glass(GlassVariant::Clear, self.scheme)),
            ..StatusBarTheme::default()
        }
    }

    /// Elevation is expressed through backdrop blur across glass surfaces.
    fn elevation_style(&self) -> ElevationStyle {
        ElevationStyle::Blur
    }

    /// Continuous-curvature superellipse corners for glass controls.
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

    /// Compact 13pt desktop control/body ramp with clear display hierarchy.
    fn type_scale(&self) -> TypeScale {
        TypeScale::build(|t| {
            t.ramp = TypeRamp::neutral()
                .with_size(TextTier::Display, 26.0)
                .with_size(TextTier::Title, 22.0)
                .with_size(TextTier::Subtitle, 17.0)
                .with_size(TextTier::Heading, 15.0)
                .with_size(TextTier::Subheading, 13.0)
                .with_size(TextTier::Body, 13.0)
                .with_size(TextTier::Control, 13.0)
                .with_size(TextTier::Callout, 12.0)
                .with_size(TextTier::Caption, 12.0)
                .with_size(TextTier::Footnote, 10.0);
        })
    }

    /// Responsive spring with subtle settle elasticity for floating glass chrome.
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile::build(|m| {
            m.spring_duration = Duration::from_millis(240);
            m.spring_bounce = 0.12;
        })
    }

    fn shadow_preset(&self, level: ShadowLevel) -> ShadowPreset {
        let dark = self.scheme.is_dark();
        match level {
            ShadowLevel::None => ShadowPreset::NONE,
            ShadowLevel::Xs => ShadowPreset {
                softness: 3.0,
                color: Color::srgba(0.0, 0.0, 0.0, if dark { 0.20 } else { 0.08 }),
                offset: [0.0, 0.5],
            },
            ShadowLevel::Sm => ShadowPreset {
                softness: 6.0,
                color: Color::srgba(0.0, 0.0, 0.0, if dark { 0.30 } else { 0.12 }),
                offset: [0.0, 1.5],
            },
            ShadowLevel::Md => ShadowPreset {
                softness: 12.0,
                color: Color::srgba(0.0, 0.0, 0.0, if dark { 0.40 } else { 0.16 }),
                offset: [0.0, 3.0],
            },
            ShadowLevel::Lg => ShadowPreset {
                softness: 20.0,
                color: Color::srgba(0.0, 0.0, 0.0, if dark { 0.45 } else { 0.20 }),
                offset: [0.0, 6.0],
            },
            ShadowLevel::Xl => ShadowPreset {
                softness: 32.0,
                color: Color::srgba(0.0, 0.0, 0.0, if dark { 0.55 } else { 0.26 }),
                offset: [0.0, 10.0],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeContext;
    use crate::widgets::{PanelVariant, panel};
    use lumina::ViewTree;

    fn panel_quad(view: lumina::View) -> lumina::Quad {
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        tree.generate_quads()
            .into_iter()
            .next()
            .expect("the panel draws a quad")
    }

    #[test]
    fn glass_theme_creates() {
        let theme = GlassTheme::new();
        assert_eq!(theme.scheme(), ColorScheme::Light);
        assert_eq!(
            theme.colors().primary.linear_r(),
            palette::ACCENT.linear_r()
        );
    }

    #[test]
    fn glass_theme_dark_creates() {
        let theme = GlassTheme::dark();
        assert_eq!(theme.scheme(), ColorScheme::Dark);
        assert_eq!(
            theme.colors().primary.linear_r(),
            dark_palette::ACCENT.linear_r()
        );
        assert!(theme.colors().background.luminance() < 0.05);
        assert!(theme.colors().text.luminance() > 0.9);
    }

    #[test]
    fn glass_theme_light_creates() {
        let theme = GlassTheme::light();
        assert_eq!(theme.scheme(), ColorScheme::Light);
        assert!(theme.colors().background.luminance() > 0.7);
        assert!(theme.colors().text.luminance() < 0.05);
    }

    #[test]
    fn glass_theme_implements_trait() {
        let dark = GlassTheme::dark();
        let light = GlassTheme::light();
        let _: &dyn Theme = &dark;
        let _: &dyn Theme = &light;
    }

    #[test]
    fn glass_panel_uses_backdrop_blur() {
        for theme in [GlassTheme::dark(), GlassTheme::light()] {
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
    }

    /// All four panel tiers resolve to distinct surfaces so nested cards do
    /// not double-blur and Clear/Elevated panels use their own glass variants.
    #[test]
    fn glass_panel_hierarchy_distinguishes_all_four_tiers() {
        for (scheme, theme) in [
            (ColorScheme::Dark, GlassTheme::dark()),
            (ColorScheme::Light, GlassTheme::light()),
        ] {
            // Content tier (and ShadowLevel::None/Xs) stays flat with a 1px hairline border.
            for content_view in [
                panel()
                    .theme(&theme)
                    .variant(PanelVariant::Content)
                    .build(vec![]),
                panel()
                    .theme(&theme)
                    .elevation(ShadowLevel::None)
                    .build(vec![]),
                panel()
                    .theme(&theme)
                    .elevation(ShadowLevel::Xs)
                    .build(vec![]),
            ] {
                let quad = panel_quad(content_view);
                assert!(
                    !quad.style.backdrop,
                    "{scheme:?}: content panel must not blur"
                );
                assert!(
                    quad.style
                        .inline_material
                        .as_ref()
                        .is_none_or(|m| m.quad().backdrop_blur_enabled == 0),
                    "{scheme:?}: content panel must not attach a glass backdrop material"
                );
            }

            // Chrome / default Sm uses Regular glass.
            let chrome_quad = panel_quad(
                panel()
                    .theme(&theme)
                    .variant(PanelVariant::Chrome)
                    .build(vec![]),
            );
            assert_eq!(
                chrome_quad
                    .style
                    .inline_material
                    .as_ref()
                    .expect("chrome material")
                    .quad(),
                Material::glass(GlassVariant::Regular, scheme).quad()
            );

            // Clear uses Clear glass.
            let clear_quad = panel_quad(
                panel()
                    .theme(&theme)
                    .variant(PanelVariant::Clear)
                    .build(vec![]),
            );
            assert_eq!(
                clear_quad
                    .style
                    .inline_material
                    .as_ref()
                    .expect("clear material")
                    .quad(),
                Material::glass(GlassVariant::Clear, scheme).quad()
            );

            // Elevated uses Menu glass (denser fill + inner rim).
            let elevated_quad = panel_quad(
                panel()
                    .theme(&theme)
                    .variant(PanelVariant::Elevated)
                    .build(vec![]),
            );
            assert_eq!(
                elevated_quad
                    .style
                    .inline_material
                    .as_ref()
                    .expect("elevated material")
                    .quad(),
                Material::glass(GlassVariant::Menu, scheme).quad()
            );
        }
    }

    /// Overlays and bars each carry their measured glass material for the
    /// theme's scheme.
    #[test]
    fn glass_overlays_and_bars_carry_scheme_matched_materials() {
        for (scheme, theme) in [
            (ColorScheme::Dark, GlassTheme::dark()),
            (ColorScheme::Light, GlassTheme::light()),
        ] {
            let expected_menu = Material::glass(GlassVariant::Menu, scheme);
            let expected_clear = Material::glass(GlassVariant::Clear, scheme);
            let expected_tooltip = Material::glass(GlassVariant::Tooltip, scheme);

            assert_eq!(
                theme
                    .menu()
                    .material
                    .as_ref()
                    .expect("menu material")
                    .quad(),
                expected_menu.quad()
            );
            assert_eq!(
                theme
                    .popover_theme()
                    .material
                    .as_ref()
                    .expect("popover material")
                    .quad(),
                expected_menu.quad()
            );
            assert_eq!(
                theme
                    .dialog()
                    .material
                    .as_ref()
                    .expect("dialog material")
                    .quad(),
                expected_menu.quad()
            );
            assert_eq!(
                theme
                    .toast()
                    .material
                    .as_ref()
                    .expect("toast material")
                    .quad(),
                expected_menu.quad()
            );
            assert_eq!(
                theme
                    .toolbar()
                    .material
                    .as_ref()
                    .expect("toolbar material")
                    .quad(),
                expected_clear.quad()
            );
            assert_eq!(
                theme
                    .status_bar()
                    .material
                    .as_ref()
                    .expect("status bar material")
                    .quad(),
                expected_clear.quad()
            );
            assert_eq!(
                theme
                    .tooltip_theme()
                    .material
                    .as_ref()
                    .expect("tooltip material")
                    .quad(),
                expected_tooltip.quad()
            );
        }
    }

    /// General hover overlay is a translucent wash rather than an opaque accent
    /// block, while menu hover keeps the crisp accent highlight.
    #[test]
    fn glass_hover_overlay_is_translucent_while_menu_hover_is_accent() {
        for theme in [GlassTheme::dark(), GlassTheme::light()] {
            assert!(
                theme.colors().hover_overlay.alpha() < 0.25,
                "hover_overlay must be a subtle wash, got alpha {}",
                theme.colors().hover_overlay.alpha()
            );
            assert_eq!(theme.menu().hover_background, Some(theme.colors().primary));
        }
    }

    /// The highlight's corners follow the menu's: the same centre of
    /// curvature, so the two arcs read as one shape, and a hovered item's
    /// shortcut is as white as its label.
    #[test]
    fn glass_menu_highlight_is_concentric_and_its_shortcut_goes_white() {
        for theme in [GlassTheme::dark(), GlassTheme::light()] {
            let menu = theme.menu();
            assert_eq!(menu.item_radius, menu.corner_radius - menu.highlight_inset);
            assert_eq!(menu.padding, menu.highlight_inset);
            assert_eq!(menu.selected_shortcut_color, Some(Color::WHITE));
            assert_eq!(menu.selected_text, Some(Color::WHITE));
        }
    }

    /// A tooltip is the measured label surface, a 26 px capsule, with
    /// nothing the widget would layer over the material's own halo.
    #[test]
    fn glass_tooltip_is_the_label_surface() {
        for (scheme, theme) in [
            (ColorScheme::Dark, GlassTheme::dark()),
            (ColorScheme::Light, GlassTheme::light()),
        ] {
            let tooltip = theme.tooltip_theme();
            let material = tooltip.material.clone().expect("material");
            assert_eq!(
                *material.quad(),
                *Material::glass(GlassVariant::Tooltip, scheme).quad()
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
    }

    #[test]
    fn glass_with_accent_propagates_in_both_modes() {
        let accent = Color::hex(0xD946EF);
        for theme in [
            GlassTheme::with_accent(accent),
            GlassTheme::dark_with_accent(accent),
        ] {
            assert_eq!(theme.colors().primary, accent);
            assert_eq!(theme.button().primary_background, Some(accent));
            assert_eq!(theme.menu().hover_background, Some(accent));
            assert_eq!(theme.toggle().on_color, Some(accent));
            assert_eq!(theme.button().secondary_text, Some(theme.colors().text));
        }
    }

    #[test]
    fn glass_context_pairs_light_and_dark() {
        let ctx = ThemeContext::glass();
        let light = ctx.light_theme();
        let dark = ctx.dark_theme();
        assert!(light.colors().background.luminance() > 0.7);
        assert!(dark.colors().background.luminance() < 0.05);
        assert_eq!(light.elevation_style(), ElevationStyle::Blur);
        assert_eq!(dark.elevation_style(), ElevationStyle::Blur);
    }

    #[test]
    fn glass_surfaces_are_translucent() {
        for theme in [GlassTheme::dark(), GlassTheme::light()] {
            assert!(
                theme.colors().surface.alpha() < 1.0,
                "Glass surface should be semi-transparent"
            );
            assert!(
                theme.colors().surface_elevated.alpha() < 1.0,
                "Glass elevated surface should be semi-transparent"
            );
        }
    }

    #[test]
    fn glass_elevation_is_blur() {
        assert_eq!(GlassTheme::dark().elevation_style(), ElevationStyle::Blur);
        assert_eq!(GlassTheme::light().elevation_style(), ElevationStyle::Blur);
    }

    #[test]
    fn glass_defaults_to_light_theme() {
        let theme = GlassTheme::new();
        assert!(theme.colors().background.luminance() > 0.7);
        assert!(theme.colors().text.luminance() < 0.05);
    }
}
