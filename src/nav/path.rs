//! The navigation history model: [`NavPath`] and its entries.
//!
//! `NavPath<R>` is a reactive stack of [`NavEntry`]s where the last entry is
//! the visible screen and the rest are back history. It is a pure data model —
//! no views, fully unit-testable — that the [`NavigationStack`](super::NavigationStack)
//! observes and renders.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Process-wide monotonic id source for [`PendingTransition::id`] and
/// [`InteractivePop::id`], guaranteeing globally unique transition snapshot
/// scopes even across multiple [`NavPath`]s.
static NEXT_TXN_ID: AtomicU64 = AtomicU64::new(1);

fn alloc_txn_id() -> u64 {
    NEXT_TXN_ID.fetch_add(1, Ordering::Relaxed)
}

use lumina::Signal;
use lumina::layout::NavDirection;

use super::scope::{EntryScope, EntryStore};
use super::stack::NavTransition;

/// The stack operation that produced the most recent top change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NavOp {
    Push,
    Pop,
    Replace,
    Reset,
}

impl NavOp {
    pub(crate) fn direction(self) -> NavDirection {
        match self {
            NavOp::Push | NavOp::Replace | NavOp::Reset => NavDirection::Push,
            NavOp::Pop => NavDirection::Pop,
        }
    }
}

/// One entry on the navigation stack: a route plus a stable identity.
///
/// The `id` is what makes "the same route pushed twice" two *distinct*
/// entries with independent [state scopes](super::EntryScope) — identity is
/// per-push, never positional.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavEntry<R> {
    /// The route this entry renders.
    pub route: R,
    /// Stable per-entry identity, unique across the path's lifetime.
    pub id: u64,
}

/// What triggered a pop, surfaced to [`on_pop_blocked`] so a guard can react
/// to (or distinguish) the source.
///
/// [`on_pop_blocked`]: super::NavigationStack::on_pop_blocked
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PopSource {
    /// The app's Back affordance — [`NavPath::back`].
    Back,
    /// A programmatic pop — [`pop`](NavPath::pop) / [`pop_to`](NavPath::pop_to)
    /// / [`pop_to_root`](NavPath::pop_to_root) / [`pop_to_where`](NavPath::pop_to_where).
    Programmatic,
    /// System / hardware back (Escape on desktop) — [`NavPath::system_back`].
    SystemBack,
}

/// A blocked pop attempt handed to [`on_pop_blocked`].
///
/// When a [pop guard](super::NavigationStack::block_pop) prevents a pop, the
/// attempt is delivered here. Call [`proceed`](Self::proceed) to perform the
/// originally-blocked pop once the guard is satisfied (e.g. the user confirmed
/// "discard changes").
///
/// [`on_pop_blocked`]: super::NavigationStack::on_pop_blocked
#[derive(Clone)]
pub struct PopAttempt {
    source: PopSource,
    proceed: Rc<dyn Fn()>,
}

impl PopAttempt {
    /// What triggered this pop.
    pub fn source(&self) -> PopSource {
        self.source
    }

    /// Performs the originally-blocked pop, bypassing the guard.
    pub fn proceed(&self) {
        (self.proceed)();
    }
}

impl std::fmt::Debug for PopAttempt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PopAttempt")
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

/// The pop guard, set by `NavigationStack`. When `blocked` reads `true`, pops
/// from the guarded sources are prevented and `on_blocked` fires.
#[derive(Default)]
struct PopGuard {
    blocked: Option<Signal<bool>>,
    on_blocked: Option<Rc<dyn Fn(PopAttempt)>>,
}

/// An in-flight animated screen transition recorded by a `NavigationStack`
/// build.
///
/// Holds just enough to drive the animation across rebuilds: the leaving
/// (`from`) and entering (`to`) entries — kept route-*typed* here so the view
/// layer can rebuild each screen's snapshot — a unique `id` the resolver uses
/// to tell a fresh transition from one already in flight, and a `completed`
/// handshake the engine's settle flips through the resolver. View construction
/// and the type-erased screen builders live in the view layer
/// ([`NavigationStack`](super::NavigationStack)); this stays view-free.
///
/// Lives in [`NavPath`] (not the consumed `NavigationStack`) so it survives the
/// rebuilds that happen during the ~250 ms animation, like
/// [`committed`](NavPath::committed).
#[derive(Clone)]
pub(crate) struct PendingTransition<R> {
    /// Distinguishes this transition from a later one so the resolver begins
    /// each exactly once and replaces an in-flight one on interruption.
    pub(crate) id: u64,
    /// The screen being navigated away from (rendered as the outgoing snapshot).
    pub(crate) from: NavEntry<R>,
    /// The screen being navigated to (the live content; also the incoming
    /// snapshot during the animation).
    pub(crate) to: NavEntry<R>,
    /// Navigation direction captured from the stack operation that triggered
    /// this transition (`Push`/`Replace`/`Reset` = forward, `Pop` = backward).
    pub(crate) direction: NavDirection,
    /// Optional per-call transition override supplied by `*_with_transition`.
    pub(crate) transition_override: Option<NavTransition>,
    /// Flipped to `true` by the resolver once the engine reports the transition
    /// settled. The build effect observes it to drop the registration and the
    /// pending record.
    pub(crate) completed: Signal<bool>,
}

