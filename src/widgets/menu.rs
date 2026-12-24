//! Menu widget for displaying a vertical list of actionable items.
//!
//! Provides `menu()`, `menu_item()`, `menu_separator()`, and `menu_section()`
//! for building standalone menus. Works inline, inside dropdowns, and in context
//! menus.
//!
//! # Example
//!
//! ```ignore
//! use lumina::{Key, Modifier, Shortcut};
//! use lumina_ui::widgets::{menu, menu_item, menu_separator, menu_section};
//!
//! let view = menu(vec![
//!     menu_item("Cut").shortcut(Shortcut::cut()).into(),
//!     menu_item("Copy").shortcut(Shortcut::copy()).into(),
//!     menu_item("Paste").shortcut(Shortcut::paste()).into(),
//!     menu_separator(),
//!     menu_section("Format"),
//!     menu_item("Bold").shortcut(Shortcut::new(Modifier::Primary, Key::B)).checked(true).into(),
//!     menu_item("Italic").shortcut(Shortcut::new(Modifier::Primary, Key::I)).into(),
//! ])
//! .build();
//! ```

use std::rc::Rc;
use std::time::Duration;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, Key, KeyEvent, Overflow, PointerEvent, Radius,
    Shortcut, Signal, Space, Style, StyleOverride, TimerHandle, Transition, View,
};

use lumina::Role;

use crate::icons::WidgetIcons;
use crate::theme::color_math::{Oklch, best_ink, composite_over};
use crate::theme::{StyledText, TextMetrics, Theme, ThemeContext};
use crate::widgets::icon::{IconSource, icon};

#[cfg(feature = "overlays")]
use crate::overlay::{Alignment, Dropdown};

#[cfg(feature = "overlays")]

thread_local! {

    /// Per-frame cache of submenu state, keyed by `(menu_id, item_index)`.
    ///
    /// Overlay content closures rebuild every frame, creating fresh
    /// `SubmenuState` signals each time. Without caching, hover/visibility
    /// signals reset to `false` on the next frame and submenus never open.
    ///
    /// The cache preserves `SubmenuState` across rebuilds so the same
    /// signals are reused. Entries are evicted when not looked up for one
    /// full frame (see [`gc_menu_caches`]).
    static SUBMENU_CACHE: RefCell<HashMap<(String, usize), Cached<SubmenuState>>> =
        RefCell::new(HashMap::new());

    /// Root-menu highlight signals by stable menu id, so a menu whose host
    /// is rebuilt every resolve (a select inside a modal) keeps the row the
    /// pointer is on instead of starting from `None` each frame.
    static HIGHLIGHT_CACHE: RefCell<HashMap<String, Cached<Signal<Option<usize>>>>> =
        RefCell::new(HashMap::new());

    /// Whether the menu with this stable id is open, for a trigger that owns
    /// its menu rather than taking a signal from its caller.
    static OPEN_CACHE: RefCell<HashMap<String, Cached<Signal<bool>>>> =
        RefCell::new(HashMap::new());
}

use std::cell::RefCell;
use std::collections::HashMap;

/// A cached value with the flag that keeps it alive.
struct Cached<T> {
    value: T,
    /// Set to `true` each time the entry is looked up. Cleared by
    /// [`gc_menu_caches`]. Entries that are still `false` after a full
    /// frame are evicted.
    touched: bool,
}

/// The entry for `key`, created by `make` on first use, marked as touched.
fn cached<K: Eq + std::hash::Hash, T: Clone>(
    cache: &mut HashMap<K, Cached<T>>,
    key: K,
    make: impl FnOnce() -> T,
) -> T {
    let entry = cache.entry(key).or_insert_with(|| Cached {
        value: make(),
        touched: true,
    });
    entry.touched = true;
    entry.value.clone()
}

/// Drops the entries no build touched since the last collection, and clears
/// the flags for the next one.
fn gc<K, T>(cache: &mut HashMap<K, Cached<T>>) {
    cache.retain(|_, entry| entry.touched);
    for entry in cache.values_mut() {
        entry.touched = false;
    }
}

/// The highlight signal for the menu with this stable id, created on first
/// use and kept while some build touches it each frame.
pub(crate) fn cached_highlight(menu_id: &str) -> Signal<Option<usize>> {
    HIGHLIGHT_CACHE.with(|cache| {
        cached(&mut cache.borrow_mut(), menu_id.to_owned(), || {
            Signal::new(None)
        })
    })
}

/// Whether the menu with this stable id is open.
///
/// A trigger that owns its menu — a [`menu_button`](super::menu_button) —
/// takes no open signal from its caller, so the state has to outlive the
/// build that made it: a fresh `Signal::new(false)` each build would shut the
/// menu the moment anything rebuilt the tree under it.
pub(crate) fn cached_open(menu_id: &str) -> Signal<bool> {
    OPEN_CACHE.with(|cache| {
        cached(&mut cache.borrow_mut(), menu_id.to_owned(), || {
            Signal::new(false)
        })
    })
}

/// Evicts cache entries no build touched since the last collection and
/// clears the touch flags.
///
/// Runs once per frame, from [`crate::reset_build_ids`]. A frame builds in
/// phases — the main tree, then each overlay's content in turn — and an
/// entry only one phase touches must survive the others, so the overlay
/// resolver's per-content counter reset never collects.
pub(crate) fn gc_menu_caches() {
    SUBMENU_CACHE.with(|cache| gc(&mut cache.borrow_mut()));
    HIGHLIGHT_CACHE.with(|cache| gc(&mut cache.borrow_mut()));
    OPEN_CACHE.with(|cache| gc(&mut cache.borrow_mut()));
}

/// Returns a cached `SubmenuState` for the given menu + item index,
/// creating a new one if no entry exists.
fn cached_submenu_state(menu_id: &str, item_index: usize) -> SubmenuState {
    SUBMENU_CACHE.with(|cache| {
        cached(
            &mut cache.borrow_mut(),
            (menu_id.to_owned(), item_index),
            || SubmenuState {
                key: format!("{menu_id}__submenu_{item_index}"),
                menu_id: format!("{menu_id}__sub_{item_index}"),
                visible: Signal::new(false),
                highlighted: Signal::new(None),
            },
        )
    })
}

/// Generates a deterministic ID for menu-related keys.
///
/// Counted per build cycle (reset via [`reset_menu_ids`]) and prefixed with
/// the enclosing component or overlay scope, like every generated key.
#[cfg(test)]
pub(crate) fn generate_menu_id(prefix: &str) -> String {
    super::generate_scoped_key(super::KeySpace::Menu, prefix)
}

/// Resets the menu ID counter for a new build cycle.
pub(crate) fn reset_menu_ids() {
    super::reset_scoped_keys(super::KeySpace::Menu);
}

// =============================================================================
// Navigation Helpers
// =============================================================================

/// Shared navigation state for keyboard interaction within a menu.
///
/// Created once in `Menu::build()` and cloned (cheaply, via Rc) into each
/// item's key-event closure so that Up/Down/Enter/Escape/Right/Left/type-ahead
/// all operate on the same highlighted index.
#[derive(Clone)]
pub(crate) struct NavState {
    highlighted: Signal<Option<usize>>,
    close_signal: Option<Signal<bool>>,
    selected_signal: Option<Signal<Option<usize>>>,
    on_select: Option<Rc<dyn Fn(usize, &str)>>,
    actionable_indices: Rc<Vec<usize>>,
    /// All labels indexed by position (empty string for separators/sections).
    all_labels: Rc<Vec<String>>,
    /// (index, label) pairs for actionable items only — used for type-ahead.
    typeahead_labels: Rc<Vec<(usize, String)>>,
    /// Per-entry action callbacks (None for separators/sections/items without actions).
    item_actions: Rc<Vec<Option<Rc<dyn Fn()>>>>,
    /// Per-entry submenu visibility signals (None for non-submenu items).
    submenu_signals: Rc<Vec<Option<Signal<bool>>>>,
    /// Per-entry submenu nav context for keyboard delegation into open submenus.
    submenu_nav: Rc<Vec<Option<SubmenuNav>>>,
    /// Whether this menu was built in an RTL direction context (flips Left/Right
    /// submenu open/close keys).
    rtl: bool,
}

/// Pre-computed navigation context for a child submenu, allowing the parent
/// menu's key handler to drive Up/Down/Enter/Escape inside the child without
/// needing focus transfer.
#[derive(Clone)]
struct SubmenuNav {
    highlighted: Signal<Option<usize>>,
    visible: Signal<bool>,
    actionable_indices: Rc<Vec<usize>>,
    all_labels: Rc<Vec<String>>,
    typeahead_labels: Rc<Vec<(usize, String)>>,
}

impl NavState {
    /// Build a NavState from menu entries and optional signals.
    ///
    /// Used by MenuBar and Select to pre-compute navigation context for
    /// menus that live in overlay trees (where key events can't reach
    /// the menu items directly).
    pub(crate) fn from_entries(
        entries: &[MenuEntry],
        highlighted: Signal<Option<usize>>,
        close_signal: Option<Signal<bool>>,
        selected_signal: Option<Signal<Option<usize>>>,
        on_select: Option<Rc<dyn Fn(usize, &str)>>,
    ) -> Self {
        let actionable_indices: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match e {
                MenuEntry::Item(item) if !item.disabled => Some(i),
                _ => None,
            })
            .collect();

        let all_labels: Vec<String> = entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item(item) => item.label.clone(),
                _ => String::new(),
            })
            .collect();

        let typeahead_labels: Vec<(usize, String)> = entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match e {
                MenuEntry::Item(item) if !item.disabled => Some((i, item.label.clone())),
                _ => None,
            })
            .collect();

        let item_actions: Vec<Option<Rc<dyn Fn()>>> = entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item(item) => item.action.clone(),
                _ => None,
            })
            .collect();

        let submenu_signals: Vec<Option<Signal<bool>>> = entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item(item) => item.submenu_state.as_ref().map(|s| s.visible.clone()),
                _ => None,
            })
            .collect();

        let submenu_nav: Vec<Option<SubmenuNav>> = entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item(item) => {
                    if let (Some(state), Some(children)) = (&item.submenu_state, &item.submenu) {
                        let child_actionable: Vec<usize> = children
                            .iter()
                            .enumerate()
                            .filter_map(|(i, ce)| match ce {
                                MenuEntry::Item(c) if !c.disabled => Some(i),
                                _ => None,
                            })
                            .collect();
                        let child_all_labels: Vec<String> = children
                            .iter()
                            .map(|ce| match ce {
                                MenuEntry::Item(c) => c.label.clone(),
                                _ => String::new(),
                            })
                            .collect();
                        let child_typeahead: Vec<(usize, String)> = children
                            .iter()
                            .enumerate()
                            .filter_map(|(i, ce)| match ce {
                                MenuEntry::Item(c) if !c.disabled => Some((i, c.label.clone())),
                                _ => None,
                            })
                            .collect();
                        Some(SubmenuNav {
                            highlighted: state.highlighted.clone(),
                            visible: state.visible.clone(),
                            actionable_indices: Rc::new(child_actionable),
                            all_labels: Rc::new(child_all_labels),
                            typeahead_labels: Rc::new(child_typeahead),
                        })
                    } else {
                        None
                    }
                }
                _ => None,
            })
            .collect();

        Self {
            highlighted,
            close_signal,
            selected_signal,
            on_select,
            actionable_indices: Rc::new(actionable_indices),
            all_labels: Rc::new(all_labels),
            typeahead_labels: Rc::new(typeahead_labels),
            item_actions: Rc::new(item_actions),
            submenu_signals: Rc::new(submenu_signals),
            submenu_nav: Rc::new(submenu_nav),
            rtl: crate::current_direction().is_rtl(),
        }
    }

    /// Handle a key event for menu navigation.
    ///
    /// This is the single source of truth for menu keyboard behavior.
    /// Called from menu item `on_key_down` handlers AND from external triggers
    /// (menu bar titles, select triggers) that need to drive navigation into
    /// a menu living in an overlay (which can't receive focus directly).
    pub(crate) fn handle_key(&self, key: Key) -> EventResult {
        let open_sub_key = if self.rtl { Key::Left } else { Key::Right };
        let close_sub_key = if self.rtl { Key::Right } else { Key::Left };

        // Check if a child submenu is currently open — delegate into it
        let highlighted_idx = self.highlighted.get();
        if let Some(idx) = highlighted_idx {
            let active_sub = self
                .submenu_nav
                .get(idx)
                .and_then(|s| s.as_ref())
                .filter(|s| s.visible.get_untracked());

            if let Some(sub) = active_sub {
                tracing::trace!(?key, parent = idx, "menu: delegating to submenu");
                match key {
                    Key::Down => {
                        let next = next_actionable(&sub.actionable_indices, sub.highlighted.get());
                        sub.highlighted.set(next);
                        return EventResult::Consume;
                    }
                    Key::Up => {
                        let prev = prev_actionable(&sub.actionable_indices, sub.highlighted.get());
                        sub.highlighted.set(prev);
                        return EventResult::Consume;
                    }
                    Key::Enter | Key::Space => {
                        if let Some(child_idx) = sub.highlighted.get() {
                            if let Some(ref s) = self.selected_signal {
                                s.set(Some(child_idx));
                            }
                            if let Some(ref f) = self.on_select {
                                let label = sub
                                    .all_labels
                                    .get(child_idx)
                                    .map(|s| s.as_str())
                                    .unwrap_or("");
                                f(child_idx, label);
                            }
                        }
                        sub.visible.set(false);
                        sub.highlighted.set(None);
                        if let Some(ref cs) = self.close_signal {
                            cs.set(false);
                        }
                        self.highlighted.set(None);
                        return EventResult::Consume;
                    }
                    k if k == close_sub_key || k == Key::Escape => {
                        tracing::debug!(?key, "menu: submenu closed");
                        sub.visible.set(false);
                        sub.highlighted.set(None);
                        return EventResult::Consume;
                    }
                    _ => {
                        if let Some(ch) = key_to_char(key) {
                            let next =
                                type_ahead_match(&sub.typeahead_labels, ch, sub.highlighted.get());
                            if next.is_some() {
                                sub.highlighted.set(next);
                                return EventResult::Consume;
                            }
                        }
                        return EventResult::Propagate;
                    }
                }
            }
        }

        // Normal (non-submenu-delegated) navigation
        match key {
            Key::Down => {
                let next = next_actionable(&self.actionable_indices, self.highlighted.get());
                self.highlighted.set(next);
                EventResult::Consume
            }
            Key::Up => {
                let prev = prev_actionable(&self.actionable_indices, self.highlighted.get());
                self.highlighted.set(prev);
                EventResult::Consume
            }
            Key::Enter | Key::Space => {
                if let Some(target) = self.highlighted.get() {
                    if let Some(ref s) = self.selected_signal {
                        s.set(Some(target));
                    }
                    if let Some(ref f) = self.on_select {
                        let label = self
                            .all_labels
                            .get(target)
                            .map(|s| s.as_str())
                            .unwrap_or("");
                        f(target, label);
                    }
                    if let Some(action) = self.item_actions.get(target).and_then(|a| a.as_ref()) {
                        action();
                    }
                    if let Some(ref cs) = self.close_signal {
                        cs.set(false);
                    }
                    self.highlighted.set(None);
                    EventResult::Consume
                } else {
                    EventResult::Propagate
                }
            }
            Key::Escape => {
                if let Some(ref cs) = self.close_signal {
                    cs.set(false);
                    self.highlighted.set(None);
                    EventResult::Consume
                } else {
                    EventResult::Propagate
                }
            }
            k if k == open_sub_key => {
                if let Some(target) = self.highlighted.get()
                    && let Some(Some(sub)) = self.submenu_nav.get(target)
                {
                    tracing::debug!(item = target, "menu: submenu opened");
                    if let Some(sv) = self.submenu_signals.get(target).and_then(|s| s.as_ref()) {
                        sv.set(true)
                    }
                    let first = sub.actionable_indices.first().copied();
                    sub.highlighted.set(first);
                    return EventResult::Consume;
                }
                EventResult::Propagate
            }
            k if k == close_sub_key => {
                // Propagate so the caller (e.g., menu bar) can handle title
                // switching. Submenu close is handled above in the active_sub
                // delegation, so this only runs when no submenu is active.
                EventResult::Propagate
            }
            _ => {
                if let Some(ch) = key_to_char(key) {
                    let next = type_ahead_match(&self.typeahead_labels, ch, self.highlighted.get());
                    if next.is_some() {
                        self.highlighted.set(next);
                        return EventResult::Consume;
                    }
                }
                EventResult::Propagate
            }
        }
    }
}

