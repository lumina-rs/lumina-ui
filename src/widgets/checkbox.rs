//! View-based checkbox widget for boolean values.
//!
//! Provides a `checkbox()` function that returns a `View` with proper
//! styling, accessibility, and interactive states.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::checkbox;
//! use lumina::Signal;
//!
//! let enabled = Signal::new(false);
//!
//! let view = checkbox(enabled.get(), "Enable notifications")
//!     .build()
//!     .on_click({
//!         let enabled = enabled.clone();
//!         move || {
//!             enabled.update(|v| *v = !*v);
//!         }
//!     });
//! ```

use lumina::{AlignItems, Color, CursorStyle, Position, Radius, Space, Style, StyleOverride, View};

use super::focus::{focus_with_row, pointer_with_row};
use lumina::Role;

use crate::theme::{
    ControlShape, FocusIndicatorStyle, Gloss, InteractionFeedback, StyledText, TextMetrics, Theme,
    ThemeContext,
};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of theme data extracted for checkbox rendering.
#[derive(Debug, Clone)]
struct CheckboxThemeColors {
    // Box colors
    unchecked_bg: Color,
    unchecked_gloss: Option<Gloss>,
    checked_gloss: Option<Gloss>,
    unchecked_border: Color,
    checked_bg: Color,
    check_color: Color,
    hover_bg: Color,

    // Label
    text_primary: Color,
    text_disabled: Color,

    // Dimensions from theme
    size: f32,
    corner_radius: f32,
    border_width: f32,
    label_gap: f32,
    font: TextMetrics,
    font_family: String,

    // Platform abstractions
    interaction_feedback: InteractionFeedback,
    density_scale: f32,
    /// WCAG 2.5.8 floor for the whole control, label included.
    min_target: f32,
    control_shape: ControlShape,

    // Focus
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl CheckboxThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.checkbox().debug_validate();
        let colors = theme.colors();
        let cb = theme.checkbox();
        let focus = theme.focus_ring();
        let density = theme.density();

        Self {
            unchecked_bg: cb.unchecked_background.unwrap_or(colors.background),
            unchecked_gloss: cb.unchecked_gloss.clone(),
            checked_gloss: cb.checked_gloss.clone(),
            unchecked_border: cb.unchecked_border.unwrap_or(colors.border),
            checked_bg: cb.checked_background.unwrap_or(colors.primary),
            check_color: cb.check_color.unwrap_or(colors.background),
            hover_bg: cb.hover_background.unwrap_or(colors.hover_overlay),
            text_primary: colors.text,
            text_disabled: colors.text_secondary,
            size: cb.size,
            corner_radius: cb.corner_radius,
            border_width: cb.border_width,
            label_gap: cb.label_gap,
            font: theme.text_style(cb.text),
            font_family: theme.font_family().to_string(),

            interaction_feedback: theme.interaction_feedback(),
            density_scale: density.scale,
            min_target: density.min_target_size,
            control_shape: theme.control_shape(),

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
        }
    }
}

// =============================================================================
// Checkbox Builder
// =============================================================================

/// A checkbox builder that creates a `View` when finalized.
///
/// Use `checkbox(checked, label)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct Checkbox {
    checked: bool,
    label: String,
    disabled: bool,
    focused: bool,
    colors: Option<CheckboxThemeColors>,
}

impl Checkbox {
    fn new(checked: bool, label: impl Into<String>) -> Self {
        Self {
            checked,
            label: label.into(),
            disabled: false,
            focused: false,
            colors: None,
        }
    }

    /// Sets the theme for this checkbox.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(CheckboxThemeColors::from_theme(theme));
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = Some(CheckboxThemeColors::from_theme(
            &*ThemeContext::current_dark(),
        ));
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the focused state (for focus ring visibility).
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Builds the checkbox `View`.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| CheckboxThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let density = tc.density_scale;

        // Honor `CheckboxTheme::corner_radius` under rounded/squircle shapes so
        // an 8px control radius does not clamp a 16px checkbox into a circle.
        let box_radius = match tc.control_shape {
            ControlShape::Rounded { radius } | ControlShape::Squircle { radius } => {
                (tc.corner_radius * density)
                    .min(radius)
                    .min(tc.size * density / 2.0)
            }
            ControlShape::Pill => tc.size * density / 2.0,
            ControlShape::Sharp => 0.0,
        };

