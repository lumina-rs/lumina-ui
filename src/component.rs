//! Component primitive — isolated rebuild scope for subtrees.
//!
//! A [`component`] wraps a build closure in its own reactive [`Effect`].
//! When signals read inside the closure change, only the component's
//! subtree rebuilds: the app runner consumes the stashed `View` and
//! patches it into the `ViewTree` via `ViewTree::patch_subtree`. The
//! parent build closure does not re-run.
//!
//! This is the lumina-ui half of the "granular rebuild" design laid out
//! in lumina's `docs/implementation_plans/AUTOMATIC_SCENE_CACHING_AND_GRANULAR_REBUILD_PLAN.md`.
//!
//! # Tracking isolation
//!
//! The component's `Effect` is created inside the parent's build (which
//! itself runs under the parent's `Effect`). Lumina's effect runtime
//! saves and restores `CURRENT_EFFECT` across nested `Effect::new` calls,
//! so signals read by `build_fn` register on the inner effect only —
//! parent-level signals never see them, and component signal changes
//! never trigger parent rebuilds.
//!
//! # Lifecycle
//!
//! - **Parent rebuild** replaces a component's `ComponentState` in the
//!   registry, which drops the old `Effect` and all its signal
//!   subscriptions. A fresh `Effect` runs `build_fn` once synchronously
//!   and stashes the initial `View` for the parent build to consume.
//! - **Component signal change** fires the active `Effect`, which runs
//!   `build_fn`, stashes the new `View`, flips the dirty bit, and wakes
//!   the event loop. The frame loop drains dirty components on the next
//!   tick.
//! - **Stale component** (key absent from new tree after `set_root`) is
//!   evicted by `sync_with_tree`, dropping its `Effect`.
//!
//! # Widget key scoping
//!
//! Stateful widgets (`text_input`, `text_area`, `slider`, `number_input`)
//! use a positional counter to assign default keys. `component` pushes
//! a per-component scope around every `build_fn` invocation (via the
//! RAII guard in `crate::widgets::enter_component_scope`), so a slider
//! inside component `"form"` becomes `form::slider-0` and is stable
//! across both full rebuilds and partial rebuilds triggered by the
//! component's own Effect. Widgets outside any component keep their
//! historical `slider-0`-style keys.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use lumina::{Effect, LayoutError, Owner, View, ViewTree, create_root};

use crate::state_store::StateStore;

thread_local! {
    static SUPPRESS_REDRAW: Cell<bool> = const { Cell::new(false) };
    static ACTIVE_COMPONENT_STORES: RefCell<Vec<StateStore>> = const { RefCell::new(Vec::new()) };
}

struct ComponentStoreGuard;

impl Drop for ComponentStoreGuard {
    fn drop(&mut self) {
        ACTIVE_COMPONENT_STORES.with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

fn enter_component_store(store: StateStore) -> ComponentStoreGuard {
    ACTIVE_COMPONENT_STORES.with(|stack| {
        stack.borrow_mut().push(store);
    });
    ComponentStoreGuard
}

/// Returns the persistent [`StateStore`] bound to the currently building
/// [`component`].
///
/// The returned store survives both partial component rebuilds and full parent
/// rebuilds as long as the component key remains mounted in the `ViewTree`, and
/// is evicted automatically when [`sync_components`] removes the component.
///
/// When called outside any `component` build closure, returns a fresh detached
/// `StateStore::new()` (never panics).
pub fn component_state() -> StateStore {
    ACTIVE_COMPONENT_STORES.with(|stack| {
        stack
            .borrow()
            .last()
            .cloned()
            .unwrap_or_else(StateStore::new)
    })
}

/// Installs the callback the component system calls when a component
/// becomes dirty outside of the normal build cycle.
///
/// The app runner registers this during startup so component effects
/// can wake the event loop via `window.request_redraw()`.
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
pub(crate) fn set_redraw_requester(f: Rc<dyn Fn()>) {
    crate::window_scope::with_ambient(|ambient| {
        *ambient.redraw_requester.borrow_mut() = Some(f);
    });
}

pub(crate) fn request_redraw() {
    if SUPPRESS_REDRAW.with(Cell::get) {
        return;
    }
    let requester =
        crate::window_scope::with_ambient(|ambient| ambient.redraw_requester.borrow().clone());
    if let Some(f) = requester {
        f();
    }
}

/// Runs `f` without forwarding component dirty notifications to the window
/// redraw requester.
///
/// Used when the runner triggers a scoped component update (such as a caret
/// blink tick) inside `render_frame` right before `process_partial_updates`,
/// where the dirty subtree will be patched and painted on this exact frame
/// rather than needing an extra redraw.
#[cfg(feature = "app-runner")]
pub(crate) fn without_redraw_request<R>(f: impl FnOnce() -> R) -> R {
    struct Guard(bool);
    impl Drop for Guard {
        fn drop(&mut self) {
            SUPPRESS_REDRAW.with(|flag| flag.set(self.0));
        }
    }
    let prev = SUPPRESS_REDRAW.with(|flag| flag.replace(true));
    let _guard = Guard(prev);
    f()
}

/// Per-component state held in the thread-local registry.
struct ComponentState {
    /// Detached ownership scope for this component's effect, child effects,
    /// and `on_cleanup` callbacks. Dropped on parent rebuild or unmount.
    _owner: Owner,
    /// The active reactive effect tracking this component's signal
    /// dependencies. Dropped and recreated on each parent rebuild.
    _effect: Effect,
    /// The most recently built view, awaiting consumption by
    /// [`component`] (initial build / parent rebuild) or by the frame
    /// loop (signal-driven partial update).
    pending_view: Rc<RefCell<Option<View>>>,
    /// Flipped to `true` by the effect whenever it fires outside the
    /// initial run. Drained by the app runner to drive `patch_subtree`.
    dirty: Rc<Cell<bool>>,
    /// Set once the component has been observed in the `ViewTree`.
    /// Dirty flags from un-installed components do not trigger
    /// partial updates — they would fail with `KeyNotFound` — so the
    /// pending view is kept and picked up on the first frame after
    /// installation instead.
    installed: Cell<bool>,
    /// True once the component was observed inside an overlay tree rather than
    /// the main tree, so [`sync_overlay_components`] can evict it when its
    /// overlay unmounts without disturbing main-tree pending components.
    #[cfg(any(
        feature = "app-runner",
        feature = "test-harness",
        all(test, feature = "overlays")
    ))]
    in_overlay: Cell<bool>,
}

