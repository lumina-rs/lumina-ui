//! Toast host: the system behind the [`toast`](crate::widgets::toast) card.
//!
//! A [`ToastHost`] owns the set of active toasts, auto-dismisses them on
//! timers, queues overflow, and renders the stack in a corner overlay layer
//! (attached once at the root with
//! [`ToastLayerExt::toasts`](crate::overlay::ToastLayerExt::toasts)).
//! Enter/exit/reflow motion rides lumina's per-view presence primitive —
//! the host holds **zero** animation state.
//!
//! # Example
//!
//! ```ignore
//! use std::time::Duration;
//! use lumina_ui::prelude::*;
//!
//! #[derive(Clone)]
//! struct App {
//!     toasts: ToastHost,
//! }
//!
//! // In an event handler:
//! app.toasts.show(
//!     toast("File saved").variant(ToastVariant::Success),
//!     Duration::from_secs(4),
//! );
//!
//! // Once, at the root:
//! fn build(app: &App) -> View {
//!     main_content(app).toasts(&app.toasts)
//! }
//! ```
//!
//! # Keyboard
//!
//! A toast's buttons are stops in the window's Tab order, after its other
//! controls, and Escape dismisses the toast whose button has focus. The
//! focus shortcut, F6 unless [`ToastHost::focus_shortcut`] names another,
//! moves focus onto the newest toast's first button and, pressed again, back
//! to the view it came from; an app with its own key handling calls
//! [`ToastHost::toggle_focus`]. When a focused toast goes, focus returns to
//! that view, or to nothing, so the next Tab starts from the window's first
//! control. A modal takes every key while it is open, so a toast cannot be
//! reached from the keyboard until it closes.
//!
//! # Timing
//!
//! A toast's auto-dismiss timer runs only while nobody is attending to the
//! stack. While the pointer is over a toast, or one has keyboard focus, every
//! toast's timer is paused, and each resumes with the time it had left.
//!
//! # Threading
//!
//! [`ToastHost::show`] (and every other method) is **main-thread-only**:
//! the host wraps `Rc` and [`Signal`], neither of which is `Send`. Background
//! work routes through the app runner's
//! [`AppContext::main_thread_sender`](crate::AppContext) and calls `show`
//! from the delivered closure.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use lumina::api::shortcuts::Key;
use lumina::{InteractionContext, Shortcut, Signal, Space, TimerHandle};

use crate::widgets::toast::{Toast, ToastVariant, toast};

/// Maximum number of simultaneously visible toasts. A sixth
/// [`show`](ToastHost::show) queues until a slot frees (queue over
/// drop-oldest: dropping a "file deleted — Undo" toast to make room for
/// "saved" would be data loss).
pub const MAX_VISIBLE_TOASTS: usize = 5;

// =============================================================================
// ToastId
// =============================================================================

/// Identity of a shown toast — returned by [`ToastHost::show`] for
/// programmatic early dismissal.
///
/// Monotonic per host; its string form (`"toast-{n}"`) doubles as the card's
/// presence key in the overlay stack and as its auto-dismiss timer key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ToastId(u64);

impl fmt::Display for ToastId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "toast-{}", self.0)
    }
}

impl ToastId {
    /// The stable string key derived from this id — used as the card's
    /// presence key and its timer key.
    pub(crate) fn key(self) -> String {
        self.to_string()
    }
}

// =============================================================================
// ToastPosition
// =============================================================================

/// Screen corner (or edge center) the toast stack anchors to.
///
/// Bottom positions stack newest-at-bottom, top positions newest-at-top —
/// the newest toast always appears at the screen edge and pushes older ones
/// inward.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ToastPosition {
    /// Top-left in LTR.
    TopLeading,
    /// Top edge, horizontally centered.
    TopCenter,
    /// Top-right in LTR.
    TopTrailing,
    /// Bottom-left in LTR.
    BottomLeading,
    /// Bottom edge, horizontally centered.
    BottomCenter,
    /// Bottom-right in LTR (the default).
    #[default]
    BottomTrailing,
}

impl ToastPosition {
    /// Whether the stack anchors to the top of the screen.
    pub fn is_top(self) -> bool {
        matches!(self, Self::TopLeading | Self::TopCenter | Self::TopTrailing)
    }
}

// =============================================================================
// Host state
// =============================================================================

