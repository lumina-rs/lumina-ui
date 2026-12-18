//! Badge and Chip widgets for inline labels and interactive tags.
//!
//! - `badge(text)` — small inline label for counts, status tags, categories
//! - `chip(label)` — interactive tag for filters and selections
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{badge, chip, BadgeVariant};
//!
//! // Notification count
//! let count = badge("3").variant(BadgeVariant::Error).build();
//!
//! // Filter chip
//! let filter = chip("Rust").selected(true).on_click(|| {}).build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, FontWeight, Radius, Space, Style, View};

use lumina::Role;

use crate::theme::{
    ControlSize, ControlSizeSet, FocusIndicatorStyle, StyledText, TextMetrics, Theme, ThemeContext,
    accessible_ink, best_ink, composite_over_srgb, current_control_size, tinted_surface,
};

// =============================================================================
// Badge Variant
// =============================================================================

/// Visual variant for badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BadgeVariant {
    /// Neutral/default appearance.
    #[default]
    Default,
    /// Informational (blue).
    Info,
    /// Success (green).
    Success,
    /// Warning (amber).
    Warning,
    /// Error/alert (red).
    Error,
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct BadgeThemeData {
    height: f32,
    padding_h: f32,
    corner_radius: f32,
    font: TextMetrics,

    default_bg: Color,
    default_text: Color,
    info_bg: Color,
    info_text: Color,
    success_bg: Color,
    success_text: Color,
    warning_bg: Color,
    warning_text: Color,
    error_bg: Color,
    error_text: Color,

    chip_height: f32,
    chip_padding_h: f32,
    chip_corner_radius: f32,
    chip_sizes: ControlSizeSet,
    chip_border_width: f32,
    chip_bg: Color,
    chip_text: Color,
    chip_border: Color,
    chip_selected_bg: Color,
    chip_selected_text: Color,
    chip_hover_bg: Color,

    density_scale: f32,
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_color: Color,
    focus_offset: f32,
}

impl BadgeThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.badge().debug_validate();
        let colors = theme.colors();
        let bt = theme.badge();
        let density = theme.density();
        let focus = theme.focus_ring();

        let is_dark = {
            let bg = colors.background;
            bg.luminance() < 0.5
        };

        let (default_bg, default_text) = if is_dark {
            (colors.surface_elevated, colors.text)
        } else {
            (Color::hex(0xE8E8EC), colors.text)
        };

        let badge_alpha = if is_dark { 0.25 } else { 0.15 };
        // Derive semantic badge fill and ink from the theme's own semantic accents
        // via `tinted_surface`, guaranteeing WCAG AA (>= 4.5:1) contrast on both
        // card (`surface`) and page (`background`) grounds.
        let badge_tint = |accent: Color| -> (Color, Color) {
            let tint = tinted_surface(accent, colors.surface, badge_alpha, 0.0);
            let on_page = composite_over_srgb(tint.background, colors.background);
            let ink = accessible_ink(tint.ink, on_page, 4.5);
            (tint.background, ink)
        };

        let (info_bg, info_text) = badge_tint(colors.primary);
        let (success_bg, success_text) = badge_tint(colors.success);
        let (warning_bg, warning_text) = badge_tint(colors.warning);
        let (error_bg, error_text) = badge_tint(colors.error);

        Self {
            height: bt.height,
            padding_h: bt.padding_horizontal,
            corner_radius: bt.corner_radius.unwrap_or(bt.height / 2.0),
            font: theme.text_style(bt.text),

            default_bg,
            default_text,
            info_bg,
            info_text,
            success_bg,
            success_text,
            warning_bg,
            warning_text,
            error_bg,
            error_text,

            chip_height: bt.chip_height,
            chip_padding_h: bt.chip_padding_horizontal,
            chip_corner_radius: bt.chip_corner_radius.unwrap_or(bt.chip_height / 2.0),
            chip_sizes: ControlSizeSet::from_theme(theme, bt.chip_text),
            chip_border_width: bt.chip_border_width,
            chip_bg: colors.surface,
            chip_text: colors.text,
            chip_border: colors.border,
            chip_selected_bg: colors.primary,
            chip_selected_text: best_ink(colors.primary),
            chip_hover_bg: colors.hover_on(colors.surface),

            density_scale: density.scale,
            focus_style: focus.style,
            focus_width: focus.width,
            focus_color: focus.color,
            focus_offset: focus.offset,
        }
    }
}

