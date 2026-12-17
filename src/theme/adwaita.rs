//! Adwaita Theme — GNOME / libadwaita's flat, tonal control language.
//!
//! Adwaita builds hierarchy through calm tonal surfaces and generous radii
//! rather than borders or gloss. Standard controls are borderless translucent
//! fills that step darker (Light) or lighter (Dark) on pointer hover and press;
//! primary (`.suggested-action`) and danger (`.destructive-action`) buttons
//! take solid semantic fills with white ink; text entries use filled wells
//! with a 2px keyboard focus outline; cards, menus, and popovers float on
//! 12px-rounded surfaces (`15px` for dialogs).
//!
//! Like Breeze and Windows 11, Adwaita ships as a native light/dark pair that
//! slots directly into a [`ThemeContext`](super::ThemeContext):
//!
//! - [`AdwaitaTheme::new`] — **Adwaita Light** (libadwaita cool-neutral light).
//! - [`AdwaitaTheme::dark`] — **Adwaita Dark** (libadwaita cool-neutral dark).
//!
//! # Color Palette (libadwaita 1.7+ / GNOME HIG)
//!
//! | Token | Light | Dark |
//! |-------|-------|------|
//! | Accent (`--accent-blue`) | #3584E4 (white ink) | #3584E4 (white ink) |
//! | Window body (`--window-bg-color`) | #FAFAFB | #222226 |
//! | Card / panel surface | #FFFFFF | #303035 |
//! | Popover / dialog (`--popover-bg-color`) | #FFFFFF | #38383D |
//! | Tonal control fill | #E6E6E9 | #3E3E44 |
//! | Text / secondary | #2E2E33 / #63636A | #FFFFFF / #ABABB3 |
//! | Destructive / error | #E01B24 | #C01C28 (fill) / #FF7B63 (ink) |
//! | Warning / success | #9C6E03 / #26A269 | #F8E45C / #57E389 |

use std::time::Duration;

use lumina::Color;

use super::{
    ButtonOrder, ButtonTheme, CheckboxTheme, ControlShape, Density, DialogTheme, ElevationStyle,
    FocusRingTheme, IconButtonMetrics, InteractionFeedback, InteractionStates, LabelTheme,
    ListTheme, MenuBarTheme, MenuTheme, MotionProfile, PanelTheme, PopoverTheme, ProgressTheme,
    RadioTheme, RadiusScale, ScrollOverscroll, ScrollViewTheme, SelectTheme, SeparatorStyle,
    SliderTheme, SpacingScale, SplitViewTheme, TableTheme, TabsTheme, TextFieldVariant,
    TextInputTheme, TextTier, Theme, ThemeColors, ThemeTiming, ThumbMaterial, ThumbVisuals,
    ToastTheme, ToggleTheme, TooltipTheme, TypeRamp, TypeScale,
};

