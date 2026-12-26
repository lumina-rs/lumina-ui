//! Central back-request dispatcher.
//!
//! Every platform "back" signal — desktop Escape and the mouse back button,
//! browser back, Android hardware back — lands here as one event: a back
//! request. The dispatcher delivers it to the most local thing that can
//! respond, so overlays close, navigation pops, and (later) detail panes
//! collapse without any per-app wiring:
//!
//! 1. **Open overlay.** The topmost blocking or focus-trapping overlay
//!    (modal, sheet, drawer, context menu) is asked to dismiss via
//!    [`ViewTree::dismiss_topmost_overlay`]. A blocking overlay that
//!    declines (e.g. a fullscreen presentation) swallows the request —
//!    back must not act *underneath* a modal layer.
//! 2. **Registered handlers, innermost first.** Views carrying a
//!    [`BackHandlerRegistration`] are collected in tree order and offered
//!    the request in reverse — the deepest, most recently entered scope
//!    wins, matching Android's LIFO back-dispatcher model. A handler
//!    returns `false` to decline (nothing to pop), letting the request
//!    propagate outward. [`NavigationStack`](crate::NavigationStack)
//!    registers one of these; apps and future widgets (a compact
//!    list-detail pane) can register their own.
//! 3. **Nothing.** The request is unconsumed; the caller decides the
//!    fallback. The app runner does nothing — an app that wants
//!    Escape-to-quit opts in with a
//!    [`shortcut`](crate::AppBuilder::shortcut), which runs *before* the
//!    dispatcher and therefore keeps working unchanged.
//!
//! The registration lives in the view tree (as [`View::user_data`](lumina::View::user_data)), so a
//! handler participates exactly while its widget is in the tree — no
//! subscribe/unsubscribe lifecycle to leak.
//!
//! Escape reaches the overlay tier through the engine's own key routing
//! (the focused view sees the key first, then the overlay); the runner
//! only invokes [`dispatch_back`] for an Escape the tree left unconsumed,
//! at which point the overlay tier is vacuously empty and only the
//! handler tiers act. Discrete back sources with no key event — the mouse
//! back button, Android system back, and browser `popstate` on `wasm32` —
//! go through [`dispatch_back`] whole.
//!
//! ## Browser `popstate` sentinel (`wasm32`)
//!
//! When [`AppBuilder::browser_back`](crate::AppBuilder::browser_back) is
//! enabled (the default), the `wasm32` app runner coordinates with
//! `window.history` using a single sentinel state (`"__lumina_back"`):
//!
//! - While no dismissible overlay or active back handler is present
//!   ([`has_back_targets`] is `false`), history is left untouched so a Back
//!   press leaves the page natively.
//! - When a back target appears (or an overlay opens), the runner pushes one
//!   sentinel entry (or adopts an existing one after a reload).
//! - When `popstate` fires, the runner runs [`dispatch_back`]:
//!   - If consumed and further back targets remain, it re-pushes the sentinel.
//!   - If consumed and the app is now at its root with no remaining targets,
//!     history is already back on the base entry and no sentinel is re-pushed.
//!   - If unconsumed (e.g., an overlay was dismissed via a button click before
//!     Back was pressed), the runner marks the sentinel inactive, arms a
//!     re-entrancy guard against any same-document `popstate`, and invokes
//!     `history.back()` once so the user is never trapped on the page.
//! - Forward navigation onto the sentinel state re-marks it armed without
//!   invoking [`dispatch_back`].

use std::rc::Rc;

use lumina::ViewTree;
use lumina::layout::OverlayFocus;

/// History state value pushed onto `window.history` by the `wasm32` runner
/// while in-app browser-back dispatch is armed.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) const BROWSER_BACK_SENTINEL: &str = "__lumina_back";

/// Tree-resident registration for one back-request scope.
///
/// Attach to a view via [`View::user_data`](lumina::View::user_data); while
/// that view is in the tree, the handler participates in [`dispatch_back`]
/// (innermost registration first). The handler returns whether it consumed
/// the request — return `false` when there is nothing to pop or close, so
/// the request propagates to the enclosing scope.
pub struct BackHandlerRegistration {
    can_handle: Option<Rc<dyn Fn() -> bool>>,
    handler: Rc<dyn Fn() -> bool>,
}

