//! Rotation gesture primitive.
//!
//! [`rotatable`] wraps a [`View`] with alt-drag, keyboard rotation, and a
//! focus-gated rotation handle. The angle is owned by a caller-supplied
//! [`Signal<f32>`]; `rotatable` both reads from and writes to it.
//!
//! # Contract
//!
//! Calling `rotatable(content, angle).build()` produces a new [`View`] that:
//!
//! 1. Applies `.rotate(angle.get())` to `content`, so the wrapped view rotates
//!    reactively as `angle` changes. The `.get()` subscribes the surrounding
//!    reactive scope, so anytime the caller's view rebuilds `rotatable` is
//!    rebuilt too and the rotation tracks.
//! 2. Installs pointer, keyboard, and focus handlers that write to `angle`.
//! 3. When focused and [`show_handle`](Rotatable::show_handle) is enabled,
//!    appends a small circular handle child that the user can grab directly
//!    to rotate the view.
//!
//! # Gestures
//!
//! Three input paths write to the same `Signal<f32>`:
//!
//! 1. **Handle drag** (appears when focused) — primary-button down on the
//!    handle claims the rotation gesture; no modifier required.
//! 2. **Alt + primary drag** anywhere in the view body — claims the same
//!    gesture without needing the handle. Plain (non-Alt) drags propagate
//!    so outer wrappers like `draggable` see them.
//! 3. **Keyboard** (when the view has keyboard focus) — `ArrowLeft` /
//!    `ArrowRight` rotate by [`key_step_degrees`], `Shift + Arrow` multiplies
//!    by [`key_shift_multiplier`], `0` resets to `0.0`.
//!
//! Lumina's keyboard dispatch already routes `on_key_down` only to the
//! focused view, so keyboard rotation implicitly requires focus without
//! extra gating.
//!
//! # Snap
//!
//! Drag gestures can snap to a fixed angular step via [`snap_degrees`]. With
//! the default [`snap_on_shift`] policy, snap engages only while Shift is
//! held during the drag — matching Figma / Sketch / Keynote / PowerPoint.
//! Call [`snap_always`] to snap unconditionally. Snap has no effect on the
//! keyboard path, which is already discrete via [`key_step_degrees`].
//!
//! [`snap_degrees`]: Rotatable::snap_degrees
//! [`snap_on_shift`]: Rotatable::snap_on_shift
//! [`snap_always`]: Rotatable::snap_always
//!
//! [`key_step_degrees`]: Rotatable::key_step_degrees
//! [`key_shift_multiplier`]: Rotatable::key_shift_multiplier
//!
//! # Example
//!
//! ```ignore
//! let angle = Signal::new(0.0_f32);
//!
//! let shape = View::new().style(Style::new().size(200.0, 120.0));
//!
//! rotatable(shape, angle.clone()).build()
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use lumina::api::events::{KeyEvent, PointerEvent};
use lumina::api::shortcuts::Key;
use lumina::{Color, EventResult, Position, Signal, Style, View};

use crate::theme::{Theme, ThemeContext};

/// A boxed pointer handler, as stored on a [`View`]'s handler slots.
type PointerHandler = Box<dyn Fn(&PointerEvent) -> EventResult>;

/// Smallest angle change that triggers a signal write. Writes below this
/// threshold would cause redraw churn without any visible difference
/// (~0.03° ≈ sub-pixel rotation on a 2000px view).
const EPSILON_RAD: f32 = 5.0e-4;

/// Diameter of the rotation handle in logical pixels.
const HANDLE_SIZE: f32 = 12.0;

/// Vertical distance from the content's top edge to the handle's center.
/// Positive moves the handle outward (above the content).
const HANDLE_OFFSET: f32 = 20.0;

// =============================================================================
// Angle math (pure, unit-tested)
// =============================================================================

/// Shortest-path angular delta from `prev` to `curr`, in `[-π, π]`.
///
/// Without wraparound handling, a gesture that crosses `±π` reads as a ~2π
/// jump. This returns the signed delta along the shorter arc so the written
/// angle tracks pointer motion continuously.
#[inline]
fn shortest_path_delta(prev: f32, curr: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    ((curr - prev + PI).rem_euclid(TAU)) - PI
}

/// Pointer angle about the center of a view of size `(w, h)`, given local coords.
#[inline]
fn pointer_angle(local_x: f32, local_y: f32, w: f32, h: f32) -> f32 {
    (local_y - h * 0.5).atan2(local_x - w * 0.5)
}

