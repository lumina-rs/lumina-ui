//! Ember Theme — Warm dark mode with tonal depth.
//!
//! A dark theme built on warm charcoal tones rather than the cool blue-grays
//! typical of dark interfaces. Surfaces shift from deep walnut to warm stone
//! as they rise in elevation, paired with soft warm shadows instead of glass.
//! The amber accent feels like firelight — distinctive without being loud.
//!
//! # Design Language
//!
//! | Axis | Decision |
//! |------|----------|
//! | Surfaces | Warm charcoal (brown-tinted, not blue-gray) |
//! | Depth | Tonal elevation with warm shadows |
//! | Shape | Rounded (10px controls, generous but not pill) |
//! | Feedback | Scale on press (0.97× — subtle tactile compression) |
//! | Motion | Underdamped springs (gentle bounce) |
//! | Timing | Patient (250ms submenu, 600ms tooltip) |
//! | Text fields | Filled variant (tonal background, no visible border) |
//! | Separators | Inset from leading edge |
//! | Typography | Medium body (500), bold headings (700) |
//!
//! # Color Palette
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #D48A2E | Amber (warm, firelight) |
//! | Success | #5CB870 | Warm green |
//! | Warning | #E8A832 | Gold |
//! | Error | #E56B62 | Warm red |
//! | Text Primary | #F0E8E0 | Cream white |
//! | Text Secondary | #A09890 | Warm gray |
//! | Background | #1A1614 | Deep warm brown |
//! | Surface | #252220 | Warm charcoal |

use std::time::Duration;

use lumina::Color;

use super::{
    BadgeTheme, ButtonOrder, ButtonTheme, CheckboxTheme, ControlShape, Density, DialogTheme,
    ElevationStyle, FocusIndicatorStyle, FocusRingTheme, IconButtonMetrics, InteractionFeedback,
    InteractionStates, LabelTheme, ListTheme, MenuBarTheme, MenuTheme, MotionProfile, PanelTheme,
    PopoverTheme, ProgressTheme, RadioTheme, RadiusScale, ScrollOverscroll, ScrollViewTheme,
    SelectTheme, SeparatorStyle, ShadowLevel, ShadowPreset, SliderTheme, SpacingScale,
    SpinnerStyle, SplitViewTheme, StatusBarTheme, TableTheme, TabsTheme, TextDensity,
    TextFieldVariant, TextInputTheme, TextTier, Theme, ThemeColors, ThemeTiming, ThumbVisuals,
    ToastTheme, ToggleTheme, ToolbarTheme, TooltipTheme, TypeRamp, TypeScale, best_ink,
};

/// Ember theme color palette.
///
/// Warm-tinted dark colors. Every neutral has a brown undertone, creating
/// a cohesive warmth that cool-gray palettes lack. The accent is amber —
/// a natural complement to the warm grays.
#[allow(missing_docs)]
pub mod palette {
    use lumina::Color;

    // Accent colors — amber/copper, like firelight
    pub const ACCENT: Color = Color::hex(0xD48A2E);
    pub const ACCENT_HOVER: Color = Color::hex(0xE09538);
    pub const ACCENT_PRESSED: Color = Color::hex(0xC07824);

    // Semantic colors — warm-shifted to match the palette
    pub const SUCCESS: Color = Color::hex(0x5CB870);
    pub const WARNING: Color = Color::hex(0xE8A832);
    pub const ERROR: Color = Color::hex(0xE56B62);
    pub const INFO: Color = Color::hex(0x5E9ECF);

    // Text colors — cream, not pure white
    pub const TEXT_PRIMARY: Color = Color::hex(0xF0E8E0);
    pub const TEXT_SECONDARY: Color = Color::hex(0xA09890);
    pub const TEXT_TERTIARY: Color = Color::hex(0x7A726C);

    // Surfaces — warm charcoal progression
    //   background (deepest) → surface → surface_elevated (warmest)
    pub const BACKGROUND: Color = Color::hex(0x1A1614);
    pub const SURFACE: Color = Color::hex(0x252220);
    pub const SURFACE_ELEVATED: Color = Color::hex(0x312D2A);

