//! Segmented control: a compact track of mutually exclusive options.
//!
//! Provides [`segmented_control`] for [`Signal<usize>`]-backed state,
//! [`segmented_control_controlled`] for derived/external selection (including
//! `None` when no preset matches), and [`segmented_control_static`] for visual
//! tests and previews.
//!
//! # Example
//!
//! ```ignore
//! use lumina::Signal;
//! use lumina_ui::widgets::{ControlSize, segmented_control};
//!
//! let active = Signal::new(0usize);
//! let view = segmented_control(&["Desktop", "Wide", "Mobile"], &active)
//!     .size(ControlSize::Small)
//!     .full_width(true)
//!     .build();
//! ```

use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, FontWeight, JustifyContent, Key, KeyEvent, Radius,
    Role, Signal, Space, Style, StyleOverride, View,
};

use crate::theme::{
    ControlShape, FocusIndicatorStyle, InteractionFeedback, StyledText, TextMetrics, TextTier,
    Theme, ThemeContext,
};
use crate::widgets::ControlSize;

// =============================================================================
// Theme Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct SegmentedThemeColors {
    track_bg: Color,
    track_border: Color,
    active_bg: Color,
    active_border: Color,
    active_text: Color,
    inactive_text: Color,
    disabled_text: Color,
    hover_bg: Color,
    press_bg: Color,

    height: f32,
    padding_h: f32,
    border_width: f32,
    font: TextMetrics,
    small_font: TextMetrics,
    font_family: String,

    control_shape: ControlShape,
    interaction_feedback: InteractionFeedback,
    density_scale: f32,

    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl SegmentedThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let button = theme.button();
        let focus = theme.focus_ring();
        let density = theme.density();

        Self {
            track_bg: colors.background,
            track_border: colors.border,
            active_bg: colors.selection,
            active_border: colors.primary.with_alpha(0.55),
            active_text: colors.text,
            inactive_text: colors.text_secondary,
            disabled_text: colors.text_tertiary,
            hover_bg: colors.hover_overlay,
            press_bg: colors.press_overlay,

            height: button.height,
            padding_h: button.padding_horizontal,
            border_width: button.border_width,
            font: theme.text_style(button.text),
            small_font: theme.text_style(TextTier::Caption),
            font_family: theme.font_family().to_string(),

            control_shape: theme.control_shape(),
            interaction_feedback: theme.interaction_feedback(),
            density_scale: density.scale,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
        }
    }
}

// =============================================================================
// Builder
// =============================================================================

/// A segmented control builder that produces a [`View`] when finalized.
///
/// Construct with [`segmented_control`], [`segmented_control_controlled`], or
/// [`segmented_control_static`].
pub struct SegmentedControl {
    options: Vec<String>,
    selected_signal: Option<Signal<usize>>,
    selected: Option<usize>,
    size: ControlSize,
    full_width: bool,
    disabled: bool,
    label: String,
    key: Option<String>,
    colors: Option<SegmentedThemeColors>,
    on_change: Option<Rc<dyn Fn(usize)>>,
}

impl SegmentedControl {
    fn new<S: AsRef<str>>(options: &[S], selected: Option<usize>) -> Self {
        Self {
            options: options.iter().map(|s| s.as_ref().to_string()).collect(),
            selected_signal: None,
            selected,
            size: ControlSize::Regular,
            full_width: false,
            disabled: false,
            label: "Segmented control".to_string(),
            key: None,
            colors: None,
            on_change: None,
        }
    }

    /// Sets a stable key prefix for the track and its segments.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the control size tier ([`ControlSize::Regular`] or [`ControlSize::Small`]).
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Stretches the track to 100% width with equal-width segments.
    pub fn full_width(mut self, full: bool) -> Self {
        self.full_width = full;
        self
    }

