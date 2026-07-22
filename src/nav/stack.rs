//! [`NavigationStack`]: renders the top of a [`NavPath`] as the live screen.

use std::rc::Rc;
use std::sync::Arc;

use lumina::layout::{NavDirection, ScreenTransitionStyle};
use lumina::{Role, Signal, Transition, View, ViewTransition};

use super::path::{NavEntry, NavPath, PendingTransition, PopAttempt};
use super::scope::EntryScope;
use crate::component;

/// Spring preset driving the screen-transition progress (~250 ms, critically
/// damped). Slide and fade both ride this one spring; `Custom` reuses it too.
const SCREEN_TRANSITION_SPRING: Transition = Transition::SMOOTH;

/// How a screen change animates.
///
/// Each variant maps to a lumina [`ScreenTransitionStyle`], which the engine's
/// `ScreenTransition` primitive composites over the live screen for the duration
/// of the animation. When the user prefers reduced motion (see
/// [`reduce_motion`](crate::reduce_motion)), every variant collapses to an
/// instant swap.
#[derive(Clone)]
pub enum NavTransition {
    /// Incoming slides in from the trailing edge while the outgoing screen
    /// parallaxes out beneath it (iOS-style drill-in).
    SlidePush,
    /// Cross-fade between screens — suits lateral / tab-style moves.
    Fade,
    /// Instant swap — no animation.
    None,
    /// App-defined per-role away-state curves.
    Custom(NavTransitionSpec),
}

impl NavTransition {
    /// A short name for tracing/observability.
    fn kind(&self) -> &'static str {
        match self {
            NavTransition::SlidePush => "slide_push",
            NavTransition::Fade => "fade",
            NavTransition::None => "none",
            NavTransition::Custom(_) => "custom",
        }
    }

    /// Maps to the lumina [`ScreenTransitionStyle`] the engine animates.
    fn to_style(&self) -> ScreenTransitionStyle {
        match self {
            NavTransition::SlidePush => ScreenTransitionStyle::slide(),
            NavTransition::Fade => ScreenTransitionStyle::Fade,
            NavTransition::None => ScreenTransitionStyle::None,
            NavTransition::Custom(spec) => ScreenTransitionStyle::Custom {
                incoming: spec.incoming.clone(),
                outgoing: spec.outgoing.clone(),
            },
        }
    }
}

/// Per-role away-state curves for [`NavTransition::Custom`].
///
/// Mirrors the lumina `ScreenTransitionStyle::Custom` payload (each role's
/// away-state is a [`ViewTransition`]), so [`NavTransition::to_style`] maps
/// it straight onto the engine's `Custom` style.
#[derive(Clone)]
pub struct NavTransitionSpec {
    /// The incoming screen's away-state at progress 0.
    pub incoming: ViewTransition,
    /// The outgoing screen's away-state at progress 0.
    pub outgoing: ViewTransition,
}

/// The transition payload a navigating [`NavigationStack`] build attaches to its
/// screen container via `user_data`, for [`StandardResolver`] to discover.
///
/// It is deliberately **non-generic** (no `R`): the two screen views are
/// pre-bound into type-erased builders so the resolver — which knows nothing
/// about the app's route type — can materialize the outgoing and incoming
/// screens, lay them out, and emit a `lumina::ScreenTransition`. The resolver
/// runs the begin/keep/clear state machine keyed on [`id`](Self::id) and flips
/// [`completed`](Self::completed) once the engine reports the transition
/// settled.
///
/// [`StandardResolver`]: crate::overlay::StandardResolver
#[derive(Clone)]
// Read only by the overlay resolver; without `overlays` the registration is
// still attached as inert user data.
#[cfg_attr(not(feature = "overlays"), allow(dead_code))]
pub(crate) struct NavTransitionRegistration {
    /// Identifies this transition so the resolver begins it exactly once and
    /// replaces an in-flight one on interruption. Matches
    /// [`PendingTransition::id`](super::path::PendingTransition).
    pub(crate) id: u64,
    /// Builds the entering screen's view (becomes the live content; rendered as
    /// the incoming snapshot during the animation).
    pub(crate) incoming: Arc<dyn Fn() -> View>,
    /// Builds the leaving screen's view (the outgoing snapshot).
    pub(crate) outgoing: Arc<dyn Fn() -> View>,
    /// How the two screens animate.
    pub(crate) style: ScreenTransitionStyle,
    /// Push (drill-in) vs pop (back) — sets which screen is on top and the slide
    /// sign.
    pub(crate) direction: NavDirection,
    /// The spring preset driving the shared progress.
    pub(crate) transition: Transition,
    /// Flipped by the resolver on settle; observed by the build effect to drop
    /// the registration and the pending record.
    pub(crate) completed: Signal<bool>,
}