#[derive(Default)]
pub(crate) struct ComponentRegistry {
    components: HashMap<Cow<'static, str>, ComponentState>,
    /// Persistent state stores keyed by component key. Stored separately from
    /// `components` so parent rebuilds reuse the same `StateStore` across
    /// effect recreations, while `sync_with_tree` evicts stores whose
    /// component key disappeared from the tree.
    stores: HashMap<Cow<'static, str>, StateStore>,
}

impl ComponentRegistry {
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub(crate) fn clear(&mut self) {
        self.components.clear();
        self.stores.clear();
    }
}

/// Creates (or refreshes) a component with isolated rebuild scope.
///
/// The `build_fn` closure runs inside its own [`Effect`]. Signals read
/// by `build_fn` are tracked only by that effect, so changes trigger a
/// targeted subtree update (via `ViewTree::patch_subtree`) rather than
/// a full parent rebuild.
///
/// `key` must be unique among all live components. It provides stable
/// identity for scene caching, layout reuse, interaction state
/// transfer, and subtree patching.
///
/// If `build_fn` returns a `View` with an explicit key, that key is
/// overwritten with the component key — the component key must occupy
/// the root `View` slot for `patch_subtree` to find it.
///
/// # Example
///
/// ```ignore
/// use lumina::Signal;
/// use lumina_ui::{component, prelude::*};
///
/// let count = Signal::new(0_i32);
/// let ui = vstack([
///     component("counter", {
///         let count = count.clone();
///         move || label(&format!("count: {}", count.get())).build()
///     }),
///     button("increment")
///         .build()
///         .on_click({
///             let count = count.clone();
///             move |_| { count.set(count.get() + 1); EventResult::Consume }
///         }),
/// ])
/// .build();
/// ```
pub fn component<K, F>(key: K, build_fn: F) -> View
where
    K: Into<Cow<'static, str>>,
    F: Fn() -> View + 'static,
{
    let key: Cow<'static, str> = key.into();
    let pending_view: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));
    let dirty: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let store = crate::window_scope::with_ambient(|ambient| {
        ambient
            .components
            .borrow_mut()
            .stores
            .entry(key.clone())
            .or_default()
            .clone()
    });
    let inherited_ambient = Rc::downgrade(&crate::window_scope::current_ambient());

    // Construct the component's effect. `Effect::new` runs the callback
    // once synchronously under the new effect's tracking scope, which
    // lumina isolates from the parent effect by saving and restoring
    // `CURRENT_EFFECT`. The first run populates `pending_view`; later
    // runs repopulate it and flip the dirty bit.
    //
    // `build_fn` runs inside a widget-key scope guard so stateful
    // widgets created within the component get keys prefixed with the
    // component's key (e.g. `form::slider-0`). The scope's counter
    // resets to 0 on every entry, giving identical keys for full and
    // partial rebuild paths and isolating the component from the
    // parent's widget count. The guard is dropped on closure exit,
    // including in the panic case.
    let (effect, owner) = {
        let pending_view = pending_view.clone();
        let dirty = dirty.clone();
        let scope_key = key.clone();
        let inherited_control_size = crate::theme::current_control_size();
        let inherited_theme_scope = crate::theme::current_scoped_theme();
        let inherited_direction = crate::current_direction();
        #[cfg(feature = "i18n")]
        let inherited_locale = crate::i18n::current_scoped_locale();
        #[cfg(feature = "i18n")]
        let inherited_catalog = crate::i18n::current_scoped_catalog();
        let first_run = Cell::new(true);
        create_root(move || {
            Effect::new(move || {
                let Some(ambient) = inherited_ambient.upgrade() else {
                    return;
                };
                let _window_ambient = crate::window_scope::enter_ambient(&ambient);
                let view = {
                    let _scope = crate::widgets::enter_component_scope(scope_key.clone());
                    let _store = enter_component_store(store.clone());
                    let _control_size = crate::theme::enter_control_size(inherited_control_size);
                    let _theme_scope = inherited_theme_scope
                        .as_ref()
                        .map(|t| crate::theme::enter_theme_scope(Rc::clone(t)));
                    let _direction = crate::enter_direction_scope(inherited_direction);
                    #[cfg(feature = "i18n")]
                    let _locale = inherited_locale
                        .as_ref()
                        .map(|l| crate::i18n::enter_locale_scope(l.clone()));
                    #[cfg(feature = "i18n")]
                    let _catalog = inherited_catalog
                        .as_ref()
                        .map(|c| crate::i18n::enter_catalog_scope(std::sync::Arc::clone(c)));
                    build_fn()
                };
                // Apply the component key so partial-update Views carry the
                // same key that `component()` applies on the initial return.
                // Without this, a build_fn that sets its own key on the root
                // view (e.g. `.key("canvas-viewport")`) would shadow the
                // component key after the first `patch_subtree`, making the
                // component key vanish from `key_to_id` and causing
                // KeyNotFound on subsequent patches.
                let view = view.key(scope_key.clone());
                *pending_view.borrow_mut() = Some(view);
                if first_run.get() {
                    first_run.set(false);
                } else {
                    dirty.set(true);
                    request_redraw();
                }
            })
        })
    };

    // Install in the registry, replacing any prior state for this key.
    // Dropping the prior `ComponentState` disposes its `Owner` (and `Effect`),
    // releasing all subscriptions, child effects, and `on_cleanup` callbacks.
    crate::window_scope::with_ambient(|ambient| {
        ambient.components.borrow_mut().components.insert(
            key.clone(),
            ComponentState {
                _owner: owner,
                _effect: effect,
                pending_view: pending_view.clone(),
                dirty: dirty.clone(),
                installed: Cell::new(false),
                #[cfg(any(
                    feature = "app-runner",
                    feature = "test-harness",
                    all(test, feature = "overlays")
                ))]
                in_overlay: Cell::new(false),
            },
        );
    });

    // Take the initial view stashed by the effect's synchronous first
    // run. `build_fn` must return synchronously for this to succeed —
    // it is a `Fn() -> View`, so this invariant is enforced by the
    // type system.
    #[allow(clippy::expect_used)]
    let view = pending_view
        .borrow_mut()
        .take()
        .expect("Effect::new must run build_fn synchronously");

    // Ensure the component's stable key occupies the root slot so that
    // `patch_subtree(key, ...)` can find it later.
    view.key(key)
}

