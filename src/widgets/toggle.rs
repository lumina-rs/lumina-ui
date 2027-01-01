//! View-based toggle/switch widget for boolean values.
//!
//! Provides a `toggle()` function that returns a pill-shaped switch with
//! an animated knob, proper accessibility, and interactive states.
//!
//! The toggle takes a `Signal<bool>` and handles click events internally,
//! toggling the signal when the user clicks either the track or the label.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::toggle;
//! use lumina::Signal;
//!
//! let dark_mode = Signal::new(false);
//!
//! let view = toggle(&dark_mode, "Dark mode").build();
//! ```
//!
//! # Animation
//!
//! The knob is a keyed child whose `selected_style` is the "on" position, so
//! it springs between the two with the theme's motion profile. `build()`
//! registers the selection sync and the app runner applies it after every
//! rebuild. A host that drives a renderer by hand syncs it itself:
//!
//! ```ignore
//! use lumina_ui::widgets::toggle_knob_key;
//!
//! renderer.interaction_state_mut().set_selected(
//!     toggle_knob_key("Dark mode"),
//!     dark_mode.get(),
//! );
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

/// Snapshot of theme data extracted for toggle rendering.
#[derive(Debug, Clone)]
struct ToggleThemeColors {
    // Track colors
    on_color: Color,
    off_color: Color,
    off_gloss: Option<Gloss>,
    on_gloss: Option<Gloss>,

    // Knob
    knob_color: Color,
    on_knob_color: Option<Color>,
    knob_gloss: Option<Gloss>,
    knob_shadow_softness: f32,
    knob_shadow_color: Color,
    knob_shadow_offset: [f32; 2],
    knob_radius: Option<f32>,

    // Track shape
    track_radius: Option<f32>,
    track_border_width: f32,
    off_border_color: Option<Color>,
    on_border_color: Option<Color>,

    // Label
    text_primary: Color,
    text_disabled: Color,

    // Dimensions from theme
    track_width: f32,
    track_height: f32,
    knob_width: f32,
    knob_height: f32,
    knob_inset: f32,
    label_gap: f32,
    sizes: ControlSizeSet,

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

impl ToggleThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.toggle().debug_validate();
        let colors = theme.colors();
        let tg = theme.toggle();
        let focus = theme.focus_ring();
        let density = theme.density();

        let on_color = tg.on_color.unwrap_or(colors.primary);
        let off_color = tg.off_color.unwrap_or(colors.border);

        Self {
            on_color,
            off_color,
            off_gloss: tg.off_gloss.clone(),
            on_gloss: tg.on_gloss.clone(),
            knob_color: tg.knob_color.unwrap_or(Color::WHITE),
            on_knob_color: tg.on_knob_color,
            knob_gloss: tg.knob_gloss.clone(),
            knob_shadow_softness: tg.knob_shadow_softness,
            knob_shadow_color: tg.knob_shadow_color,
            knob_shadow_offset: tg.knob_shadow_offset,
            knob_radius: tg.knob_radius,
            track_radius: tg.track_radius,
            track_border_width: tg.track_border_width,
            off_border_color: tg.off_border_color,
            on_border_color: tg.on_border_color,
            text_primary: colors.text,
            text_disabled: colors.text_secondary,
            track_width: tg.track_width,
            track_height: tg.track_height,
            knob_width: tg.knob_width,
            knob_height: tg.knob_height,
            knob_inset: tg.knob_inset,
            label_gap: tg.label_gap,
            sizes: ControlSizeSet::from_theme(theme, tg.text),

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
// Toggle Builder
// =============================================================================

/// A toggle/switch builder that creates a `View` when finalized.
///
/// Use `toggle(enabled, label)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct Toggle {
    enabled: Signal<bool>,
    label: String,
    a11y_label: Option<String>,
    disabled: bool,
    focused: bool,
    size: Option<ControlSize>,
    colors: Option<ToggleThemeColors>,
    on_change: Option<Rc<dyn Fn(bool)>>,
}

impl Toggle {
    fn new(enabled: Signal<bool>, label: impl Into<String>) -> Self {
        Self {
            enabled,
            label: label.into(),
            a11y_label: None,
            disabled: false,
            focused: false,
            size: None,
            colors: None,
            on_change: None,
        }
    }

    /// Sets an explicit accessibility label announced to screen readers
    /// without altering the visible inline caption.
    ///
    /// Use this when the visual caption lives in a separate column (for
    /// example, a settings row with `toggle(&sig, "").a11y_label("Dark mode")`).
    pub fn a11y_label(mut self, label: impl Into<String>) -> Self {
        self.a11y_label = Some(label.into());
        self
    }

