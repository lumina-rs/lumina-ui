//! Breeze Theme — KDE Plasma's flat control language.
//!
//! Breeze is the opposite of its two neighbors here: no gloss, no two-tone
//! faces, no hairlines. A control is a solid face, a one-pixel border, and a
//! four-pixel radius, and its pointer state is a *different solid color* —
//! the light blue "alternate background" row of the color scheme, not a
//! brightened copy of the resting face. Depth is a border or a soft menu
//! shadow; nothing glows.
//!
//! Unlike Aqua and Vista, Breeze is natively a light/dark pair — KDE has
//! shipped both modes with the same accent since 2014, so this theme is the
//! OS-replication entry that slots directly into a
//! [`ThemeContext`](super::ThemeContext) as the light/dark members.
//!
//! - [`BreezeTheme::new`] — **Breeze Light**, Plasma's default appearance.
//! - [`BreezeTheme::dark`] — **Breeze Dark**.
//!
//! # Color Palette
//!
//! Every value below is read verbatim from the scheme files that ship with
//! KDE (`color-schemes/BreezeLight.colors` / `BreezeDark.colors`, the
//! `[Colors:...]` rows); the few values Breeze keeps in its compiled style
//! instead — borders, scrollbars, grooves — are the style's constants.
//!
//! | Token | Light | Dark |
//! |-------|-------|------|
//! | Accent (selection, focus, hover) | #3DAEE9 | #3DAEE9 — same |
//! | Window body | #EFF0F1 | #202326 |
//! | Hover / desaturated fill | #E3E5E7 | #292C30 |
//! | Content view / elevated | #FFFFFF | #141618 |
//! | Button face / hover face | #FCFCFC / #A3D4FA | #292C30 / #1E5774 |
//! | Text / secondary | #232629 / #707D8A | #FCFCFC / #A1A9B1 |
//! | Error / warning / success | #DA4453 / #F67400 / #27AE60 | same |
//! | Table header | #DEE0E2 | #292C30 |

use std::time::Duration;

use lumina::Color;

use super::{
    ButtonOrder, ButtonTheme, CheckboxTheme, ControlShape, Density, DialogTheme, FocusRingTheme,
    IconButtonMetrics, InteractionFeedback, InteractionStates, LabelTheme, ListTheme, MenuBarTheme,
    MenuTheme, MotionProfile, PanelTheme, PopoverTheme, ProgressTheme, RadioTheme, RadiusScale,
    ScrollViewTheme, SelectTheme, SeparatorStyle, SliderTheme, SpacingScale, SplitViewTheme,
    TableTheme, TabsTheme, TextFieldVariant, TextInputTheme, TextTier, Theme, ThemeColors,
    ThemeTiming, ThumbMaterial, ThumbVisuals, ToastTheme, ToggleTheme, TooltipTheme, TypeRamp,
    TypeScale,
};

