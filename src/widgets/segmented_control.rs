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
//! use lumina_ui::widgets::{ControlSize, IconSource, segmented_control};
//!
//! let active = Signal::new(0usize);
//! let view = segmented_control(&["Desktop", "Wide", "Mobile"], &active)
//!     .size(ControlSize::Small)
//!     .full_width(true)
//!     .build();
//!
//! // Icon-only mode keeps option strings as accessibility labels and hover tooltips:
//! let mode = Signal::new(0usize);
//! let compact = segmented_control(&["List", "Grid"], &mode)
//!     .icons([IconSource::glyph('☰'), IconSource::glyph('⊞')])
//!     .icon_only(true)
//!     .build();
//! ```

use std::cell::Cell;
use std::rc::Rc;

use lumina::{
    AlignItems, ChildAnimation, Color, CursorStyle, EventResult, FontWeight, JustifyContent, Key,
    KeyEvent, Position, Radius, Role, Signal, Space, Style, StyleOverride, View, ViewTransition,
};

use crate::alignment::Alignment;
use crate::theme::{
    ControlShape, ControlSize, ControlSizeSet, FocusIndicatorStyle, InteractionFeedback,
    StyledText, Theme, ThemeContext, current_control_size,
};
use crate::widgets::icon::{IconSource, icon};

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
    icons: Vec<Option<IconSource>>,
    icon_only: bool,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    suppress_tooltips: bool,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    tooltip_placement: Option<Alignment>,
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
            icons: Vec::new(),
            icon_only: false,
            suppress_tooltips: false,
            tooltip_placement: None,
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

    /// Sets per-segment icons, parallel to the options slice.
    ///
    /// Accepts either bare [`IconSource`] values (when every segment has an
    /// icon) or `Option<IconSource>` values (using `None` for text-only
    /// segments).
    ///
    /// # Example
    ///
    /// ```ignore
    /// segmented_control(&["List", "Grid", "Board"], &mode)
    ///     .icons([list_icon, grid_icon, board_icon])
    ///     .build();
    ///
    /// segmented_control(&["Home", "Settings", "Help"], &tab)
    ///     .icons([Some(home_icon), Some(settings_icon), None])
    ///     .build();
    /// ```
    pub fn icons<I, T>(mut self, icons: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<Option<IconSource>>,
    {
        self.icons = icons.into_iter().map(Into::into).collect();
        self
    }

    /// Hides visual text labels on segments that have an icon, keeping the
    /// option strings as accessibility labels and automatic hover tooltips.
    ///
    /// Segments whose icon entry is `None` (or past the end of [`icons`](Self::icons))
    /// still render their text label so no segment appears blank. When the
    /// `overlays` feature is enabled, icon-only segments automatically attach
    /// hover tooltips from their option labels (sharing a delay group so
    /// sweeping across segments reveals adjacent labels immediately); call
    /// [`no_tooltips`](Self::no_tooltips) to suppress them.
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// Disables the automatic hover tooltips attached to icon-only segments.
    ///
    /// Has no effect unless [`icon_only`](Self::icon_only) is `true` and the
    /// `overlays` feature is enabled.
    pub fn no_tooltips(mut self) -> Self {
        self.suppress_tooltips = true;
        self
    }

    /// Sets the preferred placement for automatic icon-only hover tooltips
    /// (default: [`Alignment::Top`]).
    pub fn tooltip_placement(mut self, placement: Alignment) -> Self {
        self.tooltip_placement = Some(placement);
        self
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
    ///
    /// When `false` (the default), the track uses `width: fit-content` so it
    /// shrink-wraps its segments inside a `vstack` while still respecting
    /// cross-axis alignment (such as vertical centering inside a `toolbar` or
    /// `hstack`, or horizontal centering inside a centered `vstack`).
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
        let icon_only_pad_h = (pad_h * 0.65).round().max((6.0 * density).round());
        let icon_gap = 6.0 * density;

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

            let seg_icon = self.icons.get(i).copied().flatten();
            let show_label = !self.icon_only || seg_icon.is_none();
            let is_icon_only_seg = seg_icon.is_some() && !show_label;
            let seg_pad_h = if is_icon_only_seg {
                icon_only_pad_h
            } else {
                pad_h
            };

            let mut seg_style = Style::new()
                .height_percent(100.0)
                .padding_vh(Space::Px(0.0), Space::Px(seg_pad_h))
                .row()
                .align(AlignItems::Center)
                .justify(JustifyContent::Center)
                .background(bg)
                .border(border_w, border_col)
                .corner_radius(Radius::Px(item_radius));

            if seg_icon.is_some() && show_label {
                seg_style = seg_style.gap(Space::Px(icon_gap));
            }

            if self.full_width {
                seg_style = seg_style.flex_grow(1.0).min_width(0.0);
            } else {
                seg_style = seg_style.flex_shrink(0.0);
            }

            if !self.disabled {
                seg_style = seg_style.cursor(CursorStyle::Pointer);
            }

            let mut seg_children =
                Vec::with_capacity(usize::from(seg_icon.is_some()) + usize::from(show_label));

            if let Some(source) = seg_icon {
                let icon_key = format!("{}-icon", seg_keys[i]);
                let mut icon_view = icon(source)
                    .size(font.size)
                    .color(fg)
                    .build()
                    .key(icon_key.clone())
                    .with_style(|s| s.pointer_events(false).flex_shrink(0.0));
                if !self.disabled && use_sliding_pill {
                    let selected_override = match source {
                        IconSource::Glyph(_) => StyleOverride::new().text_color(tc.active_text),
                        IconSource::Texture(_) => StyleOverride::new().background(tc.active_text),
                        #[cfg(feature = "svg")]
                        IconSource::Svg(_) => StyleOverride::new().background(tc.active_text),
                    };
                    icon_view = icon_view.selected_style(selected_override);
                    crate::register_post_build(move |ctx| {
                        ctx.set_selected(icon_key.clone(), is_active);
                    });
                }
                seg_children.push(icon_view);
            }

            if show_label {
                let text_key = format!("{}-label", seg_keys[i]);
                let mut text_style = Style::new().pointer_events(false);
                if self.full_width {
                    text_style = text_style.min_width(0.0);
                }
                let mut text_view = View::new()
                    .key(text_key.clone())
                    .text(opt_label)
                    .truncate()
                    .typography(font)
                    .text_color(fg)
                    .style(text_style);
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
                seg_children.push(text_view);
            }

            let mut seg = View::new()
                .key(seg_keys[i].clone())
                .style(seg_style)
                .children(seg_children)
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

            #[cfg(feature = "overlays")]
            if is_icon_only_seg && !self.suppress_tooltips && !opt_label.is_empty() {
                let mut tip = crate::overlay::Tooltip::new(opt_label.as_str())
                    .trigger(seg)
                    .delay_group(bar_key.clone());
                if let Some(placement) = self.tooltip_placement {
                    tip = tip.placement(placement);
                }
                seg = tip.build();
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
            track_style = track_style.width_fit_content();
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

    #[test]
    fn icons_accepts_bare_and_optional_sources() {
        let theme = FrostedTheme::new();
        let bare = segmented_control_static(&["List", "Grid"], Some(0))
            .key("seg-bare")
            .icons([IconSource::glyph('L'), IconSource::glyph('G')])
            .theme(&theme)
            .build();
        let sparse = segmented_control_static(&["Home", "Help"], Some(0))
            .key("seg-sparse")
            .icons([Some(IconSource::glyph('H')), None])
            .theme(&theme)
            .build();

        let mut tree = ViewTree::new(bare).expect("bare tree");
        tree.compute_layout(300.0, 60.0).expect("bare layout");
        assert!(tree.find_view_by_key("seg-bare-0-icon").is_some());
        assert!(tree.find_view_by_key("seg-bare-0-label").is_some());
        assert!(tree.find_view_by_key("seg-bare-1-icon").is_some());
        assert!(tree.find_view_by_key("seg-bare-1-label").is_some());
        let seg0_id = tree.find_view_by_key("seg-bare-0").expect("seg0");
        assert_eq!(
            tree.view_at(seg0_id).expect("v").a11y().label.as_deref(),
            Some("List")
        );

        let mut tree2 = ViewTree::new(sparse).expect("sparse tree");
        tree2.compute_layout(300.0, 60.0).expect("sparse layout");
        assert!(tree2.find_view_by_key("seg-sparse-0-icon").is_some());
        assert!(tree2.find_view_by_key("seg-sparse-0-label").is_some());
        assert!(tree2.find_view_by_key("seg-sparse-1-icon").is_none());
        assert!(tree2.find_view_by_key("seg-sparse-1-label").is_some());
    }

    #[test]
    fn icon_only_hides_text_preserves_a11y_and_falls_back_when_icon_missing() {
        let theme = FrostedTheme::new();
        let labeled = segmented_control_static(&["List view", "Grid view"], Some(0))
            .key("seg-lbl")
            .icons([IconSource::glyph('L'), IconSource::glyph('G')])
            .theme(&theme)
            .build();
        let icon_only = segmented_control_static(&["List view", "Grid view"], Some(0))
            .key("seg-ico")
            .icons([IconSource::glyph('L'), IconSource::glyph('G')])
            .icon_only(true)
            .theme(&theme)
            .build();
        let mixed = segmented_control_static(&["List view", "Custom"], Some(0))
            .key("seg-mix")
            .icons([Some(IconSource::glyph('L')), None])
            .icon_only(true)
            .theme(&theme)
            .build();

        let mut lbl_tree = ViewTree::new(labeled).expect("lbl");
        lbl_tree.compute_layout(300.0, 60.0).expect("lbl layout");
        let lbl_w = lbl_tree.get_bounds(lbl_tree.root().id()).expect("b").width;

        let mut ico_tree = ViewTree::new(icon_only).expect("ico");
        ico_tree.compute_layout(300.0, 60.0).expect("ico layout");
        let ico_w = ico_tree.get_bounds(ico_tree.root().id()).expect("b").width;
        assert!(
            ico_w < lbl_w,
            "icon-only track ({ico_w}) should be narrower than labeled track ({lbl_w})"
        );
        assert!(ico_tree.find_view_by_key("seg-ico-0-icon").is_some());
        assert!(ico_tree.find_view_by_key("seg-ico-0-label").is_none());
        assert!(ico_tree.find_view_by_key("seg-ico-1-icon").is_some());
        assert!(ico_tree.find_view_by_key("seg-ico-1-label").is_none());
        for (k, expected) in [("seg-ico-0", "List view"), ("seg-ico-1", "Grid view")] {
            let id = ico_tree.find_view_by_key(k).expect(k);
            let a11y = ico_tree.view_at(id).expect("view").a11y();
            assert_eq!(a11y.role, Role::RadioButton);
            assert_eq!(a11y.label.as_deref(), Some(expected));
        }

        // Segment with `None` icon still renders its text label even in icon_only mode.
        let mut mix_tree = ViewTree::new(mixed).expect("mix");
        mix_tree.compute_layout(300.0, 60.0).expect("mix layout");
        assert!(mix_tree.find_view_by_key("seg-mix-0-icon").is_some());
        assert!(mix_tree.find_view_by_key("seg-mix-0-label").is_none());
        assert!(mix_tree.find_view_by_key("seg-mix-1-icon").is_none());
        assert!(mix_tree.find_view_by_key("seg-mix-1-label").is_some());
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn icon_only_attaches_grouped_tooltips_and_respects_no_tooltips_and_placement() {
        use crate::overlay::{OverlayRegistration, TooltipContent};

        let extract_tooltip = |view: &View| match view.get_user_data::<OverlayRegistration>() {
            Some(OverlayRegistration::Tooltip(reg)) => {
                let text = match &reg.content {
                    TooltipContent::Text(s) => s.clone(),
                    TooltipContent::Custom(_) => panic!("expected text tooltip"),
                };
                Some((text, reg.placement, reg.delay_group.clone()))
            }
            _ => None,
        };

        let with_tips = segmented_control_static(&["List view", "Grid view", "Text"], Some(0))
            .key("seg-tips")
            .icons([
                Some(IconSource::glyph('L')),
                Some(IconSource::glyph('G')),
                None,
            ])
            .icon_only(true)
            .tooltip_placement(Alignment::Bottom)
            .build();
        let tree = ViewTree::new(with_tips).expect("tree");

        let s0 = tree
            .view_at(tree.find_view_by_key("seg-tips-0").expect("0"))
            .expect("v0");
        let s1 = tree
            .view_at(tree.find_view_by_key("seg-tips-1").expect("1"))
            .expect("v1");
        let s2 = tree
            .view_at(tree.find_view_by_key("seg-tips-2").expect("2"))
            .expect("v2");

        assert_eq!(
            extract_tooltip(s0),
            Some((
                "List view".to_string(),
                Alignment::Bottom,
                Some("seg-tips".to_string())
            ))
        );
        assert_eq!(
            extract_tooltip(s1),
            Some((
                "Grid view".to_string(),
                Alignment::Bottom,
                Some("seg-tips".to_string())
            ))
        );
        assert_eq!(
            extract_tooltip(s2),
            None,
            "fallback text segment should not attach a redundant tooltip"
        );

        let suppressed = segmented_control_static(&["List view", "Grid view"], Some(0))
            .key("seg-notips")
            .icons([IconSource::glyph('L'), IconSource::glyph('G')])
            .icon_only(true)
            .no_tooltips()
            .build();
        let tree2 = ViewTree::new(suppressed).expect("tree2");
        let v0 = tree2
            .view_at(tree2.find_view_by_key("seg-notips-0").expect("0"))
            .expect("v0");
        assert_eq!(extract_tooltip(v0), None);
    }

    #[test]
    fn sliding_pill_updates_icon_selected_state_and_override_property() {
        use lumina::{InteractionContext, TextureId};

        let selected = Signal::new(0usize);
        let theme = FrostedTheme::new();
        let tc = SegmentedThemeColors::from_theme(&theme);
        let build_scene = || {
            crate::widgets::reset_widget_keys();
            segmented_control(&["Glyph", "Tex"], &selected)
                .key("seg-icon-sel")
                .icons([IconSource::glyph('G'), IconSource::Texture(TextureId(7))])
                .icon_only(true)
                .theme(&theme)
                .build()
        };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build_scene()).expect("frame 0");
        tree.compute_layout(200.0, 60.0).expect("layout 0");
        crate::apply_measured_sizes(&tree);

        // Frame 1: sliding pill mounts; icons use `selected_style` driven by `ctx.set_selected`.
        tree.set_root(build_scene()).expect("frame 1");
        tree.compute_layout(200.0, 60.0).expect("layout 1");
        crate::run_post_build(&mut ctx);

        assert!(ctx.is_selected("seg-icon-sel-0-icon"));
        assert!(!ctx.is_selected("seg-icon-sel-1-icon"));

        let glyph_id = tree.find_view_by_key("seg-icon-sel-0-icon").expect("glyph");
        let tex_id = tree.find_view_by_key("seg-icon-sel-1-icon").expect("tex");
        let glyph_sel = tree
            .view_at(glyph_id)
            .expect("gv")
            .interactive_styles()
            .and_then(|s| s.selected())
            .expect("glyph selected_style");
        let tex_sel = tree
            .view_at(tex_id)
            .expect("tv")
            .interactive_styles()
            .and_then(|s| s.selected())
            .expect("tex selected_style");
        assert_eq!(glyph_sel.text_color, Some(tc.active_text));
        assert_eq!(tex_sel.background, Some(tc.active_text));

        // Clicking segment 1 flips selection and updates selected state on both icons.
        let seg1 = tree.find_view_by_key("seg-icon-sel-1").expect("seg1");
        assert!(tree.dispatch_click(seg1));
        assert_eq!(selected.get_untracked(), 1);
        tree.set_root(build_scene()).expect("frame 2");
        tree.compute_layout(200.0, 60.0).expect("layout 2");
        crate::run_post_build(&mut ctx);
        assert!(!ctx.is_selected("seg-icon-sel-0-icon"));
        assert!(ctx.is_selected("seg-icon-sel-1-icon"));
    }

    #[test]
    fn full_width_with_icons_keeps_icon_size_intact() {
        let theme = FrostedTheme::new();
        let expected_icon = SegmentedThemeColors::from_theme(&theme)
            .sizes
            .get(ControlSize::Regular)
            .font
            .size;
        let view = segmented_control_static(&["Long Option One", "Long Option Two"], Some(0))
            .key("seg-fw")
            .icons([
                IconSource::Texture(lumina::TextureId(1)),
                IconSource::Texture(lumina::TextureId(2)),
            ])
            .full_width(true)
            .theme(&theme)
            .build();

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(140.0, 60.0).expect("layout");
        for key in ["seg-fw-0-icon", "seg-fw-1-icon"] {
            let b = tree
                .get_bounds(tree.find_view_by_key(key).expect(key))
                .expect("bounds");
            assert_eq!(b.width, expected_icon, "{key} width should not shrink");
            assert_eq!(b.height, expected_icon, "{key} height should not shrink");
        }
    }

    #[test]
    fn non_full_width_shrink_wraps_in_vstack_and_centers_in_rows_and_toolbars() {
        use crate::layout::{hstack, vstack};
        use crate::widgets::{ToolbarItem, toolbar};

        let theme = ObsidianTheme::new();
        let make_seg = |key: &str| {
            segmented_control_static(&["A", "B"], Some(0))
                .key(key)
                .size(ControlSize::Small)
                .theme(&theme)
                .build()
        };

        // 1. Default `vstack` (AlignItems::Stretch): track shrink-wraps to segments.
        {
            let root = vstack([make_seg("seg-vstack")])
                .build()
                .with_style(|s| s.width(400.0).height(100.0));
            let mut tree = ViewTree::new(root).expect("tree");
            tree.compute_layout(400.0, 100.0).expect("layout");
            let b = tree
                .get_bounds(tree.find_view_by_key("seg-vstack").expect("seg"))
                .expect("bounds");
            assert!(
                b.width < 200.0,
                "non-full_width track should shrink-wrap in vstack, got width={}",
                b.width
            );
            assert_eq!(b.x, 0.0);
        }

        // 2. Centered `vstack`: track is horizontally centered rather than pinned left.
        {
            let root = vstack([make_seg("seg-vcenter")])
                .align(AlignItems::Center)
                .build()
                .with_style(|s| s.width(400.0).height(100.0));
            let mut tree = ViewTree::new(root).expect("tree");
            tree.compute_layout(400.0, 100.0).expect("layout");
            let b = tree
                .get_bounds(tree.find_view_by_key("seg-vcenter").expect("seg"))
                .expect("bounds");
            let center_x = b.x + b.width * 0.5;
            assert!(
                (center_x - 200.0).abs() <= 1.0,
                "track should center horizontally in centered vstack, got center_x={center_x} (bounds={b:?})"
            );
        }

        // 3. `hstack` taller than the control: track is vertically centered with siblings.
        {
            let tall_btn = button("Tall")
                .key("tall-sibling")
                .theme(&theme)
                .build()
                .with_style(|s| s.height(40.0));
            let root = hstack([make_seg("seg-hstack"), tall_btn])
                .build()
                .with_style(|s| s.width(400.0).height(60.0));
            let mut tree = ViewTree::new(root).expect("tree");
            tree.compute_layout(400.0, 60.0).expect("layout");
            let sb = tree
                .get_bounds(tree.find_view_by_key("seg-hstack").expect("seg"))
                .expect("seg bounds");
            let bb = tree
                .get_bounds(tree.find_view_by_key("tall-sibling").expect("btn"))
                .expect("btn bounds");
            let seg_cy = sb.y + sb.height * 0.5;
            let btn_cy = bb.y + bb.height * 0.5;
            assert!(
                (seg_cy - btn_cy).abs() <= 0.5,
                "track should vertically center in hstack: seg_cy={seg_cy}, btn_cy={btn_cy}"
            );
        }

        // 4. `toolbar`: custom segmented control vertically centers inside the bar.
        {
            let bar = toolbar(vec![
                ToolbarItem::custom(make_seg("seg-toolbar")),
                ToolbarItem::text("Action", || {}),
            ])
            .theme(&theme)
            .build()
            .with_style(|s| s.width(400.0));
            let mut tree = ViewTree::new(bar).expect("tree");
            tree.compute_layout(400.0, 60.0).expect("layout");
            let bar_b = tree.get_bounds(tree.root().id()).expect("bar bounds");
            let seg_b = tree
                .get_bounds(tree.find_view_by_key("seg-toolbar").expect("seg"))
                .expect("seg bounds");
            let bar_cy = bar_b.y + bar_b.height * 0.5;
            let seg_cy = seg_b.y + seg_b.height * 0.5;
            assert!(
                (seg_cy - bar_cy).abs() <= 0.5,
                "track should vertically center in toolbar: seg_cy={seg_cy}, bar_cy={bar_cy} (bar={bar_b:?}, seg={seg_b:?})"
            );
        }
    }
}