/// An in-flight *interactive* pop (back-swipe): the finger drives the
/// transition and the stack is **not** mutated until the gesture completes.
///
/// The tentative-commit model: `from` (the current top) stays live on the
/// stack throughout the drag; the transition merely composites it sliding off
/// over `to`. On completion the stack is popped *silently* — lifecycle and
/// focus advance, but no new [`PendingTransition`] is recorded because the
/// animation already happened. On cancel the record is simply dropped: there
/// is no partial state to roll back.
///
/// The drag signals carry **pixels** (translation along the pan axis, release
/// velocity in px/sec): the pan handler that writes them doesn't know the
/// slide width, while the resolver that reads them knows the viewport and maps
/// them into progress-units for the engine.
#[derive(Clone)]
pub(crate) struct InteractivePop<R> {
    /// Distinguishes this gesture from other transitions, same id space as
    /// [`PendingTransition::id`].
    pub(crate) id: u64,
    /// The current top (outgoing) — still on the stack until completion.
    pub(crate) from: NavEntry<R>,
    /// The entry beneath (incoming) — the pop target.
    pub(crate) to: NavEntry<R>,
    /// Signed drag translation along the pan axis, in pixels; written by the
    /// pan handler each move.
    pub(crate) translation: Signal<f32>,
    /// Release velocity in px/sec once the finger lifts; `None` while dragging.
    pub(crate) released: Signal<Option<f32>>,
    /// Set by the resolver once the engine's spring settles: `Some(true)` —
    /// commit the pop; `Some(false)` — cancelled, keep the origin. The build
    /// observes it and performs the commit/cancel.
    pub(crate) outcome: Signal<Option<bool>>,
}

/// The single pending-transition slot: a discrete navigation animating over
/// already-committed state, or an interactive pop whose commit is deferred to
/// gesture completion. Mutual exclusion is real — beginning either replaces
/// the other (the interruption policy).
#[derive(Clone)]
pub(crate) enum Pending<R> {
    /// Discrete nav: the stack is already mutated; the transition animates
    /// over the live destination.
    Discrete(PendingTransition<R>),
    /// Interactive pop: the stack is untouched; commit happens at completion.
    Interactive(InteractivePop<R>),
}

/// A reactive navigation history. The last entry is the visible route; the
/// rest are back history.
///
/// Cloning a `NavPath` shares the same underlying stack, state store, and
/// guard (it is a handle, like [`Signal`]). One `NavPath` drives one
/// [`NavigationStack`]; a tabbed app uses one `NavPath` per tab.
///
/// `R: Clone + PartialEq + 'static` — route data lives in the variants.
///
/// [`NavigationStack`]: super::NavigationStack
pub struct NavPath<R> {
    entries: Signal<Vec<NavEntry<R>>>,
    store: EntryStore,
    next_id: Rc<Cell<u64>>,
    guard: Rc<RefCell<PopGuard>>,
    /// Last top entry committed by a `NavigationStack` build — the diff state
    /// that drives `on_appear`/`on_disappear` and focus-on-navigate. Lives
    /// here (not in the consumed builder) so it persists across rebuilds.
    committed: Rc<RefCell<Option<NavEntry<R>>>>,
    /// The in-flight animated transition, if any — discrete or interactive.
    /// Recorded on a navigating build (or at gesture Begin) and observed
    /// across rebuilds until it settles. See [`Pending`].
    pending: Rc<RefCell<Option<Pending<R>>>>,
    /// Bumped when the pending slot changes without any other observable
    /// signal changing — a gesture Begin deliberately mutates no entries, yet
    /// its registration only reaches the resolver through a rebuild. Builds
    /// subscribe via [`track_pending`](Self::track_pending).
    pending_rev: Signal<u64>,
    /// One-shot metadata from the latest stack mutation (operation kind and
    /// optional per-call transition override), consumed by `NavigationStack`
    /// when it commits the top change.
    pending_op: Rc<RefCell<Option<(NavOp, Option<NavTransition>)>>>,
}

impl<R> Clone for NavPath<R> {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            store: self.store.clone(),
            next_id: self.next_id.clone(),
            guard: self.guard.clone(),
            committed: self.committed.clone(),
            pending: self.pending.clone(),
            pending_rev: self.pending_rev.clone(),
            pending_op: self.pending_op.clone(),
        }
    }
}

