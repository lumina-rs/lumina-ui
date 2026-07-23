//! Error presentation and panic containment.
//!
//! Two widgets with one seam between them:
//!
//! - [`error_state`] — the presentational half. A centered error icon +
//!   message + optional retry button, shown when a view *holds* a
//!   recoverable error as a value — a failed fetch, a parse error, a dropped
//!   connection — typically bound to a `Signal<Option<E>>`. Expected errors
//!   are `Result`/`Option`, and this is their idiomatic display.
//!
//! - [`error_boundary`] — the containment half. A reactive scope that
//!   catches a **panic** raised while its subtree builds or rebuilds and
//!   renders a fallback in its place, so one buggy widget cannot take down
//!   the window. Panics are bugs (`unwrap` on `None`, index out of bounds),
//!   not control flow; the boundary is a crash-container, not an error
//!   channel. Its default fallback is `error_state`, closing the seam.
//!
//! # How the boundary works
//!
//! `error_boundary(key, build_fn)` is a combinator over
//! [`component`](crate::component): the user closure runs inside the
//! component's reactive `Effect`, wrapped in `catch_unwind`, on the initial
//! build *and every signal-driven rebuild* — the rebuild is where panics
//! actually happen (the `unwrap` that held on frame one fails when the list
//! empties). Catching inside the effect callback is load-bearing: a panic
//! that escaped into the reactive core would leave the effect permanently
//! dead (stuck `Computing`) and could strand sibling effects mid-flush.
//! Caught here, the run completes normally and the reactive graph, the
//! `ViewTree`, and sibling scopes stay coherent.
//!
//! After a catch the boundary is *quarantined*: rebuilds render the fallback
//! without re-entering the failing closure, so it cannot panic every frame.
//! An explicit [`BoundaryReset::reset`] re-arms it — which is exactly what a
//! "Try again" button drives. Dependency retracking does the cleanup: the
//! first fallback rebuild drops the failing closure's leftover subscriptions
//! automatically.
//!
//! What is **not** guaranteed after a catch: the app's own captured state.
//! A closure that panics halfway through mutating an `Rc<RefCell<..>>`
//! leaves whatever partial mutation was applied (`RefCell` does not poison).
//! Build closures should read state and produce views; a boundary is not a
//! transaction for your mutations.
//!
//! # Platform limits
//!
//! Containment requires `panic = "unwind"`. On `wasm32-unknown-unknown`
//! panics abort, so the boundary is inert there: the closure runs uncaught
//! and a panic kills the app as it does today, with the console hook
//! printing the message. Builds with `panic = "abort"` behave the same. In
//! both cases the boundary compiles and renders its subtree normally — it
//! degrades to a pass-through, loudly documented rather than silently
//! pretending.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::{error_boundary, error_state};
//!
//! error_boundary("authored-canvas", move || render_authored_tree(&doc))
//!     .fallback(|caught, reset| {
//!         error_state("This widget crashed")
//!             .description(&caught.message)
//!             .retry("Try again", move || reset.reset())
//!             .build()
//!     })
//!     .build()
//! ```

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use lumina::{Role, Signal, View};

use super::empty_state::{MESSAGE_ICON_SIZE, MessageAction, centered_message};
use crate::WidgetIcons;
use crate::theme::ThemeContext;
use crate::widgets::{ButtonVariant, IconSource, icon};

/// Builder for the [`error_state`] widget.
pub struct ErrorState {
    title: String,
    description: Option<String>,
    icon: Option<IconSource>,
    retry: Option<MessageAction>,
}

/// Creates an error-state placeholder with the given headline message.
///
/// Add a `description` (often the underlying error text) and a `retry`
/// action, then `build()`. This is the presentational half for errors the
/// app holds as values; for containing panics in a subtree, see
/// [`error_boundary`], whose default fallback is this widget.
pub fn error_state(title: impl Into<String>) -> ErrorState {
    ErrorState {
        title: title.into(),
        description: None,
        icon: None,
        retry: None,
    }
}