/// Round `angle` to the nearest multiple of `step_rad`.
///
/// Used by the drag path to implement snap-to-increment. Idempotent:
/// `snap_to_step(snap_to_step(a, s), s) == snap_to_step(a, s)`.
#[inline]
fn snap_to_step(angle: f32, step_rad: f32) -> f32 {
    (angle / step_rad).round() * step_rad
}

/// Drag-time snap configuration.
///
/// Zero-sized when snap is disabled; cheap to pass by value into handlers.
#[derive(Debug, Clone, Copy)]
struct SnapConfig {
    /// Snap increment in radians, or `None` for free rotation.
    step_rad: Option<f32>,
    /// When true, snap applies unconditionally. When false, snap engages only
    /// while Shift is held during the drag.
    always: bool,
}

impl SnapConfig {
    const DISABLED: Self = Self {
        step_rad: None,
        always: false,
    };

    /// Apply snap to a candidate angle given the current Shift modifier state.
    #[inline]
    fn apply(&self, angle: f32, shift_held: bool) -> f32 {
        match self.step_rad {
            Some(step) if self.always || shift_held => snap_to_step(angle, step),
            _ => angle,
        }
    }
}

// =============================================================================
// Gesture state
// =============================================================================

#[derive(Default)]
struct GestureState {
    /// True while a rotation gesture is in progress.
    active: bool,
    /// Angle at the moment the gesture began.
    start_rotation: f32,
    /// `atan2(local - center)` at the moment the gesture began.
    start_pointer_angle: f32,
}

/// Theme colors captured at build time for the rotation handle.
#[derive(Debug, Clone, Copy)]
struct HandleColors {
    /// Fill color of the handle dot (and the thin leader line to the view edge).
    accent: Color,
    /// Border color on the handle dot (a thin outline so it reads on any backdrop).
    border: Color,
}

impl HandleColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let focus = theme.focus_ring();
        Self {
            accent: focus.color,
            // Derive a higher-contrast outline by bumping the focus color's alpha.
            // Focus-ring colors are typically partly transparent; a solid outline
            // keeps the handle readable over blurred glass.
            border: focus.color.with_alpha(1.0),
        }
    }
}

// =============================================================================
// Rotatable builder
// =============================================================================

/// Builder for a rotation-gesture wrapper.
///
/// Construct via [`rotatable`]. See the [module docs](self) for the contract
/// and gesture semantics.
pub struct Rotatable {
    content: View,
    angle: Signal<f32>,
    focused: Signal<bool>,
    key_step_degrees: f32,
    key_shift_multiplier: f32,
    alt_drag: bool,
    show_handle: bool,
    snap: SnapConfig,
    colors: Option<HandleColors>,
    on_start: Option<Box<dyn Fn(f32)>>,
    on_change: Option<Box<dyn Fn(f32)>>,
    on_end: Option<Box<dyn Fn(f32)>>,
}

/// Wrap `content` with rotation gestures bound to `angle`.
///
/// Returns a [`Rotatable`] builder; call [`Rotatable::build`] to produce the
/// final [`View`]. See the [module docs](self) for details.
pub fn rotatable(content: View, angle: Signal<f32>) -> Rotatable {
    Rotatable {
        content,
        angle,
        // The focused signal is persistent state on the builder (per the
        // pattern in widgets/menu.rs: signals created inside build() would be
        // replaced on every reactive rebuild, losing focus state mid-gesture).
        focused: Signal::new(false),
        key_step_degrees: 1.0,
        key_shift_multiplier: 15.0,
        alt_drag: true,
        show_handle: true,
        snap: SnapConfig::DISABLED,
        colors: None,
        on_start: None,
        on_change: None,
        on_end: None,
    }
}

impl Rotatable {
    /// Rotation step in degrees for Left/Right arrow keys. Default: 1°.
    pub fn key_step_degrees(mut self, degrees: f32) -> Self {
        self.key_step_degrees = degrees;
        self
    }

    /// Multiplier applied to the key step when Shift is held. Default: 15×.
    pub fn key_shift_multiplier(mut self, mult: f32) -> Self {
        self.key_shift_multiplier = mult;
        self
    }

    /// Enable/disable alt-drag rotation. Default: true.
    ///
    /// When disabled, rotation requires the handle or the keyboard.
    pub fn alt_drag(mut self, enabled: bool) -> Self {
        self.alt_drag = enabled;
        self
    }