/// Returns the next actionable index after `current`, wrapping around.
fn next_actionable(indices: &[usize], current: Option<usize>) -> Option<usize> {
    if indices.is_empty() {
        return None;
    }
    match current {
        None => Some(indices[0]),
        Some(idx) => {
            let pos = indices.iter().position(|&i| i == idx);
            match pos {
                Some(p) if p + 1 < indices.len() => Some(indices[p + 1]),
                _ => Some(indices[0]),
            }
        }
    }
}

/// Returns the previous actionable index before `current`, wrapping around.
fn prev_actionable(indices: &[usize], current: Option<usize>) -> Option<usize> {
    if indices.is_empty() {
        return None;
    }
    match current {
        None => indices.last().copied(),
        Some(idx) => {
            let pos = indices.iter().position(|&i| i == idx);
            match pos {
                Some(0) => indices.last().copied(),
                Some(p) => Some(indices[p - 1]),
                None => indices.last().copied(),
            }
        }
    }
}

/// Returns the index of the next item whose label starts with `ch` (case-insensitive).
fn type_ahead_match(labels: &[(usize, String)], ch: char, current: Option<usize>) -> Option<usize> {
    let target = ch.to_lowercase().next()?;

    let start = current
        .and_then(|c| labels.iter().position(|(i, _)| *i == c).map(|p| p + 1))
        .unwrap_or(0);

    for offset in 0..labels.len() {
        let pos = (start + offset) % labels.len();
        let (idx, label) = &labels[pos];
        if let Some(first) = label.chars().next()
            && first.to_lowercase().next() == Some(target)
        {
            return Some(*idx);
        }
    }
    None
}

/// Maps a `Key` variant to its ASCII character for type-ahead matching.
fn key_to_char(key: Key) -> Option<char> {
    use Key::*;
    match key {
        A => Some('a'),
        B => Some('b'),
        C => Some('c'),
        D => Some('d'),
        E => Some('e'),
        F => Some('f'),
        G => Some('g'),
        H => Some('h'),
        I => Some('i'),
        J => Some('j'),
        K => Some('k'),
        L => Some('l'),
        M => Some('m'),
        N => Some('n'),
        O => Some('o'),
        P => Some('p'),
        Q => Some('q'),
        R => Some('r'),
        S => Some('s'),
        T => Some('t'),
        U => Some('u'),
        V => Some('v'),
        W => Some('w'),
        X => Some('x'),
        Y => Some('y'),
        Z => Some('z'),
        Num0 => Some('0'),
        Num1 => Some('1'),
        Num2 => Some('2'),
        Num3 => Some('3'),
        Num4 => Some('4'),
        Num5 => Some('5'),
        Num6 => Some('6'),
        Num7 => Some('7'),
        Num8 => Some('8'),
        Num9 => Some('9'),
        _ => None,
    }
}

// =============================================================================
// Menu Entry Types
// =============================================================================

/// A single entry in a menu (item, separator, or section header).
#[derive(Clone)]
#[non_exhaustive]
pub enum MenuEntry {
    /// An actionable menu item.
    Item(MenuItem),
    /// A horizontal divider between groups.
    Separator,
    /// A non-interactive section header for grouping items.
    Section {
        /// Section header text.
        label: String,
    },
}

/// An actionable menu item with optional shortcut, checkmark, and disabled state.
#[derive(Clone)]
pub struct MenuItem {
    pub(crate) key: Option<String>,
    pub(crate) label: String,
    pub(crate) shortcut: Option<Shortcut>,
    pub(crate) checked: Option<bool>,
    pub(crate) disabled: bool,
    pub(crate) submenu: Option<Vec<MenuEntry>>,
    /// Persistent submenu state that survives overlay content rebuilds.
    /// Created automatically when `.submenu()` is called.
    pub(crate) submenu_state: Option<SubmenuState>,
    /// Optional leading icon displayed before the label.
    pub(crate) icon: Option<IconSource>,
    /// Per-item action callback, invoked when this item is clicked.
    pub(crate) action: Option<Rc<dyn Fn()>>,
}

/// Persistent signals for submenu hover coordination.
///
/// These must live on `MenuItem` (not be created in `build_item()`) because
/// the overlay resolver rebuilds content each frame. Signals created inside
/// the content closure would be replaced by fresh `Signal::new(false)` values,
/// losing the hover state that triggered the submenu to open.
///
/// The `key` field provides a stable overlay key so the submenu overlay
/// persists across content rebuilds (allowing entry animations to complete).
#[derive(Clone)]
pub(crate) struct SubmenuState {
    key: String,
    menu_id: String,
    visible: Signal<bool>,
    highlighted: Signal<Option<usize>>,
}

/// What keeps a submenu open while the pointer is anywhere in it.
///
/// The parent row and the submenu share one pending-close timer: entering
/// either end cancels it, leaving either end schedules it. The pointer
/// travelling between them cancels, in the same batch, the close the crossing
/// just scheduled — so the pair stays open without anyone tracking *where* the
/// pointer is, and closes on its own once neither end is entered again within
/// the delay.
///
/// The submenu's end is its container, not its rows: hover covers a view's
/// whole subtree, so the container stays entered across its rows, separators
/// and padding, and is left only when the pointer leaves the submenu. A nested
/// submenu lives in a tree of its own, so entering it leaves every enclosing
/// submenu's container; its hold therefore carries the enclosing holds
/// (`within`), and holding or releasing it holds or releases them all.
#[derive(Clone)]
pub(crate) struct HoverHold {
    /// Timer key of the pending close for this submenu.
    close_key: String,
    visible: Signal<bool>,
    delay: Duration,
    /// The hold of the submenu this one opens from, if it is nested.
    enclosing: Option<Box<HoverHold>>,
}

impl HoverHold {
    fn for_submenu(state: &SubmenuState, delay: Duration) -> Self {
        Self {
            close_key: format!("close-submenu-{}", state.key),
            visible: state.visible.clone(),
            delay,
            enclosing: None,
        }
    }

    /// This hold, carrying the hold of the submenu it opens from.
    fn within(mut self, enclosing: Option<&HoverHold>) -> Self {
        self.enclosing = enclosing.cloned().map(Box::new);
        self
    }

    /// The pointer is on one end of the pair: whatever close is pending is
    /// off, here and in every enclosing submenu.
    fn hold(&self, timer: &Option<TimerHandle>) {
        if let Some(t) = timer {
            t.cancel(self.close_key.clone());
        }
        if let Some(enclosing) = &self.enclosing {
            enclosing.hold(timer);
        }
    }

    /// The pointer left one end. Without a timer there is no grace period, so
    /// the diagonal trip into the submenu cannot be made and it shuts at once.
    fn release(&self, timer: &Option<TimerHandle>) {
        match timer {
            Some(t) => {
                let visible = self.visible.clone();
                t.schedule(self.close_key.clone(), self.delay, move || {
                    visible.set(false)
                });
            }
            None => self.visible.set(false),
        }
        if let Some(enclosing) = &self.enclosing {
            enclosing.release(timer);
        }
    }
}

impl MenuItem {
    /// Sets a stable identity key for reactive menu diffing (for example on
    /// dynamic lists such as Open Recent whose entries insert, remove, or
    /// reorder).
    ///
    /// Unkeyed items match by position within their submenu; keyed items match
    /// by key so existing native menu items update in place instead of being
    /// torn down and rebuilt.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the accelerator for this item.
    ///
    /// The label is rendered with the platform's conventions (`⌘V` on macOS,
    /// `Ctrl+V` elsewhere). When this item is part of an
    /// [`AppBuilder::menu_bar`](crate::AppBuilder::menu_bar), the shortcut is
    /// also bound as a live accelerator on every platform (native key
    /// equivalent on macOS under `MenuBarStyle::Platform`, runner-dispatched
    /// elsewhere). Standalone `menu()` / inline `menu_bar()` widgets display
    /// the shortcut label only.
    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Sets an optional accelerator (`None` clears any shortcut label).
    pub fn shortcut_opt(mut self, shortcut: Option<Shortcut>) -> Self {
        self.shortcut = shortcut;
        self
    }

    /// Sets whether this item displays a checkmark prefix.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Sets the disabled state (grayed out, non-interactive).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Adds a leading icon to this menu item.
    ///
    /// The icon appears before the label, in a fixed-width column.
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Sets an action callback invoked when this item is clicked.
    ///
    /// Per-item actions fire in addition to the menu-level `on_select` callback.
    /// Prefer this over `on_select` index matching for non-fragile dispatch.
    pub fn action(mut self, f: impl Fn() + 'static) -> Self {
        self.action = Some(Rc::new(f));
        self
    }

    /// Attaches a submenu that opens when this item is hovered.
    ///
    /// A chevron indicator "›" is shown on the right side.
    /// The submenu appears to the right of this item.
    pub fn submenu(mut self, items: Vec<MenuEntry>) -> Self {
        self.submenu = Some(items);
        let base = super::claim_scoped_key(&format!("__submenu_{}", self.label), None);
        self.submenu_state = Some(SubmenuState {
            key: format!("{base}__trigger"),
            menu_id: format!("{base}__menu"),
            visible: Signal::new(false),
            highlighted: Signal::new(None),
        });
        self
    }
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        MenuEntry::Item(item)
    }
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
pub(crate) struct MenuThemeColors {
    // Container
    background: Color,
    background_gradient: Option<lumina::GradientDefinition>,
    border: Color,
    corner_radius: f32,
    border_width: f32,
    padding: f32,
    min_width: f32,
    shadow: f32,
    shadow_color: Color,
    glass_blur: f32,
    material: Option<lumina::Material>,

    // Items
    item_height: f32,
    item_padding: f32,
    item_radius: f32,
    highlight_inset: f32,
    item_hover: Color,
    hover_text: Color,
    selected_bg: Color,
    selected_text: Color,
    text: Color,
    disabled_text: Color,

    // Shortcut
    shortcut_color: Color,
    hover_shortcut_color: Color,
    selected_shortcut_color: Color,

    // Chevron
    chevron_color: Color,
    hover_chevron_color: Color,
    selected_chevron_color: Color,

    // Separator
    separator_height: f32,
    separator_color: Color,
    separator_inset: f32,
    separator_padding: f32,

    // Section
    section_font: TextMetrics,
    section_color: Color,
    section_padding_top: f32,

    // Checkmark
    checkmark_glyph: char,

    // Submenu hover timing
    submenu_open_delay: Duration,
    submenu_close_delay: Duration,

    // Typography
    font: TextMetrics,
}

impl MenuThemeColors {
    pub(crate) fn from_theme(theme: &dyn Theme) -> Self {
        theme.menu().debug_validate();
        let colors = theme.colors();
        let menu = theme.menu();

        let background = menu.background.unwrap_or(colors.surface_elevated);
        let item_hover = menu.hover_background.unwrap_or(colors.hover_overlay);
        let selected_bg = menu.selected_background.unwrap_or(colors.primary);
        let selected_text = menu.selected_text.unwrap_or(Color::WHITE);
        let shortcut_color = menu.shortcut_color.unwrap_or(colors.text_secondary);
        let selected_shortcut_color = menu
            .selected_shortcut_color
            .unwrap_or_else(|| selected_text.with_alpha(0.7));
        let chevron_color = menu.chevron_color.unwrap_or(shortcut_color);
        let selected_chevron_color = menu.selected_chevron_color.unwrap_or(selected_text);

        let hover_matches_selected = menu
            .hover_background
            .is_some_and(|hb| hb == selected_bg || hb == colors.primary);
        let hover_text = menu.hover_text.unwrap_or_else(|| {
            if hover_matches_selected {
                selected_text
            } else {
                let effective_bg = if background.alpha() > 0.001 {
                    background
                } else {
                    colors.background
                };
                let eff_hover = if item_hover.alpha() < 0.9999 {
                    composite_over(item_hover, effective_bg)
                } else {
                    item_hover
                };
                let bg_is_light = Oklch::from_color(effective_bg).l >= 0.72;
                let hover_is_light = Oklch::from_color(eff_hover).l >= 0.72;
                if bg_is_light == hover_is_light {
                    colors.text
                } else {
                    best_ink(eff_hover)
                }
            }
        });
        let hover_shortcut_color = menu.hover_shortcut_color.unwrap_or_else(|| {
            if hover_matches_selected && menu.hover_text.is_none() {
                selected_shortcut_color
            } else if hover_text == colors.text {
                shortcut_color
            } else {
                hover_text.with_alpha(0.7)
            }
        });
        let hover_chevron_color = menu.hover_chevron_color.unwrap_or_else(|| {
            if hover_matches_selected && menu.hover_text.is_none() {
                selected_chevron_color
            } else if hover_text == colors.text {
                chevron_color
            } else {
                hover_text
            }
        });

        Self {
            background,
            background_gradient: menu.background_gradient.clone(),
            border: menu.border_color.unwrap_or(colors.border),
            corner_radius: menu.corner_radius,
            border_width: menu.border_width,
            padding: menu.padding,
            min_width: menu.min_width,
            shadow: menu.shadow,
            shadow_color: menu.shadow_color,
            glass_blur: menu.glass_blur,
            material: menu.material.clone(),

            item_height: menu.item_height,
            item_padding: menu.item_padding,
            item_radius: menu.item_radius,
            highlight_inset: menu.highlight_inset,
            item_hover,
            hover_text,
            selected_bg,
            selected_text,
            text: colors.text,
            disabled_text: colors.text.with_alpha(0.4),

            shortcut_color,
            hover_shortcut_color,
            selected_shortcut_color,

            chevron_color,
            hover_chevron_color,
            selected_chevron_color,

            separator_height: menu.separator_height,
            separator_color: menu.separator_color.unwrap_or(colors.divider),
            separator_inset: menu.separator_inset,
            separator_padding: menu.separator_padding,

            section_font: theme.text_style(menu.section_text),
            section_color: menu.section_color.unwrap_or(colors.text_secondary),
            section_padding_top: menu.section_padding_top,

            checkmark_glyph: menu.checkmark_glyph,

            submenu_open_delay: theme.timing().normal,
            submenu_close_delay: theme.timing().slow,

            font: theme.text_style(menu.item_text),
        }
    }
}

// =============================================================================
// Menu Builder
// =============================================================================

/// A menu builder that creates a vertical list of items as a `View`.
///
/// Use `menu(items)` to create a builder, then configure and call `.build()`
/// to produce the `View`.
pub struct Menu {
    items: Vec<MenuEntry>,
    pub(crate) id: String,
    selected: Option<usize>,
    selected_signal: Option<Signal<Option<usize>>>,
    on_select: Option<Box<dyn Fn(usize, &str) + 'static>>,
    /// Signal set to `false` to close this menu (e.g. Escape or Left arrow in a submenu).
    close_signal: Option<Signal<bool>>,
    /// Keyboard-navigation and hover highlight index.
    ///
    /// `None` means this menu owns its highlight: [`Menu::build`] takes the
    /// signal cached under the menu's id, so the value survives the rebuild
    /// that painting a new highlight requires. A host that rebuilds the menu
    /// from its own content closure (MenuBar, Select, context menu, submenu)
    /// supplies the signal it keeps alive instead.
    pub(crate) highlighted: Option<Signal<Option<usize>>>,
    colors: Option<MenuThemeColors>,
    widget_icons: Option<WidgetIcons>,
    /// Set when this menu is a submenu's content: the hold its container
    /// takes, which a nested submenu opened from its rows carries.
    pub(crate) hold: Option<HoverHold>,
    /// Optional timer handle for hover-to-open/close delays on submenus.
    /// When `Some`, submenus open after ~200ms hover and close after ~300ms leave.
    /// When `None`, submenus open/close instantly (backward-compatible default).
    pub(crate) timer: Option<TimerHandle>,
}

impl Menu {
    fn new(items: Vec<MenuEntry>) -> Self {
        Self {
            items,
            id: super::claim_scoped_key("__menu", None),
            selected: None,
            selected_signal: None,
            on_select: None,
            close_signal: None,
            highlighted: None,
            hold: None,
            colors: None,
            widget_icons: None,
            timer: None,
        }
    }

    /// Creates a menu with pre-computed theme colors (used for submenus and Select).
    pub(crate) fn with_colors(items: Vec<MenuEntry>, colors: MenuThemeColors) -> Self {
        Self {
            items,
            id: super::claim_scoped_key("__menu", None),
            selected: None,
            selected_signal: None,
            on_select: None,
            close_signal: None,
            highlighted: None,
            hold: None,
            colors: Some(colors),
            widget_icons: None,
            timer: None,
        }
    }

    /// Sets pre-loaded SVG icons for widget chrome (checkmarks, submenu arrows).
    pub fn icons(mut self, icons: WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }

    /// Sets the theme for this menu.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(MenuThemeColors::from_theme(theme));
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Sets a stable menu ID that persists across content rebuilds.
    ///
    /// Used by overlay content closures to keep hover_style keys stable
    /// so hover/pressed visual states survive the resolver rebuilding
    /// the menu each frame.
    pub fn stable_id(mut self, id: String) -> Self {
        self.id = id;
        self
    }