/// Breeze color palette, both modes.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    /// The accent, identical in both modes: selection, focus decoration, and
    /// the hover tint. KDE has not changed this color since Breeze shipped.
    pub const ACCENT: Color = Color::hex(0x3DAEE9);
    /// Selection text on the accent.
    pub const ON_ACCENT_LIGHT: Color = Color::WHITE;
    pub const ON_ACCENT_DARK: Color = Color::hex(0xFCFCFC);

    // Breeze Light — [Colors:...] rows of BreezeLight.colors.
    pub const LIGHT_BACKGROUND: Color = Color::hex(0xEFF0F1); // Window
    pub const LIGHT_HOVER: Color = Color::hex(0xE3E5E7); // Window alternate
    pub const LIGHT_SURFACE: Color = Color::WHITE; // View
    pub const LIGHT_SURFACE_ALT: Color = Color::hex(0xF7F7F7); // View alternate
    pub const LIGHT_HEADER: Color = Color::hex(0xDEE0E2); // Header
    pub const LIGHT_BUTTON_FACE: Color = Color::hex(0xFCFCFC); // Button
    pub const LIGHT_BUTTON_ALT: Color = Color::hex(0xA3D4FA); // Button alternate (hover)
    pub const LIGHT_TEXT: Color = Color::hex(0x232629); // ForegroundNormal
    pub const LIGHT_TEXT_INACTIVE: Color = Color::hex(0x707D8A); // ForegroundInactive
    /// Breeze keeps its border in the compiled style, not the scheme file:
    /// #bcbebf light, #4d5055 dark.
    pub const LIGHT_BORDER: Color = Color::hex(0xBCBEBF);

    // Breeze Dark — [Colors:...] rows of BreezeDark.colors.
    pub const DARK_BACKGROUND: Color = Color::hex(0x202326); // Window
    pub const DARK_HOVER: Color = Color::hex(0x292C30); // Window alternate
    pub const DARK_SURFACE: Color = Color::hex(0x141618); // View
    pub const DARK_SURFACE_ALT: Color = Color::hex(0x1D1F22); // View alternate
    pub const DARK_HEADER: Color = Color::hex(0x292C30); // Header
    pub const DARK_BUTTON_FACE: Color = Color::hex(0x292C30); // Button
    pub const DARK_BUTTON_ALT: Color = Color::hex(0x1E5774); // Button alternate (hover)
    pub const DARK_TEXT: Color = Color::hex(0xFCFCFC); // ForegroundNormal
    pub const DARK_TEXT_INACTIVE: Color = Color::hex(0xA1A9B1); // ForegroundInactive
    pub const DARK_BORDER: Color = Color::hex(0x535659);

    // Semantic — both modes agree (the scheme files carry the same rows).
    pub const ERROR: Color = Color::hex(0xDA4453);
    pub const WARNING: Color = Color::hex(0xF67400);
    pub const SUCCESS: Color = Color::hex(0x27AE60);
    pub const LINK: Color = Color::hex(0x2980B9); // light scheme row

    // Style-owned controls (no row in the scheme files).
    pub const LIGHT_GROOVE: Color = Color::hex(0xD6D8DA); // slider/progress trough
    pub const DARK_GROOVE: Color = Color::hex(0x3A3F45);
    pub const LIGHT_SCROLL: Color = Color::hex(0xB4B8BC); // scrollbar thumb
    pub const LIGHT_SCROLL_HOVER: Color = Color::hex(0x90959A);
    pub const DARK_SCROLL: Color = Color::hex(0x4D5055);
    pub const DARK_SCROLL_HOVER: Color = Color::hex(0x6A7076);
    pub const LIGHT_KNOB_OFF: Color = Color::hex(0xC5C8CA); // switch track, off
    pub const DARK_KNOB_OFF: Color = Color::hex(0x4D5055);

    // [Colors:Tooltip] rows.
    pub const LIGHT_TOOLTIP: Color = Color::hex(0xF7F7F7);
    pub const DARK_TOOLTIP: Color = Color::hex(0x292C30);
}

/// Mixes `base` toward `toward` by `t` (0 = base, 1 = toward) on the sRGB
/// values, as KDE's colour mix does.
fn tint(base: Color, toward: Color, t: f32) -> Color {
    super::mix_srgb(base, toward, t)
}

/// The one mode's resolved colors — every value a widget may need, named for
/// the scheme row (or the style constant) it came from.
struct Scheme {
    background: Color,
    hover: Color,
    surface: Color,
    surface_alt: Color,
    header: Color,
    button_face: Color,
    button_alt: Color,
    /// Rim of the default (accent-rimmed) button.
    primary_rim: Color,
    /// Label of the default button — the scheme's active foreground.
    default_label: Color,
    /// Pressed face of a regular button: the alternate row, darkened.
    secondary_pressed: Color,
    /// Pointer states of the danger face: the button face tinted toward the
    /// error color.
    danger_hover: Color,
    danger_pressed: Color,
    text: Color,
    text_inactive: Color,
    on_accent: Color,
    border: Color,
    disabled_bg: Color,
    groove: Color,
    scroll: Color,
    scroll_hover: Color,
    knob_off: Color,
    toast_bg: Color,
    toast_text: Color,
    tooltip_bg: Color,
}