impl ErrorState {
    /// Sets the description line under the headline — a good place for the
    /// underlying error's message.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Overrides the default error icon.
    ///
    /// By default an error state shows the theme's error glyph tinted with the
    /// error color; supply your own [`IconSource`] to change it.
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Adds a retry button — the recovery path out of the error.
    pub fn retry(mut self, label: impl Into<String>, on_retry: impl Fn() + 'static) -> Self {
        self.retry = Some(MessageAction {
            label: label.into(),
            variant: ButtonVariant::Primary,
            on_click: Box::new(on_retry),
        });
        self
    }

    /// Builds the error state into a [`View`].
    pub fn build(self) -> View {
        let error_color = ThemeContext::current_theme().colors().error;
        let source = self.icon.unwrap_or_else(default_error_icon);
        let icon = icon(source)
            .size(MESSAGE_ICON_SIZE)
            .color(error_color)
            .build();
        centered_message(
            Some(icon),
            &self.title,
            self.description.as_deref(),
            self.retry,
            Role::Alert,
        )
    }
}

impl From<ErrorState> for View {
    fn from(state: ErrorState) -> Self {
        state.build()
    }
}

/// The default error icon: the icon set's `error` SVG, falling back to a
/// glyph (⊗) on builds without an icon set (no `svg` feature, no override).
fn default_error_icon() -> IconSource {
    match WidgetIcons::current() {
        Some(icons) => icons.error,
        None => IconSource::glyph('\u{2297}'),
    }
}

/// A panic caught by an [`error_boundary`], surfaced to its fallback.
#[derive(Debug)]
pub struct CaughtPanic {
    /// Best-effort panic message: the payload downcast to `&str`/`String`
    /// (which covers `panic!("..")`, `unwrap`, `expect`, and slice
    /// indexing), else `"<non-string panic payload>"`.
    pub message: String,
    /// `file:line` of the panic site, when [`install_panic_capture`] has
    /// run (the app runner installs it automatically). `None` otherwise.
    pub location: Option<String>,
    /// How many panics this boundary has caught since it was created —
    /// `1` on the first catch. The count survives [`BoundaryReset::reset`],
    /// so a fallback can distinguish "failed" from "failed again after
    /// retry".
    pub count: u32,
}

/// Re-arms a caught [`error_boundary`] so it retries its build closure.
///
/// Handed to the fallback closure; cheap to clone into an event handler.
/// Calling [`reset`](Self::reset) on a boundary that has not caught is a
/// no-op.
#[derive(Clone)]
pub struct BoundaryReset {
    state: Rc<RefCell<BoundaryState>>,
    epoch: Signal<u64>,
}

impl BoundaryReset {
    /// Re-arms the boundary. Its build closure re-runs through the normal
    /// reactive flush — an ordinary rebuild, not a special path — and a
    /// repeated panic is simply caught again with a bumped
    /// [`count`](CaughtPanic::count).
    pub fn reset(&self) {
        let was_caught = {
            let mut state = self.state.borrow_mut();
            match state.phase {
                BoundaryPhase::Caught(_) => {
                    state.phase = BoundaryPhase::Armed;
                    true
                }
                BoundaryPhase::Armed => false,
            }
        };
        if was_caught {
            self.epoch.update(|e| *e = e.wrapping_add(1));
        }
    }
}

impl std::fmt::Debug for BoundaryReset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BoundaryReset").finish_non_exhaustive()
    }
}

#[derive(Clone)]
enum BoundaryPhase {
    Armed,
    Caught(Rc<CaughtPanic>),
}

/// The quarantine state machine: armed → caught(payload) → reset → armed.
///
/// Deliberately non-reactive (plain `RefCell`, not a `Signal`): the catch
/// happens *inside* the boundary's own effect run, and the reactive core's
/// self-write guard means a `Computing` effect writing a signal it reads is
/// never rescheduled — a tracked-signal state machine would record the catch
/// but silently fail to redisplay. The separate `epoch` signal is the only
/// reactive edge, written from event-handler context by `reset()`.
struct BoundaryState {
    phase: BoundaryPhase,
    catches: u32,
}

type FallbackFn = dyn Fn(&CaughtPanic, BoundaryReset) -> View;

/// Builder for the [`error_boundary`] scope.
pub struct ErrorBoundary {
    key: Cow<'static, str>,
    build_fn: Rc<dyn Fn() -> View>,
    fallback: Option<Box<FallbackFn>>,
}