    /// Sets a stable highlighted signal that persists across content rebuilds.
    ///
    /// Used alongside `stable_id` so keyboard navigation state survives
    /// overlay content rebuilds.
    pub fn stable_highlighted(mut self, signal: Signal<Option<usize>>) -> Self {
        self.highlighted = Some(signal);
        self
    }

    /// Sets the selected entry, painted with the theme's selection.
    ///
    /// The index counts every entry given to [`menu`], separators and section
    /// headers included, as [`on_select`](Self::on_select) reports it, so
    /// `items[index]` must be an item.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Binds a signal that tracks the selected item index.
    ///
    /// When an item is clicked, the signal is updated with the item's index.
    pub fn selected_signal(mut self, signal: &Signal<Option<usize>>) -> Self {
        self.selected_signal = Some(signal.clone());
        self.selected = signal.get_untracked();
        self
    }

    /// Sets a callback for when a menu item is selected.
    ///
    /// The callback receives the index and label of the selected item.
    pub fn on_select(mut self, handler: impl Fn(usize, &str) + 'static) -> Self {
        self.on_select = Some(Box::new(handler));
        self
    }

    /// Sets a signal that is set to `false` when the menu should close
    /// (e.g. Escape key, Left arrow in a submenu, or item activation).
    pub fn close_signal(mut self, signal: &Signal<bool>) -> Self {
        self.close_signal = Some(signal.clone());
        self
    }

    /// Sets a timer handle for hover-to-open/close delays on submenus.
    ///
    /// When set, submenus open after ~200ms of hovering the parent item and
    /// close after ~300ms of leaving both the parent item and the submenu.
    /// This prevents accidental flicker when moving the mouse across menu items.
    ///
    /// Without a timer handle, submenus open and close instantly.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let timer = state.timer_handle();
    /// menu(items).timer(timer).build()
    /// ```
    pub fn timer(mut self, handle: TimerHandle) -> Self {
        self.timer = Some(handle);
        self
    }

    /// Builds the menu `View`.
    pub fn build(self) -> View {
        let default_theme = ThemeContext::current_theme();
        let Self {
            items,
            id: menu_id,
            selected,
            selected_signal,
            on_select,
            close_signal,
            highlighted,
            colors,
            widget_icons,
            timer,
            hold,
        } = self;

        let tc = colors.unwrap_or_else(|| MenuThemeColors::from_theme(&*default_theme));
        let widget_icons = widget_icons.or_else(|| default_theme.widget_icons());

        // Resolve effective timer: explicit `.timer()` override, then ambient fallback
        let timer = timer.or_else(crate::current_timer);

        if timer.is_some() {
            tracing::trace!(
                menu_id = %menu_id,
                open_ms = tc.submenu_open_delay.as_millis(),
                close_ms = tc.submenu_close_delay.as_millis(),
                "menu built with hover delay timers"
            );
        }

        if let Some(index) = selected
            && !matches!(items.get(index), Some(MenuEntry::Item(_)))
        {
            tracing::warn!(
                index,
                "a menu's selection names no item; its index counts separators and section headers too"
            );
        }

        let on_select: Option<Rc<dyn Fn(usize, &str)>> = on_select.map(|f| Rc::from(f));

        // An inline menu's own highlight must outlive the rebuild that repaints
        // it, so it comes from the cache under the same id the item keys use.
        let highlighted = highlighted.unwrap_or_else(|| cached_highlight(&menu_id));

        let nav = NavState::from_entries(
            &items,
            highlighted,
            close_signal,
            selected_signal.clone(),
            on_select.clone(),
        );

        let mut views: Vec<View> = Vec::with_capacity(items.len());
        let inset = tc.highlight_inset;
        let menu_inner_radius = (tc.corner_radius - tc.border_width).max(0.0);
        let actionable_count = items
            .iter()
            .filter(|e| matches!(e, MenuEntry::Item(_)))
            .count();
        let _ = actionable_count; // used for a11y below

        // Track which actionable items are first/last for corner radius
        let first_actionable_idx = items.iter().position(|e| matches!(e, MenuEntry::Item(_)));
        let last_actionable_idx = items.iter().rposition(|e| matches!(e, MenuEntry::Item(_)));

        // Every row's label starts in one column: when any row has a check
        // mark or an icon, every row keeps its slot, as native menus do.
        let columns = LeadingColumns {
            check: items
                .iter()
                .any(|e| matches!(e, MenuEntry::Item(item) if item.checked.is_some())),
            icon: items
                .iter()
                .any(|e| matches!(e, MenuEntry::Item(item) if item.icon.is_some())),
        };

        for (i, entry) in items.iter().enumerate() {
            match entry {
                MenuEntry::Item(item) => {
                    let view = build_menu_item(
                        i,
                        item,
                        selected,
                        &selected_signal,
                        &on_select,
                        &tc,
                        inset,
                        menu_inner_radius,
                        i == first_actionable_idx.unwrap_or(usize::MAX),
                        i == last_actionable_idx.unwrap_or(usize::MAX),
                        columns,
                        &menu_id,
                        &nav,
                        widget_icons,
                        &timer,
                        hold.as_ref(),
                    );
                    views.push(view);
                }
                MenuEntry::Separator => {
                    views.push(build_separator(&tc));
                }
                MenuEntry::Section { label } => {
                    views.push(build_section_header(label, &tc));
                }
            }
        }

        // A theme material is the surface: its blur, fill and displacement
        // replace the style-level synthesis, so the background goes
        // transparent. The theme's border and shadow still apply, layered
        // onto the material, since a style border or shadow is ignored
        // once an inline material is set; a theme that wants the material's
        // own chrome declares them as zero.
        let mut menu_style = if let Some(theme_material) = tc.material.clone() {
            let mut material = theme_material;
            if tc.border_width > 0.0 {
                material = material.border(tc.border_width, tc.border);
            }
            if tc.shadow > 0.0 {
                material = material.shadow(tc.shadow, tc.shadow_color, [0.0, tc.shadow / 3.0]);
            }
            Style::new()
                .column()
                .min_width(tc.min_width)
                .background(Color::TRANSPARENT)
                .corner_radius(Radius::Px(tc.corner_radius))
                .overflow(Overflow::Hidden)
                .with_material(material)
        } else {
            let mut s = Style::new()
                .column()
                .gap(Space::Px(0.0))
                .min_width(tc.min_width)
                .background(tc.background)
                .border(tc.border_width, tc.border)
                .corner_radius(Radius::Px(tc.corner_radius))
                .overflow(Overflow::Hidden)
                .shadow(tc.shadow, tc.shadow_color, [0.0, tc.shadow / 3.0]);
            if let Some(gradient) = tc.background_gradient {
                // Painted over the background fill, inside the same rounded
                // SDF — border and shadow still come from the theme.
                s = s.inline_gradient(gradient);
            }
            if tc.glass_blur > 0.0 {
                s = s.backdrop(tc.glass_blur);
            }
            s
        };

        if tc.padding > 0.0 {
            menu_style = menu_style
                .padding_top(Space::Px(tc.padding))
                .padding_bottom(Space::Px(tc.padding));
        }

        let mut menu_view = View::new().style(menu_style).children(views);

        {
            menu_view = menu_view
                .role(Role::Menu)
                .label(format!("Menu, {} items", actionable_count));
        }

        menu_view
    }
}

impl From<Menu> for View {
    fn from(menu: Menu) -> Self {
        menu.build()
    }
}

// =============================================================================
// Internal Builders
// =============================================================================

/// The slots before a menu row's label that every row of the menu keeps.
#[derive(Clone, Copy)]
struct LeadingColumns {
    /// Some row can be checked.
    check: bool,
    /// Some row has an icon.
    icon: bool,
}

/// Width of a leading slot: room for a check mark or an icon at the menu's
/// type size, with a gap before the label.
const LEADING_SLOT_WIDTH: f32 = 20.0;

/// Builds a single actionable menu item view.
// Builds one menu row from its full context (theme, layout flags, nav state,
// icons). The parameters are this row's natural inputs; bagging them into a
// struct used at a single call site would add indirection, not clarity.
#[allow(clippy::too_many_arguments)]
fn build_menu_item(
    index: usize,
    item: &MenuItem,
    selected: Option<usize>,
    selected_signal: &Option<Signal<Option<usize>>>,
    on_select: &Option<Rc<dyn Fn(usize, &str)>>,
    tc: &MenuThemeColors,
    inset: f32,
    menu_inner_radius: f32,
    is_first: bool,
    is_last: bool,
    columns: LeadingColumns,
    menu_id: &str,
    nav: &NavState,
    widget_icons: Option<WidgetIcons>,
    timer: &Option<TimerHandle>,
    hold: Option<&HoverHold>,
) -> View {
    let is_selected = selected == Some(index);
    let is_disabled = item.disabled;
    let is_checked = item.checked.unwrap_or(false);
    let checkable = item.checked.is_some();
    // Tracked, like `submenu_open` below: a menu built inline in an app's
    // build closure repaints only when that closure re-runs, and this
    // dependency is the only thing that re-runs it. Overlay content builds
    // outside any tracking scope, where the read registers nothing and the
    // rebuild every resolve carries the new value instead.
    let is_highlighted = nav.highlighted.get() == Some(index);

    // Check if this item's submenu is currently open
    let submenu_open = item.submenu_state.as_ref().is_some_and(|s| s.visible.get());

    let open_delay = tc.submenu_open_delay;
    let close_delay = tc.submenu_close_delay;

    // Determine colors — submenu-open and highlighted (keyboard or mouse) items
    // get the hover highlight. `item_text` is Some only when we need to override
    // the default text color (selected, disabled, submenu-open, highlighted).
    let (item_bg, item_text): (Color, Option<Color>) = if is_selected && !is_disabled {
        (tc.selected_bg, Some(tc.selected_text))
    } else if is_disabled {
        (Color::TRANSPARENT, Some(tc.disabled_text))
    } else if submenu_open || is_highlighted {
        (tc.item_hover, Some(tc.hover_text))
    } else {
        (Color::TRANSPARENT, None)
    };

    // Item container style — set text_color for inheritance to children
    let mut item_style = Style::new()
        .height(tc.item_height)
        .row()
        .gap(Space::Px(0.0))
        .align(AlignItems::Center)
        .padding_inline(Space::Px(tc.item_padding))
        .background(item_bg)
        .text_color(item_text.unwrap_or(tc.text));

    if !is_disabled {
        item_style = item_style.cursor(CursorStyle::Pointer);
    }

    // Corner radius handling
    if inset > 0.0 {
        item_style = item_style
            .margin_inline(inset)
            .corner_radius(Radius::Px(tc.item_radius));
    } else {
        let r = tc.item_radius;
        if is_first && is_last {
            item_style = item_style.corner_radii([Radius::Px(menu_inner_radius); 4]);
        } else if is_first {
            let top = menu_inner_radius.max(r);
            item_style = item_style.corner_radii([
                Radius::Px(top),
                Radius::Px(top),
                Radius::Px(r),
                Radius::Px(r),
            ]);
        } else if is_last {
            let bot = menu_inner_radius.max(r);
            item_style = item_style.corner_radii([
                Radius::Px(r),
                Radius::Px(r),
                Radius::Px(bot),
                Radius::Px(bot),
            ]);
        } else if r > 0.0 {
            item_style = item_style.corner_radius(Radius::Px(r));
        }
    }

    // Build children
    let mut children: Vec<View> = Vec::new();

    if columns.check {
        let check_view = if is_checked {
            let color = item_text.unwrap_or(tc.text);
            let source = WidgetIcons::resolve(widget_icons, |i| i.checkmark, tc.checkmark_glyph);
            icon(source)
                .size(tc.font.size)
                .color(color)
                .build()
                .with_style(|s| s.width(LEADING_SLOT_WIDTH).pointer_events(false))
        } else {
            View::new().style(Style::new().width(LEADING_SLOT_WIDTH).pointer_events(false))
        };
        children.push(check_view);
    }

    if columns.icon {
        let icon_view = match item.icon {
            Some(icon_source) => icon(icon_source)
                .size(tc.font.size)
                .color(item_text.unwrap_or(tc.text))
                .build()
                .with_style(|s| {
                    s.width(LEADING_SLOT_WIDTH)
                        .align(AlignItems::Center)
                        .center()
                        .pointer_events(false)
                }),
            None => View::new().style(Style::new().width(LEADING_SLOT_WIDTH).pointer_events(false)),
        };
        children.push(icon_view);
    }

    // Label — inherits text_color from container (including hover overrides)
    let mut label_view = View::new()
        .text(&item.label)
        .truncate()
        .typography(tc.font)
        .style(Style::new().flex_grow(1.0).pointer_events(false));
    if let Some(color) = item_text {
        label_view = label_view.text_color(color);
    }
    children.push(label_view);

    // Shortcut text (right-aligned) — not shown for submenu items.
    // Uses theme-defined colors for both normal and highlighted states.
    if item.submenu.is_none()
        && let Some(ref shortcut) = item.shortcut
    {
        let shortcut_color = if is_selected {
            tc.selected_shortcut_color
        } else if submenu_open || is_highlighted {
            tc.hover_shortcut_color
        } else {
            tc.shortcut_color
        };
        children.push(
            View::new()
                .text(shortcut.display())
                .truncate()
                .typography(tc.font.with_size(tc.font.size - 1.0))
                .text_color(shortcut_color)
                .style(Style::new().margin_inline_start(24.0).pointer_events(false)),
        );
    }

    // Submenu chevron indicator (right-aligned)
    // Uses dedicated theme colors for normal and highlighted states
    if item.submenu.is_some() {
        let chevron_color = if is_selected {
            tc.selected_chevron_color
        } else if submenu_open || is_highlighted {
            tc.hover_chevron_color
        } else {
            tc.chevron_color
        };
        let chevron_source = WidgetIcons::resolve(widget_icons, |i| i.disclosure_right, '\u{203A}');
        let chevron_view = icon(chevron_source)
            .size(tc.font.size + 2.0)
            .color(chevron_color)
            .mirror_in_rtl(true)
            .build()
            .with_style(|s| s.margin_inline_start(12.0).pointer_events(false));
        children.push(chevron_view);
    }

    let mut view = View::new()
        .key(format!("{menu_id}/{index}"))
        .style(item_style)
        .animate_style_changes()
        .children(children);

    // Every hover responsibility of this row — the highlight, opening and
    // holding its own submenu — is attached as one enter and one leave,
    // because a later `on_mouse_enter` replaces an earlier one rather than
    // adding to it. Holding the submenu the row sits in is its container's job.
    if !is_disabled {
        let own_submenu = item
            .submenu
            .is_some()
            .then(|| cached_submenu_state(menu_id, index));
        let own_hold = own_submenu
            .as_ref()
            .map(|state| HoverHold::for_submenu(state, close_delay));
        let open_key = own_submenu
            .as_ref()
            .map(|state| format!("open-submenu-{}", state.key));

        let hl_enter = nav.highlighted.clone();
        let own_enter = own_hold.clone();
        let visible_enter = own_submenu.as_ref().map(|s| s.visible.clone());
        let open_enter = open_key.clone();
        let timer_enter = timer.clone();

        view = view.on_mouse_enter(move |_: &PointerEvent| {
            hl_enter.set(Some(index));
            // A pointer resting on a parent must not let its own child lapse.
            if let Some(ref h) = own_enter {
                h.hold(&timer_enter);
            }
            if let (Some(visible), Some(key)) = (&visible_enter, &open_enter) {
                match timer_enter {
                    Some(ref t) => {
                        let visible = visible.clone();
                        t.schedule(key.clone(), open_delay, move || visible.set(true));
                    }
                    None => visible.set(true),
                }
            }
            EventResult::Propagate
        });

        let hl_leave = nav.highlighted.clone();
        let own_leave = own_hold;
        let open_leave = open_key;
        let timer_leave = timer.clone();

        view = view.on_mouse_leave(move |_: &PointerEvent| {
            if hl_leave.get() == Some(index) {
                hl_leave.set(None);
            }
            if let Some(ref h) = own_leave {
                // A pending open is moot: the pointer is already gone.
                if let (Some(t), Some(key)) = (&timer_leave, &open_leave) {
                    t.cancel(key.clone());
                }
                h.release(&timer_leave);
            }
            EventResult::Propagate
        });
    }

    // Click handler
    if !is_disabled {
        let sig = selected_signal.clone();
        let cb = on_select.clone();
        let item_label = item.label.clone();
        let item_action = item.action.clone();
        let close_click = nav.close_signal.clone();
        let hl_click = nav.highlighted.clone();
        view = view.on_click(move || {
            if let Some(ref s) = sig {
                s.set(Some(index));
            }
            if let Some(ref f) = cb {
                f(index, &item_label);
            }
            if let Some(ref f) = item_action {
                f();
            }
            if let Some(ref cs) = close_click {
                cs.set(false);
            }
            hl_click.set(None);
        });
    }

    // Keyboard navigation and activation
    if !is_disabled {
        view = view.focusable(true).tab_index(0);

        let nav_k = nav.clone();
        view = view.on_key_down(move |e: &KeyEvent| {
            if let Some(key) = e.key() {
                nav_k.handle_key(key)
            } else {
                EventResult::Propagate
            }
        });
    }

    // Accessibility
    {
        view = view
            .role(Role::MenuItem)
            .label(&item.label)
            .a11y_selected(is_selected)
            .a11y_disabled(is_disabled);
        // Only a checkable item has a checked state to report; a plain
        // command is neither checked nor unchecked, even beside one that is.
        if checkable {
            view = view.a11y_checked(is_checked);
        }
        if item.submenu.is_some() {
            view = view.a11y_expanded(submenu_open);
        }
        if let Some(ref shortcut) = item.shortcut {
            view = view.a11y_keyboard_shortcut(shortcut.display());
        }
    }

    // Submenu: wrap item in Dropdown overlay (requires overlays feature)
    #[cfg(feature = "overlays")]
    if let Some(ref submenu_items) = item.submenu
        && !is_disabled
    {
        // Look up cached state so signals survive overlay content
        // rebuilds. Falls back to the MenuItem's own state (from
        // .submenu()) if present.
        let state = cached_submenu_state(menu_id, index);
        let submenu_visible = state.visible.clone();
        let submenu_entries = submenu_items.clone();
        let submenu_tc = tc.clone();

        // The same hold the row's handlers took above, from the submenu's end:
        // its container writes it, carrying the submenu this row sits in.
        let child_hold = HoverHold::for_submenu(&state, close_delay).within(hold);

        // Build submenu content: its container takes the hold's other end.
        let sv_content = submenu_visible.clone();
        let submenu_menu_id = state.menu_id.clone();
        let submenu_hl = state.highlighted.clone();
        let submenu_timer = timer.clone();
        let content_hold = child_hold.clone();
        let container_timer = timer.clone();

        view = Dropdown::new(&submenu_visible)
            .key(state.key)
            .trigger(view)
            .placement(Alignment::EndTop)
            .offset(0.0)
            .dismiss_on_outside(true)
            .dismiss_on_select(true)
            .blocks_pointer(false)
            .content(move || {
                let mut submenu = Menu::with_colors(submenu_entries.clone(), submenu_tc.clone());
                submenu.id = submenu_menu_id.clone();
                submenu.highlighted = Some(submenu_hl.clone());
                submenu.close_signal = Some(sv_content.clone());
                submenu.timer = submenu_timer.clone();
                submenu.hold = Some(content_hold.clone());

                // Hover covers the container's whole subtree, so it is entered
                // once when the pointer arrives anywhere in the submenu and
                // left once when the pointer leaves it.
                let enter_hold = content_hold.clone();
                let enter_timer = container_timer.clone();
                let leave_hold = content_hold.clone();
                let leave_timer = container_timer.clone();
                submenu
                    .build()
                    .on_mouse_enter(move |_: &PointerEvent| {
                        enter_hold.hold(&enter_timer);
                        EventResult::Propagate
                    })
                    .on_mouse_leave(move |_: &PointerEvent| {
                        leave_hold.release(&leave_timer);
                        EventResult::Propagate
                    })
            })
            .build();
    }

    view
}

