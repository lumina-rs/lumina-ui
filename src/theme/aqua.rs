//! Aqua Theme — glossy gel controls over pinstriped light gray.
//!
//! A light theme built around translucent "gel" push buttons: a three-stop
//! gradient body, a four-shadow stack (drop shadow, tight rim, inset crease,
//! inset bloom), a blurred top shine that washes the label's glyph tops, and a
//! blurred bottom glow — all clipped by the capsule. Keyboard focus is a soft
//! halo pushed onto the same shadow stack rather than a ring.
//!
//! The gel recipe is carried by [`ButtonSurface`](super::ButtonSurface); the
//! reference values live in `docs/completed/AQUA_THEME_PLAN.md` and are proven
//! pixel-for-pixel by lumina's `gel` visual fixtures.
//!
//! Two appearances are provided:
//!
//! - [`AquaTheme::new`] — **Blue** (the default appearance).
//! - [`AquaTheme::graphite`] — **Graphite**, the desaturated-gray variant.
//!   Aqua predates dark modes, so Graphite — not a dark theme — fills the
//!   alternate slot in a [`ThemeContext`](super::ThemeContext) pair.
//!
//! # Color Palette (Blue)
//!
//! | Token | Hex | Purpose |
//! |-------|-----|---------|
//! | Accent | #3A78D4 | Selection, focus, checkboxes |
//! | Background | #ECECEC | Window body (pinstriped by the demo) |
//! | Surface | #FFFFFF | Fields, cards |
//! | Text Primary | #1A1A1A | Near-black body text |
//! | Error | #E5503D | Destructive actions |

use lumina::{Color, Shadow};

use super::{
    ButtonSurface, ButtonTheme, CheckboxTheme, ControlShape, FocusRingTheme, HighlightAnchor,
    IconButtonMetrics, InteractionStates, LabelTheme, ListTheme, MenuBarTheme, MenuTheme,
    PanelTheme, ProgressTheme, RadioTheme, ScrollViewTheme, SelectTheme, SliderTheme,
    SplitViewTheme, SurfaceHighlight, SurfaceLabel, TableTheme, TabsTheme, TextInputTheme,
    TextTier, Theme, ThemeAnimation, ThemeColors, ThemeRadii, ThemeSpacing, ThumbMaterial,
    ThumbVisuals, ToastTheme, ToggleTheme, TypeRamp, TypeScale,
};

/// Aqua theme color palette.
///
/// Two accent families — Blue and Graphite — over a shared light, near-neutral
/// set of surfaces, text, and borders.
#[allow(missing_docs)] // Palette constants are self-documenting via names
pub mod palette {
    use lumina::Color;

    // Aqua selection / accent blue — used for highlights, focus, checkboxes.
    pub const AQUA: Color = Color::hex(0x3A78D4);

    /// Blue drop shadow under the gel button's label (`rgba(30,77,161,.5)`).
    pub const GEL_TEXT_SHADOW: Color = Color::hex(0x1E4DA1);

    /// Silver body base for regular (non-default) gel push buttons.
    pub const SILVER: Color = Color::hex(0xD8D8DC);

    // Graphite — the desaturated alternate appearance.
    pub const GRAPHITE: Color = Color::hex(0x8A8A8F);

    // Semantic (error warmed slightly to read against the light chrome).
    pub const SUCCESS: Color = Color::hex(0x34C759);
    pub const WARNING: Color = Color::hex(0xFF9500);
    pub const ERROR: Color = Color::hex(0xE5503D);

    // Text — Aqua leaned near-black.
    pub const TEXT_PRIMARY: Color = Color::hex(0x1A1A1A);
    pub const TEXT_SECONDARY: Color = Color::hex(0x5A5A5E);
    pub const TEXT_TERTIARY: Color = Color::hex(0x909096);

    // Backgrounds — light window gray; white surfaces sit on top.
    pub const BACKGROUND: Color = Color::hex(0xECECEC);
    pub const SURFACE: Color = Color::hex(0xF6F6F6);
    pub const SURFACE_ELEVATED: Color = Color::WHITE;

