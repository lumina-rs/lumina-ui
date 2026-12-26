//! Inline semantic alert/callout banner widget.
//!
//! Displays an in-flow status, info, warning, or error banner with a semantic
//! icon, WCAG AA tinted surface (via [`tinted_surface`](crate::theme::tinted_surface)),
//! optional detail message, and optional trailing action view.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! let banner = alert("Contrast below WCAG AA")
//!     .variant(AlertVariant::Warning)
//!     .detail("Increase foreground contrast to at least 4.5:1.")
//!     .trailing(button("Auto-fix").size(ControlSize::Small).build())
//!     .build();
//! ```

use lumina::{AlignItems, FontWeight, Live, Radius, Role, Space, Style, View};

use crate::icons::WidgetIcons;
use crate::theme::{
    StyledText, TextMetrics, TextTier, Theme, ThemeColors, ThemeContext, tinted_surface,
};
use crate::widgets::icon::icon;

/// Semantic severity variant for an [`Alert`] banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum AlertVariant {
    /// Neutral / informational banner (`Role::Status`, `Live::Polite`).
    #[default]
    Info,
    /// Positive / confirmation banner (`Role::Status`, `Live::Polite`).
    Success,
    /// Caution / warning banner (`Role::Alert`, `Live::Assertive`).
    Warning,
    /// Failure / blocking error banner (`Role::Alert`, `Live::Assertive`).
    Error,
}

#[derive(Debug, Clone)]
struct AlertThemeData {
    colors: ThemeColors,
    title_font: TextMetrics,
    detail_font: TextMetrics,
    corner_radius: f32,
    density_scale: f32,
    widget_icons: Option<WidgetIcons>,
    is_dark: bool,
}

impl AlertThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors().clone();
        let is_dark = colors.background.luminance() < 0.5;
        Self {
            colors,
            title_font: theme.text_style(TextTier::Body),
            detail_font: theme.text_style(TextTier::Caption),
            corner_radius: theme.radii().md,
            density_scale: theme.density().scale,
            widget_icons: theme.widget_icons(),
            is_dark,
        }
    }
}

/// Builder for an inline semantic alert banner.
///
/// Created via [`alert`].
pub struct Alert {
    title: String,
    variant: AlertVariant,
    detail: Option<String>,
    trailing: Option<View>,
    compact: bool,
    theme_data: Option<AlertThemeData>,
}

/// Creates an inline alert banner builder with the given title.
pub fn alert(title: impl Into<String>) -> Alert {
    Alert {
        title: title.into(),
        variant: AlertVariant::Info,
        detail: None,
        trailing: None,
        compact: false,
        theme_data: None,
    }
}