/// Breeze Light: every field from `BreezeLight.colors`.
fn light() -> Scheme {
    Scheme {
        background: palette::LIGHT_BACKGROUND,
        hover: palette::LIGHT_HOVER,
        surface: palette::LIGHT_SURFACE,
        surface_alt: palette::LIGHT_SURFACE_ALT,
        header: palette::LIGHT_HEADER,
        button_face: palette::LIGHT_BUTTON_FACE,
        button_alt: palette::LIGHT_BUTTON_ALT,
        primary_rim: tint(palette::ACCENT, Color::BLACK, 0.25),
        default_label: palette::ACCENT,
        secondary_pressed: tint(palette::LIGHT_BUTTON_ALT, Color::BLACK, 0.15),
        danger_hover: tint(palette::LIGHT_BUTTON_FACE, palette::ERROR, 0.15),
        danger_pressed: tint(palette::LIGHT_BUTTON_FACE, palette::ERROR, 0.25),
        text: palette::LIGHT_TEXT,
        text_inactive: palette::LIGHT_TEXT_INACTIVE,
        on_accent: palette::ON_ACCENT_LIGHT,
        border: palette::LIGHT_BORDER,
        disabled_bg: palette::LIGHT_HOVER,
        groove: palette::LIGHT_GROOVE,
        scroll: palette::LIGHT_SCROLL,
        scroll_hover: palette::LIGHT_SCROLL_HOVER,
        knob_off: palette::LIGHT_KNOB_OFF,
        toast_bg: palette::LIGHT_TEXT, // Plasma's toasts are dark bubbles in light mode
        toast_text: Color::WHITE,
        tooltip_bg: palette::LIGHT_TOOLTIP,
    }
}

/// Breeze Dark: every field from `BreezeDark.colors`.
fn dark() -> Scheme {
    Scheme {
        background: palette::DARK_BACKGROUND,
        hover: palette::DARK_HOVER,
        surface: palette::DARK_SURFACE,
        surface_alt: palette::DARK_SURFACE_ALT,
        header: palette::DARK_HEADER,
        button_face: palette::DARK_BUTTON_FACE,
        button_alt: palette::DARK_BUTTON_ALT,
        primary_rim: Color::hex(0x4882A1),
        default_label: Color::WHITE,
        secondary_pressed: tint(palette::DARK_BUTTON_ALT, Color::BLACK, 0.20),
        danger_hover: tint(palette::DARK_BUTTON_FACE, palette::ERROR, 0.25),
        danger_pressed: tint(palette::DARK_BUTTON_FACE, palette::ERROR, 0.35),
        text: palette::DARK_TEXT,
        text_inactive: palette::DARK_TEXT_INACTIVE,
        on_accent: palette::ON_ACCENT_DARK,
        border: palette::DARK_BORDER,
        disabled_bg: palette::DARK_HOVER,
        groove: palette::DARK_GROOVE,
        scroll: palette::DARK_SCROLL,
        scroll_hover: palette::DARK_SCROLL_HOVER,
        knob_off: palette::DARK_KNOB_OFF,
        toast_bg: palette::DARK_HOVER,
        toast_text: palette::DARK_TEXT,
        tooltip_bg: palette::DARK_TOOLTIP,
    }
}

// =============================================================================
// Theme
// =============================================================================

/// KDE Plasma (Breeze) theme.
///
/// See the [module documentation](self) for the palette and the flat control
/// anatomy.
#[derive(Debug, Clone)]
pub struct BreezeTheme {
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
    /// True when this instance was built by [`dark()`](Self::dark). The
    /// `dialog()`/`tooltip_theme()`/`popover_theme()` overrides are not part
    /// of the stored widget themes, so they resolve their own colors from the
    /// scheme of the mode they were built with.
    dark_mode: bool,
}

impl Default for BreezeTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl BreezeTheme {
    /// Creates **Breeze Light**, Plasma's default appearance.
    pub fn new() -> Self {
        Self::with(&light(), false)
    }

    /// Creates **Breeze Dark**. Use as the dark slot in a
    /// [`ThemeContext`](super::ThemeContext) pair with [`new()`](Self::new)
    /// — the pair is the one OS-replication theme whose two slots are the
    /// same design language in both color modes.
    pub fn dark() -> Self {
        Self::with(&dark(), true)
    }

