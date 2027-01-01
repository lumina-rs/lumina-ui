//! View-based slider widget for numeric value selection.
//!
//! The slider handles pointer events internally — click anywhere on the track
//! to seek, or drag the thumb to scrub. Thumb appearance changes based on
//! interaction state as defined by the theme (e.g., translucent glass-on-press).
//!
//! # Architecture
//!
//! The container owns pointer capture and keyboard focus and is the slider's
//! interaction group; the thumb follows its hover and press, and carries the
//! focus indicator for its keyboard focus. Lumina's animation system
//! (`apply_override` with spring interpolation) handles all visual transitions
//! automatically — no manual lerp code needed.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::slider;
//! use lumina::Signal;
//!
//! let volume = Signal::new(50.0_f32);
//!
//! let view = slider(&volume)
//!     .key("volume")
//!     .range(0.0, 100.0)
//!     .build();
//! ```

use std::rc::Rc;

use lumina::api::shortcuts::Key;
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, InteractionState, KeyEvent, PointerEvent,
    Position, Radius, Signal, Space, Style, StyleOverride, View,
};

use lumina::Role;

use crate::theme::{
    ControlSize, ControlSizeSet, FocusIndicatorStyle, Gloss, TextTier, Theme, ThemeContext,
    ThumbMaterial, ThumbVisuals, current_control_size,
};

use super::claim_scoped_key;
use super::focus::focus_with_row;

// =============================================================================
// Theme Data (deferred resolution)
// =============================================================================
//
// Slider defers thumb visual resolution to `build()` time. The builder stores
// `InteractionStates<ThumbVisuals>` as individual `Option` fields (idle, pressed,
// hover, disabled) and resolves the active variant based on final interaction
// state booleans in `build()`. This means builder method order doesn't matter —
// `.pressed(true)` works before or after `.theme()`.

#[derive(Debug, Clone)]
struct SliderThemeData {
    track_height: f32,
    track_radius: f32,
    track_bg: Color,
    track_fill: Color,
    track_gloss: Option<Gloss>,
    fill_gloss: Option<Gloss>,
    thumb_gloss: Option<Gloss>,
    thumb_pressed_gloss: Option<Gloss>,
    idle_thumb: ThumbVisuals,
    pressed_thumb: Option<ThumbVisuals>,
    hover_thumb: Option<ThumbVisuals>,
    disabled_thumb: Option<ThumbVisuals>,
    focus_style: FocusIndicatorStyle,
    focus_ring_color: Color,
    focus_ring_width: f32,
    focus_offset: f32,
    sizes: ControlSizeSet,
}

impl SliderThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.slider().debug_validate();
        let colors = theme.colors();
        let slider = theme.slider();
        let focus = theme.focus_ring();

        Self {
            track_height: slider.track_height,
            track_radius: slider.track_radius,
            track_bg: slider.track_background.unwrap_or(colors.border),
            track_fill: slider.track_fill.unwrap_or(colors.primary),
            track_gloss: slider.track_gloss.clone(),
            fill_gloss: slider.fill_gloss.clone(),
            thumb_gloss: slider.thumb_gloss.clone(),
            thumb_pressed_gloss: slider.thumb_pressed_gloss.clone(),
            idle_thumb: slider.thumb.idle,
            pressed_thumb: slider.thumb.pressed,
            hover_thumb: slider.thumb.hover,
            disabled_thumb: slider.thumb.disabled,
            focus_style: focus.style,
            focus_ring_color: focus.color,
            focus_ring_width: focus.width,
            focus_offset: focus.offset,
            sizes: ControlSizeSet::from_theme(theme, TextTier::Control),
        }
    }
}

// =============================================================================
// Helpers
// =============================================================================

/// Normalize a value to 0.0..1.0 within a range.
fn normalize(value: f32, min: f32, max: f32) -> f32 {
    if (max - min).abs() < f32::EPSILON {
        0.0
    } else {
        ((value - min) / (max - min)).clamp(0.0, 1.0)
    }
}

/// How far an arrow key moves a slider that declares no step of its own: a
/// hundredth of its range, fine enough to land anywhere and coarse enough to
/// cross the scale in a held keypress.
const KEY_STEP_FRACTION: f32 = 0.01;
/// How far the page keys move it: a tenth of the range, never less than one
/// step.
const PAGE_STEP_FRACTION: f32 = 0.1;