impl Alert {
    /// Sets the semantic variant (default: [`AlertVariant::Info`]).
    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets an optional secondary detail message displayed beneath the title.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        let text = detail.into();
        self.detail = (!text.is_empty()).then_some(text);
        self
    }

    /// Places a trailing action view (such as a small button) at the right edge
    /// of the banner with `flex_shrink(0.0)`.
    pub fn trailing(mut self, view: View) -> Self {
        self.trailing = Some(view);
        self
    }

    /// Enables compact single-line mode with tight `4px` vertical padding,
    /// suited for inline dialog validation gates and narrow tool strips.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Uses a specific theme instead of the ambient [`ThemeContext`].
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(AlertThemeData::from_theme(theme));
        self
    }

    /// Builds the alert banner [`View`].
    pub fn build(mut self) -> View {
        let tc = self
            .theme_data
            .take()
            .unwrap_or_else(|| AlertThemeData::from_theme(&*ThemeContext::current_theme()));
        let density = tc.density_scale;

        let (accent, icon_source, role, live) = match self.variant {
            AlertVariant::Info => (
                tc.colors.primary,
                WidgetIcons::resolve(tc.widget_icons, |i| i.info, '\u{2139}'),
                Role::Status,
                Live::Polite,
            ),
            AlertVariant::Success => (
                tc.colors.success,
                WidgetIcons::resolve(tc.widget_icons, |i| i.checkmark, '\u{2713}'),
                Role::Status,
                Live::Polite,
            ),
            AlertVariant::Warning => (
                tc.colors.warning,
                WidgetIcons::resolve(tc.widget_icons, |i| i.warning, '\u{26A0}'),
                Role::Alert,
                Live::Assertive,
            ),
            AlertVariant::Error => (
                tc.colors.error,
                WidgetIcons::resolve(tc.widget_icons, |i| i.error, '\u{2715}'),
                Role::Alert,
                Live::Assertive,
            ),
        };

        let bg_alpha = if tc.is_dark { 0.16 } else { 0.10 };
        let border_alpha = if tc.is_dark { 0.36 } else { 0.28 };
        let tint = tinted_surface(accent, tc.colors.surface, bg_alpha, border_alpha);

        let has_detail = self.detail.is_some();
        let icon_size = if self.compact {
            tc.detail_font.size.max(13.0)
        } else {
            tc.title_font.size.max(15.0)
        };

        let leading_icon = icon(icon_source)
            .size(icon_size)
            .color(tint.ink)
            .build()
            .with_style(move |s| {
                let s = s.flex_shrink(0.0).pointer_events(false);
                if has_detail && !self.compact {
                    s.margin_top(2.0 * density)
                } else {
                    s
                }
            });

        let title_font = if self.compact {
            tc.detail_font
        } else {
            tc.title_font
        };
        let title_weight = if has_detail {
            FontWeight::SemiBold
        } else {
            FontWeight::Medium
        };

        let mut title_view = View::new()
            .text(&self.title)
            .typography(title_font)
            .text_weight(title_weight)
            .text_color(tint.ink)
            .with_style(|s| s.min_width(0.0).pointer_events(false));
        title_view = if self.compact && !has_detail {
            title_view.truncate()
        } else {
            title_view.wrap()
        };

        let body = if let Some(ref detail) = self.detail {
            let detail_view = View::new()
                .text(detail)
                .typography(tc.detail_font)
                .text_color(tc.colors.text_secondary)
                .wrap()
                .with_style(|s| s.min_width(0.0).pointer_events(false));

            View::new()
                .style(
                    Style::new()
                        .column()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .gap(Space::Px((if self.compact { 1.0 } else { 2.0 }) * density)),
                )
                .children(vec![title_view, detail_view])
        } else {
            title_view.with_style(|s| s.flex_grow(1.0).min_width(0.0))
        };

        let mut children = vec![leading_icon, body];
        if let Some(trailing) = self.trailing.take() {
            // Wrap in a non-shrinking container so `patch_subtree` on a bare
            // `component(...)` trailing view cannot strip `flex_shrink(0.0)`.
            children.push(
                View::new()
                    .style(Style::new().flex_shrink(0.0))
                    .child(trailing),
            );
        }

        let (pad_v, pad_h, gap) = if self.compact {
            (4.0 * density, 8.0 * density, 6.0 * density)
        } else {
            (8.0 * density, 12.0 * density, 8.0 * density)
        };
        let align = if has_detail && !self.compact {
            AlignItems::Start
        } else {
            AlignItems::Center
        };

        let container_style = Style::new()
            .row()
            .width_percent(100.0)
            .min_width(0.0)
            .align(align)
            .gap(Space::Px(gap))
            .padding_vh(Space::Px(pad_v), Space::Px(pad_h))
            .background(tint.background)
            .border(1.0, tint.border)
            .corner_radius(Radius::Px(tc.corner_radius));

        let a11y_label = match &self.detail {
            Some(detail) => format!("{}: {detail}", self.title),
            None => self.title,
        };

        View::new()
            .style(container_style)
            .children(children)
            .role(role)
            .live(live)
            .label(a11y_label)
    }
}

