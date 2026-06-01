//! [`NavigationStack`]: renders the top of a [`NavPath`] as the live screen.

use std::rc::Rc;

use lumina::layout::OverlayTransition;
use lumina::{Role, Signal, View};

use super::path::{NavPath, PopAttempt};
use super::scope::EntryScope;
use crate::component;

/// How a screen change animates.
///
/// Animated transitions (`SlidePush`, `Custom`) need the lumina
/// `ScreenTransition` primitive, which is not yet available; until it lands
/// **every variant renders as an instant swap**. The variants exist so app and
/// generated code can target the final API surface now and gain animation for
/// free when the engine primitive arrives.
#[derive(Clone)]
pub enum NavTransition {
    /// Incoming slides in from the trailing edge while the outgoing screen
    /// parallaxes out beneath it. Renders instant until the primitive lands.
    SlidePush,
    /// Cross-fade between screens. Renders instant until the primitive lands.
    Fade,
    /// Instant swap — fully realized today.
    None,
    /// App-defined per-role curves. Renders instant until the primitive lands.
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
}

/// Per-role away-state curves for [`NavTransition::Custom`].
///
/// Mirrors the lumina `ScreenTransitionStyle::Custom` payload (each role's
/// away-state is an [`OverlayTransition`]) so the two compose directly once the
/// engine primitive lands.
#[derive(Clone)]
pub struct NavTransitionSpec {
    /// The incoming screen's away-state at progress 0.
    pub incoming: OverlayTransition,
    /// The outgoing screen's away-state at progress 0.
    pub outgoing: OverlayTransition,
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

    /// Renders the current top screen.
    pub fn build(self) -> View {
        // Install the pop guard so every NavPath pop source is gated by it.
        self.path
            .set_pop_guard(self.block_pop.clone(), self.on_pop_blocked.clone());

        let Some(destination) = self.destination.clone() else {
            tracing::warn!("NavigationStack::build() called without .destination() — nothing to render");
            return empty_screen();
        };

        let Some(top) = self.path.top_entry() else {
            // Degenerate empty path (only reachable via NavPath::from(vec![])).
            return empty_screen();
        };

        self.commit_navigation(&top);

        let label = self
            .screen_label
            .as_ref()
            .map(|f| f(&top.route))
            .unwrap_or_default();

        // Each screen is wrapped in a component keyed to the *entry id*, so
        // widget keys are scoped per entry: a text field on screen A and one on
        // screen B never collide, and returning to A restores A's interaction
        // state. The screen container is the focus + announcement target.
        let scope = self.path.scope_for(top.id);
        let route = top.route.clone();
        let container_key = entry_key(top.id);

        let mut screen = component(container_key, move || destination(&route, &scope))
            .role(Role::Navigation)
            .focusable(true);
        if !label.is_empty() {
            screen = screen.label(label);
        }
        screen
    }

    /// Detects a top-entry change and fires lifecycle hooks + focus-on-navigate
    /// exactly once per committed navigation.
    fn commit_navigation(&self, top: &super::path::NavEntry<R>) {
        let previous = self.path.committed_top();
        let changed = previous.as_ref().map(|p| p.id) != Some(top.id);
        if !changed {
            return;
        }

        // Record the commit *before* firing callbacks: if a hook triggers a
        // rebuild, the unchanged id stops it from re-firing (no loops).
        self.path.set_committed_top(Some(top.clone()));

        // Transition is computed for observability; it renders as an instant
        // swap until the lumina ScreenTransition primitive lands.
        let transition = match (&previous, &self.transition_for) {
            (Some(prev), Some(pick)) => pick(&prev.route, &top.route),
            _ => self.transition.clone(),
        };
        tracing::trace!(
            transition = transition.kind(),
            "nav commit (rendered as instant swap — ScreenTransition primitive pending)"
        );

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
}
