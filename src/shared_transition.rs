//! Shared-element (hero) transitions for state-driven view swaps.
//!
//! A shared element is a view tagged with
//! [`View::transition_id`](lumina::View::transition_id) that exists
//! in both the old and new tree of a rebuild: when the swap is armed with a
//! [`SharedTransition`], the engine morphs it from its old laid-out geometry
//! to its new one — position, size, corner radius, background — while its
//! content cross-fades. lumina-ui never interpolates or composites anything
//! itself; it arms the engine primitive and observes completion.
//!
//! # Two ways in
//!
//! **State-driven swaps** (this module): wrap the state change that rebuilds
//! the view in [`transition_group`]:
//!
//! ```ignore
//! // In an event handler. The build fn returns the card for `None` and the
//! // detail view for `Some(id)`; both tag the hero with the same id.
//! transition_group(shared_transition().duration(0.4), || {
//!     selected.set(Some(id));
//! });
//! ```
//!
//! **[`NavigationStack`](crate::NavigationStack) routes**: tagging views is
//! sufficient. `begin_screen_transition` auto-matches `transition_id`s between
//! the outgoing and incoming screens and flies the heroes on the push's own
//! spring — no arming call, no builder.
//!
//! # Lifecycle
//!
//! [`SharedTransition::begin`] parks the configuration in an ambient slot;
//! the app runner picks it up immediately before the next
//! [`set_root`](lumina::ViewTree::set_root) (arming the engine so old-side
//! snapshots capture during that rebuild), ticks the morph each frame, and —
//! on observing completion — fires [`on_complete`](SharedTransition::on_complete)
//! and clears the engine slot. Nothing matched, or reduced motion, completes
//! immediately, so `on_complete` fires unconditionally: completion observation
//! is uniform.

use std::cell::RefCell;

use lumina::Transition;
#[cfg(feature = "app-runner")]
use lumina::layout::ViewTree;

/// The completion callback of a [`SharedTransition`], parked on the app
/// runner while the morph flies.
pub(crate) type OnComplete = Box<dyn FnOnce()>;

/// A spring's motion reads as finished after about three time constants
/// (~95% settled, critically damped), so a requested duration maps to a
/// response time of a third of it.
const SETTLE_RESPONSES: f32 = 3.0;

/// Durations below this (seconds) would produce effectively infinite
/// stiffness; [`Transition::INSTANT`] territory.
const MIN_DURATION: f32 = 0.01;

/// Configures a shared-element morph for the next rebuild.
///
/// Created with [`shared_transition()`]. `duration` and `curve` map onto the
/// engine's spring vocabulary ([`Transition`]); `on_complete` fires once the
/// runner observes the settled morph, just before it clears the engine slot.
///
/// See the [module docs](self) for the full lifecycle.
#[must_use = "a SharedTransition does nothing until begun — pass it to transition_group or call begin()"]
pub struct SharedTransition {
    duration: Option<f32>,
    curve: Transition,
    on_complete: Option<OnComplete>,
}

impl Default for SharedTransition {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedTransition {
    /// A shared transition with the default spring ([`Transition::SMOOTH`]).
    pub fn new() -> Self {
        Self {
            duration: None,
            curve: Transition::SMOOTH,
            on_complete: None,
        }
    }

    /// Sets the perceived duration in seconds — how long until the morph
    /// reads as arrived (~95% settled). Preserves the damping character of
    /// the configured [`curve`](Self::curve).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = Some(seconds.max(MIN_DURATION));
        self
    }

    /// Sets the spring driving the morph. Accepts the engine's presets
    /// ([`Transition::SMOOTH`], [`Transition::BOUNCY`], …) or a custom
    /// [`Transition`]. A [`duration`](Self::duration) set alongside overrides
    /// the curve's speed while keeping its damping (bounce) character.
    pub fn curve(mut self, curve: Transition) -> Self {
        self.curve = curve;
        self
    }

    /// Registers a callback fired when the morph completes, immediately
    /// before the engine slot is cleared. Fires exactly once per begun
    /// transition — including the instant-completion cases (nothing matched,
    /// reduced motion) — unless the transition is superseded by a newer
    /// [`begin`](Self::begin) first, which drops the callback unfired.
    pub fn on_complete(mut self, f: impl FnOnce() + 'static) -> Self {
        self.on_complete = Some(Box::new(f));
        self
    }

    /// The engine spring this configuration maps to.
    ///
    /// Exposed for consumers that drive a [`ViewTree`](lumina::ViewTree)
    /// directly (the compositor-bridge path) and call
    /// [`begin_shared_transition`](lumina::ViewTree::begin_shared_transition)
    /// themselves; apps on the runner use [`begin`](Self::begin) or
    /// [`transition_group`] instead.
    pub fn transition(&self) -> Transition {
        match self.duration {
            Some(seconds) => Transition::response(seconds / SETTLE_RESPONSES, self.curve.damping),
            None => self.curve,
        }
    }