/// One visible toast: the shared builder plus everything the stack needs to
/// rebuild its card every frame.
#[derive(Clone)]
pub(crate) struct ActiveToast {
    pub(crate) id: ToastId,
    pub(crate) toast: Rc<Toast>,
    /// Never times out — rendered dismissible regardless of the builder's
    /// `dismissible` choice. `Duration::ZERO`, or no timer was available.
    pub(crate) sticky: bool,
}

/// A toast waiting for a visible slot. Its auto-dismiss clock starts at
/// promotion, not at [`show`](ToastHost::show).
struct QueuedToast {
    id: ToastId,
    toast: Rc<Toast>,
    duration: Duration,
}

struct ToastHostState {
    /// The visible toasts, in show order (oldest first). A `Signal` so a
    /// change schedules the app's normal reactive rebuild.
    active: Signal<Vec<ActiveToast>>,
    /// Overflow beyond [`MAX_VISIBLE_TOASTS`], promoted FIFO on dismissal.
    queue: VecDeque<QueuedToast>,
    position: ToastPosition,
    next_id: u64,
    /// Explicit timer override ([`ToastHost::with_timer`]); falls back to the
    /// ambient [`crate::current_timer`] the app runner wires at startup.
    timer: Option<TimerHandle>,
    /// The key that moves keyboard focus into the stack and back.
    focus_shortcut: Option<Shortcut>,
    /// [`ToastHost::toggle_focus`] was asked for and the stack has not moved
    /// focus yet. A `Signal` so asking schedules the frame that moves it.
    focus_toggle: Signal<bool>,
    /// The view focus was on when the shortcut moved it into the stack, to
    /// give it back to.
    focus_return: Option<String>,
    /// The pointer is over a toast or one has keyboard focus: no toast's
    /// auto-dismiss timer runs.
    held: bool,
}

impl ToastHostState {
    fn timer(&self) -> Option<TimerHandle> {
        self.timer.clone().or_else(crate::current_timer)
    }

    /// Schedules `entry`'s auto-dismiss and appends it to `active`. Returns
    /// the entry actually stored (sticky when `duration` is zero or no timer
    /// is available — logged, never silent).
    fn activate(
        &self,
        active: &mut Vec<ActiveToast>,
        id: ToastId,
        toast: Rc<Toast>,
        duration: Duration,
        host: &ToastHost,
    ) {
        let timer = self.timer();
        let sticky = duration.is_zero() || timer.is_none();
        if !duration.is_zero() {
            match &timer {
                Some(timer) => {
                    let host = host.clone();
                    timer.schedule(id.key(), duration, move || host.dismiss(id));
                    // A toast that arrives while the stack is held waits
                    // with the rest.
                    if self.held {
                        timer.pause(id.key());
                    }
                }
                None => tracing::warn!(
                    %id,
                    "ToastHost: no timer available (set one via the app runner, \
                     lumina_ui::set_timer, or ToastHost::with_timer) — rendering \
                     the toast sticky"
                ),
            }
        }
        active.push(ActiveToast { id, toast, sticky });
    }
}

// =============================================================================
// ToastHost
// =============================================================================

/// Owns active toasts and their lifecycle: show, auto-dismiss on a timer,
/// queue overflow, dismiss early. Cheap to clone (a shared handle) — store it
/// in the app state struct and clone it into event closures.
///
/// Render the stack by attaching the host once at the root:
/// `main_content.toasts(&host)` (see
/// [`ToastLayerExt`](crate::overlay::ToastLayerExt)).
///
/// All methods are main-thread-only (see the [module docs](self)).
#[derive(Clone)]
pub struct ToastHost {
    inner: Rc<RefCell<ToastHostState>>,
}