impl<R: Clone + PartialEq + 'static> NavPath<R> {
    /// Creates a path with a single root entry.
    pub fn new(root: R) -> Self {
        let next_id = Rc::new(Cell::new(0));
        let root = NavEntry {
            route: root,
            id: alloc_id(&next_id),
        };
        Self::with_entries(vec![root], next_id)
    }

    /// Creates a path from a full route stack — the deep-link / restoration
    /// entry point. The last route is the visible screen.
    ///
    /// An empty stack is invalid (a path always has a visible route): debug
    /// builds assert, release builds log and produce an empty path whose
    /// [`top`](Self::top) is `None` until a `push`/`set_root` — never a panic.
    pub fn from(stack: Vec<R>) -> Self {
        if stack.is_empty() {
            debug_assert!(
                false,
                "NavPath::from called with an empty stack; use NavPath::new for a single root"
            );
            tracing::warn!(
                "NavPath::from called with an empty stack — path is empty until set_root/push"
            );
        }
        let next_id = Rc::new(Cell::new(0));
        let entries = stack
            .into_iter()
            .map(|route| NavEntry {
                route,
                id: alloc_id(&next_id),
            })
            .collect();
        Self::with_entries(entries, next_id)
    }

    fn with_entries(entries: Vec<NavEntry<R>>, next_id: Rc<Cell<u64>>) -> Self {
        Self {
            entries: Signal::new(entries),
            store: EntryStore::default(),
            next_id,
            guard: Rc::new(RefCell::new(PopGuard::default())),
            committed: Rc::new(RefCell::new(None)),
            pending: Rc::new(RefCell::new(None)),
            pending_rev: Signal::new(0),
            pending_op: Rc::new(RefCell::new(None)),
        }
    }

    // --- stack mutation ------------------------------------------------------

    /// Drills in: pushes `route` as a new top entry (with a fresh scope).
    pub fn push(&self, route: R) {
        self.push_inner(route, None);
    }

    /// Drills in like [`push`](Self::push), overriding the screen transition
    /// for this navigation call (takes precedence over `transition_for` and
    /// the stack default).
    pub fn push_with_transition(&self, route: R, transition: NavTransition) {
        self.push_inner(route, Some(transition));
    }

    fn push_inner(&self, route: R, transition: Option<NavTransition>) {
        let entry = NavEntry {
            route,
            id: alloc_id(&self.next_id),
        };
        *self.pending_op.borrow_mut() = Some((NavOp::Push, transition));
        let mut entries = self.entries.get();
        entries.push(entry);
        self.entries.set(entries);
    }

    /// Goes back one entry. Routes through the [pop guard](Self) as
    /// [`PopSource::Programmatic`]. Returns the popped route, or `None` if the
    /// stack is at its root or the pop was blocked.
    pub fn pop(&self) -> Option<R> {
        self.do_pop(PopSource::Programmatic)
    }

    /// The Back affordance the app wires to its back button — a [`pop`](Self::pop)
    /// tagged [`PopSource::Back`].
    pub fn back(&self) -> Option<R> {
        self.do_pop(PopSource::Back)
    }

    /// System / hardware back (wire Escape or the platform back gesture to
    /// this) — a [`pop`](Self::pop) tagged [`PopSource::SystemBack`].
    pub fn system_back(&self) -> Option<R> {
        self.do_pop(PopSource::SystemBack)
    }

    /// Unwinds to the first (root) entry. Routes through the pop guard.
    pub fn pop_to_root(&self) {
        let entries = self.entries.get();
        if entries.len() <= 1 {
            return;
        }
        let target = vec![entries[0].clone()];
        self.guarded_replace(PopSource::Programmatic, target);
    }

    /// Pops until `route` is the top entry. No-op if `route` is absent or
    /// already on top. Routes through the pop guard.
    pub fn pop_to(&self, route: &R) {
        self.pop_to_where(|r| r == route);
    }

    /// Pops until an entry whose route matches `pred` is on top. Matches the
    /// *topmost* such entry. No-op if none match or it is already on top.
    /// Routes through the pop guard.
    pub fn pop_to_where(&self, pred: impl Fn(&R) -> bool) {
        let entries = self.entries.get();
        if let Some(idx) = entries.iter().rposition(|e| pred(&e.route))
            && idx + 1 < entries.len()
        {
            let target = entries[..=idx].to_vec();
            self.guarded_replace(PopSource::Programmatic, target);
        }
    }

    /// Swaps the current top for `route` with no history growth. The new top
    /// gets a fresh scope; the replaced entry's scope is dropped. Not a pop —
    /// not subject to the guard.
    pub fn replace_top(&self, route: R) {
        self.replace_top_inner(route, None);
    }

    /// Swaps the current top like [`replace_top`](Self::replace_top),
    /// overriding the screen transition for this navigation call.
    pub fn replace_top_with_transition(&self, route: R, transition: NavTransition) {
        self.replace_top_inner(route, Some(transition));
    }

    fn replace_top_inner(&self, route: R, transition: Option<NavTransition>) {
        let entry = NavEntry {
            route,
            id: alloc_id(&self.next_id),
        };
        *self.pending_op.borrow_mut() = Some((NavOp::Replace, transition));
        let mut entries = self.entries.get();
        match entries.last_mut() {
            Some(last) => *last = entry,
            None => entries.push(entry),
        }
        self.entries.set(entries);
        self.prune_store();
    }

    /// Resets the whole stack to a single `route` (e.g. log out → login).
    /// Drops every other entry's scope. Not a pop — not subject to the guard.
    pub fn set_root(&self, route: R) {
        self.set_root_inner(route, None);
    }

    /// Resets the whole stack like [`set_root`](Self::set_root), overriding
    /// the screen transition for this navigation call.
    pub fn set_root_with_transition(&self, route: R, transition: NavTransition) {
        self.set_root_inner(route, Some(transition));
    }

    fn set_root_inner(&self, route: R, transition: Option<NavTransition>) {
        let entry = NavEntry {
            route,
            id: alloc_id(&self.next_id),
        };
        *self.pending_op.borrow_mut() = Some((NavOp::Reset, transition));
        self.entries.set(vec![entry]);
        self.prune_store();
    }

    // --- typed result channel ------------------------------------------------

    /// Pushes `route`, registering `on_result` to receive a value the pushed
    /// screen returns via [`pop_with`](Self::pop_with). The callback is
    /// one-shot and bound to the *pushing* entry.
    pub fn push_for_result<T: 'static>(&self, route: R, on_result: impl Fn(T) + 'static) {
        if let Some(pusher_id) = self.entries.get().last().map(|e| e.id) {
            let callback: Box<dyn Fn(Box<dyn Any>)> =
                Box::new(move |boxed| match boxed.downcast::<T>() {
                    Ok(value) => on_result(*value),
                    Err(_) => debug_assert!(
                        false,
                        "pop_with delivered a result of the wrong type for this push_for_result"
                    ),
                });
            self.store
                .borrow_mut()
                .entry(pusher_id)
                .or_default()
                .on_result = Some(callback);
        }
        self.push(route);
    }

    /// Pops the top entry, delivering `result` to the screen that pushed it
    /// via [`push_for_result`](Self::push_for_result). An explicit completion,
    /// so — unlike [`pop`](Self::pop) — it is **not** subject to the pop guard.
    ///
    /// A type mismatch against the registered callback is a debug assertion /
    /// release no-op, never a panic. Returns the popped route, or `None` at the
    /// root.
    pub fn pop_with<T: 'static>(&self, result: T) -> Option<R> {
        let entries = self.entries.get();
        if entries.len() <= 1 {
            return None;
        }
        let popped = entries.last().cloned();
        let target = entries[..entries.len() - 1].to_vec();

        if let Some(new_top_id) = target.last().map(|e| e.id) {
            let callback = self
                .store
                .borrow_mut()
                .get_mut(&new_top_id)
                .and_then(|state| state.on_result.take());
            if let Some(callback) = callback {
                callback(Box::new(result));
            }
        }

        *self.pending_op.borrow_mut() = Some((NavOp::Pop, None));
        self.entries.set(target);
        self.prune_store();
        popped.map(|e| e.route)
    }

    // --- queries / observation ----------------------------------------------

    /// The visible (top) route, or `None` only for the degenerate empty path
    /// (see [`from`](Self::from)).
    pub fn top(&self) -> Option<R> {
        self.entries.get().last().map(|e| e.route.clone())
    }

    /// The number of entries on the stack.
    pub fn depth(&self) -> usize {
        self.entries.get().len()
    }

    /// Whether there is history to pop (`depth > 1`).
    pub fn can_pop(&self) -> bool {
        self.entries.get().len() > 1
    }

    /// Untracked variant of [`can_pop`](Self::can_pop) for readiness probes
    /// that must not register reactive subscriptions.
    pub(crate) fn can_pop_untracked(&self) -> bool {
        self.entries.get_untracked().len() > 1
    }

    /// The routes, bottom to top — convenience for serializing the stack.
    pub fn routes(&self) -> Vec<R> {
        self.entries.get().into_iter().map(|e| e.route).collect()
    }

    /// The backing signal of entries, to observe or serialize the stack.
    ///
    /// Carries [`NavEntry`]s (route + identity), not bare routes, because the
    /// identity is part of the observable navigation state. Use
    /// [`routes`](Self::routes) for the route list alone.
    pub fn signal(&self) -> &Signal<Vec<NavEntry<R>>> {
        &self.entries
    }

    // --- internal: guard, store, lifecycle ----------------------------------

    /// Pops one entry from `source`, honoring the guard. Returns the popped
    /// route, or `None` if at root or blocked.
    fn do_pop(&self, source: PopSource) -> Option<R> {
        let entries = self.entries.get();
        if entries.len() <= 1 {
            return None;
        }
        let popped_route = entries.last().map(|e| e.route.clone());
        let target = entries[..entries.len() - 1].to_vec();
        if self.guarded_replace(source, target) {
            popped_route
        } else {
            None
        }
    }

    /// Replaces the stack with `target` (a prefix of the current entries),
    /// honoring the guard. Returns `true` if the replacement happened.
    fn guarded_replace(&self, source: PopSource, target: Vec<NavEntry<R>>) -> bool {
        debug_assert!(!target.is_empty(), "a pop must never empty the stack");
        if target.is_empty() || target.len() == self.entries.get().len() {
            return false;
        }
        if self.is_blocked(source, target.clone()) {
            return false;
        }
        self.commit_pop(target);
        true
    }

    /// Fires the pop guard if armed. Returns `true` when the pop is blocked.
    /// The `target` is captured so [`PopAttempt::proceed`] can commit it later.
    fn is_blocked(&self, source: PopSource, target: Vec<NavEntry<R>>) -> bool {
        let guard = self.guard.borrow();
        let blocked = guard.blocked.as_ref().map(|s| s.get()).unwrap_or(false);
        if !blocked {
            return false;
        }
        if let Some(on_blocked) = guard.on_blocked.clone() {
            drop(guard);
            let this = self.clone();
            let attempt = PopAttempt {
                source,
                proceed: Rc::new(move || this.commit_pop(target.clone())),
            };
            on_blocked(attempt);
        }
        true
    }

    /// Commits a pop target: clears the new top's expired result callback (a
    /// plain pop returns no result), swaps the stack, drops orphaned scopes.
    fn commit_pop(&self, target: Vec<NavEntry<R>>) {
        if let Some(new_top_id) = target.last().map(|e| e.id)
            && let Some(state) = self.store.borrow_mut().get_mut(&new_top_id)
        {
            state.on_result = None;
        }
        *self.pending_op.borrow_mut() = Some((NavOp::Pop, None));
        self.entries.set(target);
        self.prune_store();
    }

    /// Consumes the one-shot operation kind and transition override recorded
    /// by the most recent stack mutation.
    pub(crate) fn take_pending_op(&self) -> Option<(NavOp, Option<NavTransition>)> {
        self.pending_op.borrow_mut().take()
    }

    /// Drops state for entries no longer on the stack — bounded cost.
    fn prune_store(&self) {
        let live: HashSet<u64> = self.entries.get().iter().map(|e| e.id).collect();
        self.store.borrow_mut().retain(|id, _| live.contains(id));
    }

    /// Builds an [`EntryScope`] for the given entry id (used by `NavigationStack`).
    pub(crate) fn scope_for(&self, id: u64) -> EntryScope {
        EntryScope::new(id, self.store.clone())
    }

    /// Installs the pop guard (called by `NavigationStack` on each build).
    pub(crate) fn set_pop_guard(
        &self,
        blocked: Option<Signal<bool>>,
        on_blocked: Option<Rc<dyn Fn(PopAttempt)>>,
    ) {
        let mut guard = self.guard.borrow_mut();
        guard.blocked = blocked;
        guard.on_blocked = on_blocked;
    }

    /// The last top entry a `NavigationStack` committed (lifecycle diff state).
    pub(crate) fn committed_top(&self) -> Option<NavEntry<R>> {
        self.committed.borrow().clone()
    }

    /// Records the last top entry a `NavigationStack` committed.
    pub(crate) fn set_committed_top(&self, entry: Option<NavEntry<R>>) {
        *self.committed.borrow_mut() = entry;
    }

    /// The in-flight *discrete* transition, if any (`None` while an
    /// interactive pop is in flight).
    pub(crate) fn pending_transition(&self) -> Option<PendingTransition<R>> {
        match &*self.pending.borrow() {
            Some(Pending::Discrete(p)) => Some(p.clone()),
            _ => None,
        }
    }

    /// The in-flight interactive pop, if any (`None` while a discrete
    /// transition is in flight).
    pub(crate) fn interactive_pop(&self) -> Option<InteractivePop<R>> {
        match &*self.pending.borrow() {
            Some(Pending::Interactive(p)) => Some(p.clone()),
            _ => None,
        }
    }

    /// Records a fresh animated transition from `from` to `to`, replacing any
    /// in-flight one (the interruption case — the engine likewise replaces a
    /// running transition; an interactive pop interrupted by a discrete nav is
    /// abandoned the same way, its stack untouched). Allocates a new id and a
    /// fresh `completed` signal so the resolver treats it as distinct from the
    /// one it replaces.
    pub(crate) fn begin_pending_transition(
        &self,
        from: NavEntry<R>,
        to: NavEntry<R>,
        direction: NavDirection,
        transition_override: Option<NavTransition>,
    ) {
        let pending = PendingTransition {
            id: alloc_txn_id(),
            from,
            to,
            direction,
            transition_override,
            completed: Signal::new(false),
        };
        *self.pending.borrow_mut() = Some(Pending::Discrete(pending));
    }

    /// Drops the in-flight transition record (called once it has settled).
    pub(crate) fn clear_pending_transition(&self) {
        *self.pending.borrow_mut() = None;
    }

    /// Begins an interactive pop of the current top, **without mutating the
    /// stack** — the commit is deferred to [`commit_interactive_pop`]
    /// (`Self::commit_interactive_pop`). Returns the record whose signals the
    /// pan handler drives, or `None` when there is nothing to pop or the pop
    /// guard blocked the gesture (the blocked attempt is surfaced exactly like
    /// a blocked button pop, as [`PopSource::SystemBack`] — a swipe is the
    /// platform back gesture).
    pub(crate) fn begin_interactive_pop(&self) -> Option<InteractivePop<R>> {
        let entries = self.entries.get();
        if entries.len() <= 1 {
            return None;
        }
        let target = entries[..entries.len() - 1].to_vec();
        if self.is_blocked(PopSource::SystemBack, target) {
            return None;
        }
        let pop = InteractivePop {
            id: alloc_txn_id(),
            from: entries[entries.len() - 1].clone(),
            to: entries[entries.len() - 2].clone(),
            translation: Signal::new(0.0),
            released: Signal::new(None),
            outcome: Signal::new(None),
        };
        *self.pending.borrow_mut() = Some(Pending::Interactive(pop.clone()));
        // The one write that must reach the reactive system: nothing else
        // observable changes at Begin, and without a rebuild the registration
        // never enters the tree for the resolver to discover.
        self.pending_rev.update(|r| *r = r.wrapping_add(1));
        Some(pop)
    }

    /// Subscribes the calling reactive context to pending-slot shape changes.
    /// Called by every `NavigationStack` build so a gesture Begin — which
    /// mutates no entries — still re-runs it.
    pub(crate) fn track_pending(&self) {
        let _ = self.pending_rev.get();
    }

    /// Commits a completed interactive pop: pops the stack through the guard
    /// and drops the record. Returns `true` if the pop happened.
    ///
    /// The guard is consulted again here (it was already consulted at Begin)
    /// because it can arm mid-gesture; a blocked commit drops the record with
    /// the stack untouched — the live content was the origin screen all along,
    /// so the UI simply stays put while `on_pop_blocked` fires.
    ///
    /// Defensive: if a discrete navigation mutated the stack mid-gesture, the
    /// recorded `from` is no longer the top and the commit is a no-op — the
    /// gesture's world no longer exists.
    pub(crate) fn commit_interactive_pop(&self) -> bool {
        let Some(pop) = self.interactive_pop() else {
            return false;
        };
        *self.pending.borrow_mut() = None;
        let entries = self.entries.get();
        if entries.last().map(|e| e.id) != Some(pop.from.id) {
            return false;
        }
        let target = entries[..entries.len() - 1].to_vec();
        if self.is_blocked(PopSource::SystemBack, target.clone()) {
            return false;
        }
        self.commit_pop(target);
        true
    }

    /// Drops a cancelled interactive pop. Stack, committed top, lifecycle, and
    /// focus are all untouched — cancel is free because nothing was mutated.
    pub(crate) fn cancel_interactive_pop(&self) {
        let mut pending = self.pending.borrow_mut();
        if matches!(&*pending, Some(Pending::Interactive(_))) {
            *pending = None;
        }
    }

    /// The top entry (route + id), or `None` for the degenerate empty path.
    pub(crate) fn top_entry(&self) -> Option<NavEntry<R>> {
        self.entries.get().last().cloned()
    }

    /// Whether an entry with `id` is currently on the stack. Used to derive
    /// push vs pop: the leaving entry is still present after a push, gone after
    /// a pop.
    pub(crate) fn contains_entry(&self, id: u64) -> bool {
        self.entries.get().iter().any(|e| e.id == id)
    }
}