    /// Show the rotation handle above the content when focused. Default: true.
    pub fn show_handle(mut self, show: bool) -> Self {
        self.show_handle = show;
        self
    }

    /// Snap drag rotation to multiples of `degrees` while Shift is held.
    ///
    /// Passing `0.0` or a negative value disables snap. The keyboard path is
    /// unaffected — it's already discrete via [`key_step_degrees`].
    ///
    /// Call [`snap_always`](Self::snap_always) after this to make snap
    /// unconditional instead of Shift-gated.
    ///
    /// [`key_step_degrees`]: Self::key_step_degrees
    pub fn snap_degrees(mut self, degrees: f32) -> Self {
        self.snap.step_rad = if degrees > 0.0 {
            Some(degrees.to_radians())
        } else {
            None
        };
        self
    }

    /// Explicit default: snap engages only while Shift is held during a drag.
    ///
    /// This is the default after [`snap_degrees`] is called, so you usually
    /// don't need to invoke this method. It's here for readability when
    /// switching from [`snap_always`].
    ///
    /// [`snap_degrees`]: Self::snap_degrees
    /// [`snap_always`]: Self::snap_always
    pub fn snap_on_shift(mut self) -> Self {
        self.snap.always = false;
        self
    }

    /// Make snap engage unconditionally for drags (ignoring Shift).
    ///
    /// No effect unless [`snap_degrees`](Self::snap_degrees) was also called.
    pub fn snap_always(mut self) -> Self {
        self.snap.always = true;
        self
    }

    /// Use the given theme's focus-ring color for the handle.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(HandleColors::from_theme(theme));
        self
    }

    /// Callback fired at the start of a drag gesture with the starting angle.
    pub fn on_rotate_start(mut self, f: impl Fn(f32) + 'static) -> Self {
        self.on_start = Some(Box::new(f));
        self
    }

    /// Callback fired whenever the angle changes (drag or keyboard).
    pub fn on_rotate_change(mut self, f: impl Fn(f32) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Callback fired when a drag gesture ends with the final angle.
    pub fn on_rotate_end(mut self, f: impl Fn(f32) + 'static) -> Self {
        self.on_end = Some(Box::new(f));
        self
    }

    /// Build the wrapped [`View`].
    pub fn build(self) -> View {
        let Rotatable {
            content,
            angle,
            focused,
            key_step_degrees,
            key_shift_multiplier,
            alt_drag,
            show_handle,
            snap,
            colors,
            on_start,
            on_change,
            on_end,
        } = self;

        let colors =
            colors.unwrap_or_else(|| HandleColors::from_theme(&*ThemeContext::current_theme()));
        let key_step_rad = key_step_degrees.to_radians();

        // Shared gesture state — pointer_down/move/up all need to see the
        // same capture. Signal<f32> is Rc-cloneable on its own but the start
        // angles aren't reactive, so they live in a RefCell.
        let state: Rc<RefCell<GestureState>> = Rc::new(RefCell::new(GestureState::default()));

        // Share callbacks between body and handle drag paths.
        let on_start = on_start.map(Rc::new);
        let on_change = on_change.map(Rc::new);
        let on_end = on_end.map(Rc::new);

        // .get() subscriptions — touching these makes the surrounding reactive
        // scope re-build when either signal changes.
        let current_angle = angle.get();
        let is_focused = focused.get();

        let mut view = content.rotate(current_angle);

        // Wire the gesture handlers onto the caller's view. Order doesn't
        // matter — View's event registration is commutative.
        view = install_focus_handlers(view, focused.clone());
        if alt_drag {
            view = install_body_drag_handlers(
                view,
                angle.clone(),
                state.clone(),
                snap,
                on_start.clone(),
                on_change.clone(),
                on_end.clone(),
            );
        }
        view = install_key_handler(
            view,
            angle.clone(),
            key_step_rad,
            key_shift_multiplier,
            on_change.clone(),
        );

        // Handle appears only when focused — gating at build time via the
        // focused.get() read above. Toggling the signal re-enters build().
        if show_handle && is_focused {
            view = view.child(build_handle(
                colors, angle, state, snap, on_start, on_change, on_end,
            ));
        }

        view
    }
}

impl From<Rotatable> for View {
    fn from(r: Rotatable) -> View {
        r.build()
    }
}

// =============================================================================
// Handler installation
// =============================================================================