/// Builds a separator line.
fn build_separator(tc: &MenuThemeColors) -> View {
    let line = View::new().style(
        Style::new()
            .width_percent(100.0)
            .height(tc.separator_height)
            .background(tc.separator_color)
            .pointer_events(false),
    );

    let mut container_style = Style::new()
        .padding_top(Space::Px(tc.separator_padding))
        .padding_bottom(Space::Px(tc.separator_padding))
        .pointer_events(false);

    if tc.separator_inset > 0.0 {
        container_style = container_style.padding_inline(Space::Px(tc.separator_inset));
    }

    View::new()
        .style(container_style)
        .child(line)
        .a11y_hidden(true)
}

/// Builds a section header label.
fn build_section_header(label: &str, tc: &MenuThemeColors) -> View {
    let mut style = Style::new()
        .height(tc.item_height)
        .align(AlignItems::Center)
        .padding_inline(Space::Px(tc.item_padding))
        .pointer_events(false);

    if tc.section_padding_top > 0.0 {
        style = style.padding_top(Space::Px(tc.section_padding_top));
    }

    if tc.highlight_inset > 0.0 {
        style = style.margin_inline(tc.highlight_inset);
    }

    let mut view = View::new()
        .text(label)
        .truncate()
        .typography(tc.section_font)
        .text_color(tc.section_color)
        .style(style);

    {
        view = view.role(Role::Label).label(label);
    }

    view
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a menu with the given entries.
///
/// Returns a `Menu` builder that can be configured and finalized with `.build()`.
///
/// # Example
///
/// ```ignore
/// use lumina::Shortcut;
/// use lumina_ui::widgets::{menu, menu_item, menu_separator};
///
/// let view = menu(vec![
///     menu_item("Cut").shortcut(Shortcut::cut()).into(),
///     menu_item("Copy").shortcut(Shortcut::copy()).into(),
///     menu_separator(),
///     menu_item("Paste").shortcut(Shortcut::paste()).into(),
/// ])
/// .build();
/// ```
pub fn menu(items: Vec<MenuEntry>) -> Menu {
    Menu::new(items)
}

/// Creates an actionable menu item.
///
/// Use builder methods to add shortcuts, checkmarks, or disabled state.
///
/// # Example
///
/// ```ignore
/// use lumina::{Key, Modifier, Shortcut};
/// use lumina_ui::widgets::menu_item;
///
/// let item = menu_item("Bold")
///     .shortcut(Shortcut::new(Modifier::Primary, Key::B))
///     .checked(true);
/// ```
pub fn menu_item(label: impl Into<String>) -> MenuItem {
    MenuItem {
        key: None,
        label: label.into(),
        shortcut: None,
        checked: None,
        disabled: false,
        submenu: None,
        submenu_state: None,
        icon: None,
        action: None,
    }
}

/// Returns the standard Edit menu entries (`Undo`, `Redo`, separator, `Cut`,
/// `Copy`, `Paste`, `Select All`), each dispatching its
/// [`StandardCommand`](lumina::StandardCommand) through
/// [`dispatch_command`](crate::dispatch_command).
///
fn menu_chrome_text(key: &str, fallback: &str) -> String {
    #[cfg(feature = "i18n")]
    if let Some(localized) = crate::i18n::try_t(key) {
        return localized;
    }
    #[cfg(not(feature = "i18n"))]
    let _ = key;
    fallback.to_string()
}

/// Returns the standard Edit menu entries (`Undo`, `Redo`, separator, `Cut`,
/// `Copy`, `Paste`, `Select All`) wired to [`dispatch_command`](crate::dispatch_command).
///
/// Useful when composing an application-specific Edit menu that keeps standard
/// responder-chain editing alongside domain commands (such as Duplicate, Find,
/// or Preferences).
pub fn edit_menu_entries() -> Vec<MenuEntry> {
    use lumina::StandardCommand;
    vec![
        menu_item(menu_chrome_text("lumina-menu-undo", "Undo"))
            .shortcut(Shortcut::undo())
            .action(|| crate::dispatch_command(StandardCommand::Undo))
            .into(),
        menu_item(menu_chrome_text("lumina-menu-redo", "Redo"))
            .shortcut(Shortcut::redo())
            .action(|| crate::dispatch_command(StandardCommand::Redo))
            .into(),
        menu_separator(),
        menu_item(menu_chrome_text("lumina-menu-cut", "Cut"))
            .shortcut(Shortcut::cut())
            .action(|| crate::dispatch_command(StandardCommand::Cut))
            .into(),
        menu_item(menu_chrome_text("lumina-menu-copy", "Copy"))
            .shortcut(Shortcut::copy())
            .action(|| crate::dispatch_command(StandardCommand::Copy))
            .into(),
        menu_item(menu_chrome_text("lumina-menu-paste", "Paste"))
            .shortcut(Shortcut::paste())
            .action(|| crate::dispatch_command(StandardCommand::Paste))
            .into(),
        menu_item(menu_chrome_text("lumina-menu-select-all", "Select All"))
            .shortcut(Shortcut::select_all())
            .action(|| crate::dispatch_command(StandardCommand::SelectAll))
            .into(),
    ]
}

/// Returns a standard Edit [`MenuBarItem`] wired to the focus responder chain.
///
/// Each item invokes [`dispatch_command`](crate::dispatch_command), delivering
/// [`StandardCommand`](lumina::StandardCommand) to the focused text field,
/// selectable text, list, or table first, and falling back to
/// [`AppBuilder::on_command`](crate::AppBuilder::on_command) when no view
/// consumes it.
pub fn edit_menu() -> MenuBarItem {
    menu_bar_item(
        menu_chrome_text("lumina-menu-edit", "Edit"),
        edit_menu_entries(),
    )
}

/// Creates a menu separator (horizontal divider).
pub fn menu_separator() -> MenuEntry {
    MenuEntry::Separator
}

/// Creates a non-interactive section header.
pub fn menu_section(label: impl Into<String>) -> MenuEntry {
    MenuEntry::Section {
        label: label.into(),
    }
}

// =============================================================================
// Menu Bar
// =============================================================================

/// A single menu in a menu bar, consisting of a title and its dropdown entries.
///
/// The title can be text (default) or an icon via [`MenuBarItem::icon()`].
/// Icon titles are especially useful in vertical menu bars where they create
/// a compact sidebar (similar to VS Code's activity bar).
#[derive(Clone)]
pub struct MenuBarItem {
    pub(crate) label: String,
    pub(crate) entries: Vec<MenuEntry>,
    pub(crate) title_icon: Option<IconSource>,
}

/// Creates a menu bar item with a title and dropdown entries.
///
/// # Example
///
/// ```ignore
/// use lumina::Shortcut;
/// use lumina_ui::widgets::{menu_bar_item, menu_item, menu_separator};
///
/// let file_menu = menu_bar_item("File", vec![
///     menu_item("New").shortcut(Shortcut::new_file()).into(),
///     menu_item("Open").shortcut(Shortcut::open()).into(),
///     menu_separator(),
///     menu_item("Save").shortcut(Shortcut::save()).into(),
/// ]);
/// ```
pub fn menu_bar_item(label: impl Into<String>, entries: Vec<MenuEntry>) -> MenuBarItem {
    MenuBarItem {
        label: label.into(),
        entries,
        title_icon: None,
    }
}

impl MenuBarItem {
    /// Sets an icon to display instead of the text label in the menu bar title.
    ///
    /// When set, the icon replaces the text in the title cell. The text label
    /// is still used for accessibility (screen readers) and as a tooltip.
    ///
    /// This is especially useful in vertical menu bars to create a compact
    /// icon sidebar (similar to VS Code's activity bar).
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::widgets::{menu_bar_item, menu_item, IconSource};
    ///
    /// let file_menu = menu_bar_item("File", vec![
    ///     menu_item("New").into(),
    ///     menu_item("Open").into(),
    /// ]).icon(IconSource::glyph('📁'));
    /// ```
    pub fn icon(mut self, source: IconSource) -> Self {
        self.title_icon = Some(source);
        self
    }
}

/// Theme color snapshot for menu bar rendering.
#[cfg(feature = "overlays")]
#[derive(Debug, Clone)]
struct MenuBarThemeColors {
    height: f32,
    background: Color,
    border_width: f32,
    border_color: Color,
    title_padding: f32,
    title_font: TextMetrics,
    title_color: Color,
    _active_background: Color,
    _active_text: Color,
    hover_background: Color,
    gap: f32,
    icon_size: f32,
    sidebar_width: f32,
    sidebar_icon_size: f32,
    focus_style: crate::theme::FocusIndicatorStyle,
    focus_width: f32,
    focus_color: Color,
    focus_offset: f32,
    /// The menu theme colors used for dropdown menus.
    menu_colors: MenuThemeColors,
}

#[cfg(feature = "overlays")]
impl MenuBarThemeColors {
    fn from_theme(theme: &dyn crate::theme::Theme) -> Self {
        theme.menu_bar().debug_validate();
        let colors = theme.colors();
        let bar = theme.menu_bar();
        let focus = theme.focus_ring();

        Self {
            height: bar.height,
            background: bar.background.unwrap_or(colors.surface),
            border_width: bar.border_width,
            border_color: bar.border_color.unwrap_or(colors.border),
            title_padding: bar.title_padding_horizontal,
            title_font: theme.text_style(bar.title_text),
            title_color: bar.title_color.unwrap_or(colors.text),
            _active_background: bar.active_background.unwrap_or(colors.primary),
            _active_text: bar.active_text.unwrap_or(Color::WHITE),
            hover_background: bar.hover_background.unwrap_or(colors.hover_overlay),
            gap: bar.gap,
            icon_size: bar.icon_size,
            sidebar_width: bar.sidebar_width,
            sidebar_icon_size: bar.sidebar_icon_size,
            focus_style: focus.style,
            focus_width: focus.width,
            focus_color: focus.color,
            focus_offset: focus.offset,
            menu_colors: MenuThemeColors::from_theme(theme),
        }
    }
}

/// Layout direction for a menu bar.
#[cfg(feature = "overlays")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuBarDirection {
    /// Horizontal menu bar (default). Titles arranged left-to-right,
    /// dropdowns open below. Left/Right arrows move between titles.
    Horizontal,
    /// Vertical menu bar (sidebar-style). Titles arranged top-to-bottom in
    /// square cells the theme's `sidebar_width` wide, the bar running the
    /// height of what it sits beside; dropdowns open to the right. Up/Down
    /// arrows move between titles.
    Vertical,
}

/// A menu bar builder that creates a horizontal (or vertical) row of menu titles.
///
/// Clicking a title opens its dropdown menu. While a menu is open, hovering
/// over other titles instantly switches to their menu ("armed" behavior).
///
/// Requires the `overlays` feature for dropdown positioning.
///
/// # Example
///
/// ```ignore
/// use lumina::Shortcut;
/// use lumina_ui::widgets::{menu_bar, menu_bar_item, menu_item, menu_separator};
///
/// let bar = menu_bar(vec![
///     menu_bar_item("File", vec![
///         menu_item("New").shortcut(Shortcut::new_file()).into(),
///         menu_item("Open").shortcut(Shortcut::open()).into(),
///         menu_separator(),
///         menu_item("Save").shortcut(Shortcut::save()).into(),
///     ]),
///     menu_bar_item("Edit", vec![
///         menu_item("Undo").shortcut(Shortcut::undo()).into(),
///         menu_item("Redo").shortcut(Shortcut::redo()).into(),
///     ]),
/// ])
/// .build();
/// ```
#[cfg(feature = "overlays")]
pub struct MenuBar {
    items: Vec<MenuBarItem>,
    direction: MenuBarDirection,
    colors: Option<MenuBarThemeColors>,
    timer: Option<TimerHandle>,
}

#[cfg(feature = "overlays")]
impl MenuBar {
    fn new(items: Vec<MenuBarItem>) -> Self {
        Self {
            items,
            direction: MenuBarDirection::Horizontal,
            colors: None,
            timer: None,
        }
    }