fn alloc_id(next: &Rc<Cell<u64>>) -> u64 {
    let id = next.get();
    next.set(id.wrapping_add(1));
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[derive(Clone, PartialEq, Debug)]
    enum Route {
        Home,
        Detail(u32),
        Settings,
    }

    #[test]
    fn new_starts_at_root() {
        let nav = NavPath::new(Route::Home);
        assert_eq!(nav.top(), Some(Route::Home));
        assert_eq!(nav.depth(), 1);
        assert!(!nav.can_pop());
        assert_eq!(nav.pop(), None, "pop at root is a no-op returning None");
    }

    #[test]
    fn push_and_pop_round_trip() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(7));
        assert_eq!(nav.top(), Some(Route::Detail(7)));
        assert_eq!(nav.depth(), 2);
        assert!(nav.can_pop());

        assert_eq!(nav.pop(), Some(Route::Detail(7)));
        assert_eq!(nav.top(), Some(Route::Home));
        assert!(!nav.can_pop());
    }

    #[test]
    fn same_route_twice_has_distinct_ids() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        nav.push(Route::Detail(1));
        let entries = nav.signal().get();
        assert_eq!(entries.len(), 3);
        assert_ne!(
            entries[1].id, entries[2].id,
            "the same route pushed twice yields distinct entries"
        );
    }

    #[test]
    fn replace_top_swaps_without_growth() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        nav.replace_top(Route::Settings);
        assert_eq!(nav.depth(), 2);
        assert_eq!(nav.top(), Some(Route::Settings));
    }

    #[test]
    fn set_root_resets_stack() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        nav.push(Route::Settings);
        nav.set_root(Route::Settings);
        assert_eq!(nav.depth(), 1);
        assert_eq!(nav.top(), Some(Route::Settings));
        assert!(!nav.can_pop());
    }

    #[test]
    fn pop_to_root_unwinds() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        nav.push(Route::Detail(2));
        nav.push(Route::Settings);
        nav.pop_to_root();
        assert_eq!(nav.depth(), 1);
        assert_eq!(nav.top(), Some(Route::Home));
    }

    #[test]
    fn pop_to_targets_topmost_match() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        nav.push(Route::Settings);
        nav.push(Route::Detail(2));
        nav.pop_to(&Route::Detail(2));
        assert_eq!(nav.top(), Some(Route::Detail(2)), "already on top → no-op");
        assert_eq!(nav.depth(), 4);

        nav.pop_to(&Route::Settings);
        assert_eq!(nav.top(), Some(Route::Settings));
        assert_eq!(nav.depth(), 3);
    }

    #[test]
    fn pop_to_absent_is_noop() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        nav.pop_to(&Route::Settings); // not present
        assert_eq!(nav.depth(), 2);
        assert_eq!(nav.top(), Some(Route::Detail(1)));
    }

    #[test]
    fn pop_to_where_matches_predicate() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        nav.push(Route::Detail(2));
        nav.push(Route::Settings);
        nav.pop_to_where(|r| matches!(r, Route::Detail(_)));
        assert_eq!(nav.top(), Some(Route::Detail(2)));
        assert_eq!(nav.depth(), 3);
    }

    #[test]
    fn from_builds_a_deep_stack() {
        let nav = NavPath::from(vec![Route::Home, Route::Detail(5), Route::Settings]);
        assert_eq!(nav.depth(), 3);
        assert_eq!(nav.top(), Some(Route::Settings));
        assert_eq!(
            nav.routes(),
            vec![Route::Home, Route::Detail(5), Route::Settings]
        );
    }

    #[test]
    fn from_empty_is_safe_in_release() {
        // debug_assert fires in debug; this test documents the release-mode
        // contract: no panic, an empty path, top() == None.
        if cfg!(debug_assertions) {
            return;
        }
        let nav: NavPath<Route> = NavPath::from(vec![]);
        assert_eq!(nav.top(), None);
        assert_eq!(nav.depth(), 0);
        // Recoverable via set_root.
        nav.set_root(Route::Home);
        assert_eq!(nav.top(), Some(Route::Home));
    }

    // --- per-entry state -----------------------------------------------------

    #[test]
    fn scoped_state_survives_push_then_pop() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        let detail_id = nav.top_entry().unwrap().id;

        // Write some state on the detail screen's scope.
        nav.scope_for(detail_id)
            .state("draft", String::new)
            .set("hello".to_string());

        // Navigate away and back to the SAME entry (still on the stack).
        nav.push(Route::Settings);
        assert_eq!(
            nav.scope_for(detail_id).state("draft", String::new).get(),
            "hello",
            "state persists while the entry is on the stack"
        );

        // Pop the detail entry off — its scope is dropped, so a fresh read
        // re-initializes.
        nav.pop(); // pop Settings
        nav.pop(); // pop Detail(1) → scope dropped
        assert_eq!(
            nav.scope_for(detail_id).state("draft", String::new).get(),
            "",
            "a popped entry's scope is dropped"
        );
    }

    #[test]
    fn same_route_pushed_twice_has_independent_scopes() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        let first = nav.top_entry().unwrap().id;
        nav.scope_for(first).state("n", || 0_i32).set(1);

        nav.push(Route::Detail(1));
        let second = nav.top_entry().unwrap().id;
        assert_eq!(
            nav.scope_for(second).state("n", || 0_i32).get(),
            0,
            "the second push gets an independent scope"
        );
        assert_eq!(nav.scope_for(first).state("n", || 0_i32).get(), 1);
    }

    // --- result channel ------------------------------------------------------

    #[test]
    fn push_for_result_delivers_to_pusher() {
        let nav = NavPath::new(Route::Home);
        let received = Rc::new(RefCell::new(None));
        let sink = received.clone();
        nav.push_for_result(Route::Detail(1), move |value: i32| {
            *sink.borrow_mut() = Some(value);
        });

        let popped = nav.pop_with(42_i32);
        assert_eq!(popped, Some(Route::Detail(1)));
        assert_eq!(*received.borrow(), Some(42));
        assert_eq!(nav.top(), Some(Route::Home));
    }

    #[test]
    fn plain_pop_delivers_no_result() {
        let nav = NavPath::new(Route::Home);
        let received = Rc::new(RefCell::new(false));
        let sink = received.clone();
        nav.push_for_result(Route::Detail(1), move |_value: i32| {
            *sink.borrow_mut() = true;
        });

        nav.pop(); // plain pop — no result
        assert!(!*received.borrow(), "a plain pop delivers no result");

        // The expired callback must not fire for an unrelated later child.
        nav.push(Route::Settings);
        nav.pop_with(99_i32);
        assert!(
            !*received.borrow(),
            "an expired result callback never fires for a later, unrelated pop"
        );
    }

    #[test]
    fn pop_with_wrong_type_is_release_noop() {
        // In release, a type mismatch must not panic and must not deliver.
        if cfg!(debug_assertions) {
            return;
        }
        let nav = NavPath::new(Route::Home);
        let received = Rc::new(RefCell::new(false));
        let sink = received.clone();
        nav.push_for_result(Route::Detail(1), move |_value: i32| {
            *sink.borrow_mut() = true;
        });
        nav.pop_with("a string, not an i32".to_string());
        assert!(!*received.borrow());
    }

    // --- pop guard -----------------------------------------------------------

    #[test]
    fn guard_blocks_every_pop_source_and_proceed_performs_it() {
        for source_call in [
            NavPath::pop as fn(&NavPath<Route>) -> Option<Route>,
            NavPath::back,
            NavPath::system_back,
        ] {
            let nav = NavPath::new(Route::Home);
            nav.push(Route::Detail(1));

            let blocked = Signal::new(true);
            let attempts = Rc::new(RefCell::new(Vec::new()));
            let sink = attempts.clone();
            nav.set_pop_guard(
                Some(blocked.clone()),
                Some(Rc::new(move |attempt: PopAttempt| {
                    sink.borrow_mut().push(attempt);
                })),
            );

            // Blocked: the pop is prevented and the attempt recorded.
            assert_eq!(source_call(&nav), None);
            assert_eq!(nav.depth(), 2, "pop was blocked");
            assert_eq!(attempts.borrow().len(), 1);

            // proceed() performs the originally-blocked pop, bypassing the guard.
            attempts.borrow()[0].proceed();
            assert_eq!(nav.depth(), 1, "proceed() performed the pop");
        }
    }

    #[test]
    fn guard_blocks_multi_level_pops() {
        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail(1));
        nav.push(Route::Settings);

        let blocked = Signal::new(true);
        let count = Rc::new(Cell::new(0));
        let sink = count.clone();
        nav.set_pop_guard(
            Some(blocked.clone()),
            Some(Rc::new(move |_| sink.set(sink.get() + 1))),
        );

        nav.pop_to_root();
        assert_eq!(nav.depth(), 3, "pop_to_root blocked");
        assert_eq!(count.get(), 1);

        // Clearing the flag re-enables popping.
        blocked.set(false);
        nav.pop_to_root();
        assert_eq!(nav.depth(), 1);
    }

    #[test]
    fn pop_with_bypasses_the_guard() {
        let nav = NavPath::new(Route::Home);
        let blocked = Signal::new(true);
        nav.set_pop_guard(Some(blocked), Some(Rc::new(|_| {})));
        nav.push_for_result(Route::Detail(1), |_v: i32| {});
        // pop_with is an explicit completion — the guard does not apply.
        assert_eq!(nav.pop_with(1_i32), Some(Route::Detail(1)));
        assert_eq!(nav.depth(), 1);
    }

    #[test]
    fn signal_observes_mutations() {
        let nav = NavPath::new(Route::Home);
        let sig = nav.signal().clone();
        assert_eq!(sig.get().len(), 1);
        nav.push(Route::Detail(1));
        assert_eq!(sig.get().len(), 2);
        nav.pop();
        assert_eq!(sig.get().len(), 1);
    }
}
