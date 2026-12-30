//! Per-window ambient state stack for multi-window isolation.
//!
//! Single-window builds, tests, and headless runs use the thread's default
//! [`WindowAmbient`] automatically whenever no explicit scope is active. In
//! multi-window runs, the primary window uses that default ambient (preserving
//! compatibility with signals captured before `run()`), and each secondary
//! window owns an isolated `Rc<WindowAmbient>` pushed onto a stack via
//! [`enter_ambient`] for its build Effect, `component()` Effects, event
//! dispatch, and frame pipeline.
//!
//! Every field sits in its own `RefCell` / `OnceCell` / `Signal` so existing
//! re-entrant borrow patterns across subsystems remain conflict-free.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use lumina::{Computed, Signal, TextHitCache, TimerHandle};

use crate::layout::Viewport;
use crate::responsive::SizeClass;

/// Per-window ambient state owned by one OS window (or the thread default).
pub(crate) struct WindowAmbient {
    pub(crate) viewport: Signal<Viewport>,
    pub(crate) width_class: RefCell<Option<Computed<SizeClass>>>,
    pub(crate) safe_area_insets: Signal<lumina::api::SafeAreaInsets>,
    pub(crate) titlebar_clearance: Signal<f32>,
    pub(crate) timer: RefCell<Option<TimerHandle>>,

    pub(crate) text_hit_cache: RefCell<HashMap<String, TextHitCache>>,
    pub(crate) text_geometry_revisions: RefCell<HashMap<String, Signal<u64>>>,
    pub(crate) text_origin_revisions: RefCell<HashMap<String, Signal<u64>>>,

    pub(crate) measured_sizes: RefCell<HashMap<String, Signal<Viewport>>>,
    pub(crate) measured_slots: RefCell<HashMap<String, crate::SlotBoundsEntry>>,
    pub(crate) animating_size_keys: RefCell<HashSet<String>>,

    #[cfg(feature = "profiler")]
    pub(crate) build_phases: RefCell<Vec<(&'static str, std::time::Duration)>>,

    pub(crate) pending_commands: RefCell<Vec<lumina::StandardCommand>>,
    #[cfg(feature = "app-runner")]
    pub(crate) pending_actions: RefCell<Vec<crate::ActionId>>,
    pub(crate) post_build_callbacks: RefCell<Vec<crate::AnimSyncFn>>,

    pub(crate) components: RefCell<crate::component::ComponentRegistry>,
    pub(crate) redraw_requester: RefCell<Option<Rc<dyn Fn()>>>,

    pub(crate) scroll_containers: RefCell<crate::scroll_registry::ScrollContainerMap>,
    pub(crate) pending_shared_transition:
        RefCell<Option<crate::shared_transition::SharedTransition>>,

    pub(crate) caret_blink_tick: Signal<u32>,
    pub(crate) widget_keys: RefCell<crate::widgets::WidgetKeyState>,
    pub(crate) uncontrolled_caches: RefCell<crate::widgets::UncontrolledCaches>,
    #[cfg(feature = "overlays")]
    pub(crate) menu_caches: RefCell<crate::widgets::menu::MenuCaches>,
    pub(crate) rotatable_cache: RefCell<crate::widgets::rotatable::RotatableCache>,
    pub(crate) viewport_registry: RefCell<crate::widgets::viewport::ViewportRegistryState>,
    pub(crate) measured_lists: RefCell<crate::widgets::virtual_list::MeasuredListMap>,
    pub(crate) tree_last_expanded: RefCell<HashMap<String, HashSet<u64>>>,
    pub(crate) last_validation_message: RefCell<HashMap<String, (String, bool)>>,
    pub(crate) divider_drags: RefCell<crate::widgets::split_view::DividerDragMap>,
    #[cfg(feature = "toast")]
    pub(crate) shown_toast_host:
        RefCell<std::rc::Weak<RefCell<crate::widgets::toast_host::ToastHostState>>>,
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub(crate) active_window: RefCell<Option<std::sync::Weak<winit::window::Window>>>,
}

impl WindowAmbient {
    pub(crate) fn new() -> Self {
        Self {
            viewport: Signal::new(Viewport::FALLBACK),
            width_class: RefCell::new(None),
            safe_area_insets: Signal::new(lumina::api::SafeAreaInsets::ZERO),
            titlebar_clearance: Signal::new(0.0),
            timer: RefCell::new(None),

            text_hit_cache: RefCell::new(HashMap::new()),
            text_geometry_revisions: RefCell::new(HashMap::new()),
            text_origin_revisions: RefCell::new(HashMap::new()),

            measured_sizes: RefCell::new(HashMap::new()),
            measured_slots: RefCell::new(HashMap::new()),
            animating_size_keys: RefCell::new(HashSet::new()),

            #[cfg(feature = "profiler")]
            build_phases: RefCell::new(Vec::new()),

            pending_commands: RefCell::new(Vec::new()),
            #[cfg(feature = "app-runner")]
            pending_actions: RefCell::new(Vec::new()),
            post_build_callbacks: RefCell::new(Vec::new()),

            components: RefCell::new(crate::component::ComponentRegistry::default()),
            redraw_requester: RefCell::new(None),

            scroll_containers: RefCell::new(HashMap::new()),
            pending_shared_transition: RefCell::new(None),

            caret_blink_tick: Signal::new(0),
            widget_keys: RefCell::new(crate::widgets::WidgetKeyState::default()),
            uncontrolled_caches: RefCell::new(crate::widgets::UncontrolledCaches::default()),
            #[cfg(feature = "overlays")]
            menu_caches: RefCell::new(crate::widgets::menu::MenuCaches::default()),
            rotatable_cache: RefCell::new(HashMap::new()),
            viewport_registry: RefCell::new(
                crate::widgets::viewport::ViewportRegistryState::default(),
            ),
            measured_lists: RefCell::new(HashMap::new()),
            tree_last_expanded: RefCell::new(HashMap::new()),
            last_validation_message: RefCell::new(HashMap::new()),
            divider_drags: RefCell::new(HashMap::new()),
            #[cfg(feature = "toast")]
            shown_toast_host: RefCell::new(std::rc::Weak::new()),
            #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
            active_window: RefCell::new(None),
        }
    }