fn install_focus_handlers(mut view: View, focused: Signal<bool>) -> View {
    // Chain any focus handlers the caller already set — same composition
    // rule as the pointer handlers: wrapping must not silently replace the
    // content's own behavior (e.g. a canvas that selects on focus).
    let (prior_focus, prior_blur) = match view.handlers_mut() {
        Some(h) => (h.on_focus.take(), h.on_blur.take()),
        None => (None, None),
    };
    let focused_on = focused.clone();
    let focused_off = focused;
    view.on_focus(move || {
        focused_on.set(true);
        match prior_focus {
            Some(ref prior) => prior(),
            None => EventResult::Propagate,
        }
    })
    .on_blur(move || {
        focused_off.set(false);
        match prior_blur {
            Some(ref prior) => prior(),
            None => EventResult::Propagate,
        }
    })
}

fn install_body_drag_handlers(
    mut view: View,
    angle: Signal<f32>,
    state: Rc<RefCell<GestureState>>,
    snap: SnapConfig,
    on_start: Option<Rc<Box<dyn Fn(f32)>>>,
    on_change: Option<Rc<Box<dyn Fn(f32)>>>,
    on_end: Option<Rc<Box<dyn Fn(f32)>>>,
) -> View {
    // Capture any pointer handlers the caller already set on the content so
    // non-rotate pointer events continue to reach them. Without this,
    // wrapping a view that has its own drag/click handlers silently
    // replaces them — composition (e.g. plain-drag move + Alt+drag rotate
    // on the same view) breaks.
    let (prior_down, prior_move, prior_up) = take_pointer_handlers(&mut view);

    let state_down = state.clone();
    let angle_down = angle.clone();
    let on_start_down = on_start;

    let state_move = state.clone();
    let angle_move = angle;
    let on_change_move = on_change;

    let state_up = state;
    let on_end_up = on_end;

    let angle_up = angle_move.clone();

    view.on_pointer_down(move |e: &PointerEvent| {
        // Alt + primary-button claims rotation; everything else falls through
        // to whatever handler the caller installed before the wrap.
        if e.button == 0 && e.modifiers.alt {
            begin_gesture(&state_down, &angle_down, e, &on_start_down);
            return EventResult::ConsumeAndCapture;
        }
        match prior_down {
            Some(ref prior) => prior(e),
            None => EventResult::Propagate,
        }
    })
    .on_pointer_move(move |e: &PointerEvent| {
        // While a rotate gesture is active, claim pointer_move for ourselves.
        // When inactive, let the prior handler (e.g. a move gesture) drive.
        if state_move.borrow().active {
            update_gesture(&state_move, &angle_move, e, snap, &on_change_move)
        } else {
            match prior_move {
                Some(ref prior) => prior(e),
                None => EventResult::Propagate,
            }
        }
    })
    .on_pointer_up(move |e: &PointerEvent| {
        // If we were rotating, end it and return. Otherwise defer — rotate
        // end logic is a no-op when no gesture was active, so there's no
        // double-fire risk either way.
        let was_active = state_up.borrow().active;
        if was_active {
            return end_gesture(&state_up, &angle_up, &on_end_up);
        }
        match prior_up {
            Some(ref prior) => prior(e),
            None => EventResult::Propagate,
        }
    })
}

/// Takes the three drag-relevant pointer handlers off the view so rotatable
/// can chain them. Returns `(on_pointer_down, on_pointer_move, on_pointer_up)`.
/// If the view has no handlers yet, all three are `None` — the callers fall
/// back to `EventResult::Propagate`.
fn take_pointer_handlers(
    view: &mut View,
) -> (
    Option<PointerHandler>,
    Option<PointerHandler>,
    Option<PointerHandler>,
) {
    match view.handlers_mut() {
        Some(h) => (
            h.on_pointer_down.take(),
            h.on_pointer_move.take(),
            h.on_pointer_up.take(),
        ),
        None => (None, None, None),
    }
}