/// Snaps `val` to the `step` grid anchored at `min` and clamps to `[min, max]`.
///
/// Computed in `f64` so very small steps (below `~1e-31` of the range) do not
/// overflow `(val - min) / step` to `f32::INFINITY` and slam the slider to `max`.
fn snap_to_step(val: f64, min: f32, max: f32, step: f32) -> f32 {
    let mut snapped = val;
    if step > 0.0 && step.is_finite() {
        let s = f64::from(step);
        let m = f64::from(min);
        let candidate = ((val - m) / s).round() * s + m;
        if candidate.is_finite() {
            snapped = candidate;
        }
    }
    (snapped as f32).clamp(min, max)
}

/// Where a key press takes the value from `current`, snapped to the step grid
/// and clamped to the range. `delta` is in value units.
fn value_from_key(current: f32, delta: f32, min: f32, max: f32, step: f32) -> f32 {
    snap_to_step(f64::from(current) + f64::from(delta), min, max, step)
}

/// Convert a local_x position within the slider container to a value.
fn value_from_pointer(
    local_x: f32,
    view_width: f32,
    thumb_radius: f32,
    min: f32,
    max: f32,
    step: f32,
) -> f32 {
    // Track spans from thumb_radius to (view_width - thumb_radius)
    let track_start = thumb_radius;
    let track_end = view_width - thumb_radius;
    let track_width = track_end - track_start;

    if track_width <= 0.0 {
        return min;
    }

    let norm = f64::from(((local_x - track_start) / track_width).clamp(0.0, 1.0));
    let val = f64::from(min) + norm * (f64::from(max) - f64::from(min));

    snap_to_step(val, min, max, step)
}

/// Build a `StyleOverride` that transitions from `idle` to `target` thumb visuals.
///
/// Size changes use `scale()` (a visual transform) rather than layout dimensions,
/// since `StyleOverride` cannot animate width/height.
fn thumb_override(idle: &ThumbVisuals, target: &ThumbVisuals) -> StyleOverride {
    let (target_bg, target_blur) = match target.material {
        ThumbMaterial::Glass { blur_radius, tint } => (tint, blur_radius),
        ThumbMaterial::Solid => (target.color, 0.0),
    };

    let mut ovr = StyleOverride::new()
        .background(target_bg)
        .border_width(target.border_width)
        .border_color(target.border_color)
        .shadow(
            target.shadow_softness,
            target.shadow_color,
            target.shadow_offset,
        );

    // Size change via scale transform
    if (target.size - idle.size).abs() > f32::EPSILON && idle.size > 0.0 {
        let s = target.size / idle.size;
        ovr = ovr.scale_3d(s, s, 1.0);
    }

    // Corner radius scales with size, so override to keep it circular
    ovr = ovr.corner_radius(Radius::Px(target.size / 2.0));

    // Backdrop blur (Glass material)
    if target_blur > 0.0 {
        ovr = ovr.backdrop_blur(target_blur);
    }

    ovr
}

// =============================================================================
// Slider Builder
// =============================================================================

/// A slider builder that creates an interactive `View` when finalized.
///
/// The thumb is a real interactive child view with `pressed_style` and
/// `hover_style` — Lumina's animation system handles all visual transitions
/// automatically via spring interpolation.
///
/// # Example
///
/// ```ignore
/// let view = slider(&volume)
///     .key("volume")
///     .range(0.0, 100.0)
///     .build();
/// ```
pub struct Slider {
    value: Signal<f32>,
    min: f32,
    max: f32,
    step: f32,
    disabled: bool,
    focused: bool,
    size: Option<ControlSize>,
    on_change: Option<Box<dyn Fn(f32) + 'static>>,
    theme_data: Option<SliderThemeData>,
    key: Option<String>,
    label: Option<String>,
}

impl Slider {
    fn new(value: &Signal<f32>) -> Self {
        Self {
            value: value.clone(),
            min: 0.0,
            max: 100.0,
            step: 0.0,
            disabled: false,
            focused: false,
            size: None,
            on_change: None,
            theme_data: None,
            key: None,
            label: None,
        }
    }