    // Borders — warm-tinted translucency
    pub const BORDER: Color = Color::hex(0xF0E0D0).with_alpha(0.12);
    pub const DIVIDER: Color = Color::hex(0x3A3532);

    // Focus — accent @ 60% alpha
    pub const FOCUS_RING: Color = Color::hex(0xD48A2E).with_alpha(0.60);

    // Selection — accent @ 25% alpha
    pub const SELECTION: Color = Color::hex(0xD48A2E).with_alpha(0.25);

    // Overlays — cream-tinted for warm feel
    pub const HOVER_OVERLAY: Color = Color::hex(0xF0E0D0).with_alpha(0.06);
    pub const PRESS_OVERLAY: Color = Color::hex(0xF0E0D0).with_alpha(0.10);

    // Disabled
    pub const DISABLED_BG: Color = Color::hex(0x302C28);
    pub const DISABLED_TEXT: Color = Color::hex(0x5E5850);
}

/// Ember theme — warm dark mode with tonal depth.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::EmberTheme;
///
/// let theme = EmberTheme::new();
/// let btn = button("Save").theme(&theme).build();
/// ```
#[derive(Debug, Clone)]
pub struct EmberTheme {
    fields: super::ThemeFields,
}

impl Default for EmberTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl EmberTheme {
    /// Creates a new Ember theme with default warm palette.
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
                    row_stripe: Color::hex(0xF0E0D0).with_alpha(0.02),
                },

                // Standard spacing — Ember's warmth is in color, not density
                spacing: SpacingScale::default(),

                // Generous radii — approachable, not sharp
                radii: RadiusScale::build(|r| {
                    r.none = 0.0;
                    r.sm = 4.0;
                    r.md = 8.0;
                    r.lg = 10.0;
                    r.xl = 14.0;
                    r.full = 9999.0;
                }),

                // Patient — warmth extends to how long the interface waits
                timing: ThemeTiming {
                    fast: Duration::from_millis(120),
                    normal: Duration::from_millis(250),
                    slow: Duration::from_millis(350),
                    tooltip_delay: Duration::from_millis(600),
                },

                focus_ring: FocusRingTheme {
                    style: FocusIndicatorStyle::Ring,
                    color: palette::FOCUS_RING,
                    danger_color: palette::ERROR.with_alpha(0.50),
                    width: 2.5,
                    offset: 2.0,
                    keyboard_only: true,
                },

                // ─── Buttons ────────────────────────────────────────────
                // Filled primary with amber, ghost buttons for secondary.
                // No gradient — flat tonal surfaces.
                button: ButtonTheme {
                    height: 36.0,
                    padding_horizontal: 18.0,
                    padding_vertical: 8.0,
                    corner_radius: 10.0,
                    border_width: 0.0, // No borders — tonal only
                    primary_background: Some(palette::ACCENT),
                    primary_hover: Some(palette::ACCENT_HOVER),
                    primary_pressed: Some(palette::ACCENT_PRESSED),
                    primary_text: Some(Color::hex(0x1A1614)), // Dark text on amber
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
                // Filled variant: tonal background, no visible border at rest.
                // Focus adds an accent border to indicate active state.
                text_input: TextInputTheme {
                    height: 38.0,
                    padding_horizontal: 14.0,
                    padding_vertical: 8.0,
                    corner_radius: 10.0,
                    border_width: 1.5,
                    background: Some(palette::SURFACE_ELEVATED),
                    border_color: Some(Color::TRANSPARENT), // No border at rest
                    focus_border_color: Some(palette::ACCENT),
                    text_color: Some(palette::TEXT_PRIMARY),
                    placeholder_color: Some(palette::TEXT_TERTIARY),
                    selection_color: Some(palette::SELECTION),
                    cursor_color: Some(palette::ACCENT),
                    cursor_width: 2.0,
                    cursor_blink_ms: 530,
                    line_height_multiplier: None,
                    stepper_width: 32.0,
                    ..Default::default()
                },

                // ─── Checkbox ───────────────────────────────────────────
                // Tonal unchecked (surface elevated), amber when checked.
                checkbox: CheckboxTheme {
                    size: 18.0,
                    corner_radius: 5.0,
                    border_width: 1.5,
                    label_gap: 8.0,
                    unchecked_background: Some(palette::SURFACE_ELEVATED),
                    unchecked_border: Some(palette::TEXT_TERTIARY),
                    checked_background: Some(palette::ACCENT),
                    check_color: Some(Color::hex(0x1A1614)), // Dark checkmark
                    hover_background: Some(palette::HOVER_OVERLAY),
                    ..Default::default()
                },

                // ─── Slider ─────────────────────────────────────────────
                // No glass, no shadow on thumb — tonal consistency.
                // Thumb is a solid cream circle, track fills with amber.
                slider: SliderTheme {
                    track_height: 4.0,
                    track_radius: 2.0,
                    track_background: Some(Color::hex(0xF0E0D0).with_alpha(0.10)),
                    track_fill: Some(palette::ACCENT),
                    thumb: InteractionStates {
                        idle: ThumbVisuals {
                            size: 18.0,
                            color: palette::TEXT_PRIMARY,
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: super::ThumbMaterial::Solid,
                        },
                        hover: Some(ThumbVisuals {
                            size: 20.0,
                            color: palette::TEXT_PRIMARY,
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: super::ThumbMaterial::Solid,
                        }),
                        pressed: Some(ThumbVisuals {
                            size: 22.0,
                            color: palette::ACCENT,
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                            shadow_softness: 0.0,
                            shadow_color: Color::TRANSPARENT,
                            shadow_offset: [0.0, 0.0],
                            material: super::ThumbMaterial::Solid,
                        }),
                        disabled: Some(ThumbVisuals {
                            size: 18.0,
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
                // Tonal surface with a warm soft shadow — firelight casts shadows.
                panel: PanelTheme {
                    padding: 16.0,
                    gap: 8.0,
                    corner_radius: 14.0,
                    border_width: 1.0,
                    background: Some(palette::SURFACE),
                    border_color: Some(palette::BORDER),
                    shadow: 6.0,
                    shadow_color: Some(Color::srgba(0.05, 0.02, 0.0, 0.35)),
                    glass_blur: 0.0,
                    material: None,
                    ..Default::default()
                },

                // ─── List ───────────────────────────────────────────────
                // Amber selection highlight, inset highlight for refinement.
                list: ListTheme {
                    item_height: 40.0,
                    item_padding: 14.0,
                    gap: 2.0,
                    item_radius: 8.0,
                    highlight_inset: 4.0,
                    hover_background: Some(palette::HOVER_OVERLAY),
                    selected_background: Some(palette::ACCENT),
                    selected_text: Some(Color::hex(0x1A1614)),
                    striped: false,
                    stripe_color: None,
                    ..Default::default()
                },

                // ─── Menu ───────────────────────────────────────────────
                // Warm elevated surface with soft shadow.
                menu: MenuTheme {
                    corner_radius: 10.0,
                    border_width: 1.0,
                    padding: 4.0,
                    min_width: 200.0,
                    shadow: 10.0,
                    shadow_color: Color::srgba(0.05, 0.02, 0.0, 0.40),
                    background: Some(palette::SURFACE_ELEVATED),
                    background_gradient: None,
                    border_color: Some(palette::BORDER),
                    glass_blur: 0.0,
                    material: None,

                    item_height: 30.0,
                    item_padding: 12.0,
                    item_radius: 6.0,
                    highlight_inset: 4.0,
                    hover_background: Some(palette::ACCENT),
                    hover_text: None,
                    selected_background: Some(palette::ACCENT),
                    selected_text: Some(Color::hex(0x1A1614)),

                    shortcut_color: Some(palette::TEXT_TERTIARY),
                    hover_shortcut_color: None,
                    selected_shortcut_color: Some(Color::hex(0x1A1614).with_alpha(0.6)),

                    chevron_color: Some(palette::TEXT_TERTIARY),
                    hover_chevron_color: None,
                    selected_chevron_color: Some(Color::hex(0x1A1614)),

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
                    height: 28.0,
                    background: Some(palette::SURFACE),
                    border_width: 1.0,
                    border_color: Some(palette::DIVIDER),
                    title_color: Some(palette::TEXT_PRIMARY),
                    active_background: Some(palette::ACCENT.with_alpha(0.15)),
                    active_text: Some(palette::ACCENT),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    title_padding_horizontal: 14.0,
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
                // Warm-tinted scrollbar, auto-hide.
                scroll_view: ScrollViewTheme {
                    scrollbar_width: 7.0,
                    min_thumb_height: 32.0,
                    scrollbar_radius: 3.5,
                    track_color: Some(Color::TRANSPARENT),
                    thumb_color: Some(Color::hex(0xF0E0D0).with_alpha(0.20)),
                    thumb_hover_color: Some(Color::hex(0xF0E0D0).with_alpha(0.35)),
                    auto_hide: true,
                    fade_duration: 0.3,
                    ..Default::default()
                },

                // ─── Tabs ───────────────────────────────────────────────
                // Amber indicator, warm inactive text.
                tabs: TabsTheme {
                    height: 40.0,
                    padding_horizontal: 18.0,
                    gap: 0.0,
                    indicator_height: 2.5,
                    indicator_color: Some(palette::ACCENT),
                    active_text: Some(palette::ACCENT),
                    inactive_text: Some(palette::TEXT_SECONDARY),
                    hover_background: Some(palette::HOVER_OVERLAY),
                    border_bottom: Some((1.0, palette::DIVIDER)),
                    indicator_radius: 1.25,
                    ..Default::default()
                },

                // ─── Toast ──────────────────────────────────────────────
                toast: ToastTheme {
                    min_height: 44.0,
                    padding_horizontal: 16.0,
                    padding_vertical: 12.0,
                    corner_radius: 12.0,
                    background: Some(palette::SURFACE_ELEVATED),
                    text_color: Some(palette::TEXT_PRIMARY),
                    shadow: 8.0,
                    shadow_color: Some(Color::srgba(0.05, 0.02, 0.0, 0.35)),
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
                // Amber on-track, warm off-track. Knob is cream.
                toggle: ToggleTheme {
                    track_width: 40.0,
                    track_height: 22.0,
                    knob_width: 18.0,
                    knob_height: 18.0,
                    knob_inset: 2.0,
                    label_gap: 8.0,
                    text: TextTier::Control,
                    on_color: Some(palette::ACCENT),
                    off_color: Some(Color::hex(0xF0E0D0).with_alpha(0.08)),
                    knob_color: Some(palette::TEXT_PRIMARY),
                    on_knob_color: Some(palette::BACKGROUND),
                    off_hover_color: Some(Color::hex(0xF0E0D0).with_alpha(0.12)),
                    on_hover_color: Some(palette::ACCENT_HOVER),
                    knob_shadow_softness: 2.0,
                    knob_shadow_color: Color::srgba(0.05, 0.02, 0.0, 0.25),
                    knob_shadow_offset: [0.0, 1.0],
                    track_radius: None, // Pill
                    knob_radius: None,  // Pill
                    track_border_width: 1.5,
                    off_border_color: Some(Color::hex(0xF0E0D0).with_alpha(0.15)),
                    on_border_color: None,
                    ..Default::default()
                },

                // ─── Radio ──────────────────────────────────────────────
                radio: RadioTheme {
                    circle_size: 20.0,
                    dot_size: 10.0,
                    border_width: 1.5,
                    label_gap: 8.0,
                    group_gap: 8.0,
                    unchecked_border: Some(palette::TEXT_TERTIARY),
                    checked_border: Some(palette::ACCENT),
                    dot_color: Some(palette::TEXT_PRIMARY),
                    hover_color: Some(palette::HOVER_OVERLAY),
                    ..Default::default()
                },

                // ─── Progress ───────────────────────────────────────────
                // Arc spinner rather than radial dots.
                progress: ProgressTheme {
                    bar_height: 6.0,
                    bar_radius: 3.0,
                    track_color: Some(Color::hex(0xF0E0D0).with_alpha(0.08)),
                    fill_color: Some(palette::ACCENT),
                    spinner_size: 24.0,
                    spinner_stroke_width: 3.0,
                    spinner_color: Some(palette::ACCENT),
                    spinner_style: SpinnerStyle::Arc {
                        sweep: 0.75,
                        gradient: true,
                    },
                    ..Default::default()
                },

                // ─── Split View ─────────────────────────────────────────
                split_view: SplitViewTheme {
                    divider_width: 4.0,
                    divider_color: Some(palette::DIVIDER),
                    divider_hover_color: Some(palette::ACCENT.with_alpha(0.30)),
                    divider_drag_color: Some(palette::ACCENT),
                    show_handle: true,
                    handle_color: Some(palette::TEXT_TERTIARY),
                    handle_length: 24.0,
                    ..Default::default()
                },

                // ─── Table ──────────────────────────────────────────────
                table: TableTheme {
                    header_background: Some(palette::SURFACE),
                    header_text_color: Some(palette::TEXT_SECONDARY),
                    header_text: TextTier::Callout,
                    cell_text: TextTier::Body,
                    header_height: 36.0,
                    row_height: 40.0,
                    cell_padding_h: 12.0,
                    cell_padding_v: 8.0,
                    border_color: Some(palette::DIVIDER),
                    border_width: 1.0,
                    striped: true, // Subtle striping suits the warm tonal language
                    stripe_color: None,
                    resize_handle_width: 6.0,
                    resize_handle_color: Some(palette::ACCENT.with_alpha(0.4)),
                    sort_indicator_color: Some(palette::TEXT_SECONDARY),
                },

                icon_button: IconButtonMetrics {
                    visual_size: 24.0,
                    corner_radius: 12.0,
                    hover_opacity: 0.10,
                },

                widget_icons: None,
            },
        }
    }

    /// Creates an Ember theme with a custom accent color.
    ///
    /// The accent propagates to buttons, focus rings, selections, tabs,
    /// menus, toggles, sliders, and all other accent-derived values.
    pub fn with_accent(accent: Color) -> Self {
        let on_text = if best_ink(accent) == Color::WHITE {
            Color::WHITE
        } else {
            palette::BACKGROUND
        };
        let mut theme = Self::new();
        theme.fields.apply_accent(accent, true);
        if let Some(ref mut p) = theme.fields.slider.thumb.pressed {
            p.color = accent;
        }
        theme.fields.button.primary_text = Some(on_text);
        theme.fields.checkbox.check_color = Some(on_text);
        theme.fields.toggle.on_knob_color = Some(on_text);
        theme.fields.menu.selected_text = Some(on_text);
        theme.fields.menu.selected_shortcut_color = Some(on_text.with_alpha(0.70));
        theme.fields.menu.selected_chevron_color = Some(on_text);
        theme.fields.list.selected_text = Some(on_text);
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

impl Theme for EmberTheme {
    super::delegate_theme_fields!(self.fields);

    fn selection_handles(&self) -> super::HandleTheme {
        super::HandleTheme::teardrop()
    }

    fn selection_magnifier(&self) -> super::MagnifierTheme {
        super::MagnifierTheme::bar(10.0)
    }

    fn dialog(&self) -> DialogTheme {
        DialogTheme {
            corner_radius: 14.0,
            background: Some(palette::SURFACE_ELEVATED),
            border_color: Some(palette::BORDER),
            border_width: 1.0,
            shadow: 12.0,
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
            corner_radius: 8.0,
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
            item_radius: 8.0,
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

    /// Rounded badges and chips matching Ember's generous corner language.
    fn badge(&self) -> BadgeTheme {
        BadgeTheme {
            corner_radius: Some(8.0),
            chip_corner_radius: Some(10.0),
            ..BadgeTheme::default()
        }
    }

    // =========================================================================
    // Platform Abstractions — Ember's design personality
    // =========================================================================

    /// Scale on press — subtle tactile compression (0.97×).
    fn interaction_feedback(&self) -> InteractionFeedback {
        InteractionFeedback::Scale { factor: 0.97 }
    }

    /// Standard desktop density.
    fn density(&self) -> Density {
        Density::build(|d| {
            d.scale = 1.0;
            d.min_target_size = 24.0;
            d.text = TextDensity::Standard;
        })
    }

    /// Rounded controls — generous 10px radius, not pills.
    fn control_shape(&self) -> ControlShape {
        ControlShape::Rounded { radius: 10.0 }
    }

    /// Tonal elevation with warm shadows — surface warmth plus depth cues.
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

    /// Inset separators — subtle, sophisticated.
    fn separator_style(&self) -> SeparatorStyle {
        SeparatorStyle::Inset { leading: 16.0 }
    }

    /// Filled text fields — tonal background, no visible border at rest.
    fn text_field_variant(&self) -> TextFieldVariant {
        TextFieldVariant::Filled
    }

    /// Medium body weight, bold headings, and a little more air in reading
    /// text — warm rather than tight.
    fn type_scale(&self) -> TypeScale {
        let neutral = TypeRamp::neutral();
        TypeScale::build(|t| {
            t.body_weight = 500;
            t.heading_weight = 700;
            t.label_weight = 500;
            t.ramp = neutral
                .with(
                    TextTier::Display,
                    neutral[TextTier::Display].letter_spacing(-0.75),
                )
                .with(
                    TextTier::Subheading,
                    neutral[TextTier::Subheading].line_height(1.45),
                )
                .with(TextTier::Body, neutral[TextTier::Body].line_height(1.45));
        })
    }

    /// Underdamped springs — gentle bounce.
    fn motion_profile(&self) -> MotionProfile {
        MotionProfile::build(|m| {
            m.spring_duration = Duration::from_millis(350);
            m.spring_bounce = 0.15; // A subtle bounce
        })
    }

    /// Warm-tinted shadows — soft, brown-shifted, like firelight.
    fn shadow_preset(&self, level: ShadowLevel) -> ShadowPreset {
        // Brown-tinted shadow color at varying alpha
        match level {
            ShadowLevel::None => ShadowPreset::NONE,
            ShadowLevel::Xs => ShadowPreset {
                softness: 2.0,
                color: Color::srgba(0.05, 0.02, 0.0, 0.15),
                offset: [0.0, 1.0],
            },
            ShadowLevel::Sm => ShadowPreset {
                softness: 4.0,
                color: Color::srgba(0.05, 0.02, 0.0, 0.25),
                offset: [0.0, 1.5],
            },
            ShadowLevel::Md => ShadowPreset {
                softness: 8.0,
                color: Color::srgba(0.05, 0.02, 0.0, 0.30),
                offset: [0.0, 2.0],
            },
            ShadowLevel::Lg => ShadowPreset {
                softness: 12.0,
                color: Color::srgba(0.05, 0.02, 0.0, 0.35),
                offset: [0.0, 3.0],
            },
            ShadowLevel::Xl => ShadowPreset {
                softness: 16.0,
                color: Color::srgba(0.05, 0.02, 0.0, 0.40),
                offset: [0.0, 4.0],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ShadowLevel;

    #[test]
    fn ember_theme_creates() {
        let theme = EmberTheme::new();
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
    fn ember_theme_with_accent() {
        let teal = Color::srgb(0.2, 0.7, 0.6);
        let theme = EmberTheme::with_accent(teal);
        assert_eq!(theme.colors().primary.linear_r(), teal.linear_r());
        assert_eq!(
            theme.button().primary_background.unwrap().linear_r(),
            teal.linear_r()
        );
        assert_eq!(
            theme.tabs().indicator_color.unwrap().linear_r(),
            teal.linear_r()
        );
    }

    #[test]
    fn with_accent_propagates_to_all_fields() {
        let coral = Color::srgb(0.9, 0.4, 0.3);
        let theme = EmberTheme::with_accent(coral);

        // Core
        assert_eq!(theme.colors().primary.linear_r(), coral.linear_r());
        assert_eq!(theme.colors().focus_ring.linear_r(), coral.linear_r());
        assert_eq!(theme.colors().selection.linear_r(), coral.linear_r());

        // Widgets
        assert_eq!(
            theme.checkbox().checked_background.unwrap().linear_r(),
            coral.linear_r()
        );
        assert_eq!(
            theme.slider().track_fill.unwrap().linear_r(),
            coral.linear_r()
        );
        assert_eq!(
            theme.toggle().on_color.unwrap().linear_r(),
            coral.linear_r()
        );
        assert_eq!(
            theme.radio().checked_border.unwrap().linear_r(),
            coral.linear_r()
        );
        assert_eq!(
            theme.progress().fill_color.unwrap().linear_r(),
            coral.linear_r()
        );
        assert_eq!(
            theme.menu().hover_background.unwrap().linear_r(),
            coral.linear_r()
        );
        assert_eq!(
            theme.list().selected_background.unwrap().linear_r(),
            coral.linear_r()
        );

        // Hover/pressed are derived, not identical
        let hover = theme.button().primary_hover.unwrap();
        let pressed = theme.button().primary_pressed.unwrap();
        assert!(
            hover.linear_r() > coral.linear_r(),
            "Hover should be lightened for dark theme"
        );
        assert!(
            pressed.linear_r() < coral.linear_r(),
            "Pressed should be darker than base"
        );
    }

    #[test]
    fn ember_design_language_coherent() {
        let theme = EmberTheme::new();

        // Warm shadows — increase with level
        assert_eq!(theme.shadow_preset(ShadowLevel::None).softness, 0.0);
        assert!(theme.shadow_preset(ShadowLevel::Sm).softness > 0.0);
        assert!(
            theme.shadow_preset(ShadowLevel::Xl).softness
                > theme.shadow_preset(ShadowLevel::Sm).softness
        );

        // Shadow elevation style
        assert_eq!(theme.elevation_style(), ElevationStyle::Shadow);

        // Panel has shadow but no glass
        assert!(theme.panel().shadow > 0.0);
        assert_eq!(theme.panel().glass_blur, 0.0);

        // Filled text fields
        assert_eq!(theme.text_field_variant(), TextFieldVariant::Filled);

        // Scale interaction feedback
        assert!(matches!(
            theme.interaction_feedback(),
            InteractionFeedback::Scale { .. }
        ));

        // Clamp overscroll
        assert_eq!(theme.scroll_overscroll(), ScrollOverscroll::Clamp);

        // Inset separators
        assert!(matches!(
            theme.separator_style(),
            SeparatorStyle::Inset { .. }
        ));

        // Rounded overlays, bars, and badges match Ember's generous corner language
        assert_eq!(theme.dialog().corner_radius, 14.0);
        assert_eq!(theme.popover_theme().corner_radius, 10.0);
        assert_eq!(theme.tooltip_theme().corner_radius, 8.0);
        assert_eq!(theme.tooltip_theme().border_width, 1.0);
        assert_eq!(theme.toolbar().item_radius, 8.0);
        assert_eq!(theme.badge().corner_radius, Some(8.0));
        assert_eq!(theme.badge().chip_corner_radius, Some(10.0));

        // Custom dark accent picks light foreground ink instead of hardcoded dark
        let deep_navy = Color::hex(0x1E3A8A);
        let dark_accented = EmberTheme::with_accent(deep_navy);
        assert_eq!(dark_accented.button().primary_text, Some(Color::WHITE));
        assert_eq!(dark_accented.list().selected_text, Some(Color::WHITE));
    }

    #[test]
    fn ember_warm_palette_coherent() {
        // Background should be warmest (red channel higher relative to blue)
        let bg = palette::BACKGROUND;
        let surf = palette::SURFACE;
        let elev = palette::SURFACE_ELEVATED;

        // Surfaces get progressively lighter
        assert!(surf.linear_r() > bg.linear_r());
        assert!(elev.linear_r() > surf.linear_r());

        // Text has cream warmth — red channel higher than blue
        let text = palette::TEXT_PRIMARY;
        assert!(text.linear_r() > text.linear_b());
    }

    #[test]
    fn ember_implements_theme_trait() {
        let theme = EmberTheme::new();
        let _: &dyn Theme = &theme;
    }
}