/// Creates a panic-catching boundary around `build_fn`'s subtree.
///
/// The closure runs inside its own reactive scope (a
/// [`component`](crate::component), whose key contract — stable and unique —
/// applies to `key` as well). A panic during any build or rebuild is caught;
/// the boundary renders its fallback instead and stops re-entering the
/// failing closure until [`BoundaryReset::reset`] re-arms it. See the
/// [module docs](self) for the guarantees, the quarantine mechanics, and the
/// `panic = "unwind"` dependency.
pub fn error_boundary<K, F>(key: K, build_fn: F) -> ErrorBoundary
where
    K: Into<Cow<'static, str>>,
    F: Fn() -> View + 'static,
{
    ErrorBoundary {
        key: key.into(),
        build_fn: Rc::new(build_fn),
        fallback: None,
    }
}

impl ErrorBoundary {
    /// Replaces the default fallback (an [`error_state`] carrying the panic
    /// message, whose "Try again" drives `reset`). The fallback runs on the
    /// catching build and on every rebuild while the boundary is caught.
    pub fn fallback<FB>(mut self, fallback: FB) -> Self
    where
        FB: Fn(&CaughtPanic, BoundaryReset) -> View + 'static,
    {
        self.fallback = Some(Box::new(fallback));
        self
    }

    /// Builds the boundary into a [`View`].
    ///
    /// A parent rebuild that reaches this call again replaces the boundary's
    /// state (exactly like [`component`](crate::component)) — the boundary
    /// re-arms and retries, because upstream data changed and the failure
    /// may be gone. Quarantine persists only across the boundary's *own*
    /// rebuilds.
    pub fn build(self) -> View {
        let state = Rc::new(RefCell::new(BoundaryState {
            phase: BoundaryPhase::Armed,
            catches: 0,
        }));
        let epoch: Signal<u64> = Signal::new(0);
        let fallback: Rc<Box<FallbackFn>> =
            Rc::new(self.fallback.unwrap_or_else(|| Box::new(default_fallback)));
        let reset = BoundaryReset {
            state: Rc::clone(&state),
            epoch: epoch.clone(),
        };
        let build_fn = self.build_fn;

        crate::component::component(self.key, move || {
            // The reset edge: the only signal the boundary itself tracks.
            let _ = epoch.get();
            let phase = state.borrow().phase.clone();
            match phase {
                BoundaryPhase::Armed => match run_guarded(build_fn.as_ref()) {
                    Ok(view) => view,
                    Err((message, location)) => {
                        let caught = {
                            let mut s = state.borrow_mut();
                            s.catches += 1;
                            let caught = Rc::new(CaughtPanic {
                                message,
                                location,
                                count: s.catches,
                            });
                            s.phase = BoundaryPhase::Caught(Rc::clone(&caught));
                            caught
                        };
                        (fallback)(&caught, reset.clone())
                    }
                },
                BoundaryPhase::Caught(caught) => (fallback)(&caught, reset.clone()),
            }
        })
    }
}

fn default_fallback(caught: &CaughtPanic, reset: BoundaryReset) -> View {
    error_state("Something went wrong")
        .description(caught.message.clone())
        .retry("Try again", move || reset.reset())
        .build()
}

/// Runs the user closure under `catch_unwind`, mapping a panic to its
/// message and (hook-captured) location.
///
/// `AssertUnwindSafe` is a semantic assertion, not a formality — the module
/// docs state what is and isn't coherent after a catch. The armed-depth
/// guard around the call is what lets the [`install_panic_capture`] hook
/// tell "a boundary will catch this" apart from "this panic is about to
/// kill the process"; only the latter reaches the previous hook's print.
#[cfg(panic = "unwind")]
fn run_guarded(build: &dyn Fn() -> View) -> Result<View, (String, Option<String>)> {
    let _armed = ArmedGuard::enter();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(build))
        .map_err(|payload| (panic_message(payload.as_ref()), take_captured_location()))
}

/// Pass-through arm for `panic = "abort"` builds (including wasm, where
/// panics trap): nothing can be caught, so the boundary must not pretend —
/// the closure runs unguarded and a panic ends the process exactly as it
/// would without a boundary.
#[cfg(not(panic = "unwind"))]
fn run_guarded(build: &dyn Fn() -> View) -> Result<View, (String, Option<String>)> {
    Ok(build())
}

#[cfg(panic = "unwind")]
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_owned()
    }
}