    fn with(s: &Scheme, dark_mode: bool) -> Self {
        let accent = palette::ACCENT;
        Self {
            colors: ThemeColors {
                primary: accent,
                secondary: s.text_inactive,
                background: s.background,
                surface: s.surface,
                // KDE menus and popovers sit on the view color, never a
                // distinct elevated gray.
                surface_elevated: s.surface,
                text: s.text,
                text_secondary: s.text_inactive,
                text_tertiary: s.text_inactive,
                disabled: s.disabled_bg,
                error: palette::ERROR,
                success: palette::SUCCESS,
                warning: palette::WARNING,
                border: s.border,
                divider: s.hover,
                focus_ring: accent,
                selection: accent,
                hover_overlay: s.hover,
                press_overlay: s.button_alt,
                row_stripe: s.surface_alt,
            },
            // KDE's spacing runs on the same 8px grid the neutral scale uses;
            // Breeze's own control padding (4px inside a face) is carried by
            // the widget values below rather than by a bespoke scale.
            spacing: SpacingScale::default(),
            // Breeze rounds everything by four pixels and no more.
            radii: RadiusScale {
                none: 0.0,
                sm: 2.0,
                md: 4.0,
                lg: 4.0,
                xl: 6.0,
                full: 9999.0,
            },
            timing: ThemeTiming::default(),
            // KDE paints its focus decoration as a solid accent ring — and it
            // stays visible after a click, unlike macOS's keyboard-only ring.
            focus_ring: FocusRingTheme {
                color: accent,
                danger_color: palette::ERROR,
                width: 2.0,
                offset: 1.0,
                keyboard_only: false,
                ..Default::default()
            },
            // Breeze's default button is an accent-rimmed face — the button
            // face tinted with a light share of the accent, a darkened-accent
            // rim, the active-foreground label — not a solid fill. Regular
            // buttons keep the plain face under a neutral rim; their pointer
            // states take the scheme's alternate rows.
            button: ButtonTheme {
                height: 28.0,
                padding_horizontal: 16.0,
                padding_vertical: 3.0,
                corner_radius: 4.0,
                border_width: 1.0,
                primary_background: Some(tint(s.button_face, accent, 0.20)),
                primary_hover: Some(tint(s.button_face, accent, 0.25)),
                primary_pressed: Some(tint(s.button_face, accent, 0.30)),
                primary_text: Some(s.default_label),
                primary_border: Some((2.0, s.primary_rim)),
                secondary_background: Some(s.button_face),
                secondary_text: Some(s.text),
                secondary_hover: Some(s.button_alt),
                secondary_pressed: Some(s.secondary_pressed),
                secondary_border: Some((1.0, s.border)),
                danger_background: Some(s.button_face),
                danger_hover: Some(s.danger_hover),
                danger_pressed: Some(s.danger_pressed),
                danger_text: Some(palette::ERROR),
                danger_border: Some((2.0, palette::ERROR)),
                ghost_text_color: Some(s.text),
                ghost_hover_background: Some(s.hover),
                disabled_background: Some(s.disabled_bg),
                disabled_text: Some(s.text_inactive),
                ..Default::default()
            },
            text_input: TextInputTheme {
                height: 28.0,
                padding_horizontal: 8.0,
                padding_vertical: 4.0,
                corner_radius: 4.0,
                border_width: 1.0,
                background: Some(s.surface),
                border_color: Some(s.border),
                focus_border_color: Some(accent),
                text_color: Some(s.text),
                placeholder_color: Some(s.text_inactive),
                selection_color: Some(accent),
                cursor_color: Some(s.text),
                cursor_width: 1.0,
                // Qt's default `PasswordMaskCharacter`.
                password_mask: '\u{25CF}',
                ..Default::default()
            },
            checkbox: CheckboxTheme {
                size: 16.0,
                corner_radius: 3.0,
                border_width: 1.5,
                unchecked_background: Some(s.surface),
                unchecked_border: Some(s.border),
                checked_background: Some(accent),
                check_color: Some(s.on_accent),
                hover_background: Some(s.button_alt),
                ..Default::default()
            },
            slider: SliderTheme {
                track_height: 6.0,
                track_radius: 3.0,
                track_background: Some(s.groove),
                track_fill: Some(accent),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 18.0,
                        color: Color::WHITE,
                        border_width: 1.0,
                        border_color: s.border,
                        shadow_softness: 3.0,
                        shadow_color: Color::BLACK.with_alpha(0.25),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: Some(ThumbVisuals {
                        size: 18.0,
                        color: Color::WHITE,
                        border_width: 1.0,
                        border_color: accent,
                        shadow_softness: 3.0,
                        shadow_color: Color::BLACK.with_alpha(0.25),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    }),
                    pressed: Some(ThumbVisuals {
                        size: 18.0,
                        color: Color::WHITE,
                        border_width: 1.0,
                        border_color: accent,
                        shadow_softness: 5.0,
                        shadow_color: Color::BLACK.with_alpha(0.35),
                        shadow_offset: [0.0, 2.0],
                        material: ThumbMaterial::Solid,
                    }),
                    disabled: None,
                    focused: None,
                },
                ..Default::default()
            },
            label: LabelTheme {
                color: Some(s.text),
                secondary_color: Some(s.text_inactive),
            },
            // Breeze is flat: a card is the view color inside a border, with
            // no shadow to lift it.
            panel: PanelTheme {
                corner_radius: 4.0,
                background: Some(s.surface),
                border_width: 1.0,
                border_color: Some(s.hover),
                shadow: 0.0,
                ..Default::default()
            },
            // List rows are full-bleed: the hover and selection paints run
            // edge to edge, KDE-style, with no inset pill.
            list: ListTheme {
                item_radius: 0.0,
                highlight_inset: 0.0,
                hover_background: Some(s.hover),
                selected_background: Some(accent),
                selected_text: Some(s.on_accent),
                ..Default::default()
            },
            menu: MenuTheme {
                corner_radius: 4.0,
                border_width: 1.0,
                background: Some(s.surface),
                border_color: Some(s.border),
                item_radius: 4.0,
                highlight_inset: 4.0,
                hover_background: Some(accent.with_alpha(0.22)),
                selected_background: Some(accent),
                selected_text: Some(s.on_accent),
                shortcut_color: Some(s.text_inactive),
                selected_shortcut_color: Some(s.on_accent.with_alpha(0.8)),
                chevron_color: Some(s.text_inactive),
                selected_chevron_color: Some(s.on_accent),
                separator_color: Some(s.hover),
                section_color: Some(s.text_inactive),
                ..Default::default()
            },
            menu_bar: MenuBarTheme {
                border_width: 0.0,
                background: Some(s.background),
                title_color: Some(s.text),
                active_background: Some(accent),
                active_text: Some(s.on_accent),
                hover_background: Some(s.hover),
                ..Default::default()
            },
            select: SelectTheme {
                ..Default::default()
            },
            scroll_view: ScrollViewTheme {
                scrollbar_width: 10.0,
                scrollbar_radius: 5.0,
                min_thumb_height: 30.0,
                track_color: Some(Color::TRANSPARENT),
                thumb_color: Some(s.scroll),
                thumb_hover_color: Some(s.scroll_hover),
                auto_hide: true,
                fade_duration: 0.3,
                ..Default::default()
            },
            tabs: TabsTheme {
                height: 36.0,
                padding_horizontal: 14.0,
                indicator_height: 3.0,
                indicator_radius: 2.0,
                indicator_color: Some(accent),
                active_text: Some(s.text),
                inactive_text: Some(s.text_inactive),
                hover_background: Some(s.hover),
                border_bottom: Some((1.0, s.hover)),
                ..Default::default()
            },
            // Plasma toasts are dark bubbles in both modes.
            toast: ToastTheme {
                corner_radius: 8.0,
                background: Some(s.toast_bg),
                text_color: Some(s.toast_text),
                shadow: 16.0,
                shadow_color: Some(Color::BLACK.with_alpha(0.40)),
                ..Default::default()
            },
            toggle: ToggleTheme {
                track_width: 38.0,
                track_height: 20.0,
                knob_width: 16.0,
                knob_height: 16.0,
                knob_inset: 2.0,
                on_color: Some(accent),
                off_color: Some(s.knob_off),
                knob_color: Some(Color::WHITE),
                knob_shadow_softness: 2.0,
                knob_shadow_color: Color::BLACK.with_alpha(0.20),
                knob_shadow_offset: [0.0, 1.0],
                track_border_width: 1.0,
                off_border_color: Some(s.border),
                on_border_color: Some(Color::TRANSPARENT),
                ..Default::default()
            },
            radio: RadioTheme {
                circle_size: 16.0,
                dot_size: 8.0,
                border_width: 1.5,
                unchecked_border: Some(s.border),
                checked_border: Some(accent),
                dot_color: Some(accent),
                hover_color: Some(s.hover),
                ..Default::default()
            },
            // Breeze's progress bar is a pill: solid blue in a solid gray
            // trough, both flat.
            progress: ProgressTheme {
                bar_height: 16.0,
                bar_radius: 8.0,
                track_color: Some(s.groove),
                fill_color: Some(accent),
                spinner_color: Some(accent),
                ..Default::default()
            },
            split_view: SplitViewTheme {
                divider_color: Some(s.hover),
                divider_hover_color: Some(accent.with_alpha(0.3)),
                divider_drag_color: Some(accent),
                handle_color: Some(s.text_inactive),
                ..Default::default()
            },
            table: TableTheme {
                header_background: Some(s.header),
                header_text_color: Some(s.text),
                border_color: Some(s.hover),
                resize_handle_color: Some(accent.with_alpha(0.4)),
                sort_indicator_color: Some(s.text_inactive),
                ..Default::default()
            },
            icon_button: IconButtonMetrics::default(),
            widget_icons: None,
            dark_mode,
        }
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }
}

