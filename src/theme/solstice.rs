//! Solstice Theme — Nocturnal precision with geometric clarity.
//!
//! A dark theme built on deep indigo surfaces rather than the neutral grays or
//! warm browns typical of dark interfaces. Hierarchy is expressed through borders
//! and subtle color steps, not shadows or blur — flat, structural, architectural.
//! The luminous violet accent is the only warmth, used sparingly like a signal
//! light in a quiet room.
//!
//! # Design Language
//!
//! | Axis | Decision |
//! |------|----------|
//! | Surfaces | Deep indigo-navy (cool-toned, not gray) |
//! | Depth | Crisp shadows with structural borders |
//! | Shape | Sharp (2px controls — geometric, crystalline) |
//! | Feedback | Tint (standard overlay darken/lighten) |
//! | Motion | Critically damped, fast — decisive, no bounce |
//! | Timing | Decisive (150ms submenu, 400ms tooltip) |
//! | Text fields | Underlined (bottom border only) |
//! | Separators | Full width — structural, unambiguous |
//! | Typography | Regular body (400), semibold headings (600) |
//!
//! # Color Palette
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #6D5FE6 | Luminous violet |
//! | Success | #4ADE80 | Cool green |
//! | Warning | #FACC15 | Warm yellow |
//! | Error | #F87171 | Soft red |
//! | Text Primary | #E2E4EE | Cool off-white |
//! | Text Secondary | #8B8FA4 | Blue-gray |
//! | Background | #0C0E1A | Deep indigo |
//! | Surface | #151825 | Navy |

use std::time::Duration;

use lumina::Color;

use super::{
    BadgeTheme, ButtonOrder, ButtonTheme, CheckboxTheme, ControlShape, Density, DialogTheme,
    ElevationStyle, FocusRingTheme, IconButtonMetrics, InteractionFeedback, InteractionStates,
    LabelTheme, ListTheme, MenuBarTheme, MenuTheme, MotionProfile, PanelTheme, PopoverTheme,
    ProgressTheme, RadioTheme, RadiusScale, ScrollOverscroll, ScrollViewTheme, SelectTheme,
    SeparatorStyle, ShadowLevel, ShadowPreset, SliderTheme, SpacingScale, SpinnerStyle,
    SplitViewTheme, StatusBarTheme, TableTheme, TabsTheme, TextDensity, TextFieldVariant,
    TextInputTheme, TextTier, Theme, ThemeColors, ThemeTiming, ThumbVisuals, ToastTheme,
    ToggleTheme, ToolbarTheme, TooltipTheme, TypeRamp, TypeScale,
};

/// Solstice theme color palette.
///
/// Cool indigo tones throughout. Every neutral has a blue undertone, giving
/// the interface a distinctive nocturnal quality. The violet accent provides
/// luminous contrast against the deep backgrounds.
#[allow(missing_docs)]
pub mod palette {
    use lumina::Color;

    // Accent colors — luminous violet (>= 4.5:1 with white ink)
    pub const ACCENT: Color = Color::hex(0x6D5FE6);
    pub const ACCENT_HOVER: Color = Color::hex(0x7D70ED);
    pub const ACCENT_PRESSED: Color = Color::hex(0x5E50D4);

    // Semantic colors — tuned for readability on indigo
    pub const SUCCESS: Color = Color::hex(0x4ADE80);
    pub const WARNING: Color = Color::hex(0xFACC15);
    pub const ERROR: Color = Color::hex(0xF87171);
    pub const INFO: Color = Color::hex(0x60A5FA);

    // Text colors — cool off-white, not warm
    pub const TEXT_PRIMARY: Color = Color::hex(0xE2E4EE);
    pub const TEXT_SECONDARY: Color = Color::hex(0x8B8FA4);
    pub const TEXT_TERTIARY: Color = Color::hex(0x676B84);

    // Surfaces — deep indigo progression
    //   background (deepest) → surface → surface_elevated
    pub const BACKGROUND: Color = Color::hex(0x0C0E1A);
    pub const SURFACE: Color = Color::hex(0x151825);
    pub const SURFACE_ELEVATED: Color = Color::hex(0x1E2133);

