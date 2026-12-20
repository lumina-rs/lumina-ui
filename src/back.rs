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
//! back button today, browser popstate and Android back when those land —
//! go through [`dispatch_back`] whole.

use std::rc::Rc;

use lumina::ViewTree;

/// Tree-resident registration for one back-request scope.
///
/// Attach to a view via [`View::user_data`](lumina::View::user_data); while
/// that view is in the tree, the handler participates in [`dispatch_back`]
/// (innermost registration first). The handler returns whether it consumed
/// the request — return `false` when there is nothing to pop or close, so
/// the request propagates to the enclosing scope.
pub struct BackHandlerRegistration {
    handler: Rc<dyn Fn() -> bool>,
}

impl BackHandlerRegistration {
    /// Wraps a back handler. The handler runs when a back request reaches
    /// this scope; it returns whether it consumed the request.
    pub fn new(handler: impl Fn() -> bool + 'static) -> Self {
        Self {
            handler: Rc::new(handler),
        }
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
}