    /// Drops all live subscriptions, component effects, scroll registrations,
    /// and cached widget state owned by this window.
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub(crate) fn clear(&self) {
        // Move the registry out before dropping so component `on_cleanup`
        // callbacks cannot hit a `RefCell` borrow conflict on `self.components`.
        let components = std::mem::take(&mut *self.components.borrow_mut());
        drop(components);
        let width_class = self.width_class.borrow_mut().take();
        drop(width_class);
        *self.redraw_requester.borrow_mut() = None;
        self.scroll_containers.borrow_mut().clear();
        *self.pending_shared_transition.borrow_mut() = None;
        *self.timer.borrow_mut() = None;
        self.text_hit_cache.borrow_mut().clear();
        self.text_geometry_revisions.borrow_mut().clear();
        self.text_origin_revisions.borrow_mut().clear();
        self.measured_sizes.borrow_mut().clear();
        self.measured_slots.borrow_mut().clear();
        self.animating_size_keys.borrow_mut().clear();
        #[cfg(feature = "profiler")]
        self.build_phases.borrow_mut().clear();
        self.pending_commands.borrow_mut().clear();
        #[cfg(feature = "app-runner")]
        self.pending_actions.borrow_mut().clear();
        self.post_build_callbacks.borrow_mut().clear();
        self.widget_keys.borrow_mut().clear();
        self.uncontrolled_caches.borrow_mut().clear();
        #[cfg(feature = "overlays")]
        self.menu_caches.borrow_mut().clear();
        self.rotatable_cache.borrow_mut().clear();
        self.viewport_registry.borrow_mut().clear();
        self.measured_lists.borrow_mut().clear();
        self.tree_last_expanded.borrow_mut().clear();
        self.last_validation_message.borrow_mut().clear();
        self.divider_drags.borrow_mut().clear();
        #[cfg(feature = "toast")]
        {
            *self.shown_toast_host.borrow_mut() = std::rc::Weak::new();
        }
        #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
        {
            *self.active_window.borrow_mut() = None;
        }
    }
}

thread_local! {
    static DEFAULT_AMBIENT: OnceCell<Rc<WindowAmbient>> = const { OnceCell::new() };
    static AMBIENT_STACK: RefCell<Vec<Rc<WindowAmbient>>> = const { RefCell::new(Vec::new()) };
}

/// Returns the thread's default ambient (used by single-window primary, tests,
/// and headless runs).
#[cfg(feature = "app-runner")]
pub(crate) fn default_ambient() -> Rc<WindowAmbient> {
    DEFAULT_AMBIENT.with(|cell| Rc::clone(cell.get_or_init(|| Rc::new(WindowAmbient::new()))))
}

/// Returns the active window's ambient, or the thread default when no window
/// scope is pushed.
pub(crate) fn current_ambient() -> Rc<WindowAmbient> {
    AMBIENT_STACK.with(|stack| {
        if let Some(top) = stack.borrow().last() {
            return Rc::clone(top);
        }
        DEFAULT_AMBIENT.with(|cell| Rc::clone(cell.get_or_init(|| Rc::new(WindowAmbient::new()))))
    })
}

/// Runs `f` with a reference to the active [`WindowAmbient`].
///
/// Clones the `Rc` before invoking `f` so `AMBIENT_STACK` is never borrowed
/// across `f` — allowing re-entrant signal writes inside `f` to push another
/// window's ambient without borrow conflicts.
#[inline]
pub(crate) fn with_ambient<R>(f: impl FnOnce(&WindowAmbient) -> R) -> R {
    let ambient = current_ambient();
    f(&ambient)
}

/// Runs `f` with a reference to the active [`WindowAmbient`] if thread-local
/// storage is still alive and an ambient has been initialized.
///
/// Used by `Drop` implementations (such as RAII scope guards) so teardown
/// during thread-local destruction never panics with `AccessError` or
/// lazily re-initializes `DEFAULT_AMBIENT`.
#[inline]
pub(crate) fn try_with_ambient<R>(f: impl FnOnce(&WindowAmbient) -> R) -> Option<R> {
    let ambient = AMBIENT_STACK
        .try_with(|stack| stack.borrow().last().cloned())
        .ok()
        .flatten()
        .or_else(|| {
            DEFAULT_AMBIENT
                .try_with(|cell| cell.get().cloned())
                .ok()
                .flatten()
        })?;
    Some(f(&ambient))
}

/// RAII guard that pops the active window ambient on drop.
pub(crate) struct WindowAmbientGuard {
    _priv: (),
}

impl Drop for WindowAmbientGuard {
    fn drop(&mut self) {
        let _ = AMBIENT_STACK.try_with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

/// Pushes `ambient` as the active window scope until the returned guard drops.
pub(crate) fn enter_ambient(ambient: &Rc<WindowAmbient>) -> WindowAmbientGuard {
    AMBIENT_STACK.with(|stack| {
        stack.borrow_mut().push(Rc::clone(ambient));
    });
    WindowAmbientGuard { _priv: () }
}