    /// Sets the layout direction.
    ///
    /// `Horizontal` (default) arranges titles left-to-right with dropdowns below.
    /// `Vertical` arranges titles top-to-bottom with dropdowns to the right.
    pub fn direction(mut self, direction: MenuBarDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Sets the theme for this menu bar and its dropdown menus.
    pub fn theme(mut self, theme: &dyn crate::theme::Theme) -> Self {
        self.colors = Some(MenuBarThemeColors::from_theme(theme));
        self
    }

    /// Sets a timer handle for hover-to-open/close delays on submenus.
    ///
    /// Propagated to all dropdown menus opened by this menu bar.
    /// See [`Menu::timer()`] for details.
    pub fn timer(mut self, handle: TimerHandle) -> Self {
        self.timer = Some(handle);
        self
    }

    /// Builds the menu bar `View`.
    pub fn build(self) -> View {
        use crate::overlay::{Alignment, DropdownRegistration, OverlayRegistration};

        let Self {
            items,
            direction,
            colors,
            timer,
        } = self;
        let tc = colors
            .unwrap_or_else(|| MenuBarThemeColors::from_theme(&*ThemeContext::current_theme()));
        // Resolve effective timer: explicit `.timer()` override, then ambient fallback
        let timer = timer.or_else(crate::current_timer);
        let n = items.len();
        let is_vertical = direction == MenuBarDirection::Vertical;

        // Direction-dependent keys: "primary" axis moves between titles,
        // "secondary" axis is unused at the bar level (handled by dropdown menus).
        let is_rtl = crate::current_direction().is_rtl();
        let key_prev = if is_vertical {
            Key::Up
        } else if is_rtl {
            Key::Right
        } else {
            Key::Left
        };
        let key_next = if is_vertical {
            Key::Down
        } else if is_rtl {
            Key::Left
        } else {
            Key::Right
        };

        // Dropdown placement: below for horizontal, to the right for vertical.
        let dropdown_placement = if is_vertical {
            Alignment::EndTop
        } else {
            Alignment::BottomStart
        };

        // Anchor each top-level menu on its label so adding or hiding a
        // conditional menu bar item never shifts open/highlight state onto
        // neighboring menus.
        let stable_ids: Vec<String> = items
            .iter()
            .map(|item| super::claim_scoped_key(&format!("__menu_bar_{}", item.label), None))
            .collect();
        let signals: Rc<Vec<Signal<bool>>> =
            Rc::new(stable_ids.iter().map(|id| cached_open(id)).collect());

        // First pass: build NavStates for all menus so any title can delegate
        // to any other menu's NavState (needed when Left/Right switches titles).
        struct MenuBarEntry {
            label: String,
            entries: Vec<MenuEntry>,
            title_icon: Option<IconSource>,
            nav: NavState,
            highlighted: Signal<Option<usize>>,
            close_visible: Signal<bool>,
            stable_menu_id: String,
        }

        let bar_entries: Vec<MenuBarEntry> = items
            .into_iter()
            .zip(stable_ids)
            .enumerate()
            .map(|(i, (bar_item, stable_menu_id))| {
                let visible = signals[i].clone();
                let highlighted = cached_highlight(&stable_menu_id);
                let nav = NavState::from_entries(
                    &bar_item.entries,
                    highlighted.clone(),
                    Some(visible.clone()),
                    None,
                    None,
                );
                MenuBarEntry {
                    label: bar_item.label,
                    entries: bar_item.entries,
                    title_icon: bar_item.title_icon,
                    nav,
                    highlighted,
                    close_visible: visible,
                    stable_menu_id,
                }
            })
            .collect();

        // Shared vec of all NavStates so any title's key handler can delegate
        let all_navs: Rc<Vec<NavState>> =
            Rc::new(bar_entries.iter().map(|e| e.nav.clone()).collect());

        let mut title_views: Vec<View> = Vec::with_capacity(n);

        for (i, bar_entry) in bar_entries.into_iter().enumerate() {
            // Build the title view — icon or text
            let mut title_view = if let Some(ref icon_source) = bar_entry.title_icon {
                let (cell, icon_size) = if is_vertical {
                    (tc.sidebar_width, tc.sidebar_icon_size)
                } else {
                    (tc.height, tc.icon_size)
                };
                let title_style = Style::new()
                    .width(cell)
                    .height(cell)
                    .align(AlignItems::Center)
                    .center()
                    .cursor(CursorStyle::Pointer);

                let icon_view = icon(*icon_source)
                    .size(icon_size)
                    .color(tc.title_color)
                    .build()
                    .with_style(|s| s.pointer_events(false));

                View::new().style(title_style).children(vec![icon_view])
            } else {
                // Text title (original behavior)
                let title_style = Style::new()
                    .height(tc.height)
                    .padding_inline(Space::Px(tc.title_padding))
                    .align(AlignItems::Center)
                    .center()
                    .cursor(CursorStyle::Pointer);

                View::new()
                    .text(&bar_entry.label)
                    .truncate()
                    .typography(tc.title_font)
                    .text_color(tc.title_color)
                    .style(title_style)
            };

            // Accessibility: when icon replaces text, set a11y label from the text
            if bar_entry.title_icon.is_some() {
                title_view = title_view.label(&bar_entry.label);
            }

            // Hover style
            title_view = title_view
                .hover_style(StyleOverride::new().background(tc.hover_background))
                .transition(Transition::SNAPPY);

            // Snapshot open state at pointer-down: non-blocking overlays run
            // outside-click dismissal on PointerUp *before* the main tree's
            // on_click, which would otherwise see `false` and immediately reopen
            // the menu the user just clicked to close.
            let was_open_at_press = Rc::new(std::cell::Cell::new(false));
            let sigs_down = signals.clone();
            let press_flag_down = was_open_at_press.clone();
            title_view = title_view.on_pointer_down(move |_: &PointerEvent| {
                press_flag_down.set(sigs_down[i].get());
                EventResult::Propagate
            });

            // Click handler: toggle this menu, close others
            let sigs_click = signals.clone();
            title_view = title_view.on_click(move || {
                let currently_open = was_open_at_press.replace(false) || sigs_click[i].get();
                for s in sigs_click.iter() {
                    s.set(false);
                }
                if !currently_open {
                    sigs_click[i].set(true);
                }
            });

            // Armed hover: if any menu is open and mouse enters this title, switch
            let sigs_hover = signals.clone();
            title_view = title_view.on_mouse_enter(move |_: &PointerEvent| {
                let any_open = sigs_hover.iter().any(|s| s.get());
                if any_open && !sigs_hover[i].get() {
                    for (j, s) in sigs_hover.iter().enumerate() {
                        s.set(j == i);
                    }
                }
                EventResult::Propagate
            });

            // Single unified key handler: menu nav delegation + title switching.
            // IMPORTANT: View::on_key_down replaces (not chains), so everything
            // must be in one closure.
            // Each title can delegate to ANY open menu's NavState via all_navs.
            let sigs_key = signals.clone();
            let navs = all_navs.clone();
            title_view = super::focus::focus_on_itself(
                title_view.focusable(true).tab_index(0),
                tc.focus_style,
                tc.focus_width,
                tc.focus_color,
                tc.focus_offset,
            )
            .on_key_down(move |e: &KeyEvent| {
                if let Some(key) = e.key() {
                    // Find which menu is currently open (if any)
                    let open_idx = sigs_key.iter().position(|s| s.get());

                    // Delegate into the open menu's NavState
                    if let Some(idx) = open_idx {
                        let result = navs[idx].handle_key(key);
                        if result != EventResult::Propagate {
                            return result;
                        }
                    }

                    // Title-level bar navigation (Left/Right or Up/Down for vertical)
                    // Use the open menu's index (not this title's index) so
                    // Left/Right cycle through all titles correctly even when
                    // focus stays on the originally-clicked title.
                    if let Some(oi) = open_idx {
                        if key == key_prev {
                            let prev = if oi == 0 { n - 1 } else { oi - 1 };
                            for (j, s) in sigs_key.iter().enumerate() {
                                s.set(j == prev);
                            }
                            return EventResult::Consume;
                        } else if key == key_next {
                            let next = if oi + 1 >= n { 0 } else { oi + 1 };
                            for (j, s) in sigs_key.iter().enumerate() {
                                s.set(j == next);
                            }
                            return EventResult::Consume;
                        }
                    }

                    match key {
                        Key::Enter | Key::Space => {
                            let currently_open = sigs_key[i].get();
                            for s in sigs_key.iter() {
                                s.set(false);
                            }
                            if !currently_open {
                                sigs_key[i].set(true);
                            }
                            EventResult::Consume
                        }
                        // With no menu open Escape is not the bar's; it
                        // goes on to the app.
                        Key::Escape if open_idx.is_some() => {
                            for s in sigs_key.iter() {
                                s.set(false);
                            }
                            EventResult::Consume
                        }
                        _ => EventResult::Propagate,
                    }
                } else {
                    EventResult::Propagate
                }
            });

            // Accessibility
            {
                // Tracked: opening a menu must change what the title reports,
                // and this read is what rebuilds it.
                title_view = title_view
                    .role(Role::MenuItem)
                    .label(&bar_entry.label)
                    .a11y_expanded(bar_entry.close_visible.get());
            }

            // Wrap in Dropdown overlay via manual OverlayRegistration
            let menu_colors = tc.menu_colors.clone();
            let entries = bar_entry.entries;
            let stable_menu_id = bar_entry.stable_menu_id;
            let menu_highlighted = bar_entry.highlighted;
            let close_visible = bar_entry.close_visible;
            let visible = signals[i].clone();
            let menu_timer = timer.clone();
            let content_fn: Rc<dyn Fn() -> View> = Rc::new(move || {
                let mut m = Menu::with_colors(entries.clone(), menu_colors.clone());
                m.id = stable_menu_id.clone();
                m.highlighted = Some(menu_highlighted.clone());
                m.close_signal = Some(close_visible.clone());
                m.timer = menu_timer.clone();
                m.build()
            });

            let registration = OverlayRegistration::Dropdown(DropdownRegistration {
                visible: visible.clone(),
                content: content_fn,
                placement: dropdown_placement,
                offset: 0.0,
                flip: true,
                dismiss_on_outside: true,
                dismiss_on_select: true,
                blocks_pointer: false,
                theme_scope: crate::theme::current_scoped_theme(),
            });

            title_view = title_view.user_data(registration);

            title_views.push(title_view);
        }

        // Build the bar container
        let mut bar_style = if is_vertical {
            // A sidebar runs the height of what it sits beside, whatever
            // that container's alignment.
            Style::new()
                .column()
                .width(tc.sidebar_width)
                .flex_shrink(0.0)
                .align_self(AlignItems::Stretch)
                .background(tc.background)
        } else {
            // A bar runs the width of the column it sits in.
            Style::new()
                .row()
                .height(tc.height)
                .flex_shrink(0.0)
                .align(AlignItems::Center)
                .align_self(AlignItems::Stretch)
                .background(tc.background)
        };

        if tc.border_width > 0.0 {
            bar_style = if is_vertical {
                bar_style.border_inline_end(tc.border_width, tc.border_color)
            } else {
                bar_style.border_bottom(tc.border_width, tc.border_color)
            };
        }

        bar_style = bar_style.gap(Space::Px(tc.gap));

        let mut bar_view = View::new().style(bar_style).children(title_views);

        {
            bar_view = bar_view
                .role(Role::Menu)
                .label(format!("Menu bar, {} menus", n));
        }

        bar_view
    }
}

#[cfg(feature = "overlays")]
impl From<MenuBar> for View {
    fn from(bar: MenuBar) -> Self {
        bar.build()
    }
}

/// Creates a menu bar with the given items.
///
/// Returns a `MenuBar` builder that can be configured and finalized with `.build()`.
///
/// Requires the `overlays` feature.
///
/// # Example
///
/// ```ignore
/// use lumina::Shortcut;
/// use lumina_ui::widgets::{menu_bar, menu_bar_item, menu_item, menu_separator};
///
/// let bar = menu_bar(vec![
///     menu_bar_item("File", vec![
///         menu_item("New").shortcut(Shortcut::new_file()).into(),
///         menu_item("Save").shortcut(Shortcut::save()).into(),
///     ]),
///     menu_bar_item("Edit", vec![
///         menu_item("Undo").shortcut(Shortcut::undo()).into(),
///     ]),
/// ])
/// .build();
/// ```
#[cfg(feature = "overlays")]
pub fn menu_bar(items: Vec<MenuBarItem>) -> MenuBar {
    MenuBar::new(items)
}

// =============================================================================
// ContextMenu Component
// =============================================================================

/// Builder for context menus (right-click menus).
///
/// Attaches a right-click handler to a trigger view that opens a menu
/// at the pointer position. The menu reuses the same `Menu` widget, so
/// all theming, keyboard navigation, and submenu support works.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::{ContextMenu, menu_item, menu_separator};
///
/// let view = ContextMenu::new()
///     .trigger(View::new().text("Right-click me"))
///     .items(vec![
///         menu_item("Cut").shortcut(Shortcut::cut()).into(),
///         menu_item("Copy").shortcut(Shortcut::copy()).into(),
///         menu_item("Paste").shortcut(Shortcut::paste()).into(),
///         menu_separator(),
///         menu_item("Select All").shortcut(Shortcut::select_all()).into(),
///     ])
///     .theme(&my_theme)
///     .build();
/// ```
#[cfg(feature = "overlays")]
pub struct ContextMenu {
    key: Option<String>,
    trigger: Option<View>,
    content: ContextMenuContent,
    placement: Alignment,
    offset: f32,
    flip: bool,
    dismiss_on_outside: bool,
    colors: Option<MenuThemeColors>,
    timer: Option<TimerHandle>,
    on_select: Option<Box<dyn Fn(usize, &str) + 'static>>,
    on_open: Option<Box<dyn Fn() + 'static>>,
}

#[cfg(feature = "overlays")]
enum ContextMenuContent {
    None,
    Items(Vec<MenuEntry>),
    Custom(Rc<dyn Fn() -> View>),
}

#[cfg(feature = "overlays")]
impl ContextMenu {
    /// Creates a new context menu builder.
    pub fn new() -> Self {
        Self {
            key: None,
            trigger: None,
            content: ContextMenuContent::None,
            placement: Alignment::BottomStart,
            offset: 0.0,
            flip: true,
            dismiss_on_outside: true,
            colors: None,
            timer: None,
            on_select: None,
            on_open: None,
        }
    }

    /// Sets a stable key for this context menu.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the trigger view (the view that receives right-click events).
    ///
    /// If not set, `build()` returns an empty `View`.
    pub fn trigger(mut self, view: View) -> Self {
        self.trigger = Some(view);
        self
    }

    /// Sets menu items for the context menu.
    ///
    /// Automatically creates a `Menu` with close-on-select behavior.
    /// The menu closes when an item is activated, Escape is pressed,
    /// or the user clicks outside.
    pub fn items(mut self, items: Vec<MenuEntry>) -> Self {
        self.content = ContextMenuContent::Items(items);
        self
    }

    /// Sets custom content for the context menu.
    ///
    /// For menu-style content, prefer `.items()` which auto-wires close behavior.
    pub fn content<F: Fn() -> View + 'static>(mut self, f: F) -> Self {
        self.content = ContextMenuContent::Custom(Rc::new(f));
        self
    }

    /// Sets the theme for the context menu.
    ///
    /// Applies both visual styling (from `MenuTheme`) and positioning
    /// defaults (from `ContextMenuTheme`). Per-instance `.placement()`,
    /// `.offset()`, and `.flip()` calls after `.theme()` override the
    /// theme defaults.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(MenuThemeColors::from_theme(theme));
        let ctx = theme.context_menu();
        self.placement = ctx.placement;
        self.offset = ctx.offset;
        self.flip = ctx.flip;
        self
    }

    /// Sets the preferred placement relative to the click position (default: BottomStart).
    ///
    /// `BottomStart` opens the menu down and to the right of the cursor.
    /// Use `BottomEnd` for RTL layouts, `EndTop` for a rightward menu, etc.
    pub fn placement(mut self, placement: Alignment) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the offset from the click position in pixels (default: 0.0).
    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    /// Sets whether to flip placement when clipped by the viewport (default: true).
    pub fn flip(mut self, flip: bool) -> Self {
        self.flip = flip;
        self
    }

    /// Sets whether clicking outside dismisses (default: true).
    pub fn dismiss_on_outside(mut self, dismiss: bool) -> Self {
        self.dismiss_on_outside = dismiss;
        self
    }

    /// Sets a timer handle for hover-to-open/close delays on submenus.
    ///
    /// Propagated to the menu created by `.items()`.
    /// See [`Menu::timer()`] for details.
    pub fn timer(mut self, handle: TimerHandle) -> Self {
        self.timer = Some(handle);
        self
    }

    /// Sets a callback for when a menu item is selected.
    ///
    /// The callback receives the index and label of the selected item.
    /// Only applies when using `.items()`. The index is the flat entry index
    /// (separators and sections occupy indices but are not selectable).
    pub fn on_select(mut self, handler: impl Fn(usize, &str) + 'static) -> Self {
        self.on_select = Some(Box::new(handler));
        self
    }

    /// Sets a callback invoked when the context menu opens (on right-click).
    ///
    /// Fires before the menu becomes visible. Useful for updating selection
    /// state or preparing menu content before display.
    pub fn on_open(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_open = Some(Box::new(handler));
        self
    }

    /// Builds the context menu container view.
    ///
    /// If no trigger was set, returns an empty `View`.
    /// If no content was set (or items is empty), returns the trigger unchanged.
    pub fn build(self) -> View {
        use crate::overlay::{ContextMenuRegistration, OverlayRegistration};

        let Some(trigger) = self.trigger else {
            tracing::warn!(
                "ContextMenu::build() called without .trigger() — context menu will not appear"
            );
            return View::new();
        };

        let visible = Signal::new(false);
        let position = Signal::new((0.0_f32, 0.0_f32));

        let content: Rc<dyn Fn() -> View> = match self.content {
            ContextMenuContent::Items(items) if items.is_empty() => {
                tracing::warn!(
                    "ContextMenu::build() called with empty items — context menu will not appear"
                );
                return trigger;
            }
            ContextMenuContent::None => {
                tracing::warn!(
                    "ContextMenu::build() called without .items() or .content() — context menu will not appear"
                );
                return trigger;
            }
            ContextMenuContent::Items(items) => {
                let close_signal = visible.clone();
                let colors = self.colors;
                let menu_timer = self.timer.or_else(crate::current_timer);
                let on_select: Option<Rc<dyn Fn(usize, &str)>> =
                    self.on_select.map(|f| Rc::from(f));
                // Stable ID anchored on the context menu's open signal so
                // hover_style keys and keyboard navigation state persist
                // across overlay content rebuilds regardless of siblings.
                let stable_id =
                    super::claim_scoped_key(&format!("__context_menu_{:?}", visible.id()), None);
                let stable_highlighted = Signal::new(None);
                Rc::new(move || {
                    let mut m = match colors {
                        Some(ref c) => Menu::with_colors(items.clone(), c.clone()),
                        None => menu(items.clone()),
                    };
                    m.id = stable_id.clone();
                    m.highlighted = Some(stable_highlighted.clone());
                    m.timer = menu_timer.clone();
                    if let Some(ref cb) = on_select {
                        let cb = cb.clone();
                        m = m.on_select(move |idx, label| cb(idx, label));
                    }
                    m.close_signal(&close_signal).build()
                })
            }
            ContextMenuContent::Custom(f) => f,
        };

        let registration = OverlayRegistration::ContextMenu(ContextMenuRegistration {
            visible: visible.clone(),
            position: position.clone(),
            content,
            placement: self.placement,
            offset: self.offset,
            flip: self.flip,
            dismiss_on_outside: self.dismiss_on_outside,
            theme_scope: crate::theme::current_scoped_theme(),
        });

        let on_open: Option<Rc<dyn Fn()>> = self.on_open.map(Rc::from);

        let trigger = match self.key {
            Some(k) => trigger.key(k),
            None => trigger,
        };
        trigger.user_data(registration).on_context_menu(move |e| {
            if let Some(ref cb) = on_open {
                cb();
            }
            position.set((e.x, e.y));
            visible.set(true);
            EventResult::Consume
        })
    }
}

