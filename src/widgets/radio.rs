//! View-based radio button widget for mutually exclusive selection.
//!
//! Provides a `radio_button()` function for individual radio options and
//! a `radio_group()` function for groups of mutually exclusive options.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{radio_button, radio_group};
//! use lumina::Signal;
//!
//! // Single radio button
//! let view = radio_button("Option A", true).build();
//!
//! // Radio group
//! let selected = Signal::new(0usize);
//! let view = radio_group(&["Small", "Medium", "Large"], &selected)
//!     .build();
//! ```

use lumina::{
    AlignItems, Color, CursorStyle, Position, Radius, Signal, Space, Style, StyleOverride, View,
};

use super::focus::{focus_with_row, pointer_with_row};
use lumina::Role;
use std::rc::Rc;

use crate::theme::{
    ControlSize, ControlSizeSet, FocusIndicatorStyle, Gloss, InteractionFeedback, StyledText,
    Theme, ThemeContext, current_control_size,
};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of theme data extracted for radio button rendering.
#[derive(Debug, Clone)]
struct RadioThemeColors {
    // Circle colors
    unchecked_border: Color,
    checked_border: Color,
    checked_background: Option<Color>,
    dot_color: Color,
    hover_bg: Color,
    circle_gloss: Option<Gloss>,
    checked_gloss: Option<Gloss>,

    // Label
    text_primary: Color,
    text_disabled: Color,

    // Dimensions from theme
    circle_size: f32,
    dot_size: f32,
    border_width: f32,
    label_gap: f32,
    group_gap: f32,
    sizes: ControlSizeSet,
    corner_radius: Option<f32>,
    dot_corner_radius: Option<f32>,

    // Platform abstractions
    interaction_feedback: InteractionFeedback,
    density_scale: f32,
    /// WCAG 2.5.8 floor for the whole control, label included.
    min_target: f32,

    // Focus
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl RadioThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.radio().debug_validate();
        let colors = theme.colors();
        let radio = theme.radio();
        let focus = theme.focus_ring();
        let density = theme.density();

        Self {
            unchecked_border: radio.unchecked_border.unwrap_or(colors.border),
            checked_border: radio.checked_border.unwrap_or(colors.primary),
            checked_background: radio.checked_background,
            dot_color: radio.dot_color.unwrap_or(colors.primary),
            hover_bg: radio.hover_color.unwrap_or(colors.hover_overlay),
            circle_gloss: radio.circle_gloss.clone(),
            checked_gloss: radio.checked_gloss.clone(),
            text_primary: colors.text,
            text_disabled: colors.text_secondary,
            circle_size: radio.circle_size,
            dot_size: radio.dot_size,
            border_width: radio.border_width,
            label_gap: radio.label_gap,
            group_gap: radio.group_gap,
            sizes: ControlSizeSet::from_theme(theme, radio.text),
            corner_radius: radio.corner_radius,
            dot_corner_radius: radio.dot_corner_radius,

            interaction_feedback: theme.interaction_feedback(),
            density_scale: density.scale,
            min_target: density.min_target_size,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
        }
    }
}

// =============================================================================
// RadioButton Builder
// =============================================================================

/// A radio button builder that creates a `View` when finalized.
///
/// Use `radio_button(label, selected)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct RadioButton {
    label: String,
    a11y_label: Option<String>,
    selected: bool,
    disabled: bool,
    focused: bool,
    size: Option<ControlSize>,
    colors: Option<RadioThemeColors>,
}

impl RadioButton {
    fn new(label: impl Into<String>, selected: bool) -> Self {
        Self {
            label: label.into(),
            a11y_label: None,
            selected,
            disabled: false,
            focused: false,
            size: None,
            colors: None,
        }
    }

    /// Sets an explicit accessibility label announced to screen readers
    /// without altering the visible inline caption.
    pub fn a11y_label(mut self, label: impl Into<String>) -> Self {
        self.a11y_label = Some(label.into());
        self
    }

    /// Overrides the ambient [`ControlSize`] for this radio button.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the theme for this radio button.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(RadioThemeColors::from_theme(theme));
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

    /// Builds the radio button `View`.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| RadioThemeColors::from_theme(&*ThemeContext::current_theme()));
        let control_size = self.size.unwrap_or_else(current_control_size);
        let a11y_label = self
            .a11y_label
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.label);
        build_radio_view(
            &self.label,
            a11y_label,
            self.selected,
            self.disabled,
            self.focused,
            control_size,
            &colors,
            None,
        )
    }
}

