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
//! transition_group(shared_transition().duration(Duration::from_millis(400)), || {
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

use std::time::Duration;

use lumina::Transition;
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
use lumina::layout::ViewTree;

/// The completion callback of a [`SharedTransition`], parked on the app
/// runner while the morph flies.
pub(crate) type OnComplete = Box<dyn FnOnce()>;

/// Configures a shared-element morph for the next rebuild.
///
/// Created with [`shared_transition()`]. `duration` and `curve` map onto the
/// engine's spring vocabulary ([`Transition`]); `on_complete` fires once the
/// runner observes the settled morph, just before it clears the engine slot.
///
/// See the [module docs](self) for the full lifecycle.
#[must_use = "a SharedTransition does nothing until begun — pass it to transition_group or call begin()"]
pub struct SharedTransition {
    duration: Option<Duration>,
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

    /// Sets the duration: how long until the morph reads as arrived, as a
    /// [`Transition`]'s duration is (without bounce, 1.4% of the way is
    /// left). Preserves the bounce of the configured
    /// [`curve`](Self::curve). Zero is instant.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Sets the spring driving the morph. Accepts the engine's presets
    /// ([`Transition::SMOOTH`], [`Transition::BOUNCY`], …) or a custom
    /// [`Transition`]. A [`duration`](Self::duration) set alongside overrides
    /// the curve's duration while keeping its bounce.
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
    /// Exposed for consumers that drive a [`ViewTree`]
    /// directly (the compositor-bridge path) and call
    /// [`begin_shared_transition`](lumina::ViewTree::begin_shared_transition)
    /// themselves; apps on the runner use [`begin`](Self::begin) or
    /// [`transition_group`] instead.
    pub fn transition(&self) -> Transition {
        match self.duration {
            Some(duration) => Transition::spring(duration, self.curve.bounce()),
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
        crate::window_scope::with_ambient(|ambient| {
            *ambient.pending_shared_transition.borrow_mut() = Some(self);
        });
    }

    #[cfg(any(feature = "app-runner", feature = "test-harness"))]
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
/// transition_group(shared_transition().duration(Duration::from_millis(400)), || {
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

/// Takes the ambient armed transition, if any.
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
pub(crate) fn take_pending() -> Option<SharedTransition> {
    crate::window_scope::with_ambient(|ambient| {
        ambient.pending_shared_transition.borrow_mut().take()
    })
}

/// Arms the ambient pending transition (if any) on `tree`, immediately before
/// the runner's `set_root` — the engine captures old-side snapshots during
/// that rebuild. Parks the completion callback in `on_complete`, replacing
/// (and dropping unfired) the callback of an interrupted predecessor: the
/// engine snap-commits the old morph, and firing its callback for a swap it
/// never finished would double-run app logic.
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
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
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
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
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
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
    #[cfg(feature = "app-runner")]
    use std::rc::Rc;

    #[cfg(feature = "app-runner")]
    use lumina::{Color, View};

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
    fn duration_is_the_springs_duration() {
        let t = shared_transition()
            .duration(Duration::from_millis(600))
            .transition();
        assert_eq!(t, Transition::spring(Duration::from_millis(600), 0.0));
    }

    #[test]
    fn duration_preserves_the_curves_bounce() {
        let t = shared_transition()
            .curve(Transition::BOUNCY)
            .duration(Duration::from_millis(500))
            .transition();
        assert_eq!(
            t,
            Transition::spring(Duration::from_millis(500), Transition::BOUNCY.bounce())
        );
    }

    #[test]
    fn no_duration_is_instant() {
        let t = shared_transition().duration(Duration::ZERO).transition();
        assert_eq!(t, Transition::INSTANT);
    }

    #[test]
    fn begin_parks_in_the_ambient_slot() {
        shared_transition().begin();
        assert!(
            crate::window_scope::with_ambient(|a| a.pending_shared_transition.borrow_mut().take())
                .is_some()
        );
        assert!(crate::window_scope::with_ambient(|a| a
            .pending_shared_transition
            .borrow()
            .is_none()));
    }

    #[test]
    fn transition_group_arms_before_swap() {
        let armed_during_swap = Cell::new(false);
        transition_group(shared_transition(), || {
            armed_during_swap.set(crate::window_scope::with_ambient(|a| {
                a.pending_shared_transition.borrow().is_some()
            }));
        });
        assert!(armed_during_swap.get(), "swap must observe the armed slot");
        crate::window_scope::with_ambient(|a| a.pending_shared_transition.borrow_mut().take());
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