impl Default for ToastHost {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastHost {
    /// Creates a host that auto-dismisses through the ambient timer
    /// ([`crate::current_timer`], wired by the app runner at startup).
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(ToastHostState {
                active: Signal::new(Vec::new()),
                queue: VecDeque::new(),
                position: ToastPosition::default(),
                next_id: 0,
                timer: None,
                focus_shortcut: Some(Shortcut::key_only(Key::F6)),
                focus_toggle: Signal::new(false),
                focus_return: None,
                held: false,
            })),
        }
    }

    /// Creates a host with an explicit [`TimerHandle`] — for apps that don't
    /// use the app runner (and so never call [`crate::set_timer`]).
    pub fn with_timer(handle: TimerHandle) -> Self {
        let host = Self::new();
        host.inner.borrow_mut().timer = Some(handle);
        host
    }

    /// Enqueues a toast and returns its id for programmatic early dismissal.
    ///
    /// The toast auto-dismisses after `duration`; `Duration::ZERO` means
    /// sticky — it never times out and is always rendered dismissible. At
    /// most [`MAX_VISIBLE_TOASTS`] show at once; overflow queues FIFO and a
    /// queued toast's dismiss clock starts when it is promoted.
    ///
    /// The host owns the dismiss lifecycle: the card's ✕ and action buttons
    /// route through the host (still firing the builder's `.on_dismiss` /
    /// `.on_action`), which is why this takes the unbuilt [`Toast`].
    pub fn show(&self, toast: Toast, duration: Duration) -> ToastId {
        let mut inner = self.inner.borrow_mut();
        let id = ToastId(inner.next_id);
        inner.next_id += 1;
        let toast = Rc::new(toast);

        let mut active = inner.active.get();
        if active.len() < MAX_VISIBLE_TOASTS {
            inner.activate(&mut active, id, toast, duration, self);
            let signal = inner.active.clone();
            // Release the borrow before notifying: observers (the app's
            // build effect) may read back through this host.
            drop(inner);
            signal.set_unchecked(active);
        } else {
            inner.queue.push_back(QueuedToast {
                id,
                toast,
                duration,
            });
        }
        id
    }

    /// Shows an informational toast (`ToastVariant::Info`) for 3 seconds.
    pub fn info(&self, message: impl Into<String>) -> ToastId {
        self.show(
            toast(message).variant(ToastVariant::Info),
            Duration::from_secs(3),
        )
    }

    /// Shows a success toast (`ToastVariant::Success`) for 3 seconds.
    pub fn success(&self, message: impl Into<String>) -> ToastId {
        self.show(
            toast(message).variant(ToastVariant::Success),
            Duration::from_secs(3),
        )
    }

    /// Shows a warning toast (`ToastVariant::Warning`) for 5 seconds.
    pub fn warning(&self, message: impl Into<String>) -> ToastId {
        self.show(
            toast(message).variant(ToastVariant::Warning),
            Duration::from_secs(5),
        )
    }

    /// Shows an error toast (`ToastVariant::Error`) for 5 seconds.
    pub fn error(&self, message: impl Into<String>) -> ToastId {
        self.show(
            toast(message).variant(ToastVariant::Error),
            Duration::from_secs(5),
        )
    }

    /// Dismisses a toast early — visible or still queued. No-op if it is
    /// already gone. All dismiss paths (timer, ✕ button, action button,
    /// programmatic) converge here: the pending auto-dismiss timer is
    /// cancelled and a queued toast is promoted into the freed slot.
    pub fn dismiss(&self, id: ToastId) {
        let mut inner = self.inner.borrow_mut();

        // Still waiting in the queue: never shown, nothing scheduled.
        if let Some(pos) = inner.queue.iter().position(|q| q.id == id) {
            inner.queue.remove(pos);
            return;
        }

        let mut active = inner.active.get();
        let Some(pos) = active.iter().position(|t| t.id == id) else {
            return;
        };
        let removed = active.remove(pos);
        if !removed.sticky
            && let Some(timer) = inner.timer()
        {
            timer.cancel(id.key());
        }

        // Promote queued toasts into the freed slots.
        while active.len() < MAX_VISIBLE_TOASTS {
            let Some(queued) = inner.queue.pop_front() else {
                break;
            };
            inner.activate(&mut active, queued.id, queued.toast, queued.duration, self);
        }
        let signal = inner.active.clone();
        drop(inner);
        signal.set_unchecked(active);
    }

    /// Dismisses every visible and queued toast, cancelling all pending
    /// auto-dismiss timers.
    pub fn dismiss_all(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.queue.clear();
        let active = inner.active.get();
        if let Some(timer) = inner.timer() {
            for entry in active.iter().filter(|t| !t.sticky) {
                timer.cancel(entry.id.key());
            }
        }
        if active.is_empty() {
            return;
        }
        let signal = inner.active.clone();
        drop(inner);
        signal.set_unchecked(Vec::new());
    }

    /// Sets the screen corner the stack anchors to (default
    /// [`ToastPosition::BottomTrailing`]).
    pub fn position(&self, position: ToastPosition) {
        let mut inner = self.inner.borrow_mut();
        if inner.position == position {
            return;
        }
        inner.position = position;
        // Nudge the signal so a runtime change re-renders the stack.
        let signal = inner.active.clone();
        let active = signal.get();
        drop(inner);
        signal.set_unchecked(active);
    }

    /// Sets the key that moves keyboard focus onto the newest toast and back
    /// ([`toggle_focus`](Self::toggle_focus)). It is F6 unless set; `None`
    /// leaves the stack to Tab alone, which reaches its buttons after the
    /// window's other controls.
    pub fn focus_shortcut(&self, shortcut: Option<Shortcut>) {
        self.inner.borrow_mut().focus_shortcut = shortcut;
    }

    /// Moves keyboard focus onto the newest toast's first button, or, with
    /// focus already on a toast, back to the view it came from. Focus moves
    /// on the next frame.
    ///
    /// Returns `false`, and does nothing, when no toast has a button.
    pub fn toggle_focus(&self) -> bool {
        if self.stops().is_empty() {
            return false;
        }
        let toggle = self.inner.borrow().focus_toggle.clone();
        toggle.set(true);
        true
    }

    /// The keys of every visible toast's buttons, oldest toast first.
    fn stops(&self) -> Vec<Vec<String>> {
        let toasts = self.active_snapshot();
        let stops = toasts
            .iter()
            .map(|t| t.toast.hosted_stops(t.sticky, &t.id.key()));
        stops.filter(|stops| !stops.is_empty()).collect()
    }

    /// Brings the stack in line with where the pointer and keyboard focus
    /// are, once a frame.
    ///
    /// Carries out a [`toggle_focus`](Self::toggle_focus) that was asked for,
    /// and takes focus off a toast that has gone: it returns to the view the
    /// shortcut took it from, and otherwise nothing is focused, so the next
    /// Tab starts from the window's first control. Then holds every toast's
    /// timer while the pointer is over a toast or one has focus.
    fn settle(&self, ctx: &mut InteractionContext) {
        let stops = self.stops();
        let on_a_toast = |key: &str| stops.iter().flatten().any(|stop| stop == key);
        let toggle = self.inner.borrow().focus_toggle.clone();
        let asked = toggle.get_untracked();
        if asked {
            toggle.set(false);
        }

        let focused = ctx.focused().map(str::to_owned);
        let gone = focused.as_deref().is_some_and(is_toast_stop)
            && !focused.as_deref().is_some_and(on_a_toast);
        if gone || (asked && focused.as_deref().is_some_and(on_a_toast)) {
            let back = self.inner.borrow_mut().focus_return.take();
            ctx.set_focused(back);
        } else if asked && let Some(first) = stops.last().and_then(|newest| newest.first()) {
            self.inner.borrow_mut().focus_return = focused;
            ctx.set_focused(Some(first.clone()));
            ctx.set_focus_visible(true);
        }

        let focused = ctx.focused().is_some_and(on_a_toast);
        let hovered = self
            .active_snapshot()
            .iter()
            .any(|toast| ctx.is_hovered(&toast.id.key()));
        self.hold(focused || hovered);
    }

    /// Pauses every toast's auto-dismiss timer, or lets them run again with
    /// the time each had left.
    ///
    /// The whole stack waits, not only the toast under the pointer or with
    /// focus: one expiring beside it would reflow the stack and move that
    /// toast from under the pointer.
    fn hold(&self, held: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.held == held {
            return;
        }
        inner.held = held;
        let Some(timer) = inner.timer() else {
            return;
        };
        for toast in inner.active.get().iter().filter(|toast| !toast.sticky) {
            if held {
                timer.pause(toast.id.key());
            } else {
                timer.resume(toast.id.key());
            }
        }
    }

    /// The visible toasts, oldest first. Snapshot for the overlay resolver.
    pub(crate) fn active_snapshot(&self) -> Vec<ActiveToast> {
        self.inner.borrow().active.get()
    }

    /// The current anchor position.
    pub(crate) fn position_snapshot(&self) -> ToastPosition {
        self.inner.borrow().position
    }

    /// Number of visible toasts.
    pub fn visible_count(&self) -> usize {
        self.inner.borrow().active.get().len()
    }

    /// Number of toasts queued behind the visible five.
    pub fn queued_count(&self) -> usize {
        self.inner.borrow().queue.len()
    }
}