// =============================================================================
// Badge Builder
// =============================================================================

/// Builder for the badge widget.
pub struct Badge {
    text: String,
    variant: BadgeVariant,
    colors: Option<BadgeThemeData>,
    font_size_override: Option<f32>,
    font_weight_override: Option<FontWeight>,
}

impl Badge {
    fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            variant: BadgeVariant::Default,
            colors: None,
            font_size_override: None,
            font_weight_override: None,
        }
    }

    /// Sets the badge variant.
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Uses a specific theme instead of the ambient one.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(BadgeThemeData::from_theme(theme));
        self
    }

    /// Overrides the theme font size.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size_override = Some(size);
        self
    }

    /// Overrides the font weight.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight_override = Some(weight);
        self
    }

    /// Builds the badge view.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| BadgeThemeData::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;

        let (bg, text_color) = match self.variant {
            BadgeVariant::Default => (tc.default_bg, tc.default_text),
            BadgeVariant::Info => (tc.info_bg, tc.info_text),
            BadgeVariant::Success => (tc.success_bg, tc.success_text),
            BadgeVariant::Warning => (tc.warning_bg, tc.warning_text),
            BadgeVariant::Error => (tc.error_bg, tc.error_text),
        };

        let h = tc.height * tc.density_scale;

        let style = Style::new()
            .height(h)
            .padding_left(Space::Px(tc.padding_h * tc.density_scale))
            .padding_right(Space::Px(tc.padding_h * tc.density_scale))
            .background(bg)
            .corner_radius(Radius::Px(tc.corner_radius))
            .center();

        let font = self
            .font_size_override
            .map_or(tc.font, |size| tc.font.with_size(size));
        let mut view = View::new()
            .style(style)
            .text(&self.text)
            .truncate()
            .typography(font)
            .text_color(text_color);

        if let Some(weight) = self.font_weight_override {
            view = view.text_weight(weight);
        }

        // A badge is a state that changes under the reader — an unread count,
        // a build going red — so it is announced when it does, politely.
        view = view
            .role(Role::Status)
            .label(&self.text)
            .live(lumina::a11y::Live::Polite);

        view
    }
}

// =============================================================================
// Chip Builder
// =============================================================================

/// Builder for the chip widget.
pub struct Chip {
    label: String,
    selected: bool,
    size: Option<ControlSize>,
    on_click: Option<Box<dyn Fn() + 'static>>,
    on_remove: Option<Box<dyn Fn() + 'static>>,
    colors: Option<BadgeThemeData>,
    font_size_override: Option<f32>,
    font_weight_override: Option<FontWeight>,
}