/// Adwaita (libadwaita 1.7+ / GNOME HIG) color palette, both modes.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Accent — GNOME blue_3 (`--accent-blue`), shared fill across both modes.
    pub const ACCENT: Color = Color::hex(0x3584E4);
    /// Suggested-action hover (`color-mix(in srgb, white 10%, #3584e4)`).
    pub const ACCENT_HOVER: Color = Color::hex(0x4990E7);
    /// Suggested-action active (`color-mix(in srgb, black 20%, #3584e4)`).
    pub const ACCENT_PRESSED: Color = Color::hex(0x2A6AB6);
    pub const ON_ACCENT: Color = Color::WHITE;

    // Adwaita Light — cool-neutral surface ramp (`_defaults.scss`).
    pub const LIGHT_BACKGROUND: Color = Color::hex(0xFAFAFB); // --window-bg-color
    pub const LIGHT_SURFACE: Color = Color::WHITE; // --view-bg-color / --card-bg-color
    pub const LIGHT_SURFACE_ALT: Color = Color::hex(0xF4F4F6);
    pub const LIGHT_SURFACE_ELEVATED: Color = Color::WHITE; // --popover-bg-color / --dialog-bg-color
    pub const LIGHT_SIDEBAR: Color = Color::hex(0xEBEBED); // --sidebar-bg-color
    pub const LIGHT_CONTROL_FILL: Color = Color::hex(0xE6E6E9); // rgba(0,0,6,0.08) over #FAFAFB
    pub const LIGHT_CONTROL_HOVER: Color = Color::hex(0xDCDCE0); // rgba(0,0,6,0.12)
    pub const LIGHT_CONTROL_PRESSED: Color = Color::hex(0xCECED3); // rgba(0,0,6,0.18)
    pub const LIGHT_SUBTLE_HOVER: Color = Color::hex(0xECECEF); // rgba(0,0,6,0.06)
    pub const LIGHT_SUBTLE_PRESSED: Color = Color::hex(0xDFDFE3); // rgba(0,0,6,0.11)
    pub const LIGHT_DISABLED_BG: Color = Color::hex(0xEFEFF1);
    pub const LIGHT_TEXT: Color = Color::hex(0x2E2E33); // --window-fg-color
    pub const LIGHT_TEXT_SECONDARY: Color = Color::hex(0x63636A); // dim label (>= 4.5:1 AA)
    pub const LIGHT_TEXT_TERTIARY: Color = Color::hex(0x7A7A82);
    pub const LIGHT_BORDER: Color = Color::hex(0xD7D7DC); // rgba(0,0,6,0.15)
    pub const LIGHT_DIVIDER: Color = Color::hex(0xE3E3E7); // rgba(0,0,6,0.10)
    pub const LIGHT_STRONG_BORDER: Color = Color::hex(0x8B8B94); // check/radio unchecked rim
    pub const LIGHT_GROOVE: Color = Color::hex(0xD8D8DD); // slider/progress/switch off trough
    pub const LIGHT_SCROLL: Color = Color::hex(0xAEAEB4);
    pub const LIGHT_SCROLL_HOVER: Color = Color::hex(0x898991);
    pub const LIGHT_TOOLTIP_BG: Color = Color::hex(0x222226); // GNOME tooltips stay dark in light mode
    pub const LIGHT_TOAST_BG: Color = Color::hex(0x303034); // AdwToast dark pill

    // Adwaita Dark — cool-neutral dark ramp (`_defaults.scss`).
    pub const DARK_BACKGROUND: Color = Color::hex(0x222226); // --window-bg-color
    pub const DARK_VIEW: Color = Color::hex(0x1D1D20); // --view-bg-color
    pub const DARK_SURFACE: Color = Color::hex(0x303035); // --card-bg-color over #222226
    pub const DARK_SURFACE_ALT: Color = Color::hex(0x29292E);
    pub const DARK_SURFACE_ELEVATED: Color = Color::hex(0x38383D); // --popover-bg-color / --dialog-bg-color
    pub const DARK_SIDEBAR: Color = Color::hex(0x2B2B30); // --sidebar-bg-color
    pub const DARK_CONTROL_FILL: Color = Color::hex(0x3E3E44); // tonal button/entry fill (legible on window & cards)
    pub const DARK_CONTROL_HOVER: Color = Color::hex(0x4A4A51);
    pub const DARK_CONTROL_PRESSED: Color = Color::hex(0x585860);
    pub const DARK_SUBTLE_HOVER: Color = Color::hex(0x34343A); // rgba(255,255,255,0.07)
    pub const DARK_SUBTLE_PRESSED: Color = Color::hex(0x424249); // rgba(255,255,255,0.14)
    pub const DARK_DISABLED_BG: Color = Color::hex(0x2B2B30);
    pub const DARK_TEXT: Color = Color::WHITE; // --window-fg-color
    pub const DARK_TEXT_SECONDARY: Color = Color::hex(0xABABB3); // dim label (>= 5.8:1 AA)
    pub const DARK_TEXT_TERTIARY: Color = Color::hex(0x8A8A94);
    pub const DARK_BORDER: Color = Color::hex(0x47474E); // rgba(255,255,255,0.15)
    pub const DARK_DIVIDER: Color = Color::hex(0x38383F); // rgba(255,255,255,0.10)
    pub const DARK_STRONG_BORDER: Color = Color::hex(0x7E7E88); // check/radio unchecked rim
    pub const DARK_GROOVE: Color = Color::hex(0x45454C); // slider/progress/switch off trough
    pub const DARK_SCROLL: Color = Color::hex(0x686870);
    pub const DARK_SCROLL_HOVER: Color = Color::hex(0x888892);
    pub const DARK_TOOLTIP_BG: Color = Color::hex(0x161619);
    pub const DARK_TOAST_BG: Color = Color::hex(0x3A3A40);

    // Semantic colors (GNOME HIG / libadwaita).
    pub const LIGHT_ERROR: Color = Color::hex(0xE01B24); // red_3 (--destructive-bg-color light)
    pub const LIGHT_DESTRUCTIVE_HOVER: Color = Color::hex(0xE5323B);
    pub const LIGHT_DESTRUCTIVE_PRESSED: Color = Color::hex(0xB8151D);
    pub const LIGHT_SUCCESS: Color = Color::hex(0x26A269); // green_5
    pub const LIGHT_WARNING: Color = Color::hex(0x9C6E03); // yellow_5 darkened for AA on light

    pub const DARK_ERROR: Color = Color::hex(0xFF7B63); // --error-color dark (high-contrast ink)
    pub const DARK_DESTRUCTIVE: Color = Color::hex(0xC01C28); // red_4 (--destructive-bg-color dark)
    pub const DARK_DESTRUCTIVE_HOVER: Color = Color::hex(0xD12B37);
    pub const DARK_DESTRUCTIVE_PRESSED: Color = Color::hex(0x9E1620);
    pub const DARK_SUCCESS: Color = Color::hex(0x57E389); // green_2 (--success-color dark)
    pub const DARK_WARNING: Color = Color::hex(0xF8E45C); // yellow_2 (--warning-color dark)
}