    /// Overrides the ambient [`ControlSize`] for this toggle.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the theme for this toggle.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ToggleThemeColors::from_theme(theme));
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

    /// Runs `f` with the new state whenever the user flips the toggle.
    ///
    /// The bound signal is already updated when `f` runs. Programmatic writes
    /// to the signal do not call it — this reports user intent, not every
    /// value change.
    pub fn on_change<F: Fn(bool) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the toggle `View`.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| ToggleThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let density = tc.density_scale;
        let control_size = self.size.unwrap_or_else(current_control_size);
        let resolved = tc.sizes.get(control_size);
        let geom = resolved.metrics.geometry_scale;
        let enabled = self.enabled.get();

        // Track dimensions (scaled by control size and density)
        let tw = tc.track_width * geom * density;
        let th = tc.track_height * geom * density;
        let kw = tc.knob_width * geom * density;
        let kh = tc.knob_height * geom * density;
        let inset = tc.knob_inset * geom * density;
        let label_gap = resolved.metrics.resolve_padding(tc.label_gap, 4.0, density);

        // A disabled toggle is the enabled one at half strength. Scaling the
        // alpha, not setting it, keeps a translucent track translucent.
        let fade = |c: Color| {
            if self.disabled {
                c.with_alpha(c.alpha() * 0.5)
            } else {
                c
            }
        };
        let off_bg = fade(tc.off_color);
        let on_bg = fade(tc.on_color);

        // Knob animation: always positioned at "off" in base style.
        // selected_style translates it to "on" position.
        let delta_x = tw - kw - 2.0 * inset;

        // Knob color (dimmed when disabled)
        let knob_bg = if self.disabled {
            tc.knob_color.with_alpha(tc.knob_color.alpha() * 0.7)
        } else {
            tc.knob_color
        };

        // Build knob (absolute-positioned pill/oval inside track).
        // Absolute insets are measured from the track's padding box (inside
        // its border), so subtract `track_border_width` to keep `inset`
        // measured from the track's outer edge.
        let bw = tc.track_border_width;
        let knob_cr = tc.knob_radius.unwrap_or(kh / 2.0);
        let knob_top = (th - kh) / 2.0 - bw;
        let knob_left = inset - bw;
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
        let off_gloss = prep_gloss(tc.off_gloss.as_ref());
        let on_gloss = prep_gloss(tc.on_gloss.as_ref());
        let knob_gloss = tc.knob_gloss.as_ref().map(|g| {
            let g = g.scaled(density);
            if self.disabled {
                g.with_opacity(0.7)
            } else {
                g
            }
        });

        let mut knob_style = Style::new()
            .position(Position::Absolute)
            .size(kw, kh)
            .inset_inline_start(knob_left)
            .top(knob_top)
            .corner_radius(Radius::Px(knob_cr))
            .pointer_events(false);

        if let Some(gloss) = &knob_gloss {
            knob_style = gloss.apply(knob_style);
        } else {
            knob_style = knob_style.background(knob_bg);
            if tc.knob_shadow_softness > 0.0 {
                knob_style = knob_style.shadow(
                    tc.knob_shadow_softness,
                    tc.knob_shadow_color,
                    tc.knob_shadow_offset,
                );
            }
        }

        // Derive a stable, collision-free key for the animated knob.
        // Unlabelled toggles (`label == ""`, e.g. inspector rows with a
        // separate label column) key off their `SignalId` so collapsing or
        // reordering sibling sections never shifts their key; labelled toggles
        // keep `toggle_knob_key(label)` when unique in scope and disambiguate
        // duplicate labels with the signal id so two toggles can never
        // overwrite each other's post-build selected state.
        let sig_hint = format!("{:?}", self.enabled.id());
        let knob_key_str = if self.label.is_empty() {
            super::claim_scoped_key(&format!("__toggle_knob_sig_{sig_hint}"), None)
        } else {
            super::claim_scoped_key(&toggle_knob_key(&self.label), Some(&sig_hint))
        };

        let rtl_sign = crate::current_direction().trailing_sign();
        let mut knob_selected = StyleOverride::new().translation(delta_x * rtl_sign, 0.0);
        if let Some(on_knob) = tc.on_knob_color {
            let on_knob_bg = if self.disabled {
                on_knob.with_alpha(on_knob.alpha() * 0.7)
            } else {
                on_knob
            };
            knob_selected = knob_selected.background(on_knob_bg);
        }