    /// Arms this transition for the next rebuild: the state change that
    /// follows (a signal write in the same event handler) triggers the swap
    /// the morph rides. Replaces — and drops the callback of — any
    /// previously armed transition that hasn't begun yet.
    ///
    /// [`transition_group`] wraps `begin` and the state change in one call.
    pub fn begin(self) {
        PENDING.with(|slot| *slot.borrow_mut() = Some(self));
    }

    #[cfg(feature = "app-runner")]
    fn into_parts(self) -> (Transition, Option<OnComplete>) {
        (self.transition(), self.on_complete)
    }
}

/// A shared-element transition with default settings. Configure with
/// [`duration`](SharedTransition::duration), [`curve`](SharedTransition::curve),
/// and [`on_complete`](SharedTransition::on_complete), then pass to
/// [`transition_group`] (or call [`begin`](SharedTransition::begin)).
pub fn shared_transition() -> SharedTransition {
    SharedTransition::new()
}

/// Runs `swap` — the state change that rebuilds the view — with `transition`
/// armed, so every element tagged with the same
/// [`transition_id`](lumina::View::transition_id) in the old and new tree
/// morphs across the swap.
///
/// ```ignore
/// transition_group(shared_transition().duration(0.4), || {
///     expanded.set(true);
/// });
/// ```
///
/// Elements present on only one side don't morph (presence enter/exit still
/// applies); an id duplicated within one tree sits that rebuild out.
/// [`NavigationStack`](crate::NavigationStack) routes need no
/// `transition_group` — tagged views auto-match on navigation.
pub fn transition_group(transition: SharedTransition, swap: impl FnOnce()) {
    transition.begin();
    swap();
}

thread_local! {
    /// The transition armed for the next rebuild, parked between the event
    /// handler that begins it and the runner's next `set_root`.
    static PENDING: RefCell<Option<SharedTransition>> = const { RefCell::new(None) };
}

/// Takes the ambient armed transition, if any.
#[cfg(feature = "app-runner")]
pub(crate) fn take_pending() -> Option<SharedTransition> {
    PENDING.with(|slot| slot.borrow_mut().take())
}

/// Arms the ambient pending transition (if any) on `tree`, immediately before
/// the runner's `set_root` — the engine captures old-side snapshots during
/// that rebuild. Parks the completion callback in `on_complete`, replacing
/// (and dropping unfired) the callback of an interrupted predecessor: the
/// engine snap-commits the old morph, and firing its callback for a swap it
/// never finished would double-run app logic.
#[cfg(feature = "app-runner")]
pub(crate) fn arm_pending(tree: &mut ViewTree, on_complete: &mut Option<OnComplete>) {
    if let Some(pending) = take_pending() {
        let (transition, callback) = pending.into_parts();
        tree.begin_shared_transition(transition);
        *on_complete = callback;
    }
}

/// Drains a transition armed while no tree exists yet (before the first
/// build): there is no old side to morph from, but completion observation
/// stays uniform — the callback still fires, as it would for an armed swap
/// where nothing matched.
#[cfg(feature = "app-runner")]
pub(crate) fn drain_pending_without_tree() {
    if let Some(pending) = take_pending()
        && let (_, Some(callback)) = pending.into_parts()
    {
        callback();
    }
}