/// Resolved per-mode palette values for [`AdwaitaTheme`].
struct Scheme {
    background: Color,
    surface: Color,
    surface_alt: Color,
    surface_elevated: Color,
    sidebar: Color,
    control_fill: Color,
    control_hover: Color,
    control_pressed: Color,
    subtle_hover: Color,
    subtle_pressed: Color,
    disabled_bg: Color,
    text: Color,
    text_secondary: Color,
    text_tertiary: Color,
    border: Color,
    divider: Color,
    strong_border: Color,
    groove: Color,
    scroll: Color,
    scroll_hover: Color,
    tooltip_bg: Color,
    toast_bg: Color,
    error: Color,
    destructive_bg: Color,
    destructive_hover: Color,
    destructive_pressed: Color,
    success: Color,
    warning: Color,
    card_shadow: f32,
    knob_border: Color,
    knob_shadow_alpha: f32,
    toast_shadow_alpha: f32,
}

fn light() -> Scheme {
    Scheme {
        background: palette::LIGHT_BACKGROUND,
        surface: palette::LIGHT_SURFACE,
        surface_alt: palette::LIGHT_SURFACE_ALT,
        surface_elevated: palette::LIGHT_SURFACE_ELEVATED,
        sidebar: palette::LIGHT_SIDEBAR,
        control_fill: palette::LIGHT_CONTROL_FILL,
        control_hover: palette::LIGHT_CONTROL_HOVER,
        control_pressed: palette::LIGHT_CONTROL_PRESSED,
        subtle_hover: palette::LIGHT_SUBTLE_HOVER,
        subtle_pressed: palette::LIGHT_SUBTLE_PRESSED,
        disabled_bg: palette::LIGHT_DISABLED_BG,
        text: palette::LIGHT_TEXT,
        text_secondary: palette::LIGHT_TEXT_SECONDARY,
        text_tertiary: palette::LIGHT_TEXT_TERTIARY,
        border: palette::LIGHT_BORDER,
        divider: palette::LIGHT_DIVIDER,
        strong_border: palette::LIGHT_STRONG_BORDER,
        groove: palette::LIGHT_GROOVE,
        scroll: palette::LIGHT_SCROLL,
        scroll_hover: palette::LIGHT_SCROLL_HOVER,
        tooltip_bg: palette::LIGHT_TOOLTIP_BG,
        toast_bg: palette::LIGHT_TOAST_BG,
        error: palette::LIGHT_ERROR,
        destructive_bg: palette::LIGHT_ERROR,
        destructive_hover: palette::LIGHT_DESTRUCTIVE_HOVER,
        destructive_pressed: palette::LIGHT_DESTRUCTIVE_PRESSED,
        success: palette::LIGHT_SUCCESS,
        warning: palette::LIGHT_WARNING,
        card_shadow: 2.0,
        knob_border: Color::BLACK.with_alpha(0.14),
        knob_shadow_alpha: 0.22,
        toast_shadow_alpha: 0.26,
    }
}

fn dark() -> Scheme {
    Scheme {
        background: palette::DARK_BACKGROUND,
        surface: palette::DARK_SURFACE,
        surface_alt: palette::DARK_SURFACE_ALT,
        surface_elevated: palette::DARK_SURFACE_ELEVATED,
        sidebar: palette::DARK_SIDEBAR,
        control_fill: palette::DARK_CONTROL_FILL,
        control_hover: palette::DARK_CONTROL_HOVER,
        control_pressed: palette::DARK_CONTROL_PRESSED,
        subtle_hover: palette::DARK_SUBTLE_HOVER,
        subtle_pressed: palette::DARK_SUBTLE_PRESSED,
        disabled_bg: palette::DARK_DISABLED_BG,
        text: palette::DARK_TEXT,
        text_secondary: palette::DARK_TEXT_SECONDARY,
        text_tertiary: palette::DARK_TEXT_TERTIARY,
        border: palette::DARK_BORDER,
        divider: palette::DARK_DIVIDER,
        strong_border: palette::DARK_STRONG_BORDER,
        groove: palette::DARK_GROOVE,
        scroll: palette::DARK_SCROLL,
        scroll_hover: palette::DARK_SCROLL_HOVER,
        tooltip_bg: palette::DARK_TOOLTIP_BG,
        toast_bg: palette::DARK_TOAST_BG,
        error: palette::DARK_ERROR,
        destructive_bg: palette::DARK_DESTRUCTIVE,
        destructive_hover: palette::DARK_DESTRUCTIVE_HOVER,
        destructive_pressed: palette::DARK_DESTRUCTIVE_PRESSED,
        success: palette::DARK_SUCCESS,
        warning: palette::DARK_WARNING,
        card_shadow: 0.0,
        knob_border: Color::BLACK.with_alpha(0.30),
        knob_shadow_alpha: 0.40,
        toast_shadow_alpha: 0.45,
    }
}