    /// Overrides the ambient [`ControlSize`] for this slider.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the accessibility label announced to screen readers for this slider.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the theme for this slider.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(SliderThemeData::from_theme(theme));
        self
    }

    /// Sets the value range (default: 0.0 to 100.0). Given backwards, the
    /// ends are swapped; with the ends equal the thumb rests at the start. A
    /// NaN end is ignored, and that end keeps the value it had.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        let min = if min.is_nan() { self.min } else { min };
        let max = if max.is_nan() { self.max } else { max };
        (self.min, self.max) = if min <= max { (min, max) } else { (max, min) };
        self
    }

    /// Sets the step size (0 = continuous).
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Sets a stable key for this slider (required for drag across rebuilds).
    ///
    /// Each slider in the UI should have a unique, stable key so that
    /// pointer capture is preserved when the view tree is rebuilt during drag.
    pub fn key(mut self, key: &str) -> Self {
        self.key = Some(key.to_owned());
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the thumb's focus indicator from the start, as keyboard focus
    /// on the slider does.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Registers a callback invoked when the value changes.
    pub fn on_change<F: Fn(f32) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Builds the slider `View` with pointer event handlers.
    ///
    /// The thumb is a child view with `pressed_style` — Lumina's animation
    /// system handles all visual interpolation via spring physics. The
    /// container is the interaction group whose press and hover it follows.
    pub fn build(mut self) -> View {
        let mut td = self
            .theme_data
            .take()
            .unwrap_or_else(|| SliderThemeData::from_theme(&*ThemeContext::current_theme()));
        let control_size = self.size.unwrap_or_else(current_control_size);
        let geom = td.sizes.get(control_size).metrics.geometry_scale;
        if (geom - 1.0).abs() > f32::EPSILON {
            td.track_height = (td.track_height * geom).max(2.0);
            td.track_radius *= geom;
            td.idle_thumb.size = (td.idle_thumb.size * geom).round().max(10.0);
            if let Some(t) = td.pressed_thumb.as_mut() {
                t.size = (t.size * geom).round().max(10.0);
            }
            if let Some(t) = td.hover_thumb.as_mut() {
                t.size = (t.size * geom).round().max(10.0);
            }
            if let Some(t) = td.disabled_thumb.as_mut() {
                t.size = (t.size * geom).round().max(10.0);
            }
        }
        let value_signal = self.value;
        let min = self.min;
        let max = self.max;
        let step = self.step;
        let disabled = self.disabled;
        let focused = self.focused;
        let key = self
            .key
            .unwrap_or_else(|| claim_scoped_key(&format!("slider-{:?}", value_signal.id()), None));
        let thumb_key = format!("{}__thumb", key);

        let current_value = value_signal.get_untracked();
        let norm = normalize(current_value, min, max);

        let idle = &td.idle_thumb;
        let thumb_radius = idle.size / 2.0;
        let container_height = td.track_height.max(idle.size);

        let cursor = if disabled {
            CursorStyle::Default
        } else {
            CursorStyle::Pointer
        };

        let container_style = Style::new()
            .width_percent(100.0)
            .height(container_height)
            .position(Position::Relative)
            .cursor(cursor);

        // Track background
        let track_y = (container_height - td.track_height) / 2.0;

        let track_wrapper = Style::new()
            .row()
            .position(Position::Absolute)
            .top(track_y)
            .left(0.0)
            .right(0.0)
            .height(td.track_height)
            .padding_edges(
                Space::Px(0.0),
                Space::Px(thumb_radius),
                Space::Px(0.0),
                Space::Px(thumb_radius),
            )
            .pointer_events(false);

        let mut track_inner_bg = Style::new()
            .width_percent(100.0)
            .height(td.track_height)
            .corner_radius(Radius::Px(td.track_radius))
            .pointer_events(false);
        track_inner_bg = match &td.track_gloss {
            Some(gloss) => gloss.apply(track_inner_bg),
            None => track_inner_bg.background(td.track_bg),
        };

        let track_bg = View::new()
            .style(track_wrapper.clone())
            .child(View::new().style(track_inner_bg));

        // Track fill
        let fill_color = if disabled {
            td.track_fill.with_alpha(td.track_fill.alpha() * 0.4)
        } else {
            td.track_fill
        };

        let mut fill_inner = Style::new()
            .width_percent(norm * 100.0)
            .height(td.track_height)
            .corner_radius(Radius::Px(td.track_radius));
        fill_inner = match &td.fill_gloss {
            Some(gloss) => {
                let g = if disabled {
                    gloss.with_opacity(0.4)
                } else {
                    gloss.clone()
                };
                g.apply(fill_inner)
            }
            None => fill_inner.background(fill_color),
        };

        let track_fill = View::new()
            .style(track_wrapper)
            .child(View::new().style(fill_inner));

        // Thumb — interactive child with style overrides
        let thumb_track_style = Style::new()
            .position(Position::Absolute)
            .top(0.0)
            .left(0.0)
            .right(0.0)
            .height(container_height)
            .padding_edges(
                Space::Px(0.0),
                Space::Px(thumb_radius),
                Space::Px(0.0),
                Space::Px(thumb_radius),
            )
            .row()
            // The spacer alone places the thumb along the track.
            .gap(Space::Px(0.0))
            .align(AlignItems::Center)
            .pointer_events(false);

        let spacer_style = Style::new()
            .width_percent(norm * 100.0)
            .height(0.0)
            .flex_shrink(0.0);

        // Resolve idle thumb visual as base style
        let (idle_bg, idle_blur) = match idle.material {
            ThumbMaterial::Glass { blur_radius, tint } => (tint, blur_radius),
            ThumbMaterial::Solid => (idle.color, 0.0),
        };

        let effective_idle = if disabled {
            td.disabled_thumb.as_ref().unwrap_or(idle)
        } else {
            idle
        };
        let (eff_bg, eff_blur) = if disabled {
            match effective_idle.material {
                ThumbMaterial::Glass { blur_radius, tint } => (tint, blur_radius),
                ThumbMaterial::Solid => (effective_idle.color, 0.0),
            }
        } else {
            (idle_bg, idle_blur)
        };

        let mut thumb_style = Style::new()
            .size(effective_idle.size, effective_idle.size)
            .corner_radius(Radius::Px(effective_idle.size / 2.0))
            .cursor(cursor)
            .flex_shrink(0.0)
            .margin_inline_start(-effective_idle.size / 2.0);

        if let Some(gloss) = &td.thumb_gloss {
            let g = if disabled {
                gloss.with_opacity(0.5)
            } else {
                gloss.clone()
            };
            thumb_style = g.apply(thumb_style);
        } else {
            thumb_style = thumb_style.background(eff_bg).shadow(
                effective_idle.shadow_softness,
                effective_idle.shadow_color,
                effective_idle.shadow_offset,
            );
            if effective_idle.border_width > 0.0 {
                thumb_style =
                    thumb_style.border(effective_idle.border_width, effective_idle.border_color);
            }
            if eff_blur > 0.0 {
                thumb_style = thumb_style.backdrop(eff_blur);
            }
        }

        // The thumb takes no pointer events and no focus: the container owns
        // the press and the capture wherever on the slider it lands, and the
        // keys. Its pressed and hover looks and its focus indicator are the
        // widget's, so they follow the container's state.
        let mut thumb_view = View::new()
            .key(thumb_key)
            .style(thumb_style.pointer_events(false));

        if !disabled {
            if let Some(gloss) = &td.thumb_pressed_gloss {
                thumb_view = thumb_view
                    .pressed_style(gloss.apply_override(StyleOverride::new()))
                    .follow_group(InteractionState::Pressed);
            } else if let Some(pressed) = &td.pressed_thumb {
                thumb_view = thumb_view
                    .pressed_style(thumb_override(idle, pressed))
                    .follow_group(InteractionState::Pressed);
            }
            if let Some(hover) = &td.hover_thumb {
                thumb_view = thumb_view
                    .hover_style(thumb_override(idle, hover))
                    .follow_group(InteractionState::Hover);
            } else if td.thumb_gloss.is_some() {
                thumb_view = thumb_view
                    .hover_style(StyleOverride::new().brightness(0.06))
                    .follow_group(InteractionState::Hover);
            }
            thumb_view = focus_with_row(
                thumb_view,
                td.focus_style,
                td.focus_ring_width,
                td.focus_ring_color,
                td.focus_offset,
                focused,
            );
        }

        let thumb_track = View::new()
            .style(thumb_track_style)
            .children(vec![View::new().style(spacer_style), thumb_view]);

        let children = vec![track_bg, track_fill, thumb_track];

        let mut container = View::new()
            .style(container_style)
            .key(key)
            // Empty pressed_style registers container with animation system
            .pressed_style(StyleOverride::new())
            .interaction_group()
            .children(children);

        // A control that answers only the pointer cannot be used without one.
        if !disabled {
            container = container.focusable(true).tab_index(0);
        } else {
            // Its interactive styles would otherwise still let Tab land here.
            container = container.focusable(false);
        }

        // Wire up pointer events
        if !disabled {
            let on_change: Option<Rc<dyn Fn(f32)>> =
                self.on_change.map(|f| Rc::from(f) as Rc<dyn Fn(f32)>);
            let is_rtl = crate::current_direction().is_rtl();

            container = container
                .on_pointer_down({
                    let value_signal = value_signal.clone();
                    let on_change = on_change.clone();
                    move |e: &PointerEvent| {
                        let effective_x = if is_rtl {
                            e.view_width - e.local_x
                        } else {
                            e.local_x
                        };
                        let new_val = value_from_pointer(
                            effective_x,
                            e.view_width,
                            thumb_radius,
                            min,
                            max,
                            step,
                        );
                        value_signal.set(new_val);
                        if let Some(ref cb) = on_change {
                            cb(new_val);
                        }
                        EventResult::ConsumeAndCapture
                    }
                })
                .on_pointer_move({
                    let value_signal = value_signal.clone();
                    let on_change = on_change.clone();
                    move |e: &PointerEvent| {
                        if e.buttons_down & 1 != 0 {
                            let effective_x = if is_rtl {
                                e.view_width - e.local_x
                            } else {
                                e.local_x
                            };
                            let new_val = value_from_pointer(
                                effective_x,
                                e.view_width,
                                thumb_radius,
                                min,
                                max,
                                step,
                            );
                            value_signal.set(new_val);
                            if let Some(ref cb) = on_change {
                                cb(new_val);
                            }
                        }
                        EventResult::Propagate
                    }
                })
                .on_pointer_up(|_: &PointerEvent| EventResult::Release)
                .on_key_down({
                    let value_signal = value_signal.clone();
                    let on_change = on_change.clone();
                    let unit = if step > 0.0 {
                        step
                    } else {
                        (max - min) * KEY_STEP_FRACTION
                    };
                    let h_unit = if is_rtl { -unit } else { unit };
                    let page = ((max - min) * PAGE_STEP_FRACTION).max(unit);
                    move |e: &KeyEvent| {
                        let current = value_signal.get_untracked();
                        let new_val = match e.key() {
                            Some(Key::Right) => value_from_key(current, h_unit, min, max, step),
                            Some(Key::Left) => value_from_key(current, -h_unit, min, max, step),
                            Some(Key::Up) => value_from_key(current, unit, min, max, step),
                            Some(Key::Down) => value_from_key(current, -unit, min, max, step),
                            Some(Key::PageUp) => value_from_key(current, page, min, max, step),
                            Some(Key::PageDown) => value_from_key(current, -page, min, max, step),
                            Some(Key::Home) => min,
                            Some(Key::End) => max,
                            _ => return EventResult::Propagate,
                        };
                        // The key was the slider's either way; only a value
                        // that actually moved is worth telling the app about.
                        if new_val != current {
                            value_signal.set(new_val);
                            if let Some(ref cb) = on_change {
                                cb(new_val);
                            }
                        }
                        EventResult::Consume
                    }
                });
        }

        {
            // The position and its range, which is what a platform announces
            // as a proportion; the slider's name comes from `.label(...)`, the
            // caption beside it (`field`, `form().field`), or the caller.
            container = container
                .role(Role::Slider)
                .a11y_number(current_value as f64, min as f64..=max as f64)
                .a11y_disabled(disabled);
            if let Some(ref lbl) = self.label
                && !lbl.is_empty()
            {
                container = container.label(lbl);
            }
        }

        container
    }
}

