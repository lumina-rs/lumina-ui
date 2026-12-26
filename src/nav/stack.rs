//! [`NavigationStack`]: renders the top of a [`NavPath`] as the live screen.

use std::rc::Rc;

use lumina::layout::{NavDirection, ScreenTransitionStyle};
use lumina::{
    EventResult, PanAxis, PanEdge, PanGesture, PanPhase, Role, Signal, Transition, View,
    ViewTransition,
};

use super::path::{InteractivePop, NavEntry, NavPath, PendingTransition, PopAttempt};
use super::scope::EntryScope;
use crate::component;

/// Spring preset driving the screen-transition progress (250 ms, no
/// bounce). Slide and fade both ride this one spring; `Custom` reuses it too.
const SCREEN_TRANSITION_SPRING: Transition = Transition::SMOOTH;

/// How a screen change animates.
///
/// Each variant maps to a lumina [`ScreenTransitionStyle`], which the engine's
/// `ScreenTransition` primitive composites over the live screen for the duration
/// of the animation. When the user prefers reduced motion (see
/// [`preferences`](crate::preferences)), every variant collapses to an
/// instant swap.
#[derive(Clone)]
#[non_exhaustive]
pub enum NavTransition {
    /// Incoming slides in from the trailing edge while the outgoing screen
    /// parallaxes out beneath it (drill-in push).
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
/// away-state is a [`ViewTransition`]), so `NavTransition::to_style` maps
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
    pub(crate) incoming: Rc<dyn Fn() -> View>,
    /// Builds the leaving screen's view (the outgoing snapshot).
    pub(crate) outgoing: Rc<dyn Fn() -> View>,
    /// How the two screens animate.
    pub(crate) style: ScreenTransitionStyle,
    /// Push (drill-in) vs pop (back) — sets which screen is on top and the slide
    /// sign.
    pub(crate) direction: NavDirection,
    /// The spring preset driving the shared progress.
    pub(crate) transition: Transition,
    /// Flipped by the resolver on settle; observed by the build effect to drop
    /// the registration and the pending record. For an interactive
    /// registration this is inert — [`InteractiveDrive::outcome`] is the
    /// settle handshake instead.
    pub(crate) completed: Signal<bool>,
    /// `Some` for an interactive pop: the drag/release/outcome signals the
    /// resolver maps onto the engine's `Drive`/`Release` resolution arms.
    /// `None` for a discrete navigation.
    pub(crate) interactive: Option<InteractiveDrive>,
    /// Whether the resolver should lay out and clip the transition to the
    /// stack container's bounds rather than the full window viewport.
    pub(crate) clip_to_bounds: bool,
}

impl NavTransitionRegistration {
    /// Whether this registration's transition already settled — a finalized
    /// registration is about to be dropped by the next build and must not be
    /// (re-)begun by the resolver.
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    pub(crate) fn is_finalized(&self) -> bool {
        match &self.interactive {
            Some(drive) => drive.outcome.get().is_some(),
            None => self.completed.get(),
        }
    }
}