impl From<RadioButton> for View {
    fn from(radio: RadioButton) -> Self {
        radio.build()
    }
}

// =============================================================================
// RadioGroup Builder
// =============================================================================

/// A radio group builder that creates a column (or row) of radio button views.
///
/// Use `radio_group(options, selected)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct RadioGroup {
    options: Vec<String>,
    selected: Signal<usize>,
    label: Option<String>,
    disabled: bool,
    horizontal: bool,
    size: Option<ControlSize>,
    colors: Option<RadioThemeColors>,
    on_change: Option<Rc<dyn Fn(usize)>>,
}

impl RadioGroup {
    fn new(options: &[&str], selected: Signal<usize>) -> Self {
        Self {
            options: options.iter().map(|s| (*s).to_string()).collect(),
            selected,
            label: None,
            disabled: false,
            horizontal: false,
            size: None,
            colors: None,
            on_change: None,
        }
    }

    /// Sets the accessibility label announced to screen readers for this
    /// `Role::Group` container (defaults to `"radio group"`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Overrides the ambient [`ControlSize`] for this radio group.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the theme for this radio group.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(RadioThemeColors::from_theme(theme));
        self
    }

    /// Sets the disabled state for the entire group.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Arranges the radio buttons horizontally instead of vertically.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// Runs `f` with the chosen index whenever the user picks an option.
    ///
    /// The bound signal is already updated when `f` runs. Programmatic writes
    /// to the signal do not call it — this reports user intent, not every
    /// value change. Clicking the option that is already selected still
    /// reports, matching the underlying click.
    pub fn on_change<F: Fn(usize) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the radio group `View`.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| RadioThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let density = tc.density_scale;
        let control_size = self.size.unwrap_or_else(current_control_size);
        let group_gap =
            tc.sizes
                .get(control_size)
                .metrics
                .resolve_padding(tc.group_gap, 4.0, density);
        let current = self.selected.get();

        let children: Vec<View> = self
            .options
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let on_click = if !self.disabled {
                    let sig = self.selected.clone();
                    let on_change = self.on_change.clone();
                    Some(Rc::new(move || {
                        sig.set(i);
                        if let Some(cb) = &on_change {
                            cb(i);
                        }
                    }) as Rc<dyn Fn()>)
                } else {
                    None
                };
                build_radio_view(
                    label,
                    label,
                    i == current,
                    self.disabled,
                    false,
                    control_size,
                    tc,
                    on_click,
                )
            })
            .collect();

        let mut group_style = if self.horizontal {
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(Space::Px(group_gap))
        } else {
            Style::new().column().gap(Space::Px(group_gap))
        };

        if !self.disabled {
            group_style = group_style.cursor(CursorStyle::Pointer);
        }

        let group_label = self
            .label
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("radio group");

        View::new()
            .style(group_style)
            .children(children)
            .role(Role::Group)
            .label(group_label)
    }
}

impl From<RadioGroup> for View {
    fn from(group: RadioGroup) -> Self {
        group.build()
    }
}

// =============================================================================
// Shared Radio View Builder
// =============================================================================