#[cfg(feature = "overlays")]
impl Default for ContextMenu {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "overlays")]
impl From<ContextMenu> for View {
    fn from(menu: ContextMenu) -> Self {
        menu.build()
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;
    use lumina::Modifier;
    use lumina::ViewTree;
    use std::cell::Cell;

    /// Lays a built view out so rows can be looked up by key.
    fn laid_out(view: View) -> ViewTree {
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 600.0).expect("layout");
        tree
    }

    /// The background a menu row is painted with — the highlight, as rendered.
    fn row_background(tree: &ViewTree, menu_id: &str, index: usize) -> Color {
        row_style(tree, menu_id, index).background
    }

    /// The colour a menu row gives the text in it.
    fn row_text(tree: &ViewTree, menu_id: &str, index: usize) -> Option<Color> {
        row_style(tree, menu_id, index).text_color
    }

    fn row_style<'t>(tree: &'t ViewTree, menu_id: &str, index: usize) -> &'t Style {
        let key = format!("{menu_id}/{index}");
        let id = tree
            .find_view_by_key(&key)
            .unwrap_or_else(|| panic!("no menu row keyed {key}"));
        tree.get_style(id).expect("row style")
    }

    #[test]
    fn submenu_delays_come_from_the_theme() {
        // The snapshot is the only path a theme's timing has into the schedule
        // sites; this fails if either goes back to a literal.
        let mut theme = crate::theme::DefaultTheme::new();
        theme.timing.normal = Duration::from_millis(137);
        theme.timing.slow = Duration::from_millis(421);

        let tc = MenuThemeColors::from_theme(&theme);

        assert_eq!(tc.submenu_open_delay, Duration::from_millis(137));
        assert_eq!(tc.submenu_close_delay, Duration::from_millis(421));
    }

    #[test]
    fn menu_creates_view() {
        let view = menu(vec![
            menu_item("Cut").into(),
            menu_item("Copy").into(),
            menu_item("Paste").into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_with_shortcuts() {
        let view = menu(vec![
            menu_item("Cut").shortcut(Shortcut::cut()).into(),
            menu_item("Copy").shortcut(Shortcut::copy()).into(),
            menu_item("Paste").shortcut(Shortcut::paste()).into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_with_separators() {
        let view = menu(vec![
            menu_item("Undo").into(),
            menu_item("Redo").into(),
            menu_separator(),
            menu_item("Cut").into(),
            menu_item("Copy").into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_with_sections() {
        let view = menu(vec![
            menu_section("Editing"),
            menu_item("Cut").into(),
            menu_item("Copy").into(),
            menu_separator(),
            menu_section("Format"),
            menu_item("Bold").into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_with_checked_items() {
        let view = menu(vec![
            menu_item("Bold").checked(true).into(),
            menu_item("Italic").checked(false).into(),
            menu_item("Underline").checked(true).into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_with_disabled_items() {
        let view = menu(vec![
            menu_item("Cut").into(),
            menu_item("Paste").disabled(true).into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_with_selected() {
        let view = menu(vec![
            menu_item("Red").into(),
            menu_item("Green").into(),
            menu_item("Blue").into(),
        ])
        .selected(Some(1))
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_with_signal() {
        let sig = Signal::new(Some(0usize));
        let view = menu(vec![
            menu_item("A").into(),
            menu_item("B").into(),
            menu_item("C").into(),
        ])
        .selected_signal(&sig)
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_on_select_callback() {
        use std::cell::Cell;

        let called = Rc::new(Cell::new(false));
        let called_clone = called.clone();
        let _view = menu(vec![menu_item("A").into(), menu_item("B").into()])
            .on_select(move |_idx, _label| {
                called_clone.set(true);
            })
            .build();
        assert!(!called.get()); // Not called during build
    }

    #[test]
    fn menu_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = menu(vec![menu_item("A").into(), menu_item("B").into()])
            .theme(&dark)
            .build();
        let _ = view.id();
    }

    #[test]
    fn menu_with_dark_theme_scope() {
        let view = crate::theme::with_dark_theme(|| menu(vec![menu_item("A").into()]).build());
        let _ = view.id();
    }

    #[test]
    fn menu_converts_to_view() {
        let _view: View = menu(vec![menu_item("X").into(), menu_item("Y").into()]).into();
    }

    #[test]
    fn menu_empty() {
        let view = menu(vec![]).build();
        let _ = view.id();
    }

    #[test]
    fn menu_item_builder_chain() {
        let item = menu_item("Format")
            .shortcut(Shortcut::find())
            .checked(true)
            .disabled(false);
        assert_eq!(item.label, "Format");
        assert_eq!(item.shortcut, Some(Shortcut::find()));
        assert_eq!(item.checked, Some(true));
        assert!(!item.disabled);
    }

    #[test]
    fn menu_separator_entry() {
        let entry = menu_separator();
        assert!(matches!(entry, MenuEntry::Separator));
    }

    #[test]
    fn menu_section_entry() {
        let entry = menu_section("Edit");
        assert!(matches!(entry, MenuEntry::Section { label } if label == "Edit"));
    }

    #[test]
    fn menu_mixed_all_features() {
        let view = menu(vec![
            menu_section("File"),
            menu_item("New").shortcut(Shortcut::new_file()).into(),
            menu_item("Open").shortcut(Shortcut::open()).into(),
            menu_separator(),
            menu_section("Edit"),
            menu_item("Cut").shortcut(Shortcut::cut()).into(),
            menu_item("Copy").shortcut(Shortcut::copy()).into(),
            menu_item("Paste")
                .shortcut(Shortcut::paste())
                .disabled(true)
                .into(),
            menu_separator(),
            menu_item("Auto-Save").checked(true).into(),
            menu_item("Line Numbers").checked(false).into(),
        ])
        .selected(Some(1))
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_item_with_submenu() {
        let view = menu(vec![
            menu_item("File")
                .submenu(vec![
                    menu_item("New").into(),
                    menu_item("Open").into(),
                    menu_item("Save").into(),
                ])
                .into(),
            menu_item("Edit")
                .submenu(vec![
                    menu_item("Cut").into(),
                    menu_item("Copy").into(),
                    menu_item("Paste").into(),
                ])
                .into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_item_with_nested_submenu() {
        let view = menu(vec![
            menu_item("Format")
                .submenu(vec![
                    menu_item("Font")
                        .submenu(vec![menu_item("Bold").into(), menu_item("Italic").into()])
                        .into(),
                    menu_item("Size")
                        .submenu(vec![
                            menu_item("Small").into(),
                            menu_item("Medium").into(),
                            menu_item("Large").into(),
                        ])
                        .into(),
                ])
                .into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_submenu_with_separators() {
        let view = menu(vec![
            menu_item("View")
                .submenu(vec![
                    menu_item("Sidebar").checked(true).into(),
                    menu_item("Toolbar").checked(true).into(),
                    menu_separator(),
                    menu_item("Full Screen").into(),
                ])
                .into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_disabled_submenu_item() {
        let view = menu(vec![
            menu_item("Recent")
                .disabled(true)
                .submenu(vec![menu_item("File 1").into()])
                .into(),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_submenu_has_chevron() {
        let item = menu_item("Open Recent").submenu(vec![menu_item("File 1").into()]);
        assert!(item.submenu.is_some());
        assert_eq!(item.label, "Open Recent");
    }

    // =========================================================================
    // MenuBarItem tests (always available)
    // =========================================================================

    #[test]
    fn menu_bar_item_builder() {
        let item = menu_bar_item(
            "File",
            vec![menu_item("New").into(), menu_item("Open").into()],
        );
        assert_eq!(item.label, "File");
        assert_eq!(item.entries.len(), 2);
    }

    #[test]
    fn menu_bar_item_empty() {
        let item = menu_bar_item("Help", vec![]);
        assert_eq!(item.label, "Help");
        assert!(item.entries.is_empty());
    }

    // =========================================================================
    // MenuBar tests (requires overlays)
    // =========================================================================

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_creates_view() {
        let view = menu_bar(vec![
            menu_bar_item(
                "File",
                vec![menu_item("New").into(), menu_item("Open").into()],
            ),
            menu_bar_item("Edit", vec![menu_item("Undo").into()]),
        ])
        .build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_dark_theme() {
        let view = crate::theme::with_dark_theme(|| {
            menu_bar(vec![menu_bar_item("File", vec![menu_item("New").into()])]).build()
        });
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_custom_theme() {
        let theme = ObsidianTheme::new();
        let view = menu_bar(vec![menu_bar_item(
            "View",
            vec![menu_item("Sidebar").checked(true).into()],
        )])
        .theme(&theme)
        .build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_empty() {
        let view = menu_bar(vec![]).build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_single_item() {
        let view = menu_bar(vec![menu_bar_item("Help", vec![menu_item("About").into()])]).build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_converts_to_view() {
        let _view: View =
            menu_bar(vec![menu_bar_item("File", vec![menu_item("New").into()])]).into();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_with_full_menus() {
        let view = menu_bar(vec![
            menu_bar_item(
                "File",
                vec![
                    menu_item("New").shortcut(Shortcut::new_file()).into(),
                    menu_item("Open").shortcut(Shortcut::open()).into(),
                    menu_separator(),
                    menu_item("Save").shortcut(Shortcut::save()).into(),
                    menu_item("Save As...")
                        .shortcut(Shortcut::with_modifiers(
                            [Modifier::Primary, Modifier::Shift],
                            Key::S,
                        ))
                        .into(),
                ],
            ),
            menu_bar_item(
                "Edit",
                vec![
                    menu_item("Undo").shortcut(Shortcut::undo()).into(),
                    menu_item("Redo")
                        .shortcut(Shortcut::redo())
                        .disabled(true)
                        .into(),
                    menu_separator(),
                    menu_section("Clipboard"),
                    menu_item("Cut").shortcut(Shortcut::cut()).into(),
                    menu_item("Copy").shortcut(Shortcut::copy()).into(),
                    menu_item("Paste").shortcut(Shortcut::paste()).into(),
                ],
            ),
            menu_bar_item(
                "View",
                vec![
                    menu_item("Sidebar").checked(true).into(),
                    menu_item("Toolbar").checked(true).into(),
                    menu_separator(),
                    menu_item("Full Screen").into(),
                ],
            ),
        ])
        .build();
        let _ = view.id();
    }

    #[test]
    fn menu_item_with_icon() {
        let item = menu_item("Settings").icon(IconSource::glyph('⚙'));
        assert!(item.icon.is_some());
    }

    #[test]
    fn menu_item_icon_default_none() {
        let item = menu_item("Plain");
        assert!(item.icon.is_none());
    }

    // =========================================================================
    // MenuBarItem icon title tests
    // =========================================================================

    #[test]
    fn menu_bar_item_default_no_icon() {
        let item = menu_bar_item("File", vec![menu_item("New").into()]);
        assert!(item.title_icon.is_none());
        assert_eq!(item.label, "File");
    }

    #[test]
    fn menu_bar_item_with_icon() {
        let item =
            menu_bar_item("File", vec![menu_item("New").into()]).icon(IconSource::glyph('📁'));
        assert!(item.title_icon.is_some());
        assert_eq!(item.label, "File"); // label preserved for a11y
    }

    #[test]
    fn menu_bar_item_icon_replaces_previous() {
        let item = menu_bar_item("File", vec![])
            .icon(IconSource::glyph('📁'))
            .icon(IconSource::glyph('📂'));
        match item.title_icon {
            Some(IconSource::Glyph(ch)) => assert_eq!(ch, '📂'),
            _ => panic!("expected glyph icon"),
        }
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_vertical_with_icons() {
        let view = menu_bar(vec![
            menu_bar_item("Explorer", vec![menu_item("Open File").into()])
                .icon(IconSource::glyph('📁')),
            menu_bar_item("Search", vec![menu_item("Find in Files").into()])
                .icon(IconSource::glyph('🔍')),
            menu_bar_item("Source Control", vec![menu_item("Commit").into()])
                .icon(IconSource::glyph('⎇')),
        ])
        .direction(MenuBarDirection::Vertical)
        .build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_horizontal_with_icons() {
        // Icons also work in horizontal mode
        let view = menu_bar(vec![
            menu_bar_item("File", vec![menu_item("New").into()]).icon(IconSource::glyph('📄')),
        ])
        .build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_mixed_text_and_icon_titles() {
        // Mix of text and icon titles in the same bar
        let view = menu_bar(vec![
            menu_bar_item("File", vec![menu_item("New").into()]).icon(IconSource::glyph('📁')),
            menu_bar_item("Edit", vec![menu_item("Undo").into()]), // text title
            menu_bar_item("View", vec![menu_item("Sidebar").into()]).icon(IconSource::glyph('👁')),
        ])
        .direction(MenuBarDirection::Vertical)
        .build();
        let _ = view.id();
    }

    // =========================================================================
    // Navigation helper tests
    // =========================================================================

    #[test]
    fn next_actionable_from_none() {
        let indices = vec![0, 2, 4];
        assert_eq!(next_actionable(&indices, None), Some(0));
    }

    #[test]
    fn next_actionable_advances() {
        let indices = vec![0, 2, 4];
        assert_eq!(next_actionable(&indices, Some(0)), Some(2));
        assert_eq!(next_actionable(&indices, Some(2)), Some(4));
    }

    #[test]
    fn next_actionable_wraps() {
        let indices = vec![0, 2, 4];
        assert_eq!(next_actionable(&indices, Some(4)), Some(0));
    }

    #[test]
    fn next_actionable_empty() {
        let indices: Vec<usize> = vec![];
        assert_eq!(next_actionable(&indices, None), None);
    }

    #[test]
    fn prev_actionable_from_none() {
        let indices = vec![0, 2, 4];
        assert_eq!(prev_actionable(&indices, None), Some(4));
    }

    #[test]
    fn prev_actionable_retreats() {
        let indices = vec![0, 2, 4];
        assert_eq!(prev_actionable(&indices, Some(4)), Some(2));
        assert_eq!(prev_actionable(&indices, Some(2)), Some(0));
    }

    #[test]
    fn prev_actionable_wraps() {
        let indices = vec![0, 2, 4];
        assert_eq!(prev_actionable(&indices, Some(0)), Some(4));
    }

    #[test]
    fn type_ahead_finds_match() {
        let labels = vec![
            (0, "Apple".to_string()),
            (2, "Banana".to_string()),
            (4, "Cherry".to_string()),
        ];
        assert_eq!(type_ahead_match(&labels, 'b', None), Some(2));
        assert_eq!(type_ahead_match(&labels, 'c', None), Some(4));
    }

    #[test]
    fn type_ahead_case_insensitive() {
        let labels = vec![(0, "apple".to_string()), (1, "Banana".to_string())];
        assert_eq!(type_ahead_match(&labels, 'A', None), Some(0));
        assert_eq!(type_ahead_match(&labels, 'B', None), Some(1));
    }

    #[test]
    fn type_ahead_wraps_around() {
        let labels = vec![
            (0, "Apple".to_string()),
            (1, "Avocado".to_string()),
            (2, "Banana".to_string()),
        ];
        // Starting after Avocado, wraps to Apple
        assert_eq!(type_ahead_match(&labels, 'a', Some(1)), Some(0));
    }

    #[test]
    fn type_ahead_no_match() {
        let labels = vec![(0, "Apple".to_string()), (1, "Banana".to_string())];
        assert_eq!(type_ahead_match(&labels, 'z', None), None);
    }

    #[test]
    fn key_to_char_letters() {
        assert_eq!(key_to_char(Key::A), Some('a'));
        assert_eq!(key_to_char(Key::Z), Some('z'));
    }

    #[test]
    fn key_to_char_numbers() {
        assert_eq!(key_to_char(Key::Num0), Some('0'));
        assert_eq!(key_to_char(Key::Num9), Some('9'));
    }

    #[test]
    fn key_to_char_non_alphanumeric() {
        assert_eq!(key_to_char(Key::Enter), None);
        assert_eq!(key_to_char(Key::Escape), None);
        assert_eq!(key_to_char(Key::Up), None);
    }

    #[test]
    fn menu_with_close_signal() {
        let close = Signal::new(true);
        let view = menu(vec![menu_item("A").into(), menu_item("B").into()])
            .close_signal(&close)
            .build();
        let _ = view.id();
    }

    #[test]
    fn menu_highlighted_paints_the_highlighted_row() {
        let tc = MenuThemeColors::from_theme(&*ThemeContext::current_theme());
        let mut m = menu(vec![
            menu_item("First").into(),
            menu_item("Second").into(),
            menu_item("Third").into(),
        ]);
        m.highlighted = Some(Signal::new(Some(1usize)));
        let menu_id = m.id.clone();
        let tree = laid_out(m.build());

        assert_eq!(row_background(&tree, &menu_id, 0), Color::TRANSPARENT);
        assert_eq!(row_background(&tree, &menu_id, 1), tc.item_hover);
        assert_eq!(row_background(&tree, &menu_id, 2), Color::TRANSPARENT);
        // The text over the highlight takes the colour that reads on it.
        assert_eq!(row_text(&tree, &menu_id, 0), Some(tc.text));
        assert_eq!(row_text(&tree, &menu_id, 1), Some(tc.hover_text));
        assert_eq!(row_text(&tree, &menu_id, 2), Some(tc.text));
    }

    #[test]
    fn menu_hover_keeps_normal_ink_on_surface_and_tint_fills() {
        use crate::theme::{BreezeTheme, DefaultTheme, color_math::contrast_ratio};

        // Breeze Light uses a translucent accent wash over white for hover while
        // `selected_text` is white for the solid accent selection fill.
        let breeze_light = BreezeTheme::new();
        let bl = MenuThemeColors::from_theme(&breeze_light);
        assert_eq!(bl.hover_text, breeze_light.colors().text);
        assert_eq!(bl.hover_shortcut_color, bl.shortcut_color);
        assert_eq!(bl.hover_chevron_color, bl.chevron_color);
        let eff_bl = composite_over(bl.item_hover, bl.background);
        assert!(
            contrast_ratio(bl.hover_text, eff_bl) >= 4.5,
            "Breeze Light hover text must remain legible over its translucent hover fill"
        );

        let breeze_dark = BreezeTheme::dark();
        let bd = MenuThemeColors::from_theme(&breeze_dark);
        assert_eq!(bd.hover_text, breeze_dark.colors().text);
        assert_eq!(bd.hover_shortcut_color, bd.shortcut_color);
        assert_eq!(bd.hover_chevron_color, bd.chevron_color);

        // Dark menu with a dark neutral hover surface, bright accent selection,
        // and dark selected_text must keep light text on hover even when
        // `hover_text` is left None.
        let mut dark_surface = DefaultTheme::new();
        dark_surface.colors.background = Color::hex(0x2A2825);
        dark_surface.colors.text = Color::hex(0xEDECE9);
        dark_surface.menu.background = Some(Color::hex(0x33312D));
        dark_surface.menu.hover_background = Some(Color::hex(0x48453F));
        dark_surface.menu.selected_background = Some(Color::hex(0xF1CF88));
        dark_surface.menu.selected_text = Some(Color::hex(0x171613));
        dark_surface.menu.selected_shortcut_color = Some(Color::hex(0x171613).with_alpha(0.7));
        dark_surface.menu.selected_chevron_color = Some(Color::hex(0x171613));
        let ds = MenuThemeColors::from_theme(&dark_surface);
        assert_eq!(ds.hover_text, Color::hex(0xEDECE9));
        assert_eq!(ds.hover_shortcut_color, ds.shortcut_color);
        assert_eq!(ds.hover_chevron_color, ds.chevron_color);
    }

    #[test]
    fn menu_hover_adopts_selected_ink_on_accent_fills() {
        use crate::theme::{EmberTheme, FrostedTheme, GlassTheme, ObsidianTheme};

        for theme in [
            Box::new(FrostedTheme::new()) as Box<dyn Theme>,
            Box::new(ObsidianTheme::new()),
            Box::new(EmberTheme::new()),
            Box::new(GlassTheme::light()),
            Box::new(GlassTheme::dark()),
        ] {
            let tc = MenuThemeColors::from_theme(theme.as_ref());
            assert_eq!(tc.hover_text, tc.selected_text);
            assert_eq!(tc.hover_shortcut_color, tc.selected_shortcut_color);
            assert_eq!(tc.hover_chevron_color, tc.selected_chevron_color);
        }

        for glass_theme in [GlassTheme::light(), GlassTheme::dark()] {
            let glass = MenuThemeColors::from_theme(&glass_theme);
            assert_eq!(glass.hover_shortcut_color, Color::WHITE);
        }
    }

    #[test]
    fn menu_hover_explicit_overrides_and_flipped_lightness_fallback() {
        use crate::theme::DefaultTheme;

        // Explicit hover ink overrides take precedence over every fallback.
        let mut explicit = DefaultTheme::new();
        let custom_text = Color::hex(0xF5F2EB);
        let custom_shortcut = Color::hex(0xB0AEA8);
        let custom_chevron = Color::hex(0xC2BEB6);
        explicit.menu.hover_text = Some(custom_text);
        explicit.menu.hover_shortcut_color = Some(custom_shortcut);
        explicit.menu.hover_chevron_color = Some(custom_chevron);
        let tc = MenuThemeColors::from_theme(&explicit);
        assert_eq!(tc.hover_text, custom_text);
        assert_eq!(tc.hover_shortcut_color, custom_shortcut);
        assert_eq!(tc.hover_chevron_color, custom_chevron);

        // A light menu whose custom hover fill is a distinct saturated/dark color
        // (neither `selected_background` nor `colors.primary`) flips to light ink.
        let mut flipped = DefaultTheme::new();
        flipped.menu.background = Some(Color::WHITE);
        flipped.menu.hover_background = Some(Color::hex(0x1E5774));
        flipped.menu.hover_text = None;
        let ftc = MenuThemeColors::from_theme(&flipped);
        assert_eq!(ftc.hover_text, Color::WHITE);
        assert_eq!(ftc.hover_shortcut_color, Color::WHITE.with_alpha(0.7));
        assert_eq!(ftc.hover_chevron_color, Color::WHITE);
    }

    #[test]
    fn actionable_indices_skip_separators_and_disabled() {
        // Items at indices 0, 1 (sep), 2, 3 (disabled), 4
        // Actionable: 0, 2, 4
        let items = [
            menu_item("A").into(),                // 0 - actionable
            menu_separator(),                     // 1 - separator
            menu_item("B").into(),                // 2 - actionable
            menu_item("C").disabled(true).into(), // 3 - disabled
            menu_item("D").into(),                // 4 - actionable
        ];

        let actionable: Vec<usize> = items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match e {
                MenuEntry::Item(item) if !item.disabled => Some(i),
                _ => None,
            })
            .collect();

        assert_eq!(actionable, vec![0, 2, 4]);
        assert_eq!(next_actionable(&actionable, None), Some(0));
        assert_eq!(next_actionable(&actionable, Some(0)), Some(2));
        assert_eq!(next_actionable(&actionable, Some(2)), Some(4));
        assert_eq!(prev_actionable(&actionable, Some(4)), Some(2));
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_vertical_creates_view() {
        let view = menu_bar(vec![
            menu_bar_item(
                "File",
                vec![menu_item("New").into(), menu_item("Open").into()],
            ),
            menu_bar_item(
                "Edit",
                vec![menu_item("Undo").into(), menu_item("Redo").into()],
            ),
        ])
        .direction(MenuBarDirection::Vertical)
        .build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_vertical_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = menu_bar(vec![menu_bar_item(
            "Tools",
            vec![menu_item("Settings").into()],
        )])
        .direction(MenuBarDirection::Vertical)
        .theme(&dark)
        .build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_vertical_single_item() {
        let view = menu_bar(vec![menu_bar_item("Help", vec![menu_item("About").into()])])
            .direction(MenuBarDirection::Vertical)
            .build();
        let _ = view.id();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_direction_default_horizontal() {
        let bar = menu_bar(vec![menu_bar_item("File", vec![menu_item("New").into()])]);
        assert_eq!(bar.direction, MenuBarDirection::Horizontal);
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn context_menu_builder_defaults() {
        let cm = ContextMenu::new();
        assert!(cm.dismiss_on_outside);
        assert!(cm.key.is_none());
        assert!(cm.trigger.is_none());
        assert!(cm.colors.is_none());
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn context_menu_without_trigger_returns_empty() {
        let _view = ContextMenu::new().content(View::new).build();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn context_menu_without_content_returns_trigger() {
        let _view = ContextMenu::new()
            .trigger(View::new().text("hello"))
            .build();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn context_menu_with_theme() {
        let dark = ObsidianTheme::new();
        let _view = ContextMenu::new()
            .trigger(View::new())
            .items(vec![menu_item("Test").into()])
            .theme(&dark)
            .build();
    }

    // =========================================================================
    // Timer / hover delay tests
    // =========================================================================

    #[test]
    fn menu_with_timer_builds() {
        let ctx = lumina::InteractionContext::new();
        let timer = ctx.timer_handle();
        let _view = menu(vec![
            menu_item("Cut").into(),
            menu_item("Copy")
                .submenu(vec![menu_item("Sub A").into(), menu_item("Sub B").into()])
                .into(),
        ])
        .timer(timer)
        .build();
    }

    #[test]
    fn ambient_timer_is_used() {
        let ctx = lumina::InteractionContext::new();
        crate::set_timer(ctx.timer_handle());
        // Menu should pick up the ambient timer automatically
        let _view = menu(vec![
            menu_item("Paste")
                .submenu(vec![menu_item("Plain").into()])
                .into(),
        ])
        .build();
        // Clean up ambient state
        crate::AMBIENT_TIMER.with(|cell| *cell.borrow_mut() = None);
    }

    #[test]
    fn explicit_timer_overrides_ambient() {
        let ctx1 = lumina::InteractionContext::new();
        let ctx2 = lumina::InteractionContext::new();
        crate::set_timer(ctx1.timer_handle());
        // Explicit timer should take precedence
        let timer2 = ctx2.timer_handle();
        let _view = menu(vec![menu_item("Test").into()]).timer(timer2).build();
        // Clean up
        crate::AMBIENT_TIMER.with(|cell| *cell.borrow_mut() = None);
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn menu_bar_with_timer_builds() {
        let ctx = lumina::InteractionContext::new();
        let timer = ctx.timer_handle();
        let _view = menu_bar(vec![menu_bar_item(
            "File",
            vec![
                menu_item("New").into(),
                menu_item("Open")
                    .submenu(vec![menu_item("Recent").into()])
                    .into(),
            ],
        )])
        .timer(timer)
        .build();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn context_menu_with_timer_builds() {
        let ctx = lumina::InteractionContext::new();
        let timer = ctx.timer_handle();
        let _view = ContextMenu::new()
            .trigger(View::new())
            .items(vec![
                menu_item("Test")
                    .submenu(vec![menu_item("Sub").into()])
                    .into(),
            ])
            .timer(timer)
            .build();
    }

    #[test]
    fn cached_highlight_lives_across_a_frame_and_dies_untouched() {
        crate::reset_build_ids();
        let first = cached_highlight("hl-test");
        first.set(Some(2));

        // The resolver's per-content counter reset must not collect.
        crate::reset_build_counters();
        assert_eq!(cached_highlight("hl-test").id(), first.id());
        assert_eq!(first.get_untracked(), Some(2));

        // A frame that touches the entry keeps it.
        crate::reset_build_ids();
        assert_eq!(cached_highlight("hl-test").id(), first.id());

        // A frame nobody touches it in, then the next collection, evicts it.
        crate::reset_build_ids();
        crate::reset_build_ids();
        assert_ne!(cached_highlight("hl-test").id(), first.id());
    }

    /// The highlight a menu row paints is state written by a pointer or key
    /// handler *after* the row was built, so something must carry the new value
    /// back onto the screen. The two menu contexts carry it differently, and
    /// both halves are load-bearing.
    mod highlight_repaint {
        use super::*;
        use crate::StandardResolver;
        use crate::overlay::registration::{DropdownRegistration, OverlayRegistration};
        use lumina::layout::TextMeasurer;
        use lumina::{ActivityState, Effect, InteractionContext, PointerEvent, PointerEventKind};
        use std::cell::RefCell;

        /// Deterministic measurer so layout is GPU-free.
        struct Measurer;
        impl TextMeasurer for Measurer {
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

        /// Drives an inline menu the way the app runner does: a build closure
        /// inside an `Effect`, whose output is installed after the effect runs.
        struct InlineMenu {
            builds: Rc<Cell<usize>>,
            menu_id: String,
            pending: Rc<RefCell<Option<View>>>,
            _effect: Effect,
        }

        impl InlineMenu {
            fn new() -> Self {
                Self::build_with(|| {
                    menu(vec![
                        menu_item("Undo").into(),
                        menu_item("Redo").into(),
                        menu_item("Paste").into(),
                    ])
                })
            }

            /// The same menu with a submenu on row 1, laid out with empty
            /// space around it so the pointer can leave every row. The
            /// submenu's separator is a strip of the submenu that is no row.
            fn with_submenu() -> Self {
                Self::build_with(|| {
                    menu(vec![
                        menu_item("Undo").into(),
                        menu_item("Open Recent")
                            .submenu(vec![
                                menu_item("One").into(),
                                menu_separator(),
                                menu_item("Two").into(),
                            ])
                            .into(),
                        menu_item("Paste").into(),
                    ])
                })
            }

            fn build_with(make: impl Fn() -> Menu + 'static) -> Self {
                let builds = Rc::new(Cell::new(0usize));
                let pending: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));
                let menu_id = Rc::new(RefCell::new(String::new()));

                let effect = Effect::new({
                    let builds = builds.clone();
                    let pending = pending.clone();
                    let menu_id = menu_id.clone();
                    move || {
                        builds.set(builds.get() + 1);
                        crate::reset_build_ids();
                        let m = make();
                        menu_id.replace(m.id.clone());
                        pending.replace(Some(
                            View::new()
                                .style(Style::new().width(400.0).height(600.0))
                                .child(m.build()),
                        ));
                    }
                });

                let id = menu_id.borrow().clone();
                Self {
                    builds,
                    menu_id: id,
                    pending,
                    _effect: effect,
                }
            }

            /// The tree the runner would install from the latest build.
            fn install(&self) -> ViewTree {
                laid_out(self.pending.borrow_mut().take().expect("a pending build"))
            }
        }

        /// Hovers the centre of a menu row, the way the runner dispatches a
        /// pointer move into the live tree.
        fn hover_row(
            tree: &mut ViewTree,
            state: &mut InteractionContext,
            menu_id: &str,
            index: usize,
        ) {
            hover_key(tree, state, &format!("{menu_id}/{index}"));
        }

        /// Hovers the centre of a keyed view. A submenu parent is keyed by its
        /// dropdown, not by `{menu_id}/{index}`: `Dropdown::build` takes the
        /// trigger's key.
        fn hover_key(tree: &mut ViewTree, state: &mut InteractionContext, key: &str) {
            let (_, bounds) = tree
                .view_by_key(key)
                .unwrap_or_else(|| panic!("no view keyed {key}"));
            let (x, y) = (
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            );
            tree.handle_pointer_event(state, PointerEvent::new(x, y), PointerEventKind::Move);
        }

        #[test]
        fn hovering_an_inline_menu_row_repaints_it() {
            // An inline menu is part of the main tree: a frame re-lays it out
            // but never re-runs the closure that chose its colors. Only the
            // build's own dependency on the highlight repaints the row, which
            // is why the read must be tracked.
            let tc = MenuThemeColors::from_theme(&*ThemeContext::current_theme());
            let app = InlineMenu::new();
            let mut tree = app.install();
            let mut state = InteractionContext::new();
            assert_eq!(app.builds.get(), 1);
            assert_eq!(row_background(&tree, &app.menu_id, 1), Color::TRANSPARENT);

            hover_row(&mut tree, &mut state, &app.menu_id, 1);

            assert_eq!(
                app.builds.get(),
                2,
                "hovering a row must re-run the build that paints it"
            );
            let tree = app.install();
            assert_eq!(row_background(&tree, &app.menu_id, 1), tc.item_hover);
            assert_eq!(row_background(&tree, &app.menu_id, 0), Color::TRANSPARENT);
        }

        #[test]
        fn a_settled_hover_on_an_inline_menu_rebuilds_once() {
            // The repaint re-enters `Menu::build` under the pointer. A menu
            // that minted a fresh highlight signal there would rebuild to
            // `None`, and hover re-firing on the rebuilt row would drive that
            // in a loop. Stable row keys and the id-keyed signal close it: the
            // hovered key does not change, so no second build is asked for.
            let tc = MenuThemeColors::from_theme(&*ThemeContext::current_theme());
            let app = InlineMenu::new();
            let mut tree = app.install();
            let mut state = InteractionContext::new();

            hover_row(&mut tree, &mut state, &app.menu_id, 1);
            let mut tree = app.install();
            let after_first = app.builds.get();

            // The pointer has not moved; the runner keeps dispatching frames.
            hover_row(&mut tree, &mut state, &app.menu_id, 1);

            assert_eq!(
                app.builds.get(),
                after_first,
                "a hover that has not moved must not rebuild again"
            );
            assert_eq!(
                row_background(&tree, &app.menu_id, 1),
                tc.item_hover,
                "and the row it settled on stays highlighted"
            );
        }

        #[test]
        fn leaving_a_submenu_parent_clears_its_highlight() {
            // A submenu parent replaces the plain row's enter/leave pair, so it
            // has to clear the highlight on the way out as the plain row does.
            // While the submenu is open the row stays lit through
            // `submenu_open`; once it closes the row must go dark.
            let app = InlineMenu::with_submenu();
            let mut tree = app.install();
            let mut state = InteractionContext::new();

            let parent = cached_submenu_state(&app.menu_id, 1);
            hover_key(&mut tree, &mut state, &parent.key);
            assert_eq!(
                cached_highlight(&app.menu_id).get_untracked(),
                Some(1),
                "hovering the parent highlights it"
            );
            assert!(parent.visible.get_untracked(), "and opens its submenu");

            // Off the menu entirely.
            tree.handle_pointer_event(
                &mut state,
                PointerEvent::new(360.0, 560.0),
                PointerEventKind::Move,
            );

            assert_eq!(
                cached_highlight(&app.menu_id).get_untracked(),
                None,
                "leaving the parent must clear the highlight it set"
            );
        }

        /// Drives a resolved inline menu whose row 1 owns a submenu, with a
        /// real timer so the open and close delays are exercised.
        struct SubmenuHarness {
            tree: ViewTree,
            ctx: InteractionContext,
            state: SubmenuState,
            menu_id: String,
        }

        impl SubmenuHarness {
            fn open() -> Self {
                Self::open_with(InlineMenu::with_submenu)
            }

            /// Opens row 1's submenu of the menu `app` builds. The menu is
            /// built after the timer is installed, as the runner does, so its
            /// hover delays are real.
            fn open_with(app: impl FnOnce() -> InlineMenu) -> Self {
                let ctx = InteractionContext::new();
                crate::set_timer(ctx.timer_handle());

                let app = app();
                let view = app.pending.borrow_mut().take().expect("built");
                let mut tree = ViewTree::new(view).expect("tree");
                tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));

                let mut harness = Self {
                    tree,
                    ctx,
                    state: cached_submenu_state(&app.menu_id, 1),
                    menu_id: app.menu_id,
                };
                harness.resolve();
                let parent = harness.state.key.clone();
                harness.hover(&parent);
                harness.settle();
                assert!(
                    harness.state.visible.get_untracked(),
                    "the parent's hover opens the submenu"
                );
                harness
            }

            fn resolve(&mut self) {
                self.tree
                    .compute_layout_with_text(400.0, 600.0, &mut Measurer)
                    .expect("layout");
            }

            /// Runs past both hover delays, as frames would.
            fn settle(&mut self) {
                for _ in 0..40 {
                    self.ctx.tick_timers(0.016);
                }
                self.resolve();
            }

            fn hover(&mut self, key: &str) {
                hover_key(&mut self.tree, &mut self.ctx, key);
            }

            fn hover_row(&mut self, index: usize) {
                let key = format!("{}/{index}", self.menu_id);
                self.hover(&key);
            }

            /// Hovers the first row of the open submenu, in its own tree.
            fn hover_submenu_row(&mut self) {
                let layer = self.tree.overlays().next().expect("the submenu layer");
                let bounds = layer.tree.cached_bounds().unwrap_or_default();
                let (ox, oy) = layer
                    .tree
                    .transform()
                    .map(|t| t.offset)
                    .unwrap_or((0.0, 0.0));
                let (x, y) = (ox + bounds.width / 2.0, oy + 12.0);
                self.tree.handle_pointer_event(
                    &mut self.ctx,
                    PointerEvent::new(x, y),
                    PointerEventKind::Move,
                );
            }

            /// Hovers the centre of the view keyed `key` inside the overlay
            /// layer keyed `layer`, wherever that layer is nested.
            fn hover_in_layer(&mut self, layer: &str, key: &str) {
                fn find<'a>(tree: &'a ViewTree, key: &str) -> Option<&'a lumina::OverlayLayer> {
                    tree.overlays()
                        .find(|o| o.key == key)
                        .or_else(|| tree.overlays().find_map(|o| find(&o.tree, key)))
                }
                let layer = find(&self.tree, layer)
                    .unwrap_or_else(|| panic!("no overlay layer keyed {layer}"));
                let (ox, oy) = layer
                    .tree
                    .transform()
                    .map(|t| t.offset)
                    .unwrap_or((0.0, 0.0));
                let (_, bounds) = layer
                    .tree
                    .view_by_key(key)
                    .unwrap_or_else(|| panic!("no view keyed {key}"));
                let (x, y) = (
                    ox + bounds.x + bounds.width / 2.0,
                    oy + bounds.y + bounds.height / 2.0,
                );
                self.tree.handle_pointer_event(
                    &mut self.ctx,
                    PointerEvent::new(x, y),
                    PointerEventKind::Move,
                );
            }

            /// Hovers the submenu's separator: inside the submenu, on no row.
            fn hover_submenu_separator(&mut self) {
                let layer = self.tree.overlays().next().expect("the submenu layer");
                let (ox, oy) = layer
                    .tree
                    .transform()
                    .map(|t| t.offset)
                    .unwrap_or((0.0, 0.0));
                let row = |index: usize| {
                    layer
                        .tree
                        .view_by_key(&format!("{}/{index}", self.state.menu_id))
                        .map(|(_, bounds)| bounds)
                        .unwrap_or_else(|| panic!("submenu row {index}"))
                };
                let (above, below) = (row(0), row(2));
                let x = ox + above.x + above.width / 2.0;
                let y = oy + (above.y + above.height + below.y) / 2.0;
                self.tree.handle_pointer_event(
                    &mut self.ctx,
                    PointerEvent::new(x, y),
                    PointerEventKind::Move,
                );
            }

            fn hover_nothing(&mut self) {
                self.tree.handle_pointer_event(
                    &mut self.ctx,
                    PointerEvent::new(380.0, 580.0),
                    PointerEventKind::Move,
                );
            }
        }

        #[test]
        fn a_submenu_stays_open_while_the_pointer_is_inside_it() {
            // Crossing from the parent into the submenu schedules a close and
            // then cancels it in the same batch. Nothing tracks where the
            // pointer is; the hold is what survives the crossing.
            let mut h = SubmenuHarness::open();

            h.hover_submenu_row();
            h.settle();

            assert!(
                h.state.visible.get_untracked(),
                "the submenu must not close under the pointer"
            );
        }

        #[test]
        fn a_submenu_stays_open_while_the_pointer_crosses_its_separator() {
            // From a row onto a part of the submenu that is no row: the
            // pointer never left the submenu, so nothing may close it.
            let mut h = SubmenuHarness::open();
            h.hover_submenu_row();
            h.settle();

            h.hover_submenu_separator();
            h.settle();

            assert!(
                h.state.visible.get_untracked(),
                "the submenu must not close under the pointer"
            );
        }

        #[test]
        fn a_nested_submenu_holds_the_submenu_it_opens_from() {
            // Entering a nested submenu leaves the enclosing submenu's tree,
            // so its container's leave schedules a close that only the
            // nested container's hold, carried up the chain, cancels.
            let mut h = SubmenuHarness::open_with(|| {
                InlineMenu::build_with(|| {
                    menu(vec![
                        menu_item("Undo").into(),
                        menu_item("Open Recent")
                            .submenu(vec![
                                menu_item("One").into(),
                                menu_item("More")
                                    .submenu(vec![menu_item("Deep").into()])
                                    .into(),
                            ])
                            .into(),
                    ])
                })
            });
            let outer = h.state.clone();
            let inner = cached_submenu_state(&outer.menu_id, 1);

            h.hover_in_layer(&outer.key, &inner.key);
            h.settle();
            assert!(
                inner.visible.get_untracked(),
                "hovering More opens its submenu"
            );
            h.hover_in_layer(&inner.key, &format!("{}/0", inner.menu_id));
            h.settle();
            assert!(
                outer.visible.get_untracked() && inner.visible.get_untracked(),
                "both submenus stay open under the pointer"
            );

            h.hover_nothing();
            h.settle();
            assert!(
                !outer.visible.get_untracked() && !inner.visible.get_untracked(),
                "leaving the innermost submenu for nothing closes the chain"
            );
        }

        #[test]
        fn a_submenu_closes_when_the_pointer_goes_to_a_sibling_row() {
            // The close the parent's leave scheduled has nothing to cancel it:
            // a sibling is not part of the pair.
            let mut h = SubmenuHarness::open();

            h.hover_row(0);
            h.settle();

            assert!(
                !h.state.visible.get_untracked(),
                "a sibling row is not part of the pair and must let it close"
            );
        }

        #[test]
        fn a_submenu_closes_after_the_pointer_leaves_it() {
            // Leaving from the child end schedules the same close.
            let mut h = SubmenuHarness::open();
            h.hover_submenu_row();
            h.settle();

            h.hover_nothing();
            h.settle();

            assert!(
                !h.state.visible.get_untracked(),
                "leaving the submenu itself must close it"
            );
        }

        #[test]
        fn a_submenu_closes_after_a_trip_through_it_to_a_sibling() {
            // The reported path: into the submenu, back out over the parent,
            // on to one of its siblings. Every crossing schedules a close and
            // only the pair's own ends cancel it, so the sibling lets it go.
            let mut h = SubmenuHarness::open();
            h.hover_submenu_row();
            h.settle();
            let parent = h.state.key.clone();
            h.hover(&parent);
            h.settle();

            h.hover_row(0);
            h.settle();

            assert!(
                !h.state.visible.get_untracked(),
                "a submenu the pointer has left for a sibling must close"
            );
        }

        #[test]
        fn a_submenu_survives_the_trip_back_to_its_parent() {
            // Child end to parent end: the leave schedules, the enter cancels.
            let mut h = SubmenuHarness::open();
            h.hover_submenu_row();
            h.settle();

            let parent = h.state.key.clone();
            h.hover(&parent);
            h.settle();

            assert!(
                h.state.visible.get_untracked(),
                "returning to the parent holds its own submenu open"
            );
        }

        #[test]
        fn an_overlay_menu_repaints_on_the_next_resolve() {
            // Overlay content is built by the resolver during layout, outside
            // any tracking scope: the read registers no dependency there. The
            // repaint rides two other guarantees instead — a signal write asks
            // for a frame, and every resolve rebuilds the content.
            let tc = MenuThemeColors::from_theme(&*ThemeContext::current_theme());
            crate::reset_build_ids();
            let stable_id = generate_menu_id("menu");
            let highlighted = cached_highlight(&stable_id);

            let builds = Rc::new(Cell::new(0usize));
            let root = View::new()
                .key("trigger")
                .user_data(OverlayRegistration::Dropdown(DropdownRegistration {
                    visible: Signal::new(true),
                    content: Rc::new({
                        let builds = builds.clone();
                        let id = stable_id.clone();
                        let hl = highlighted.clone();
                        move || {
                            builds.set(builds.get() + 1);
                            let mut m =
                                menu(vec![menu_item("Undo").into(), menu_item("Redo").into()]);
                            m.id = id.clone();
                            m.highlighted = Some(hl.clone());
                            m.build()
                        }
                    }),
                    ..DropdownRegistration::default()
                }));

            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let resolve = |tree: &mut ViewTree| {
                tree.compute_layout_with_text(800.0, 600.0, &mut Measurer)
                    .expect("layout");
            };

            resolve(&mut tree);
            let row = |tree: &ViewTree| {
                let layer = tree.overlays().next().expect("the dropdown layer");
                row_background(&layer.tree, &stable_id, 1)
            };
            assert_eq!(row(&tree), Color::TRANSPARENT);
            assert_eq!(builds.get(), 1);

            // What `on_mouse_enter` on row 1 does, with the frame it asks for.
            let activity = ActivityState::new();
            let _ = activity.needs_frame(false, false);
            highlighted.set(Some(1));
            assert!(
                activity.needs_frame(false, false),
                "the write must wake the runner; nothing else here would"
            );

            resolve(&mut tree);
            assert_eq!(builds.get(), 2, "every resolve rebuilds overlay content");
            assert_eq!(row(&tree), tc.item_hover);
        }

        /// Clicking a menu bar title reads its open signal reactively (for
        /// `a11y_expanded`), so opening a menu triggers a view-tree rebuild.
        /// Cached open/highlight signals keep the dropdown open across that
        /// rebuild instead of resetting to `false`.
        #[test]
        fn menu_bar_stays_open_across_reactive_rebuild() {
            use lumina::{InteractionContext, PointerEvent, PointerEventKind};

            // Flush any cached signals left on this thread by earlier tests.
            crate::reset_build_ids();
            crate::reset_build_ids();

            let build_tree = || {
                crate::reset_build_ids();
                let view = menu_bar(vec![
                    menu_bar_item("File", vec![menu_item("New").into()]),
                    menu_bar_item("Edit", vec![menu_item("Undo").into()]),
                ])
                .build();
                let mut tree = ViewTree::new(view).expect("tree");
                tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
                tree.compute_layout_with_text(800.0, 600.0, &mut Measurer)
                    .expect("layout");
                tree
            };

            let title_info = |tree: &ViewTree, name: &str| {
                let mut found = None;
                tree.for_each_view(|v| {
                    if v.a11y().role == Role::MenuItem && v.a11y().label.as_deref() == Some(name) {
                        found = Some((tree.get_bounds(v.id()).expect("bounds"), v.a11y().expanded));
                    }
                });
                found.expect("menu bar title")
            };

            let mut tree = build_tree();
            assert_eq!(tree.overlays().count(), 0);
            let (file_rect, file_exp) = title_info(&tree, "File");
            assert_eq!(file_exp, Some(false));

            // Click "File" — sets open signal true, then simulate the reactive rebuild.
            let mut ctx = InteractionContext::new();
            let (fx, fy) = (
                file_rect.x + file_rect.width / 2.0,
                file_rect.y + file_rect.height / 2.0,
            );
            tree.handle_pointer_event(&mut ctx, PointerEvent::new(fx, fy), PointerEventKind::Down);
            tree.handle_pointer_event(&mut ctx, PointerEvent::new(fx, fy), PointerEventKind::Up);

            let mut tree = build_tree();
            assert_eq!(
                tree.overlays().count(),
                1,
                "File dropdown must remain open after reactive rebuild"
            );
            assert_eq!(title_info(&tree, "File").1, Some(true));
            assert_eq!(title_info(&tree, "Edit").1, Some(false));

            // Click "File" again to toggle closed across the rebuild.
            tree.handle_pointer_event(&mut ctx, PointerEvent::new(fx, fy), PointerEventKind::Down);
            tree.handle_pointer_event(&mut ctx, PointerEvent::new(fx, fy), PointerEventKind::Up);

            let tree = build_tree();
            assert_eq!(tree.overlays().count(), 0);
            assert_eq!(title_info(&tree, "File").1, Some(false));
        }
    }
}