thread_local! {
    /// How many `catch_unwind` scopes of armed boundaries are on this
    /// thread's stack. Non-zero means the in-flight panic will be caught.
    static ARMED_DEPTH: Cell<u32> = const { Cell::new(0) };
    /// `file:line` stashed by the capture hook for the panic currently
    /// unwinding toward an armed boundary.
    static CAPTURED_LOCATION: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[cfg(panic = "unwind")]
struct ArmedGuard;

#[cfg(panic = "unwind")]
impl ArmedGuard {
    fn enter() -> Self {
        ARMED_DEPTH.with(|d| d.set(d.get() + 1));
        Self
    }
}

#[cfg(panic = "unwind")]
impl Drop for ArmedGuard {
    fn drop(&mut self) {
        ARMED_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

#[cfg(panic = "unwind")]
fn take_captured_location() -> Option<String> {
    CAPTURED_LOCATION.with(|slot| slot.borrow_mut().take())
}

/// Installs the process-wide panic hook that feeds
/// [`CaughtPanic::location`] and keeps caught panics off stderr.
///
/// The panic hook runs before unwinding starts and is the only place the
/// panic's source location exists; the hook stashes it in a thread-local
/// for the catching boundary to collect. When no boundary is armed on the
/// panicking thread, the hook delegates to whatever hook was installed
/// before it (the default stderr print, or the console hook on web), so
/// genuine crashes still report loudly.
///
/// Idempotent. The app runner calls it during startup; call it yourself
/// only when driving a custom event loop. Boundaries work without it —
/// they just report `location: None`, and the previous hook prints every
/// caught panic.
pub fn install_panic_capture() {
    static INSTALL: std::sync::Once = std::sync::Once::new();
    INSTALL.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if ARMED_DEPTH.with(Cell::get) > 0 {
                CAPTURED_LOCATION.with(|slot| {
                    *slot.borrow_mut() = info
                        .location()
                        .map(|loc| format!("{}:{}", loc.file(), loc.line()));
                });
            } else {
                previous(info);
            }
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_state_minimal_builds() {
        let view = error_state("Something went wrong").build();
        let _ = view.id();
    }

    #[test]
    fn error_state_full_builds() {
        let view = error_state("Couldn't load")
            .description("Network unreachable.")
            .retry("Try again", || {})
            .build();
        let _ = view.id();
    }

    #[test]
    fn error_state_default_icon_matches_build_features() {
        // svg builds always have the built-in set (no loading step); only
        // no-svg builds fall back to the glyph.
        #[cfg(feature = "svg")]
        assert!(matches!(default_error_icon(), IconSource::Svg(_)));
        #[cfg(not(feature = "svg"))]
        assert!(matches!(default_error_icon(), IconSource::Glyph(_)));
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::*;
    use crate::component::{clear_for_test, sync_with_tree, take_dirty, take_pending_view};

    /// Runs `f` with the component registry cleared on both sides (it is a
    /// thread-local shared across serial tests) and the capture hook
    /// installed, so intentionally-caught test panics don't spray
    /// backtraces into test output.
    fn with_boundary_env<F: FnOnce()>(f: F) {
        install_panic_capture();
        clear_for_test();
        f();
        clear_for_test();
    }

    /// Records every fallback invocation as (message, location, count) and
    /// keeps the latest reset handle so tests can drive re-arming.
    struct FallbackProbe {
        calls: RefCell<Vec<(String, Option<String>, u32)>>,
        reset: RefCell<Option<BoundaryReset>>,
    }

    impl FallbackProbe {
        fn new() -> Rc<Self> {
            Rc::new(Self {
                calls: RefCell::new(Vec::new()),
                reset: RefCell::new(None),
            })
        }

        fn install(self: &Rc<Self>, boundary: ErrorBoundary) -> View {
            let probe = Rc::clone(self);
            boundary
                .fallback(move |caught, reset| {
                    probe.calls.borrow_mut().push((
                        caught.message.clone(),
                        caught.location.clone(),
                        caught.count,
                    ));
                    *probe.reset.borrow_mut() = Some(reset);
                    View::new()
                })
                .build()
        }

        fn call_count(&self) -> usize {
            self.calls.borrow().len()
        }

        fn last(&self) -> (String, Option<String>, u32) {
            self.calls.borrow().last().cloned().unwrap()
        }

        fn reset_boundary(&self) {
            // Clone the handle out first: reset() re-runs the boundary
            // effect synchronously, and a re-panic re-enters the fallback,
            // which writes this same slot.
            let reset = self.reset.borrow().clone().unwrap();
            reset.reset();
        }
    }

    #[test]
    fn successful_build_never_touches_fallback() {
        with_boundary_env(|| {
            let probe = FallbackProbe::new();
            let view = probe.install(error_boundary("ok", View::new));
            assert_eq!(view.get_key(), Some("ok"));
            assert_eq!(probe.call_count(), 0);
        });
    }

    #[test]
    fn catches_initial_build_panic() {
        with_boundary_env(|| {
            let probe = FallbackProbe::new();
            let view = probe.install(error_boundary("boom", || panic!("kaboom")));
            // The fallback view came back through the normal component
            // return path, carrying the boundary key.
            assert_eq!(view.get_key(), Some("boom"));
            assert_eq!(probe.call_count(), 1);
            let (message, location, count) = probe.last();
            assert_eq!(message, "kaboom");
            assert_eq!(count, 1);
            // The capture hook is installed in this env, so the panic site
            // (this file) must be attributed.
            assert!(
                location
                    .as_deref()
                    .unwrap_or("")
                    .contains("error_boundary.rs"),
                "expected this file in location, got {location:?}"
            );
        });
    }

    #[test]
    fn catches_rebuild_panic_and_quarantines() {
        with_boundary_env(|| {
            let sig = Signal::new(0_i32);
            let build_runs = Rc::new(Cell::new(0_u32));
            let probe = FallbackProbe::new();

            let _view = probe.install(error_boundary("b", {
                let sig = sig.clone();
                let build_runs = build_runs.clone();
                move || {
                    build_runs.set(build_runs.get() + 1);
                    assert!(sig.get() == 0, "data went bad");
                    View::new()
                }
            }));
            assert_eq!(build_runs.get(), 1);
            assert_eq!(probe.call_count(), 0);

            sync_with_tree(|k| k == "b");

            // The rebuild — the common failure site — panics and is caught.
            sig.set(1);
            assert_eq!(build_runs.get(), 2);
            assert_eq!(probe.call_count(), 1);
            assert_eq!(
                take_dirty().len(),
                1,
                "fallback must flow as a partial update"
            );
            assert!(take_pending_view("b").is_some());

            // Quarantine: the catching run still held a partial dependency
            // on `sig`, so this change re-runs the boundary effect — which
            // takes the caught branch and must NOT re-enter the closure.
            sig.set(2);
            assert_eq!(build_runs.get(), 2, "quarantined closure must not re-run");
            assert_eq!(probe.call_count(), 2);

            // That caught-branch run retracked dependencies down to the
            // epoch signal, so the stale subscription is gone: further
            // changes no longer reach the boundary at all.
            sig.set(3);
            assert_eq!(build_runs.get(), 2);
            assert_eq!(probe.call_count(), 2, "retracking must drop the stale dep");
        });
    }

    #[test]
    fn reset_rearms_retries_and_recovers() {
        with_boundary_env(|| {
            let sig = Signal::new(1_i32);
            let build_runs = Rc::new(Cell::new(0_u32));
            let probe = FallbackProbe::new();

            let _view = probe.install(error_boundary("r", {
                let sig = sig.clone();
                let build_runs = build_runs.clone();
                move || {
                    build_runs.set(build_runs.get() + 1);
                    assert!(sig.get() == 0, "still broken");
                    View::new()
                }
            }));
            sync_with_tree(|k| k == "r");
            // Initial build caught (sig starts at 1).
            assert_eq!(probe.call_count(), 1);
            assert_eq!(probe.last().2, 1);

            // Retry while the data is still bad: the closure re-runs and
            // re-panics; the catch count advances.
            probe.reset_boundary();
            assert_eq!(build_runs.get(), 2);
            assert_eq!(probe.call_count(), 2);
            assert_eq!(probe.last().2, 2, "count survives reset");

            // Fix the data. The catching run's partial deps included `sig`,
            // so this write re-runs the caught branch (fallback call 3) —
            // but must not re-enter the quarantined closure on its own.
            sig.set(0);
            assert_eq!(build_runs.get(), 2);

            // Retry with good data: the build succeeds and the recovered
            // subtree flows out as a partial update.
            probe.reset_boundary();
            assert_eq!(build_runs.get(), 3);
            let _ = take_dirty();
            assert!(take_pending_view("r").is_some());
            // No new fallback call for the successful rebuild.
            assert_eq!(probe.last().2, 2);
        });
    }

    #[test]
    fn reset_on_armed_boundary_is_a_noop() {
        with_boundary_env(|| {
            let sig = Signal::new(1_i32);
            let build_runs = Rc::new(Cell::new(0_u32));
            let probe = FallbackProbe::new();

            let _view = probe.install(error_boundary("n", {
                let sig = sig.clone();
                let build_runs = build_runs.clone();
                move || {
                    build_runs.set(build_runs.get() + 1);
                    assert!(sig.get() == 0);
                    View::new()
                }
            }));
            sync_with_tree(|k| k == "n");

            // Recover fully: fix the data, reset, successful rebuild.
            let reset = probe.reset.borrow().clone().unwrap();
            sig.set(0);
            reset.reset();
            assert_eq!(build_runs.get(), 2);

            // Boundary is armed and healthy; a spurious reset must not
            // bump the epoch and force a wasted rebuild.
            reset.reset();
            assert_eq!(build_runs.get(), 2);
        });
    }

    #[test]
    fn nested_inner_boundary_contains_the_panic() {
        with_boundary_env(|| {
            let outer_probe = FallbackProbe::new();
            let inner_probe = FallbackProbe::new();

            let inner_probe_for_build = Rc::clone(&inner_probe);
            let view = outer_probe.install(error_boundary("outer", move || {
                let inner =
                    inner_probe_for_build.install(error_boundary("inner", || panic!("inner bug")));
                View::new().child(inner)
            }));

            assert_eq!(view.get_key(), Some("outer"));
            assert_eq!(inner_probe.call_count(), 1, "innermost boundary catches");
            assert_eq!(outer_probe.call_count(), 0, "outer subtree unaffected");
        });
    }

    #[test]
    fn sibling_component_survives_a_catch() {
        with_boundary_env(|| {
            let bad_sig = Signal::new(0_i32);
            let sib_sig = Signal::new(0_i32);
            let sib_runs = Rc::new(Cell::new(0_u32));
            let probe = FallbackProbe::new();

            let _boundary = probe.install(error_boundary("bad", {
                let bad_sig = bad_sig.clone();
                move || {
                    assert!(bad_sig.get() == 0);
                    View::new()
                }
            }));
            let _sibling = crate::component::component("sib", {
                let sib_sig = sib_sig.clone();
                let sib_runs = sib_runs.clone();
                move || {
                    let _ = sib_sig.get();
                    sib_runs.set(sib_runs.get() + 1);
                    View::new()
                }
            });
            sync_with_tree(|k| k == "bad" || k == "sib");

            bad_sig.set(1);
            assert_eq!(probe.call_count(), 1);

            // The sibling's effect is alive and flushing after the catch.
            sib_sig.set(1);
            assert_eq!(sib_runs.get(), 2);
        });
    }

    #[test]
    fn payload_messages_are_extracted() {
        with_boundary_env(|| {
            let probe = FallbackProbe::new();
            let _v = probe.install(error_boundary("p-str", || panic!("plain literal")));
            assert_eq!(probe.last().0, "plain literal");
        });
        with_boundary_env(|| {
            let probe = FallbackProbe::new();
            let _v = probe.install(error_boundary("p-fmt", || panic!("value = {}", 42)));
            assert_eq!(probe.last().0, "value = 42");
        });
        with_boundary_env(|| {
            let probe = FallbackProbe::new();
            let _v = probe.install(error_boundary("p-any", || std::panic::panic_any(7_usize)));
            assert_eq!(probe.last().0, "<non-string panic payload>");
        });
    }

    #[test]
    fn default_fallback_is_an_error_state() {
        with_boundary_env(|| {
            // No custom fallback: the boundary must still return a view
            // (the error_state presentation) rather than propagate.
            let view = error_boundary("d", || panic!("bug")).build();
            assert_eq!(view.get_key(), Some("d"));
        });
    }
}