/// Returns `true` if `view` is the root node of a registered [`component`].
///
/// Used by wrapper widgets, layout containers, overlays, and [`crate::app_root`]
/// to avoid attaching styles or keys directly to a component node whose next
/// `patch_subtree` would strip or lose them.
pub(crate) fn is_registered(view: &View) -> bool {
    let Some(key) = view.get_key() else {
        return false;
    };
    crate::window_scope::with_ambient(|ambient| {
        ambient.components.borrow().components.contains_key(key)
    })
}

/// Drains the keys of installed, dirty components.
///
/// Called once per frame by the app runner, before `apply_pending_view`,
/// to process partial component updates. The returned keys should be
/// paired with [`take_pending_view`] and patched into the tree.
pub(crate) fn take_dirty() -> Vec<Cow<'static, str>> {
    crate::window_scope::with_ambient(|ambient| {
        let reg = ambient.components.borrow();
        let mut out = Vec::new();
        for (k, s) in reg.components.iter() {
            if s.installed.get() && s.dirty.get() {
                s.dirty.set(false);
                out.push(k.clone());
            }
        }
        out
    })
}

/// Takes the most recently stashed pending view for a component, if any.
pub(crate) fn take_pending_view(key: &str) -> Option<View> {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .components
            .borrow()
            .components
            .get(key)
            .and_then(|s| s.pending_view.borrow_mut().take())
    })
}

/// Synchronises the registry with the current `ViewTree` after a full
/// rebuild: marks present components as installed, and evicts any whose
/// keys no longer appear in the tree.
///
/// `present` is invoked for each registered component's key and returns
/// `true` if the key exists in the tree. Dropped components drop their
/// `Effect`, releasing all signal subscriptions.
pub(crate) fn sync_with_tree<P: Fn(&str) -> bool>(present: P) {
    crate::window_scope::with_ambient(|ambient| {
        let mut reg_guard = ambient.components.borrow_mut();
        let reg = &mut *reg_guard;
        reg.components.retain(|k, s| {
            if present(k.as_ref()) {
                s.installed.set(true);
                true
            } else {
                false
            }
        });
        reg.stores.retain(|k, _| reg.components.contains_key(k));
    });
    crate::scroll_registry::sync_with_tree(&present);
}

fn tree_or_overlay_has_key(tree: &ViewTree, key: &str) -> bool {
    if tree.id_for_key(key).is_some() {
        return true;
    }
    overlay_has_key(tree, key)
}

fn overlay_has_key(tree: &ViewTree, key: &str) -> bool {
    tree.overlays()
        .any(|o| tree_or_overlay_has_key(&o.tree, key))
}

fn patch_tree_or_overlay(
    tree: &mut ViewTree,
    key: &str,
    new_view: View,
) -> Result<(), LayoutError> {
    if tree.id_for_key(key).is_some() {
        return tree.patch_subtree(key, new_view).map(|_| ());
    }
    let overlay_keys: Vec<String> = tree.overlays().map(|o| o.key.clone()).collect();
    for ov_key in overlay_keys {
        if let Some(ov_tree) = tree.overlay_mut(&ov_key)
            && tree_or_overlay_has_key(ov_tree, key)
        {
            return patch_tree_or_overlay(ov_tree, key, new_view);
        }
    }
    tree.patch_subtree(key, new_view).map(|_| ())
}