/// Renders the top route of a [`NavPath`] as the live main-tree content and
/// owns back behavior.
///
/// `NavigationStack` injects no chrome — no title bar, no back chevron. Chrome
/// is the app's design decision; the stack exposes the mechanism (the
/// [`NavPath`] back helpers, the [pop guard](Self::block_pop), and lifecycle
/// hooks) and renders the screen.
///
/// ```ignore
/// let nav = NavPath::new(Route::Home);
///
/// NavigationStack::new(&nav)
///     .destination(|route, scope| match route {
///         Route::Home       => home_view(),
///         Route::Detail(id) => detail_view(*id, scope),
///         Route::Settings   => settings_view(),
///     })
///     .screen_label(|route| route_title(route))
///     .build()
/// ```
pub struct NavigationStack<R> {
    path: NavPath<R>,
    destination: Option<Rc<dyn Fn(&R, &EntryScope) -> View>>,
    transition: NavTransition,
    transition_for: Option<Rc<dyn Fn(&R, &R) -> NavTransition>>,
    on_appear: Option<Rc<dyn Fn(&R)>>,
    on_disappear: Option<Rc<dyn Fn(&R)>>,
    screen_label: Option<Rc<dyn Fn(&R) -> String>>,
    block_pop: Option<Signal<bool>>,
    on_pop_blocked: Option<Rc<dyn Fn(PopAttempt)>>,
}