    // Borders — Aqua had defined gray edges, stronger than a frosted hairline.
    pub const BORDER: Color = Color::BLACK.with_alpha(0.28);
    pub const DIVIDER: Color = Color::BLACK.with_alpha(0.12);

    // Overlays
    pub const HOVER_OVERLAY: Color = Color::BLACK.with_alpha(0.05);
    pub const PRESS_OVERLAY: Color = Color::BLACK.with_alpha(0.10);

    // Disabled
    pub const DISABLED_BG: Color = Color::hex(0xE2E2E4);
    pub const DISABLED_TEXT: Color = Color::hex(0x9A9A9E);
}

// =============================================================================
// Gel Surfaces
// =============================================================================
//
// Geometry is the CSS reference (1em = 48px, button 84px tall) scaled to
// Aqua's 32px control height: every length × 32/84 ≈ 0.381. The derivation
// table lives in docs/completed/AQUA_THEME_PLAN.md Part B. (At the theme's 13px font
// the reference proportion 1.75em would be 23px; 32px matches the toolkit's
// control scale instead, with the gel scaled to fit.)

/// Colors that vary between the blue, graphite, and silver gels; the geometry
/// is shared.
struct GelColors {
    /// Body gradient: top, middle (at 50%), bottom.
    fill: [Color; 3],
    /// Outer drop shadow.
    drop: Color,
    /// Tight outer rim shadow hugging the bottom edge.
    rim: Color,
    /// Dark inset crease along the top.
    crease: Color,
    /// Wide inset bloom (rendered with spread).
    bloom: Color,
    /// Focus halo.
    focus: Color,
    /// Blurred label shadow (`None` = plain label).
    label_shadow: Option<Color>,
}

/// Assembles a gel [`ButtonSurface`] from a color family.
fn gel_surface(colors: GelColors) -> ButtonSurface {
    ButtonSurface {
        fill: vec![
            (colors.fill[0], 0.0),
            (colors.fill[1], 0.5),
            (colors.fill[2], 1.0),
        ],
        shadows: vec![
            // 0 .375em .5em — the drop shadow.
            Shadow {
                offset: [0.0, 6.9],
                blur: 9.1,
                spread: 0.0,
                color: colors.drop,
                inset: false,
            },
            // 0 .125em .125em — the tight rim.
            Shadow {
                offset: [0.0, 2.3],
                blur: 2.3,
                spread: 0.0,
                color: colors.rim,
                inset: false,
            },
            // inset 0 .25em .5em — the dark crease under the top edge.
            Shadow {
                offset: [0.0, 4.6],
                blur: 9.1,
                spread: 0.0,
                color: colors.crease,
                inset: true,
            },
            // inset 0 .375em .5em .25em — the wide bloom.
            Shadow {
                offset: [0.0, 6.9],
                blur: 9.1,
                spread: 4.6,
                color: colors.bloom,
                inset: true,
            },
        ],
        highlights: vec![
            // :before — the top shine. Radii 2em 2em .5em .5em; the overlap
            // rule turns the oversized top arcs into tangent side-arcs.
            SurfaceHighlight {
                inset_x: 8.0,
                height: 10.6,
                anchor: HighlightAnchor::Top(1.6),
                corner_radii: [36.6, 36.6, 9.1, 9.1],
                fill: vec![
                    (Color::rgba(255, 255, 255, 230), 0.0),
                    (Color::rgba(255, 255, 255, 77), 1.0),
                ],
                blur: 0.4,
                above_label: true,
            },
            // :after — the bottom glow, a soft capsule of bounced light.
            SurfaceHighlight {
                inset_x: 11.4,
                height: 10.6,
                anchor: HighlightAnchor::Bottom(3.2),
                corner_radii: [13.7; 4],
                fill: vec![
                    (Color::rgba(255, 255, 255, 51), 0.0),
                    (Color::rgba(255, 255, 255, 128), 1.0),
                ],
                blur: 1.1,
                above_label: false,
            },
        ],
        // :focus — one more glow on the stack.
        focus_shadow: Some(Shadow {
            offset: [0.0, 0.0],
            blur: 9.1,
            spread: 0.0,
            color: colors.focus,
            inset: false,
        }),
        hover_brightness: 0.05,
        pressed_brightness: -0.10,
        hover_fill: None,
        pressed_fill: None,
        hover_shadows: None,
        pressed_shadows: None,
        label: Some(SurfaceLabel {
            outline: None,
            // 0 .25em .2em at the 13px label font.
            shadow: colors.label_shadow.map(|c| (c, [0.0, 3.25], 2.6)),
            // .0375em tracking.
            letter_spacing: 0.5,
        }),
    }
}