// =============================================================================
// Theme
// =============================================================================

/// GNOME / libadwaita (Adwaita) theme.
///
/// See the [module documentation](self) for the cool-neutral palette and
/// borderless tonal control anatomy.
#[derive(Debug, Clone)]
pub struct AdwaitaTheme {
    fields: super::ThemeFields,
    /// True when this instance was built by [`dark()`](Self::dark).
    dark_mode: bool,
}

impl Default for AdwaitaTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl AdwaitaTheme {
    /// Creates **Adwaita Light**, GNOME's default light appearance.
    pub fn new() -> Self {
        Self::with(&light(), false)
    }

    /// Creates **Adwaita Dark**. Pairs with [`new()`](Self::new) in a
    /// [`ThemeContext`](super::ThemeContext) for OS light/dark switching.
    pub fn dark() -> Self {
        Self::with(&dark(), true)
    }

    fn with(s: &Scheme, dark_mode: bool) -> Self {
        let accent = palette::ACCENT;
        let on_accent = palette::ON_ACCENT;
        Self {
            fields: super::ThemeFields {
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
                    divider: s.divider,
                    focus_ring: accent,
                    selection: accent,
                    hover_overlay: s.subtle_hover,
                    press_overlay: s.subtle_pressed,
                    row_stripe: s.surface_alt,
                },
                spacing: SpacingScale::default(),
                // libadwaita geometry: 6px controls, 12px cards/popovers,
                // 15px dialogs/sheets, full pills for switches and toasts.
                radii: RadiusScale {
                    none: 0.0,
                    sm: 4.0,
                    md: 6.0,
                    lg: 12.0,
                    xl: 15.0,
                    full: 9999.0,
                },
                timing: ThemeTiming::default(),
                // GNOME HIG keyboard focus: 2px accent outline ring, shown on
                // keyboard navigation rather than pointer clicks.
                focus_ring: FocusRingTheme {
                    color: accent,
                    danger_color: s.destructive_bg,
                    width: 2.0,
                    offset: 1.0,
                    keyboard_only: true,
                    ..Default::default()
                },
                // Adwaita buttons are completely flat and borderless:
                // - Primary (`.suggested-action`): solid GNOME blue, white ink.
                // - Secondary (regular button): tonal neutral fill, no border.
                // - Danger (`.destructive-action`): solid red fill, white ink.
                // - Ghost (`.flat`): transparent resting, subtle tonal hover.
                button: ButtonTheme {
                    height: 34.0,
                    padding_horizontal: 16.0,
                    padding_vertical: 5.0,
                    corner_radius: 6.0,
                    border_width: 0.0,
                    primary_background: Some(accent),
                    primary_hover: Some(palette::ACCENT_HOVER),
                    primary_pressed: Some(palette::ACCENT_PRESSED),
                    primary_text: Some(on_accent),
                    primary_border: None,
                    secondary_background: Some(s.control_fill),
                    secondary_text: Some(s.text),
                    secondary_hover: Some(s.control_hover),
                    secondary_pressed: Some(s.control_pressed),
                    secondary_border: Some((0.0, Color::TRANSPARENT)),
                    danger_background: Some(s.destructive_bg),
                    danger_hover: Some(s.destructive_hover),
                    danger_pressed: Some(s.destructive_pressed),
                    danger_text: Some(Color::WHITE),
                    danger_border: None,
                    ghost_text_color: Some(s.text),
                    ghost_hover_background: Some(s.subtle_hover),
                    disabled_background: Some(s.disabled_bg),
                    disabled_text: Some(s.text_tertiary),
                    ..Default::default()
                },
                // libadwaita `entry`: borderless tonal well (`TextFieldVariant::Filled`),
                // 34px tall, 6px radius, 2px accent focus ring on keyboard focus.
                text_input: TextInputTheme {
                    height: 34.0,
                    padding_horizontal: 10.0,
                    padding_vertical: 6.0,
                    corner_radius: 6.0,
                    border_width: 0.0,
                    background: Some(s.control_fill),
                    border_color: Some(s.border),
                    focus_border_color: Some(accent),
                    text_color: Some(s.text),
                    placeholder_color: Some(s.text_secondary),
                    selection_color: Some(accent.with_alpha(0.30)),
                    cursor_color: Some(s.text),
                    cursor_width: 1.5,
                    // GTK4's default invisible bullet character.
                    password_mask: '\u{2022}',
                    ..Default::default()
                },
                // libadwaita `checkbutton > check`: 20px rounded-6px box, 2px
                // rim when unchecked, solid blue fill with white check when on.
                checkbox: CheckboxTheme {
                    size: 20.0,
                    corner_radius: 6.0,
                    border_width: 2.0,
                    unchecked_background: Some(Color::TRANSPARENT),
                    unchecked_border: Some(s.strong_border),
                    checked_background: Some(accent),
                    check_color: Some(on_accent),
                    hover_background: Some(s.subtle_hover),
                    ..Default::default()
                },
                // libadwaita `GtkScale`: 4px pill trough with solid blue fill
                // and a 20px crisp white circular thumb with soft elevation.
                slider: SliderTheme {
                    track_height: 4.0,
                    track_radius: 2.0,
                    track_background: Some(s.groove),
                    track_fill: Some(accent),
                    thumb: InteractionStates {
                        idle: ThumbVisuals {
                            size: 20.0,
                            color: Color::WHITE,
                            border_width: 1.0,
                            border_color: s.knob_border,
                            shadow_softness: 3.0,
                            shadow_color: Color::BLACK.with_alpha(s.knob_shadow_alpha),
                            shadow_offset: [0.0, 1.0],
                            material: ThumbMaterial::Solid,
                        },
                        hover: Some(ThumbVisuals {
                            size: 20.0,
                            color: Color::WHITE,
                            border_width: 1.0,
                            border_color: s.knob_border,
                            shadow_softness: 4.0,
                            shadow_color: Color::BLACK.with_alpha(s.knob_shadow_alpha + 0.06),
                            shadow_offset: [0.0, 1.0],
                            material: ThumbMaterial::Solid,
                        }),
                        pressed: Some(ThumbVisuals {
                            size: 20.0,
                            color: Color::hex(0xF0F0F2),
                            border_width: 1.0,
                            border_color: s.knob_border,
                            shadow_softness: 2.0,
                            shadow_color: Color::BLACK.with_alpha(s.knob_shadow_alpha),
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
                // libadwaita `.card`: 12px radius, lifted tonal surface, subtle
                // hairline divider and soft shade in light mode.
                panel: PanelTheme {
                    corner_radius: 12.0,
                    background: Some(s.surface),
                    border_width: 1.0,
                    border_color: Some(s.divider),
                    shadow: s.card_shadow,
                    ..Default::default()
                },
                // libadwaita boxed list rows: 6px inset hover/selection pills.
                list: ListTheme {
                    item_radius: 6.0,
                    highlight_inset: 4.0,
                    hover_background: Some(s.subtle_hover),
                    selected_background: Some(accent),
                    selected_text: Some(on_accent),
                    ..Default::default()
                },
                // libadwaita `GtkPopoverMenu`: 12px floating panel with 6px
                // inset items and neutral tonal hover (keeping normal text).
                menu: MenuTheme {
                    corner_radius: 12.0,
                    border_width: 1.0,
                    background: Some(s.surface_elevated),
                    border_color: Some(s.border),
                    item_radius: 6.0,
                    highlight_inset: 6.0,
                    hover_background: Some(s.subtle_hover),
                    selected_background: Some(accent),
                    selected_text: Some(on_accent),
                    shortcut_color: Some(s.text_secondary),
                    selected_shortcut_color: Some(on_accent.with_alpha(0.85)),
                    chevron_color: Some(s.text_secondary),
                    selected_chevron_color: Some(on_accent),
                    separator_color: Some(s.divider),
                    section_color: Some(s.text_secondary),
                    ..Default::default()
                },
                menu_bar: MenuBarTheme {
                    border_width: 0.0,
                    background: Some(s.background),
                    title_color: Some(s.text),
                    active_background: Some(s.control_fill),
                    active_text: Some(s.text),
                    hover_background: Some(s.subtle_hover),
                    ..Default::default()
                },
                select: SelectTheme {
                    ..Default::default()
                },
                // libadwaita overlay pill scrollbar: slim, rounded, auto-hiding.
                scroll_view: ScrollViewTheme {
                    scrollbar_width: 8.0,
                    scrollbar_radius: 4.0,
                    min_thumb_height: 36.0,
                    track_color: Some(Color::TRANSPARENT),
                    thumb_color: Some(s.scroll),
                    thumb_hover_color: Some(s.scroll_hover),
                    auto_hide: true,
                    fade_duration: 0.25,
                    ..Default::default()
                },
                tabs: TabsTheme {
                    height: 38.0,
                    padding_horizontal: 14.0,
                    indicator_height: 3.0,
                    indicator_radius: 1.5,
                    indicator_color: Some(accent),
                    active_text: Some(s.text),
                    inactive_text: Some(s.text_secondary),
                    hover_background: Some(s.subtle_hover),
                    border_bottom: Some((1.0, s.divider)),
                    ..Default::default()
                },
                // `AdwToast`: dark floating pill in both light and dark modes.
                toast: ToastTheme {
                    corner_radius: 20.0,
                    background: Some(s.toast_bg),
                    text_color: Some(Color::WHITE),
                    shadow: 16.0,
                    shadow_color: Some(Color::BLACK.with_alpha(s.toast_shadow_alpha)),
                    ..Default::default()
                },
                // libadwaita `GtkSwitch`: 46x26 borderless pill track, 20x20
                // white circular knob with soft elevation shadow.
                toggle: ToggleTheme {
                    track_width: 46.0,
                    track_height: 26.0,
                    knob_width: 20.0,
                    knob_height: 20.0,
                    knob_inset: 3.0,
                    on_color: Some(accent),
                    off_color: Some(s.groove),
                    knob_color: Some(Color::WHITE),
                    knob_shadow_softness: 3.0,
                    knob_shadow_color: Color::BLACK.with_alpha(s.knob_shadow_alpha),
                    knob_shadow_offset: [0.0, 1.0],
                    track_border_width: 0.0,
                    ..Default::default()
                },
                // libadwaita `checkbutton > radio`: 20px circle, 2px rim when
                // unselected, solid accent disc with centered 8px white dot
                // when selected.
                radio: RadioTheme {
                    circle_size: 20.0,
                    dot_size: 8.0,
                    border_width: 2.0,
                    unchecked_border: Some(s.strong_border),
                    checked_border: Some(accent),
                    checked_background: Some(accent),
                    dot_color: Some(on_accent),
                    hover_color: Some(s.subtle_hover),
                    ..Default::default()
                },
                // libadwaita `GtkProgressBar`: slim 6px pill trough and fill.
                progress: ProgressTheme {
                    bar_height: 6.0,
                    bar_radius: 3.0,
                    track_color: Some(s.groove),
                    fill_color: Some(accent),
                    spinner_color: Some(accent),
                    ..Default::default()
                },
                split_view: SplitViewTheme {
                    divider_color: Some(s.divider),
                    divider_hover_color: Some(accent.with_alpha(0.35)),
                    divider_drag_color: Some(accent),
                    handle_color: Some(s.text_tertiary),
                    ..Default::default()
                },
                table: TableTheme {
                    header_background: Some(s.sidebar),
                    header_text_color: Some(s.text),
                    border_color: Some(s.divider),
                    resize_handle_color: Some(accent.with_alpha(0.40)),
                    sort_indicator_color: Some(s.text_secondary),
                    ..Default::default()
                },
                icon_button: IconButtonMetrics::default(),
                widget_icons: None,
            },
            dark_mode,
        }
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.fields.widget_icons = Some(icons);
        self
    }
}

impl Theme for AdwaitaTheme {
    super::delegate_theme_fields!(self.fields);

    fn selection_handles(&self) -> super::HandleTheme {
        super::HandleTheme::teardrop()
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme::bar(6.0)
    }

    /// libadwaita rounds standard controls (buttons, entries, menu items) by
    /// 6px (`$button_radius`).
    fn control_shape(&self) -> ControlShape {
        ControlShape::Rounded { radius: 6.0 }
    }

    /// libadwaita builds surface hierarchy tonally rather than with heavy
    /// chrome borders or blur.
    fn elevation_style(&self) -> ElevationStyle {
        ElevationStyle::Tonal
    }

    /// `AdwDialog` / `AdwAlertDialog`: 15px outer corner radius, lifted dialog
    /// surface, subtle hairline rim, soft elevation shadow.
    fn dialog(&self) -> DialogTheme {
        let s = if self.dark_mode { dark() } else { light() };
        DialogTheme {
            corner_radius: 15.0,
            background: Some(s.surface_elevated),
            border_color: Some(s.border),
            border_width: 1.0,
            shadow: 24.0,
            ..DialogTheme::default()
        }
    }

    /// GNOME `GtkTooltip`: dark floating pill with crisp white ink in both
    /// light and dark modes.
    fn tooltip_theme(&self) -> TooltipTheme {
        let s = if self.dark_mode { dark() } else { light() };
        TooltipTheme {
            background: Some(s.tooltip_bg),
            text_color: Some(Color::WHITE),
            border_width: 1.0,
            border_color: Some(Color::WHITE.with_alpha(0.10)),
            corner_radius: 6.0,
            ..TooltipTheme::default()
        }
    }

    /// `GtkPopover`: 12px floating panel matching `GtkPopoverMenu`.
    fn popover_theme(&self) -> PopoverTheme {
        let s = if self.dark_mode { dark() } else { light() };
        PopoverTheme {
            background: Some(s.surface_elevated),
            border_width: 1.0,
            border_color: Some(s.border),
            corner_radius: 12.0,
            ..PopoverTheme::default()
        }
    }

    /// GTK4 scrolled windows show an overshoot glow at the scroll boundary.
    fn scroll_overscroll(&self) -> ScrollOverscroll {
        ScrollOverscroll::Glow
    }

    /// GNOME HIG places the cancel button at the leading end and the primary
    /// suggested/destructive action at the trailing end ("Cancel  Save").
    fn button_order(&self) -> ButtonOrder {
        ButtonOrder::ConfirmTrailing
    }

    /// libadwaita boxed lists separate rows with inset rules.
    fn separator_style(&self) -> SeparatorStyle {
        SeparatorStyle::Inset { leading: 12.0 }
    }

    /// libadwaita entries are borderless tonal wells (`TextFieldVariant::Filled`).
    fn text_field_variant(&self) -> TextFieldVariant {
        TextFieldVariant::Filled
    }

    /// GNOME HIG type scale (11pt / 15px body, 14px control labels, 20px–30px
    /// title tiers, 12px caption).
    fn type_scale(&self) -> TypeScale {
        TypeScale {
            ramp: TypeRamp::neutral()
                .with_size(TextTier::Display, 30.0)
                .with_size(TextTier::Title, 24.0)
                .with_size(TextTier::Subtitle, 20.0)
                .with_size(TextTier::Heading, 16.0)
                .with_size(TextTier::Subheading, 15.0)
                .with_size(TextTier::Body, 15.0)
                .with_size(TextTier::Control, 14.0)
                .with_size(TextTier::Callout, 13.0)
                .with_size(TextTier::Caption, 12.0)
                .with_size(TextTier::Footnote, 11.0),
            ..TypeScale::default()
        }
    }

    /// libadwaita uses smooth, critically damped 200ms transitions without
    /// overshoot bounce.
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile {
            spring_duration: Duration::from_millis(200),
            spring_bounce: 0.0,
        }
    }

    /// Hover and active states are tonal tint shifts.
    fn interaction_feedback(&self) -> InteractionFeedback {
        InteractionFeedback::Tint
    }

    fn density(&self) -> Density {
        Density::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast_ratio(c1: Color, c2: Color) -> f32 {
        let l1 = c1.luminance();
        let l2 = c2.luminance();
        let (lighter, darker) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    /// Both modes share GNOME's `--accent-blue` (`#3584E4`) for solid fills.
    #[test]
    fn both_modes_share_gnome_blue_accent() {
        let light = AdwaitaTheme::new();
        let dark = AdwaitaTheme::dark();
        assert_eq!(light.colors().primary, palette::ACCENT);
        assert_eq!(dark.colors().primary, palette::ACCENT);
        assert_eq!(light.colors().primary, Color::hex(0x3584E4));
        assert_eq!(light.button().primary_text, Some(Color::WHITE));
        assert_eq!(dark.button().primary_text, Some(Color::WHITE));
    }

    /// Pin the upstream libadwaita 1.7+ cool-neutral palette constants.
    #[test]
    fn palette_matches_libadwaita_tokens() {
        assert_eq!(palette::ACCENT, Color::hex(0x3584E4));
        assert_eq!(palette::LIGHT_BACKGROUND, Color::hex(0xFAFAFB));
        assert_eq!(palette::LIGHT_SURFACE, Color::WHITE);
        assert_eq!(palette::DARK_BACKGROUND, Color::hex(0x222226));
        assert_eq!(palette::DARK_SURFACE, Color::hex(0x303035));
        assert_eq!(palette::DARK_SURFACE_ELEVATED, Color::hex(0x38383D));
        assert_eq!(palette::LIGHT_ERROR, Color::hex(0xE01B24));
        assert_eq!(palette::DARK_DESTRUCTIVE, Color::hex(0xC01C28));
    }

    /// Text and secondary labels hold WCAG AA contrast in both modes, and
    /// tooltips keep high-contrast white ink on their dark bubble.
    #[test]
    fn both_modes_hold_wcag_contrast() {
        for theme in [AdwaitaTheme::new(), AdwaitaTheme::dark()] {
            let c = theme.colors();
            assert!(
                contrast_ratio(c.text, c.background) >= 4.5,
                "text/background contrast"
            );
            assert!(
                contrast_ratio(c.text, c.surface) >= 4.5,
                "text/surface contrast"
            );
            assert!(
                contrast_ratio(c.text_secondary, c.background) >= 4.5,
                "secondary/background contrast"
            );
            assert!(
                contrast_ratio(c.text_secondary, c.surface) >= 4.5,
                "secondary/surface contrast"
            );
            let tt = theme.tooltip_theme();
            assert!(
                contrast_ratio(
                    tt.text_color.expect("tooltip text"),
                    tt.background.expect("tooltip bg"),
                ) >= 7.0,
                "tooltip white-on-dark contrast"
            );
        }
    }

    /// Adwaita is completely flat: no surfaces, no glosses, no gradients.
    #[test]
    fn every_face_is_flat() {
        for theme in [AdwaitaTheme::new(), AdwaitaTheme::dark()] {
            let b = theme.button();
            assert!(b.primary_surface.is_none());
            assert!(b.secondary_surface.is_none());
            assert!(b.danger_surface.is_none());
            assert_eq!(b.gradient_strength, 0.0);
            assert!(theme.text_input().field_gloss.is_none());
            assert!(theme.checkbox().unchecked_gloss.is_none());
            assert!(theme.checkbox().checked_gloss.is_none());
            assert!(theme.radio().circle_gloss.is_none());
            assert!(theme.radio().checked_gloss.is_none());
            assert!(theme.progress().track_gloss.is_none());
            assert!(theme.progress().fill_gloss.is_none());
            assert!(theme.slider().track_gloss.is_none());
            assert!(theme.slider().fill_gloss.is_none());
            assert!(theme.toggle().off_gloss.is_none());
            assert!(theme.toggle().on_gloss.is_none());
        }
    }

    /// Adwaita buttons are borderless tonal/solid controls (unlike Breeze's
    /// 1px-rimmed faces), text fields are filled wells, and radios fill solid
    /// blue with a white inner dot.
    #[test]
    fn control_idioms_match_libadwaita() {
        for theme in [AdwaitaTheme::new(), AdwaitaTheme::dark()] {
            let b = theme.button();
            assert_eq!(b.height, 34.0);
            assert_eq!(b.corner_radius, 6.0);
            assert_eq!(b.border_width, 0.0);
            assert!(b.primary_border.is_none());
            assert_eq!(b.secondary_border, Some((0.0, Color::TRANSPARENT)));
            assert!(b.danger_border.is_none());
            assert_eq!(b.primary_background, Some(palette::ACCENT));

            assert_eq!(theme.text_field_variant(), TextFieldVariant::Filled);
            assert_eq!(theme.text_input().height, 34.0);
            assert_eq!(theme.text_input().corner_radius, 6.0);

            assert_eq!(theme.radio().checked_background, Some(palette::ACCENT));
            assert_eq!(theme.radio().dot_color, Some(Color::WHITE));

            assert_eq!(theme.toggle().track_width, 46.0);
            assert_eq!(theme.toggle().track_height, 26.0);
            assert_eq!(theme.toggle().track_border_width, 0.0);

            assert_eq!(theme.control_shape(), ControlShape::Rounded { radius: 6.0 });
            assert_eq!(theme.elevation_style(), ElevationStyle::Tonal);
            assert_eq!(theme.button_order(), ButtonOrder::ConfirmTrailing);
            assert_eq!(theme.scroll_overscroll(), ScrollOverscroll::Glow);
            assert_eq!(theme.panel().corner_radius, 12.0);
            assert_eq!(theme.dialog().corner_radius, 15.0);
            assert!(theme.focus_ring().keyboard_only);
        }
    }

    /// Both modes survive the debug validators.
    #[test]
    fn both_modes_validate() {
        for theme in [AdwaitaTheme::new(), AdwaitaTheme::dark()] {
            theme.button().debug_validate();
            theme.text_input().debug_validate();
            theme.checkbox().debug_validate();
            theme.radio().debug_validate();
            theme.toggle().debug_validate();
            theme.progress().debug_validate();
            theme.slider().debug_validate();
            theme.scroll_view().debug_validate();
            theme.tabs().debug_validate();
            theme.list().debug_validate();
            theme.table().debug_validate();
            #[cfg(feature = "overlays")]
            theme.select().debug_validate();
        }
    }

    /// Dark mode lifts cards above the window background and dialogs/popovers
    /// above cards (tonal elevation ladder).
    #[test]
    fn dark_mode_tonal_elevation_ladder() {
        let light = AdwaitaTheme::new();
        let dark = AdwaitaTheme::dark();
        assert!(light.colors().background.luminance() > dark.colors().background.luminance());
        assert!(dark.colors().text.luminance() > light.colors().text.luminance());
        assert!(dark.colors().surface.luminance() > dark.colors().background.luminance());
        assert!(dark.colors().surface_elevated.luminance() > dark.colors().surface.luminance());
    }
}