    // Borders — cool-tinted, visible, structural
    pub const BORDER: Color = Color::hex(0x2A2E42);
    pub const BORDER_FOCUSED: Color = ACCENT;
    pub const DIVIDER: Color = Color::hex(0x222538);

    // Focus — violet ring (>= 3.0:1 on surface)
    pub const FOCUS_RING: Color = Color::hex(0x6D5FE6).with_alpha(0.85);

    // Selection — violet at low alpha
    pub const SELECTION: Color = Color::hex(0x6D5FE6).with_alpha(0.20);

    // Overlays — cool white-blue tinted
    pub const HOVER_OVERLAY: Color = Color::hex(0xC0C8E0).with_alpha(0.06);
    pub const PRESS_OVERLAY: Color = Color::hex(0xC0C8E0).with_alpha(0.10);

    // Disabled
    pub const DISABLED_BG: Color = Color::hex(0x1A1D2C);
    pub const DISABLED_TEXT: Color = Color::hex(0x454862);
}

/// Solstice theme — nocturnal precision with geometric clarity.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::SolsticeTheme;
///
/// let theme = SolsticeTheme::new();
/// let btn = button("Save").theme(&theme).build();
/// ```
#[derive(Debug, Clone)]
pub struct SolsticeTheme {
    fields: super::ThemeFields,
}