impl<R: Clone + PartialEq + 'static> NavigationStack<R> {
    /// Creates a stack bound to a navigation path.
    pub fn new(path: &NavPath<R>) -> Self {
        Self {
            path: path.clone(),
            destination: None,
            transition: NavTransition::SlidePush,
            transition_for: None,
            on_appear: None,
            on_disappear: None,
            screen_label: None,
            block_pop: None,
            on_pop_blocked: None,
        }
    }

    /// Sets the screen builder: maps the top route + its [`EntryScope`] to a
    /// view. Required — without it `build` returns an empty placeholder.
    pub fn destination<F: Fn(&R, &EntryScope) -> View + 'static>(mut self, f: F) -> Self {
        self.destination = Some(Rc::new(f));
        self
    }

    /// Sets the default transition (default [`NavTransition::SlidePush`]).
    pub fn transition(mut self, transition: NavTransition) -> Self {
        self.transition = transition;
        self
    }

    /// Picks the transition per edge from `(from, to)` routes — e.g. slide for
    /// a drill-down, fade for a lateral move. Overrides [`transition`](Self::transition).
    pub fn transition_for<F: Fn(&R, &R) -> NavTransition + 'static>(mut self, f: F) -> Self {
        self.transition_for = Some(Rc::new(f));
        self
    }

    /// Blocks pops while `blocked` reads `true`. Catches **every** pop source
    /// (back, programmatic, system back) routed through [`NavPath`], so a
    /// "discard changes?" guard cannot be bypassed. Pair with
    /// [`on_pop_blocked`](Self::on_pop_blocked).
    pub fn block_pop(mut self, blocked: &Signal<bool>) -> Self {
        self.block_pop = Some(blocked.clone());
        self
    }

    /// Fires when a pop is prevented by [`block_pop`](Self::block_pop). The app
    /// shows a confirm affordance and, on confirm, calls
    /// [`PopAttempt::proceed`] (or clears the flag and re-pops).
    pub fn on_pop_blocked<F: Fn(PopAttempt) + 'static>(mut self, f: F) -> Self {
        self.on_pop_blocked = Some(Rc::new(f));
        self
    }

    /// Called with the entering route on every committed navigation (including
    /// the initial screen).
    pub fn on_appear<F: Fn(&R) + 'static>(mut self, f: F) -> Self {
        self.on_appear = Some(Rc::new(f));
        self
    }

    /// Called with the leaving route on every committed navigation.
    pub fn on_disappear<F: Fn(&R) + 'static>(mut self, f: F) -> Self {
        self.on_disappear = Some(Rc::new(f));
        self
    }

    /// Sets the accessible label for each screen, by route. Enables the spoken
    /// screen-change announcement: on navigation, focus moves to the new
    /// screen's container and the screen reader announces this label.
    pub fn screen_label<F: Fn(&R) -> String + 'static>(mut self, f: F) -> Self {
        self.screen_label = Some(Rc::new(f));
        self
    }

    /// Renders the current top screen, plus an animated transition over it when
    /// navigating.
    ///
    /// The live top screen is *always* rendered as ordinary main-tree content,
    /// so navigation works with or without a resolver installed. On a navigating
    /// build a [`NavTransitionRegistration`] is also attached:
    /// [`StandardResolver`] discovers it and composites the outgoing/incoming
    /// snapshots *over* the live screen for the duration of the animation, then
    /// drops them. Because the content underneath is already the destination,
    /// the hand-off is seamless and needs no placeholder.
    ///
    /// [`StandardResolver`]: crate::overlay::StandardResolver
    pub fn build(self) -> View {
        // Install the pop guard so every NavPath pop source is gated by it.
        self.path
            .set_pop_guard(self.block_pop.clone(), self.on_pop_blocked.clone());

        let Some(destination) = self.destination.clone() else {
            tracing::warn!(
                "NavigationStack::build() called without .destination() — nothing to render"
            );
            return empty_screen();
        };

        let Some(top) = self.path.top_entry() else {
            // Degenerate empty path (only reachable via NavPath::from(vec![])).
            return empty_screen();
        };

        // Commit the navigation (lifecycle, focus, diff state) and, for an
        // animated edge, record the pending transition.
        self.commit_navigation(&top);

        // Always render the live top screen.
        let label = self
            .screen_label
            .as_ref()
            .map(|f| f(&top.route))
            .unwrap_or_default();
        let mut screen = self.build_screen(&destination, &top, &label);

        // Attach the transition registration while one is in flight. Reading
        // `completed` subscribes this build: when the resolver flips it on
        // settle, the build re-runs, drops the registration, and clears the
        // record.
        if let Some(pending) = self.path.pending_transition() {
            if pending.completed.get() {
                self.path.clear_pending_transition();
            } else {
                screen = screen.user_data(self.transition_registration(&destination, &pending));
            }
        }

        screen
    }

    /// Wraps a screen in its per-entry [`component`] (so widget keys are scoped
    /// to the entry and interaction state survives rebuilds), tags it as the
    /// focus + announcement target, and registers it as a back-request scope.
    ///
    /// Everything is attached *inside* the component closure: a subtree patch
    /// (an in-screen signal update re-running just this component) replaces
    /// the screen's root view with the closure's output, so anything attached
    /// outside would be lost on the first patch — the a11y role and label
    /// with it, and back would silently stop reaching this stack.
    fn build_screen(
        &self,
        destination: &Rc<dyn Fn(&R, &EntryScope) -> View>,
        entry: &NavEntry<R>,
        label: &str,
    ) -> View {
        let scope = self.path.scope_for(entry.id);
        let route = entry.route.clone();
        let destination = destination.clone();
        let label = label.to_string();
        let path = self.path.clone();
        component(entry_key(entry.id), move || {
            // A platform back request pops this stack — through the guard
            // (system_back), never a raw pop, so block_pop / on_pop_blocked
            // keep working. A blocked attempt still consumed the request:
            // the guard's owner is now showing its "discard?" UI. At the
            // root there is nothing to pop; decline so an enclosing scope
            // (an outer stack) can take the request.
            let back = crate::back::BackHandlerRegistration::new({
                let path = path.clone();
                move || {
                    if path.can_pop() {
                        path.system_back();
                        true
                    } else {
                        false
                    }
                }
            });
            let mut screen = destination(&route, &scope)
                .role(Role::Navigation)
                .focusable(true)
                .user_data(back);
            if !label.is_empty() {
                screen = screen.label(label.clone());
            }
            screen
        })
    }

    /// Detects a top-entry change; on a change, commits it immediately
    /// (lifecycle, focus, and diff state advance now — the live tree already
    /// renders the new top) and records a pending transition for animated edges.
    fn commit_navigation(&self, top: &NavEntry<R>) {
        let previous = self.path.committed_top();
        let changed = previous.as_ref().map(|p| p.id) != Some(top.id);
        if !changed {
            return;
        }

        // Record the commit *before* firing callbacks: if a hook triggers a
        // rebuild, the unchanged id stops it from re-firing (no loops).
        self.path.set_committed_top(Some(top.clone()));

        if let (Some(prev), Some(on_disappear)) = (&previous, &self.on_disappear) {
            on_disappear(&prev.route);
        }
        if let Some(on_appear) = &self.on_appear {
            on_appear(&top.route);
        }

        // Accessibility: move focus to the incoming screen's container after the
        // tree is rebuilt. A11y focus landing on the labeled container is what
        // the screen reader announces as the screen change. Focus is not made
        // visible (no ring) since the user did not keyboard-navigate here.
        let key = entry_key(top.id);
        crate::register_post_build(move |ctx| {
            ctx.set_focused(Some(key.clone()));
            ctx.set_focus_visible(false);
        });

        // Record an animated transition for this edge, unless it is the initial
        // screen or resolves to an instant swap (NavTransition::None or reduced
        // motion) — those hard-skip the transition machinery entirely.
        if let Some(prev) = previous {
            let transition = self.resolved_transition(&prev.route, &top.route);
            let reduced = crate::reduce_motion();
            tracing::trace!(
                transition = transition.kind(),
                reduced_motion = reduced,
                from = prev.id,
                to = top.id,
                "nav commit"
            );
            if !reduced && !matches!(transition, NavTransition::None) {
                self.path.begin_pending_transition(prev, top.clone());
            }
        }
    }

    /// Picks the [`NavTransition`] for an edge: the per-edge override if set,
    /// else the default.
    fn resolved_transition(&self, from: &R, to: &R) -> NavTransition {
        match &self.transition_for {
            Some(pick) => pick(from, to),
            None => self.transition.clone(),
        }
    }

    /// The [`ScreenTransitionStyle`] for an edge, collapsing to `None` (instant)
    /// under reduced motion.
    fn resolve_style(&self, from: &R, to: &R) -> ScreenTransitionStyle {
        if crate::reduce_motion() {
            ScreenTransitionStyle::None
        } else {
            self.resolved_transition(from, to).to_style()
        }
    }

    /// Derives the navigation direction from whether the leaving entry is still
    /// on the stack: a push leaves it below the new top, a pop / replace / reset
    /// removes it. `transition_for` can override the *style* per edge; the
    /// direction follows the stack shape.
    fn derive_direction(&self, from_id: u64) -> NavDirection {
        if self.path.contains_entry(from_id) {
            NavDirection::Push
        } else {
            NavDirection::Pop
        }
    }

    /// Builds the non-generic registration the resolver discovers, pre-binding
    /// both screens into type-erased builders.
    fn transition_registration(
        &self,
        destination: &Rc<dyn Fn(&R, &EntryScope) -> View>,
        pending: &PendingTransition<R>,
    ) -> NavTransitionRegistration {
        NavTransitionRegistration {
            id: pending.id,
            incoming: self.snapshot_builder(destination, &pending.to, "nav-transition-in"),
            outgoing: self.snapshot_builder(destination, &pending.from, "nav-transition-out"),
            style: self.resolve_style(&pending.from.route, &pending.to.route),
            direction: self.derive_direction(pending.from.id),
            transition: SCREEN_TRANSITION_SPRING,
            completed: pending.completed.clone(),
        }
    }

    /// Pre-binds one screen into a type-erased builder for the transition layer.
    ///
    /// The snapshot uses a dedicated component `key` (not the entry key) so it
    /// never collides with the live screen's component in the global registry,
    /// and its widget interaction state stays isolated from the live tree's. The
    /// snapshot is a frozen visual — discarded when the transition settles — so
    /// it carries no role/label/focus (the live screen owns navigation a11y).
    fn snapshot_builder(
        &self,
        destination: &Rc<dyn Fn(&R, &EntryScope) -> View>,
        entry: &NavEntry<R>,
        key: &'static str,
    ) -> Arc<dyn Fn() -> View> {
        let destination = destination.clone();
        let scope = self.path.scope_for(entry.id);
        let route = entry.route.clone();
        Arc::new(move || {
            let destination = destination.clone();
            let scope = scope.clone();
            let route = route.clone();
            component(key, move || destination(&route, &scope))
        })
    }
}