        // Checkbox box styling. Disabled fades the enabled paint by scaling
        // its alpha, so a translucent token stays translucent.
        let faded = |color: Color, factor: f32| color.with_alpha(color.a * factor);
        let (box_bg, box_border_color, box_border_width) = if self.disabled && self.checked {
            (faded(tc.checked_bg, 0.5), faded(tc.checked_bg, 0.3), 0.0)
        } else if self.disabled {
            (
                faded(tc.unchecked_bg, 0.5),
                faded(tc.unchecked_border, 0.3),
                tc.border_width,
            )
        } else if self.checked {
            (tc.checked_bg, tc.checked_bg, 0.0)
        } else {
            (tc.unchecked_bg, tc.unchecked_border, tc.border_width)
        };

        // A gloss replaces the box's flat fill. Disabled states wash the flat
        // colors out to half alpha above; the gloss fades to match.
        let box_gloss = if self.checked {
            tc.checked_gloss.as_ref()
        } else {
            tc.unchecked_gloss.as_ref()
        }
        .map(|g| {
            let g = g.scaled(density);
            if self.disabled {
                g.with_opacity(0.5)
            } else {
                g
            }
        });

        let size = tc.size * density;
        let mut box_style = Style::new()
            .size(size, size)
            .flex_shrink(0.0)
            .corner_radius(Radius::Px(box_radius))
            .border(box_border_width, box_border_color);
        box_style = match &box_gloss {
            Some(gloss) => gloss.apply(box_style),
            None => box_style.background(box_bg),
        };

        let mut box_view = View::new().style(box_style);

        // The check mark is always in the tree so it can spring in and out:
        // the base style is its hidden state, `selected_style` the shown one,
        // and selection is synced after the build like the toggle knob.
        let check_color = if self.disabled {
            faded(tc.check_color, 0.5)
        } else {
            tc.check_color
        };
        let check_key = if self.label.is_empty() {
            super::generate_scoped_key(super::KeySpace::CheckMark, "checkbox-mark")
        } else {
            super::claim_scoped_key(&check_mark_key(&self.label), None)
        };
        let check_view = View::new()
            .key(check_key.clone())
            .text("\u{2713}")
            .font_size(size * 0.7)
            .text_centered()
            .style(
                Style::new()
                    .position(Position::Absolute)
                    .inset(0.0, 0.0, 0.0, 0.0)
                    .text_color(check_color.with_alpha(0.0))
                    .scale_uniform(0.4)
                    .pointer_events(false),
            )
            .selected_style(StyleOverride::new().text_color(check_color).scale(1.0))
            .a11y_hidden(true);
        box_view = box_view.child(check_view);

        let checked = self.checked;
        crate::register_post_build(move |ctx| {
            ctx.set_selected(check_key.clone(), checked);
        });

        // Hover/pressed interactive styles on the box (only if not disabled)
        if !self.disabled {
            let hover_bg = if self.checked {
                crate::theme::scale_srgb(tc.checked_bg, 0.9)
            } else {
                tc.hover_bg
            };

            // A glossy box has no flat background to swap, so hover lightens
            // the gradient instead — the same delta the gel button applies.
            let hover_override = match &box_gloss {
                Some(_) => StyleOverride::new().brightness(0.06),
                None => StyleOverride::new().background(hover_bg),
            };
            let mut pressed_override = StyleOverride::new();

            match tc.interaction_feedback {
                InteractionFeedback::Scale { factor } => {
                    pressed_override = pressed_override.scale(factor);
                }
                InteractionFeedback::Tint => {
                    pressed_override = pressed_override.scale(0.92);
                }
                InteractionFeedback::Ripple => {
                    box_view = box_view.ripple(tc.text_primary.with_alpha(0.12));
                }
                InteractionFeedback::Reveal => {
                    box_view = box_view.reveal_highlight(tc.text_primary.with_alpha(0.08));
                }
                InteractionFeedback::None => {}
            }

            box_view = pointer_with_row(box_view, hover_override, pressed_override);
        }

        // Label text
        let label_color = if self.disabled {
            tc.text_disabled
        } else {
            tc.text_primary
        };