impl BackHandlerRegistration {
    /// Wraps a back handler. The handler runs when a back request reaches
    /// this scope; it returns whether it consumed the request.
    pub fn new(handler: impl Fn() -> bool + 'static) -> Self {
        Self {
            can_handle: None,
            handler: Rc::new(handler),
        }
    }

    /// Wraps a back handler together with a side-effect-free readiness check.
    ///
    /// [`has_back_targets`] consults `can_handle` so a mounted scope that
    /// currently has nothing to pop (such as a [`NavigationStack`](crate::NavigationStack)
    /// at root depth 1) does not keep the browser-back sentinel armed.
    pub fn with_can_handle(
        can_handle: impl Fn() -> bool + 'static,
        handler: impl Fn() -> bool + 'static,
    ) -> Self {
        Self {
            can_handle: Some(Rc::new(can_handle)),
            handler: Rc::new(handler),
        }
    }

    /// Reports whether this scope currently expects to consume a back request.
    ///
    /// Returns `true` when constructed with [`new`](Self::new) (no predicate).
    pub fn can_handle(&self) -> bool {
        self.can_handle.as_ref().is_none_or(|check| check())
    }

    /// Offers the back request to this scope's handler.
    pub fn handle(&self) -> bool {
        (self.handler)()
    }
}

impl std::fmt::Debug for BackHandlerRegistration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackHandlerRegistration")
            .finish_non_exhaustive()
    }
}

/// Delivers one back request to the tree: topmost open overlay first, then
/// registered [`BackHandlerRegistration`]s innermost-first. Returns whether
/// anything consumed it.
///
/// See the [module docs](self) for the full precedence story.
pub fn dispatch_back(tree: &mut ViewTree) -> bool {
    // Tier 1: the overlay layer. Dismisses the topmost blocking or
    // focus-trapping overlay; a blocking overlay that declines swallows
    // the request (back must not act underneath a modal layer). `false`
    // means no eligible overlay is open.
    if tree.dismiss_topmost_overlay() {
        tracing::debug!("back request consumed by overlay layer");
        return true;
    }

    // Tier 2: tree-resident handlers, innermost first. Clone the handlers
    // out before invoking: a handler mutates app state (pops a NavPath),
    // and must not run while the query borrows the tree.
    let handlers: Vec<Rc<dyn Fn() -> bool>> = tree
        .query_user_data::<BackHandlerRegistration>()
        .map(|(_, _, reg, _)| reg.handler.clone())
        .collect();
    for handler in handlers.iter().rev() {
        if handler() {
            tracing::debug!("back request consumed by a registered handler");
            return true;
        }
    }

    tracing::trace!("back request unconsumed");
    false
}

/// Returns `(has_eligible_overlay, has_active_handler)` for the current tree.
///
/// Mirrors [`dispatch_back`]'s two tiers without mutating state:
/// - `has_eligible_overlay` is `true` while any non-closing overlay blocks
///   pointer events or traps focus (matching `ViewTree::dismiss_topmost_overlay`).
/// - `has_active_handler` is `true` while any mounted [`BackHandlerRegistration`]
///   reports [`can_handle`](BackHandlerRegistration::can_handle) == `true`.
pub(crate) fn back_target_flags(tree: &ViewTree) -> (bool, bool) {
    let has_overlay = tree.overlays().any(|overlay| {
        (overlay.blocks_pointer || overlay.focus == OverlayFocus::Trapped) && !overlay.is_closing
    });
    let has_handler = tree
        .query_user_data::<BackHandlerRegistration>()
        .any(|(_, _, reg, _)| reg.can_handle());
    (has_overlay, has_handler)
}

/// Reports whether the tree currently has an open blocking/focus-trapping
/// overlay or an active [`BackHandlerRegistration`] ready to consume a back
/// request.
///
/// Used by the `wasm32` runner to decide when to arm or re-arm its browser
/// history sentinel without trapping users at the app root.
pub fn has_back_targets(tree: &ViewTree) -> bool {
    let (has_overlay, has_handler) = back_target_flags(tree);
    has_overlay || has_handler
}

/// Action for the `wasm32` `popstate` listener when a browser event fires.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PopStateDirective {
    /// Ignore the event (disabled, our own forwarded `history.back()`, or a
    /// forward navigation landing back onto the sentinel).
    Ignore,
    /// Queue a [`dispatch_back`] pass against the `ViewTree`.
    DispatchBack,
}