impl Theme for BreezeTheme {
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
        super::MagnifierTheme::bar(4.0)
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

    /// Breeze rounds by four pixels — enough to read as soft, never a pill
    /// (the progress bar opts into the pill on purpose).
    fn control_shape(&self) -> ControlShape {
        ControlShape::Rounded { radius: 4.0 }
    }

    /// KDE dialogs are a flat rounded panel with a soft shadow, not a raised
    /// card.
    fn dialog(&self) -> DialogTheme {
        let s = if self.dark_mode { dark() } else { light() };
        DialogTheme {
            corner_radius: 4.0,
            background: Some(s.surface),
            border_color: Some(s.border),
            border_width: 1.0,
            shadow: 16.0,
            ..DialogTheme::default()
        }
    }

    /// KDE tooltips are the scheme's Tooltip color — a light panel in light
    /// mode, a dark one in dark mode — inside a border. The light row is
    /// #f7f7f7 (`LIGHT_SURFACE_ALT`); the dark row is the dark header color.
    fn tooltip_theme(&self) -> TooltipTheme {
        let s = if self.dark_mode { dark() } else { light() };
        TooltipTheme {
            background: Some(s.tooltip_bg),
            border_width: 1.0,
            border_color: Some(s.border),
            corner_radius: 4.0,
            ..TooltipTheme::default()
        }
    }

