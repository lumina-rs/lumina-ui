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

use std::cell::Cell;
use std::rc::Rc;

use lumina::{
    AlignItems, ChildAnimation, Color, CursorStyle, EventResult, FontWeight, JustifyContent, Key,
    KeyEvent, Position, Radius, Role, Signal, Space, Style, StyleOverride, View, ViewTransition,
};

use crate::theme::{
    ControlShape, ControlSize, ControlSizeSet, FocusIndicatorStyle, InteractionFeedback,
    StyledText, Theme, ThemeContext, current_control_size,
};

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
    sizes: ControlSizeSet,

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
        let track_bg = if colors.surface.alpha() < 1.0 {
            theme.text_input().background.unwrap_or(colors.surface)
        } else {
            colors.background
        };

        Self {
            track_bg,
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
            sizes: ControlSizeSet::from_theme(theme, button.text),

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
    size: Option<ControlSize>,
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
            size: None,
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

    /// Overrides the ambient [`ControlSize`] for this segmented control.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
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

        let size = self.size.unwrap_or_else(current_control_size);
        let resolved = tc.sizes.get(size);
        let font = resolved.font;
        let height = resolved
            .metrics
            .resolve_row_height(tc.height, font, density);
        let base_pad_h = (tc.padding_h * 0.75).round().max(8.0);
        let pad_h = resolved.metrics.resolve_padding(base_pad_h, 6.0, density);

        let track_pad = (2.0 * density).round();
        let track_radius = tc.control_shape.control_radius(height, height * 0.5);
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
        let bar_key = self
            .key
            .clone()
            .unwrap_or_else(|| match &self.selected_signal {
                Some(sig) => super::claim_scoped_key(&format!("segmented-{:?}", sig.id()), None),
                None => {
                    super::claim_scoped_key(&format!("segmented-{}", self.options.join("|")), None)
                }
            });
        let seg_keys: Vec<String> = (0..count).map(|i| format!("{bar_key}-{i}")).collect();
        let measured_slots = crate::register_slot_bounds(&bar_key, seg_keys.clone());
        let use_sliding_pill = !self.disabled && active_idx.is_some() && measured_slots.is_some();

        let mut children = Vec::with_capacity(count + usize::from(use_sliding_pill));
        // Tracks the most recent selection across multiple key events before the
        // next rebuild (essential for `segmented_control_controlled`, which has
        // no `Signal<usize>` to read back).
        let live_active = Rc::new(Cell::new(active_idx));

        if use_sliding_pill
            && let (Some(idx), Some(slots)) = (active_idx, &measured_slots)
            && let Some(&(rel_x, slot_w)) = slots.get(idx)
        {
            let pill_left = (rel_x - tc.border_width).max(0.0);
            let pill = View::new()
                .key(format!("{bar_key}::indicator"))
                .style(
                    Style::new()
                        .position(Position::Absolute)
                        .left(pill_left)
                        .top(track_pad)
                        .bottom(track_pad)
                        .width(slot_w)
                        .background(tc.active_bg)
                        .border(tc.border_width, tc.active_border)
                        .corner_radius(Radius::Px(item_radius))
                        .pointer_events(false),
                )
                .animate_layout(true)
                .animate_width()
                .a11y_hidden(true);
            children.push(pill);
        }

        for (i, opt_label) in self.options.iter().enumerate() {
            let is_active = active_idx == Some(i);
            let is_tab_stop = match active_idx {
                Some(idx) => idx == i,
                None => i == 0,
            };

            let (bg, border_w, border_col, fg) = if self.disabled {
                let bg = if is_active {
                    tc.active_bg.with_alpha(tc.active_bg.alpha() * 0.5)
                } else {
                    Color::TRANSPARENT
                };
                (bg, 0.0, Color::TRANSPARENT, tc.disabled_text)
            } else if is_active && !use_sliding_pill {
                (
                    tc.active_bg,
                    tc.border_width,
                    tc.active_border,
                    tc.active_text,
                )
            } else {
                (
                    Color::TRANSPARENT,
                    tc.border_width,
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
                .corner_radius(Radius::Px(item_radius));

            if self.full_width {
                seg_style = seg_style.flex_grow(1.0).min_width(0.0);
            } else {
                seg_style = seg_style.flex_shrink(0.0);
            }

            if !self.disabled {
                seg_style = seg_style.cursor(CursorStyle::Pointer);
            }

            let text_key = format!("{}-label", seg_keys[i]);
            let mut text_view = View::new()
                .key(text_key.clone())
                .text(opt_label)
                .truncate()
                .typography(font)
                .text_color(fg)
                .style(Style::new().pointer_events(false));
            if !self.disabled && use_sliding_pill {
                text_view =
                    text_view.selected_style(StyleOverride::new().text_color(tc.active_text));
                crate::register_post_build(move |ctx| {
                    ctx.set_selected(text_key.clone(), is_active);
                });
            }
            if is_active {
                text_view = text_view.text_weight(FontWeight::SemiBold);
            }

            let mut seg = View::new()
                .key(seg_keys[i].clone())
                .style(seg_style)
                .child(text_view)
                .role(Role::RadioButton)
                .label(opt_label)
                .a11y_checked(is_active)
                .a11y_disabled(self.disabled);

            if !self.disabled {
                let hover_bg = if is_active {
                    if use_sliding_pill {
                        Color::TRANSPARENT
                    } else {
                        tc.active_bg
                    }
                } else {
                    tc.hover_bg
                };
                let (s, pressed) = tc.interaction_feedback.apply_to(
                    seg,
                    StyleOverride::new().background(tc.press_bg),
                    tc.active_text,
                    None,
                );
                seg = super::focus::focus_on_itself(
                    s.hover_style(StyleOverride::new().background(hover_bg))
                        .pressed_style(pressed)
                        .focusable(true)
                        .tab_index(if is_tab_stop { 0 } else { -1 }),
                    tc.focus_style,
                    tc.focus_width,
                    tc.focus_color,
                    tc.focus_offset,
                );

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
                    let live = live_active.clone();
                    let is_rtl = crate::current_direction().is_rtl();
                    let prev_key = if is_rtl { Key::Right } else { Key::Left };
                    let next_key = if is_rtl { Key::Left } else { Key::Right };
                    seg = seg.on_key_down(move |event: &KeyEvent| {
                        let KeyEvent::Down { key, .. } = event else {
                            return EventResult::Propagate;
                        };
                        let current = sig
                            .as_ref()
                            .map(|s| s.get_untracked().min(count - 1))
                            .or_else(|| live.get().map(|idx| idx.min(count - 1)))
                            .unwrap_or(i);
                        let target = match *key {
                            k if k == prev_key => (current + count - 1) % count,
                            k if k == next_key => (current + 1) % count,
                            Key::Home => 0,
                            Key::End => count - 1,
                            _ => return EventResult::Propagate,
                        };
                        if target != current {
                            live.set(Some(target));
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

        // Focus inside the segmented control rides the active segment, so arrow
        // keys or programmatic selection changes keep focus on the chosen option
        // (matching `tabs`).
        if !self.disabled {
            let sig = self.selected_signal.clone();
            let fallback_idx = active_idx;
            let keys = seg_keys;
            crate::register_post_build(move |ctx| {
                let target_idx = sig.as_ref().map(|s| s.get_untracked()).or(fallback_idx);
                let Some(active_key) = target_idx.and_then(|idx| keys.get(idx)) else {
                    return;
                };
                let inside = ctx.focused().is_some_and(|f| keys.iter().any(|k| k == f));
                if inside && ctx.focused() != Some(active_key.as_str()) {
                    ctx.set_focused(Some(active_key.clone()));
                }
            });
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
        } else {
            track_style = track_style.align_self(AlignItems::Start);
        }

        let identity = ViewTransition::identity();
        let motion = ThemeContext::current_theme().motion_profile().transition();

        View::new()
            .key(bar_key)
            .style(track_style)
            .animate_children(
                ChildAnimation::new()
                    .enter(identity.clone())
                    .exit(identity)
                    .layout(false)
                    .spring(motion),
            )
            .role(Role::Group)
            .label(&self.label)
            .children(children)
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

    #[test]
    fn controlled_arrow_keys_step_sequentially_and_sync_focus() {
        use lumina::{InteractionContext, Modifiers};

        let mut ctx = InteractionContext::new();
        crate::run_post_build(&mut ctx);

        let selected = Rc::new(Cell::new(0usize));
        let build_control = |sel: &Rc<Cell<usize>>| {
            let sel_cb = sel.clone();
            segmented_control_controlled(
                &["Damage", "Diff Churn", "Render Cost"],
                Some(sel.get()),
                move |idx| sel_cb.set(idx),
            )
            .key("wf")
            .build()
        };

        let mut tree = ViewTree::new(build_control(&selected)).expect("tree");
        tree.compute_layout(360.0, 60.0).expect("layout");
        ctx.set_focused(Some("wf-0"));
        crate::run_post_build(&mut ctx);

        let steps = [
            (Key::Right, 1, "wf-1"),
            (Key::Right, 2, "wf-2"),
            (Key::Left, 1, "wf-1"),
            (Key::Left, 0, "wf-0"),
            (Key::Left, 2, "wf-2"),
            (Key::Right, 0, "wf-0"),
        ];
        for (key, expected_idx, expected_focus) in steps {
            assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(key, Modifiers::default())));
            assert_eq!(selected.get(), expected_idx);
            tree.set_root(build_control(&selected)).expect("rebuild");
            tree.compute_layout(360.0, 60.0).expect("relayout");
            crate::run_post_build(&mut ctx);
            assert_eq!(
                ctx.focused(),
                Some(expected_focus),
                "focus must ride active segment after {key:?}"
            );
        }

        // Two rapid arrow presses before a rebuild still advance 0 -> 1 -> 2.
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, Modifiers::default())));
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, Modifiers::default())));
        assert_eq!(selected.get(), 2);
        tree.set_root(build_control(&selected))
            .expect("rebuild after burst");
        tree.compute_layout(360.0, 60.0).expect("relayout burst");
        crate::run_post_build(&mut ctx);
        assert_eq!(ctx.focused(), Some("wf-2"));

        // Focus outside the segmented control is never stolen.
        ctx.set_focused(Some("elsewhere"));
        let _ = build_control(&selected);
        crate::run_post_build(&mut ctx);
        assert_eq!(ctx.focused(), Some("elsewhere"));
    }

    #[test]
    fn sliding_pill_glides_and_resizes_across_segments() {
        use lumina::{InteractionContext, Rect, ViewTree};

        struct WidthText;
        impl lumina::TextMeasurer for WidthText {
            fn measure_text(
                &mut self,
                text: &str,
                _: f32,
                _: f32,
                _: Option<f32>,
                _: Option<u16>,
                _: Option<&str>,
            ) -> (f32, f32) {
                (text.len() as f32 * 8.0, 14.0)
            }
        }

        const DT: f32 = 1.0 / 60.0;
        let selected = Signal::new(0usize);
        let theme = FrostedTheme::new();
        let build_scene = || {
            crate::widgets::reset_widget_keys();
            segmented_control(&["Go", "Configuration"], &selected)
                .key("seg-glide")
                .theme(&theme)
                .build()
        };
        let bounds = |tree: &ViewTree, key: &str| -> Rect { tree.view_by_key(key).expect(key).1 };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build_scene()).expect("frame 0");
        assert!(
            tree.view_by_key("seg-glide::indicator").is_none(),
            "frame 0 uses inline fallback until slot bounds are measured"
        );
        ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
            .expect("layout 0");
        crate::apply_measured_sizes(&tree);

        // Frame 1: measured slots mount the single keyed sliding pill over segment 0.
        tree.set_root(build_scene()).expect("frame 1");
        ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
            .expect("layout 1");
        ctx.update_presence_animations(&mut tree, DT);
        for _ in 0..60 {
            ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
                .expect("settle 1");
            ctx.update_presence_animations(&mut tree, DT);
        }

        let seg0 = bounds(&tree, "seg-glide-0");
        let seg1 = bounds(&tree, "seg-glide-1");
        assert!(
            seg1.width > seg0.width + 20.0,
            "segments must have distinct widths to exercise width spring"
        );
        let pill0 = bounds(&tree, "seg-glide::indicator");
        assert!((pill0.x - seg0.x).abs() < 1.0);
        assert!((pill0.width - seg0.width).abs() < 1.0);

        // Switch selection: pill FLIP-glides in X and springs its width to segment 1.
        selected.set(1);
        tree.set_root(build_scene()).expect("frame 2");
        ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
            .expect("layout 2");
        let presence_active = ctx.update_presence_animations(&mut tree, DT);
        assert!(presence_active, "pill should FLIP-glide horizontally");
        assert!(
            tree.has_animating_sizes(),
            "pill width should spring toward wider segment"
        );
        let mid_w = bounds(&tree, "seg-glide::indicator").width;
        assert!(
            mid_w > seg0.width && mid_w < seg1.width,
            "expected mid-flight pill width between {} and {}, got {mid_w}",
            seg0.width,
            seg1.width
        );

        for _ in 0..90 {
            ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
                .expect("settle 2");
            ctx.update_presence_animations(&mut tree, DT);
        }
        let pill1 = bounds(&tree, "seg-glide::indicator");
        assert!((pill1.x - seg1.x).abs() < 1.0);
        assert!((pill1.width - seg1.width).abs() < 1.0);
    }

    #[test]
    fn glass_theme_uses_translucent_track_instead_of_opaque_background() {
        use crate::theme::{FrostedTheme, GlassTheme};

        for glass in [GlassTheme::dark(), GlassTheme::light()] {
            let resolved = SegmentedThemeColors::from_theme(&glass);
            assert!(
                resolved.track_bg.alpha() < 1.0,
                "GlassTheme segmented_control track must stay translucent, got {:?}",
                resolved.track_bg
            );
            assert_eq!(
                resolved.track_bg,
                glass
                    .text_input()
                    .background
                    .expect("GlassTheme sets input_surface")
            );
        }

        let frosted = FrostedTheme::new();
        let resolved = SegmentedThemeColors::from_theme(&frosted);
        assert_eq!(resolved.track_bg, frosted.colors().background);
    }
}
