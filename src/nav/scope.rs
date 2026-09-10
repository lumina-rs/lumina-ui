//! Per-entry state scope.
//!
//! Every navigation entry owns a [`state scope`](EntryScope): a store of
//! signals keyed to the entry's stable identity. While the entry is on the
//! stack the scope persists across rebuilds, so a screen's transient state
//! (scroll offset, half-typed input) survives a push-then-pop round trip;
//! when the entry is popped the scope is dropped, so cost is bounded.
//!
//! This is the substrate for two features in [`NavPath`](super::NavPath): the
//! typed result channel ([`push_for_result`](super::NavPath::push_for_result)
//! / [`pop_with`](super::NavPath::pop_with)) and back-stack state retention.
//! It is the navigation analog of component-local state ([`component`]) —
//! keyed to entry identity rather than view path.
//!
//! [`component`]: crate::component

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use lumina::Signal;

/// State owned by a single navigation entry: its scoped signals plus an
/// optional one-shot result callback (the pusher's `on_result`).
#[derive(Default)]
pub(crate) struct EntryState {
    /// Scoped reactive cells, by slot name. Stored type-erased as
    /// `Signal<T>` and downcast on read.
    signals: HashMap<String, Box<dyn Any>>,
    /// A pending result callback registered by `push_for_result`, fired and
    /// cleared by `pop_with` (or cleared by a plain pop returning control
    /// here without a result).
    pub(crate) on_result: Option<Box<dyn Fn(Box<dyn Any>)>>,
}

/// The shared per-entry state store, keyed by entry id.
pub(crate) type EntryStore = Rc<RefCell<HashMap<u64, EntryState>>>;

/// A handle to one navigation entry's [`state scope`](self).
///
/// Passed to the `NavigationStack` destination closure so a screen can read
/// state that outlives its rebuilds but is bounded to its time on the stack.
///
/// ```ignore
/// NavigationStack::new(&nav)
///     .destination(|route, scope| match route {
///         Route::Compose => {
///             let draft = scope.state("draft", String::new); // survives back; gone on pop
///             compose_view(&draft)
///         }
///         // …
///     })
/// ```
#[derive(Clone)]
pub struct EntryScope {
    id: u64,
    store: EntryStore,
}

impl EntryScope {
    pub(crate) fn new(id: u64, store: EntryStore) -> Self {
        Self { id, store }
    }

    /// The stable identity of the entry this scope belongs to.
    ///
    /// Distinct for every push, so the same route pushed twice yields two
    /// independent scopes.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the scoped [`Signal`] at `slot`, creating it from `init` the
    /// first time it is requested for this entry.
    ///
    /// The signal is stable across rebuilds while the entry is on the stack
    /// and is dropped when the entry is popped. Reusing a `slot` with a
    /// different `T` is a programming error: debug builds assert, release
    /// builds replace the cell (never a panic, never a wrong-type read).
    pub fn state<T: Clone + 'static>(&self, slot: &str, init: impl FnOnce() -> T) -> Signal<T> {
        let mut store = self.store.borrow_mut();
        let entry = store.entry(self.id).or_default();

        if let Some(existing) = entry.signals.get(slot) {
            if let Some(sig) = existing.downcast_ref::<Signal<T>>() {
                return sig.clone();
            }
            debug_assert!(
                false,
                "EntryScope slot {slot:?} was reused with a different type"
            );
        }

        let signal = Signal::new(init());
        entry
            .signals
            .insert(slot.to_string(), Box::new(signal.clone()));
        signal
    }
}