    /// Sets the disabled state for all segments.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the accessible group label announced for the control.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets the theme for this control.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(SegmentedThemeColors::from_theme(theme));
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = Some(SegmentedThemeColors::from_theme(
            &*ThemeContext::current_dark(),
        ));
        self
    }

    /// Registers a callback invoked with the chosen segment index.
    pub fn on_change<F: Fn(usize) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the segmented control [`View`].
    pub fn build(mut self) -> View {
        let tc = self
            .colors
            .take()
            .unwrap_or_else(|| SegmentedThemeColors::from_theme(&*ThemeContext::current_theme()));
        let density = tc.density_scale;

        let (height, pad_h, font) = match self.size {
            ControlSize::Regular => (
                tc.height * density,
                (tc.padding_h * 0.75).round().max(8.0) * density,
                tc.font,
            ),
            ControlSize::Small => (
                (tc.height * 0.78).round().max(tc.small_font.size + 10.0) * density,
                (tc.padding_h * 0.55).round().max(6.0) * density,
                tc.small_font,
            ),
        };

        let track_pad = (2.0 * density).round();
        let track_radius = match tc.control_shape {
            ControlShape::Rounded { radius } | ControlShape::Squircle { radius } => radius,
            ControlShape::Pill => height * 0.5,
            ControlShape::Sharp => 0.0,
        };
        let item_radius = match tc.control_shape {
            ControlShape::Rounded { radius } | ControlShape::Squircle { radius } => {
                (radius - track_pad).max(2.0)
            }
            ControlShape::Pill => ((height - track_pad * 2.0) * 0.5).max(0.0),
            ControlShape::Sharp => 0.0,
        };

        let active_idx = self
            .selected_signal
            .as_ref()
            .map(|sig| sig.get())
            .or(self.selected)
            .filter(|&i| i < self.options.len());

        let count = self.options.len();
        let mut children = Vec::with_capacity(count);

        for (i, opt_label) in self.options.iter().enumerate() {
            let is_active = active_idx == Some(i);
            let is_tab_stop = match active_idx {
                Some(idx) => idx == i,
                None => i == 0,
            };

            let (bg, border_w, border_col, fg) = if self.disabled {
                let bg = if is_active {
                    tc.active_bg.with_alpha(tc.active_bg.a * 0.5)
                } else {
                    Color::TRANSPARENT
                };
                (bg, 0.0, Color::TRANSPARENT, tc.disabled_text)
            } else if is_active {
                (
                    tc.active_bg,
                    tc.border_width,
                    tc.active_border,
                    tc.active_text,
                )
            } else {
                (
                    Color::TRANSPARENT,
                    0.0,
                    Color::TRANSPARENT,
                    tc.inactive_text,
                )
            };

            let mut seg_style = Style::new()
                .height_percent(100.0)
                .padding_vh(Space::Px(0.0), Space::Px(pad_h))
                .row()
                .align(AlignItems::Center)
                .justify(JustifyContent::Center)
                .background(bg)
                .border(border_w, border_col)
                .corner_radius(Radius::Px(item_radius))
                .overflow(lumina::Overflow::Hidden);

            if self.full_width {
                seg_style = seg_style.flex_grow(1.0).min_width(0.0);
            } else {
                seg_style = seg_style.flex_shrink(0.0);
            }

            if !self.disabled {
                seg_style = seg_style.cursor(CursorStyle::Pointer);
            }

            let mut text_view = View::new()
                .text(opt_label)
                .truncate()
                .typography(font)
                .font_family(&tc.font_family)
                .text_color(fg)
                .style(Style::new().pointer_events(false));
            if is_active {
                text_view = text_view.text_weight(FontWeight::SemiBold);
            }

            let mut seg = View::new()
                .style(seg_style)
                .child(text_view)
                .role(Role::RadioButton)
                .label(opt_label)
                .a11y_checked(is_active)
                .a11y_disabled(self.disabled);

            if let Some(ref prefix) = self.key {
                seg = seg.key(format!("{prefix}-{i}"));
            }

            if !self.disabled {
                let hover_bg = if is_active { tc.active_bg } else { tc.hover_bg };
                let mut pressed = StyleOverride::new().background(tc.press_bg);
                if let InteractionFeedback::Scale { factor } = tc.interaction_feedback {
                    pressed = pressed.scale(factor);
                }
                seg = seg
                    .hover_style(StyleOverride::new().background(hover_bg))
                    .pressed_style(pressed)
                    .focusable(true)
                    .tab_index(if is_tab_stop { 0 } else { -1 });

                if let FocusIndicatorStyle::Ring = tc.focus_style {
                    seg = seg.focused_style(
                        StyleOverride::new()
                            .outline(tc.focus_width, tc.focus_color)
                            .outline_offset(tc.focus_offset),
                    );
                }

                let sig = self.selected_signal.clone();
                let cb = self.on_change.clone();
                seg = seg.on_click(move || {
                    if let Some(ref s) = sig {
                        s.set(i);
                    }
                    if let Some(ref f) = cb {
                        f(i);
                    }
                });

                if count > 1 && (self.selected_signal.is_some() || self.on_change.is_some()) {
                    let sig = self.selected_signal.clone();
                    let cb = self.on_change.clone();
                    seg = seg.on_key_down(move |event: &KeyEvent| {
                        let KeyEvent::Down { key, .. } = event else {
                            return EventResult::Propagate;
                        };
                        let current = sig
                            .as_ref()
                            .map(|s| s.get_untracked().min(count - 1))
                            .unwrap_or(i);
                        let target = match key {
                            Key::Left => (current + count - 1) % count,
                            Key::Right => (current + 1) % count,
                            Key::Home => 0,
                            Key::End => count - 1,
                            _ => return EventResult::Propagate,
                        };
                        if target != current {
                            if let Some(ref s) = sig {
                                s.set(target);
                            }
                            if let Some(ref f) = cb {
                                f(target);
                            }
                        }
                        EventResult::Consume
                    });
                }
            }

            children.push(seg);
        }

        let mut track_style = Style::new()
            .height(height)
            .row()
            .align(AlignItems::Center)
            .gap(Space::Px(track_pad))
            .padding(Space::Px(track_pad))
            .background(tc.track_bg)
            .border(tc.border_width, tc.track_border)
            .corner_radius(Radius::Px(track_radius))
            .flex_shrink(0.0);

        if self.full_width {
            track_style = track_style.width_percent(100.0);
        }

        let mut track = View::new()
            .style(track_style)
            .role(Role::Group)
            .label(&self.label)
            .children(children);

        if let Some(ref key) = self.key {
            track = track.key(key.clone());
        }

        track
    }
}

