//! Keyed persistent widget-state store for reactive build closures.
//!
//! Stateful widgets (`text_input`, `number_input`, `select_with_state`,
//! `color_swatch`, `scroll_view`, etc.) require persistent state handles that
//! outlive individual rebuilds so focus, cursor position, undo history,
//! drag-to-scrub gestures, popover visibility, and hue through zero-saturation
//! grays are never lost.
//!
//! [`StateStore`] replaces hand-rolled per-pane `HashMap` caches and fixed-size
//! control signal bundles with one typed, cloneable store backed by
//! `Rc<RefCell<...>>`. Callers either hold a `StateStore` directly on app state
//! (for panes whose state lives outside a single component, or when scoping by
//! selected subject via [`StateStore::scope`]) or call
//! [`component_state`](crate::component_state) inside a
//! [`component`](crate::component()) build closure to obtain a store tied to that
//! component's lifetime.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! // Inside a component build closure:
//! let ui = component("node-inspector", move || {
//!     let store = component_state();
//!     store.scope(&selected_node_id);
//!
//!     let name = store.text("name", &node.name);
//!     let width = store.number("width", node.width);
//!     let tint = store.swatch("tint", node.tint);
//!     // ...
//!     vstack([
//!         text_input(&name).build(),
//!         number_input(&width).build(),
//!         color_swatch(&tint).build(),
//!     ]).build()
//! });
//! ```

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[cfg(feature = "overlays")]
use lumina::Color;
use lumina::Signal;

use crate::widgets::{
    CalendarState, CivilDate, DateRange, Hsv, NumberInputState, ScrollController,
    SelectableTextState, TextFieldState,
};
#[cfg(feature = "overlays")]
use crate::widgets::{
    ColorSwatchState, ComboboxState, DatePickerState, MultiComboboxState, SelectState,
};

/// Keyed persistent store for interactive widget states and reactive signals.
///
/// Cloning a `StateStore` produces a cheap handle to the same underlying slots
/// (`Rc<RefCell<...>>`), so it can be stored on app state and moved freely into
/// build closures and callbacks.
///
/// All synchronization helpers drop their internal borrow before writing to
/// any reactive signal, so synchronous downstream effects can safely re-enter
/// the same store without borrow conflicts.
#[derive(Clone, Default)]
pub struct StateStore {
    inner: Rc<RefCell<StateStoreInner>>,
}

#[derive(Default)]
struct StateStoreInner {
    owner_key: Option<String>,
    texts: HashMap<String, TextFieldState>,
    text_synced: HashMap<String, String>,
    selectable_texts: HashMap<String, SelectableTextState>,
    numbers: HashMap<String, NumberInputState>,
    #[cfg(feature = "overlays")]
    selects: HashMap<String, SelectState>,
    #[cfg(feature = "overlays")]
    comboboxes: HashMap<String, ComboboxState>,
    #[cfg(feature = "overlays")]
    multi_comboboxes: HashMap<String, MultiComboboxState>,
    #[cfg(feature = "overlays")]
    swatches: HashMap<String, ColorSwatchState>,
    calendars: HashMap<String, CalendarState>,
    #[cfg(feature = "overlays")]
    date_pickers: HashMap<String, DatePickerState>,
    hsvs: HashMap<String, Signal<Hsv>>,
    bools: HashMap<String, Signal<bool>>,
    f32s: HashMap<String, Signal<f32>>,
    usizes: HashMap<String, Signal<usize>>,
    opt_usizes: HashMap<String, Signal<Option<usize>>>,
    opt_strings: HashMap<String, Signal<Option<String>>>,
    scrolls: HashMap<String, ScrollController>,
}

impl StateStoreInner {
    fn clear_slots(&mut self) {
        self.texts.clear();
        self.text_synced.clear();
        self.selectable_texts.clear();
        self.numbers.clear();
        #[cfg(feature = "overlays")]
        {
            self.selects.clear();
            self.comboboxes.clear();
            self.multi_comboboxes.clear();
            self.swatches.clear();
            self.date_pickers.clear();
        }
        self.calendars.clear();
        self.hsvs.clear();
        self.bools.clear();
        self.f32s.clear();
        self.usizes.clear();
        self.opt_usizes.clear();
        self.opt_strings.clear();
        self.scrolls.clear();
    }
}