impl From<Slider> for View {
    fn from(slider: Slider) -> Self {
        slider.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates an interactive slider bound to the given signal.
///
/// Click anywhere on the track to seek, or drag the thumb to scrub.
/// The signal is updated in real time during drag.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::slider;
/// use lumina::Signal;
///
/// let volume = Signal::new(50.0_f32);
///
/// let view = slider(&volume)
///     .key("volume")
///     .range(0.0, 100.0)
///     .build();
/// ```
pub fn slider(value: &Signal<f32>) -> Slider {
    Slider::new(value)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{FrostedTheme, ObsidianTheme};

    /// A first frame is correct: the thumb sits at the signal's value from
    /// the build alone, with no interaction or animation tick.
    #[test]
    fn thumb_sits_at_the_value_on_first_layout() {
        use lumina::ViewTree;
        let value = Signal::new(0.75);
        let view = slider(&value).range(0.0, 1.0).key("s").build();
        let root = View::new()
            .style(Style::new().column().width(400.0).height(100.0))
            .child(view);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 100.0).expect("layout");
        let (_, thumb) = tree.view_by_key("s__thumb").expect("thumb is keyed");
        let radius = thumb.width / 2.0;
        // The track runs from one thumb radius in to one radius short of the
        // far edge, so the thumb's centre is 75% of the way along it.
        let expected = radius + 0.75 * (400.0 - 2.0 * radius);
        let centre = thumb.x + radius;
        assert!(
            (centre - expected).abs() < 0.5,
            "thumb centre {centre}, expected {expected}"
        );
    }

    /// A slider keyed `s` at 75% in a 400×100 column, and the state its
    /// springs live in, after a first layout.
    fn slider_in(theme: &dyn Theme) -> (lumina::ViewTree, lumina::InteractionContext) {
        let value = Signal::new(0.75);
        let view = slider(&value).theme(theme).range(0.0, 1.0).key("s").build();
        let root = View::new()
            .style(Style::new().column().width(400.0).height(100.0))
            .child(view);
        let mut tree = lumina::ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 100.0).expect("layout");
        (tree, lumina::InteractionContext::new())
    }