impl From<SegmentedControl> for View {
    fn from(control: SegmentedControl) -> Self {
        control.build()
    }
}

// =============================================================================
// Public Constructors
// =============================================================================

/// Creates a signal-backed segmented control.
pub fn segmented_control<S: AsRef<str>>(
    options: &[S],
    selected: &Signal<usize>,
) -> SegmentedControl {
    let mut ctrl = SegmentedControl::new(options, None);
    ctrl.selected_signal = Some(selected.clone());
    ctrl
}

/// Creates a controlled segmented control with an explicit `Option<usize>`
/// active index (`None` highlights no segment) and change callback.
pub fn segmented_control_controlled<S: AsRef<str>, F: Fn(usize) + 'static>(
    options: &[S],
    selected: Option<usize>,
    on_change: F,
) -> SegmentedControl {
    let mut ctrl = SegmentedControl::new(options, selected);
    ctrl.on_change = Some(Rc::new(on_change));
    ctrl
}

/// Creates a static segmented control for visual tests and previews.
pub fn segmented_control_static<S: AsRef<str>>(
    options: &[S],
    selected: Option<usize>,
) -> SegmentedControl {
    SegmentedControl::new(options, selected)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::theme::{FrostedTheme, ObsidianTheme};
    use crate::widgets::{button, number_input, text_input};
    use crate::{NumberInputState, TextFieldState};
    use lumina::ViewTree;
    use std::cell::Cell;

    #[test]
    fn small_size_matches_button_and_input_heights() {
        let theme = ObsidianTheme::new();
        let text_state = TextFieldState::new("");
        let num_state = NumberInputState::new(0.0);
        let seg = segmented_control_static(&["Desktop", "Wide", "Mobile"], Some(0))
            .size(ControlSize::Small)
            .theme(&theme)
            .build();
        let btn = button("Flip")
            .size(ControlSize::Small)
            .theme(&theme)
            .build();
        let ti = text_input(&text_state)
            .size(ControlSize::Small)
            .theme(&theme)
            .build();
        let ni = number_input(&num_state)
            .size(ControlSize::Small)
            .theme(&theme)
            .build();

        let height_of = |v: View| -> f32 {
            let mut tree = ViewTree::new(v).expect("tree");
            tree.compute_layout(300.0, 100.0).expect("layout");
            tree.get_bounds(tree.root().id()).expect("bounds").height
        };

        let seg_h = height_of(seg);
        assert_eq!(seg_h, height_of(btn));
        assert_eq!(seg_h, height_of(ti));
        assert_eq!(seg_h, height_of(ni));
    }

    #[test]
    fn signal_backed_control_updates_on_click_and_arrows() {
        let selected = Signal::new(0usize);
        let last = Rc::new(Cell::new(None::<usize>));
        let last_cb = last.clone();

        let view = segmented_control(&["Desktop", "Wide", "Mobile"], &selected)
            .key("presets")
            .on_change(move |idx| last_cb.set(Some(idx)))
            .build();

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(300.0, 60.0).expect("layout");

        let seg1 = tree.find_view_by_key("presets-1").expect("seg 1");
        assert!(tree.dispatch_click(seg1));
        assert_eq!(selected.get_untracked(), 1);
        assert_eq!(last.get(), Some(1));

        // Rebuild at selected = 1 and step right with arrow key.
        let view2 = segmented_control(&["Desktop", "Wide", "Mobile"], &selected)
            .key("presets")
            .build();
        let mut tree2 = ViewTree::new(view2).expect("tree2");
        tree2.compute_layout(300.0, 60.0).expect("layout2");
        let seg1 = tree2.find_view_by_key("presets-1").expect("seg 1");
        assert!(tree2.dispatch_key(seg1, Key::Right));
        assert_eq!(selected.get_untracked(), 2);
    }

    #[test]
    fn controlled_none_selection_keeps_first_segment_focusable() {
        let picked = Rc::new(Cell::new(None::<usize>));
        let picked_cb = picked.clone();
        let view = segmented_control_controlled(&["All", "Per Edge"], None, move |idx| {
            picked_cb.set(Some(idx));
        })
        .key("mode")
        .full_width(true)
        .theme(&FrostedTheme::new())
        .build();

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(240.0, 50.0).expect("layout");
        let seg0 = tree.find_view_by_key("mode-0").expect("seg0");
        let seg1 = tree.find_view_by_key("mode-1").expect("seg1");

        let b0 = tree.get_bounds(seg0).expect("b0");
        let b1 = tree.get_bounds(seg1).expect("b1");
        assert!(
            (b0.width - b1.width).abs() < 1.0,
            "equal full_width segments"
        );
        assert!(tree.dispatch_click(seg1));
        assert_eq!(picked.get(), Some(1));
    }
}