/// Drains all pending partial component updates and applies them to `tree`
/// (including active overlay trees).
///
/// This is the public form of the partial-update half of the frame loop.
/// `AppRunner` calls this every frame just before the rebuild check; user
/// code wiring its own event loop (or driving the framework headlessly,
/// e.g. for benchmarks or tests) needs to call it explicitly to enable
/// component-driven partial updates.
///
/// For each installed component whose effect has fired since the last
/// drain, the stashed `View` is taken and patched into `tree` via
/// [`ViewTree::patch_subtree`]. Components whose pending view is missing
/// (because the build is still in flight) are skipped silently — they'll
/// be picked up on a subsequent call.
///
/// `on_failure` is invoked once for every component whose `patch_subtree`
/// returned an error (typically `KeyNotFound` if the registry is out of
/// sync with the tree). Pass a no-op closure to ignore failures or an
/// `eprintln!`-style closure to log them — see the `AppRunner` frame
/// loop for the standard logging form. The function never panics on a
/// failed patch; it is intended to be called many times per second.
///
/// Returns the number of components successfully patched.
///
/// # Example
///
/// ```ignore
/// // Inside a custom event loop:
/// loop {
///     // ... handle input, advance signals ...
///     lumina_ui::component::process_partial_updates(
///         &mut tree,
///         |key, err| eprintln!("patch_subtree({key}) failed: {err}"),
///     );
///     renderer.layout_view_tree(&mut tree, w, h, dt)?;
///     // ... render ...
/// }
/// ```
pub fn process_partial_updates<F>(tree: &mut ViewTree, mut on_failure: F) -> usize
where
    F: FnMut(&str, &LayoutError),
{
    const MAX_PATCH_PASSES: usize = 8;
    let mut total_patched = 0;
    for _ in 0..MAX_PATCH_PASSES {
        let dirty = take_dirty();
        if dirty.is_empty() {
            break;
        }
        let mut pass_patched = 0;
        for key in &dirty {
            let Some(new_view) = take_pending_view(key.as_ref()) else {
                continue;
            };
            match patch_tree_or_overlay(tree, key.as_ref(), new_view) {
                Ok(_) => pass_patched += 1,
                Err(e) => on_failure(key.as_ref(), &e),
            }
        }
        if pass_patched == 0 {
            break;
        }
        // Re-sync installed flags for nested components created during a
        // parent component's patch_subtree (e.g. NavigationStack screen
        // entries inside a component-wrapped Live Preview), and evict any
        // nested components removed by the patch. Any newly installed child
        // whose Effect already fired in the same turn drains on the next pass.
        sync_components(tree);
        total_patched += pass_patched;
    }
    total_patched
}

/// Synchronises the component registry with `tree`'s current keys (main tree
/// and active overlay trees).
///
/// Marks every still-present component as `installed` (so its dirty
/// events become actionable on the next [`process_partial_updates`])
/// and drops every component whose key is absent — releasing its
/// effect, all of its signal subscriptions, and the closure capture
/// that owns its build function.
///
/// This is the public form of the post-`set_root` registry sync that
/// `AppRunner::apply_pending_view` performs. Call it once per
/// [`ViewTree::set_root`] (and once after the initial [`ViewTree::new`])
/// when driving the framework outside the standard runner. Without it,
/// signal-driven partial updates from `component()` callsites are gated
/// off (the `installed` flag stays false), and the partial-update
/// queue silently no-ops.
pub fn sync_components(tree: &ViewTree) {
    sync_with_tree(|k| tree_or_overlay_has_key(tree, k));
}

/// Synchronises components mounted inside overlay trees after overlay layout.
///
/// Marks newly mounted overlay components as installed so their reactive
/// effects can drive partial updates into kept overlay trees (e.g.
/// `virtual_list` and `scroll_view` inside a cached modal), and evicts
/// previously-overlay components once their overlay unmounts, without touching
/// main-tree components awaiting `set_root`.
#[cfg(any(
    feature = "app-runner",
    feature = "test-harness",
    all(test, feature = "overlays")
))]
pub(crate) fn sync_overlay_components(tree: &ViewTree) {
    crate::window_scope::with_ambient(|ambient| {
        let mut reg_guard = ambient.components.borrow_mut();
        let reg = &mut *reg_guard;
        reg.components.retain(|k, s| {
            if overlay_has_key(tree, k.as_ref()) {
                s.installed.set(true);
                s.in_overlay.set(true);
                true
            } else {
                !s.in_overlay.get()
            }
        });
        reg.stores.retain(|k, _| reg.components.contains_key(k));
    });
    crate::scroll_registry::sync_overlay_with_tree(|k| overlay_has_key(tree, k));
}

/// Returns the number of live components. Test-only.
#[cfg(test)]
pub(crate) fn live_count() -> usize {
    crate::window_scope::with_ambient(|ambient| ambient.components.borrow().components.len())
}

/// Returns the number of live per-component state stores. Test-only.
#[cfg(test)]
pub(crate) fn live_store_count() -> usize {
    crate::window_scope::with_ambient(|ambient| ambient.components.borrow().stores.len())
}