impl Default for SolsticeTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl SolsticeTheme {
    /// Creates a new Solstice theme with default indigo palette.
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
                    row_stripe: palette::TEXT_PRIMARY.with_alpha(0.02),
                },

                spacing: SpacingScale::default(),

                // Tight radii — geometric, not rounded
                radii: RadiusScale::build(|r| {
                    r.none = 0.0;
                    r.sm = 2.0;
                    r.md = 2.0;
                    r.lg = 3.0;
                    r.xl = 4.0;
                    r.full = 9999.0;
                }),

                // Decisive — nothing lingers before it happens
                timing: ThemeTiming {
                    fast: Duration::from_millis(80),
                    normal: Duration::from_millis(150),
                    slow: Duration::from_millis(250),
                    tooltip_delay: Duration::from_millis(400),
                },

                focus_ring: FocusRingTheme {
                    color: palette::FOCUS_RING,
                    danger_color: palette::ERROR.with_alpha(0.45),
                    width: 2.0,
                    offset: 1.0,
                    keyboard_only: true,
                    ..Default::default()
                },

                // ─── Buttons ────────────────────────────────────────────
                // Sharp rectangles. Violet primary, ghost secondary.
                // 1px border on secondary — borders are structural in a flat theme.
                button: ButtonTheme {
                    height: 34.0,
                    padding_horizontal: 16.0,
                    padding_vertical: 7.0,
                    corner_radius: 2.0,
                    border_width: 1.0,
                    primary_background: Some(palette::ACCENT),
                    primary_hover: Some(palette::ACCENT_HOVER),
                    primary_pressed: Some(palette::ACCENT_PRESSED),
                    primary_text: Some(Color::WHITE),
                    secondary_background: Some(Color::TRANSPARENT),
                    secondary_text: Some(palette::ACCENT),
                    ghost_text_color: Some(palette::TEXT_PRIMARY),
                    ghost_hover_background: Some(palette::HOVER_OVERLAY),
                    ghost_border_color: None,
                    disabled_background: Some(palette::DISABLED_BG),
                    disabled_text: Some(palette::DISABLED_TEXT),
                    text: TextTier::Control,
                    gradient_strength: 0.0,
                    primary_surface: None,
                    secondary_surface: None,
                    danger_surface: None,
                    ..Default::default()
                },

                // ─── Text Input ─────────────────────────────────────────
                // Underlined variant: transparent background, bottom border only.
                // Focus shifts the bottom border to violet.
                text_input: TextInputTheme {
                    height: 34.0,
                    padding_horizontal: 4.0, // Minimal — underlined fields don't need side padding
                    padding_vertical: 7.0,
                    corner_radius: 0.0,
                    border_width: 1.5,
                    background: Some(Color::TRANSPARENT),
                    border_color: Some(palette::BORDER),
                    focus_border_color: Some(palette::ACCENT),
                    text_color: Some(palette::TEXT_PRIMARY),
                    placeholder_color: Some(palette::TEXT_TERTIARY),
                    selection_color: Some(palette::SELECTION),
                    cursor_color: Some(palette::ACCENT),
                    cursor_width: 1.5,
                    cursor_blink_ms: 530,
                    line_height_multiplier: None,
                    stepper_width: 28.0,
                    ..Default::default()
                },

                // ─── Checkbox ───────────────────────────────────────────
                // Sharp square — 1px radius so edges don't alias harshly.
                checkbox: CheckboxTheme {
                    size: 16.0,
                    corner_radius: 1.0,
                    border_width: 1.5,
                    label_gap: 8.0,
                    unchecked_background: Some(Color::TRANSPARENT),
                    unchecked_border: Some(palette::BORDER),
                    checked_background: Some(palette::ACCENT),
                    check_color: Some(Color::WHITE),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    ..Default::default()
                },

                // ─── Slider ─────────────────────────────────────────────
                // Thin track, small precise thumb. No shadow.
                // Thumb is white, becomes violet on press.
                slider: SliderTheme {
                    track_height: 3.0,
                    track_radius: 1.5,
                    track_background: Some(palette::BORDER),
                    track_fill: Some(palette::ACCENT),
                    thumb: InteractionStates {
                        idle: ThumbVisuals {
                            size: 14.0,
                            color: palette::TEXT_PRIMARY,
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: super::ThumbMaterial::Solid,
                        },
                        hover: Some(ThumbVisuals {
                            size: 16.0,
                            color: palette::TEXT_PRIMARY,
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: super::ThumbMaterial::Solid,
                        }),
                        pressed: Some(ThumbVisuals {
                            size: 16.0,
                            color: palette::ACCENT,
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: super::ThumbMaterial::Solid,
                        }),
                        disabled: Some(ThumbVisuals {
                            size: 14.0,
                            color: palette::DISABLED_TEXT,
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: super::ThumbMaterial::Solid,
                        }),
                        focused: None,
                    },
                    ..Default::default()
                },

                label: LabelTheme {
                    color: Some(palette::TEXT_PRIMARY),
                    secondary_color: Some(palette::TEXT_SECONDARY),
                },

                // ─── Panel ──────────────────────────────────────────────
                // Structural border plus a tight, crisp shadow.
                panel: PanelTheme {
                    padding: 16.0,
                    gap: 8.0,
                    corner_radius: 3.0,
                    border_width: 1.0,
                    background: Some(palette::SURFACE),
                    border_color: Some(palette::BORDER),
                    shadow: 4.0,
                    shadow_color: Some(Color::srgba(0.0, 0.0, 0.08, 0.50)),
                    glass_blur: 0.0,
                    material: None,
                    ..Default::default()
                },

                // ─── List ───────────────────────────────────────────────
                // Full-bleed highlights (no inset), sharp rows.
                list: ListTheme {
                    item_height: 36.0,
                    item_padding: 12.0,
                    gap: 0.0,
                    item_radius: 0.0, // Sharp — no rounded highlight pills
                    highlight_inset: 0.0,
                    hover_background: Some(palette::HOVER_OVERLAY),
                    selected_background: Some(palette::ACCENT),
                    selected_text: Some(Color::WHITE),
                    striped: false,
                    stripe_color: None,
                    ..Default::default()
                },

                // ─── Menu ───────────────────────────────────────────────
                // Geometric menu — sharp corners, visible border, crisp shadow.
                menu: MenuTheme {
                    corner_radius: 2.0,
                    border_width: 1.0,
                    padding: 4.0,
                    min_width: 200.0,
                    shadow: 6.0,
                    shadow_color: Color::srgba(0.0, 0.0, 0.08, 0.55),
                    background: Some(palette::SURFACE_ELEVATED),
                    background_gradient: None,
                    border_color: Some(palette::BORDER),
                    glass_blur: 0.0,
                    material: None,

                    item_height: 28.0,
                    item_padding: 12.0,
                    item_radius: 1.0,
                    highlight_inset: 4.0,
                    hover_background: Some(palette::ACCENT),
                    hover_text: None,
                    selected_background: Some(palette::ACCENT),
                    selected_text: Some(Color::WHITE),

                    shortcut_color: Some(palette::TEXT_TERTIARY),
                    hover_shortcut_color: None,
                    selected_shortcut_color: Some(Color::WHITE.with_alpha(0.7)),

                    chevron_color: Some(palette::TEXT_TERTIARY),
                    hover_chevron_color: None,
                    selected_chevron_color: Some(Color::WHITE),

                    separator_height: 1.0,
                    separator_color: Some(palette::DIVIDER),
                    separator_inset: 12.0,
                    separator_padding: 4.0,

                    section_color: Some(palette::TEXT_TERTIARY),
                    section_padding_top: 8.0,
                    item_text: TextTier::Control,
                    section_text: TextTier::Footnote,

                    checkmark_glyph: '\u{2713}',
                },

                // ─── Menu Bar ───────────────────────────────────────────
                menu_bar: MenuBarTheme {
                    height: 26.0,
                    background: Some(palette::SURFACE),
                    border_width: 1.0,
                    border_color: Some(palette::DIVIDER),
                    title_color: Some(palette::TEXT_PRIMARY),
                    active_background: Some(palette::ACCENT.with_alpha(0.15)),
                    active_text: Some(palette::ACCENT),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    title_padding_horizontal: 12.0,
                    title_text: TextTier::Callout,
                    gap: 0.0,
                    ..Default::default()
                },

                // ─── Select ─────────────────────────────────────────────
                select: SelectTheme {
                    trigger_min_width: 200.0,
                    ..Default::default()
                },

                // ─── Scroll View ────────────────────────────────────────
                // Thin, cool-tinted scrollbar.
                scroll_view: ScrollViewTheme {
                    scrollbar_width: 6.0,
                    min_thumb_height: 28.0,
                    scrollbar_radius: 1.0, // Nearly sharp
                    track_color: Some(Color::TRANSPARENT),
                    thumb_color: Some(Color::hex(0xC0C8E0).with_alpha(0.18)),
                    thumb_hover_color: Some(Color::hex(0xC0C8E0).with_alpha(0.30)),
                    auto_hide: true,
                    fade_duration: 0.2,
                    ..Default::default()
                },

                // ─── Tabs ───────────────────────────────────────────────
                // Clean bottom indicator, tight spacing.
                tabs: TabsTheme {
                    height: 36.0,
                    padding_horizontal: 16.0,
                    gap: 0.0,
                    indicator_height: 2.0,
                    indicator_color: Some(palette::ACCENT),
                    active_text: Some(palette::TEXT_PRIMARY),
                    inactive_text: Some(palette::TEXT_TERTIARY),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    border_bottom: Some((1.0, palette::DIVIDER)),
                    indicator_radius: 0.0, // Sharp indicator
                    ..Default::default()
                },

                // ─── Toast ──────────────────────────────────────────────
                toast: ToastTheme {
                    min_height: 40.0,
                    padding_horizontal: 16.0,
                    padding_vertical: 10.0,
                    corner_radius: 2.0,
                    background: Some(palette::SURFACE_ELEVATED),
                    text_color: Some(palette::TEXT_PRIMARY),
                    shadow: 5.0,
                    shadow_color: Some(Color::srgba(0.0, 0.0, 0.08, 0.50)),
                    max_width: 360.0,
                    text: TextTier::Body,
                    dismiss_placement: super::ControlPlacement::Inline,
                    dismiss_inset: 8.0,
                    info_background: None,
                    success_background: None,
                    warning_background: None,
                    error_background: None,
                    ..Default::default()
                },

                // ─── Toggle ─────────────────────────────────────────────
                // Rectangular track with small radius — geometric but readable.
                // The toggle is the one widget where fully sharp looks ambiguous,
                // so it gets 4px — enough to read as a toggle, not a button.
                toggle: ToggleTheme {
                    track_width: 36.0,
                    track_height: 20.0,
                    knob_width: 16.0,
                    knob_height: 16.0,
                    knob_inset: 2.0,
                    label_gap: 8.0,
                    text: TextTier::Control,
                    on_color: Some(palette::ACCENT),
                    off_color: Some(palette::BORDER),
                    knob_color: Some(palette::TEXT_PRIMARY),
                    on_knob_color: None,
                    off_hover_color: Some(Color::hex(0x343858)),
                    on_hover_color: Some(palette::ACCENT_HOVER),
                    knob_shadow_softness: 0.0,
                    knob_shadow_color: Color::TRANSPARENT,
                    knob_shadow_offset: [0.0, 0.0],
                    track_radius: Some(4.0),
                    knob_radius: Some(2.0),
                    track_border_width: 0.0,
                    off_border_color: None,
                    on_border_color: None,
                    ..Default::default()
                },

                // ─── Radio ──────────────────────────────────────────────
                // Geometric radios — sharp squares with a sharp inner dot,
                // consistent with the overall crystalline shape language.
                radio: RadioTheme {
                    circle_size: 18.0,
                    dot_size: 8.0,
                    border_width: 1.5,
                    label_gap: 8.0,
                    group_gap: 8.0,
                    unchecked_border: Some(palette::BORDER),
                    checked_border: Some(palette::ACCENT),
                    dot_color: Some(palette::TEXT_PRIMARY),
                    hover_color: Some(palette::HOVER_OVERLAY),
                    corner_radius: Some(2.0),
                    dot_corner_radius: Some(1.0),
                    ..Default::default()
                },

                // ─── Progress ───────────────────────────────────────────
                // Arc spinner, nearly sharp bar.
                progress: ProgressTheme {
                    bar_height: 4.0,
                    bar_radius: 1.0,
                    track_color: Some(palette::BORDER),
                    fill_color: Some(palette::ACCENT),
                    spinner_size: 22.0,
                    spinner_stroke_width: 2.5,
                    spinner_color: Some(palette::ACCENT),
                    spinner_style: SpinnerStyle::Arc {
                        sweep: 0.75,
                        gradient: false, // Solid arc — no gradient, matches the precise aesthetic
                    },
                    ..Default::default()
                },

                // ─── Split View ─────────────────────────────────────────
                split_view: SplitViewTheme {
                    divider_width: 3.0,
                    divider_color: Some(palette::DIVIDER),
                    divider_hover_color: Some(palette::ACCENT.with_alpha(0.30)),
                    divider_drag_color: Some(palette::ACCENT),
                    show_handle: false, // Clean — no handle dots, the divider is the handle
                    handle_color: None,
                    handle_length: 24.0,
                    ..Default::default()
                },

                // ─── Table ──────────────────────────────────────────────
                // Structural grid lines, no striping — borders do the work.
                table: TableTheme {
                    header_background: Some(palette::SURFACE),
                    header_text_color: Some(palette::TEXT_SECONDARY),
                    header_text: TextTier::Callout,
                    cell_text: TextTier::Body,
                    header_height: 32.0,
                    row_height: 36.0,
                    cell_padding_h: 12.0,
                    cell_padding_v: 6.0,
                    border_color: Some(palette::DIVIDER),
                    border_width: 1.0,
                    striped: false, // Borders define structure, not stripes
                    stripe_color: None,
                    resize_handle_width: 6.0,
                    resize_handle_color: Some(palette::ACCENT.with_alpha(0.4)),
                    sort_indicator_color: Some(palette::TEXT_SECONDARY),
                },

                icon_button: IconButtonMetrics {
                    visual_size: 22.0,
                    corner_radius: 2.0,
                    hover_opacity: 0.08,
                },

                widget_icons: None,
            },
        }
    }

    /// Creates a Solstice theme with a custom accent color.
    ///
    /// The accent propagates to buttons, focus rings, selections, tabs,
    /// menus, toggles, sliders, and all other accent-derived values.
    pub fn with_accent(accent: Color) -> Self {
        let mut theme = Self::new();
        theme.fields.apply_accent(accent, true);
        if let Some(ref mut p) = theme.fields.slider.thumb.pressed {
            p.color = accent;
        }
        theme.fields.menu_bar.active_background = Some(accent.with_alpha(0.15));
        theme.fields.menu_bar.active_text = Some(accent);
        theme
    }

    /// Sets pre-loaded widget icon textures on this theme.
    pub fn with_widget_icons(mut self, icons: crate::icons::WidgetIcons) -> Self {
        self.fields.widget_icons = Some(icons);
        self
    }
}

