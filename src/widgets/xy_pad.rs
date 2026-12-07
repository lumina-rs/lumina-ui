//! 2D pad for editing a pair of values by direct manipulation.
//!
//! An `xy_pad` is the two-dimensional sibling of [`slider`](super::slider):
//! a square region where the pointer position maps linearly onto two value
//! ranges — click anywhere to jump, drag to scrub, arrow keys to nudge
//! while focused. The canonical consumer is a light-position control
//! (x/y in normalized space), but any value pair works (pan/tilt,
//! attack/decay, warmth/brightness).
//!
//! The caller owns both `Signal<f32>`s — the pad reads them each build
//! (so external writes, e.g. presets, move the dot) and writes them
//! during interaction. Like [`slider`](super::slider), a stable
//! [`key`](XyPad::key) is required for pointer capture to survive
//! rebuilds triggered by the pad's own writes.
//!
//! # Example
//!
//! ```ignore
//! let x = Signal::new(0.5_f32);
//! let y = Signal::new(0.0_f32);
//!
//! let pad = xy_pad(&x, &y)
//!     .key("light-pos")
//!     .range_x(0.0, 1.0)
//!     .range_y(-1.0, 1.0)
//!     .label("Light position")
//!     .build();
//! ```

use std::rc::Rc;

use lumina::{
    Color, CursorStyle, EventResult, Key, KeyEvent, PointerEvent, Position, Radius, Signal, Style,
    Transition, View,
};

use lumina::Role;

use crate::theme::ThemeContext;

use super::generate_widget_key;

/// Default pad edge length. Sized to sit in a property-inspector pane
/// while leaving enough travel for precise adjustment.
const DEFAULT_SIZE: f32 = 120.0;
/// Indicator dot diameter.
const DOT_SIZE: f32 = 12.0;
/// Arrow-key nudge as a fraction of each axis range.
const KEY_STEP_FRACTION: f32 = 0.02;
/// Shift multiplies the arrow-key nudge by this factor.
const KEY_SHIFT_MULTIPLIER: f32 = 5.0;

/// Creates a 2D pad bound to two value signals.
///
/// Screen-right increases `x`, screen-down increases `y` (matching
/// normalized texture/light coordinates). Both ranges default to 0..1.
pub fn xy_pad(x: &Signal<f32>, y: &Signal<f32>) -> XyPad {
    XyPad::new(x, y)
}

/// Builder for [`xy_pad`].
pub struct XyPad {
    x: Signal<f32>,
    y: Signal<f32>,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
    size: f32,
    disabled: bool,
    on_change: Option<Rc<dyn Fn(f32, f32)>>,
    label: Option<String>,
    key: String,
}

impl XyPad {
    fn new(x: &Signal<f32>, y: &Signal<f32>) -> Self {
        Self {
            x: x.clone(),
            y: y.clone(),
            min_x: 0.0,
            max_x: 1.0,
            min_y: 0.0,
            max_y: 1.0,
            size: DEFAULT_SIZE,
            disabled: false,
            on_change: None,
            label: None,
            key: generate_widget_key("xy_pad"),
        }
    }

    /// Sets the horizontal value range (default: 0..1).
    pub fn range_x(mut self, min: f32, max: f32) -> Self {
        debug_assert!(
            min < max,
            "xy_pad range_x: min ({min}) must be less than max ({max})"
        );
        if min <= max {
            self.min_x = min;
            self.max_x = max;
        } else {
            self.min_x = max;
            self.max_x = min;
        }
        self
    }

    /// Sets the vertical value range (default: 0..1). The range minimum is
    /// at the pad's top edge — screen-down increases the value.
    pub fn range_y(mut self, min: f32, max: f32) -> Self {
        debug_assert!(
            min < max,
            "xy_pad range_y: min ({min}) must be less than max ({max})"
        );
        if min <= max {
            self.min_y = min;
            self.max_y = max;
        } else {
            self.min_y = max;
            self.max_y = min;
        }
        self
    }