impl Chip {
    fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            selected: false,
            size: None,
            on_click: None,
            on_remove: None,
            colors: None,
            font_size_override: None,
            font_weight_override: None,
        }
    }

    /// Overrides the ambient [`ControlSize`] for this chip.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets whether this chip is in the selected state.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the click handler.
    pub fn on_click(mut self, f: impl Fn() + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    /// Adds a remove button (×) to the chip.
    pub fn removable(mut self, on_remove: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Box::new(on_remove));
        self
    }

    /// Uses a specific theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(BadgeThemeData::from_theme(theme));
        self
    }

    /// Overrides the theme font size.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size_override = Some(size);
        self
    }

    /// Overrides the font weight.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight_override = Some(weight);
        self
    }

    /// Builds the chip view.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| BadgeThemeData::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let label = self.label.clone();

        let (bg, text_color, border_color) = if self.selected {
            (
                tc.chip_selected_bg,
                tc.chip_selected_text,
                tc.chip_selected_bg,
            )
        } else {
            (tc.chip_bg, tc.chip_text, tc.chip_border)
        };

        let control_size = self.size.unwrap_or_else(current_control_size);
        let resolved = tc.chip_sizes.get(control_size);
        let h =
            resolved
                .metrics
                .resolve_row_height(tc.chip_height, resolved.font, tc.density_scale);
        let pad_h = resolved
            .metrics
            .resolve_padding(tc.chip_padding_h, 6.0, tc.density_scale);
        let corner_radius = if control_size == ControlSize::Regular {
            tc.chip_corner_radius
        } else {
            tc.chip_corner_radius.min(h / 2.0)
        };

        let base_style = Style::new()
            .height(h)
            .row()
            .align(AlignItems::Center)
            .gap(Space::Px(4.0))
            .padding_left(Space::Px(pad_h))
            .padding_right(Space::Px(pad_h))
            .background(bg)
            .border(tc.chip_border_width, border_color)
            .corner_radius(Radius::Px(corner_radius))
            .cursor(CursorStyle::Pointer);

        let chip_key = super::generate_widget_key("chip");
        let font = self
            .font_size_override
            .map_or(resolved.font, |size| resolved.font.with_size(size));
        let mut label_view = View::new()
            .key(format!("{chip_key}-label"))
            .text(&self.label)
            .truncate()
            .typography(font)
            .text_color(text_color)
            .style(Style::new().pointer_events(false))
            .animate_style_changes();
        if let Some(weight) = self.font_weight_override {
            label_view = label_view.text_weight(weight);
        }
        let mut children = vec![label_view];

        if let Some(on_remove) = self.on_remove {
            let remove_btn = super::focus::focus_on_itself(
                View::new()
                    .text("\u{00D7}") // ×
                    .font_size(font.size + 2.0)
                    .text_color(text_color.with_alpha(0.6))
                    .style(Style::new().cursor(CursorStyle::Pointer))
                    .focusable(true)
                    .role(Role::Button)
                    .label(format!("Remove {label}"))
                    .on_click(move || {
                        on_remove();
                    }),
                tc.focus_style,
                tc.focus_width,
                tc.focus_color,
                tc.focus_offset,
            );
            children.push(remove_btn);
        }

        let mut view = View::new()
            .key(chip_key)
            .style(base_style)
            .animate_style_changes()
            .pressed_style(lumina::StyleOverride::new().scale(0.97).brightness(-0.08))
            .children(children);

        if self.selected {
            view = view.hover_style(lumina::StyleOverride::new().brightness(0.08));
        } else {
            view = view.hover_style(lumina::StyleOverride::new().background(tc.chip_hover_bg));
        }

        if let Some(on_click) = self.on_click {
            view = super::focus::focus_on_itself(
                view.focusable(true).on_click(move || {
                    on_click();
                }),
                tc.focus_style,
                tc.focus_width,
                tc.focus_color,
                tc.focus_offset,
            );
        }

        {
            view = view
                .role(Role::Button)
                .label(&label)
                .a11y_checked(self.selected);
        }

        view
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a badge (small inline label).
///
/// # Example
///
/// ```ignore
/// badge("NEW").variant(BadgeVariant::Success).build()
/// ```
pub fn badge(text: impl Into<String>) -> Badge {
    Badge::new(text)
}