/// Side effect the `wasm32` runner should execute on `window.history`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BrowserBackAction {
    /// Do not mutate `window.history`.
    None,
    /// Push a single [`BROWSER_BACK_SENTINEL`] entry so the next Back press
    /// stays inside the app.
    PushSentinel,
    /// Forward the unconsumed Back request out of the app via `history.back()`.
    NavigateBack,
}

/// Pure-Rust sentinel state machine backing `wasm32` browser-back dispatch.
///
/// Kept platform-independent so every transition (arming, consumption, root
/// pass-through, re-entrancy suppression, forward navigation, and opt-out) is
/// verified directly by native host unit tests.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Debug, Clone)]
pub(crate) struct BrowserBackMachine {
    enabled: bool,
    sentinel_armed: bool,
    ignore_next_popstate: bool,
    last_has_overlay: bool,
    last_has_targets: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
impl BrowserBackMachine {
    /// Creates a new state machine; when `enabled` is `false`, every method is
    /// a no-op so apps owning their own URL router are untouched.
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            sentinel_armed: false,
            ignore_next_popstate: false,
            last_has_overlay: false,
            last_has_targets: false,
        }
    }

    /// Adopts an existing [`BROWSER_BACK_SENTINEL`] entry already at the top
    /// of `window.history` (for example after a page reload) without pushing a
    /// duplicate sentinel.
    pub(crate) fn adopt_initial_history_state(&mut self, state_is_sentinel: bool) {
        if self.enabled && state_is_sentinel {
            self.sentinel_armed = true;
        }
    }

    /// Synchronizes sentinel state with the tree's post-layout back targets.
    ///
    /// Edge-triggered on `(has_overlay || has_handler)` becoming `true` or an
    /// overlay opening while unarmed, so a custom handler without a readiness
    /// predicate that just declined at root cannot immediately re-arm and trap
    /// the user.
    pub(crate) fn sync_targets(
        &mut self,
        has_overlay: bool,
        has_handler: bool,
    ) -> BrowserBackAction {
        if !self.enabled {
            return BrowserBackAction::None;
        }
        let has_targets = has_overlay || has_handler;
        let overlay_opened = has_overlay && !self.last_has_overlay;
        let targets_appeared = has_targets && !self.last_has_targets;
        self.last_has_overlay = has_overlay;
        self.last_has_targets = has_targets;

        if !self.sentinel_armed && (overlay_opened || targets_appeared) {
            self.sentinel_armed = true;
            self.ignore_next_popstate = false;
            BrowserBackAction::PushSentinel
        } else {
            BrowserBackAction::None
        }
    }

    /// Handles an incoming `window` `popstate` event.
    pub(crate) fn on_popstate(&mut self, state_is_sentinel: bool) -> PopStateDirective {
        if !self.enabled {
            return PopStateDirective::Ignore;
        }
        if self.ignore_next_popstate {
            self.ignore_next_popstate = false;
            if state_is_sentinel {
                self.sentinel_armed = true;
            }
            return PopStateDirective::Ignore;
        }
        if state_is_sentinel {
            // Browser Forward moved onto our sentinel rather than Back off it.
            self.sentinel_armed = true;
            return PopStateDirective::Ignore;
        }
        self.sentinel_armed = false;
        PopStateDirective::DispatchBack
    }

    /// Computes the history action after [`dispatch_back`] runs for a queued
    /// `popstate` event.
    pub(crate) fn on_dispatch_result(
        &mut self,
        consumed: bool,
        has_overlay: bool,
        has_handler: bool,
    ) -> BrowserBackAction {
        if !self.enabled {
            return BrowserBackAction::None;
        }
        let has_targets = has_overlay || has_handler;
        self.last_has_overlay = has_overlay;
        self.last_has_targets = has_targets;

        if consumed {
            if has_targets {
                self.sentinel_armed = true;
                self.ignore_next_popstate = false;
                BrowserBackAction::PushSentinel
            } else {
                self.sentinel_armed = false;
                BrowserBackAction::None
            }
        } else {
            self.sentinel_armed = false;
            self.ignore_next_popstate = true;
            BrowserBackAction::NavigateBack
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{
        ModalBackdrop, OverlayRegistration, Presentation, PresentationRegistration,
        StandardResolver,
    };
    use lumina::{Signal, Style, TextMeasurer, View};
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Deterministic measurer so layout is GPU-free in unit tests.
    struct MockMeasurer;
    impl TextMeasurer for MockMeasurer {
        fn measure_text(
            &mut self,
            text: &str,
            font_size: f32,
            line_height: f32,
            _max_width: Option<f32>,
            _font_weight: Option<u16>,
            _font_family: Option<&str>,
        ) -> (f32, f32) {
            (text.len() as f32 * font_size * 0.6, line_height)
        }
    }

    fn presentation_reg(visible: &Signal<bool>, dismiss_on_escape: bool) -> OverlayRegistration {
        OverlayRegistration::Presentation(PresentationRegistration {
            visible: visible.clone(),
            content: Rc::new(|| View::new().style(Style::new().width(200.0).height(100.0))),
            presentation: Presentation::modal(),
            backdrop: ModalBackdrop::None,
            dismiss_on_backdrop: true,
            dismiss_on_escape,
            dismiss_on_swipe: false,
            drag: Signal::new(None),
            drag_release: Signal::new(None),
            trap_focus: true,
            on_dismiss: None,
            theme_scope: None,
        })
    }

    /// Root with a back handler that logs into `order` as `name` and
    /// consumes according to `consumes`.
    fn handler_view(
        order: &Rc<RefCell<Vec<&'static str>>>,
        name: &'static str,
        consumes: bool,
    ) -> View {
        let order = order.clone();
        View::new().user_data(BackHandlerRegistration::new(move || {
            order.borrow_mut().push(name);
            consumes
        }))
    }

    fn layout(tree: &mut ViewTree) {
        let mut measurer = MockMeasurer;
        tree.compute_layout_with_text(400.0, 300.0, &mut measurer)
            .expect("layout");
    }

    #[test]
    fn unconsumed_when_tree_is_empty() {
        let mut tree = ViewTree::new(View::new()).expect("tree");
        assert!(!dispatch_back(&mut tree));
    }

    #[test]
    fn open_overlay_wins_over_registered_handlers() {
        let order = Rc::new(RefCell::new(Vec::new()));
        let visible = Signal::new(true);
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(handler_view(&order, "nav", true))
            .child(
                View::new()
                    .key("modal")
                    .user_data(presentation_reg(&visible, true)),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        layout(&mut tree);
        assert_eq!(tree.overlay_count(), 1, "modal resolved into an overlay");

        assert!(dispatch_back(&mut tree), "overlay consumes the request");
        assert!(!visible.get(), "modal dismissed");
        assert!(
            order.borrow().is_empty(),
            "nav handler never offered the request"
        );

        // The dismissed overlay is close-animating (is_closing): a second
        // request falls through to the handler tier immediately.
        assert!(dispatch_back(&mut tree));
        assert_eq!(*order.borrow(), vec!["nav"], "second request pops nav");
    }

    #[test]
    fn blocking_overlay_that_declines_swallows_the_request() {
        let order = Rc::new(RefCell::new(Vec::new()));
        let visible = Signal::new(true);
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(handler_view(&order, "nav", true))
            .child(
                View::new()
                    .key("modal")
                    .user_data(presentation_reg(&visible, false)),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        layout(&mut tree);

        assert!(
            dispatch_back(&mut tree),
            "swallowed: back must not act underneath a modal layer"
        );
        assert!(visible.get(), "explicit-dismiss modal stays open");
        assert!(order.borrow().is_empty(), "nav handler never runs");
    }

    #[test]
    fn innermost_handler_wins_and_decline_propagates_outward() {
        let order = Rc::new(RefCell::new(Vec::new()));
        // Pre-order tree walk collects [outer, inner-a, inner-b, deepest];
        // the request is offered in reverse. The deepest scope declines
        // (nothing to pop), inner-b consumes — outer scopes are never asked.
        let root = handler_view(&order, "outer", false)
            .child(handler_view(&order, "inner-a", false))
            .child(
                handler_view(&order, "inner-b", true).child(handler_view(&order, "deepest", false)),
            );
        let mut tree = ViewTree::new(root).expect("tree");

        assert!(dispatch_back(&mut tree));
        assert_eq!(
            *order.borrow(),
            vec!["deepest", "inner-b"],
            "offered innermost-first, stopping at the first consumer"
        );
    }

    // --- NavigationStack integration -----------------------------------------

    #[derive(Clone, PartialEq, Debug)]
    enum Route {
        Home,
        Detail,
    }

    /// The handover's headless scenario: a drawer open over a two-deep
    /// navigation stack. Back dismisses the drawer, then pops the stack,
    /// then falls through unconsumed at the root.
    #[test]
    fn back_dismisses_drawer_then_pops_nav_then_falls_through() {
        use crate::nav::{NavPath, NavigationStack};

        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail);
        let screen = NavigationStack::new(&nav)
            .destination(|_, _| View::new().text("screen"))
            .build();

        let visible = Signal::new(true);
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(screen)
            .child(
                View::new()
                    .key("drawer")
                    .user_data(presentation_reg(&visible, true)),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        layout(&mut tree);
        assert_eq!(tree.overlay_count(), 1, "drawer resolved into an overlay");

        // 1st back: the drawer dismisses; navigation is untouched.
        assert!(dispatch_back(&mut tree));
        assert!(!visible.get(), "drawer dismissed first");
        assert_eq!(nav.depth(), 2, "nav untouched while the drawer was open");

        // 2nd back: the dismissed drawer is close-animating and no longer
        // eligible; the stack's registered handler pops through the guard.
        assert!(dispatch_back(&mut tree));
        assert_eq!(nav.depth(), 1, "nav popped");

        // 3rd back: at the root the handler declines — unconsumed, so an
        // embedder fallback (opt-in Escape-to-quit) could take it.
        assert!(!dispatch_back(&mut tree));
        assert_eq!(nav.depth(), 1);
    }

    /// A back request must pop through the guard: with `block_pop` set, the
    /// attempt is consumed (the guard's owner shows its confirm UI) but the
    /// stack does not move, and the attempt reports `PopSource::SystemBack`.
    #[test]
    fn back_respects_pop_guard() {
        use crate::nav::{NavPath, NavigationStack, PopSource};

        let nav = NavPath::new(Route::Home);
        nav.push(Route::Detail);
        let blocked = Signal::new(true);
        let sources = Rc::new(RefCell::new(Vec::new()));
        let screen = NavigationStack::new(&nav)
            .destination(|_, _| View::new().text("screen"))
            .block_pop(&blocked)
            .on_pop_blocked({
                let sources = sources.clone();
                move |attempt| sources.borrow_mut().push(attempt.source())
            })
            .build();
        let mut tree = ViewTree::new(screen).expect("tree");

        assert!(
            dispatch_back(&mut tree),
            "blocked attempt is still consumed"
        );
        assert_eq!(nav.depth(), 2, "guard held the stack in place");
        assert_eq!(*sources.borrow(), vec![PopSource::SystemBack]);

        // Guard released → the next request pops.
        blocked.set(false);
        assert!(dispatch_back(&mut tree));
        assert_eq!(nav.depth(), 1);
    }

    #[test]
    fn all_handlers_decline_leaves_request_unconsumed() {
        let order = Rc::new(RefCell::new(Vec::new()));
        let root = handler_view(&order, "outer", false).child(handler_view(&order, "inner", false));
        let mut tree = ViewTree::new(root).expect("tree");

        assert!(!dispatch_back(&mut tree));
        assert_eq!(
            *order.borrow(),
            vec!["inner", "outer"],
            "every scope was offered the request, innermost first"
        );
    }

    #[test]
    fn has_back_targets_tracks_overlays_and_nav_depth() {
        use crate::nav::{NavPath, NavigationStack};

        // Empty tree has no back targets.
        let tree = ViewTree::new(View::new()).expect("tree");
        assert!(!has_back_targets(&tree));

        // NavigationStack at root depth 1 reports no back targets.
        let nav = NavPath::new(Route::Home);
        let screen = NavigationStack::new(&nav)
            .destination(|_, _| View::new().text("screen"))
            .build();
        let tree = ViewTree::new(screen).expect("tree");
        assert!(!has_back_targets(&tree));

        // Pushing a detail route makes the mounted handler ready.
        nav.push(Route::Detail);
        assert!(has_back_targets(&tree));

        // Popping back to root drops readiness immediately.
        assert!(nav.pop().is_some());
        assert!(!has_back_targets(&tree));

        // Blocking modal overlay counts until dismissed (closing).
        let visible = Signal::new(true);
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(
                View::new()
                    .key("modal")
                    .user_data(presentation_reg(&visible, true)),
            );
        let mut modal_tree = ViewTree::new(root).expect("tree");
        modal_tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        layout(&mut modal_tree);
        assert!(has_back_targets(&modal_tree));
        assert!(dispatch_back(&mut modal_tree));
        assert!(!has_back_targets(&modal_tree));
    }

    #[test]
    fn browser_back_machine_arms_consumes_and_releases_cleanly() {
        let mut machine = BrowserBackMachine::new(true);

        // Idle at root: no history mutation.
        assert_eq!(machine.sync_targets(false, false), BrowserBackAction::None);

        // Modal opens: arms a single sentinel; steady frames stay quiet.
        assert_eq!(
            machine.sync_targets(true, false),
            BrowserBackAction::PushSentinel
        );
        assert_eq!(machine.sync_targets(true, false), BrowserBackAction::None);

        // Back dismisses modal, nav still at depth 2 -> re-arms sentinel.
        assert_eq!(machine.on_popstate(false), PopStateDirective::DispatchBack);
        assert_eq!(
            machine.on_dispatch_result(true, false, true),
            BrowserBackAction::PushSentinel
        );

        // Back pops nav to root (no remaining targets) -> does not re-arm.
        assert_eq!(machine.on_popstate(false), PopStateDirective::DispatchBack);
        assert_eq!(
            machine.on_dispatch_result(true, false, false),
            BrowserBackAction::None
        );
    }

    #[test]
    fn browser_back_machine_declines_forwards_once_and_guards_reentrancy() {
        let mut machine = BrowserBackMachine::new(true);

        // Modal opened (armed), then dismissed by clicking its Close button.
        assert_eq!(
            machine.sync_targets(true, false),
            BrowserBackAction::PushSentinel
        );
        assert_eq!(machine.sync_targets(false, false), BrowserBackAction::None);

        // Back hits the leftover sentinel -> dispatch_back declines -> forward once.
        assert_eq!(machine.on_popstate(false), PopStateDirective::DispatchBack);
        assert_eq!(
            machine.on_dispatch_result(false, false, false),
            BrowserBackAction::NavigateBack
        );

        // Synthetic same-document popstate caused by our own `history.back()` is
        // ignored so it cannot loop or double-pop.
        assert_eq!(machine.on_popstate(false), PopStateDirective::Ignore);

        // If `history.back()` was a no-op (fresh tab at index 0) and a new modal
        // opens later, the sentinel re-arms cleanly.
        assert_eq!(
            machine.sync_targets(true, false),
            BrowserBackAction::PushSentinel
        );
    }

    #[test]
    fn browser_back_machine_does_not_retrap_stateless_handler_after_decline() {
        let mut machine = BrowserBackMachine::new(true);

        // Custom handler without predicate always reports `has_handler = true`.
        assert_eq!(
            machine.sync_targets(false, true),
            BrowserBackAction::PushSentinel
        );
        assert_eq!(machine.on_popstate(false), PopStateDirective::DispatchBack);
        assert_eq!(
            machine.on_dispatch_result(false, false, true),
            BrowserBackAction::NavigateBack
        );

        // Subsequent frame with the same mounted handler must NOT re-push sentinel.
        assert_eq!(machine.sync_targets(false, true), BrowserBackAction::None);

        // Opening an overlay later DOES re-arm cleanly.
        assert_eq!(
            machine.sync_targets(true, true),
            BrowserBackAction::PushSentinel
        );
    }

    #[test]
    fn browser_back_machine_handles_reload_sentinel_and_forward_navigation() {
        let mut machine = BrowserBackMachine::new(true);

        // Page reloaded while already on `__lumina_back`: adopt without duplicating.
        machine.adopt_initial_history_state(true);
        assert_eq!(machine.sync_targets(true, false), BrowserBackAction::None);

        // Back consumes and drops to root; then user presses browser Forward onto
        // the sentinel: re-marks armed without invoking dispatch_back.
        assert_eq!(machine.on_popstate(false), PopStateDirective::DispatchBack);
        assert_eq!(
            machine.on_dispatch_result(true, false, false),
            BrowserBackAction::None
        );
        assert_eq!(machine.on_popstate(true), PopStateDirective::Ignore);
        assert_eq!(machine.sync_targets(true, false), BrowserBackAction::None);
    }

    #[test]
    fn browser_back_machine_disabled_is_a_noop() {
        let mut machine = BrowserBackMachine::new(false);
        machine.adopt_initial_history_state(true);
        assert_eq!(machine.sync_targets(true, true), BrowserBackAction::None);
        assert_eq!(machine.on_popstate(false), PopStateDirective::Ignore);
        assert_eq!(
            machine.on_dispatch_result(false, false, false),
            BrowserBackAction::None
        );
    }
}