/// The runner's completion handshake, called once per frame after layout: a
/// settled standalone morph fires its parked callback and clears the engine
/// slot (restoring the suppressed live destination — pixel-identical to the
/// settled morph). Screen-synced morphs are left alone; they live and die
/// with the screen transition (`clear_screen_transition` clears them).
/// Returns whether a transition was finished.
#[cfg(feature = "app-runner")]
pub(crate) fn finish_completed(tree: &mut ViewTree, on_complete: &mut Option<OnComplete>) -> bool {
    let done = tree
        .shared_transition()
        .is_some_and(|t| t.is_completed() && !t.is_screen_synced());
    if done {
        if let Some(callback) = on_complete.take() {
            callback();
        }
        tree.clear_shared_transition();
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::f32::consts::PI;
    #[cfg(feature = "app-runner")]
    use std::rc::Rc;

    #[cfg(feature = "app-runner")]
    use lumina::{Color, View};

    fn stiffness_for_response(response: f32) -> f32 {
        let omega = 2.0 * PI / response;
        omega * omega
    }

    #[test]
    fn default_maps_to_smooth() {
        assert_eq!(shared_transition().transition(), Transition::SMOOTH);
    }

    #[test]
    fn curve_without_duration_passes_through() {
        let t = shared_transition().curve(Transition::BOUNCY).transition();
        assert_eq!(t, Transition::BOUNCY);
    }

    #[test]
    fn duration_maps_to_response_time() {
        let t = shared_transition().duration(0.6).transition();
        let expected = stiffness_for_response(0.6 / SETTLE_RESPONSES);
        assert!((t.stiffness - expected).abs() < 1e-3);
        assert_eq!(t.damping, Transition::SMOOTH.damping);
    }

    #[test]
    fn duration_preserves_curve_damping() {
        let t = shared_transition()
            .curve(Transition::BOUNCY)
            .duration(0.3)
            .transition();
        assert_eq!(t.damping, Transition::BOUNCY.damping);
        assert!((t.stiffness - stiffness_for_response(0.1)).abs() < 1e-3);
    }

    #[test]
    fn zero_duration_clamps_instead_of_exploding() {
        let t = shared_transition().duration(0.0).transition();
        assert!(t.stiffness.is_finite());
    }

    #[test]
    fn begin_parks_in_the_ambient_slot() {
        shared_transition().begin();
        assert!(PENDING.with(|slot| slot.borrow_mut().take()).is_some());
        assert!(PENDING.with(|slot| slot.borrow().is_none()));
    }

    #[test]
    fn transition_group_arms_before_swap() {
        let armed_during_swap = Cell::new(false);
        transition_group(shared_transition(), || {
            armed_during_swap.set(PENDING.with(|slot| slot.borrow().is_some()));
        });
        assert!(armed_during_swap.get(), "swap must observe the armed slot");
        PENDING.with(|slot| slot.borrow_mut().take());
    }

    /// A minimal opaque two-view tree; `hero` tags the inner box.
    #[cfg(feature = "app-runner")]
    fn route(background: Color, hero_size: f32) -> View {
        View::new()
            .with_style(move |s| {
                s.background(background)
                    .width_percent(100.0)
                    .height_percent(100.0)
            })
            .child(View::new().transition_id("hero").with_style(move |s| {
                s.width(hero_size)
                    .height(hero_size)
                    .background(Color::WHITE)
            }))
    }

    /// The runner's handshake, driven exactly as `app.rs` drives it, against
    /// a tree whose heroes never rendered (so nothing matches and the engine
    /// completes instantly — the uniform-completion contract).
    #[cfg(feature = "app-runner")]
    #[test]
    fn lifecycle_handshake_fires_on_complete_and_clears() {
        let mut tree = ViewTree::new(route(Color::BLACK, 40.0)).expect("tree");
        tree.compute_layout(200.0, 200.0).expect("layout");

        let completed = Rc::new(Cell::new(false));
        let observed = completed.clone();
        transition_group(
            shared_transition().on_complete(move || observed.set(true)),
            || {},
        );

        let mut parked: Option<OnComplete> = None;
        arm_pending(&mut tree, &mut parked);
        assert!(parked.is_some(), "callback parks with the runner");

        tree.set_root(route(Color::WHITE, 120.0)).expect("set_root");
        tree.compute_layout(200.0, 200.0).expect("layout");
        tree.update_shared_transition(1.0 / 60.0);

        assert!(finish_completed(&mut tree, &mut parked));
        assert!(completed.get(), "on_complete fired");
        assert!(tree.shared_transition().is_none(), "slot cleared");
        assert!(
            !finish_completed(&mut tree, &mut parked),
            "handshake inert once cleared"
        );
    }

    #[cfg(feature = "app-runner")]
    #[test]
    fn superseding_begin_drops_predecessor_callback() {
        let mut tree = ViewTree::new(route(Color::BLACK, 40.0)).expect("tree");
        tree.compute_layout(200.0, 200.0).expect("layout");

        let first_fired = Rc::new(Cell::new(false));
        let observed = first_fired.clone();
        shared_transition()
            .on_complete(move || observed.set(true))
            .begin();
        let mut parked: Option<OnComplete> = None;
        arm_pending(&mut tree, &mut parked);

        // A newer begin before the first completes replaces the parked callback.
        shared_transition().begin();
        arm_pending(&mut tree, &mut parked);
        assert!(parked.is_none());

        tree.set_root(route(Color::WHITE, 120.0)).expect("set_root");
        tree.compute_layout(200.0, 200.0).expect("layout");
        finish_completed(&mut tree, &mut parked);
        assert!(!first_fired.get(), "superseded callback must not fire");
    }

    #[cfg(feature = "app-runner")]
    #[test]
    fn drain_without_tree_still_completes() {
        let fired = Rc::new(Cell::new(false));
        let observed = fired.clone();
        shared_transition()
            .on_complete(move || observed.set(true))
            .begin();
        drain_pending_without_tree();
        assert!(fired.get());
        assert!(take_pending().is_none());
    }
}