        let knob = View::new()
            .key(knob_key_str.clone())
            .style(knob_style)
            .selected_style(knob_selected)
            .a11y_hidden(true);

        // Build track: base style is "off" and `selected_style` is "on", so
        // track fill and border spring in lockstep with the knob.
        let track_key = format!("{knob_key_str}__track");
        let track_cr = tc.track_radius.unwrap_or(th / 2.0);
        let mut track_style = Style::new()
            .size(tw, th)
            .flex_shrink(0.0)
            .corner_radius(Radius::Px(track_cr));
        track_style = match &off_gloss {
            Some(gloss) => gloss.apply(track_style),
            None => track_style.background(off_bg),
        };
        let mut track_selected = StyleOverride::new();
        track_selected = match &on_gloss {
            Some(gloss) => gloss.apply_override(track_selected),
            None => track_selected.background(on_bg),
        };

        if tc.track_border_width > 0.0 {
            let off_border = fade(tc.off_border_color.unwrap_or(Color::TRANSPARENT));
            let on_border = fade(tc.on_border_color.unwrap_or(Color::TRANSPARENT));
            track_style = track_style.border(tc.track_border_width, off_border);
            track_selected = track_selected.border_color(on_border);
        }

        let mut track = View::new()
            .key(track_key.clone())
            .style(track_style)
            .selected_style(track_selected)
            .child(knob);

        // One flip closure shared by the track and the label row, so both
        // targets write the signal and notify `on_change` identically.
        let flip: Rc<dyn Fn()> = {
            let sig = self.enabled.clone();
            let on_change = self.on_change.clone();
            Rc::new(move || {
                let next = !sig.get_untracked();
                sig.set(next);
                if let Some(cb) = &on_change {
                    cb(next);
                }
            })
        };

        // Hover/pressed interactive styles + click on track (only if not disabled).
        // Hover uses a relative brightness shift rather than an absolute fill so
        // clicking while hovered still lets the off ↔ on color spring through.
        if !self.disabled {
            let hover_delta = if off_gloss.is_some() || on_gloss.is_some() {
                0.06
            } else if tc.off_color.luminance() > 0.25 {
                -0.08
            } else {
                0.08
            };
            let hover_override = StyleOverride::new().brightness(hover_delta);
            let (t, pressed_override) = tc.interaction_feedback.apply_to(
                track,
                StyleOverride::new(),
                tc.text_primary,
                Some(0.92),
            );
            track = pointer_with_row(t, hover_override, pressed_override);
        }

        let has_visible_label = !self.label.is_empty();

        // Container row
        // The drawn control is smaller than a finger. The row is the target,
        // so the floor goes here rather than on the control, which keeps the
        // drawn size the theme asked for.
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
            track = focus_with_row(
                track,
                tc.focus_style,
                tc.focus_width,
                tc.focus_color,
                tc.focus_offset,
                self.focused,
            );
        }

        let mut children = Vec::with_capacity(if has_visible_label { 2 } else { 1 });
        children.push(track);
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

        let mut container = View::new()
            .style(row_style)
            .interaction_group()
            .children(children)
            .role(Role::Switch)
            .label(accessible_name)
            .a11y_checked(enabled)
            .a11y_disabled(self.disabled);

        // A click on the track or the label reaches the row, and the track
        // depresses with it.
        if !self.disabled {
            container = container.on_click(move || flip());
        }

        // Register animation sync so the runner handles knob position and track
        // fill/border together — users never need to call set_selected() manually.
        let knob_key = knob_key_str;
        let sig = self.enabled.clone();
        crate::register_post_build(move |ctx| {
            let on = sig.get_untracked();
            ctx.set_selected(knob_key.clone(), on);
            ctx.set_selected(track_key.clone(), on);
        });

        container
    }
}