// =============================================================================
// Keyboard focus
// =============================================================================

thread_local! {
    /// The host whose stack was last built: the one on screen.
    static SHOWN: RefCell<std::rc::Weak<RefCell<ToastHostState>>> =
        const { RefCell::new(std::rc::Weak::new()) };
}

/// Whether `key` is one a hosted card gives a button of its own.
fn is_toast_stop(key: &str) -> bool {
    key.strip_prefix("toast-")
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(id, button)| {
            id.parse::<u64>().is_ok() && matches!(button, "action" | "dismiss")
        })
}

/// Handles a key press as the focus shortcut of the toast stack on screen:
/// [`ToastHost::toggle_focus`] when it is that host's shortcut. Returns
/// whether the key was taken.
#[cfg_attr(not(feature = "app-runner"), allow(dead_code))]
pub(crate) fn handle_focus_shortcut(
    key: Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
    cmd: bool,
) -> bool {
    let Some(inner) = SHOWN.with(|shown| shown.borrow().upgrade()) else {
        return false;
    };
    let host = ToastHost { inner };
    let shortcut = host.inner.borrow().focus_shortcut.clone();
    shortcut.is_some_and(|shortcut| shortcut.matches(key, ctrl, shift, alt, cmd))
        && host.toggle_focus()
}