/// The blue gel — the CSS reference's colors, verbatim.
fn blue_gel() -> ButtonSurface {
    gel_surface(GelColors {
        fill: [
            Color::rgba(0, 65, 184, 159),
            Color::rgba(45, 115, 199, 159),
            Color::rgba(33, 160, 196, 159),
        ],
        drop: Color::rgba(0, 0, 0, 77),
        rim: Color::rgba(0, 78, 187, 128),
        crease: Color::rgba(0, 17, 49, 204),
        bloom: Color::rgba(0, 78, 187, 191),
        focus: Color::rgba(52, 106, 227, 128),
        label_shadow: Some(palette::GEL_TEXT_SHADOW.with_alpha(0.5)),
    })
}

/// The danger gel — the blue family's relationships transposed to the
/// `ERROR` red: deep saturated top, the base red at the waist, an
/// orange-shifted bottom (red's analog of blue's cyan drift), with rim and
/// bloom sharing one darker red the way the blue gel's do.
fn danger_gel() -> ButtonSurface {
    gel_surface(GelColors {
        fill: [
            Color::rgba(166, 24, 12, 159),
            Color::rgba(210, 72, 50, 159),
            Color::rgba(226, 128, 74, 159),
        ],
        drop: Color::rgba(0, 0, 0, 77),
        rim: Color::rgba(178, 44, 28, 128),
        crease: Color::rgba(56, 9, 4, 204),
        bloom: Color::rgba(178, 44, 28, 191),
        focus: palette::ERROR.with_alpha(0.5),
        label_shadow: Some(Color::hex(0x7A1B10).with_alpha(0.5)),
    })
}

/// The graphite gel — the blue family desaturated to warm grays.
fn graphite_gel() -> ButtonSurface {
    gel_surface(GelColors {
        fill: [
            Color::rgba(75, 75, 85, 159),
            Color::rgba(110, 110, 120, 159),
            Color::rgba(135, 140, 148, 159),
        ],
        drop: Color::rgba(0, 0, 0, 77),
        rim: Color::rgba(90, 90, 100, 128),
        crease: Color::rgba(15, 15, 25, 204),
        bloom: Color::rgba(90, 90, 100, 191),
        focus: palette::GRAPHITE.with_alpha(0.55),
        label_shadow: Some(Color::BLACK.with_alpha(0.3)),
    })
}

/// The silver gel for regular (non-default) push buttons: a bright white
/// gloss over light gray, with much subtler shadows than the accent gel.
fn silver_gel(focus: Color) -> ButtonSurface {
    gel_surface(GelColors {
        fill: [
            Color::rgba(255, 255, 255, 242),
            Color::rgba(238, 238, 242, 217),
            Color::rgba(216, 216, 222, 204),
        ],
        drop: Color::rgba(0, 0, 0, 51),
        rim: Color::rgba(0, 0, 0, 38),
        crease: Color::rgba(40, 40, 50, 89),
        bloom: Color::rgba(130, 130, 140, 102),
        focus,
        label_shadow: None,
    })
}

/// The menu surface's pinstripes: the wallpaper's 4px rhythm at a whisper of
/// the wallpaper's contrast (white over `SURFACE` rather than `BACKGROUND`),
/// so item text stays effortlessly readable. The px period keeps the bands
/// exactly 4px whatever height the menu's items dictate — the constraint that
/// made striped menus impossible with box-normalized stops.
fn menu_pinstripe() -> lumina::GradientDefinition {
    lumina::Gradient::linear(90.0)
        .stop(palette::SURFACE, 0.0)
        .stop(palette::SURFACE, 0.5)
        .stop(Color::WHITE, 0.5)
        .stop(Color::WHITE, 1.0)
        .repeating()
        .period_px(8.0)
        .build()
}