// =============================================================================
// Theme Trait Implementation
// =============================================================================

impl Theme for SolsticeTheme {
    super::delegate_theme_fields!(self.fields);

    fn selection_handles(&self) -> super::HandleTheme {
        super::HandleTheme::teardrop()
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme::bar(2.0)
    }

    fn dialog(&self) -> DialogTheme {
        DialogTheme {
            corner_radius: 2.0,
            background: Some(palette::SURFACE_ELEVATED),
            border_color: Some(palette::BORDER),
            border_width: 1.0,
            shadow: 6.0,
            ..DialogTheme::default()
        }
    }

    fn popover_theme(&self) -> PopoverTheme {
        PopoverTheme {
            background: Some(palette::SURFACE_ELEVATED),
            border_width: 1.0,
            border_color: Some(palette::BORDER),
            corner_radius: 2.0,
            shadow_level: ShadowLevel::Sm,
            padding: 8.0,
            ..PopoverTheme::default()
        }
    }

    fn tooltip_theme(&self) -> TooltipTheme {
        TooltipTheme {
            background: Some(palette::SURFACE_ELEVATED),
            text_color: Some(palette::TEXT_PRIMARY),
            corner_radius: 2.0,
            shadow_level: ShadowLevel::Sm,
            border_width: 1.0,
            border_color: Some(palette::BORDER),
            ..TooltipTheme::default()
        }
    }