fn install_key_handler(
    mut view: View,
    angle: Signal<f32>,
    key_step_rad: f32,
    key_shift_multiplier: f32,
    on_change: Option<Rc<Box<dyn Fn(f32)>>>,
) -> View {
    // Chain a caller-installed key handler: keys rotatable doesn't claim
    // (everything but Left/Right/0) fall through to it.
    let prior_key = view.handlers_mut().and_then(|h| h.on_key_down.take());
    view.on_key_down(move |e: &KeyEvent| {
        let fall_through = |e: &KeyEvent| match prior_key {
            Some(ref prior) => prior(e),
            None => EventResult::Propagate,
        };
        let KeyEvent::Down { key, modifiers } = e else {
            return fall_through(e);
        };
        let step = if modifiers.shift {
            key_step_rad * key_shift_multiplier
        } else {
            key_step_rad
        };
        let new_angle = match key {
            Key::Left => angle.get() - step,
            Key::Right => angle.get() + step,
            Key::Num0 => 0.0,
            _ => return fall_through(e),
        };
        write_angle(&angle, new_angle, &on_change);
        EventResult::Consume
    })
}

// =============================================================================
// Handle view
// =============================================================================

/// Build the rotation handle — a small circle positioned above the content's
/// top edge. Clicking it starts a rotation gesture identical to alt-drag,
/// but without the Alt requirement.
///
/// The handle stays axis-aligned (it's a child of the pre-rotation wrapper
/// hierarchy in spirit — in practice it inherits the content's rotation
/// because `.rotate()` applies to the whole subtree). Rotating with the
/// content means the handle visually marks "up" on the rotated frame, which
/// matches tools like Keynote and PowerPoint.
fn build_handle(
    colors: HandleColors,
    angle: Signal<f32>,
    state: Rc<RefCell<GestureState>>,
    snap: SnapConfig,
    on_start: Option<Rc<Box<dyn Fn(f32)>>>,
    on_change: Option<Rc<Box<dyn Fn(f32)>>>,
    on_end: Option<Rc<Box<dyn Fn(f32)>>>,
) -> View {
    let state_down = state.clone();
    let angle_down = angle.clone();
    let on_start_down = on_start;

    let state_move = state.clone();
    let angle_move = angle;
    let on_change_move = on_change;

    let state_up = state;
    let on_end_up = on_end;

    // The handle is absolute-positioned at the top-center of its parent.
    // `left: 50%` + negative `margin_left = -radius` would be ideal, but
    // Lumina's absolute-positioning uses explicit offsets, so we center via
    // `left_percent(0.5)` and a translation by -radius (half the handle).
    // The offset (HANDLE_OFFSET) lifts it above the content top edge.
    let radius = HANDLE_SIZE * 0.5;
    let style = Style::new()
        .position(Position::Absolute)
        .left_percent(0.5)
        .top(-HANDLE_OFFSET - radius)
        .width(HANDLE_SIZE)
        .height(HANDLE_SIZE)
        .corner_radius(radius)
        .translation(-radius, 0.0)
        .background(colors.accent)
        .border(1.0, colors.border);

    let angle_up = angle_move.clone();

    View::new()
        .style(style)
        .on_pointer_down(move |e: &PointerEvent| {
            // Handle drag is unconditional on primary button — the handle is
            // the dedicated rotation affordance, no modifier needed.
            if e.button != 0 {
                return EventResult::Propagate;
            }
            begin_gesture(&state_down, &angle_down, e, &on_start_down);
            EventResult::ConsumeAndCapture
        })
        .on_pointer_move(move |e: &PointerEvent| {
            update_gesture(&state_move, &angle_move, e, snap, &on_change_move)
        })
        .on_pointer_up(move |_: &PointerEvent| end_gesture(&state_up, &angle_up, &on_end_up))
}

// =============================================================================
// Shared gesture logic (extracted so body-drag and handle-drag share math)
// =============================================================================

fn begin_gesture(
    state: &Rc<RefCell<GestureState>>,
    angle: &Signal<f32>,
    e: &PointerEvent,
    on_start: &Option<Rc<Box<dyn Fn(f32)>>>,
) {
    let start_pa = pointer_angle(e.local_x, e.local_y, e.view_width, e.view_height);
    let start_rot = angle.get();
    {
        let mut s = state.borrow_mut();
        s.active = true;
        s.start_rotation = start_rot;
        s.start_pointer_angle = start_pa;
    }
    if let Some(cb) = on_start {
        cb(start_rot);
    }
}