/// Clears the registry. Test-only — thread-locals are per-thread but
/// serial tests reuse the same thread.
#[cfg(test)]
pub(crate) fn clear_for_test() {
    crate::window_scope::with_ambient(|ambient| {
        let mut reg = ambient.components.borrow_mut();
        reg.components.clear();
        reg.stores.clear();
        *ambient.redraw_requester.borrow_mut() = None;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::Signal;

    /// Runs `f` with the registry cleared beforehand. Prevents cross-test
    /// pollution because the registry is a thread-local.
    fn with_clean_registry<F: FnOnce()>(f: F) {
        clear_for_test();
        f();
        clear_for_test();
    }

    #[test]
    fn component_returns_view_with_key_attached() {
        with_clean_registry(|| {
            let view = component("widget", View::new);
            assert_eq!(view.get_key(), Some("widget"));
            assert_eq!(live_count(), 1);
        });
    }

    #[test]
    fn component_key_overrides_inner_key() {
        with_clean_registry(|| {
            let view = component("outer", || View::new().key("inner"));
            assert_eq!(view.get_key(), Some("outer"));
        });
    }

    #[test]
    fn first_build_does_not_mark_dirty() {
        with_clean_registry(|| {
            let sig = Signal::new(0_i32);
            let _view = component("a", {
                let sig = sig.clone();
                move || {
                    let _ = sig.get();
                    View::new()
                }
            });
            // Fresh component: nothing dirty, nothing to drain.
            assert!(take_dirty().is_empty());
        });
    }

    #[test]
    fn signal_change_marks_dirty_when_installed() {
        with_clean_registry(|| {
            let sig = Signal::new(0_i32);
            let _view = component("a", {
                let sig = sig.clone();
                move || {
                    let _ = sig.get();
                    View::new()
                }
            });

            // Simulate installation by the app runner.
            sync_with_tree(|k| k == "a");

            sig.set(1);
            let dirty = take_dirty();
            assert_eq!(dirty.len(), 1);
            assert_eq!(dirty[0].as_ref(), "a");

            // The effect's second run stashed a fresh view; the frame
            // loop would consume it here.
            let pending = take_pending_view("a");
            assert!(pending.is_some());
        });
    }

    #[test]
    fn dirty_is_ignored_until_installed() {
        with_clean_registry(|| {
            let sig = Signal::new(0_i32);
            let _view = component("a", {
                let sig = sig.clone();
                move || {
                    let _ = sig.get();
                    View::new()
                }
            });

            // Not yet installed. Firing the signal should NOT surface
            // via take_dirty (patch_subtree would fail with KeyNotFound).
            sig.set(1);
            assert!(take_dirty().is_empty());

            // Pending view is still waiting for the installation pass.
            // Once installed, the next drain picks it up.
            sync_with_tree(|k| k == "a");
            sig.set(2);
            let dirty = take_dirty();
            assert_eq!(dirty.len(), 1);
        });
    }

    #[test]
    fn independent_components_rebuild_independently() {
        with_clean_registry(|| {
            let sig_a = Signal::new(0_i32);
            let sig_b = Signal::new(0_i32);
            let runs_a = Rc::new(Cell::new(0));
            let runs_b = Rc::new(Cell::new(0));

            let _va = component("a", {
                let sig = sig_a.clone();
                let runs = runs_a.clone();
                move || {
                    let _ = sig.get();
                    runs.set(runs.get() + 1);
                    View::new()
                }
            });
            let _vb = component("b", {
                let sig = sig_b.clone();
                let runs = runs_b.clone();
                move || {
                    let _ = sig.get();
                    runs.set(runs.get() + 1);
                    View::new()
                }
            });

            // Both effects ran once during creation.
            assert_eq!(runs_a.get(), 1);
            assert_eq!(runs_b.get(), 1);

            sync_with_tree(|k| k == "a" || k == "b");

            // Fire A's signal. Only A's build function should re-run.
            sig_a.set(1);
            assert_eq!(runs_a.get(), 2);
            assert_eq!(runs_b.get(), 1);

            // Fire B's signal. Only B should re-run.
            sig_b.set(1);
            assert_eq!(runs_a.get(), 2);
            assert_eq!(runs_b.get(), 2);
        });
    }

    #[test]
    fn sync_with_tree_evicts_stale_components() {
        with_clean_registry(|| {
            let _v1 = component("gone", View::new);
            let _v2 = component("stays", View::new);
            assert_eq!(live_count(), 2);

            sync_with_tree(|k| k == "stays");
            assert_eq!(live_count(), 1);
        });
    }

    #[test]
    fn evicted_component_effect_stops_firing() {
        with_clean_registry(|| {
            let sig = Signal::new(0_i32);
            let runs = Rc::new(Cell::new(0));
            let _v = component("a", {
                let sig = sig.clone();
                let runs = runs.clone();
                move || {
                    let _ = sig.get();
                    runs.set(runs.get() + 1);
                    View::new()
                }
            });

            // Evict.
            sync_with_tree(|_| false);
            assert_eq!(runs.get(), 1);

            // After eviction, the effect is dropped — firing the signal
            // should not re-run build_fn.
            sig.set(1);
            assert_eq!(runs.get(), 1);
        });
    }

    #[test]
    fn re_registering_same_key_drops_prior_effect() {
        with_clean_registry(|| {
            let sig = Signal::new(0_i32);
            let runs_first = Rc::new(Cell::new(0));
            let runs_second = Rc::new(Cell::new(0));

            // First registration.
            let _v1 = component("k", {
                let sig = sig.clone();
                let runs = runs_first.clone();
                move || {
                    let _ = sig.get();
                    runs.set(runs.get() + 1);
                    View::new()
                }
            });
            assert_eq!(runs_first.get(), 1);

            // Second registration with the same key — simulates a
            // parent rebuild re-running the build closure.
            let _v2 = component("k", {
                let sig = sig.clone();
                let runs = runs_second.clone();
                move || {
                    let _ = sig.get();
                    runs.set(runs.get() + 1);
                    View::new()
                }
            });
            assert_eq!(runs_second.get(), 1);
            // Only one live component for the key.
            assert_eq!(live_count(), 1);

            // Firing the signal only runs the second build closure;
            // the first effect was dropped when its state was replaced.
            sig.set(1);
            assert_eq!(runs_first.get(), 1);
            assert_eq!(runs_second.get(), 2);
        });
    }

    #[test]
    fn widget_keys_inside_component_are_stable_across_partial_rebuild() {
        // A stateful widget (here: anything calling generate_widget_key)
        // inside a component must produce the same key on full and
        // partial rebuilds. This is the invariant `enter_component_scope`
        // is designed to guarantee — without it, interaction state
        // (hover, focus, animation springs) would be lost on every
        // partial update.
        use crate::widgets::{enter_component_scope, generate_widget_key, reset_widget_keys};

        with_clean_registry(|| {
            reset_widget_keys();

            // Simulate a full rebuild building the component synchronously.
            // The parent has already produced some widgets, so the root
            // counter is non-zero when the component opens its scope.
            let _parent_widget_1 = generate_widget_key("button"); // button-0
            let _parent_widget_2 = generate_widget_key("button"); // button-1

            let key_during_full_build = {
                let _scope = enter_component_scope(Cow::Borrowed("form"));
                generate_widget_key("slider")
            };
            assert_eq!(key_during_full_build, "form::slider-0");

            // Parent continues — its counter is unaffected by the scope.
            let _parent_widget_3 = generate_widget_key("button"); // button-2

            // Later, the component's Effect fires and rebuilds the
            // subtree on its own (not inside a parent rebuild). The
            // root counter could be anywhere; the scope still starts
            // at 0 and produces the same widget key.
            let key_during_partial_rebuild = {
                let _scope = enter_component_scope(Cow::Borrowed("form"));
                generate_widget_key("slider")
            };

            assert_eq!(key_during_full_build, key_during_partial_rebuild);
        });
    }

    #[test]
    fn component_effect_applies_widget_key_scope() {
        // Verify the integration: calling `component()` actually pushes
        // the scope for its build_fn. We record a widget key generated
        // inside the component and a widget key generated outside.
        use crate::widgets::{generate_widget_key, reset_widget_keys};

        with_clean_registry(|| {
            reset_widget_keys();

            let inside_key = Rc::new(RefCell::new(String::new()));

            let _view = component("cmp", {
                let inside_key = inside_key.clone();
                move || {
                    *inside_key.borrow_mut() = generate_widget_key("slider");
                    View::new()
                }
            });

            // Inside the component scope → prefixed.
            assert_eq!(&*inside_key.borrow(), "cmp::slider-0");

            // Outside the component, the root counter is still at 0
            // because the scope had its own counter.
            assert_eq!(generate_widget_key("button"), "button-0");
        });
    }

    #[test]
    fn end_to_end_patch_subtree_flow() {
        // Mimics what the app runner does: build a tree containing a
        // component, install it via set_root, mark installed, fire the
        // component's signal, and verify take_dirty + take_pending_view
        // + patch_subtree produces a tree with the updated content at
        // the same stable key.
        use lumina::{Style, ViewTree};

        with_clean_registry(|| {
            let value = Signal::new(10_i32);

            // Parent build: two siblings, one of which is a component.
            let parent = {
                let counter = component("counter", {
                    let value = value.clone();
                    move || {
                        View::new()
                            .style(Style::new().width(100.0).height(20.0))
                            .text(format!("value={}", value.get()))
                    }
                });
                let static_sibling = View::new()
                    .style(Style::new().width(100.0).height(20.0))
                    .text("static")
                    .key("sibling");
                View::new()
                    .style(Style::new().width(200.0).height(200.0))
                    .children(vec![counter, static_sibling])
            };

            let mut tree = ViewTree::new(parent).expect("build tree");

            // App runner does this after set_root/ViewTree::new.
            sync_with_tree(|k| tree.id_for_key(k).is_some());

            // Nothing dirty yet — the initial build went through set_root.
            assert!(take_dirty().is_empty());

            // Fire the component's signal. The effect runs build_fn
            // under its own tracking scope, stashes a new view, and
            // flips dirty.
            value.set(42);

            let dirty = take_dirty();
            assert_eq!(dirty.len(), 1, "component should be dirty");
            assert_eq!(dirty[0].as_ref(), "counter");

            let new_view =
                take_pending_view("counter").expect("pending view must be stashed by the effect");

            // Drive patch_subtree — this is what the frame loop does.
            tree.patch_subtree("counter", new_view)
                .expect("patch_subtree should succeed");

            // The key is still present (patch_subtree preserves it),
            // and the sibling is untouched.
            assert!(tree.id_for_key("counter").is_some());
            assert!(tree.id_for_key("sibling").is_some());

            // After the patch, the dirty queue is clear again.
            assert!(take_dirty().is_empty());

            // A second signal change drives the same flow.
            value.set(99);
            let dirty = take_dirty();
            assert_eq!(dirty.len(), 1);
            let new_view = take_pending_view("counter").unwrap();
            tree.patch_subtree("counter", new_view)
                .expect("second patch should succeed");
        });
    }

    /// Regression test: if `build_fn` sets its own key on the root View,
    /// the component key must still win after a partial update. Without
    /// the fix, the first `patch_subtree` would install the inner key,
    /// and the second patch would fail with `KeyNotFound`.
    #[test]
    fn partial_update_preserves_component_key_over_inner_key() {
        use lumina::{Style, ViewTree};

        with_clean_registry(|| {
            let sig = Signal::new(1_i32);

            let parent = {
                let comp = component("comp", {
                    let sig = sig.clone();
                    move || {
                        // build_fn sets its own key — this is what triggers the bug.
                        View::new()
                            .key("inner-viewport")
                            .style(Style::new().width(100.0).height(20.0))
                            .text(format!("v={}", sig.get()))
                    }
                });
                View::new()
                    .style(Style::new().width(200.0).height(200.0))
                    .child(comp)
            };

            let mut tree = ViewTree::new(parent).expect("build tree");
            sync_with_tree(|k| tree.id_for_key(k).is_some());
            assert!(tree.id_for_key("comp").is_some());

            // First partial update.
            sig.set(2);
            let dirty = take_dirty();
            assert_eq!(dirty.len(), 1);
            let view = take_pending_view("comp").unwrap();
            tree.patch_subtree("comp", view)
                .expect("first patch should succeed");
            // Component key must survive — not replaced by "inner-viewport".
            assert!(
                tree.id_for_key("comp").is_some(),
                "component key 'comp' must still be in key_to_id after first patch"
            );

            // Second partial update — this is where KeyNotFound fired before the fix.
            sig.set(3);
            let dirty = take_dirty();
            assert_eq!(dirty.len(), 1);
            let view = take_pending_view("comp").unwrap();
            tree.patch_subtree("comp", view)
                .expect("second patch must not fail with KeyNotFound");
            assert!(tree.id_for_key("comp").is_some());
        });
    }

    #[test]
    fn parent_effect_does_not_rerun_on_component_owned_signal() {
        // This is the invariant the `component_clock` example
        // demonstrates: a parent build Effect that does not itself
        // read the component's signal never re-runs when that signal
        // fires. Tracking isolation comes from Lumina's
        // `CURRENT_EFFECT` save/restore around nested `Effect::new`.
        //
        // The other tests in this module call `component()` from
        // plain functions; this one places it inside a parent Effect,
        // matching the real app-runner flow.
        use lumina::Effect;

        with_clean_registry(|| {
            let parent_builds = Rc::new(Cell::new(0u32));
            let clock_builds = Rc::new(Cell::new(0u32));
            let time = Signal::new(0.0_f32);

            // Wrap a "parent build closure" in an Effect the way
            // `AppRunner::create_build_effect` does. The closure
            // increments `parent_builds`, then creates a component
            // that increments `clock_builds` and reads `time`.
            let _parent_effect = Effect::new({
                let parent_builds = parent_builds.clone();
                let clock_builds = clock_builds.clone();
                let time = time.clone();
                move || {
                    parent_builds.set(parent_builds.get() + 1);
                    let _clock = component("clock", {
                        let time = time.clone();
                        let clock_builds = clock_builds.clone();
                        move || {
                            clock_builds.set(clock_builds.get() + 1);
                            let _ = time.get();
                            View::new()
                        }
                    });
                }
            });

            // Initial Effect::new invocation ran both closures once.
            assert_eq!(parent_builds.get(), 1);
            assert_eq!(clock_builds.get(), 1);

            // Mark the component installed so dirty gating matches
            // the real app-runner flow (not strictly required for
            // these counter assertions — counters increment inside
            // the effect callback before the install check).
            sync_with_tree(|k| k == "clock");

            // Fire the clock signal ten times. The parent Effect
            // tracks no signals (it never called `time.get()` outside
            // the nested component Effect), so the parent must stay
            // at 1 while the clock counter advances by one per tick.
            for _ in 0..10 {
                time.update(|t| *t += 0.1);
            }

            assert_eq!(
                parent_builds.get(),
                1,
                "parent Effect must not rerun on component-owned signal changes"
            );
            assert_eq!(
                clock_builds.get(),
                11,
                "clock Effect should run once per signal change plus the initial build"
            );
        });
    }

    #[test]
    fn nested_components_isolate_tracking() {
        with_clean_registry(|| {
            let outer_sig = Signal::new(0_i32);
            let inner_sig = Signal::new(0_i32);
            let outer_runs = Rc::new(Cell::new(0));
            let inner_runs = Rc::new(Cell::new(0));

            let _outer = component("outer", {
                let outer_sig = outer_sig.clone();
                let inner_sig = inner_sig.clone();
                let outer_runs = outer_runs.clone();
                let inner_runs = inner_runs.clone();
                move || {
                    let _ = outer_sig.get();
                    outer_runs.set(outer_runs.get() + 1);
                    let _inner = component("inner", {
                        let inner_sig = inner_sig.clone();
                        let inner_runs = inner_runs.clone();
                        move || {
                            let _ = inner_sig.get();
                            inner_runs.set(inner_runs.get() + 1);
                            View::new()
                        }
                    });
                    View::new()
                }
            });

            assert_eq!(outer_runs.get(), 1);
            assert_eq!(inner_runs.get(), 1);

            sync_with_tree(|k| k == "outer" || k == "inner");

            // Inner signal changes should not re-run the outer build.
            inner_sig.set(1);
            assert_eq!(outer_runs.get(), 1);
            assert_eq!(inner_runs.get(), 2);

            // Outer signal changes re-run outer, which re-creates the
            // inner component (new effect, +1 run).
            outer_sig.set(1);
            assert_eq!(outer_runs.get(), 2);
            assert_eq!(inner_runs.get(), 3);
        });
    }

    #[test]
    fn nested_component_installed_after_parent_patch_subtree() {
        with_clean_registry(|| {
            let route = Signal::new(0_usize);
            let checked = Signal::new(false);

            let root = component("outer", {
                let route = route.clone();
                let checked = checked.clone();
                move || {
                    let r = route.get();
                    let inner_key = format!("nav-entry-{r}");
                    View::new().child(component(inner_key, {
                        let checked = checked.clone();
                        move || {
                            let label = if checked.get() { "on" } else { "off" };
                            View::new().key("status-leaf").text(label)
                        }
                    }))
                }
            });

            let mut tree = ViewTree::new(root).expect("initial tree");
            sync_components(&tree);

            // Navigate: outer patches, replacing nav-entry-0 with nav-entry-1.
            route.set(1);
            let patched = process_partial_updates(&mut tree, |k, e| {
                panic!("unexpected patch failure for {k}: {e}");
            });
            assert_eq!(patched, 1);
            assert_eq!(
                live_count(),
                2,
                "removed nav-entry-0 must be evicted and nav-entry-1 kept"
            );

            // Mutate inner signal inside the newly patched nested component.
            // Without re-syncing the registry after patch_subtree, nav-entry-1
            // stays installed=false and this update would be silently dropped.
            checked.set(true);
            let inner_patched = process_partial_updates(&mut tree, |k, e| {
                panic!("unexpected inner patch failure for {k}: {e}");
            });
            assert_eq!(
                inner_patched, 1,
                "nested component must patch after parent patch"
            );

            let mut leaf_text = None;
            tree.for_each_view(|v| {
                if v.get_key() == Some("nav-entry-1") {
                    leaf_text = v.text_content().map(|tc| tc.text.clone());
                }
            });
            assert_eq!(leaf_text.as_deref(), Some("on"));
        });
    }

    #[test]
    fn newly_mounted_nested_component_dirty_in_same_turn_drains_in_one_call() {
        with_clean_registry(|| {
            let show_inner = Signal::new(false);
            let inner_value = Signal::new("initial");

            let root = component("outer", {
                let show_inner = show_inner.clone();
                let inner_value = inner_value.clone();
                move || {
                    if show_inner.get() {
                        View::new().child(component("inner", {
                            let inner_value = inner_value.clone();
                            move || View::new().text(inner_value.get())
                        }))
                    } else {
                        View::new().text("placeholder")
                    }
                }
            });

            let mut tree = ViewTree::new(root).expect("initial tree");
            sync_components(&tree);

            // Outer mounts "inner" (installed=false, built with "initial"), and
            // then inner's tracked signal mutates in the same turn before
            // `process_partial_updates` runs (marking "inner" dirty=true while
            // still installed=false).
            show_inner.set(true);
            inner_value.set("updated-same-turn");

            let patched = process_partial_updates(&mut tree, |k, e| {
                panic!("unexpected patch failure for {k}: {e}");
            });
            assert_eq!(
                patched, 2,
                "single process_partial_updates call must patch outer then newly installed inner"
            );

            let mut inner_text = None;
            tree.for_each_view(|v| {
                if v.get_key() == Some("inner") {
                    inner_text = v.text_content().map(|tc| tc.text.clone());
                }
            });
            assert_eq!(inner_text.as_deref(), Some("updated-same-turn"));
        });
    }

    #[test]
    fn component_state_persists_across_partial_and_parent_rebuilds() {
        with_clean_registry(|| {
            let tick = Signal::new(0_u32);
            let seen_flags = Rc::new(RefCell::new(Vec::<bool>::new()));

            let build_once = |tick: Signal<u32>, seen: Rc<RefCell<Vec<bool>>>| {
                component("editor", move || {
                    let _ = tick.get();
                    let store = component_state();
                    let open = store.bool("section_open", false);
                    let current = open.get_untracked();
                    seen.borrow_mut().push(current);
                    if !current {
                        open.set(true);
                    }
                    View::new()
                })
            };

            // Initial build sets `section_open` from false -> true.
            let _v1 = build_once(tick.clone(), seen_flags.clone());
            assert_eq!(*seen_flags.borrow(), vec![false]);

            sync_with_tree(|k| k == "editor");

            // Partial rebuild via component's own Effect sees `true`.
            tick.set(1);
            assert_eq!(*seen_flags.borrow(), vec![false, true]);

            // Parent rebuild re-registers component("editor", ...) — StateStore survives!
            let _v2 = build_once(tick.clone(), seen_flags.clone());
            assert_eq!(*seen_flags.borrow(), vec![false, true, true]);

            // Evicting the component clears its StateStore; remounting starts fresh.
            sync_with_tree(|_| false);
            let _v3 = build_once(tick, seen_flags.clone());
            assert_eq!(*seen_flags.borrow(), vec![false, true, true, false]);
        });
    }

    #[test]
    fn component_state_isolates_nested_and_sibling_components() {
        with_clean_registry(|| {
            let outer_after = Rc::new(Cell::new(false));

            let _v = component("outer", {
                let outer_after = outer_after.clone();
                move || {
                    let outer = component_state();
                    outer.bool("flag", false).set(true);

                    let _inner = component("inner", || {
                        let inner = component_state();
                        // Distinct store from outer: initial value is false.
                        assert!(!inner.bool("flag", false).get_untracked());
                        View::new()
                    });

                    // Outer store is restored after inner exits.
                    outer_after.set(component_state().bool("flag", false).get_untracked());
                    View::new()
                }
            });

            assert!(outer_after.get());

            // Calling outside any component returns a fresh detached store without panicking.
            let detached_a = component_state();
            detached_a.bool("flag", false).set(true);
            let detached_b = component_state();
            assert!(!detached_b.bool("flag", false).get_untracked());
        });
    }

    #[test]
    fn component_disposes_child_effects_and_on_cleanup_on_rebuild_and_unmount() {
        with_clean_registry(|| {
            let trigger = Signal::new(1_i32);
            let child_sig = Signal::new(10_i32);
            let child_runs = Rc::new(Cell::new(0));
            let cleanups = Rc::new(RefCell::new(Vec::new()));

            let _view = component("scoped", {
                let trigger = trigger.clone();
                let child_sig = child_sig.clone();
                let child_runs = child_runs.clone();
                let cleanups = cleanups.clone();
                move || {
                    let generation = trigger.get();
                    let _ = Effect::new({
                        let child_sig = child_sig.clone();
                        let child_runs = child_runs.clone();
                        move || {
                            let _ = child_sig.get();
                            child_runs.set(child_runs.get() + 1);
                        }
                    });
                    lumina::on_cleanup({
                        let cleanups = cleanups.clone();
                        move || cleanups.borrow_mut().push(generation)
                    });
                    View::new()
                }
            });

            assert_eq!(child_runs.get(), 1);
            assert!(cleanups.borrow().is_empty());

            // Child effect responds while component is mounted.
            child_sig.set(11);
            assert_eq!(child_runs.get(), 2);

            // Component partial rebuild runs cleanup for generation 1 and
            // replaces the child effect without leaking.
            trigger.set(2);
            assert_eq!(*cleanups.borrow(), vec![1]);
            assert_eq!(child_runs.get(), 3);

            child_sig.set(12);
            assert_eq!(child_runs.get(), 4);

            // Unmounting via `sync_with_tree` disposes the component Owner,
            // running generation 2's cleanup and stopping the child effect.
            sync_with_tree(|_| false);
            assert_eq!(*cleanups.borrow(), vec![1, 2]);
            child_sig.set(13);
            assert_eq!(child_runs.get(), 4);
        });
    }
}