    /// Popovers (color pickers, date grids) are menus' sibling: view color,
    /// border, four-pixel radius, soft shadow.
    fn popover_theme(&self) -> PopoverTheme {
        let s = if self.dark_mode { dark() } else { light() };
        PopoverTheme {
            background: Some(s.surface),
            border_width: 1.0,
            border_color: Some(s.border),
            corner_radius: 4.0,
            ..PopoverTheme::default()
        }
    }

    /// KDE clamps scrolling at the content edge — no rubber band.
    fn scroll_overscroll(&self) -> super::ScrollOverscroll {
        super::ScrollOverscroll::Clamp
    }

    /// KDE puts the confirm button at the leading end of the dialog action
    /// row, which is why Plasma dialog buttons read "OK  Cancel".
    fn button_order(&self) -> ButtonOrder {
        ButtonOrder::ConfirmLeading
    }

    /// KDE lists and tables separate rows with a full-width rule.
    fn separator_style(&self) -> SeparatorStyle {
        SeparatorStyle::FullWidth
    }

    /// Breeze text fields are bordered rectangles.
    fn text_field_variant(&self) -> TextFieldVariant {
        TextFieldVariant::Outlined
    }

    /// KDE's UI text is the system font at 10pt — 13px at 96dpi — one step
    /// under the neutral ramp's 14px body, with the top of the ramp pulled
    /// down to match.
    fn type_scale(&self) -> TypeScale {
        TypeScale {
            ramp: TypeRamp::neutral()
                .with_size(TextTier::Display, 26.0)
                .with_size(TextTier::Title, 21.0)
                .with_size(TextTier::Subtitle, 17.0)
                .with_size(TextTier::Heading, 15.0)
                .with_size(TextTier::Subheading, 13.0)
                .with_size(TextTier::Body, 13.0)
                .with_size(TextTier::Control, 13.0)
                .with_size(TextTier::Callout, 12.0)
                .with_size(TextTier::Caption, 12.0)
                .with_size(TextTier::Footnote, 11.0),
            ..TypeScale::default()
        }
    }