/// Creates a chip (interactive tag for filters/selections).
///
/// # Example
///
/// ```ignore
/// chip("Rust").selected(true).on_click(|| toggle_filter()).build()
/// ```
pub fn chip(label: impl Into<String>) -> Chip {
    Chip::new(label)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast_ratio;

    #[test]
    fn badge_creates() {
        let view = badge("3").build();
        assert!(view.text_content().is_some());
    }

    #[test]
    fn badge_with_variant() {
        let _view = badge("Error").variant(BadgeVariant::Error).build();
    }

    #[test]
    fn chip_creates() {
        let _view = chip("Rust").build();
    }

    #[test]
    fn chip_selected() {
        let _view = chip("Filter").selected(true).build();
    }

    #[test]
    fn chip_removable() {
        let removed = std::cell::Cell::new(false);
        let _view = chip("Tag").removable(move || removed.set(true)).build();
    }

    #[test]
    fn badge_variant_default() {
        assert_eq!(BadgeVariant::default(), BadgeVariant::Default);
    }

    #[test]
    fn badge_semantic_text_derives_from_theme_and_meets_wcag_aa() {
        use crate::theme::{FrostedTheme, HighContrastTheme, ObsidianTheme};

        let themes: [&dyn Theme; 3] = [
            &FrostedTheme::new(),
            &ObsidianTheme::new(),
            &HighContrastTheme::new(),
        ];
        for theme in themes {
            let data = BadgeThemeData::from_theme(theme);
            let grounds = [theme.colors().surface, theme.colors().background];
            for (name, bg, fg) in [
                ("info", data.info_bg, data.info_text),
                ("success", data.success_bg, data.success_text),
                ("warning", data.warning_bg, data.warning_text),
                ("error", data.error_bg, data.error_text),
            ] {
                for ground in grounds {
                    let eff_bg = composite_over_srgb(bg, ground);
                    let ratio = contrast_ratio(fg, eff_bg);
                    assert!(
                        ratio + 0.05 >= 4.5,
                        "{name} badge text contrast {ratio:.2}:1 below WCAG AA 4.5:1"
                    );
                }
            }
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn light_mode_badge_text_tracks_custom_theme_colors_instead_of_hardcoded_hex() {
        use crate::theme::{FrostedTheme, ThemeConfig};

        let base = FrostedTheme::new();
        let mut cfg_a = ThemeConfig::from_theme(&base);
        cfg_a.colors.success = Color::hex(0x2E8B57);
        cfg_a.colors.error = Color::hex(0xD63031);
        let theme_a = cfg_a.into_theme();

        let mut cfg_b = ThemeConfig::from_theme(&base);
        cfg_b.colors.success = Color::hex(0x9A8B3C);
        cfg_b.colors.error = Color::hex(0x8C7B28);
        cfg_b.colors.primary = Color::hex(0xF1CF88);
        let theme_b = cfg_b.into_theme();

        let data_a = BadgeThemeData::from_theme(&theme_a);
        let data_b = BadgeThemeData::from_theme(&theme_b);

        assert_ne!(
            data_a.success_text, data_b.success_text,
            "light-mode success badge text must follow theme.colors().success"
        );
        assert_ne!(
            data_a.error_text, data_b.error_text,
            "light-mode error badge text must follow theme.colors().error"
        );
        assert!(
            data_b.chip_selected_text.luminance() < 0.2,
            "selected chip on light amber primary should use dark ink, got {:?}",
            data_b.chip_selected_text
        );
    }

    #[test]
    fn chip_selection_animates_base_style_and_text_color() {
        use lumina::{InteractionContext, ViewTree};

        struct NoText;
        impl lumina::TextMeasurer for NoText {
            fn measure_text(
                &mut self,
                _: &str,
                _: f32,
                _: f32,
                _: Option<f32>,
                _: Option<u16>,
                _: Option<&str>,
            ) -> (f32, f32) {
                (40.0, 14.0)
            }
        }

        const DT: f32 = 1.0 / 60.0;
        let theme = crate::theme::FrostedTheme::new();
        let build = |selected: bool| {
            crate::widgets::reset_widget_keys();
            chip("Rust").selected(selected).theme(&theme).build()
        };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build(false)).expect("tree");
        ctx.layout_frame(&mut tree, 200.0, 60.0, DT, &mut NoText)
            .expect("layout 0");
        assert!(!ctx.is_animating(), "initial mount must start at rest");

        tree.set_root(build(true)).expect("select");
        ctx.layout_frame(&mut tree, 200.0, 60.0, DT, &mut NoText)
            .expect("layout 1");
        assert!(
            ctx.is_animating(),
            "selecting chip should start cross-rebuild base-style transition"
        );
        ctx.settle_animations();
        assert!(!ctx.is_animating());
    }

    #[test]
    fn unselected_chip_hover_stays_opaque_over_surface() {
        use crate::theme::ObsidianTheme;
        use lumina::layout::ViewTree;

        let dark = ObsidianTheme::new();
        let view = chip("Rust").theme(&dark).build();
        let id = view.id();
        let hover = view
            .interactive_styles()
            .and_then(|i| i.hover().cloned())
            .expect("chip hover override");
        let tree = ViewTree::new(view).expect("tree");
        let base = tree.get_style(id).expect("style").clone();
        let settled = base.apply_override(&hover, 1.0).background;
        assert!(
            (settled.a - 1.0).abs() < 1e-5,
            "opaque chip must remain opaque on hover, got alpha {}",
            settled.a
        );
        assert_eq!(settled, dark.colors().hover_on(dark.colors().surface));
    }
}