impl StateStore {
    /// Creates an empty state store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Scopes this store to `owner_key`, clearing all cached slots whenever the
    /// owner changes.
    ///
    /// Use this in inspector or detail panes so switching the selected item
    /// resets in-progress drafts, open popovers, and section disclosures while
    /// preserving them across rebuilds for the same item.
    pub fn scope(&self, owner_key: &str) {
        let mut inner = self.inner.borrow_mut();
        if inner.owner_key.as_deref() != Some(owner_key) {
            inner.clear_slots();
            inner.owner_key = Some(owner_key.to_string());
        }
    }

    /// Clears all cached slots and resets any active [`scope`](Self::scope) key.
    pub fn clear(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.owner_key = None;
        inner.clear_slots();
    }

    /// Returns the cached [`TextFieldState`] for `key`, creating it on first
    /// access and synchronizing it to `value` via [`TextFieldState::sync`].
    pub fn text(&self, key: &str, value: &str) -> TextFieldState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.texts.get(key) {
                (existing.clone(), true)
            } else {
                let created = TextFieldState::new(value);
                inner.texts.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.sync(value);
        }
        state
    }

    /// Returns a cached [`TextFieldState`] seeded once with `initial` on
    /// creation, without synchronizing on subsequent rebuilds.
    ///
    /// Use for draft inputs (such as search filters, JSON editors, or new-item
    /// fields) whose source of truth is the field itself until submitted.
    pub fn text_draft(&self, key: &str, initial: &str) -> TextFieldState {
        let mut inner = self.inner.borrow_mut();
        inner
            .texts
            .entry(key.to_string())
            .or_insert_with(|| TextFieldState::new(initial))
            .clone()
    }

    /// Returns a cached [`TextFieldState`] that syncs to `value` only when
    /// `value` changes externally since the last call for `key`.
    ///
    /// Unlike [`text`](Self::text), this preserves invalid or partial in-flight
    /// edits (such as typing `#ff0` in a hex color input) across rebuilds while
    /// still reflecting external model updates.
    pub fn text_on_external_change(&self, key: &str, value: &str) -> TextFieldState {
        let (state, should_sync) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.texts.get(key).cloned() {
                let changed = inner
                    .text_synced
                    .get(key)
                    .is_none_or(|prev| prev.as_str() != value);
                if changed {
                    inner.text_synced.insert(key.to_string(), value.to_string());
                }
                (existing, changed)
            } else {
                let created = TextFieldState::new(value);
                inner.texts.insert(key.to_string(), created.clone());
                inner.text_synced.insert(key.to_string(), value.to_string());
                (created, false)
            }
        };
        if should_sync {
            state.sync(value);
        }
        state
    }

    /// Returns a cached [`SelectableTextState`] for `key`, creating it on first
    /// access and preserving selection across rebuilds until cleared or scoped
    /// out.
    pub fn selectable_text(&self, key: &str) -> SelectableTextState {
        let mut inner = self.inner.borrow_mut();
        inner
            .selectable_texts
            .entry(key.to_string())
            .or_default()
            .clone()
    }

    /// Returns the cached [`NumberInputState`] for `key`, creating it on first
    /// access and synchronizing it to `value` via [`NumberInputState::sync`]
    /// (which skips syncing while actively typing or scrubbing without
    /// subscribing the caller to edit state).
    pub fn number(&self, key: &str, value: f32) -> NumberInputState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.numbers.get(key) {
                (existing.clone(), true)
            } else {
                let created = NumberInputState::new(value);
                inner.numbers.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.sync(value);
        }
        state
    }

    /// Returns a cached [`NumberInputState`] seeded once with `initial` on
    /// creation, without synchronizing on subsequent rebuilds.
    pub fn number_draft(&self, key: &str, initial: f32) -> NumberInputState {
        let mut inner = self.inner.borrow_mut();
        inner
            .numbers
            .entry(key.to_string())
            .or_insert_with(|| NumberInputState::new(initial))
            .clone()
    }

    /// Returns the cached [`SelectState`] for `key`, creating it on first
    /// access and synchronizing it to `value` via [`SelectState::sync`].
    #[cfg(feature = "overlays")]
    pub fn select(&self, key: &str, value: Option<usize>) -> SelectState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.selects.get(key) {
                (existing.clone(), true)
            } else {
                let created = SelectState::new(value);
                inner.selects.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.sync(value);
        }
        state
    }

    /// Shorthand for [`select`](Self::select) when an option is always
    /// selected (`Some(value)`).
    #[cfg(feature = "overlays")]
    pub fn select_index(&self, key: &str, value: usize) -> SelectState {
        self.select(key, Some(value))
    }

    /// Returns a cached [`SelectState`] seeded once with `initial` on creation,
    /// without synchronizing on subsequent rebuilds.
    #[cfg(feature = "overlays")]
    pub fn select_draft(&self, key: &str, initial: Option<usize>) -> SelectState {
        let mut inner = self.inner.borrow_mut();
        inner
            .selects
            .entry(key.to_string())
            .or_insert_with(|| SelectState::new(initial))
            .clone()
    }

    /// Returns the cached [`ComboboxState`] for `key`, creating it on first
    /// access and synchronizing it to `selected` via
    /// [`ComboboxState::sync_selected`].
    #[cfg(feature = "overlays")]
    pub fn combobox(&self, key: &str, selected: Option<usize>) -> ComboboxState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.comboboxes.get(key) {
                (existing.clone(), true)
            } else {
                let created = ComboboxState::new(selected);
                inner.comboboxes.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.sync_selected(selected);
        }
        state
    }

    /// Returns the cached [`ComboboxState`] for `key` seeded with a freeform
    /// string `value`, synchronizing it via [`ComboboxState::sync_value`].
    #[cfg(feature = "overlays")]
    pub fn combobox_with_value(&self, key: &str, value: &str) -> ComboboxState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.comboboxes.get(key) {
                (existing.clone(), true)
            } else {
                let created = ComboboxState::with_value(value);
                inner.comboboxes.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.sync_value(value);
        }
        state
    }

    /// Returns a cached [`ComboboxState`] seeded once with `initial` on
    /// creation, without synchronizing on subsequent rebuilds.
    #[cfg(feature = "overlays")]
    pub fn combobox_draft(&self, key: &str, initial: Option<usize>) -> ComboboxState {
        let mut inner = self.inner.borrow_mut();
        inner
            .comboboxes
            .entry(key.to_string())
            .or_insert_with(|| ComboboxState::new(initial))
            .clone()
    }

    /// Returns the cached [`MultiComboboxState`] for `key`, creating it on
    /// first access and synchronizing it to `selected` when different.
    #[cfg(feature = "overlays")]
    pub fn multi_combobox(&self, key: &str, selected: &[usize]) -> MultiComboboxState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.multi_comboboxes.get(key) {
                (existing.clone(), true)
            } else {
                let created = MultiComboboxState::new(selected.iter().copied());
                inner
                    .multi_comboboxes
                    .insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed && state.selected_untracked() != selected {
            state.set_selected(selected.iter().copied());
        }
        state
    }

    /// Returns the cached [`MultiComboboxState`] for `key` seeded with string
    /// values, synchronizing when the canonical value slice changes.
    #[cfg(feature = "overlays")]
    pub fn multi_combobox_with_values(&self, key: &str, values: &[String]) -> MultiComboboxState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.multi_comboboxes.get(key) {
                (existing.clone(), true)
            } else {
                let created = MultiComboboxState::with_values(values.iter().cloned());
                inner
                    .multi_comboboxes
                    .insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed && state.values_untracked() != values {
            state.set_values(values.iter().cloned());
        }
        state
    }

    /// Returns a cached [`MultiComboboxState`] seeded once with `initial` on
    /// creation, without synchronizing on subsequent rebuilds.
    #[cfg(feature = "overlays")]
    pub fn multi_combobox_draft(&self, key: &str, initial: &[usize]) -> MultiComboboxState {
        let mut inner = self.inner.borrow_mut();
        inner
            .multi_comboboxes
            .entry(key.to_string())
            .or_insert_with(|| MultiComboboxState::new(initial.iter().copied()))
            .clone()
    }

    /// Returns the cached [`ColorSwatchState`] for `key`, creating it on first
    /// access and reseeding it via [`ColorSwatchState::seed`] (which preserves
    /// hue when 8-bit sRGBA channels already match).
    #[cfg(feature = "overlays")]
    pub fn swatch(&self, key: &str, color: Color) -> ColorSwatchState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.swatches.get(key) {
                (existing.clone(), true)
            } else {
                let created = ColorSwatchState::new(color);
                inner.swatches.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.seed(color);
        }
        state
    }

    /// Returns a cached [`ColorSwatchState`] seeded once with `initial` on
    /// creation, without reseeding on subsequent rebuilds.
    #[cfg(feature = "overlays")]
    pub fn swatch_draft(&self, key: &str, initial: Color) -> ColorSwatchState {
        let mut inner = self.inner.borrow_mut();
        inner
            .swatches
            .entry(key.to_string())
            .or_insert_with(|| ColorSwatchState::new(initial))
            .clone()
    }

    /// Returns the cached [`CalendarState`] for `key`, creating it in single-date
    /// mode on first access and synchronizing it to `value` via [`CalendarState::sync`].
    pub fn calendar(&self, key: &str, value: Option<CivilDate>) -> CalendarState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.calendars.get(key) {
                (existing.clone(), true)
            } else {
                let created = CalendarState::new(value);
                inner.calendars.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.sync(value);
        }
        state
    }

    /// Returns a cached single-date [`CalendarState`] seeded once with `initial`
    /// on creation, without synchronizing on subsequent rebuilds.
    pub fn calendar_draft(&self, key: &str, initial: Option<CivilDate>) -> CalendarState {
        let mut inner = self.inner.borrow_mut();
        inner
            .calendars
            .entry(key.to_string())
            .or_insert_with(|| CalendarState::new(initial))
            .clone()
    }

    /// Returns the cached range-mode [`CalendarState`] for `key`, creating it on
    /// first access and synchronizing it to `range` via [`CalendarState::sync_range`].
    pub fn calendar_range(&self, key: &str, range: Option<DateRange>) -> CalendarState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.calendars.get(key) {
                (existing.clone(), true)
            } else {
                let created =
                    CalendarState::range(range.map(DateRange::start), range.map(DateRange::end));
                inner.calendars.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.sync_range(range);
        }
        state
    }

    /// Returns a cached range-mode [`CalendarState`] seeded once with `start` and
    /// `end` on creation, without synchronizing on subsequent rebuilds.
    pub fn calendar_range_draft(
        &self,
        key: &str,
        start: Option<CivilDate>,
        end: Option<CivilDate>,
    ) -> CalendarState {
        let mut inner = self.inner.borrow_mut();
        inner
            .calendars
            .entry(key.to_string())
            .or_insert_with(|| CalendarState::range(start, end))
            .clone()
    }

    /// Returns the cached [`DatePickerState`] for `key`, creating it on first
    /// access and synchronizing it to `value` via [`DatePickerState::sync`].
    #[cfg(feature = "overlays")]
    pub fn date_picker(&self, key: &str, value: Option<CivilDate>) -> DatePickerState {
        let (state, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.date_pickers.get(key) {
                (existing.clone(), true)
            } else {
                let created = DatePickerState::new(value);
                inner.date_pickers.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            state.sync(value);
        }
        state
    }

    /// Returns a cached [`DatePickerState`] seeded once with `initial` on
    /// creation, without synchronizing on subsequent rebuilds.
    #[cfg(feature = "overlays")]
    pub fn date_picker_draft(&self, key: &str, initial: Option<CivilDate>) -> DatePickerState {
        let mut inner = self.inner.borrow_mut();
        inner
            .date_pickers
            .entry(key.to_string())
            .or_insert_with(|| DatePickerState::new(initial))
            .clone()
    }

    /// Returns a persistent `Signal<Hsv>` seeded once with `initial`.
    pub fn hsv(&self, key: &str, initial: Hsv) -> Signal<Hsv> {
        let mut inner = self.inner.borrow_mut();
        inner
            .hsvs
            .entry(key.to_string())
            .or_insert_with(|| Signal::new(initial))
            .clone()
    }

    /// Returns a persistent `Signal<bool>` seeded once with `initial`
    /// (for disclosures, open flags, and local toggles), or reads an existing
    /// boolean slot without overwriting it.
    pub fn bool(&self, key: &str, initial: bool) -> Signal<bool> {
        let mut inner = self.inner.borrow_mut();
        inner
            .bools
            .entry(key.to_string())
            .or_insert_with(|| Signal::new(initial))
            .clone()
    }

    /// Returns a `Signal<bool>` synchronized with an external `value` on
    /// rebuild, writing only when the stored value differs.
    pub fn synced_bool(&self, key: &str, value: bool) -> Signal<bool> {
        let (sig, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.bools.get(key) {
                (existing.clone(), true)
            } else {
                let created = Signal::new(value);
                inner.bools.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed && sig.get_untracked() != value {
            sig.set(value);
        }
        sig
    }

    /// Returns a persistent `Signal<f32>` seeded once with `initial`, or reads
    /// an existing `f32` slot without overwriting it.
    pub fn f32(&self, key: &str, initial: f32) -> Signal<f32> {
        let mut inner = self.inner.borrow_mut();
        inner
            .f32s
            .entry(key.to_string())
            .or_insert_with(|| Signal::new(initial))
            .clone()
    }

    /// Returns a `Signal<f32>` synchronized with an external `value` on
    /// rebuild, skipping writes when both values are finite and within `1e-4`.
    pub fn synced_f32(&self, key: &str, value: f32) -> Signal<f32> {
        let (sig, existed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(existing) = inner.f32s.get(key) {
                (existing.clone(), true)
            } else {
                let created = Signal::new(value);
                inner.f32s.insert(key.to_string(), created.clone());
                (created, false)
            }
        };
        if existed {
            let current = sig.get_untracked();
            if !(current.is_finite() && value.is_finite() && (current - value).abs() <= 1e-4) {
                sig.set(value);
            }
        }
        sig
    }

    /// Returns a persistent `Signal<usize>` seeded once with `initial` (for
    /// active tab or segmented-control indices).
    pub fn usize(&self, key: &str, initial: usize) -> Signal<usize> {
        let mut inner = self.inner.borrow_mut();
        inner
            .usizes
            .entry(key.to_string())
            .or_insert_with(|| Signal::new(initial))
            .clone()
    }

    /// Returns a persistent `Signal<Option<usize>>` seeded once with `initial`.
    pub fn opt_usize(&self, key: &str, initial: Option<usize>) -> Signal<Option<usize>> {
        let mut inner = self.inner.borrow_mut();
        inner
            .opt_usizes
            .entry(key.to_string())
            .or_insert_with(|| Signal::new(initial))
            .clone()
    }

    /// Returns a persistent `Signal<Option<String>>` initialized to `None` (for
    /// transient validation or parse error messages).
    pub fn opt_string(&self, key: &str) -> Signal<Option<String>> {
        let mut inner = self.inner.borrow_mut();
        inner
            .opt_strings
            .entry(key.to_string())
            .or_insert_with(|| Signal::new(None))
            .clone()
    }

    /// Returns a cached [`ScrollController`] initialized with the given
    /// `key_prefix`.
    pub fn scroll(&self, key: &str, key_prefix: impl Into<String>) -> ScrollController {
        let mut inner = self.inner.borrow_mut();
        inner
            .scrolls
            .entry(key.to_string())
            .or_insert_with(|| ScrollController::new(0.0, 0.0).key_prefix(key_prefix))
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::Effect;
    use std::cell::Cell;

    #[test]
    fn scope_preserves_same_owner_and_clears_on_change() {
        let store = StateStore::new();
        store.scope("node-1");

        let flag = store.bool("open", false);
        flag.set(true);

        // Same owner: handle survives with mutated value.
        store.scope("node-1");
        assert!(store.bool("open", false).get_untracked());

        // Different owner: slots reset to initial values.
        store.scope("node-2");
        assert!(!store.bool("open", false).get_untracked());
    }

    #[test]
    fn clear_resets_slots_and_scope() {
        let store = StateStore::new();
        store.scope("node-1");
        let draft = store.text_draft("json", "{}");
        draft.set("{\"a\":1}");

        store.clear();
        assert_eq!(store.text_draft("json", "{}").get_untracked(), "{}");
    }

    #[test]
    fn text_variants_sync_vs_draft_vs_external_change() {
        let store = StateStore::new();

        // `text`: always syncs to model value.
        let t = store.text("title", "hello");
        t.set("edited");
        let t2 = store.text("title", "hello");
        assert_eq!(t2.get_untracked(), "hello");

        // `text_draft`: never overwrites user edits.
        let d = store.text_draft("draft", "initial");
        d.set("in-progress");
        let d2 = store.text_draft("draft", "different-initial");
        assert_eq!(d2.get_untracked(), "in-progress");

        // `text_on_external_change`: preserves partial user edits while external value is unchanged,
        // then syncs when the external value actually changes.
        let hex = store.text_on_external_change("bg", "#112233");
        hex.set("#ff0");
        let hex_same = store.text_on_external_change("bg", "#112233");
        assert_eq!(hex_same.get_untracked(), "#ff0");

        let hex_changed = store.text_on_external_change("bg", "#445566");
        assert_eq!(hex_changed.get_untracked(), "#445566");
    }

    #[test]
    fn number_syncs_and_draft_preserves() {
        let store = StateStore::new();

        let n = store.number("width", 100.0);
        assert_eq!(n.get_untracked(), 100.0);
        let n2 = store.number("width", 250.0);
        assert_eq!(n2.get_untracked(), 250.0);

        let nd = store.number_draft("draft_w", 10.0);
        nd.set(42.0);
        assert_eq!(store.number_draft("draft_w", 99.0).get_untracked(), 42.0);
    }

    #[test]
    fn synced_bool_and_synced_f32_skip_redundant_writes() {
        let store = StateStore::new();

        let b = store.synced_bool("enabled", true);
        let b_runs = Rc::new(Cell::new(0));
        let _eff_b = Effect::new({
            let b = b.clone();
            let runs = b_runs.clone();
            move || {
                let _ = b.get();
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(b_runs.get(), 1);

        // Same value: no notification.
        let _ = store.synced_bool("enabled", true);
        assert_eq!(b_runs.get(), 1);

        // Changed value: notifies.
        let _ = store.synced_bool("enabled", false);
        assert_eq!(b_runs.get(), 2);
        assert!(!b.get_untracked());

        // `bool` reads the same slot without overwriting it.
        let read_same = store.bool("enabled", true);
        assert!(!read_same.get_untracked());

        let f = store.synced_f32("x", 0.5);
        let f_runs = Rc::new(Cell::new(0));
        let _eff_f = Effect::new({
            let f = f.clone();
            let runs = f_runs.clone();
            move || {
                let _ = f.get();
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(f_runs.get(), 1);

        // Within epsilon (1e-4): no notification.
        let _ = store.synced_f32("x", 0.50005);
        assert_eq!(f_runs.get(), 1);

        // Outside epsilon: notifies.
        let _ = store.synced_f32("x", 0.75);
        assert_eq!(f_runs.get(), 2);
        assert_eq!(f.get_untracked(), 0.75);
    }

    #[test]
    fn sync_allows_reentrant_store_access_from_effect() {
        let store = StateStore::new();
        let b = store.synced_bool("flag", false);
        let seen = Rc::new(Cell::new(false));
        let _eff = Effect::new({
            let store = store.clone();
            let b = b.clone();
            let seen = seen.clone();
            move || {
                if b.get() {
                    // Re-enters the same StateStore synchronously inside Signal::set.
                    let other = store.bool("reentrant", true);
                    seen.set(other.get_untracked());
                }
            }
        });

        let _ = store.synced_bool("flag", true);
        assert!(seen.get());
    }

    #[test]
    fn primitive_and_scroll_slots_persist() {
        let store = StateStore::new();

        let u = store.usize("tab", 0);
        u.set(2);
        assert_eq!(store.usize("tab", 0).get_untracked(), 2);

        let ou = store.opt_usize("sel", None);
        ou.set(Some(3));
        assert_eq!(store.opt_usize("sel", None).get_untracked(), Some(3));

        let err = store.opt_string("parse_err");
        err.set(Some("bad json".to_string()));
        assert_eq!(
            store.opt_string("parse_err").get_untracked().as_deref(),
            Some("bad json")
        );

        let h = store.hsv("accent", Hsv::new(120.0, 0.5, 0.8));
        h.set(Hsv::new(240.0, 0.7, 0.9));
        assert_eq!(
            store
                .hsv("accent", Hsv::new(0.0, 0.0, 0.0))
                .get_untracked()
                .h,
            240.0
        );

        let s1 = store.scroll("list", "preview-list");
        let s2 = store.scroll("list", "ignored-prefix");
        assert_eq!(s1.get_key_prefix(), Some("preview-list"));
        assert_eq!(s2.get_key_prefix(), Some("preview-list"));
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn select_and_swatch_slots_sync_and_preserve_hue() {
        let store = StateStore::new();

        let sel = store.select_index("align", 1);
        assert_eq!(sel.get_untracked(), Some(1));
        let sel2 = store.select("align", Some(2));
        assert_eq!(sel2.get_untracked(), Some(2));

        let draft_sel = store.select_draft("diff", Some(0));
        draft_sel.set(Some(3));
        assert_eq!(store.select_draft("diff", Some(0)).get_untracked(), Some(3));

        // Swatch preserves hue across rebuilds on zero-saturation grays.
        let sw = store.swatch("tint", Color::WHITE);
        sw.hsv.set(Hsv::new(180.0, 0.0, 1.0));
        let sw2 = store.swatch("tint", Color::WHITE);
        assert_eq!(sw2.hsv.get_untracked().h, 180.0);

        // External color change updates swatch.
        let sw3 = store.swatch("tint", Color::srgb(1.0, 0.0, 0.0));
        assert!((sw3.color().linear_r() - 1.0).abs() < 0.01);

        // Draft swatch never reseeds.
        let dsw = store.swatch_draft("new_col", Color::BLACK);
        dsw.hsv.set(Hsv::new(60.0, 1.0, 1.0));
        let dsw2 = store.swatch_draft("new_col", Color::WHITE);
        assert_eq!(dsw2.hsv.get_untracked().h, 60.0);
    }

    #[test]
    fn calendar_and_date_picker_slots_sync_and_preserve_drafts() {
        let store = StateStore::new();
        let d1 = CivilDate::new(2026, 6, 15).unwrap();
        let d2 = CivilDate::new(2026, 7, 20).unwrap();

        let cal = store.calendar("due", Some(d1));
        assert_eq!(cal.selected_untracked(), Some(d1));
        assert_eq!(
            store.calendar("due", Some(d2)).selected_untracked(),
            Some(d2)
        );

        let draft = store.calendar_draft("draft_cal", Some(d1));
        draft.set_selected(Some(d2));
        assert_eq!(
            store
                .calendar_draft("draft_cal", Some(d1))
                .selected_untracked(),
            Some(d2)
        );

        let r1 = DateRange::new(d1, d2);
        let rc = store.calendar_range("span", Some(r1));
        assert_eq!(rc.selected_range_untracked(), Some(r1));
        let rd = store.calendar_range_draft("span_draft", Some(d1), None);
        rd.set_range(Some(r1));
        assert_eq!(
            store
                .calendar_range_draft("span_draft", None, None)
                .selected_range_untracked(),
            Some(r1)
        );

        #[cfg(feature = "overlays")]
        {
            let dp = store.date_picker("start", Some(d1));
            assert_eq!(dp.get_untracked(), Some(d1));
            assert_eq!(
                store.date_picker("start", Some(d2)).get_untracked(),
                Some(d2)
            );

            let dpd = store.date_picker_draft("start_draft", Some(d1));
            dpd.set(Some(d2));
            assert_eq!(
                store
                    .date_picker_draft("start_draft", Some(d1))
                    .get_untracked(),
                Some(d2)
            );
        }
    }
}
