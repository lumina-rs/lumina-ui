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
//! Keys reach `on_key_down` only from focus on the view or inside it, so
//! keyboard rotation implicitly requires focus without extra gating.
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
use std::collections::HashMap;
use std::rc::Rc;

use lumina::api::events::{KeyEvent, PointerEvent};
use lumina::api::shortcuts::Key;
use lumina::{
    Color, CursorStyle, Dimension, EventResult, Position, Radius, Signal, SignalId, Style,
    StyleOverride, View,
};

use crate::theme::{Theme, ThemeContext};

/// A boxed pointer handler, as stored on a [`View`]'s handler slots.
type PointerHandler = Box<dyn Fn(&PointerEvent) -> EventResult>;

/// Smallest angle change that triggers a signal write. Writes below this
/// threshold would cause redraw churn without any visible difference
/// (~0.03° ≈ sub-pixel rotation on a 2000px view).
const EPSILON_RAD: f32 = 5.0e-4;

/// Diameter of the rotation handle in logical pixels.
const HANDLE_SIZE: f32 = 14.0;

/// Distance from the content's top edge to the handle's center.
/// Positive moves the handle outward (above the content).
const HANDLE_OFFSET: f32 = 22.0;

/// Stroke thickness of the stem connecting the handle knob to the view's top edge.
const STEM_WIDTH: f32 = 1.5;

/// Controls when the rotation handle is displayed on a [`Rotatable`] view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HandleVisibility {
    /// Show the handle only while the view has keyboard or pointer focus.
    #[default]
    WhenFocused,
    /// Always show the handle (for example on a selected canvas element or
    /// dedicated preview card even while focus moves to an inspector).
    Always,
    /// Never show the handle; rotation remains available via Alt/Option+drag
    /// and keyboard shortcuts.
    Never,
}

#[derive(Clone)]
struct RotatableCacheEntry {
    focused: Signal<bool>,
    gesture: Rc<RefCell<GestureState>>,
}

struct CachedEntry {
    value: RotatableCacheEntry,
    touched: bool,
}

thread_local! {
    /// Per-signal rotatable state surviving reactive rebuilds, keyed by the
    /// caller's `angle` [`SignalId`].
    ///
    /// Reactive views rebuild on every `on_focus` or `angle.set(...)` write.
    /// Without caching across rebuilds, `focused` resets to `false` (hiding the
    /// handle) and `GestureState` resets to inactive (stopping a drag on the
    /// first rebuild frame). Untouched entries are evicted in
    /// [`gc_rotatable_caches`] from [`crate::reset_build_ids`].
    static ROTATABLE_CACHE: RefCell<HashMap<SignalId, CachedEntry>> =
        RefCell::new(HashMap::new());
}

fn cached_state(id: SignalId) -> RotatableCacheEntry {
    ROTATABLE_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        let entry = map.entry(id).or_insert_with(|| CachedEntry {
            value: RotatableCacheEntry {
                focused: Signal::new(false),
                gesture: Rc::new(RefCell::new(GestureState::default())),
            },
            touched: true,
        });
        entry.touched = true;
        entry.value.clone()
    })
}

/// Evicts rotatable state entries no build touched since the last collection
/// and clears the touch flags for the next frame.
pub(crate) fn gc_rotatable_caches() {
    ROTATABLE_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        map.retain(|_, entry| entry.touched);
        for entry in map.values_mut() {
            entry.touched = false;
        }
    });
}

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
    /// Set by the handle's `on_pointer_down` before bubbling up to the parent
    /// rotatable view so the parent starts the gesture using its own center
    /// coordinates and holds pointer capture across rebuilds.
    handle_press_pending: bool,
    /// Angle at the moment the gesture began.
    start_rotation: f32,
    /// `atan2(local - center)` at the moment the gesture began.
    start_pointer_angle: f32,
}

/// Theme colors captured at build time for the rotation handle.
#[derive(Debug, Clone, Copy)]
struct HandleColors {
    /// Translucent accent fill used on hover.
    accent_soft: Color,
    /// Solid accent color used for the ring, stem, and pressed fill.
    accent_solid: Color,
    /// High-contrast interior fill for the knob at rest.
    fill: Color,
}