/// The interactive half of a [`NavTransitionRegistration`]: the pan handler
/// writes the pixel-domain drag signals, the resolver reads them (it knows the
/// viewport, so it owns the pixels → progress-units conversion) and reports
/// the settle outcome back.
#[derive(Clone)]
#[cfg_attr(not(feature = "overlays"), allow(dead_code))]
pub(crate) struct InteractiveDrive {
    /// Signed drag translation along the pan axis, in pixels.
    pub(crate) translation: Signal<f32>,
    /// Release velocity in px/sec; `None` while the finger is down.
    pub(crate) released: Signal<Option<f32>>,
    /// `Some(true)` = spring settled at complete (commit the pop);
    /// `Some(false)` = settled at cancel. Written by the resolver, observed by
    /// the build.
    pub(crate) outcome: Signal<Option<bool>>,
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
    back_swipe_edge_width: f32,
    clip_to_bounds: bool,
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
            back_swipe_edge_width: lumina::DEFAULT_PAN_EDGE_WIDTH,
            clip_to_bounds: false,
        }
    }

    /// Scopes animated transitions to this stack's container bounds rather
    /// than the full window viewport — use when nesting a `NavigationStack`
    /// inside a split pane, modal, or preview artboard.
    ///
    /// When enabled, the stack wraps each screen in a full-size container
    /// (`width: 100%, height: 100%, overflow: hidden`) so transitions clip to
    /// the pane's exact bounds even when a screen's own root view is auto-sized.
    pub fn clip_to_bounds(mut self, clip: bool) -> Self {
        self.clip_to_bounds = clip;
        self
    }

    /// Sets how far from the leading edge (in logical pixels) the interactive
    /// back-swipe arms (default [`lumina::DEFAULT_PAN_EDGE_WIDTH`], 20 px).
    /// Widen it on targets where the OS or browser owns the
    /// outermost edge: Android gesture navigation and mobile-browser history
    /// swipes both claim roughly the outer 20–30 px, so a web-deployed app
    /// needs its strip to start inside that. `0.0` disables the gesture.
    pub fn back_swipe_edge_width(mut self, width: f32) -> Self {
        self.back_swipe_edge_width = width.max(0.0);
        self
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
    /// build a `NavTransitionRegistration` is also attached:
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

        // Subscribe to pending-slot changes: a gesture Begin mutates nothing
        // else observable, yet its registration only reaches the resolver
        // through this build re-running.
        self.path.track_pending();

        // Resolve a settled interactive pop BEFORE reading the top: a
        // completed gesture pops the stack now — the animation already
        // happened, so the ensuing commit is *silent* (lifecycle and focus
        // advance, but no new transition is recorded). A cancelled gesture
        // just drops its record; nothing was mutated, so there is nothing to
        // undo. Reading `outcome` here also subscribes this build to the
        // resolver's settle report.
        let silent_commit = self.resolve_interactive_outcome();

        let Some(top) = self.path.top_entry() else {
            // Degenerate empty path (only reachable via NavPath::from(vec![])).
            return empty_screen();
        };

        // Commit the navigation (lifecycle, focus, diff state) and, for an
        // animated edge, record the pending transition.
        self.commit_navigation(&top, !silent_commit);

        // Determine whether a transition is in flight before building the live
        // screen. Reading `completed` subscribes this build: when the resolver
        // flips it on settle, the build re-runs, drops the registration, clears
        // the record, and restores the live screen's visibility.
        let mut transition_reg = None;
        if let Some(pending) = self.path.pending_transition() {
            if pending.completed.get() {
                self.path.clear_pending_transition();
            } else {
                transition_reg = Some(self.transition_registration(&destination, &pending));
            }
        } else if let Some(pop) = self.path.interactive_pop() {
            // outcome is None here: a settled gesture was resolved (and its
            // record cleared) above.
            transition_reg = Some(self.interactive_registration(&destination, &pop));
        }

        // Always keep the live top screen mounted (so keys, focus, and a11y
        // stay live), but attach the transition registration and hide the live
        // screen *inside* the component closure so an in-screen `patch_subtree`
        // (such as a ScrollView learning its initial bounds) cannot drop the
        // registration and strand the screen hidden.
        let label = self
            .screen_label
            .as_ref()
            .map(|f| f(&top.route))
            .unwrap_or_default();
        self.build_screen(&destination, &top, &label, transition_reg)
    }

    /// Handles a settled interactive pop at the top of a build: commits the
    /// pop for `Some(true)`, drops the record for `Some(false)`. Returns
    /// `true` when the stack was popped (the ensuing commit must be silent).
    fn resolve_interactive_outcome(&self) -> bool {
        let Some(pop) = self.path.interactive_pop() else {
            return false;
        };
        match pop.outcome.get() {
            Some(true) => self.path.commit_interactive_pop(),
            Some(false) => {
                self.path.cancel_interactive_pop();
                false
            }
            None => false,
        }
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
        transition_reg: Option<NavTransitionRegistration>,
    ) -> View {
        let scope = self.path.scope_for(entry.id);
        let route = entry.route.clone();
        let destination = destination.clone();
        let label = label.to_string();
        let path = self.path.clone();
        let edge_width = self.back_swipe_edge_width;
        let clip_to_bounds = self.clip_to_bounds;
        component(entry_key(entry.id), move || {
            // A platform back request pops this stack — through the guard
            // (system_back), never a raw pop, so block_pop / on_pop_blocked
            // keep working. A blocked attempt still consumed the request:
            // the guard's owner is now showing its "discard?" UI. At the
            // root there is nothing to pop; decline so an enclosing scope
            // (an outer stack) can take the request.
            let back = crate::back::BackHandlerRegistration::with_can_handle(
                {
                    let path = path.clone();
                    move || path.can_pop_untracked()
                },
                {
                    let path = path.clone();
                    move || {
                        if path.can_pop() {
                            path.system_back();
                            true
                        } else {
                            false
                        }
                    }
                },
            );
            // The interactive back-swipe: an edge pan on the screen container.
            // Begin arms only when a pop is possible and unblocked
            // (begin_interactive_pop consults the guard); declining leaves an
            // edge-adjacent child's press as an ordinary tap. Update/End write
            // the pixel-domain drag signals the resolver maps onto the engine.
            let pan_path = path.clone();
            let pan = move |phase| match phase {
                PanPhase::Begin { .. } => match pan_path.begin_interactive_pop() {
                    Some(_) => EventResult::Consume,
                    None => EventResult::Propagate,
                },
                PanPhase::Update { translation_x, .. } => {
                    if let Some(pop) = pan_path.interactive_pop() {
                        pop.translation.set(translation_x);
                    }
                    EventResult::Consume
                }
                PanPhase::End { velocity_x, .. } => {
                    if let Some(pop) = pan_path.interactive_pop() {
                        pop.released.set(Some(velocity_x));
                    }
                    EventResult::Release
                }
                // Capture lost / Escape: release with no fling — position
                // decides, which almost always springs back to the origin.
                PanPhase::Cancel => {
                    if let Some(pop) = pan_path.interactive_pop() {
                        pop.released.set(Some(0.0));
                    }
                    EventResult::Release
                }
            };

            let content = destination(&route, &scope);
            let mut screen = if clip_to_bounds {
                View::new()
                    .style(
                        lumina::Style::new()
                            .column()
                            .fill()
                            .overflow(lumina::Overflow::Hidden),
                    )
                    .child(content)
            } else {
                content
            };
            screen = screen
                .role(Role::Navigation)
                .focusable(true)
                .user_data(back);
            if edge_width > 0.0 {
                screen = screen.on_pan(
                    PanGesture::new(PanAxis::Horizontal)
                        .from_edge(PanEdge::Leading)
                        .edge_width(edge_width),
                    pan,
                );
            }
            if !label.is_empty() {
                screen = screen.label(label.clone());
            }
            if let Some(reg) = &transition_reg {
                screen = screen
                    .user_data(reg.clone())
                    .with_style(|s| s.subtree_opacity(0.0));
            }
            screen
        })
    }

    /// Detects a top-entry change; on a change, commits it immediately
    /// (lifecycle, focus, and diff state advance now — the live tree already
    /// renders the new top) and, when `animate` is set, records a pending
    /// transition for animated edges. A completed interactive pop commits with
    /// `animate = false`: its animation already played under the finger, so
    /// recording another would replay it.
    fn commit_navigation(&self, top: &NavEntry<R>, animate: bool) {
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

        // Always consume any one-shot op metadata so an initial/silent commit
        // never leaks its op or transition override into a later navigation.
        let pending_op = self.path.take_pending_op();

        // Record an animated transition for this edge, unless it is the initial
        // screen, a silent (post-gesture) commit, or an instant swap
        // (NavTransition::None or reduced motion) — those hard-skip the
        // transition machinery entirely.
        if let Some(prev) = previous
            && animate
        {
            let (op, override_) = match pending_op {
                Some((op, ov)) => (Some(op), ov),
                None => (None, None),
            };
            let transition = self.resolved_transition(&prev.route, &top.route, override_.as_ref());
            let direction = op
                .map(|o| o.direction())
                .unwrap_or_else(|| self.derive_direction(prev.id));
            let reduced = crate::preferences::reduces_motion();
            tracing::trace!(
                transition = transition.kind(),
                reduced_motion = reduced,
                from = prev.id,
                to = top.id,
                "nav commit"
            );
            if !reduced && !matches!(transition, NavTransition::None) {
                self.path
                    .begin_pending_transition(prev, top.clone(), direction, override_);
            } else {
                self.path.clear_pending_transition();
            }
        }
    }

    /// Picks the [`NavTransition`] for an edge: per-call override if set,
    /// else `transition_for` if set, else the stack default.
    fn resolved_transition(
        &self,
        from: &R,
        to: &R,
        override_: Option<&NavTransition>,
    ) -> NavTransition {
        if let Some(ov) = override_ {
            return ov.clone();
        }
        match &self.transition_for {
            Some(pick) => pick(from, to),
            None => self.transition.clone(),
        }
    }

    /// The [`ScreenTransitionStyle`] for an edge, collapsing to `None` (instant)
    /// under reduced motion.
    fn resolve_style(
        &self,
        from: &R,
        to: &R,
        override_: Option<&NavTransition>,
    ) -> ScreenTransitionStyle {
        if crate::preferences::reduces_motion() {
            ScreenTransitionStyle::None
        } else {
            self.resolved_transition(from, to, override_).to_style()
        }
    }

    /// Fallback direction when a stack change bypassed `NavPath`'s methods
    /// (e.g. direct signal mutation): a leaving entry still on the stack
    /// means push, otherwise pop.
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
            incoming: self.snapshot_builder(
                destination,
                &pending.to,
                format!("nav-transition-{}-in", pending.id),
            ),
            outgoing: self.snapshot_builder(
                destination,
                &pending.from,
                format!("nav-transition-{}-out", pending.id),
            ),
            style: self.resolve_style(
                &pending.from.route,
                &pending.to.route,
                pending.transition_override.as_ref(),
            ),
            direction: pending.direction,
            transition: SCREEN_TRANSITION_SPRING,
            completed: pending.completed.clone(),
            interactive: None,
            clip_to_bounds: self.clip_to_bounds,
        }
    }

    /// The registration for an in-flight interactive pop.
    ///
    /// Reduced motion keeps the gesture — the screen tracking the finger is
    /// direct manipulation, not motion — so the style is NOT collapsed to an
    /// instant swap; instead the release spring becomes [`Transition::INSTANT`],
    /// which settles on the first tick (no rebound easing, no fling ballistics).
    fn interactive_registration(
        &self,
        destination: &Rc<dyn Fn(&R, &EntryScope) -> View>,
        pop: &InteractivePop<R>,
    ) -> NavTransitionRegistration {
        NavTransitionRegistration {
            id: pop.id,
            incoming: self.snapshot_builder(
                destination,
                &pop.to,
                format!("nav-transition-{}-in", pop.id),
            ),
            outgoing: self.snapshot_builder(
                destination,
                &pop.from,
                format!("nav-transition-{}-out", pop.id),
            ),
            style: self
                .resolved_transition(&pop.from.route, &pop.to.route, None)
                .to_style(),
            direction: NavDirection::Pop,
            transition: if crate::preferences::reduces_motion() {
                Transition::INSTANT
            } else {
                SCREEN_TRANSITION_SPRING
            },
            completed: Signal::new(false),
            interactive: Some(InteractiveDrive {
                translation: pop.translation.clone(),
                released: pop.released.clone(),
                outcome: pop.outcome.clone(),
            }),
            clip_to_bounds: self.clip_to_bounds,
        }
    }

    /// Pre-binds one screen into a type-erased builder for the transition layer.
    ///
    /// The snapshot uses a per-transition component `key` (not the entry key,
    /// and distinct from earlier transitions) so it never collides with the
    /// live screen's component in the global registry or with stale style /
    /// spring state left in `InteractionContext` by a previous transition's
    /// snapshot. The snapshot is a frozen visual — discarded when the
    /// transition settles — so it carries no role/label/focus (the live screen
    /// owns navigation a11y).
    fn snapshot_builder(
        &self,
        destination: &Rc<dyn Fn(&R, &EntryScope) -> View>,
        entry: &NavEntry<R>,
        key: String,
    ) -> Rc<dyn Fn() -> View> {
        let destination = destination.clone();
        let scope = self.path.scope_for(entry.id);
        let route = entry.route.clone();
        Rc::new(move || {
            let destination = destination.clone();
            let scope = scope.clone();
            let route = route.clone();
            component(key.clone(), move || destination(&route, &scope))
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
    use crate::preferences::FollowedPreferences;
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

        {
            let _reduced = FollowedPreferences::reduced_motion();
            assert!(matches!(
                stack.resolve_style(&Route::Home, &Route::Detail(1), None),
                ScreenTransitionStyle::None
            ));
        }

        assert!(matches!(
            stack.resolve_style(&Route::Home, &Route::Detail(1), None),
            ScreenTransitionStyle::Slide { .. }
        ));
    }

    #[test]
    fn direction_follows_stack_shape() {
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

    // --- interactive pop (tentative commit) ----------------------------------

    /// A stack fixture at Home→Detail(1), fully committed (two builds run),
    /// with lifecycle counters and the post-build queue drained. Returns
    /// `(nav, build, appeared, disappeared)`.
    fn committed_two_deep() -> (
        NavPath<Route>,
        Rc<dyn Fn() -> View>,
        Rc<RefCell<Vec<Route>>>,
        Rc<RefCell<Vec<Route>>>,
    ) {
        let nav = NavPath::new(Route::Home);
        let appeared = Rc::new(RefCell::new(Vec::new()));
        let disappeared = Rc::new(RefCell::new(Vec::new()));
        let build: Rc<dyn Fn() -> View> = {
            let nav = nav.clone();
            let appeared = appeared.clone();
            let disappeared = disappeared.clone();
            Rc::new(move || {
                let a = appeared.clone();
                let d = disappeared.clone();
                NavigationStack::new(&nav)
                    .destination(|route, _| View::new().text(title(route)))
                    .on_appear(move |r| a.borrow_mut().push(r.clone()))
                    .on_disappear(move |r| d.borrow_mut().push(r.clone()))
                    .build()
            })
        };

        let _ = build();
        nav.push(Route::Detail(1));
        let _ = build();
        // Finalize the push's discrete transition and drop it, as the resolver
        // + rebuild would.
        if let Some(pending) = nav.pending_transition() {
            pending.completed.set(true);
        }
        let _ = build();
        assert!(nav.pending_transition().is_none(), "fixture starts settled");

        // Drain focus/post-build callbacks queued by the builds above.
        let mut ctx = lumina::InteractionContext::new();
        crate::run_post_build(&mut ctx);

        appeared.borrow_mut().clear();
        disappeared.borrow_mut().clear();
        (nav, build, appeared, disappeared)
    }

    #[test]
    fn completed_gesture_commits_exactly_one_silent_pop() {
        let (nav, build, appeared, disappeared) = committed_two_deep();

        let pop = nav.begin_interactive_pop().expect("armed");
        assert_eq!(nav.depth(), 2, "Begin mutates nothing");

        // Mid-drag build: registration attached, still zero lifecycle.
        let _ = build();
        assert_eq!(nav.depth(), 2);
        assert!(appeared.borrow().is_empty() && disappeared.borrow().is_empty());
        assert!(nav.interactive_pop().is_some());

        // The engine settled at complete.
        pop.outcome.set(Some(true));
        let _ = build();

        assert_eq!(nav.depth(), 1, "exactly one pop");
        assert_eq!(nav.top(), Some(Route::Home));
        assert_eq!(nav.committed_top().map(|e| e.route), Some(Route::Home));
        assert_eq!(*disappeared.borrow(), vec![Route::Detail(1)]);
        assert_eq!(*appeared.borrow(), vec![Route::Home]);
        assert!(
            nav.pending_transition().is_none(),
            "a silent commit records NO new transition — the animation already played"
        );
        assert!(nav.interactive_pop().is_none(), "record cleared");

        // Focus moved to the revealed screen.
        let home_id = nav.top_entry().unwrap().id;
        let mut ctx = lumina::InteractionContext::new();
        crate::run_post_build(&mut ctx);
        assert_eq!(ctx.focused(), Some(entry_key(home_id).as_str()));

        // A further build is a no-op: one gesture, one pop, one lifecycle pair.
        let _ = build();
        assert_eq!(nav.depth(), 1);
        assert_eq!(disappeared.borrow().len(), 1);
        assert_eq!(appeared.borrow().len(), 1);
    }

    #[test]
    fn cancelled_gesture_mutates_nothing() {
        let (nav, build, appeared, disappeared) = committed_two_deep();
        let before_committed = nav.committed_top().map(|e| e.id);

        let pop = nav.begin_interactive_pop().expect("armed");
        let _ = build();

        // The engine settled at cancel (short drag sprang back).
        pop.outcome.set(Some(false));
        let _ = build();

        assert_eq!(nav.depth(), 2, "zero stack mutation");
        assert_eq!(nav.top(), Some(Route::Detail(1)));
        assert_eq!(
            nav.committed_top().map(|e| e.id),
            before_committed,
            "diff state untouched"
        );
        assert!(
            appeared.borrow().is_empty() && disappeared.borrow().is_empty(),
            "zero lifecycle"
        );
        assert!(nav.interactive_pop().is_none(), "record cleared");

        // Zero focus move: the post-build queue holds no focus callback.
        let mut ctx = lumina::InteractionContext::new();
        crate::run_post_build(&mut ctx);
        assert_eq!(ctx.focused(), None);
    }

    #[test]
    fn begin_at_root_declines() {
        let nav = NavPath::new(Route::Home);
        assert!(nav.begin_interactive_pop().is_none(), "nothing to pop");
        assert!(nav.interactive_pop().is_none());
    }

    #[test]
    fn begin_respects_the_pop_guard() {
        let (nav, build, _appeared, _disappeared) = committed_two_deep();
        let blocked = Signal::new(true);
        let attempts = Rc::new(RefCell::new(0));
        let sink = attempts.clone();
        let _ = {
            NavigationStack::new(&nav)
                .destination(|r, _| View::new().text(title(r)))
                .block_pop(&blocked)
                .on_pop_blocked(move |_| *sink.borrow_mut() += 1)
                .build()
        };

        assert!(
            nav.begin_interactive_pop().is_none(),
            "a blocked pop never arms the gesture"
        );
        assert_eq!(
            *attempts.borrow(),
            1,
            "the attempt surfaces like a blocked button pop"
        );
        assert_eq!(nav.depth(), 2);

        // Unblocking re-enables the gesture.
        blocked.set(false);
        assert!(nav.begin_interactive_pop().is_some());
        let _ = build();
    }

    #[test]
    fn guard_armed_mid_gesture_blocks_the_commit() {
        let (nav, _build, appeared, disappeared) = committed_two_deep();
        let blocked = Signal::new(false);
        let attempts = Rc::new(RefCell::new(0));
        // The guarded builder is the ONLY one used here: build() reinstalls
        // the pop guard, so a settle processed by an unguarded builder would
        // wipe the guard before the commit consults it.
        let guarded_build = {
            let nav = nav.clone();
            let blocked = blocked.clone();
            let sink = attempts.clone();
            move || {
                let sink = sink.clone();
                NavigationStack::new(&nav)
                    .destination(|r, _| View::new().text(title(r)))
                    .block_pop(&blocked)
                    .on_pop_blocked(move |_| *sink.borrow_mut() += 1)
                    .build()
            }
        };
        let _ = guarded_build();

        let pop = nav.begin_interactive_pop().expect("unblocked at Begin");
        blocked.set(true); // the guard arms mid-drag
        pop.outcome.set(Some(true));
        let _ = guarded_build();

        assert_eq!(nav.depth(), 2, "blocked commit leaves the stack put");
        assert_eq!(*attempts.borrow(), 1);
        assert!(
            nav.interactive_pop().is_none(),
            "the gesture is over either way"
        );
        assert!(
            appeared.borrow().is_empty() && disappeared.borrow().is_empty(),
            "no lifecycle for a blocked commit"
        );
    }

    #[test]
    fn discrete_interruption_orphans_the_gesture() {
        let (nav, build, _appeared, _disappeared) = committed_two_deep();

        let pop = nav.begin_interactive_pop().expect("armed");
        // A discrete navigation lands mid-drag (e.g. a deep link).
        nav.push(Route::Detail(2));
        let _ = build();
        assert!(
            nav.pending_transition().is_some(),
            "the discrete nav replaced the pending slot"
        );

        // The orphaned gesture's settle must not pop the new top.
        pop.outcome.set(Some(true));
        let depth_before = nav.depth();
        let _ = build();
        assert_eq!(nav.depth(), depth_before, "orphaned outcome is inert");
    }

    #[test]
    fn interactive_registration_rides_the_screen_while_in_flight() {
        let (nav, build, _appeared, _disappeared) = committed_two_deep();
        let _pop = nav.begin_interactive_pop().expect("armed");

        let view = build();
        let reg = view
            .get_user_data::<NavTransitionRegistration>()
            .expect("interactive registration attached");
        assert!(reg.interactive.is_some());
        assert!(!reg.is_finalized());
        assert!(matches!(reg.direction, NavDirection::Pop));
    }

    #[test]
    fn gesture_begin_reruns_a_reactive_build() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));

        // The app runner's rebuild IS a reactive effect over build(). The
        // original bug: gesture Begin mutated only a RefCell, so this effect
        // never re-ran and the interactive registration never reached the
        // resolver — the gesture was inert in any real app, while tests that
        // called build() by hand stayed green.
        let builds = Rc::new(RefCell::new(0));
        let _effect = {
            let nav = nav.clone();
            let builds = builds.clone();
            lumina::effect(move || {
                *builds.borrow_mut() += 1;
                let _ = NavigationStack::new(&nav)
                    .destination(|r, _| View::new().text(title(r)))
                    .build();
            })
        };
        let after_initial = *builds.borrow();
        assert!(after_initial >= 1, "effect ran the initial build");

        nav.begin_interactive_pop().expect("armed");
        assert!(
            *builds.borrow() > after_initial,
            "gesture Begin must re-run the build so the registration reaches the resolver"
        );
    }

    #[test]
    fn fast_touch_swipe_from_edge_begins_interactive_pop() {
        use lumina::ViewTree;
        use winit::event::TouchPhase;

        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        let view = NavigationStack::new(&nav)
            // Full-viewport screens, as the app runner's root-fill produces.
            .destination(|r, _| {
                View::new()
                    .style(lumina::Style::new().width(400.0).height(600.0))
                    .text(title(r))
            })
            .back_swipe_edge_width(80.0)
            .build();

        let mut tree = ViewTree::new(view).unwrap();
        tree.compute_layout(400.0, 600.0).unwrap();
        let mut state = lumina::InteractionContext::new();

        // A natural phone swipe: the first move already jumps past the 8 px
        // touch slop, exercising the touch state machine's drag arbitration,
        // not just the below-slop pointer path.
        tree.handle_touch(&mut state, 1, TouchPhase::Started, 30.0, 200.0);
        assert!(
            nav.interactive_pop().is_none(),
            "no pop before the threshold"
        );
        tree.handle_touch(&mut state, 1, TouchPhase::Moved, 42.0, 202.0);
        assert!(
            nav.interactive_pop().is_some(),
            "a fast edge swipe must begin the interactive pop"
        );

        tree.handle_touch(&mut state, 1, TouchPhase::Moved, 80.0, 205.0);
        let pop = nav.interactive_pop().unwrap();
        assert_eq!(
            pop.translation.get(),
            50.0,
            "translation follows the finger"
        );

        tree.handle_touch(&mut state, 1, TouchPhase::Ended, 160.0, 205.0);
        let pop = nav.interactive_pop().unwrap();
        assert!(pop.released.get().is_some(), "lift releases the gesture");
    }

    #[test]
    fn back_swipe_edge_width_is_configurable_and_zero_disables() {
        let nav = NavPath::new(Route::Home);
        let stack = NavigationStack::new(&nav)
            .destination(|r, _| View::new().text(title(r)))
            .back_swipe_edge_width(80.0);
        assert_eq!(stack.back_swipe_edge_width, 80.0);

        let disabled = NavigationStack::new(&nav)
            .destination(|r, _| View::new().text(title(r)))
            .back_swipe_edge_width(-5.0);
        assert_eq!(
            disabled.back_swipe_edge_width, 0.0,
            "negative clamps to disabled"
        );
    }

    #[test]
    fn reduced_motion_keeps_the_gesture_with_instant_release() {
        let (nav, _build, _appeared, _disappeared) = committed_two_deep();
        let _reduced = FollowedPreferences::reduced_motion();
        let pop = nav
            .begin_interactive_pop()
            .expect("gesture stays under reduced motion");

        let stack = NavigationStack::new(&nav).destination(|r, _| View::new().text(title(r)));
        let destination = stack.destination.clone().unwrap();
        let reg = stack.interactive_registration(&destination, &pop);
        assert_eq!(
            reg.transition,
            Transition::INSTANT,
            "release resolves instantly under reduced motion"
        );
        assert!(
            !matches!(reg.style, ScreenTransitionStyle::None),
            "the style still tracks the finger — direct manipulation is not motion"
        );
    }

    #[test]
    fn per_call_transition_override_takes_precedence_over_transition_for() {
        let nav = NavPath::new(Route::Home);
        let build = || {
            NavigationStack::new(&nav)
                .destination(|r, _| View::new().text(title(r)))
                .transition_for(|_, _| NavTransition::SlidePush)
                .build()
        };
        let _ = build();

        // Override Fade wins over transition_for's SlidePush.
        nav.push_with_transition(Route::Detail(1), NavTransition::Fade);
        let view = build();
        let reg = view
            .get_user_data::<NavTransitionRegistration>()
            .expect("transition registration");
        assert!(matches!(reg.style, ScreenTransitionStyle::Fade));
        assert_eq!(reg.direction, NavDirection::Push);

        // Override None suppresses the transition and clears the previous in-flight one.
        nav.push_with_transition(Route::Detail(2), NavTransition::None);
        let view = build();
        assert!(
            view.get_user_data::<NavTransitionRegistration>().is_none(),
            "NavTransition::None must skip and clear pending transition"
        );
    }

    #[test]
    fn replace_top_and_set_root_animate_forward_not_pop() {
        let nav = NavPath::new(Route::Home);
        let build = || {
            NavigationStack::new(&nav)
                .destination(|r, _| View::new().text(title(r)))
                .build()
        };
        let _ = build();

        nav.replace_top(Route::Detail(1));
        let view = build();
        let reg = view
            .get_user_data::<NavTransitionRegistration>()
            .expect("replace transition");
        assert_eq!(reg.direction, NavDirection::Push);

        nav.set_root_with_transition(Route::Detail(2), NavTransition::Fade);
        let view = build();
        let reg = view
            .get_user_data::<NavTransitionRegistration>()
            .expect("reset transition");
        assert_eq!(reg.direction, NavDirection::Push);
        assert!(matches!(reg.style, ScreenTransitionStyle::Fade));
    }
}
