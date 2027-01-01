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
    ControlShape, ControlSize, ControlSizeSet, FocusIndicatorStyle, Gloss, InteractionFeedback,
    StyledText, Theme, ThemeContext, current_control_size,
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

    // Label
    text_primary: Color,
    text_disabled: Color,

    // Dimensions from theme
    size: f32,
    corner_radius: f32,
    border_width: f32,
    label_gap: f32,
    sizes: ControlSizeSet,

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
            text_primary: colors.text,
            text_disabled: colors.text_secondary,
            size: cb.size,
            corner_radius: cb.corner_radius,
            border_width: cb.border_width,
            label_gap: cb.label_gap,
            sizes: ControlSizeSet::from_theme(theme, cb.text),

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
    a11y_label: Option<String>,
    disabled: bool,
    focused: bool,
    size: Option<ControlSize>,
    colors: Option<CheckboxThemeColors>,
}

impl Checkbox {
    fn new(checked: bool, label: impl Into<String>) -> Self {
        Self {
            checked,
            label: label.into(),
            a11y_label: None,
            disabled: false,
            focused: false,
            size: None,
            colors: None,
        }
    }

    /// Sets an explicit accessibility label announced to screen readers
    /// without altering the visible inline caption.
    ///
    /// Use this when the visual caption lives in a separate column (for
    /// example, a table selection checkbox with `checkbox(checked, "").a11y_label("Select row")`).
    pub fn a11y_label(mut self, label: impl Into<String>) -> Self {
        self.a11y_label = Some(label.into());
        self
    }

    /// Overrides the ambient [`ControlSize`] for this checkbox.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the theme for this checkbox.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(CheckboxThemeColors::from_theme(theme));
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
        let control_size = self.size.unwrap_or_else(current_control_size);
        let resolved = tc.sizes.get(control_size);
        let size = resolved.metrics.resolve_dimension(tc.size, density);
        let label_gap = resolved.metrics.resolve_padding(tc.label_gap, 4.0, density);

        // Honor `CheckboxTheme::corner_radius` under rounded, squircle, and
        // pill shapes — a pill button theme (e.g. Aqua) still draws rounded-
        // square checkboxes rather than circles.
        let box_radius = match tc.control_shape {
            ControlShape::Rounded { radius } | ControlShape::Squircle { radius } => {
                (tc.corner_radius * density).min(radius).min(size / 2.0)
            }
            ControlShape::Pill => (tc.corner_radius * density).min(size / 2.0),
            ControlShape::Sharp => 0.0,
        };

        // Checkbox box styling: base style is the unchecked state and
        // `selected_style` is the checked state, so fill and border spring in
        // lockstep with the check mark. Disabled fades the enabled paint by
        // scaling its alpha, so a translucent token stays translucent.
        let faded = |color: Color, factor: f32| color.with_alpha(color.alpha() * factor);
        let unchecked_bg = if self.disabled {
            faded(tc.unchecked_bg, 0.5)
        } else {
            tc.unchecked_bg
        };
        let unchecked_border = if self.disabled {
            faded(tc.unchecked_border, 0.3)
        } else {
            tc.unchecked_border
        };
        let checked_bg = if self.disabled {
            faded(tc.checked_bg, 0.5)
        } else {
            tc.checked_bg
        };
        let checked_border = if self.disabled {
            faded(tc.checked_bg, 0.3)
        } else {
            tc.checked_bg
        };

        // A gloss replaces the box's flat fill. Disabled states wash the flat
        // colors out to half alpha above; the gloss fades to match.
        let prep_gloss = |gloss: Option<&Gloss>| {
            gloss.map(|g| {
                let g = g.scaled(density);
                if self.disabled {
                    g.with_opacity(0.5)
                } else {
                    g
                }
            })
        };
        let unchecked_gloss = prep_gloss(tc.unchecked_gloss.as_ref());
        let checked_gloss = prep_gloss(tc.checked_gloss.as_ref());
        let has_gloss = unchecked_gloss.is_some() || checked_gloss.is_some();

        let mut box_style = Style::new()
            .size(size, size)
            .flex_shrink(0.0)
            .corner_radius(Radius::Px(box_radius))
            .border(tc.border_width, unchecked_border);
        box_style = match &unchecked_gloss {
            Some(gloss) => gloss.apply(box_style),
            None => box_style.background(unchecked_bg),
        };