impl HandleColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let focus = theme.focus_ring();
        let solid = focus.color.with_alpha(1.0);
        Self {
            accent_soft: solid.with_alpha(0.25),
            accent_solid: solid,
            fill: Color::WHITE,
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
    key_step_degrees: f32,
    key_shift_multiplier: f32,
    alt_drag: bool,
    handle_visibility: HandleVisibility,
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
        key_step_degrees: 1.0,
        key_shift_multiplier: 15.0,
        alt_drag: true,
        handle_visibility: HandleVisibility::WhenFocused,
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
    ///
    /// Equivalent to `.handle_visibility(HandleVisibility::WhenFocused)` when
    /// `true`, or `HandleVisibility::Never` when `false`.
    pub fn show_handle(mut self, show: bool) -> Self {
        self.handle_visibility = if show {
            HandleVisibility::WhenFocused
        } else {
            HandleVisibility::Never
        };
        self
    }

    /// Control when the rotation handle is shown. Default: [`HandleVisibility::WhenFocused`].
    pub fn handle_visibility(mut self, visibility: HandleVisibility) -> Self {
        self.handle_visibility = visibility;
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
            key_step_degrees,
            key_shift_multiplier,
            alt_drag,
            handle_visibility,
            snap,
            colors,
            on_start,
            on_change,
            on_end,
        } = self;

        let colors =
            colors.unwrap_or_else(|| HandleColors::from_theme(&*ThemeContext::current_theme()));
        let key_step_rad = key_step_degrees.to_radians();

        let signal_id = angle.id();
        let RotatableCacheEntry {
            focused,
            gesture: state,
        } = cached_state(signal_id);

        let on_start = on_start.map(Rc::new);
        let on_change = on_change.map(Rc::new);
        let on_end = on_end.map(Rc::new);

        // Subscribe to angle (and to focus when the handle is focus-gated) so
        // the surrounding reactive scope rebuilds on changes.
        let current_angle = angle.get();
        let render_handle = match handle_visibility {
            HandleVisibility::Always => true,
            HandleVisibility::Never => false,
            HandleVisibility::WhenFocused => focused.get(),
        };

        let mut fixed_size = None;
        let mut view = content.with_style(|s| {
            if let (Dimension::Px(w), Dimension::Px(h)) = (s.width, s.height) {
                fixed_size = Some((w, h));
            }
            s.rotate(current_angle)
        });

        view = install_focus_handlers(view, focused);
        if alt_drag || handle_visibility != HandleVisibility::Never {
            view = install_body_drag_handlers(
                view,
                angle.clone(),
                state.clone(),
                alt_drag,
                snap,
                on_start,
                on_change.clone(),
                on_end,
            );
        }
        view = install_key_handler(view, angle, key_step_rad, key_shift_multiplier, on_change);

        if render_handle {
            let (stem, handle) = build_handle(signal_id, colors, fixed_size, current_angle, state);
            view = view.child(stem).child(handle);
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

#[allow(clippy::too_many_arguments)]
fn install_body_drag_handlers(
    mut view: View,
    angle: Signal<f32>,
    state: Rc<RefCell<GestureState>>,
    alt_drag: bool,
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
        let from_handle = {
            let mut s = state_down.borrow_mut();
            let pending = s.handle_press_pending;
            s.handle_press_pending = false;
            pending
        };
        // Handle press (bubbled from the handle child) or Alt + primary-button
        // claims rotation using the parent view's own center coordinates.
        if e.button == 0 && (from_handle || (alt_drag && e.modifiers.alt)) {
            begin_gesture(&state_down, &angle_down, e, &on_start_down);
            return EventResult::ConsumeAndCapture;
        }
        match prior_down {
            Some(ref prior) => prior(e),
            None => EventResult::Propagate,
        }
    })
    .on_pointer_move(move |e: &PointerEvent| {
        // Clear a stale active flag if the button was released outside the window
        // so hover moves fall back to the prior handler cleanly.
        let active = {
            let mut s = state_move.borrow_mut();
            if s.active && (e.buttons_down & 1) == 0 {
                s.active = false;
            }
            s.active
        };
        if active {
            update_gesture(&state_move, &angle_move, e, snap, &on_change_move)
        } else {
            match prior_move {
                Some(ref prior) => prior(e),
                None => EventResult::Propagate,
            }
        }
    })
    .on_pointer_up(move |e: &PointerEvent| {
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

/// Build the rotation handle (leader stem + circular knob).
///
/// When the content has fixed pixel dimensions, the stem and knob orbit along
/// the content's rotated top edge (matching `Style::rotation`'s clockwise
/// y-down convention) so the handle stays outside the rotated quad at every
/// angle. For auto/flex-sized content, they sit centered above the unrotated
/// top edge.
///
/// Pressing the knob marks `handle_press_pending` on the shared gesture state
/// and propagates to the parent rotatable view, which starts the gesture in
/// its own center-relative coordinate space and holds pointer capture.
fn build_handle(
    signal_id: SignalId,
    colors: HandleColors,
    fixed_size: Option<(f32, f32)>,
    current_angle: f32,
    state: Rc<RefCell<GestureState>>,
) -> (View, View) {
    let radius = HANDLE_SIZE * 0.5;
    let stem_len = HANDLE_OFFSET - radius;

    let (stem_style, knob_style) = if let Some((w, h)) = fixed_size {
        let (sin, cos) = current_angle.sin_cos();
        let cx = w * 0.5;
        let cy = h * 0.5;

        let knob_dist = h * 0.5 + HANDLE_OFFSET;
        let knob_left = cx + sin * knob_dist - radius;
        let knob_top = cy - cos * knob_dist - radius;

        let stem_dist = h * 0.5 + stem_len * 0.5;
        let stem_left = cx + sin * stem_dist - STEM_WIDTH * 0.5;
        let stem_top = cy - cos * stem_dist - stem_len * 0.5;

        (
            Style::new()
                .position(Position::Absolute)
                .left(stem_left)
                .top(stem_top)
                .width(STEM_WIDTH)
                .height(stem_len)
                .rotate(current_angle)
                .background(colors.accent_solid)
                .z_index(0.5)
                .pointer_events(false),
            Style::new()
                .position(Position::Absolute)
                .left(knob_left)
                .top(knob_top)
                .width(HANDLE_SIZE)
                .height(HANDLE_SIZE)
                .corner_radius(Radius::Px(radius))
                .background(colors.fill)
                .border(2.0, colors.accent_solid)
                .cursor(CursorStyle::Grab)
                .z_index(1.0),
        )
    } else {
        (
            Style::new()
                .position(Position::Absolute)
                .left_percent(50.0)
                .top(-HANDLE_OFFSET + radius)
                .width(STEM_WIDTH)
                .height(stem_len)
                .translation(-STEM_WIDTH * 0.5, 0.0)
                .background(colors.accent_solid)
                .z_index(0.5)
                .pointer_events(false),
            Style::new()
                .position(Position::Absolute)
                .left_percent(50.0)
                .top(-HANDLE_OFFSET - radius)
                .width(HANDLE_SIZE)
                .height(HANDLE_SIZE)
                .corner_radius(Radius::Px(radius))
                .translation(-radius, 0.0)
                .background(colors.fill)
                .border(2.0, colors.accent_solid)
                .cursor(CursorStyle::Grab)
                .z_index(1.0),
        )
    };

    let stem = View::new()
        .key(format!("__rotatable-stem-{signal_id:?}"))
        .style(stem_style);

    let knob = View::new()
        .key(format!("__rotatable-handle-{signal_id:?}"))
        .style(knob_style)
        .hover_style(StyleOverride::new().background(colors.accent_soft))
        .pressed_style(StyleOverride::new().background(colors.accent_solid))
        .on_pointer_down(move |e: &PointerEvent| {
            if e.button == 0 {
                state.borrow_mut().handle_press_pending = true;
            }
            EventResult::Propagate
        });

    (stem, knob)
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
        assert_eq!(r.handle_visibility, HandleVisibility::WhenFocused);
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
        assert_eq!(r.handle_visibility, HandleVisibility::Never);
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

    // --- ViewTree integration: rebuild persistence & handle geometry -----

    use lumina::{InteractionContext, PointerEventKind, ViewTree};

    fn stage_tree(angle: &Signal<f32>, visibility: HandleVisibility, alt_drag: bool) -> View {
        let card = View::new().key("test-card").style(
            Style::new()
                .position(Position::Absolute)
                .left(100.0)
                .top(100.0)
                .size(200.0, 100.0),
        );
        let wrapped = rotatable(card, angle.clone())
            .handle_visibility(visibility)
            .alt_drag(alt_drag)
            .build();
        View::new()
            .key("test-stage")
            .style(Style::new().size(500.0, 400.0))
            .child(wrapped)
    }

    fn pointer_at(x: f32, y: f32, button: u8, buttons_down: u8, alt: bool) -> PointerEvent {
        PointerEvent {
            x,
            y,
            button,
            buttons_down,
            modifiers: Modifiers {
                alt,
                ..Modifiers::default()
            },
            ..PointerEvent::default()
        }
    }

    fn rebuild(tree: &mut ViewTree, view: View) {
        tree.set_root(view).expect("set_root");
        tree.compute_layout(500.0, 400.0).expect("layout");
    }

    #[test]
    fn focus_shows_handle_across_rebuilds_and_blur_hides_it() {
        let angle = Signal::new(0.0_f32);
        let handle_key = format!("__rotatable-handle-{:?}", angle.id());

        let mut tree =
            ViewTree::new(stage_tree(&angle, HandleVisibility::WhenFocused, true)).expect("tree");
        tree.compute_layout(500.0, 400.0).expect("layout");
        let mut ctx = InteractionContext::new();

        // Initially unfocused: no handle child.
        assert!(tree.find_view_by_key(&handle_key).is_none());

        // Click inside card (200, 150) → focuses card.
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(200.0, 150.0, 0, 1, false),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(200.0, 150.0, 0, 0, false),
            PointerEventKind::Up,
        );

        // Rebuild (simulating reactive rebuild triggered by focused.set(true)).
        rebuild(
            &mut tree,
            stage_tree(&angle, HandleVisibility::WhenFocused, true),
        );

        let handle_id = tree
            .find_view_by_key(&handle_key)
            .expect("handle must appear after focus + rebuild");
        let hb = tree.get_rendered_bounds(handle_id).expect("handle bounds");
        let hcx = hb.x + hb.width * 0.5;
        let hcy = hb.y + hb.height * 0.5;
        // Card is at (100, 100, 200, 100) → top-center is (200, 100); handle sits HANDLE_OFFSET above.
        assert!((hcx - 200.0).abs() < 0.5, "handle center x = {hcx}");
        assert!(
            (hcy - (100.0 - HANDLE_OFFSET)).abs() < 0.5,
            "handle center y = {hcy}"
        );

        // Click outside card (10, 10) → blurs card.
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(10.0, 10.0, 0, 1, false),
            PointerEventKind::Down,
        );
        rebuild(
            &mut tree,
            stage_tree(&angle, HandleVisibility::WhenFocused, true),
        );
        assert!(
            tree.find_view_by_key(&handle_key).is_none(),
            "handle must hide after blur + rebuild"
        );
    }

    #[test]
    fn alt_drag_rotates_continuously_across_reactive_rebuilds() {
        let angle = Signal::new(0.0_f32);
        let mut tree =
            ViewTree::new(stage_tree(&angle, HandleVisibility::WhenFocused, true)).expect("tree");
        tree.compute_layout(500.0, 400.0).expect("layout");
        let mut ctx = InteractionContext::new();

        // Card center is (200, 150). Alt+down right of center at (250, 150) → start_pa = 0.
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(250.0, 150.0, 0, 1, true),
            PointerEventKind::Down,
        );
        // Reactive rebuild immediately after focus/down (previously wiped GestureState.active).
        rebuild(
            &mut tree,
            stage_tree(&angle, HandleVisibility::WhenFocused, true),
        );

        // Drag to below center (200, 200) → +π/2.
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(200.0, 200.0, 0, 1, true),
            PointerEventKind::Move,
        );
        assert!(
            (angle.get() - FRAC_PI_2).abs() < 0.01,
            "first move after rebuild: angle = {}",
            angle.get()
        );

        // Reactive rebuild triggered by angle.set(...) mid-drag.
        rebuild(
            &mut tree,
            stage_tree(&angle, HandleVisibility::WhenFocused, true),
        );

        // Continue drag to left of center (150, 150) → +π.
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(150.0, 150.0, 0, 1, true),
            PointerEventKind::Move,
        );
        assert!(
            (angle.get() - PI).abs() < 0.01,
            "second move after rebuild: angle = {}",
            angle.get()
        );

        // Release ends the gesture.
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(150.0, 150.0, 0, 0, true),
            PointerEventKind::Up,
        );
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(250.0, 150.0, 0, 0, true),
            PointerEventKind::Move,
        );
        assert!(
            (angle.get() - PI).abs() < 0.01,
            "move after release must not change angle"
        );
    }

    #[test]
    fn handle_drag_rotates_about_card_center_even_without_alt_drag() {
        let angle = Signal::new(0.0_f32);
        let handle_key = format!("__rotatable-handle-{:?}", angle.id());

        // alt_drag disabled: handle drag must still work via parent bubbling.
        let mut tree =
            ViewTree::new(stage_tree(&angle, HandleVisibility::Always, false)).expect("tree");
        tree.compute_layout(500.0, 400.0).expect("layout");
        let mut ctx = InteractionContext::new();

        let handle_id = tree
            .find_view_by_key(&handle_key)
            .expect("Always handle must be present");
        let hb = tree.get_rendered_bounds(handle_id).expect("handle bounds");
        let start_x = hb.x + hb.width * 0.5;
        let start_y = hb.y + hb.height * 0.5;

        // Plain (non-Alt) press on the handle directly above card center (200, 78).
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(start_x, start_y, 0, 1, false),
            PointerEventKind::Down,
        );
        rebuild(
            &mut tree,
            stage_tree(&angle, HandleVisibility::Always, false),
        );

        // Drag to directly right of card center (200 + 72, 150) → +90° clockwise from top.
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(272.0, 150.0, 0, 1, false),
            PointerEventKind::Move,
        );
        assert!(
            (angle.get() - FRAC_PI_2).abs() < 0.02,
            "handle drag to right of center should give +π/2, got {}",
            angle.get()
        );

        // Rebuild at +90°: handle should orbit to the rotated top edge (200 + 72, 150).
        rebuild(
            &mut tree,
            stage_tree(&angle, HandleVisibility::Always, false),
        );
        let handle_id = tree
            .find_view_by_key(&handle_key)
            .expect("handle persists after rotation");
        let hb90 = tree
            .get_rendered_bounds(handle_id)
            .expect("handle bounds at 90°");
        let hcx90 = hb90.x + hb90.width * 0.5;
        let hcy90 = hb90.y + hb90.height * 0.5;
        assert!(
            (hcx90 - (200.0 + 50.0 + HANDLE_OFFSET)).abs() < 0.5,
            "rotated handle x = {hcx90}"
        );
        assert!((hcy90 - 150.0).abs() < 0.5, "rotated handle y = {hcy90}");

        // Continue drag to directly below card center (200, 150 + 72) → ±180°.
        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(200.0, 222.0, 0, 1, false),
            PointerEventKind::Move,
        );
        assert!(
            (angle.get().abs() - PI).abs() < 0.02,
            "handle drag to bottom of center should give ±π, got {}",
            angle.get()
        );

        tree.handle_pointer_event(
            &mut ctx,
            pointer_at(200.0, 222.0, 0, 0, false),
            PointerEventKind::Up,
        );
    }

    #[test]
    fn gc_evicts_untouched_rotatable_state_and_keeps_live_entries() {
        let live = Signal::new(0.0_f32);
        let stale = Signal::new(0.0_f32);

        cached_state(live.id()).focused.set(true);
        cached_state(stale.id()).focused.set(true);

        // First GC clears touch flags (both survive).
        gc_rotatable_caches();
        // Rebuild touches only `live`.
        let _ = cached_state(live.id());
        // Second GC evicts `stale` and keeps `live`.
        gc_rotatable_caches();

        assert!(cached_state(live.id()).focused.get_untracked());
        assert!(
            !cached_state(stale.id()).focused.get_untracked(),
            "evicted entry must start fresh"
        );
    }
}