impl From<Toggle> for View {
    fn from(toggle: Toggle) -> Self {
        toggle.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a toggle/switch bound to the given signal.
///
/// The toggle handles click events internally, toggling the signal value
/// when the user clicks the track, knob, or label.
///
/// Returns a `Toggle` builder that can be configured and converted to a `View`.
///
/// # Animation
///
/// The toggle automatically registers its knob animation state during
/// `build()`. When using the app runner, knob position is synced each
/// frame — no manual `set_selected()` calls are needed.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::toggle;
/// use lumina::Signal;
///
/// let dark_mode = Signal::new(false);
///
/// let view = toggle(&dark_mode, "Dark mode").build();
/// ```
pub fn toggle(enabled: &Signal<bool>, label: impl Into<String>) -> Toggle {
    Toggle::new(enabled.clone(), label)
}

/// Returns the stable key used for a toggle's knob animation.
///
/// Pass this key to `InteractionContext::set_selected()` to sync the
/// knob's animated position with the toggle's enabled state.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::toggle_knob_key;
///
/// renderer.interaction_state_mut().set_selected(
///     toggle_knob_key("Wi-Fi"),
///     wifi_enabled,
/// );
/// ```
pub fn toggle_knob_key(label: &str) -> String {
    format!("__toggle_knob_{label}")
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

    /// The track has hover and pressed styles and no click handler of its
    /// own; a click on it reaches the row, which flips the switch once.
    #[test]
    fn a_click_on_the_track_flips_the_toggle() {
        use crate::widgets::pointer_test_support::{click_center, laid_out};

        let sig = Signal::new(false);
        let mut tree = laid_out(toggle(&sig, "Wi-Fi").build(), 300.0, 100.0);
        let (knob, _) = tree.view_by_key(&toggle_knob_key("Wi-Fi")).expect("knob");
        let track = tree.find_parent(knob).expect("the track");

        click_center(&mut tree, track);

        assert!(sig.get_untracked());
    }

    #[test]
    fn toggle_creates_view() {
        let sig = Signal::new(false);
        let view = toggle(&sig, "Test").build();
        let _ = view.id();
    }

    #[test]
    fn toggle_enabled_state() {
        let on = Signal::new(true);
        let off = Signal::new(false);
        let _ = toggle(&on, "Enabled").build();
        let _ = toggle(&off, "Disabled state").build();
    }

    #[test]
    fn toggle_disabled() {
        let sig = Signal::new(false);
        let view = toggle(&sig, "Disabled").disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn the_row_hovers_and_presses_the_track() {
        let sig = Signal::new(true);
        assert_the_row_hovers_and_presses_the_part(|| toggle(&sig, "Wi-Fi").build());
    }

    #[test]
    fn tab_onto_a_toggle_rings_its_track() {
        let sig = Signal::new(true);
        assert_tab_draws_the_static_ring(
            toggle(&sig, "Focused").build(),
            toggle(&sig, "Focused").focused(true).build(),
        );
    }

    /// The ring is the track's own outline, so it sits on the track wherever
    /// the row's minimum target centres it.
    #[test]
    fn toggle_focused() {
        let sig = Signal::new(true);
        let (row, ring) = focus_ring(toggle(&sig, "Focused").focused(true).build());
        assert!(ring.size[0] > ring.size[1], "the ring is on the wide track");
        assert!(ring.size[0] < row.width, "and not on the row");
        let ring_mid = ring.position[1] + ring.size[1] / 2.0;
        assert!(
            (ring_mid - (row.y + row.height / 2.0)).abs() <= 0.5,
            "centred on the track the row centres: ring mid {ring_mid}, row {row:?}"
        );
    }

    /// A disabled toggle is the enabled one at half strength, its knob at
    /// 70%, in every theme: a translucent track stays as translucent as the
    /// theme made it, so a disabled toggle never reads darker than an
    /// enabled one.
    #[test]
    fn disabled_fades_the_enabled_paint_in_every_theme() {
        let paint = |theme: &dyn Theme, on: bool, disabled: bool| {
            crate::reset_build_ids();
            let label = "Wi-Fi";
            let view = toggle(&Signal::new(on), label)
                .theme(theme)
                .disabled(disabled)
                .build();
            let mut tree = lumina::ViewTree::new(view).expect("tree");
            tree.compute_layout(400.0, 200.0).expect("layout");
            let knob = tree
                .find_view_by_key(&toggle_knob_key(label))
                .expect("knob");
            let track = tree.find_parent(knob).expect("track");
            let track = tree.get_style(track).expect("track style").clone();
            let knob = tree.get_style(knob).expect("knob style").background;
            (track.background, track.border_edges()[0], knob)
        };
        for (name, theme) in crate::theme::every_theme() {
            for on in [true, false] {
                let (fill, border, knob) = paint(&*theme, on, false);
                let (dim_fill, dim_border, dim_knob) = paint(&*theme, on, true);
                assert_eq!(
                    dim_fill,
                    fill.with_alpha(fill.alpha() * 0.5),
                    "{name}, on {on}: track"
                );
                assert_eq!(
                    dim_border,
                    border.map(|(w, c)| (w, c.with_alpha(c.alpha() * 0.5))),
                    "{name}, on {on}: border"
                );
                assert_eq!(
                    dim_knob,
                    knob.with_alpha(knob.alpha() * 0.7),
                    "{name}, on {on}: knob"
                );
            }
        }
    }

    #[test]
    fn toggle_disabled_no_focus_ring() {
        let sig = Signal::new(false);
        let view = toggle(&sig, "No ring").disabled(true).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn toggle_dark_theme() {
        let dark = ObsidianTheme::new();
        let sig = Signal::new(true);
        let view = toggle(&sig, "Dark").theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn toggle_with_dark_theme_scope() {
        let sig = Signal::new(false);
        let view = crate::theme::with_dark_theme(|| toggle(&sig, "Dark").build());
        let _ = view.id();
    }

    #[test]
    fn toggle_on_change_reports_the_new_state_after_the_signal_is_written() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let sig = Signal::new(false);
        let seen: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));

        let view = toggle(&sig, "Wi-Fi")
            .on_change({
                let seen = seen.clone();
                let sig = sig.clone();
                // Reading the signal here proves the write lands first.
                move |v| seen.borrow_mut().push(v && sig.get_untracked())
            })
            .build();

        let id = view.id();
        let mut tree = lumina::ViewTree::new(view).expect("tree builds");
        tree.dispatch_click(id);

        assert!(sig.get_untracked(), "the click flips the bound signal");
        assert_eq!(*seen.borrow(), vec![true]);
    }

    #[test]
    fn toggle_without_on_change_still_flips() {
        let sig = Signal::new(true);
        let view = toggle(&sig, "Wi-Fi").build();
        let id = view.id();
        let mut tree = lumina::ViewTree::new(view).expect("tree builds");
        tree.dispatch_click(id);
        assert!(!sig.get_untracked());
    }

    #[test]
    fn toggle_disabled_reports_nothing() {
        use std::cell::Cell;
        use std::rc::Rc;

        let sig = Signal::new(false);
        let calls = Rc::new(Cell::new(0));
        let view = toggle(&sig, "Wi-Fi")
            .disabled(true)
            .on_change({
                let calls = calls.clone();
                move |_| calls.set(calls.get() + 1)
            })
            .build();

        let id = view.id();
        let mut tree = lumina::ViewTree::new(view).expect("tree builds");
        tree.dispatch_click(id);

        assert!(!sig.get_untracked());
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn toggle_converts_to_view() {
        let sig = Signal::new(true);
        let _view: View = toggle(&sig, "Convert").into();
    }

    #[test]
    fn toggle_theme_colors_differ() {
        let frosted = crate::theme::FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = ToggleThemeColors::from_theme(&frosted);
        let dark = ToggleThemeColors::from_theme(&obsidian);

        // Light text should be darker (lower luminance) than dark theme text (which is bright)
        let light_lum = 0.2126 * light.text_primary.linear_r()
            + 0.7152 * light.text_primary.linear_g()
            + 0.0722 * light.text_primary.linear_b();
        let dark_lum = 0.2126 * dark.text_primary.linear_r()
            + 0.7152 * dark.text_primary.linear_g()
            + 0.0722 * dark.text_primary.linear_b();
        assert!(
            light_lum < dark_lum,
            "Light theme text should be darker than dark theme text"
        );
    }

    #[test]
    fn toggle_knob_key_stable() {
        let key1 = toggle_knob_key("Wi-Fi");
        let key2 = toggle_knob_key("Wi-Fi");
        assert_eq!(key1, key2, "Same label should produce same key");

        let key3 = toggle_knob_key("Dark Mode");
        assert_ne!(key1, key3, "Different labels should produce different keys");
    }

    /// Multiple unlabelled toggles (e.g. inspector rows where the label sits
    /// beside the switch) must each animate independently instead of sharing
    /// `__toggle_knob_` and letting the last toggle overwrite every earlier
    /// knob's position.
    #[test]
    fn unlabelled_and_duplicate_labelled_toggles_animate_independently() {
        use lumina::InteractionContext;

        let mut ctx = InteractionContext::new();
        crate::run_post_build(&mut ctx);
        crate::reset_build_ids();

        let dark = Signal::new(false);
        let auto_harm = Signal::new(true);
        let dup_a = Signal::new(false);
        let dup_b = Signal::new(true);

        let v_dark = toggle(&dark, "").build();
        let v_harm = toggle(&auto_harm, "").build();
        let v_dup_a = toggle(&dup_a, "Enabled").build();
        let v_dup_b = toggle(&dup_b, "Enabled").build();

        let knob_key = |v: &View| -> String {
            v.child_views()[0].child_views()[0]
                .get_key()
                .expect("knob key")
                .to_string()
        };
        let k_dark = knob_key(&v_dark);
        let k_harm = knob_key(&v_harm);
        let k_dup_a = knob_key(&v_dup_a);
        let k_dup_b = knob_key(&v_dup_b);

        assert_ne!(
            k_dark, k_harm,
            "unlabelled toggles must get distinct knob keys"
        );
        assert_ne!(
            k_dup_a, k_dup_b,
            "duplicate labels must get distinct knob keys"
        );

        crate::run_post_build(&mut ctx);
        assert!(!ctx.is_selected(&k_dark), "dark starts off");
        assert!(ctx.is_selected(&k_harm), "auto_harm starts on");
        assert!(!ctx.is_selected(&k_dup_a), "first Enabled starts off");
        assert!(ctx.is_selected(&k_dup_b), "second Enabled starts on");

        // Flip dark on and rebuild without auto_harm (simulating a collapsed section):
        // dark's key must stay identical and its knob must become selected.
        dark.set(true);
        crate::reset_build_ids();
        let v_dark_after = toggle(&dark, "").build();
        assert_eq!(knob_key(&v_dark_after), k_dark);
        crate::run_post_build(&mut ctx);
        assert!(ctx.is_selected(&k_dark), "dark knob flips to on");
        assert!(ctx.is_selected(&k_harm), "auto_harm stays on");
    }

    #[test]
    fn track_selected_spring_tracks_knob_and_hover_uses_relative_brightness() {
        use lumina::{InteractionContext, Transition, ViewTree};

        let mut ctx = InteractionContext::new();
        crate::run_post_build(&mut ctx);
        crate::reset_build_ids();

        let on = Signal::new(false);
        let view = toggle(&on, "Wi-Fi").build();
        let track_key = view.child_views()[0]
            .get_key()
            .expect("track key")
            .to_string();
        let hover = view.child_views()[0]
            .interactive_styles()
            .expect("interactive track")
            .hover()
            .expect("hover style");
        assert!(
            hover.background.is_none() && hover.brightness.is_some(),
            "hover must use relative brightness so clicking while hovered does not snap track fill"
        );

        let mut tree = ViewTree::new(view).expect("tree");
        crate::run_post_build(&mut ctx);
        ctx.init_animations_from_tree(&tree, Transition::SMOOTH);
        ctx.settle_animations();
        assert_eq!(
            ctx.get_animation(&track_key).unwrap().selected().position(),
            0.0
        );

        on.set(true);
        crate::reset_build_ids();
        tree.set_root(toggle(&on, "Wi-Fi").build())
            .expect("rebuild");
        crate::run_post_build(&mut ctx);
        ctx.update_animations(1.0 / 60.0);
        let mid = ctx.get_animation(&track_key).unwrap().selected().position();
        assert!(
            mid > 0.0 && mid < 1.0,
            "track selected spring must animate mid-flight, got {mid}"
        );
    }

    #[test]
    fn on_knob_color_applies_to_selected_style() {
        let on = Signal::new(false);
        let theme = crate::theme::EmberTheme::new();
        let view = toggle(&on, "Mode").theme(&theme).build();
        let knob = &view.child_views()[0].child_views()[0];
        let sel = knob
            .interactive_styles()
            .expect("knob interactive styles")
            .selected()
            .expect("knob selected style");
        assert_eq!(
            sel.background,
            theme.toggle().on_knob_color,
            "Ember's on_knob_color should override knob background when toggled on"
        );
    }

    #[test]
    fn toggle_a11y_label_names_captionless_switch_without_empty_text_child() {
        let on = Signal::new(true);
        let inline = toggle(&on, "Dark mode").build();
        assert_eq!(inline.a11y().role, Role::Switch);
        assert_eq!(inline.a11y().label.as_deref(), Some("Dark mode"));
        assert_eq!(inline.child_views().len(), 2);

        let captionless = toggle(&on, "").a11y_label("Dark mode").build();
        assert_eq!(captionless.a11y().role, Role::Switch);
        assert_eq!(captionless.a11y().label.as_deref(), Some("Dark mode"));
        assert_eq!(
            captionless.child_views().len(),
            1,
            "captionless toggle omits empty label child"
        );
    }
}