    /// Delivers a pointer event on the slider's track at 10%, well clear of
    /// the thumb at 75%, and lets the springs it moves finish.
    fn pointer_on_the_track(
        tree: &mut lumina::ViewTree,
        state: &mut lumina::InteractionContext,
        kind: lumina::PointerEventKind,
    ) {
        let (_, slider) = tree.view_by_key("s").expect("slider is keyed");
        let event = lumina::PointerEvent::new(
            slider.x + slider.width * 0.1,
            slider.y + slider.height / 2.0,
        );
        tree.handle_pointer_event(state, event, kind);
        state.init_animations_from_tree(tree, lumina::Transition::default());
        state.settle_animations();
    }

    /// The container takes the press wherever it lands, and the thumb shows
    /// it: held down the thumb takes its pressed look, and the release lets
    /// it go.
    #[test]
    fn a_press_on_the_track_depresses_the_thumb() {
        use lumina::PointerEventKind::{Down, Up};
        let (mut tree, mut state) = slider_in(&FrostedTheme::new());
        let pressed = |state: &lumina::InteractionContext| {
            let springs = state.get_animation("s__thumb").expect("thumb springs");
            springs.pressed().position()
        };

        pointer_on_the_track(&mut tree, &mut state, Down);
        assert_eq!(pressed(&state), 1.0, "held down");

        pointer_on_the_track(&mut tree, &mut state, Up);
        assert_eq!(pressed(&state), 0.0, "released");
    }