impl From<Alert> for View {
    fn from(alert: Alert) -> Self {
        alert.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{
        FrostedTheme, HighContrastTheme, ObsidianTheme, composite_over_srgb, contrast_ratio,
    };
    use lumina::ViewTree;

    #[test]
    fn alert_variants_set_expected_roles_and_live_regions() {
        let info = alert("Synced").variant(AlertVariant::Info).build();
        assert_eq!(info.a11y().role, Role::Status);
        assert_eq!(info.a11y().live, Live::Polite);

        let success = alert("Saved").variant(AlertVariant::Success).build();
        assert_eq!(success.a11y().role, Role::Status);
        assert_eq!(success.a11y().live, Live::Polite);

        let warning = alert("Low contrast").variant(AlertVariant::Warning).build();
        assert_eq!(warning.a11y().role, Role::Alert);
        assert_eq!(warning.a11y().live, Live::Assertive);

        let error = alert("Export failed").variant(AlertVariant::Error).build();
        assert_eq!(error.a11y().role, Role::Alert);
        assert_eq!(error.a11y().live, Live::Assertive);
    }

    #[test]
    fn alert_detail_trailing_compact_and_flex_hygiene() {
        let theme = FrostedTheme::new();
        let view = alert("Validation gate")
            .variant(AlertVariant::Warning)
            .detail("Fix two failing contrast pairs before publishing.")
            .trailing(crate::widgets::button("Inspect").theme(&theme).build())
            .theme(&theme)
            .build();

        assert_eq!(
            view.a11y().label.as_deref(),
            Some("Validation gate: Fix two failing contrast pairs before publishing.")
        );
        assert_eq!(view.child_views().len(), 3);

        let root_id = view.id();
        let trailing_id = view.child_views()[2].id();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(360.0, 200.0).expect("layout");

        let bounds = tree.get_bounds(root_id).expect("bounds");
        assert!((bounds.width - 360.0).abs() <= 0.5, "alert fills width");
        let trailing_style = tree.get_style(trailing_id).expect("trailing style");
        assert_eq!(trailing_style.flex_shrink, 0.0);

        let compact = alert("Unsaved changes")
            .variant(AlertVariant::Info)
            .compact()
            .theme(&theme)
            .build();
        let compact_id = compact.id();
        let compact_tree = ViewTree::new(compact).expect("compact tree");
        let c_style = compact_tree.get_style(compact_id).expect("compact style");
        let [top, _, bottom, _] = c_style.padding_steps();
        assert_eq!(top, Space::Px(4.0 * theme.density().scale));
        assert_eq!(bottom, Space::Px(4.0 * theme.density().scale));
    }

    #[test]
    fn alert_ink_meets_wcag_aa_across_themes_and_variants() {
        let themes: [&dyn Theme; 3] = [
            &FrostedTheme::new(),
            &ObsidianTheme::new(),
            &HighContrastTheme::new(),
        ];
        for theme in themes {
            for variant in [
                AlertVariant::Info,
                AlertVariant::Success,
                AlertVariant::Warning,
                AlertVariant::Error,
            ] {
                let view = alert("Notice").variant(variant).theme(theme).build();
                let view_id = view.id();
                let title_color = view.child_views()[1]
                    .get_style()
                    .text_color
                    .expect("title color");
                let tree = ViewTree::new(view).expect("tree");
                let bg = tree.get_style(view_id).expect("style").background;
                let eff_bg = composite_over_srgb(bg, theme.colors().surface);
                let ratio = contrast_ratio(title_color, eff_bg);
                assert!(
                    ratio + 0.05 >= 4.5,
                    "{variant:?} alert ink contrast {ratio:.2}:1 below WCAG AA 4.5:1"
                );
            }
        }
    }

    #[test]
    fn component_trailing_keeps_non_shrinking_bounds_after_patch_subtree() {
        use lumina::Signal;

        let theme = FrostedTheme::new();
        let rev = Signal::new(0_u32);
        let rev_for_comp = rev.clone();
        let view = alert("Long validation message that competes for horizontal space")
            .variant(AlertVariant::Warning)
            .trailing(crate::component("alert-comp-trailing", move || {
                let n = rev_for_comp.get();
                View::new()
                    .style(Style::new().width(120.0).height(24.0))
                    .text(format!("Fix {n}"))
            }))
            .theme(&theme)
            .build();

        let mut tree = ViewTree::new(view).expect("tree");
        crate::component::sync_components(&tree);
        tree.compute_layout(280.0, 120.0).expect("initial layout");

        let (_, initial) = tree
            .view_by_key("alert-comp-trailing")
            .expect("trailing component");
        assert!(
            (initial.width - 120.0).abs() <= 0.5,
            "initial trailing width should stay 120px, got {}",
            initial.width
        );

        rev.set(1);
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(patched, 1);
        tree.compute_layout(280.0, 120.0)
            .expect("post-patch layout");
        let (_, after_patch) = tree
            .view_by_key("alert-comp-trailing")
            .expect("trailing component after patch");
        assert_eq!(
            after_patch, initial,
            "patch_subtree must not allow Alert trailing component to shrink or shift"
        );
    }
}