/// Aqua theme — glossy gel light mode.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::{AquaTheme, ThemeContext};
///
/// // Blue with Graphite as the alternate appearance.
/// let ctx = ThemeContext::new(AquaTheme::new(), AquaTheme::graphite());
/// ThemeContext::set_current(ctx);
/// ```
#[derive(Debug, Clone)]
pub struct AquaTheme {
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

impl Default for AquaTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl AquaTheme {
    /// Creates the **Blue** Aqua appearance (the default).
    pub fn new() -> Self {
        Self::with_accent(palette::AQUA, blue_gel())
    }

    /// Creates the **Graphite** appearance — Aqua with the blue desaturated
    /// to gray. Use as the alternate slot in a
    /// [`ThemeContext`](super::ThemeContext) pair.
    pub fn graphite() -> Self {
        Self::with_accent(palette::GRAPHITE, graphite_gel())
    }

    /// Builds an Aqua theme around one accent family and primary gel. The
    /// neutral surfaces, text, borders, and the silver secondary gel are
    /// shared; only accent-derived tokens and the default button's gel body
    /// differ between the Blue and Graphite appearances.
    fn with_accent(accent: Color, primary_gel: ButtonSurface) -> Self {
        Self {
            colors: ThemeColors {
                primary: accent,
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
                focus_ring: accent.with_alpha(0.5),
                selection: accent.with_alpha(0.30),
                hover_overlay: palette::HOVER_OVERLAY,
                press_overlay: palette::PRESS_OVERLAY,
            },
            // The Aqua HIG's layout chapter, regular control size. Each step
            // is a relationship that chapter names.
            spacing: ThemeSpacing {
                xs: 4.0,   // inside a control
                sm: 8.0,   // a section label and its first control
                md: 12.0,  // between buttons, between groups, around a separator
                lg: 16.0,  // a group box inset within a tab pane
                xl: 20.0,  // window side and bottom margin
                xxl: 24.0, // an alert's side margin
            },
            radii: ThemeRadii::default(),
            animation: ThemeAnimation::default(),
            // The wide translucent ring approximates the gel halo for widgets
            // without a surface (fields, checkboxes); gel buttons carry their
            // halo in the shadow stack instead.
            focus_ring: FocusRingTheme {
                color: accent.with_alpha(0.5),
                danger_color: palette::ERROR.with_alpha(0.4),
                width: 3.0,
                offset: 0.0,
                ..Default::default()
            },
            button: ButtonTheme {
                // Capsule push buttons; the gel geometry above is scaled to
                // this height.
                height: 32.0,
                padding_horizontal: 26.0, // the reference's generous 2em
                padding_vertical: 4.0,
                border_width: 0.0, // the gel's rim shadow draws the edge
                primary_text: Some(palette::TEXT_PRIMARY),
                secondary_background: Some(palette::SILVER),
                secondary_text: Some(palette::TEXT_PRIMARY),
                ghost_hover_background: Some(palette::HOVER_OVERLAY),
                disabled_background: Some(palette::DISABLED_BG),
                disabled_text: Some(palette::DISABLED_TEXT),
                primary_surface: Some(primary_gel),
                secondary_surface: Some(silver_gel(accent.with_alpha(0.5))),
                // Danger stays red in both appearances — it's semantic,
                // not part of the blue/graphite accent family.
                danger_surface: Some(danger_gel()),
                ..Default::default()
            },
            text_input: TextInputTheme {
                background: Some(Color::WHITE),
                border_color: Some(palette::BORDER),
                focus_border_color: Some(accent),
                text_color: Some(palette::TEXT_PRIMARY),
                placeholder_color: Some(palette::TEXT_TERTIARY),
                selection_color: Some(accent.with_alpha(0.30)),
                cursor_color: Some(accent),
                corner_radius: 5.0,
                ..Default::default()
            },
            checkbox: CheckboxTheme {
                unchecked_background: Some(Color::WHITE),
                unchecked_border: Some(palette::TEXT_SECONDARY),
                checked_background: Some(accent),
                check_color: Some(Color::WHITE),
                hover_background: Some(palette::HOVER_OVERLAY),
                ..Default::default()
            },
            slider: SliderTheme {
                track_height: 4.0,
                track_radius: 2.0,
                track_background: Some(Color::srgba(0.0, 0.0, 0.0, 0.12)),
                track_fill: Some(accent),
                thumb: InteractionStates {
                    idle: ThumbVisuals {
                        size: 18.0,
                        color: Color::WHITE,
                        border_width: 0.5,
                        border_color: Color::srgba(0.0, 0.0, 0.0, 0.18),
                        shadow_softness: 4.0,
                        shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.18),
                        shadow_offset: [0.0, 1.0],
                        material: ThumbMaterial::Solid,
                    },
                    hover: None,
                    pressed: Some(ThumbVisuals {
                        size: 22.0,
                        color: Color::TRANSPARENT,
                        border_width: 0.5,
                        border_color: Color::srgba(0.0, 0.0, 0.0, 0.12),
                        shadow_softness: 6.0,
                        shadow_color: Color::srgba(0.0, 0.0, 0.0, 0.22),
                        shadow_offset: [0.0, 2.0],
                        material: ThumbMaterial::Glass {
                            blur_radius: 10.0,
                            tint: Color::srgba(1.0, 1.0, 1.0, 0.35),
                        },
                    }),
                    disabled: None,
                    focused: None,
                },
                show_tooltip: true,
            },
            label: LabelTheme {
                color: Some(palette::TEXT_PRIMARY),
                secondary_color: Some(palette::TEXT_SECONDARY),
            },
            panel: PanelTheme {
                background: Some(Color::WHITE),
                border_color: Some(palette::BORDER),
                glass_blur: 0.0,
                ..Default::default()
            },
            list: ListTheme {
                hover_background: Some(palette::HOVER_OVERLAY),
                selected_background: Some(accent),
                selected_text: Some(Color::WHITE),
                ..Default::default()
            },
            menu: MenuTheme {
                background: Some(palette::SURFACE_ELEVATED),
                background_gradient: Some(menu_pinstripe()),
                border_color: Some(palette::BORDER),
                hover_background: Some(accent),
                selected_background: Some(accent),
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
                background: Some(Color::srgba(0.93, 0.93, 0.95, 0.95)),
                border_color: Some(palette::BORDER),
                title_color: Some(palette::TEXT_PRIMARY),
                active_background: Some(accent),
                active_text: Some(Color::WHITE),
                hover_background: Some(palette::HOVER_OVERLAY),
                ..Default::default()
            },
            select: SelectTheme {
                menu_background: Some(palette::SURFACE_ELEVATED),
                menu_border_color: Some(palette::BORDER),
                ..Default::default()
            },
            scroll_view: ScrollViewTheme {
                track_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.04)),
                thumb_color: Some(accent.with_alpha(0.5)),
                thumb_hover_color: Some(accent.with_alpha(0.7)),
                ..Default::default()
            },
            tabs: TabsTheme {
                indicator_color: Some(accent),
                active_text: Some(accent),
                inactive_text: Some(palette::TEXT_SECONDARY),
                hover_background: Some(palette::HOVER_OVERLAY),
                border_bottom: Some((1.0, palette::BORDER)),
                ..Default::default()
            },
            toast: ToastTheme {
                background: Some(palette::SURFACE_ELEVATED),
                text_color: Some(palette::TEXT_PRIMARY),
                shadow_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.18)),
                ..Default::default()
            },
            toggle: ToggleTheme {
                on_color: Some(accent),
                off_color: Some(Color::BLACK.with_alpha(0.08)),
                knob_color: Some(Color::WHITE),
                track_border_width: 1.0,
                off_border_color: Some(Color::BLACK.with_alpha(0.22)),
                ..Default::default()
            },
            radio: RadioTheme {
                unchecked_border: Some(palette::BORDER),
                checked_border: Some(accent),
                dot_color: Some(accent),
                ..Default::default()
            },
            progress: ProgressTheme {
                track_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.10)),
                fill_color: Some(accent),
                spinner_color: Some(accent),
                ..Default::default()
            },
            split_view: SplitViewTheme {
                divider_color: Some(palette::DIVIDER),
                divider_hover_color: Some(accent.with_alpha(0.25)),
                divider_drag_color: Some(accent),
                handle_color: Some(palette::TEXT_TERTIARY),
                ..Default::default()
            },
            table: TableTheme {
                header_background: Some(palette::SURFACE),
                header_text_color: Some(palette::TEXT_SECONDARY),
                border_color: Some(palette::DIVIDER),
                stripe_color: Some(Color::srgba(0.0, 0.0, 0.0, 0.03)),
                resize_handle_color: Some(accent.with_alpha(0.4)),
                sort_indicator_color: Some(palette::TEXT_SECONDARY),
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

impl Theme for AquaTheme {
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

    /// Aqua push buttons are capsules — half-height corner radius.
    fn control_shape(&self) -> ControlShape {
        ControlShape::Pill
    }

    /// Lucida Grande at 13pt: the macOS ramp of the era, one step under
    /// neutral from body down and a shorter run at the top.
    fn type_scale(&self) -> TypeScale {
        TypeScale {
            ramp: TypeRamp::neutral()
                .with_size(TextTier::Display, 26.0)
                .with_size(TextTier::Subtitle, 17.0)
                .with_size(TextTier::Heading, 15.0)
                .with_size(TextTier::Subheading, 13.0)
                .with_size(TextTier::Body, 13.0)
                .with_size(TextTier::Control, 13.0)
                .with_size(TextTier::Callout, 12.0)
                .with_size(TextTier::Caption, 11.0)
                .with_size(TextTier::Footnote, 10.0),
            ..TypeScale::default()
        }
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

    #[test]
    fn aqua_theme_creates() {
        let theme = AquaTheme::new();
        assert_eq!(theme.colors().primary.r, palette::AQUA.r);
    }

    #[test]
    fn graphite_desaturates_accent() {
        let blue = AquaTheme::new();
        let graphite = AquaTheme::graphite();
        // Graphite's accent is gray: its channels are near-equal, unlike blue.
        let g = graphite.colors().primary;
        assert!(
            (g.r - g.b).abs() < 0.05,
            "graphite accent should be near-neutral"
        );
        assert!(
            blue.colors().primary.b > blue.colors().primary.r,
            "blue accent is blue"
        );
    }

    #[test]
    fn both_button_variants_are_gel() {
        let theme = AquaTheme::new();
        let button = theme.button();
        let primary = button.primary_surface.as_ref().expect("blue gel");
        let secondary = button.secondary_surface.as_ref().expect("silver gel");
        // The gel anatomy: 3-stop body, 4-shadow stack, shine + glow, halo.
        for gel in [primary, secondary] {
            assert_eq!(gel.fill.len(), 3);
            assert_eq!(gel.shadows.len(), 4);
            assert_eq!(gel.highlights.len(), 2);
            assert!(gel.focus_shadow.is_some());
        }
        // The shine washes the label; the glow stays beneath it.
        assert!(primary.highlights[0].above_label);
        assert!(!primary.highlights[1].above_label);
    }

    #[test]
    fn graphite_gel_is_desaturated() {
        let gel = super::graphite_gel();
        let (top, _) = gel.fill[0];
        assert!(
            (top.r - top.b).abs() < 0.1,
            "graphite gel body should be near-neutral"
        );
    }

    #[test]
    fn push_buttons_are_capsules() {
        let theme = AquaTheme::new();
        assert!(matches!(theme.control_shape(), ControlShape::Pill));
    }

    #[test]
    fn aqua_theme_implements_trait() {
        let theme = AquaTheme::new();
        let _: &dyn Theme = &theme;
    }

    #[test]
    fn theme_validates_in_debug() {
        AquaTheme::new().button().debug_validate();
        AquaTheme::graphite().button().debug_validate();
    }
}