fn update_gesture(
    state: &Rc<RefCell<GestureState>>,
    angle: &Signal<f32>,
    e: &PointerEvent,
    snap: SnapConfig,
    on_change: &Option<Rc<Box<dyn Fn(f32)>>>,
) -> EventResult {
    // `buttons_down & 1` guards against a stale `active` flag if we miss a
    // pointer_up (e.g. the pointer leaves the window mid-gesture).
    let active = { state.borrow().active } && (e.buttons_down & 1) != 0;
    if !active {
        return EventResult::Propagate;
    }
    let curr_pa = pointer_angle(e.local_x, e.local_y, e.view_width, e.view_height);
    let (start_rot, start_pa) = {
        let s = state.borrow();
        (s.start_rotation, s.start_pointer_angle)
    };
    let delta = shortest_path_delta(start_pa, curr_pa);
    let new_angle = snap.apply(start_rot + delta, e.modifiers.shift);
    write_angle(angle, new_angle, on_change);
    EventResult::Consume
}

fn end_gesture(
    state: &Rc<RefCell<GestureState>>,
    angle: &Signal<f32>,
    on_end: &Option<Rc<Box<dyn Fn(f32)>>>,
) -> EventResult {
    let was_active = {
        let mut s = state.borrow_mut();
        let was = s.active;
        s.active = false;
        was
    };
    if was_active {
        if let Some(cb) = on_end {
            cb(angle.get());
        }
        EventResult::Release
    } else {
        EventResult::Propagate
    }
}