/// The stable view key for a screen container, by entry id.
fn entry_key(id: u64) -> String {
    format!("nav-entry-{id}")
}

/// The placeholder rendered when a stack has no destination or no top route.
fn empty_screen() -> View {
    View::new().role(Role::Navigation).label("No screen")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Clone, PartialEq, Debug)]
    enum Route {
        Home,
        Detail(u32),
    }

    fn title(route: &Route) -> String {
        match route {
            Route::Home => "Home".to_string(),
            Route::Detail(n) => format!("Detail {n}"),
        }
    }

    #[test]
    fn build_renders_top_route() {
        let nav = NavPath::new(Route::Home);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        let _view = NavigationStack::new(&nav)
            .destination(move |route, _scope| {
                sink.borrow_mut().push(route.clone());
                View::new().text(title(route))
            })
            .build();
        assert_eq!(*seen.borrow(), vec![Route::Home]);
    }

    #[test]
    fn build_keys_screen_to_entry_id() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(9));
        let id = nav.top_entry().unwrap().id;
        let view = NavigationStack::new(&nav)
            .destination(|route, _| View::new().text(title(route)))
            .build();
        assert_eq!(view.get_key(), Some(entry_key(id).as_str()));
    }

    #[test]
    fn lifecycle_fires_on_navigate() {
        let nav = NavPath::new(Route::Home);
        let appeared = Rc::new(RefCell::new(Vec::new()));
        let disappeared = Rc::new(RefCell::new(Vec::new()));

        let build = {
            let nav = nav.clone();
            let appeared = appeared.clone();
            let disappeared = disappeared.clone();
            move || {
                let a = appeared.clone();
                let d = disappeared.clone();
                NavigationStack::new(&nav)
                    .destination(|route, _| View::new().text(title(route)))
                    .on_appear(move |r| a.borrow_mut().push(r.clone()))
                    .on_disappear(move |r| d.borrow_mut().push(r.clone()))
                    .build()
            }
        };

        // Initial build → Home appears.
        let _ = build();
        assert_eq!(*appeared.borrow(), vec![Route::Home]);
        assert!(disappeared.borrow().is_empty());

        // Rebuild without navigating → no re-fire.
        let _ = build();
        assert_eq!(*appeared.borrow(), vec![Route::Home]);

        // Navigate → Home disappears, Detail appears.
        nav.push(Route::Detail(1));
        let _ = build();
        assert_eq!(*appeared.borrow(), vec![Route::Home, Route::Detail(1)]);
        assert_eq!(*disappeared.borrow(), vec![Route::Home]);
    }

    #[test]
    fn empty_destination_returns_placeholder() {
        let nav = NavPath::new(Route::Home);
        // No destination set → placeholder, no panic.
        let _view = NavigationStack::new(&nav).build();
    }

    #[test]
    fn block_pop_is_wired_through_to_navpath() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        let blocked = Signal::new(true);
        let fired = Rc::new(RefCell::new(0));
        let sink = fired.clone();

        let _view = NavigationStack::new(&nav)
            .destination(|route, _| View::new().text(title(route)))
            .block_pop(&blocked)
            .on_pop_blocked(move |_| *sink.borrow_mut() += 1)
            .build();

        // The guard installed by build() now gates NavPath pops.
        assert_eq!(nav.pop(), None);
        assert_eq!(nav.depth(), 2);
        assert_eq!(*fired.borrow(), 1);
    }

    // --- transitions ---------------------------------------------------------

    #[test]
    fn maps_nav_transition_to_style() {
        assert!(matches!(
            NavTransition::SlidePush.to_style(),
            ScreenTransitionStyle::Slide { .. }
        ));
        assert!(matches!(
            NavTransition::Fade.to_style(),
            ScreenTransitionStyle::Fade
        ));
        assert!(matches!(
            NavTransition::None.to_style(),
            ScreenTransitionStyle::None
        ));

        let spec = NavTransitionSpec {
            incoming: ViewTransition::offset(5.0, 0.0),
            outgoing: ViewTransition::fade(),
        };
        match NavTransition::Custom(spec.clone()).to_style() {
            ScreenTransitionStyle::Custom { incoming, outgoing } => {
                assert_eq!(incoming, spec.incoming);
                assert_eq!(outgoing, spec.outgoing);
            }
            other => panic!("Custom must map to Custom, got {other:?}"),
        }
    }

    #[test]
    fn resolve_style_collapses_under_reduced_motion() {
        let nav = NavPath::new(Route::Home);
        let stack = NavigationStack::new(&nav).destination(|r, _| View::new().text(title(r)));

        crate::set_reduce_motion(true);
        assert!(matches!(
            stack.resolve_style(&Route::Home, &Route::Detail(1)),
            ScreenTransitionStyle::None
        ));

        crate::set_reduce_motion(false);
        assert!(matches!(
            stack.resolve_style(&Route::Home, &Route::Detail(1)),
            ScreenTransitionStyle::Slide { .. }
        ));
    }

    #[test]
    fn direction_follows_stack_shape() {
        crate::set_reduce_motion(false);
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        let home_id = nav.signal().get()[0].id;
        let detail_id = nav.top_entry().unwrap().id;

        let stack = NavigationStack::new(&nav).destination(|r, _| View::new().text(title(r)));
        // Home is still below Detail → drilling in is a push.
        assert_eq!(stack.derive_direction(home_id), NavDirection::Push);

        // Pop Detail off; its id is gone from the stack → going back is a pop.
        nav.pop();
        assert_eq!(stack.derive_direction(detail_id), NavDirection::Pop);
    }

    #[test]
    fn animated_push_records_pending_transition() {
        crate::set_reduce_motion(false);
        let nav = NavPath::new(Route::Home);
        let build = || {
            NavigationStack::new(&nav)
                .destination(|r, _| View::new().text(title(r)))
                .build()
        };

        let _ = build();
        assert!(
            nav.pending_transition().is_none(),
            "the initial screen has no transition"
        );

        nav.push(Route::Detail(1));
        let _ = build();
        assert!(
            nav.pending_transition().is_some(),
            "an animated push records a pending transition"
        );
    }

    #[test]
    fn none_transition_hard_skips_machinery() {
        crate::set_reduce_motion(false);
        let nav = NavPath::new(Route::Home);
        let build = || {
            NavigationStack::new(&nav)
                .destination(|r, _| View::new().text(title(r)))
                .transition(NavTransition::None)
                .build()
        };

        let _ = build();
        nav.push(Route::Detail(1));
        let _ = build();
        assert!(
            nav.pending_transition().is_none(),
            "NavTransition::None never records a transition"
        );
    }
}