    /// A theme's hover look for the thumb is its look while the pointer is
    /// over the slider: the thumb itself takes no pointer events.
    #[test]
    fn the_pointer_on_the_slider_gives_the_thumb_its_hover_look() {
        use crate::theme::HighContrastTheme;
        let theme = HighContrastTheme::new();
        assert!(
            theme.slider().thumb.hover.is_some(),
            "high contrast gives the thumb a hover look"
        );
        let (mut tree, mut state) = slider_in(&theme);

        pointer_on_the_track(&mut tree, &mut state, lumina::PointerEventKind::Move);
        let springs = state.get_animation("s__thumb").expect("thumb springs");
        assert_eq!(springs.hover().position(), 1.0);

        tree.handle_pointer_event(
            &mut state,
            lumina::PointerEvent::new(390.0, 95.0),
            lumina::PointerEventKind::Move,
        );
        state.settle_animations();
        let springs = state.get_animation("s__thumb").expect("thumb springs");
        assert_eq!(
            springs.hover().position(),
            0.0,
            "the pointer left the slider"
        );
    }

    /// The slider takes Tab, and its thumb, the part the keys move, shows it:
    /// keyboard focus draws the one ring a static `.focused(true)` draws, the
    /// thumb's own outline at the theme's offset.
    #[test]
    fn tab_onto_the_slider_rings_its_thumb() {
        use crate::theme::HighContrastTheme;
        use crate::widgets::focus::tests::{assert_tab_draws_the_static_ring, focus_ring};
        let theme = HighContrastTheme::new();
        let value = Signal::new(0.75);
        let build = |focused: bool| {
            slider(&value)
                .theme(&theme)
                .range(0.0, 1.0)
                .key("s")
                .focused(focused)
                .build()
        };

        let (slider, ring) = focus_ring(build(true));
        let thumb = theme.slider().thumb.idle.size;
        assert_eq!(ring.size, [thumb, thumb], "the ring is the thumb's");
        assert!(slider.width > thumb, "and not the slider's");
        assert_eq!(ring.style.outline_offset_val(), theme.focus_ring().offset);

        assert_tab_draws_the_static_ring(build(false), build(true));
    }