fn write_angle(angle: &Signal<f32>, new_angle: f32, on_change: &Option<Rc<Box<dyn Fn(f32)>>>) {
    let prev = angle.get();
    if (new_angle - prev).abs() > EPSILON_RAD {
        angle.set(new_angle);
        if let Some(cb) = on_change {
            cb(new_angle);
        }
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    const ASSERT_EPS: f32 = 1e-5;

    #[test]
    fn shortest_path_identity() {
        assert!((shortest_path_delta(0.0, 0.0)).abs() < ASSERT_EPS);
        assert!((shortest_path_delta(1.0, 1.0)).abs() < ASSERT_EPS);
    }

    #[test]
    fn shortest_path_small_positive() {
        let d = shortest_path_delta(0.1, 0.3);
        assert!((d - 0.2).abs() < ASSERT_EPS);
    }

    #[test]
    fn shortest_path_small_negative() {
        let d = shortest_path_delta(0.3, 0.1);
        assert!((d + 0.2).abs() < ASSERT_EPS);
    }

    #[test]
    fn shortest_path_crosses_pi_forward() {
        // Crossing from just below +π to just above -π should read as a small
        // positive delta, not ~-2π.
        let d = shortest_path_delta(PI - 0.05, -PI + 0.05);
        assert!((d - 0.1).abs() < ASSERT_EPS, "delta = {d}");
    }

    #[test]
    fn shortest_path_crosses_pi_backward() {
        let d = shortest_path_delta(-PI + 0.05, PI - 0.05);
        assert!((d + 0.1).abs() < ASSERT_EPS, "delta = {d}");
    }

    #[test]
    fn shortest_path_opposite_sides_takes_positive_arc() {
        // Exactly ±π/2 either way — rem_euclid returns the nonneg representative,
        // so +π/2 wins over -3π/2 (both are the "same point" modulo 2π).
        let d = shortest_path_delta(0.0, FRAC_PI_2);
        assert!((d - FRAC_PI_2).abs() < ASSERT_EPS);
    }

    #[test]
    fn pointer_angle_cardinals() {
        // View of size 200×100, center at (100, 50).
        // Right of center -> angle ~ 0.
        assert!(pointer_angle(150.0, 50.0, 200.0, 100.0).abs() < ASSERT_EPS);
        // Below center -> angle ~ π/2 (y-down screen coords).
        assert!((pointer_angle(100.0, 80.0, 200.0, 100.0) - FRAC_PI_2).abs() < ASSERT_EPS);
        // Left of center -> angle ~ π (or -π, same point).
        let left = pointer_angle(50.0, 50.0, 200.0, 100.0);
        assert!((left - PI).abs() < ASSERT_EPS || (left + PI).abs() < ASSERT_EPS);
        // Above center -> angle ~ -π/2.
        assert!((pointer_angle(100.0, 20.0, 200.0, 100.0) + FRAC_PI_2).abs() < ASSERT_EPS);
    }

    #[test]
    fn epsilon_gate_filters_subthreshold_writes() {
        // Two values whose difference is below the epsilon gate used in
        // write_angle — callers rely on this threshold being below
        // perceptible single-frame rotation.
        let a = 1.0_f32;
        let b = a + EPSILON_RAD * 0.5;
        assert!((b - a).abs() < EPSILON_RAD);
    }

    // Builder-surface smoke tests: exercise default values and the builder
    // chain. They don't run the handlers (no event loop in unit tests).

    #[test]
    fn builder_defaults_are_sensible() {
        let angle = Signal::new(0.0_f32);
        let r = rotatable(View::new(), angle);
        assert!((r.key_step_degrees - 1.0).abs() < ASSERT_EPS);
        assert!((r.key_shift_multiplier - 15.0).abs() < ASSERT_EPS);
        assert!(r.alt_drag);
        assert!(r.show_handle);
        assert!(!r.focused.get());
    }

    #[test]
    fn builder_overrides_are_honored() {
        let angle = Signal::new(0.0_f32);
        let r = rotatable(View::new(), angle)
            .key_step_degrees(5.0)
            .key_shift_multiplier(4.0)
            .alt_drag(false)
            .show_handle(false);
        assert!((r.key_step_degrees - 5.0).abs() < ASSERT_EPS);
        assert!((r.key_shift_multiplier - 4.0).abs() < ASSERT_EPS);
        assert!(!r.alt_drag);
        assert!(!r.show_handle);
    }

    #[test]
    fn write_angle_respects_epsilon() {
        let angle = Signal::new(1.0_f32);
        let on_change: Option<Rc<Box<dyn Fn(f32)>>> = None;
        // Sub-epsilon write: ignored.
        write_angle(&angle, 1.0 + EPSILON_RAD * 0.5, &on_change);
        assert!((angle.get() - 1.0).abs() < ASSERT_EPS);
        // Super-epsilon write: applied.
        write_angle(&angle, 1.5, &on_change);
        assert!((angle.get() - 1.5).abs() < ASSERT_EPS);
    }

    // --- Snap -------------------------------------------------------------

    #[test]
    fn snap_rounds_to_nearest_step() {
        let step = FRAC_PI_2 * 0.5; // π/4 = 45°
        // Slightly past 0 rounds to 0.
        assert!((snap_to_step(0.1, step)).abs() < ASSERT_EPS);
        // Slightly past π/4 rounds to π/4.
        assert!((snap_to_step(step + 0.01, step) - step).abs() < ASSERT_EPS);
        // Slightly before π/4 rounds to π/4.
        assert!((snap_to_step(step - 0.01, step) - step).abs() < ASSERT_EPS);
        // Negative side mirrors positive.
        assert!((snap_to_step(-step + 0.01, step) + step).abs() < ASSERT_EPS);
    }

    #[test]
    fn snap_is_idempotent() {
        let step = 15.0_f32.to_radians();
        for &angle in &[0.0, 0.3, -1.2, PI - 0.1, -PI + 0.3] {
            let once = snap_to_step(angle, step);
            let twice = snap_to_step(once, step);
            assert!((once - twice).abs() < ASSERT_EPS, "angle = {angle}");
        }
    }

    #[test]
    fn snap_disabled_is_passthrough() {
        let cfg = SnapConfig::DISABLED;
        assert!((cfg.apply(0.37, true) - 0.37).abs() < ASSERT_EPS);
        assert!((cfg.apply(0.37, false) - 0.37).abs() < ASSERT_EPS);
    }

    #[test]
    fn snap_on_shift_engages_only_when_shift_held() {
        let step = 15.0_f32.to_radians();
        let cfg = SnapConfig {
            step_rad: Some(step),
            always: false,
        };
        let angle = step * 2.0 + 0.02; // just past 30°, not yet at a boundary
        // Shift held → snaps.
        let snapped = cfg.apply(angle, true);
        assert!((snapped - step * 2.0).abs() < ASSERT_EPS);
        // No shift → free.
        let free = cfg.apply(angle, false);
        assert!((free - angle).abs() < ASSERT_EPS);
    }

    #[test]
    fn snap_always_ignores_shift() {
        let step = 15.0_f32.to_radians();
        let cfg = SnapConfig {
            step_rad: Some(step),
            always: true,
        };
        let angle = step * 2.0 + 0.02;
        assert!((cfg.apply(angle, true) - step * 2.0).abs() < ASSERT_EPS);
        assert!((cfg.apply(angle, false) - step * 2.0).abs() < ASSERT_EPS);
    }

    #[test]
    fn builder_snap_degrees_enables_shift_gated_snap() {
        let angle = Signal::new(0.0_f32);
        let r = rotatable(View::new(), angle).snap_degrees(15.0);
        let step = 15.0_f32.to_radians();
        assert!(matches!(r.snap.step_rad, Some(s) if (s - step).abs() < ASSERT_EPS));
        assert!(!r.snap.always);
    }

    #[test]
    fn builder_snap_always_requires_snap_degrees_first() {
        let angle = Signal::new(0.0_f32);
        // snap_always alone doesn't enable snap; step is None, so apply is passthrough.
        let r = rotatable(View::new(), angle).snap_always();
        assert!(r.snap.step_rad.is_none());
        assert!(r.snap.always);
        assert!((r.snap.apply(0.37, true) - 0.37).abs() < ASSERT_EPS);
    }

    #[test]
    fn builder_snap_degrees_zero_or_negative_disables() {
        let angle = Signal::new(0.0_f32);
        let r0 = rotatable(View::new(), angle.clone()).snap_degrees(0.0);
        assert!(r0.snap.step_rad.is_none());
        let r_neg = rotatable(View::new(), angle).snap_degrees(-5.0);
        assert!(r_neg.snap.step_rad.is_none());
    }

    #[test]
    fn builder_snap_on_shift_flips_back_from_always() {
        let angle = Signal::new(0.0_f32);
        let r = rotatable(View::new(), angle)
            .snap_degrees(15.0)
            .snap_always()
            .snap_on_shift();
        assert!(r.snap.step_rad.is_some());
        assert!(!r.snap.always);
    }

    // --- Handler composition ---------------------------------------------
    //
    // Rotatable captures prior pointer_down / _move / _up handlers so
    // callers can layer a plain-drag gesture (e.g. drag-to-move on a
    // canvas) on the same view. Alt+drag still rotates; everything else
    // falls through to the prior handler.

    use lumina::api::events::Modifiers;
    use std::cell::Cell;

    fn pd(button: u8, alt: bool) -> PointerEvent {
        PointerEvent {
            button,
            modifiers: Modifiers {
                alt,
                ..Modifiers::default()
            },
            buttons_down: if button == 0 { 1 } else { 0 },
            view_width: 200.0,
            view_height: 100.0,
            local_x: 150.0,
            local_y: 50.0,
            ..PointerEvent::default()
        }
    }

    #[test]
    fn rotatable_forwards_plain_pointer_down_to_prior_handler() {
        let prior_fired = Rc::new(Cell::new(0u32));
        let fired = prior_fired.clone();
        let content = View::new().on_pointer_down(move |_e: &PointerEvent| {
            fired.set(fired.get() + 1);
            EventResult::Consume
        });

        let angle = Signal::new(0.0_f32);
        let wrapped = rotatable(content, angle).show_handle(false).build();
        let handlers = wrapped.handlers().expect("rotatable installs handlers");
        let on_down = handlers
            .on_pointer_down
            .as_ref()
            .expect("rotatable installs on_pointer_down");

        // Plain primary-button down: prior handler should fire, returning Consume.
        let result = on_down(&pd(0, false));
        assert_eq!(result, EventResult::Consume);
        assert_eq!(prior_fired.get(), 1);
    }

    #[test]
    fn rotatable_claims_alt_drag_without_forwarding() {
        let prior_fired = Rc::new(Cell::new(0u32));
        let fired = prior_fired.clone();
        let content = View::new().on_pointer_down(move |_e: &PointerEvent| {
            fired.set(fired.get() + 1);
            EventResult::Consume
        });

        let angle = Signal::new(0.0_f32);
        let wrapped = rotatable(content, angle).show_handle(false).build();
        let handlers = wrapped.handlers().expect("rotatable installs handlers");
        let on_down = handlers
            .on_pointer_down
            .as_ref()
            .expect("rotatable installs on_pointer_down");

        // Alt + primary-button: rotatable claims the gesture; prior does NOT fire.
        let result = on_down(&pd(0, true));
        assert_eq!(result, EventResult::ConsumeAndCapture);
        assert_eq!(prior_fired.get(), 0);
    }

    #[test]
    fn rotatable_without_prior_propagates_plain_pointer_down() {
        let angle = Signal::new(0.0_f32);
        // No on_pointer_down on content.
        let wrapped = rotatable(View::new(), angle).show_handle(false).build();
        let handlers = wrapped.handlers().expect("rotatable installs handlers");
        let on_down = handlers.on_pointer_down.as_ref().unwrap();
        assert_eq!(on_down(&pd(0, false)), EventResult::Propagate);
    }
}