// =============================================================================
// Stack rendering (overlay content)
// =============================================================================

/// Builds the full-viewport stack view the overlay resolver lays out every
/// frame: a keyed column of hosted cards anchored to the host's
/// [`ToastPosition`], with enter/exit/FLIP motion declared through
/// `animate_children` (the engine's per-view presence primitive — the host
/// holds no animation state).
///
/// Everything except the cards passes pointer events through; combined with
/// the overlay layer's content hit-testing, only the cards themselves
/// intercept input.
#[cfg(feature = "overlays")]
pub(crate) fn build_stack(host: &ToastHost) -> lumina::View {
    use lumina::{AlignItems, ChildAnimation, Edge, JustifyContent, Style, View};

    use lumina::Role;

    let position = host.position_snapshot();
    let entries = host.active_snapshot();

    // Read so that asking for focus schedules this build, which hands the
    // host the interaction state once the stack is laid out.
    host.inner.borrow().focus_toggle.get();
    SHOWN.with(|shown| *shown.borrow_mut() = Rc::downgrade(&host.inner));
    crate::register_post_build({
        let host = host.clone();
        move |ctx| host.settle(ctx)
    });

    // Cards slide in from the screen edge the stack hugs; centered stacks
    // slide from the top/bottom edge they anchor to.
    let is_rtl = crate::current_direction().is_rtl();
    let edge = match position {
        ToastPosition::TopLeading | ToastPosition::BottomLeading => {
            if is_rtl {
                Edge::Right
            } else {
                Edge::Left
            }
        }
        ToastPosition::TopTrailing | ToastPosition::BottomTrailing => {
            if is_rtl {
                Edge::Left
            } else {
                Edge::Right
            }
        }
        ToastPosition::TopCenter => Edge::Top,
        ToastPosition::BottomCenter => Edge::Bottom,
    };
    let align = match position {
        ToastPosition::TopLeading | ToastPosition::BottomLeading => AlignItems::Start,
        ToastPosition::TopCenter | ToastPosition::BottomCenter => AlignItems::Center,
        ToastPosition::TopTrailing | ToastPosition::BottomTrailing => AlignItems::End,
    };
    let justify = if position.is_top() {
        JustifyContent::Start
    } else {
        JustifyContent::End
    };

    let style = Style::new()
        .column()
        .gap(Space::Md)
        .width_percent(100.0)
        .height_percent(100.0)
        .padding(Space::Lg)
        .align(align)
        .justify(justify)
        .pointer_events(false);

    let motion = crate::theme::ThemeContext::current_theme()
        .motion_profile()
        .transition();
    #[allow(unused_mut)] // mutated only under the a11y feature
    let mut stack = View::new()
        .key("toast-stack")
        .style(style)
        .animate_children(
            ChildAnimation::slide(edge, 24.0)
                .spring(motion)
                .layout(true),
        );

    {
        // The cards carry the live-region semantics (polite; assertive for
        // errors) — the container just groups and names them.
        stack = stack.role(Role::Group).label("Notifications");
    }

    // Newest at the screen edge: bottom stacks run oldest→newest downward,
    // top stacks newest→oldest.
    let ordered: Vec<&ActiveToast> = if position.is_top() {
        entries.iter().rev().collect()
    } else {
        entries.iter().collect()
    };
    for entry in ordered {
        let id = entry.id;
        let on_leave = {
            let host = host.clone();
            Rc::new(move || host.dismiss(id)) as Rc<dyn Fn()>
        };
        let card =
            Toast::build_hosted(&entry.toast, on_leave, entry.sticky, &id.key()).key(id.key());
        stack = stack.child(card);
    }
    stack
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::toast::toast;

    fn timed(host: &ToastHost, message: &str) -> ToastId {
        host.show(toast(message), Duration::from_secs(3))
    }

    #[test]
    fn show_returns_monotonic_unique_ids() {
        let host = ToastHost::new();
        let a = timed(&host, "a");
        let b = timed(&host, "b");
        let c = host.show(toast("c"), Duration::ZERO);
        assert!(a < b && b < c);
        assert_eq!(a.key(), "toast-0");
        assert_eq!(c.key(), "toast-2");
    }

    #[test]
    fn ids_stay_unique_across_dismissals() {
        let host = ToastHost::new();
        let a = timed(&host, "a");
        host.dismiss(a);
        let b = timed(&host, "b");
        assert_ne!(a, b, "a dismissed id is never reused");
    }

    #[test]
    fn overflow_queues_and_promotes_fifo() {
        let host = ToastHost::new();
        let ids: Vec<_> = (0..7).map(|i| timed(&host, &format!("t{i}"))).collect();
        assert_eq!(host.visible_count(), MAX_VISIBLE_TOASTS);
        assert_eq!(host.queued_count(), 2);

        // Dismissing a visible toast promotes the oldest queued one.
        host.dismiss(ids[0]);
        assert_eq!(host.visible_count(), MAX_VISIBLE_TOASTS);
        assert_eq!(host.queued_count(), 1);
        let visible: Vec<_> = host.active_snapshot().iter().map(|t| t.id).collect();
        assert!(visible.contains(&ids[5]), "sixth show is now visible");
        assert!(!visible.contains(&ids[6]), "seventh still waits");
    }

    #[test]
    fn dismissing_a_queued_toast_removes_it_silently() {
        let host = ToastHost::new();
        let ids: Vec<_> = (0..6).map(|i| timed(&host, &format!("t{i}"))).collect();
        host.dismiss(ids[5]); // still queued
        assert_eq!(host.visible_count(), MAX_VISIBLE_TOASTS);
        assert_eq!(host.queued_count(), 0);

        // Freeing a slot now promotes nothing.
        host.dismiss(ids[0]);
        assert_eq!(host.visible_count(), 4);
    }

    #[test]
    fn dismiss_unknown_id_is_a_noop() {
        let host = ToastHost::new();
        let id = timed(&host, "only");
        host.dismiss(id);
        host.dismiss(id); // second time: gone already
        assert_eq!(host.visible_count(), 0);
    }

    #[test]
    fn dismiss_all_clears_visible_and_queued() {
        let host = ToastHost::new();
        for i in 0..7 {
            timed(&host, &format!("t{i}"));
        }
        host.dismiss_all();
        assert_eq!(host.visible_count(), 0);
        assert_eq!(host.queued_count(), 0);
    }

    #[test]
    fn zero_duration_is_sticky_and_forced_dismissible() {
        let host = ToastHost::new();
        host.show(toast("pinned"), Duration::ZERO);
        let snapshot = host.active_snapshot();
        assert!(snapshot[0].sticky);
    }

    #[test]
    fn no_timer_renders_timed_toasts_sticky() {
        // No ambient timer in unit tests and none passed explicitly: a timed
        // toast degrades to sticky (logged) instead of never dismissing
        // behind an invisible affordance.
        let host = ToastHost::new();
        timed(&host, "no timer");
        assert!(host.active_snapshot()[0].sticky);
    }

    #[test]
    fn timer_schedules_and_cancels_on_early_dismiss() {
        // The timer's pending-request count observes schedule + cancel
        // without an engine tick loop.
        let ctx = lumina::InteractionContext::new();
        let handle = ctx.timer_handle();
        let host = ToastHost::with_timer(handle.clone());

        let id = timed(&host, "timed");
        assert!(!host.active_snapshot()[0].sticky);
        assert_eq!(handle.pending_request_count(), 1, "dismiss scheduled");

        host.dismiss(id);
        assert_eq!(
            handle.pending_request_count(),
            2,
            "early dismissal cancels the pending timer"
        );
    }

    #[test]
    fn timer_fire_dismisses_and_promotes() {
        let mut ctx = lumina::InteractionContext::new();
        let host = ToastHost::with_timer(ctx.timer_handle());

        for i in 0..6 {
            host.show(toast(format!("t{i}")), Duration::from_millis(100 * (i + 1)));
        }
        assert_eq!(host.queued_count(), 1);

        // 150ms: the first toast's timer fires, dismissing it and promoting
        // the queued one (whose own clock starts now).
        ctx.tick_timers(0.15);
        assert_eq!(host.visible_count(), MAX_VISIBLE_TOASTS);
        assert_eq!(host.queued_count(), 0);
        let visible: Vec<_> = host.active_snapshot().iter().map(|t| t.id.key()).collect();
        assert!(!visible.contains(&"toast-0".to_string()));
        assert!(visible.contains(&"toast-5".to_string()));
    }

    #[test]
    fn sticky_toast_never_expires() {
        let mut ctx = lumina::InteractionContext::new();
        let host = ToastHost::with_timer(ctx.timer_handle());
        host.show(toast("pinned"), Duration::ZERO);
        ctx.tick_timers(3600.0);
        assert_eq!(host.visible_count(), 1, "sticky toast survives an hour");
    }

    #[test]
    fn dismiss_all_cancels_pending_timers() {
        let mut ctx = lumina::InteractionContext::new();
        let host = ToastHost::with_timer(ctx.timer_handle());
        host.show(toast("a"), Duration::from_millis(100));
        host.show(toast("b"), Duration::from_millis(100));
        host.dismiss_all();

        // The timers must be gone — a surviving timer would hold the idle
        // loop open until it fired into an already-empty host.
        let still_active = ctx.tick_timers(0.0);
        assert!(!still_active, "no timers remain after dismiss_all");
    }

    #[test]
    fn position_defaults_to_bottom_trailing_and_updates() {
        let host = ToastHost::new();
        assert_eq!(host.position_snapshot(), ToastPosition::BottomTrailing);
        host.position(ToastPosition::TopCenter);
        assert_eq!(host.position_snapshot(), ToastPosition::TopCenter);
        assert!(ToastPosition::TopCenter.is_top());
        assert!(!ToastPosition::BottomTrailing.is_top());
    }

    #[test]
    fn shorthand_methods_set_variants_and_default_durations() {
        let mut ctx = lumina::InteractionContext::new();
        let host = ToastHost::with_timer(ctx.timer_handle());

        let id_info = host.info("Info msg");
        let id_ok = host.success("Saved");
        let id_warn = host.warning("Careful");
        let id_err = host.error("Failed");

        let snap = host.active_snapshot();
        assert_eq!(snap.len(), 4);
        assert_eq!(snap[0].id, id_info);
        assert_eq!(snap[0].toast.variant, ToastVariant::Info);
        assert_eq!(snap[1].id, id_ok);
        assert_eq!(snap[1].toast.variant, ToastVariant::Success);
        assert_eq!(snap[2].id, id_warn);
        assert_eq!(snap[2].toast.variant, ToastVariant::Warning);
        assert_eq!(snap[3].id, id_err);
        assert_eq!(snap[3].toast.variant, ToastVariant::Error);

        // After 3.1s: info and success expire; warning and error remain.
        ctx.tick_timers(3.1);
        let remaining: Vec<_> = host.active_snapshot().iter().map(|t| t.id).collect();
        assert_eq!(remaining, vec![id_warn, id_err]);

        // After 2.0s more (5.1s total): warning and error also expire.
        ctx.tick_timers(2.0);
        assert_eq!(host.visible_count(), 0);
    }
}