    /// Plasma animates fast and without bounce: a short, critically damped
    /// spring.
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile {
            spring_duration: Duration::from_millis(250),
            spring_bounce: 0.0,
        }
    }

    /// KDE's hover/press feedback is a tint change, not a ripple or scale.
    fn interaction_feedback(&self) -> InteractionFeedback {
        InteractionFeedback::Tint
    }

    /// KDE's control density is the standard one; the compactness lives in
    /// the 28px control heights above, not in a scaled layout.
    fn density(&self) -> Density {
        Density::default()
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

    fn contrast_ratio(c1: Color, c2: Color) -> f32 {
        let l1 = c1.luminance();
        let l2 = c2.luminance();
        let (lighter, darker) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    /// The accent is the one row both schemes agree on; KDE has not changed
    /// it in a decade, so a change here is a mistake, not a rebrand.
    #[test]
    fn both_modes_share_the_accent() {
        let light = BreezeTheme::new();
        let dark = BreezeTheme::dark();
        assert_eq!(light.colors().primary, palette::ACCENT);
        assert_eq!(dark.colors().primary, palette::ACCENT);
        assert_eq!(light.colors().selection, dark.colors().selection);
        assert_eq!(light.colors().focus_ring, dark.colors().focus_ring);
    }

    /// The palette is sourced from the scheme files; pin the ground truth so
    /// a "tidy" edit that re-rounds a hex value is caught.
    #[test]
    fn the_palette_matches_the_scheme_files() {
        assert_eq!(palette::LIGHT_BACKGROUND, Color::hex(0xEFF0F1));
        assert_eq!(palette::LIGHT_HOVER, Color::hex(0xE3E5E7));
        assert_eq!(palette::LIGHT_HEADER, Color::hex(0xDEE0E2));
        assert_eq!(palette::LIGHT_BUTTON_FACE, Color::hex(0xFCFCFC));
        assert_eq!(palette::LIGHT_BUTTON_ALT, Color::hex(0xA3D4FA));
        assert_eq!(palette::LIGHT_TEXT, Color::hex(0x232629));
        assert_eq!(palette::LIGHT_TEXT_INACTIVE, Color::hex(0x707D8A));
        assert_eq!(palette::DARK_BACKGROUND, Color::hex(0x202326));
        assert_eq!(palette::DARK_HOVER, Color::hex(0x292C30));
        assert_eq!(palette::DARK_SURFACE, Color::hex(0x141618));
        assert_eq!(palette::DARK_BUTTON_ALT, Color::hex(0x1E5774));
        assert_eq!(palette::DARK_TEXT, Color::hex(0xFCFCFC));
        assert_eq!(palette::ERROR, Color::hex(0xDA4453));
        assert_eq!(palette::WARNING, Color::hex(0xF67400));
        assert_eq!(palette::SUCCESS, Color::hex(0x27AE60));
    }

    /// Text must hold WCAG AA against both backgrounds in both modes.
    #[test]
    fn both_modes_hold_wcag_contrast() {
        for theme in [BreezeTheme::new(), BreezeTheme::dark()] {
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
                contrast_ratio(c.text_secondary, c.surface) >= 3.0,
                "secondary/surface contrast"
            );
        }
    }

    /// Breeze is flat: no surface, no gloss, anywhere. A gradient that sneaks
    /// back in is a different design language.
    #[test]
    fn every_face_is_flat() {
        for theme in [BreezeTheme::new(), BreezeTheme::dark()] {
            let b = theme.button();
            assert!(b.primary_surface.is_none());
            assert!(b.secondary_surface.is_none());
            assert!(b.danger_surface.is_none());
            assert!(b.gradient_strength == 0.0);
            assert!(theme.text_input().field_gloss.is_none());
            assert!(theme.text_input().stepper_gloss.is_none());
            assert!(theme.text_input().stepper_pressed_gloss.is_none());
            assert!(theme.checkbox().unchecked_gloss.is_none());
            assert!(theme.checkbox().checked_gloss.is_none());
            assert!(theme.radio().circle_gloss.is_none());
            assert!(theme.radio().checked_gloss.is_none());
            assert!(theme.progress().track_gloss.is_none());
            assert!(theme.progress().fill_gloss.is_none());
            assert!(theme.progress().fill_overlay.is_none());
            assert!(theme.slider().track_gloss.is_none());
            assert!(theme.slider().fill_gloss.is_none());
            assert!(theme.slider().thumb_gloss.is_none());
            assert!(theme.slider().thumb_pressed_gloss.is_none());
            assert!(theme.toggle().off_gloss.is_none());
            assert!(theme.toggle().on_gloss.is_none());
            assert!(theme.toggle().knob_gloss.is_none());
            assert!(theme.tabs().active_gloss.is_none());
            assert!(theme.tabs().inactive_gloss.is_none());
            assert!(theme.select().trigger_gloss.is_none());
            assert!(theme.select().chevron_cap_gloss.is_none());
            assert!(theme.list().selected_gloss.is_none());
        }
    }

    /// The default face is a fifth of the accent mixed into the button face,
    /// byte for byte as KDE mixes them: 0.8 × FC + 0.2 × (3D, AE, E9).
    #[test]
    fn the_default_face_mixes_in_a_fifth_of_the_accent() {
        let face = BreezeTheme::new()
            .button()
            .primary_background
            .expect("named");
        assert_eq!(face.to_rgba8(), [214, 236, 248, 255]);
    }

    /// The default button is an accent-rimmed face, not a solid fill — the
    /// idiom that required per-variant borders in `ButtonTheme`.
    #[test]
    fn the_default_button_is_accent_rimmed() {
        for theme in [BreezeTheme::new(), BreezeTheme::dark()] {
            let b = theme.button();
            assert_ne!(
                b.primary_background,
                Some(palette::ACCENT),
                "primary must be a tinted face, not the solid accent"
            );
            assert!(b.primary_border.is_some());
            assert!(b.secondary_border.is_some());
            assert!(b.danger_border.is_some());
            // The danger face is the plain button face, tinted only in its
            // pointer states.
            assert_eq!(b.danger_background, b.secondary_background);
        }
    }

    /// The four-pixel radius is the shape language.
    #[test]
    fn the_geometry_is_the_four_pixel_language() {
        let theme = BreezeTheme::new();
        assert_eq!(theme.button().corner_radius, 4.0);
        assert_eq!(theme.text_input().corner_radius, 4.0);
        assert_eq!(theme.menu().corner_radius, 4.0);
        assert_eq!(theme.control_shape(), ControlShape::Rounded { radius: 4.0 });
        // The progress bar is the one deliberate pill.
        assert_eq!(theme.progress().bar_radius, 8.0);
    }

    /// Both appearances have to survive the debug validators, which is what
    /// catches a NaN or a negative blur in a value someone retunes.
    #[test]
    fn both_modes_validate() {
        for theme in [BreezeTheme::new(), BreezeTheme::dark()] {
            theme.button.debug_validate();
            theme.text_input.debug_validate();
            theme.checkbox.debug_validate();
            theme.radio.debug_validate();
            theme.toggle.debug_validate();
            theme.progress.debug_validate();
            theme.slider.debug_validate();
            theme.scroll_view.debug_validate();
            theme.tabs.debug_validate();
            theme.list.debug_validate();
            theme.table.debug_validate();
        }
    }

    /// Dark mode inverts the body, not the accent: the window and the text
    /// flip roles in luminance while the blue stays put.
    #[test]
    fn dark_inverts_the_body_not_the_accent() {
        let light = BreezeTheme::new();
        let dark = BreezeTheme::dark();
        assert!(light.colors().background.luminance() > dark.colors().background.luminance());
        assert!(dark.colors().text.luminance() > light.colors().text.luminance());
        assert_eq!(light.colors().primary, dark.colors().primary);
    }
}