/// Builds a single radio button view. Used by both `RadioButton` and `RadioGroup`.
///
/// `on_click` is an optional click handler. When provided, it is wired to both
/// the circle (which has interactive styles) and the container (for label clicks).
#[allow(clippy::too_many_arguments)]
fn build_radio_view(
    label: &str,
    a11y_label: &str,
    selected: bool,
    disabled: bool,
    focused: bool,
    control_size: ControlSize,
    tc: &RadioThemeColors,
    on_click: Option<std::rc::Rc<dyn Fn()>>,
) -> View {
    let density = tc.density_scale;
    let resolved = tc.sizes.get(control_size);
    let circle_size = resolved.metrics.resolve_dimension(tc.circle_size, density);
    let label_gap = resolved.metrics.resolve_padding(tc.label_gap, 4.0, density);

    // Outer shape radius: None = fully round, Some(r) = custom (e.g. sharp/geometric)
    let circle_radius = tc.corner_radius.unwrap_or(circle_size / 2.0);

    // Circle styling: base style is the unselected ring and `selected_style`
    // transitions the border color on a spring when enabled.
    let circle_border_width = tc.border_width;
    let base_border_color = if disabled {
        tc.unchecked_border.with_alpha(0.3)
    } else {
        tc.unchecked_border
    };

    // The circle is outline-only unless the theme gives it a glossy face.
    let prep_gloss = |gloss: Option<&Gloss>| {
        gloss.map(|g| {
            let g = g.scaled(density);
            if disabled { g.with_opacity(0.5) } else { g }
        })
    };
    let circle_gloss = prep_gloss(tc.circle_gloss.as_ref());
    let checked_gloss = prep_gloss(tc.checked_gloss.as_ref());

    let mut circle_style = Style::new()
        .size(circle_size, circle_size)
        .corner_radius(Radius::Px(circle_radius))
        .border(circle_border_width, base_border_color);
    circle_style = match &circle_gloss {
        Some(gloss) => gloss.apply(circle_style),
        None => circle_style.background(Color::TRANSPARENT),
    };

    if !disabled {
        circle_style = circle_style.cursor(CursorStyle::Pointer);
    }

    let circle_key = if label.is_empty() {
        super::generate_scoped_key(super::KeySpace::CheckMark, "radio-circle")
    } else {
        super::claim_scoped_key(&format!("__radio_circle_{label}"), None)
    };
    let dot_key = format!("{circle_key}__dot");

    let mut circle_view = View::new().key(circle_key.clone()).style(circle_style);
    let mut circle_selected = StyleOverride::new();
    if !disabled {
        circle_selected = circle_selected.border_color(tc.checked_border);
    }
    if let Some(gloss) = &checked_gloss {
        circle_selected = gloss.apply_override(circle_selected);
    } else if let Some(bg) = tc.checked_background {
        let fill = if disabled { bg.with_alpha(0.3) } else { bg };
        circle_selected = circle_selected.background(fill);
    }
    if !disabled || checked_gloss.is_some() || tc.checked_background.is_some() {
        circle_view = circle_view.selected_style(circle_selected);
    }

    // Inner dot stays mounted so it springs in and out via `selected_style`,
    // matching the checkbox check mark.
    let dot_size = resolved.metrics.resolve_dimension(tc.dot_size, density);
    let dot_radius = tc.dot_corner_radius.unwrap_or(dot_size / 2.0);
    // Absolute children position against the padding box (inside the circle border).
    let dot_offset = (circle_size - dot_size) / 2.0 - circle_border_width;
    let dot_color = if disabled {
        tc.dot_color.with_alpha(0.3)
    } else {
        tc.dot_color
    };

    let dot_style = Style::new()
        .position(Position::Absolute)
        .size(dot_size, dot_size)
        .background(dot_color.with_alpha(0.0))
        .scale_uniform(0.4)
        .corner_radius(Radius::Px(dot_radius))
        .left(dot_offset)
        .top(dot_offset)
        .pointer_events(false);

    let dot_view = View::new()
        .key(dot_key.clone())
        .style(dot_style)
        .selected_style(StyleOverride::new().background(dot_color).scale(1.0))
        .a11y_hidden(true);
    circle_view = circle_view.child(dot_view);

    crate::register_post_build(move |ctx| {
        ctx.set_selected(circle_key.clone(), selected);
        ctx.set_selected(dot_key.clone(), selected);
    });

    // Hover/pressed interactive styles on the circle
    if !disabled {
        let hover_override = if circle_gloss.is_some() || checked_gloss.is_some() {
            StyleOverride::new().brightness(0.06)
        } else {
            StyleOverride::new().background(tc.hover_bg)
        };
        let (cv, pressed_override) = tc.interaction_feedback.apply_to(
            circle_view,
            StyleOverride::new(),
            tc.text_primary,
            Some(0.92),
        );
        circle_view = pointer_with_row(cv, hover_override, pressed_override);
    }

    let has_visible_label = !label.is_empty();

    // Container row
    // The circle is smaller than a finger. The row is the target, so the
    // floor goes here rather than on the circle, which keeps the drawn
    // control the size the theme asked for.
    let mut row_style = Style::new()
        .row()
        .align(AlignItems::Center)
        .min_width(tc.min_target)
        .min_height(tc.min_target);
    if has_visible_label {
        row_style = row_style.gap(Space::Px(label_gap));
    }

    if !disabled {
        row_style = row_style.cursor(CursorStyle::Pointer);
    }

    if !disabled {
        circle_view = focus_with_row(
            circle_view,
            tc.focus_style,
            tc.focus_width,
            tc.focus_color,
            tc.focus_offset,
            focused,
        );
    }

    let mut children = Vec::with_capacity(if has_visible_label { 2 } else { 1 });
    children.push(circle_view);
    if has_visible_label {
        let label_color = if disabled {
            tc.text_disabled
        } else {
            tc.text_primary
        };
        children.push(
            View::new()
                .text(label)
                .typography(resolved.font)
                .text_color(label_color),
        );
    }

    let mut container = View::new()
        .style(row_style)
        .interaction_group()
        .children(children)
        .role(Role::RadioButton)
        .label(a11y_label)
        // A radio's selection travels as checked: platforms read it from the
        // toggled property, as they do a checkbox's.
        .a11y_checked(selected)
        .a11y_disabled(disabled);

    // A click on the circle or the label reaches the row, and the circle
    // depresses with it.
    if !disabled && let Some(handler) = on_click {
        let h = handler.clone();
        container = container.on_click(move || {
            h();
        });
    }

    container
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a single radio button with the given label and selected state.
///
/// Returns a `RadioButton` builder that can be configured and converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::radio_button;
/// use lumina::Signal;
///
/// let choice = Signal::new(0usize);
///
/// let view = radio_button("Option A", choice.get() == 0)
///     .build()
///     .on_click({
///         let s = choice.clone();
///         move || {
///             s.set(0);
///         }
///     });
/// ```
pub fn radio_button(label: impl Into<String>, selected: bool) -> RadioButton {
    RadioButton::new(label, selected)
}

/// Creates a radio group bound to the given signal.
///
/// The radio group handles click events internally, setting the signal
/// to the clicked option's index.
///
/// Returns a `RadioGroup` builder that can be configured and converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::radio_group;
/// use lumina::Signal;
///
/// let selected = Signal::new(1usize);
///
/// let view = radio_group(&["Small", "Medium", "Large"], &selected)
///     .build();
/// ```
pub fn radio_group(options: &[&str], selected: &Signal<usize>) -> RadioGroup {
    RadioGroup::new(options, selected.clone())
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

    /// The circle has hover and pressed styles and no click handler of its
    /// own; a click on it reaches the option's row and selects it.
    #[test]
    fn a_click_on_the_circle_selects_its_option() {
        use crate::widgets::pointer_test_support::{click_center, laid_out};

        let selected = Signal::new(0);
        let view = radio_group(&["Small", "Large"], &selected).build();
        let mut tree = laid_out(view, 300.0, 200.0);
        let mut row = None;
        tree.for_each_view(|v| {
            if v.a11y().role == Role::RadioButton && v.a11y().label.as_deref() == Some("Large") {
                row = Some(v.id());
            }
        });
        let circle = row
            .and_then(|row| tree.view_at(row))
            .and_then(|row| row.child_views().first())
            .map(View::id)
            .expect("the Large option's circle");

        click_center(&mut tree, circle);

        assert_eq!(selected.get_untracked(), 1);
    }

    #[test]
    fn radio_button_creates_view() {
        let view = radio_button("Test", false).build();
        let _ = view.id();
    }

    #[test]
    fn radio_button_selected() {
        let _ = radio_button("Selected", true).build();
        let _ = radio_button("Unselected", false).build();
    }

    #[test]
    fn radio_button_disabled() {
        let view = radio_button("Disabled", false).disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn the_row_hovers_and_presses_the_circle() {
        assert_the_row_hovers_and_presses_the_part(|| radio_button("Small", true).build());
    }

    #[test]
    fn tab_onto_a_radio_button_rings_its_circle() {
        assert_tab_draws_the_static_ring(
            radio_button("Focused", true).build(),
            radio_button("Focused", true).focused(true).build(),
        );
    }

    /// The ring is the circle's own outline, so it sits on the circle wherever
    /// the row centres it.
    #[test]
    fn radio_button_focused() {
        let (row, ring) = focus_ring(radio_button("Focused", true).focused(true).build());
        assert_eq!(ring.size[0], ring.size[1], "the ring is on the circle");
        assert!(ring.size[0] < row.width, "and not on the row");
        let ring_mid = ring.position[1] + ring.size[1] / 2.0;
        assert!(
            (ring_mid - (row.y + row.height / 2.0)).abs() <= 0.5,
            "centred on the circle the row centres: ring mid {ring_mid}, row {row:?}"
        );
    }

    #[test]
    fn radio_button_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = radio_button("Dark", true).theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn radio_group_creates_view() {
        let sel = Signal::new(0usize);
        let view = radio_group(&["A", "B", "C"], &sel).build();
        let _ = view.id();
    }

    #[test]
    fn radio_group_selected_index() {
        let sel1 = Signal::new(1usize);
        let sel2 = Signal::new(2usize);
        let _ = radio_group(&["A", "B", "C"], &sel1).build();
        let _ = radio_group(&["A", "B", "C"], &sel2).build();
    }

    #[test]
    fn radio_group_horizontal() {
        let sel = Signal::new(0usize);
        let view = radio_group(&["X", "Y", "Z"], &sel).horizontal().build();
        let _ = view.id();
    }

    #[test]
    fn radio_group_on_change_reports_the_index_after_the_signal_is_written() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let sel = Signal::new(0usize);
        let seen: Rc<RefCell<Vec<usize>>> = Rc::new(RefCell::new(Vec::new()));

        let view = radio_group(&["A", "B", "C"], &sel)
            .on_change({
                let seen = seen.clone();
                let sel = sel.clone();
                // Reading the signal here proves the write lands first.
                move |i| seen.borrow_mut().push(i + sel.get_untracked())
            })
            .build();

        let second = view.child_views()[1].id();
        let mut tree = lumina::ViewTree::new(view).expect("tree builds");
        tree.dispatch_click(second);

        assert_eq!(sel.get_untracked(), 1);
        assert_eq!(*seen.borrow(), vec![2]);
    }

    #[test]
    fn radio_group_disabled_reports_nothing() {
        use std::cell::Cell;
        use std::rc::Rc;

        let sel = Signal::new(0usize);
        let calls = Rc::new(Cell::new(0));
        let view = radio_group(&["A", "B"], &sel)
            .disabled(true)
            .on_change({
                let calls = calls.clone();
                move |_| calls.set(calls.get() + 1)
            })
            .build();

        let second = view.child_views()[1].id();
        let mut tree = lumina::ViewTree::new(view).expect("tree builds");
        tree.dispatch_click(second);

        assert_eq!(sel.get_untracked(), 0);
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn radio_group_dark_theme() {
        let dark = ObsidianTheme::new();
        let sel = Signal::new(0usize);
        let view = radio_group(&["A", "B"], &sel).theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn radio_theme_colors_differ() {
        let frosted = crate::theme::FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = RadioThemeColors::from_theme(&frosted);
        let dark = RadioThemeColors::from_theme(&obsidian);

        // Light unchecked border should differ from dark unchecked border
        let light_lum = 0.2126 * light.unchecked_border.linear_r()
            + 0.7152 * light.unchecked_border.linear_g()
            + 0.0722 * light.unchecked_border.linear_b();
        let dark_lum = 0.2126 * dark.unchecked_border.linear_r()
            + 0.7152 * dark.unchecked_border.linear_g()
            + 0.0722 * dark.unchecked_border.linear_b();
        assert!(
            (light_lum - dark_lum).abs() > 0.01,
            "Light and dark border colors should differ"
        );
    }

    #[test]
    fn radio_button_converts_to_view() {
        let _view: View = radio_button("Convert", true).into();
    }

    #[test]
    fn radio_group_converts_to_view() {
        let sel = Signal::new(0usize);
        let _view: View = radio_group(&["A", "B"], &sel).into();
    }

    #[test]
    fn radio_button_disabled_no_focus_ring() {
        let view = radio_button("No ring", false)
            .disabled(true)
            .focused(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn radio_button_with_dark_theme_scope() {
        let view = crate::theme::with_dark_theme(|| radio_button("Dark", false).build());
        let _ = view.id();
    }

    #[test]
    fn radio_group_disabled() {
        let sel = Signal::new(1usize);
        let view = radio_group(&["A", "B", "C"], &sel).disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn radio_button_theme_sets_font_family() {
        let frosted = crate::theme::FrostedTheme::new();
        let view = radio_button("Frosted", true).theme(&frosted).build();
        let _ = view.id();

        let obsidian = ObsidianTheme::new();
        let view = radio_button("Obsidian", false).theme(&obsidian).build();
        let _ = view.id();
    }

    #[test]
    fn selected_dot_is_centered_inside_bordered_circle() {
        use lumina::ViewTree;

        let view = radio_button("Centered", true).build();
        let circle_id = view.child_views()[0].id();
        let dot_id = view.child_views()[0].child_views()[0].id();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(200.0, 60.0).expect("layout");

        let circle = tree.get_bounds(circle_id).expect("circle bounds");
        let dot = tree.get_bounds(dot_id).expect("dot bounds");
        assert!(
            ((dot.x + dot.width / 2.0) - (circle.x + circle.width / 2.0)).abs() <= 0.5,
            "dot cx {} != circle cx {}",
            dot.x + dot.width / 2.0,
            circle.x + circle.width / 2.0
        );
        assert!(
            ((dot.y + dot.height / 2.0) - (circle.y + circle.height / 2.0)).abs() <= 0.5,
            "dot cy {} != circle cy {}",
            dot.y + dot.height / 2.0,
            circle.y + circle.height / 2.0
        );
    }

    #[test]
    fn radio_dot_and_ring_spring_on_selection_change() {
        use lumina::{InteractionContext, Transition, ViewTree};

        let mut ctx = InteractionContext::new();
        crate::run_post_build(&mut ctx);
        crate::reset_build_ids();

        let v_off = radio_button("Medium", false).build();
        let circle_key = v_off.child_views()[0]
            .get_key()
            .expect("circle key")
            .to_string();
        let dot_key = v_off.child_views()[0].child_views()[0]
            .get_key()
            .expect("dot key")
            .to_string();
        let mut tree = ViewTree::new(v_off).expect("tree");
        crate::run_post_build(&mut ctx);
        ctx.init_animations_from_tree(&tree, Transition::SMOOTH);
        ctx.settle_animations();
        assert_eq!(
            ctx.get_animation(&circle_key)
                .unwrap()
                .selected()
                .position(),
            0.0
        );
        assert_eq!(
            ctx.get_animation(&dot_key).unwrap().selected().position(),
            0.0
        );

        crate::reset_build_ids();
        tree.set_root(radio_button("Medium", true).build())
            .expect("rebuild");
        crate::run_post_build(&mut ctx);
        ctx.update_animations(1.0 / 60.0);
        let circle_mid = ctx
            .get_animation(&circle_key)
            .unwrap()
            .selected()
            .position();
        let dot_mid = ctx.get_animation(&dot_key).unwrap().selected().position();
        assert!(
            circle_mid > 0.0 && circle_mid < 1.0,
            "radio ring border must spring mid-flight, got {circle_mid}"
        );
        assert!(
            dot_mid > 0.0 && dot_mid < 1.0,
            "radio dot must spring mid-flight, got {dot_mid}"
        );
    }

    #[test]
    fn checked_background_populates_selected_circle_fill() {
        use crate::theme::{AdwaitaTheme, adwaita_palette};
        let adwaita = AdwaitaTheme::new();
        let view = radio_button("GNOME", true).theme(&adwaita).build();
        let circle = &view.child_views()[0];
        let sel = circle
            .interactive_styles()
            .and_then(|s| s.selected())
            .expect("adwaita radio circle carries selected_style");
        assert_eq!(sel.background, Some(adwaita_palette::ACCENT));
        assert_eq!(sel.border_color, Some(adwaita_palette::ACCENT));
    }

    #[test]
    fn radio_group_and_button_support_explicit_a11y_labels() {
        let sel = Signal::new(0usize);
        let default_group = radio_group(&["A", "B"], &sel).build();
        assert_eq!(default_group.a11y().role, Role::Group);
        assert_eq!(default_group.a11y().label.as_deref(), Some("radio group"));

        let named_group = radio_group(&["A", "B"], &sel).label("Units").build();
        assert_eq!(named_group.a11y().role, Role::Group);
        assert_eq!(named_group.a11y().label.as_deref(), Some("Units"));

        let captionless = radio_button("", true).a11y_label("Nanometers").build();
        assert_eq!(captionless.a11y().role, Role::RadioButton);
        assert_eq!(captionless.a11y().label.as_deref(), Some("Nanometers"));
        assert_eq!(
            captionless.child_views().len(),
            1,
            "captionless radio button omits empty label child"
        );
    }
}