        let label_view = View::new()
            .text(&self.label)
            .typography(tc.font)
            .font_family(&tc.font_family)
            .text_color(label_color);

        // Container row
        // The box itself is smaller than a finger. The row is the target, so
        // the floor goes here rather than on the box, which keeps the drawn
        // control the size the theme asked for.
        let mut row_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .flex_shrink(0.0)
            .gap(Space::Px(tc.label_gap * density))
            .min_width(tc.min_target)
            .min_height(tc.min_target);

        if !self.disabled {
            row_style = row_style.cursor(CursorStyle::Pointer);
        }

        if !self.disabled {
            box_view = focus_with_row(
                box_view,
                tc.focus_style,
                tc.focus_width,
                tc.focus_color,
                tc.focus_offset,
                self.focused,
            );
        }

        View::new()
            .style(row_style)
            .interaction_group()
            .children(vec![box_view, label_view])
            .role(Role::Checkbox)
            .label(&self.label)
            .a11y_checked(self.checked)
            .a11y_disabled(self.disabled)
    }
}

impl From<Checkbox> for View {
    fn from(checkbox: Checkbox) -> Self {
        checkbox.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Stable key for a checkbox's check mark, whose selection state drives the
/// spring between hidden and shown.
fn check_mark_key(label: &str) -> String {
    format!("checkbox-mark-{label}")
}

/// Creates a checkbox with the given checked state and label.
///
/// Returns a `Checkbox` builder that can be configured and converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::checkbox;
/// use lumina::Signal;
///
/// let notifications = Signal::new(true);
///
/// let view = checkbox(notifications.get(), "Enable notifications")
///     .build()
///     .on_click({
///         let s = notifications.clone();
///         move || {
///             s.update(|v| *v = !*v);
///         }
///     });
/// ```
pub fn checkbox(checked: bool, label: impl Into<String>) -> Checkbox {
    Checkbox::new(checked, label)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;
    use crate::widgets::focus::tests::{
        assert_tab_draws_the_static_ring, assert_the_row_hovers_and_presses_the_part, focus_ring,
    };

    /// The box has hover and pressed styles of its own and no click handler.
    /// A click on it reaches the row's handler, as a click on the label does,
    /// and the box depresses while it is held.
    #[test]
    fn a_click_on_the_box_reaches_the_row() {
        use crate::widgets::pointer_test_support::{center_of, laid_out, press, release};

        let checked = lumina::Signal::new(false);
        let view = checkbox(false, "Agree").build().on_click({
            let checked = checked.clone();
            move || checked.update(|v| *v = !*v)
        });
        let mut tree = laid_out(view, 300.0, 100.0);
        let (mark, _) = tree
            .view_by_key(&check_mark_key("Agree"))
            .expect("check mark");
        let box_id = tree.find_parent(mark).expect("the box");
        let box_key = tree
            .view_at(box_id)
            .and_then(|v| v.get_key())
            .map(str::to_owned)
            .expect("box key");

        let (x, y) = center_of(&tree, box_id);
        let mut ctx = press(&mut tree, x, y);
        assert!(ctx.is_pressed(&box_key));
        release(&mut tree, &mut ctx, x, y);

        assert!(checked.get_untracked());
    }

    #[test]
    fn checkbox_creates_view() {
        let view = checkbox(false, "Test").build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_checked_state() {
        let _ = checkbox(true, "Checked").build();
        let _ = checkbox(false, "Unchecked").build();
    }

    #[test]
    fn checkbox_disabled() {
        let view = checkbox(false, "Disabled").disabled(true).build();
        let _ = view.id();
    }

    /// The ring is the box's own outline, so it sits on the box wherever the
    /// row's minimum target centres it.
    #[test]
    fn checkbox_focused() {
        let (row, ring) = focus_ring(checkbox(true, "Focused").focused(true).build());
        assert_eq!(ring.size[0], ring.size[1], "the ring is on the square box");
        assert!(ring.size[0] < row.width, "and not on the row");
        let ring_mid = ring.position[1] + ring.size[1] / 2.0;
        assert!(
            (ring_mid - (row.y + row.height / 2.0)).abs() <= 0.5,
            "centred on the box the row centres: ring mid {ring_mid}, row {row:?}"
        );
    }

    #[test]
    fn the_row_hovers_and_presses_the_box() {
        assert_the_row_hovers_and_presses_the_part(|| checkbox(true, "Agree").build());
    }

    #[test]
    fn tab_onto_a_checkbox_rings_its_box() {
        assert_tab_draws_the_static_ring(
            checkbox(true, "Focused").build(),
            checkbox(true, "Focused").focused(true).build(),
        );
    }

    /// A disabled box is the enabled one faded, in every theme: its fill to
    /// half, its border to 30% and its check mark to half, all by scaling the
    /// theme's alpha, so a translucent token never comes out darker than the
    /// enabled box.
    #[test]
    fn disabled_fades_the_enabled_paint_in_every_theme() {
        let paint = |theme: &dyn Theme, checked: bool, disabled: bool| {
            crate::reset_build_ids();
            let label = "Agree";
            let view = checkbox(checked, label)
                .theme(theme)
                .disabled(disabled)
                .build();
            let mut tree = lumina::ViewTree::new(view).expect("tree");
            tree.compute_layout(400.0, 200.0).expect("layout");
            // The mark shows through its selected style, which the runner's
            // post-build pass selects and the settled springs apply.
            let mut state = lumina::InteractionContext::new();
            crate::run_post_build(&mut state);
            state.init_animations_from_tree(&tree, theme.motion_profile().transition());
            state.settle_animations();
            let mark_color = tree
                .generate_positioned_text(Some(&state))
                .into_iter()
                .find(|run| run.text == "\u{2713}")
                .map(|run| run.color[3]);
            let mark = tree.find_view_by_key(&check_mark_key(label)).expect("mark");
            let check_box = tree.find_parent(mark).expect("the box");
            let style = tree.get_style(check_box).expect("box style").clone();
            (style.background, style.border_edges()[0], mark_color)
        };
        let faded = |color: Color, factor: f32| color.with_alpha(color.a * factor);
        for (name, theme) in crate::theme::every_theme() {
            let glossy = theme.checkbox().checked_gloss.is_some()
                || theme.checkbox().unchecked_gloss.is_some();
            for checked in [true, false] {
                let (fill, border, mark) = paint(&*theme, checked, false);
                let (dim_fill, dim_border, dim_mark) = paint(&*theme, checked, true);
                if !glossy {
                    assert_eq!(
                        dim_fill,
                        faded(fill, 0.5),
                        "{name}, checked {checked}: fill"
                    );
                }
                let border_color = border.map_or(Color::TRANSPARENT, |(_, c)| c);
                let dim_border_color = dim_border.map_or(Color::TRANSPARENT, |(_, c)| c);
                assert_eq!(
                    dim_border_color,
                    faded(border_color, 0.3),
                    "{name}, checked {checked}: border"
                );
                let expected_mark = if checked {
                    mark.map(|a| a * 0.5)
                } else {
                    Some(0.0)
                };
                assert_eq!(
                    dim_mark, expected_mark,
                    "{name}, checked {checked}: mark alpha"
                );
            }
        }
    }

    #[test]
    fn checkbox_disabled_no_focus_ring() {
        let view = checkbox(false, "No ring")
            .disabled(true)
            .focused(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = checkbox(true, "Dark").theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_dark_convenience() {
        let view = checkbox(false, "Dark").dark().build();
        let _ = view.id();
    }

    #[test]
    fn checkbox_converts_to_view() {
        let _view: View = checkbox(true, "Convert").into();
    }

    #[test]
    fn checkbox_theme_colors_differ() {
        let frosted = crate::theme::FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = CheckboxThemeColors::from_theme(&frosted);
        let dark = CheckboxThemeColors::from_theme(&obsidian);

        // Light unchecked bg should be brighter than dark
        let light_lum = light.unchecked_bg.luminance();
        let dark_lum = dark.unchecked_bg.luminance();
        assert!(light_lum > dark_lum, "Light bg should be brighter");
    }

    #[test]
    fn checkbox_theme_sets_font_family() {
        let frosted = crate::theme::FrostedTheme::new();
        let view = checkbox(true, "Frosted").theme(&frosted).build();
        let _ = view.id();

        let obsidian = ObsidianTheme::new();
        let view = checkbox(false, "Obsidian").theme(&obsidian).build();
        let _ = view.id();
    }

    #[test]
    fn check_mark_is_always_present_and_selected_when_checked() {
        use lumina::InteractionContext;

        let mut state = InteractionContext::new();
        // Builds elsewhere on this thread may have left callbacks queued.
        crate::run_post_build(&mut state);

        let unchecked = checkbox(false, "Marketing").build();
        let checked = checkbox(true, "Terms").build();
        for view in [&unchecked, &checked] {
            let box_view = &view.child_views()[0];
            assert_eq!(
                box_view.child_views().len(),
                1,
                "the mark springs, it is not rebuilt"
            );
        }

        crate::run_post_build(&mut state);
        assert!(state.is_selected(&check_mark_key("Terms")));
        assert!(!state.is_selected(&check_mark_key("Marketing")));
    }

    #[test]
    fn check_mark_is_centered_inside_bordered_box() {
        use lumina::ViewTree;

        let hc = crate::theme::HighContrastTheme::new();
        let view = checkbox(true, "HC").theme(&hc).build();
        let box_id = view.child_views()[0].id();
        let mark_id = view.child_views()[0].child_views()[0].id();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(200.0, 60.0).expect("layout");

        let box_b = tree.get_bounds(box_id).expect("box bounds");
        let mark_b = tree.get_bounds(mark_id).expect("mark bounds");
        assert!(
            ((mark_b.x + mark_b.width / 2.0) - (box_b.x + box_b.width / 2.0)).abs() <= 0.5,
            "mark cx {} != box cx {}",
            mark_b.x + mark_b.width / 2.0,
            box_b.x + box_b.width / 2.0
        );
        assert!(
            ((mark_b.y + mark_b.height / 2.0) - (box_b.y + box_b.height / 2.0)).abs() <= 0.5,
            "mark cy {} != box cy {}",
            mark_b.y + mark_b.height / 2.0,
            box_b.y + box_b.height / 2.0
        );
    }

    #[test]
    fn unlabelled_and_duplicate_labelled_checkboxes_animate_independently() {
        use lumina::InteractionContext;

        let mut ctx = InteractionContext::new();
        crate::run_post_build(&mut ctx);
        crate::reset_build_ids();

        let empty_off = checkbox(false, "").build();
        let empty_on = checkbox(true, "").build();
        let dup_off = checkbox(false, "Enabled").build();
        let dup_on = checkbox(true, "Enabled").build();

        let mark_key = |v: &View| -> String {
            v.child_views()[0].child_views()[0]
                .get_key()
                .expect("check mark key")
                .to_string()
        };
        let k_empty_off = mark_key(&empty_off);
        let k_empty_on = mark_key(&empty_on);
        let k_dup_off = mark_key(&dup_off);
        let k_dup_on = mark_key(&dup_on);

        assert_ne!(k_empty_off, k_empty_on);
        assert_ne!(k_dup_off, k_dup_on);

        crate::run_post_build(&mut ctx);
        assert!(!ctx.is_selected(&k_empty_off));
        assert!(ctx.is_selected(&k_empty_on));
        assert!(!ctx.is_selected(&k_dup_off));
        assert!(ctx.is_selected(&k_dup_on));
    }

    #[test]
    fn checkbox_honors_theme_corner_radius_without_becoming_a_circle() {
        let theme = ObsidianTheme::new();
        let expected_r = theme.checkbox().corner_radius * theme.density().scale;
        let view = checkbox(false, "Check").theme(&theme).build();
        let box_id = view.child_views()[0].id();
        let mut tree = lumina::ViewTree::new(view).expect("tree");
        tree.compute_layout(200.0, 50.0).expect("layout");
        let box_style = tree.get_style(box_id).expect("box style");
        let actual_r = box_style.corner_radius_steps()[0].resolve(theme.radii());
        assert!(
            (actual_r - expected_r).abs() < 0.01,
            "expected checkbox corner radius {expected_r}, got {actual_r}"
        );
        assert!(
            actual_r < theme.checkbox().size * theme.density().scale / 2.0,
            "rounded checkbox must not collapse into a circle"
        );
    }
}