    fn toolbar(&self) -> ToolbarTheme {
        ToolbarTheme {
            height: 34.0,
            background: Some(palette::SURFACE),
            border_width: 1.0,
            border_color: Some(palette::DIVIDER),
            item_radius: 2.0,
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

    /// Sharp 2px badges and chips matching Solstice's geometric vocabulary.
    fn badge(&self) -> BadgeTheme {
        BadgeTheme {
            corner_radius: Some(2.0),
            border_width: 1.0,
            chip_corner_radius: Some(2.0),
            chip_border_width: 1.0,
            ..BadgeTheme::default()
        }
    }

    // =========================================================================
    // Platform Abstractions — Solstice's design personality
    // =========================================================================

    /// Standard tint feedback — overlay darken/lighten.
    fn interaction_feedback(&self) -> InteractionFeedback {
        InteractionFeedback::Tint
    }

    /// Standard desktop density.
    fn density(&self) -> Density {
        Density::build(|d| {
            d.scale = 1.0;
            d.min_target_size = 24.0;
            d.text = TextDensity::Standard;
        })
    }

    /// Sharp controls — 2px radius, geometric and precise.
    fn control_shape(&self) -> ControlShape {
        ControlShape::Sharp
    }

    /// Shadow — crisp, tight shadows reinforce the geometric precision.
    fn elevation_style(&self) -> ElevationStyle {
        ElevationStyle::Shadow
    }

    /// Clean stop — no bounce, no glow.
    fn scroll_overscroll(&self) -> ScrollOverscroll {
        ScrollOverscroll::Clamp
    }

    /// Confirm trailing (standard).
    fn button_order(&self) -> ButtonOrder {
        ButtonOrder::ConfirmTrailing
    }

    /// Full-width separators — structural, unambiguous.
    fn separator_style(&self) -> SeparatorStyle {
        SeparatorStyle::FullWidth
    }

    /// Underlined text fields — bottom border only, minimal chrome.
    fn text_field_variant(&self) -> TextFieldVariant {
        TextFieldVariant::Underlined
    }

    /// Regular body, semibold headings, one size down from neutral: 13px
    /// text in controls and copy, 12px chrome, and the large tiers tracked
    /// tight — compact precision.
    fn type_scale(&self) -> TypeScale {
        let neutral = TypeRamp::neutral();
        TypeScale::build(|t| {
            t.body_weight = 400;
            t.heading_weight = 600;
            t.label_weight = 500;
            t.ramp = neutral
                .with(
                    TextTier::Display,
                    neutral[TextTier::Display].letter_spacing(-1.0),
                )
                .with(
                    TextTier::Title,
                    neutral[TextTier::Title].letter_spacing(-0.5),
                )
                .with_size(TextTier::Subheading, 13.0)
                .with_size(TextTier::Body, 13.0)
                .with_size(TextTier::Control, 13.0)
                .with_size(TextTier::Callout, 12.0)
                .with_size(TextTier::Footnote, 10.0);
        })
    }

    /// Critically damped, fast — decisive motion with no oscillation.
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile::build(|m| {
            m.spring_duration = Duration::from_millis(200);
            m.spring_bounce = 0.0;
        })
    }

    /// Crisp, tight shadows — indigo-tinted, minimal softness, small offset.
    fn shadow_preset(&self, level: ShadowLevel) -> ShadowPreset {
        match level {
            ShadowLevel::None => ShadowPreset::NONE,
            ShadowLevel::Xs => ShadowPreset {
                softness: 1.0,
                color: Color::srgba(0.0, 0.0, 0.08, 0.30),
                offset: [0.0, 0.5],
            },
            ShadowLevel::Sm => ShadowPreset {
                softness: 3.0,
                color: Color::srgba(0.0, 0.0, 0.08, 0.40),
                offset: [0.0, 1.0],
            },
            ShadowLevel::Md => ShadowPreset {
                softness: 5.0,
                color: Color::srgba(0.0, 0.0, 0.08, 0.45),
                offset: [0.0, 1.5],
            },
            ShadowLevel::Lg => ShadowPreset {
                softness: 8.0,
                color: Color::srgba(0.0, 0.0, 0.08, 0.50),
                offset: [0.0, 2.0],
            },
            ShadowLevel::Xl => ShadowPreset {
                softness: 12.0,
                color: Color::srgba(0.0, 0.0, 0.08, 0.55),
                offset: [0.0, 3.0],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ShadowLevel;

    #[test]
    fn solstice_theme_creates() {
        let theme = SolsticeTheme::new();
        assert_eq!(
            theme.colors().primary.linear_r(),
            palette::ACCENT.linear_r()
        );
        assert_eq!(
            theme.colors().background.linear_r(),
            palette::BACKGROUND.linear_r()
        );
    }

    #[test]
    fn solstice_theme_with_accent() {
        let cyan = Color::srgb(0.2, 0.8, 0.9);
        let theme = SolsticeTheme::with_accent(cyan);
        assert_eq!(theme.colors().primary.linear_r(), cyan.linear_r());
        assert_eq!(
            theme.button().primary_background.unwrap().linear_r(),
            cyan.linear_r()
        );
        assert_eq!(
            theme.tabs().indicator_color.unwrap().linear_r(),
            cyan.linear_r()
        );
    }

    #[test]
    fn with_accent_propagates_to_all_fields() {
        let pink = Color::srgb(0.9, 0.3, 0.6);
        let theme = SolsticeTheme::with_accent(pink);

        // Core
        assert_eq!(theme.colors().primary.linear_r(), pink.linear_r());
        assert_eq!(theme.colors().focus_ring.linear_r(), pink.linear_r());
        assert_eq!(theme.colors().selection.linear_r(), pink.linear_r());

        // Widgets
        assert_eq!(
            theme.checkbox().checked_background.unwrap().linear_r(),
            pink.linear_r()
        );
        assert_eq!(
            theme.slider().track_fill.unwrap().linear_r(),
            pink.linear_r()
        );
        assert_eq!(theme.toggle().on_color.unwrap().linear_r(), pink.linear_r());
        assert_eq!(
            theme.radio().checked_border.unwrap().linear_r(),
            pink.linear_r()
        );
        assert_eq!(
            theme.progress().fill_color.unwrap().linear_r(),
            pink.linear_r()
        );
        assert_eq!(
            theme.menu().hover_background.unwrap().linear_r(),
            pink.linear_r()
        );
        assert_eq!(
            theme.list().selected_background.unwrap().linear_r(),
            pink.linear_r()
        );

        // Hover/pressed derived
        let hover = theme.button().primary_hover.unwrap();
        let pressed = theme.button().primary_pressed.unwrap();
        assert!(
            hover.linear_r() > pink.linear_r(),
            "Hover should be lightened for dark theme"
        );
        assert!(
            pressed.linear_r() < pink.linear_r(),
            "Pressed should be darker than base"
        );
    }

    #[test]
    fn solstice_design_language_coherent() {
        let theme = SolsticeTheme::new();

        // Crisp shadows — increase with level
        assert_eq!(theme.shadow_preset(ShadowLevel::None).softness, 0.0);
        assert!(theme.shadow_preset(ShadowLevel::Sm).softness > 0.0);
        assert!(
            theme.shadow_preset(ShadowLevel::Xl).softness
                > theme.shadow_preset(ShadowLevel::Sm).softness
        );

        // Shadow elevation
        assert_eq!(theme.elevation_style(), ElevationStyle::Shadow);

        // Panel: shadow, no glass
        assert!(theme.panel().shadow > 0.0);
        assert_eq!(theme.panel().glass_blur, 0.0);

        // Sharp control shape
        assert_eq!(theme.control_shape(), ControlShape::Sharp);

        // Underlined text fields
        assert_eq!(theme.text_field_variant(), TextFieldVariant::Underlined);

        // Tint interaction feedback
        assert_eq!(theme.interaction_feedback(), InteractionFeedback::Tint);

        // Clamp overscroll
        assert_eq!(theme.scroll_overscroll(), ScrollOverscroll::Clamp);

        // Full-width separators
        assert_eq!(theme.separator_style(), SeparatorStyle::FullWidth);

        // Tight radii
        assert_eq!(theme.radii().md, 2.0);
        assert_eq!(theme.radii().lg, 3.0);

        // Decisive timing
        assert!(theme.timing().fast < Duration::from_millis(100));

        // Sharp geometric geometry carries through overlays, bars, and badges
        assert_eq!(theme.dialog().corner_radius, 2.0);
        assert_eq!(theme.dialog().shadow, 6.0);
        assert_eq!(theme.popover_theme().corner_radius, 2.0);
        assert_eq!(theme.tooltip_theme().corner_radius, 2.0);
        assert_eq!(theme.tooltip_theme().border_width, 1.0);
        assert_eq!(theme.toolbar().item_radius, 2.0);
        assert_eq!(theme.badge().corner_radius, Some(2.0));
        assert_eq!(theme.badge().chip_corner_radius, Some(2.0));
    }

    #[test]
    fn solstice_cool_palette_coherent() {
        // Surfaces have cool blue undertone — blue channel higher than red
        let bg = palette::BACKGROUND;
        let surf = palette::SURFACE;
        let elev = palette::SURFACE_ELEVATED;

        // Surfaces get progressively lighter
        assert!(surf.linear_r() > bg.linear_r());
        assert!(elev.linear_r() > surf.linear_r());

        // Cool undertone: blue > red in surfaces
        assert!(
            bg.linear_b() > bg.linear_r(),
            "Background should have blue undertone"
        );
        assert!(
            surf.linear_b() > surf.linear_r(),
            "Surface should have blue undertone"
        );
    }

    #[test]
    fn solstice_implements_theme_trait() {
        let theme = SolsticeTheme::new();
        let _: &dyn Theme = &theme;
    }
}