        let mut box_selected = StyleOverride::new()
            .border_width(0.0)
            .border_color(checked_border);
        box_selected = match &checked_gloss {
            Some(gloss) => gloss.apply_override(box_selected),
            None => box_selected.background(checked_bg),
        };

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
        let box_key = format!("{check_key}__box");

        let mut box_view = View::new()
            .key(box_key.clone())
            .style(box_style)
            .selected_style(box_selected);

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
            ctx.set_selected(box_key.clone(), checked);
        });

        // Hover/pressed interactive styles on the box (only if not disabled).
        // Relative brightness on hover keeps the checked ↔ unchecked fill
        // spring visible when clicking with the pointer still over the box.
        if !self.disabled {
            let hover_override = if has_gloss {
                StyleOverride::new().brightness(0.06)
            } else if tc.unchecked_bg.alpha() > 0.05 {
                let delta = if tc.unchecked_bg.luminance() > 0.25 {
                    -0.08
                } else {
                    0.08
                };
                StyleOverride::new().brightness(delta)
            } else {
                StyleOverride::new()
                    .border_color(tc.checked_bg)
                    .brightness(0.08)
            };
            let (bv, pressed_override) = tc.interaction_feedback.apply_to(
                box_view,
                StyleOverride::new(),
                tc.text_primary,
                Some(0.92),
            );
            box_view = pointer_with_row(bv, hover_override, pressed_override);
        }

        let has_visible_label = !self.label.is_empty();

        // Container row
        // The box itself is smaller than a finger. The row is the target, so
        // the floor goes here rather than on the box, which keeps the drawn
        // control the size the theme asked for.
        let mut row_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .flex_shrink(0.0)
            .min_width(tc.min_target)
            .min_height(tc.min_target);
        if has_visible_label {
            row_style = row_style.gap(Space::Px(label_gap));
        }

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

        let mut children = Vec::with_capacity(if has_visible_label { 2 } else { 1 });
        children.push(box_view);
        if has_visible_label {
            let label_color = if self.disabled {
                tc.text_disabled
            } else {
                tc.text_primary
            };
            children.push(
                View::new()
                    .text(&self.label)
                    .typography(resolved.font)
                    .text_color(label_color),
            );
        }

        let accessible_name = self
            .a11y_label
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.label);

        View::new()
            .style(row_style)
            .interaction_group()
            .children(children)
            .role(Role::Checkbox)
            .label(accessible_name)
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
        let faded = |color: Color, factor: f32| color.with_alpha(color.alpha() * factor);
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
    fn checkbox_with_dark_theme_scope() {
        let view = crate::theme::with_dark_theme(|| checkbox(false, "Dark").build());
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
    fn checkbox_box_springs_in_lockstep_with_check_mark() {
        use lumina::{InteractionContext, Transition, ViewTree};

        let mut ctx = InteractionContext::new();
        crate::run_post_build(&mut ctx);
        crate::reset_build_ids();

        let v_off = checkbox(false, "Sync").build();
        let box_key = v_off.child_views()[0]
            .get_key()
            .expect("box key")
            .to_string();
        let mut tree = ViewTree::new(v_off).expect("tree");
        crate::run_post_build(&mut ctx);
        ctx.init_animations_from_tree(&tree, Transition::SMOOTH);
        ctx.settle_animations();
        assert_eq!(
            ctx.get_animation(&box_key).unwrap().selected().position(),
            0.0
        );

        crate::reset_build_ids();
        tree.set_root(checkbox(true, "Sync").build())
            .expect("rebuild");
        crate::run_post_build(&mut ctx);
        ctx.update_animations(1.0 / 60.0);
        let mid = ctx.get_animation(&box_key).unwrap().selected().position();
        assert!(
            mid > 0.0 && mid < 1.0,
            "box selected spring must animate mid-flight, got {mid}"
        );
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

    #[test]
    fn checkbox_a11y_label_names_captionless_checkbox_without_empty_text_child() {
        let inline = checkbox(true, "Accept terms").build();
        assert_eq!(inline.a11y().role, Role::Checkbox);
        assert_eq!(inline.a11y().label.as_deref(), Some("Accept terms"));
        assert_eq!(inline.child_views().len(), 2);

        let captionless = checkbox(true, "").a11y_label("Select row 1").build();
        assert_eq!(captionless.a11y().role, Role::Checkbox);
        assert_eq!(captionless.a11y().label.as_deref(), Some("Select row 1"));
        assert_eq!(
            captionless.child_views().len(),
            1,
            "captionless checkbox omits empty label child"
        );
    }
}