    /// Sets the pad's edge length in pixels (default: 120). Pads are square.
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// Sets a stable key (required for pointer capture across rebuilds).
    ///
    /// Each pad should have a unique, stable key so drags survive the view
    /// tree rebuilds its own signal writes trigger.
    pub fn key(mut self, key: &str) -> Self {
        self.key = key.to_owned();
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the accessibility label (default: "XY pad").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Registers a callback invoked with `(x, y)` when either value changes.
    pub fn on_change<F: Fn(f32, f32) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the pad `View`.
    pub fn build(self) -> View {
        let theme = ThemeContext::current_theme();
        let colors = theme.colors();
        let focus = theme.focus_ring();
        let radius = theme.radii().md;

        let Self {
            x,
            y,
            min_x,
            max_x,
            min_y,
            max_y,
            size,
            disabled,
            on_change,
            label,
            key,
        } = self;

        // `.get()` subscribes the enclosing build scope so external writes
        // (preset buttons, reseeds) move the dot.
        let cur_x = x.get();
        let cur_y = y.get();
        let norm_x = normalize(cur_x, min_x, max_x);
        let norm_y = normalize(cur_y, min_y, max_y);

        // The dot's center travels inside an inset track within the padding
        // box (inside the 1 px border) so it never overhangs or touches the
        // border — same convention as the slider thumb.
        const BORDER_WIDTH: f32 = 1.0;
        let inner = (size - 2.0 * BORDER_WIDTH).max(0.0);
        let dot_radius = DOT_SIZE / 2.0;
        let travel = (inner - DOT_SIZE).max(0.0);
        let dot_left = norm_x * travel;
        let dot_top = norm_y * travel;

        let mut pad_style = Style::new()
            .size(size, size)
            .position(Position::Relative)
            .background(colors.background)
            .border(BORDER_WIDTH, colors.border)
            .corner_radius(Radius::Px(radius));

        if disabled {
            pad_style = pad_style.opacity(0.5);
        } else {
            pad_style = pad_style.cursor(CursorStyle::Crosshair);
        }

        // Center guides — a faint crosshair marking the midpoint of each
        // range, so "centered" is visible at a glance. Deliberately weaker
        // than the pad's border: the guides are reference marks, not
        // structure.
        let guide_color = colors.border.with_alpha(0.12);
        let h_guide = View::new().style(
            Style::new()
                .position(Position::Absolute)
                .left(0.0)
                .top(inner / 2.0 - 0.5)
                .size(inner, 1.0)
                .background(guide_color)
                .pointer_events(false),
        );
        let v_guide = View::new().style(
            Style::new()
                .position(Position::Absolute)
                .left(inner / 2.0 - 0.5)
                .top(0.0)
                .size(1.0, inner)
                .background(guide_color)
                .pointer_events(false),
        );

        let dot = View::new().style(
            Style::new()
                .position(Position::Absolute)
                .left(dot_left)
                .top(dot_top)
                .size(DOT_SIZE, DOT_SIZE)
                .corner_radius(Radius::Px(dot_radius))
                .background(colors.primary)
                .border(1.5, Color::WHITE.with_alpha(0.9))
                .pointer_events(false),
        );

        let mut pad = View::new()
            .key(key)
            .style(pad_style)
            .transition(Transition::SNAPPY)
            .children(vec![h_guide, v_guide, dot]);

        // Neither vocabulary has a two-axis control: a pair of nested sliders
        // would claim a keyboard model this does not have, so it stays a group
        // whose value says where the dot is.
        pad = pad
            .role(Role::Group)
            .label(label.as_deref().unwrap_or("XY pad"))
            .a11y_value(format!("x {cur_x:.2}, y {cur_y:.2}"))
            .a11y_disabled(disabled);

        if disabled {
            return pad;
        }

        let write = {
            let x = x.clone();
            let y = y.clone();
            let on_change = on_change.clone();
            move |new_x: f32, new_y: f32| {
                x.set(new_x);
                y.set(new_y);
                if let Some(ref cb) = on_change {
                    cb(new_x, new_y);
                }
            }
        };

        let write_from_pointer = {
            let write = write.clone();
            move |e: &PointerEvent| {
                let inset = dot_radius + BORDER_WIDTH;
                let new_x = value_from_local(e.local_x, e.view_width, inset, min_x, max_x);
                let new_y = value_from_local(e.local_y, e.view_height, inset, min_y, max_y);
                write(new_x, new_y);
            }
        };

        pad = pad
            .focusable(true)
            .tab_index(0)
            .focused_style(
                lumina::StyleOverride::new()
                    .outline(focus.width, focus.color)
                    .outline_offset(focus.offset),
            )
            .on_pointer_down({
                let write_from_pointer = write_from_pointer.clone();
                move |e: &PointerEvent| {
                    write_from_pointer(e);
                    EventResult::ConsumeAndCapture
                }
            })
            .on_pointer_move(move |e: &PointerEvent| {
                if e.buttons_down & 1 != 0 {
                    write_from_pointer(e);
                }
                EventResult::Propagate
            })
            .on_pointer_up(|_: &PointerEvent| EventResult::Release)
            .on_key_down({
                let x = x.clone();
                let y = y.clone();
                move |e: &KeyEvent| {
                    let (dx, dy) = match e.key() {
                        Some(Key::Left) => (-1.0, 0.0),
                        Some(Key::Right) => (1.0, 0.0),
                        Some(Key::Up) => (0.0, -1.0),
                        Some(Key::Down) => (0.0, 1.0),
                        _ => return EventResult::Propagate,
                    };
                    let mult = if e.modifiers().shift {
                        KEY_SHIFT_MULTIPLIER
                    } else {
                        1.0
                    };
                    let step_x = (max_x - min_x) * KEY_STEP_FRACTION * mult;
                    let step_y = (max_y - min_y) * KEY_STEP_FRACTION * mult;
                    let new_x = (x.get_untracked() + dx * step_x).clamp(min_x, max_x);
                    let new_y = (y.get_untracked() + dy * step_y).clamp(min_y, max_y);
                    write(new_x, new_y);
                    EventResult::Consume
                }
            });

        pad
    }
}

impl From<XyPad> for View {
    fn from(pad: XyPad) -> Self {
        pad.build()
    }
}

/// Normalizes `value` into 0..1 within `[min, max]`, clamped.
fn normalize(value: f32, min: f32, max: f32) -> f32 {
    if (max - min).abs() < f32::EPSILON {
        0.0
    } else {
        ((value - min) / (max - min)).clamp(0.0, 1.0)
    }
}

/// Converts a local pointer coordinate along one axis to a value.
///
/// The dot's center travels in `[dot_radius, extent - dot_radius]`; the
/// pointer position maps linearly across that inset track and clamps at
/// the ends, matching the slider's thumb convention.
fn value_from_local(local: f32, extent: f32, dot_radius: f32, min: f32, max: f32) -> f32 {
    let track = extent - 2.0 * dot_radius;
    if track <= 0.0 {
        return min;
    }
    let norm = ((local - dot_radius) / track).clamp(0.0, 1.0);
    min + norm * (max - min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_from_local_maps_track_ends_and_center() {
        // 120px pad, 6px dot radius → track spans 6..114.
        assert_eq!(value_from_local(6.0, 120.0, 6.0, 0.0, 1.0), 0.0);
        assert_eq!(value_from_local(114.0, 120.0, 6.0, 0.0, 1.0), 1.0);
        let mid = value_from_local(60.0, 120.0, 6.0, 0.0, 1.0);
        assert!((mid - 0.5).abs() < 1e-6, "center maps to midpoint: {mid}");
    }

    #[test]
    fn value_from_local_clamps_outside_track() {
        assert_eq!(value_from_local(-50.0, 120.0, 6.0, 0.0, 1.0), 0.0);
        assert_eq!(value_from_local(500.0, 120.0, 6.0, 0.0, 1.0), 1.0);
    }

    #[test]
    fn value_from_local_asymmetric_range() {
        // y ∈ [-1, 1]: top edge = -1, center = 0, bottom edge = 1.
        assert_eq!(value_from_local(6.0, 120.0, 6.0, -1.0, 1.0), -1.0);
        let mid = value_from_local(60.0, 120.0, 6.0, -1.0, 1.0);
        assert!(mid.abs() < 1e-6, "center of [-1,1] is 0: {mid}");
        assert_eq!(value_from_local(114.0, 120.0, 6.0, -1.0, 1.0), 1.0);
    }

    #[test]
    fn value_from_local_degenerate_extent_returns_min() {
        assert_eq!(value_from_local(3.0, 10.0, 6.0, 0.0, 1.0), 0.0);
    }

    #[test]
    fn builder_defaults() {
        let x = Signal::new(0.5_f32);
        let y = Signal::new(0.5_f32);
        let pad = xy_pad(&x, &y);
        assert_eq!(pad.min_x, 0.0);
        assert_eq!(pad.max_x, 1.0);
        assert_eq!(pad.min_y, 0.0);
        assert_eq!(pad.max_y, 1.0);
        assert_eq!(pad.size, DEFAULT_SIZE);
        assert!(!pad.disabled);
    }
}