    /// A thumb that grows under the pointer takes its ring with it: the ring
    /// is scaled with the thumb, so it stays the theme's offset outside the
    /// thumb's edge at every size.
    #[test]
    fn a_thumb_that_grows_keeps_its_ring_at_the_themes_offset() {
        use crate::theme::HighContrastTheme;
        let theme = HighContrastTheme::new();
        let thumb = &theme.slider().thumb;
        let grown = thumb.hover.as_ref().expect("a hover thumb").size / thumb.idle.size;
        assert!(grown > 1.0, "high contrast grows the hovered thumb");

        let value = Signal::new(0.75);
        let view = slider(&value)
            .theme(&theme)
            .range(0.0, 1.0)
            .key("s")
            .focused(true)
            .build();
        let mut tree = lumina::ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 100.0).expect("layout");
        let mut state = lumina::InteractionContext::new();
        pointer_on_the_track(&mut tree, &mut state, lumina::PointerEventKind::Move);

        let rings: Vec<_> = tree
            .generate_animated_quads(&state)
            .into_iter()
            .filter(|q| q.style.is_outline_only())
            .collect();
        assert_eq!(rings.len(), 1, "one ring");
        assert_eq!(rings[0].style.scale_3d_val(), [grown, grown, 1.0]);
        assert_eq!(
            rings[0].style.outline_offset_val(),
            theme.focus_ring().offset
        );
    }

    #[test]
    fn slider_creates_view() {
        let v = Signal::new(50.0);
        let view = slider(&v).build();
        let _ = view.id();
    }

    #[test]
    fn a_range_given_backwards_is_swapped() {
        let v = Signal::new(0.5);
        let s = slider(&v).range(10.0, 0.0);
        assert_eq!((s.min, s.max), (0.0, 10.0));
        let _ = s.build();
    }

    #[test]
    fn a_range_with_equal_ends_builds_with_the_thumb_at_the_start() {
        let v = Signal::new(5.0);
        let s = slider(&v).range(5.0, 5.0);
        assert_eq!((s.min, s.max), (5.0, 5.0));
        assert_eq!(normalize(5.0, s.min, s.max), 0.0);
        let _ = s.build();
    }

    #[test]
    fn a_nan_end_keeps_the_range_it_had() {
        let v = Signal::new(0.5);
        let s = slider(&v).range(f32::NAN, 10.0);
        assert_eq!((s.min, s.max), (0.0, 10.0));
        // `f32::clamp` panics on a NaN bound.
        assert_eq!(value_from_key(5.0, 20.0, s.min, s.max, 0.0), 10.0);
    }

    #[test]
    fn slider_with_range() {
        let v = Signal::new(0.5);
        let view = slider(&v).range(0.0, 1.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_with_step() {
        let v = Signal::new(25.0);
        let view = slider(&v).range(0.0, 100.0).step(5.0).build();
        let _ = view.id();
    }

    #[test]
    fn slider_disabled() {
        let v = Signal::new(50.0);
        let view = slider(&v).disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_focused() {
        let v = Signal::new(50.0);
        let view = slider(&v).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn slider_dark_theme() {
        let v = Signal::new(50.0);
        let view = slider(&v).theme(&ObsidianTheme::new()).build();
        let _ = view.id();
    }

    #[test]
    fn normalize_works() {
        assert!((normalize(50.0, 0.0, 100.0) - 0.5).abs() < f32::EPSILON);
        assert!((normalize(0.0, 0.0, 100.0)).abs() < f32::EPSILON);
        assert!((normalize(100.0, 0.0, 100.0) - 1.0).abs() < f32::EPSILON);
        assert!((normalize(200.0, 0.0, 100.0) - 1.0).abs() < f32::EPSILON);
        assert!((normalize(-50.0, 0.0, 100.0)).abs() < f32::EPSILON);
        assert!((normalize(5.0, 5.0, 5.0)).abs() < f32::EPSILON);
    }

    #[test]
    fn value_from_pointer_works() {
        let val = value_from_pointer(100.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!((val - 50.0).abs() < 0.1);

        let val = value_from_pointer(10.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!(val.abs() < f32::EPSILON);

        let val = value_from_pointer(190.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!((val - 100.0).abs() < f32::EPSILON);

        let val = value_from_pointer(100.0, 200.0, 10.0, 0.0, 100.0, 10.0);
        assert!((val - 50.0).abs() < f32::EPSILON);

        let val = value_from_pointer(0.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!(val.abs() < f32::EPSILON);

        let val = value_from_pointer(300.0, 200.0, 10.0, 0.0, 100.0, 0.0);
        assert!((val - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn slider_theme_resolves_pressed_override() {
        let td = SliderThemeData::from_theme(&FrostedTheme::new());
        assert!(td.pressed_thumb.is_some());
        let pressed = td.pressed_thumb.unwrap();
        assert!(pressed.size > td.idle_thumb.size);
        assert!(matches!(pressed.material, ThumbMaterial::Glass { .. }));
    }

    #[test]
    fn slider_themes_differ() {
        let light = SliderThemeData::from_theme(&FrostedTheme::new());
        let dark = SliderThemeData::from_theme(&ObsidianTheme::new());
        assert!(
            light.track_bg.linear_r() != dark.track_bg.linear_r()
                || light.track_bg.linear_g() != dark.track_bg.linear_g()
                || light.track_bg.alpha() != dark.track_bg.alpha(),
        );
    }

    #[test]
    fn thumb_override_produces_scale() {
        let idle = ThumbVisuals::solid(20.0, Color::WHITE);
        let pressed = ThumbVisuals::solid(26.0, Color::hex(0xCCCCCC));
        let ovr = thumb_override(&idle, &pressed);
        // scale_3d should be set since sizes differ
        assert!(ovr.scale_3d.is_some());
        let [sx, sy, _] = ovr.scale_3d.unwrap();
        assert!((sx - 1.3).abs() < 0.01);
        assert!((sy - 1.3).abs() < 0.01);
    }

    #[test]
    fn tiny_step_does_not_overflow_to_max() {
        for step in [1e-35_f32, f32::MIN_POSITIVE] {
            let mid = value_from_pointer(100.0, 200.0, 10.0, 0.0, 100.0, step);
            assert!(
                (mid - 50.0).abs() < 0.01,
                "pointer midpoint with step={step:e} landed at {mid}"
            );

            let stepped = value_from_key(50.0, 1.0, 0.0, 100.0, step);
            assert!(
                (stepped - 51.0).abs() < 0.01,
                "key step with step={step:e} landed at {stepped}"
            );
        }
    }

    #[test]
    fn thumb_override_glass_has_backdrop() {
        let idle = ThumbVisuals::solid(20.0, Color::WHITE);
        let pressed = ThumbVisuals::glass(26.0, 10.0, Color::srgba(1.0, 1.0, 1.0, 0.3));
        let ovr = thumb_override(&idle, &pressed);
        assert!(ovr.backdrop_blur.is_some());
        assert!((ovr.backdrop_blur.unwrap() - 10.0).abs() < f32::EPSILON);
    }

    #[test]
    fn slider_label_sets_accessible_name() {
        let val = Signal::new(50.0_f32);
        let unnamed = slider(&val).build();
        assert_eq!(unnamed.a11y().role, Role::Slider);
        assert_eq!(unnamed.a11y().label, None);

        let named = slider(&val).label("Cutaway X").build();
        assert_eq!(named.a11y().role, Role::Slider);
        assert_eq!(named.a11y().label.as_deref(), Some("Cutaway X"));
    }
}
