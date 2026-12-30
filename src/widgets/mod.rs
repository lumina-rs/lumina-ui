//! UI widgets built on lumina::View.
//!
//! This module provides widget functions that return `lumina::View` instances.
//! Widgets are composable, themeable, and accessible by default.
//!
//! # Architecture
//!
//! Lumina-ui uses **widget functions** that return `lumina::View`. This aligns
//! with lumina's retained-mode, reactive architecture:
//!
//! ```ignore
//! use lumina_ui::widgets::{button, ButtonVariant};
//!
//! // Simple button
//! let btn = button("Click me")
//!     .build()
//!     .on_click(|| {
//!         println!("Clicked!");
//!     });
//!
//! // Styled danger button
//! let danger = button("Delete")
//!     .variant(ButtonVariant::Danger)
//!     .build();
//! ```
//!
//! # State Management
//!
//! Widgets use `lumina::Signal<T>` for reactive state. Visual states like
//! hover and press are tracked via Signals and passed to widget builders:
//!
//! ```ignore
//! let hovered = Signal::new(false);
//!
//! let btn = button("Hover me")
//!     .hovered(hovered.get())  // Read current state
//!     .build()
//!     .on_mouse_enter({
//!         let h = hovered.clone();
//!         move |_| { h.set(true); EventResult::Propagate }
//!     })
//!     .on_mouse_leave({
//!         let h = hovered.clone();
//!         move |_| { h.set(false); EventResult::Propagate }
//!     });
//! ```

// =============================================================================
// Generated keys
// =============================================================================
//
// Widgets, overlays, and menus generate string keys positionally so that
// hover, focus, animation, cursor, and pointer state — all looked up by key
// in one shared `InteractionContext` — survive rebuilds. Most views use
// Lumina's path-based auto-keys; the counters here are for views that need a
// deterministic key *before* the layout tree is built. Each key family
// (`slider-0`, `dropdown-0`, `menu-0`) counts independently so a new widget
// never renumbers an overlay.
//
// Keys are generated positionally within a scope:
//
// - Outside any scope, keys look like `slider-0`, `dropdown-0`, ...
//
// - Inside a `component(key, ...)` build, or while the overlay resolver
//   builds an overlay's content, keys carry the scope's key as a prefix, so
//   two sliders in component `"form"` become `form::slider-0` and
//   `form::slider-1`, and a dropdown inside `modal-0` becomes
//   `modal-0::dropdown-0`. Without that prefix the main tree's `dropdown-0`
//   and the modal's `dropdown-0` are one key to the interaction state, and
//   hovering one highlights the other.
//
// Scoping also ensures that a component's keys are identical whether the
// parent built the component synchronously or the component rebuilt itself
// partially via its own Effect — a prerequisite for `patch_subtree` to
// transfer interaction state correctly during granular rebuilds.
//
// Nested scopes use only the *innermost* key, not the full stack. This keeps
// full-rebuild and partial-rebuild paths consistent: when the outer component
// is rebuilt synchronously the stack holds `[outer, inner]`, but when `inner`
// rebuilds on its own the stack holds only `[inner]`. Using the top of the
// stack produces `inner::slider-0` in both cases. Component and overlay keys
// are globally unique by contract, so the innermost key is sufficient scope.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use lumina::Signal;

/// A family of generated keys with its own counter.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) enum KeySpace {
    /// Legacy positional widget keys (retained for scope-isolation unit tests).
    Widget,
    /// Overlay anchors and layers: `dropdown-0`, `modal-1`.
    Overlay,
    /// Menus and submenus: `menu-0`, `submenu-1`.
    Menu,
    /// Check marks for unlabelled checkboxes/radios: `checkbox-mark-0`.
    CheckMark,
    /// Uncontrolled layout/widget state slots (`split-view`, `list-detail`,
    /// `sidebar-layout`): isolated from general widget keys so conditional
    /// sibling buttons/labels never shift a split divider's persisted state.
    Uncontrolled,
}

const KEY_SPACES: usize = 5;

#[derive(Default)]
pub(crate) struct WidgetKeyState {
    root_counters: [u64; KEY_SPACES],
    root_claimed: HashSet<String>,
    scopes: Vec<KeyScope>,
}

impl WidgetKeyState {
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub(crate) fn clear(&mut self) {
        self.root_counters = [0; KEY_SPACES];
        self.root_claimed.clear();
        self.scopes.clear();
    }
}

struct KeyScope {
    key: Cow<'static, str>,
    counters: [u64; KEY_SPACES],
    claimed: HashSet<String>,
}

/// Generates the next key in `space` for the current scope.
///
/// Inside a scope the key is prefixed with the scope's key
/// (`form::slider-0`, `modal-0::dropdown-0`); at the root it is bare
/// (`slider-0`, `dropdown-0`).
pub(crate) fn generate_scoped_key(space: KeySpace, prefix: &str) -> String {
    let space = space as usize;
    crate::window_scope::with_ambient(|ambient| {
        let mut keys = ambient.widget_keys.borrow_mut();
        if let Some(scope) = keys.scopes.last_mut() {
            let id = scope.counters[space];
            scope.counters[space] += 1;
            format!("{}::{prefix}-{id}", scope.key)
        } else {
            let id = keys.root_counters[space];
            keys.root_counters[space] = id + 1;
            format!("{prefix}-{id}")
        }
    })
}

/// Generates a unique default key for a widget within the current scope.
/// Retained for scope-isolation unit tests; built-in widgets use structural
/// auto-keys or signal/label-anchored keys via [`claim_scoped_key`].
#[cfg(test)]
pub(crate) fn generate_widget_key(prefix: &str) -> String {
    generate_scoped_key(KeySpace::Widget, prefix)
}

/// Resets the root counter of one key family for a new build cycle.
#[cfg_attr(not(feature = "overlays"), allow(dead_code))]
pub(crate) fn reset_scoped_keys(space: KeySpace) {
    crate::window_scope::with_ambient(|ambient| {
        ambient.widget_keys.borrow_mut().root_counters[space as usize] = 0;
    });
}

/// Claims a unique key in the current scope based on `base`.
///
/// Inside a component scope the key is prefixed with `scope.key` so sibling
/// components cannot collide and partial rebuilds produce identical keys.
/// When `base` is unclaimed in this scope it is returned as-is; if a prior
/// widget in the same scope already claimed it, `hint` (e.g. a stable
/// `SignalId`) is tried first before falling back to a `#1`, `#2`, … suffix.
pub(crate) fn claim_scoped_key(base: &str, hint: Option<&str>) -> String {
    let claim_in = |claimed: &mut HashSet<String>, candidate: String| -> String {
        if claimed.insert(candidate.clone()) {
            return candidate;
        }
        if let Some(h) = hint {
            let hinted = format!("{candidate}#{h}");
            if claimed.insert(hinted.clone()) {
                return hinted;
            }
        }
        let mut n = 1usize;
        loop {
            let suffixed = format!("{candidate}#{n}");
            if claimed.insert(suffixed.clone()) {
                return suffixed;
            }
            n += 1;
        }
    };

    crate::window_scope::with_ambient(|ambient| {
        let mut keys = ambient.widget_keys.borrow_mut();
        if let Some(scope) = keys.scopes.last_mut() {
            let candidate = format!("{}::{base}", scope.key);
            claim_in(&mut scope.claimed, candidate)
        } else {
            claim_in(&mut keys.root_claimed, base.to_string())
        }
    })
}

/// Returns the active component/overlay scope key, if inside one.
pub(crate) fn current_scope_key() -> Option<String> {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .widget_keys
            .borrow()
            .scopes
            .last()
            .map(|s| s.key.as_ref().to_owned())
    })
}

/// Resets every root counter for a new full build cycle.
///
/// Called at the start of each parent rebuild from `reset_build_ids`.
/// Also clears the scope stack defensively — in normal operation the
/// [`KeyScopeGuard`] ensures the stack is empty at build boundaries, but
/// clearing here provides a hard reset in case a prior build panicked
/// before guards dropped.
pub(crate) fn reset_widget_keys() {
    crate::window_scope::with_ambient(|ambient| {
        let mut keys = ambient.widget_keys.borrow_mut();
        keys.root_counters = [0; KEY_SPACES];
        keys.root_claimed.clear();
        keys.scopes.clear();
    });
}

/// Enters a key scope for a component build or an overlay's content build.
///
/// Pushes `scope_key` onto the stack with fresh counters starting at 0.
/// Keys generated while the returned guard is alive are prefixed with
/// `scope_key`. Drop the guard (explicitly or on scope exit) to pop the
/// scope and resume the parent scope's counters where they left off.
///
/// The guard is panic-safe: even if the build closure panics, `Drop`
/// pops the scope, preventing the stack from leaking entries into
/// subsequent builds.
pub(crate) fn enter_component_scope(scope_key: Cow<'static, str>) -> KeyScopeGuard {
    crate::window_scope::with_ambient(|ambient| {
        ambient.widget_keys.borrow_mut().scopes.push(KeyScope {
            key: scope_key,
            counters: [0; KEY_SPACES],
            claimed: HashSet::new(),
        });
    });
    KeyScopeGuard { _priv: () }
}

/// RAII guard that pops the innermost key scope on drop.
///
/// Returned by [`enter_component_scope`]. The guard is intentionally
/// opaque: callers cannot construct one directly, ensuring every push
/// is paired with a pop.
pub(crate) struct KeyScopeGuard {
    _priv: (),
}

impl Drop for KeyScopeGuard {
    fn drop(&mut self) {
        let _ = crate::window_scope::try_with_ambient(|ambient| {
            ambient.widget_keys.borrow_mut().scopes.pop();
        });
    }
}

// =============================================================================
// Uncontrolled Widget Signal Caches
// =============================================================================
//
// Widgets that offer an uncontrolled form (`split_view`, `list_detail`,
// `sidebar_layout` when the caller omits the explicit `Signal` binding) must
// keep their internal `Signal` alive across reactive rebuilds. Constructing a
// fresh `Signal::new(...)` on every build resets dragged widths and toggled
// drawers the moment the build Effect re-runs.
//
// Entries are keyed by explicit widget key or scoped positional `KeySpace::Uncontrolled`
// key, touched on each build, and swept in `gc_uncontrolled_caches()` from
// `crate::reset_build_ids()` — the same mark-and-sweep lifecycle used by
// `menu.rs` and `rotatable.rs`.

struct CachedSignal<T> {
    signal: Signal<T>,
    touched: bool,
}

struct CachedVirtualList {
    state: virtual_list::VirtualListState,
    touched: bool,
}

#[cfg(feature = "overlays")]
struct CachedCommandPalette {
    state: command_palette::CommandPaletteState,
    touched: bool,
}

#[derive(Default)]
pub(crate) struct UncontrolledCaches {
    f32_signals: HashMap<String, CachedSignal<f32>>,
    bool_signals: HashMap<String, CachedSignal<bool>>,
    virtual_lists: HashMap<String, CachedVirtualList>,
    #[cfg(feature = "overlays")]
    command_palettes: HashMap<String, CachedCommandPalette>,
}

impl UncontrolledCaches {
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub(crate) fn clear(&mut self) {
        self.f32_signals.clear();
        self.bool_signals.clear();
        self.virtual_lists.clear();
        #[cfg(feature = "overlays")]
        self.command_palettes.clear();
    }
}

fn cached_signal<T: Clone + 'static>(
    map: &mut HashMap<String, CachedSignal<T>>,
    key: &str,
    initial: T,
) -> Signal<T> {
    if let Some(entry) = map.get_mut(key) {
        entry.touched = true;
        return entry.signal.clone();
    }
    let signal = Signal::new(initial);
    map.insert(
        key.to_owned(),
        CachedSignal {
            signal: signal.clone(),
            touched: true,
        },
    );
    signal
}

fn gc_signal_map<T>(map: &mut HashMap<String, CachedSignal<T>>) {
    map.retain(|_, entry| entry.touched);
    for entry in map.values_mut() {
        entry.touched = false;
    }
}

/// Returns a persistent uncontrolled `Signal<f32>` for `key`, initializing it
/// to `initial` on first build and reusing the same signal across rebuilds.
pub(crate) fn cached_uncontrolled_f32(key: &str, initial: f32) -> Signal<f32> {
    crate::window_scope::with_ambient(|ambient| {
        cached_signal(
            &mut ambient.uncontrolled_caches.borrow_mut().f32_signals,
            key,
            initial,
        )
    })
}

/// Returns a persistent uncontrolled `Signal<bool>` for `key`, initializing it
/// to `initial` on first build and reusing the same signal across rebuilds.
#[cfg_attr(not(feature = "overlays"), allow(dead_code))]
pub(crate) fn cached_uncontrolled_bool(key: &str, initial: bool) -> Signal<bool> {
    crate::window_scope::with_ambient(|ambient| {
        cached_signal(
            &mut ambient.uncontrolled_caches.borrow_mut().bool_signals,
            key,
            initial,
        )
    })
}

/// Returns a persistent uncontrolled `VirtualListState` for `key`,
/// initializing it via `init` on first build and reusing the same state across
/// rebuilds until a frame passes without touching `key`.
pub(crate) fn cached_uncontrolled_virtual_list(
    key: &str,
    init: impl FnOnce() -> virtual_list::VirtualListState,
) -> virtual_list::VirtualListState {
    crate::window_scope::with_ambient(|ambient| {
        let mut caches = ambient.uncontrolled_caches.borrow_mut();
        if let Some(entry) = caches.virtual_lists.get_mut(key) {
            entry.touched = true;
            return entry.state.clone();
        }
        let state = init();
        caches.virtual_lists.insert(
            key.to_owned(),
            CachedVirtualList {
                state: state.clone(),
                touched: true,
            },
        );
        state
    })
}

/// Returns a persistent uncontrolled `CommandPaletteState` for `key`.
#[cfg(feature = "overlays")]
pub(crate) fn cached_uncontrolled_command_palette(
    key: &str,
) -> command_palette::CommandPaletteState {
    crate::window_scope::with_ambient(|ambient| {
        let mut caches = ambient.uncontrolled_caches.borrow_mut();
        if let Some(entry) = caches.command_palettes.get_mut(key) {
            entry.touched = true;
            return entry.state.clone();
        }
        let state = command_palette::CommandPaletteState::new();
        caches.command_palettes.insert(
            key.to_owned(),
            CachedCommandPalette {
                state: state.clone(),
                touched: true,
            },
        );
        state
    })
}

/// Evicts uncontrolled widget signals no build touched since the last frame and
/// resets touch flags for the next frame. Called from [`crate::reset_build_ids`].
pub(crate) fn gc_uncontrolled_caches() {
    crate::window_scope::with_ambient(|ambient| {
        let mut caches = ambient.uncontrolled_caches.borrow_mut();
        gc_signal_map(&mut caches.f32_signals);
        gc_signal_map(&mut caches.bool_signals);
        caches.virtual_lists.retain(|_, entry| entry.touched);
        for entry in caches.virtual_lists.values_mut() {
            entry.touched = false;
        }
        #[cfg(feature = "overlays")]
        {
            caches.command_palettes.retain(|_, entry| entry.touched);
            for entry in caches.command_palettes.values_mut() {
                entry.touched = false;
            }
        }
    });
}

/// Resolves a stable key in `KeySpace::Uncontrolled`: claims `"{prefix}:{k}"`
/// when an explicit key `Some(k)` is supplied, or allocates the next scoped
/// positional key `"{prefix}-{n}"` otherwise.
pub(crate) fn uncontrolled_slot_key(prefix: &str, explicit_key: Option<&str>) -> String {
    match explicit_key {
        Some(k) => claim_scoped_key(&format!("{prefix}:{k}"), None),
        None => generate_scoped_key(KeySpace::Uncontrolled, prefix),
    }
}

#[cfg(test)]
mod widget_key_scope_tests {
    use super::*;

    fn reset() {
        reset_widget_keys();
    }

    #[test]
    fn root_scope_keys_are_unchanged() {
        reset();
        assert_eq!(generate_widget_key("slider"), "slider-0");
        assert_eq!(generate_widget_key("slider"), "slider-1");
        assert_eq!(generate_widget_key("text-input"), "text-input-2");
    }

    #[test]
    fn component_scope_prefixes_and_resets_counter() {
        reset();
        let _guard = enter_component_scope(Cow::Borrowed("form"));
        assert_eq!(generate_widget_key("text-input"), "form::text-input-0");
        assert_eq!(generate_widget_key("text-input"), "form::text-input-1");
        assert_eq!(generate_widget_key("slider"), "form::slider-2");
    }

    #[test]
    fn scope_guard_restores_parent_counter() {
        reset();
        assert_eq!(generate_widget_key("slider"), "slider-0");
        {
            let _g = enter_component_scope(Cow::Borrowed("c"));
            assert_eq!(generate_widget_key("slider"), "c::slider-0");
            assert_eq!(generate_widget_key("slider"), "c::slider-1");
        }
        // Root counter untouched by the inner scope.
        assert_eq!(generate_widget_key("slider"), "slider-1");
    }

    #[test]
    fn nested_scopes_use_innermost_key() {
        reset();
        let _outer = enter_component_scope(Cow::Borrowed("outer"));
        assert_eq!(generate_widget_key("slider"), "outer::slider-0");
        {
            let _inner = enter_component_scope(Cow::Borrowed("inner"));
            // Inner scope has its own counter.
            assert_eq!(generate_widget_key("slider"), "inner::slider-0");
            assert_eq!(generate_widget_key("slider"), "inner::slider-1");
        }
        // Outer scope resumes where it left off.
        assert_eq!(generate_widget_key("slider"), "outer::slider-1");
    }

    #[test]
    fn sibling_components_get_isolated_counters() {
        reset();
        {
            let _a = enter_component_scope(Cow::Borrowed("a"));
            assert_eq!(generate_widget_key("slider"), "a::slider-0");
        }
        {
            let _b = enter_component_scope(Cow::Borrowed("b"));
            // Second component's counter starts at 0, not wherever "a" ended.
            assert_eq!(generate_widget_key("slider"), "b::slider-0");
        }
    }

    #[test]
    fn partial_and_full_rebuild_produce_same_keys() {
        // When a parent builds a component synchronously, the stack is
        // briefly [component]. When the component rebuilds on its own
        // (partial update), the stack is also [component]. The widget
        // keys must match so interaction state survives patch_subtree.
        reset();

        let full_key = {
            let _g = enter_component_scope(Cow::Borrowed("x"));
            generate_widget_key("slider")
        };

        reset();

        let partial_key = {
            let _g = enter_component_scope(Cow::Borrowed("x"));
            generate_widget_key("slider")
        };

        assert_eq!(full_key, partial_key);
        assert_eq!(full_key, "x::slider-0");
    }

    #[test]
    fn key_families_count_independently_and_share_the_scope() {
        reset();
        assert_eq!(generate_scoped_key(KeySpace::Widget, "slider"), "slider-0");
        assert_eq!(
            generate_scoped_key(KeySpace::Overlay, "dropdown"),
            "dropdown-0"
        );
        assert_eq!(generate_scoped_key(KeySpace::Overlay, "modal"), "modal-1");
        assert_eq!(generate_scoped_key(KeySpace::Menu, "menu"), "menu-0");
        assert_eq!(generate_scoped_key(KeySpace::Widget, "slider"), "slider-1");

        let _overlay = enter_component_scope(Cow::Borrowed("modal-1"));
        assert_eq!(
            generate_scoped_key(KeySpace::Overlay, "dropdown"),
            "modal-1::dropdown-0",
            "content built for an overlay cannot alias the main tree's dropdown-0"
        );
        assert_eq!(
            generate_scoped_key(KeySpace::Menu, "menu"),
            "modal-1::menu-0"
        );
    }

    #[test]
    fn resetting_one_family_leaves_the_others() {
        reset();
        generate_scoped_key(KeySpace::Widget, "slider");
        generate_scoped_key(KeySpace::Overlay, "dropdown");
        reset_scoped_keys(KeySpace::Overlay);
        assert_eq!(
            generate_scoped_key(KeySpace::Overlay, "dropdown"),
            "dropdown-0"
        );
        assert_eq!(generate_scoped_key(KeySpace::Widget, "slider"), "slider-1");
    }

    #[test]
    fn reset_clears_root_and_scopes() {
        reset();
        // Leak a scope on purpose (no guard drop).
        crate::window_scope::with_ambient(|ambient| {
            ambient.widget_keys.borrow_mut().scopes.push(KeyScope {
                key: Cow::Borrowed("leaked"),
                counters: [5; KEY_SPACES],
                claimed: HashSet::new(),
            });
        });
        // reset_widget_keys clears defensively.
        reset_widget_keys();
        assert_eq!(generate_widget_key("slider"), "slider-0");
    }
}

// =============================================================================
// View-based widgets
// =============================================================================

mod alert;
mod badge;
mod breadcrumb;
mod button;
mod canvas;
mod checkbox;
mod code_editor;
mod collapsible;
mod color_picker;
#[cfg(feature = "overlays")]
mod color_swatch;
#[cfg(feature = "overlays")]
mod combobox;
#[cfg(feature = "overlays")]
mod command_palette;
mod date_picker;
mod dialog;
mod disclosure_group;
pub mod drag;
mod empty_state;
mod error_state;
pub(crate) mod focus;
mod icon;
mod image;
mod interactive_surface;
mod list;
#[cfg(feature = "markdown")]
mod markdown;
mod masked_text;
#[cfg(feature = "overlays")]
pub(crate) mod menu;
#[cfg(feature = "overlays")]
mod menu_button;
mod number_input;
mod panel;
#[cfg(test)]
mod pointer_test_support;
mod progress;
mod radio;
mod rich_label;
pub mod rotatable;
mod scroll_controller;
mod scroll_view;
mod scrollbar;
mod segmented_control;
#[cfg(feature = "overlays")]
mod select;
pub(crate) mod selectable_text;
mod shortcut_label;
mod skeleton;
mod slider;
pub(crate) mod split_view;
mod status_bar;
mod table;
mod tabs;
mod text_area;
pub(crate) mod text_edit_common;
mod text_input;
mod toast;
#[cfg(feature = "toast")]
pub(crate) mod toast_host;
mod toggle;
#[cfg(feature = "overlays")]
mod toolbar;
#[cfg(feature = "overlays")]
mod toolbar_overflow;
pub(crate) mod touch_selection;
mod tree_view;
pub mod validation;
pub(crate) mod viewport;
pub(crate) mod virtual_list;
mod xy_pad;

pub use crate::theme::{ControlSize, ControlSizeMetrics, current_control_size, with_control_size};
pub use alert::{Alert, AlertVariant, alert};
pub use badge::{Badge, BadgeVariant, Chip, badge, chip};
pub use breadcrumb::{Breadcrumb, breadcrumb};
pub use button::{Button, ButtonVariant, button};
pub use canvas::{Canvas, canvas};
pub use checkbox::{Checkbox, checkbox};
pub use code_editor::{
    CodeEditor, CodeEditorState, DiagnosticSeverity, EditorDiagnostic, FnHighlighter, GutterMarker,
    GutterMarkerKind, ResolvedSyntaxPalette, ScrollAlign, SyntaxHighlighter, code_editor,
    fn_highlighter,
};
pub use collapsible::{Collapsible, collapsible};
pub use color_picker::{ColorPicker, Hsl, Hsv, color_picker, color_picker_static};
#[cfg(feature = "overlays")]
pub use color_swatch::{ColorSwatch, ColorSwatchState, color_swatch};
#[cfg(feature = "overlays")]
pub use combobox::{
    Combobox, ComboboxFilter, ComboboxOption, ComboboxState, MultiCombobox, MultiComboboxChipMode,
    MultiComboboxEntry, MultiComboboxState, combobox, combobox_items, combobox_option,
    combobox_static, multi_combobox, multi_combobox_items, multi_combobox_static,
};
#[cfg(feature = "overlays")]
pub use command_palette::{
    CommandItem, CommandPalette, CommandPaletteState, FuzzyMatch, command_palette, fuzzy_match,
};
pub use date_picker::{
    Calendar, CalendarLocale, CalendarState, CalendarView, CivilDate, DateRange, ParseDateError,
    Weekday, YearMonth, calendar,
};
#[cfg(feature = "overlays")]
pub use date_picker::{DatePicker, DatePickerState, date_picker};
pub use dialog::{Dialog, DialogShell, alert_dialog, confirm_dialog, dialog_shell, input_dialog};
pub use disclosure_group::{
    DisclosureGroup, disclosure_group, disclosure_group_controlled, disclosure_group_static,
};
pub use drag::{DragPreview, Draggable, DropZone, drag_preview, draggable, drop_zone};
pub use empty_state::{EmptyState, empty_state};
pub use error_state::{ErrorState, error_state};
pub use focus::sync_focus_visibility;
#[cfg(feature = "svg")]
pub use icon::EmbeddedIconSet;
pub use icon::{Icon, IconButton, IconSet, IconSource, icon, icon_button};
#[cfg(feature = "raster-images")]
pub use image::{IMAGE_EXTENSIONS, image_bytes};
pub use image::{Image, image};
pub use interactive_surface::{InteractiveSurface, interactive_surface};
pub use list::{ListItem, ListState, ListView, SelectionState, list_view};
#[cfg(feature = "markdown")]
pub use markdown::{Markdown, markdown};
#[cfg(feature = "overlays")]
pub use menu::{
    ContextMenu, MenuBar, MenuBarDirection, edit_menu, edit_menu_entries, menu_bar, menu_bar_item,
};
#[cfg(feature = "overlays")]
pub use menu::{
    Menu, MenuBarItem, MenuEntry, MenuItem, menu, menu_item, menu_section, menu_separator,
};
#[cfg(feature = "overlays")]
pub use menu_button::{MenuButton, menu_button};
pub use number_input::{NumberInput, NumberInputState, ScrollToStep, number_input};
pub use panel::{Panel, PanelVariant, panel};
pub use progress::{ProgressBar, Spinner, progress_bar, spinner};
pub use radio::{RadioButton, RadioGroup, radio_button, radio_group};
pub use rich_label::{RichLabel, rich_label};
pub use rotatable::{HandleVisibility, Rotatable, rotatable};
pub use scroll_controller::{
    DECELERATION_FAST, DECELERATION_NORMAL, DEFAULT_SCROLL_SENSITIVITY, INPUT_GRACE_PERIOD,
    MAX_MOMENTUM_VELOCITY, RUBBER_BAND_COEFFICIENT, ScrollAxis, ScrollController, ScrollState,
    Scroller, VELOCITY_THRESHOLD, VELOCITY_WINDOW,
};
pub use scroll_view::{ScrollViewBuilder, ScrollbarGutter, scroll_view, scroll_view_static};
pub use scrollbar::{
    BarBuildState, ScrollbarConfig, ScrollbarParts, ScrollbarState, bar_build_state,
    scrollbar_view, scrollbar_view_horizontal,
};
pub use segmented_control::{
    SegmentedControl, segmented_control, segmented_control_controlled, segmented_control_static,
};
#[cfg(feature = "overlays")]
pub use select::{
    Select, SelectOption, SelectState, select, select_items, select_items_with_state,
    select_option, select_static, select_with_state,
};
pub use selectable_text::{SelectableText, SelectableTextState};
pub use shortcut_label::{ShortcutLabel, ShortcutOverlay, shortcut_label, shortcut_overlay};
pub use skeleton::{
    Skeleton, SkeletonLine, skeleton, skeleton_block, skeleton_circle, skeleton_line,
};
pub use slider::{Slider, slider};
pub use split_view::{SplitDirection, SplitView, split_view};
pub use status_bar::{StatusBar, status_bar};
pub use table::{SortDirection, Table, TableColumn, table};
pub use tabs::{Tabs, tabs, tabs_static};
pub use text_area::{TextArea, text_area};
pub use text_input::{TextFieldState, TextInput, text_input};
pub use toast::{Toast, ToastVariant, toast};
#[cfg(feature = "toast")]
pub use toast_host::{MAX_VISIBLE_TOASTS, ToastHost, ToastId, ToastPosition};
pub use toggle::{Toggle, toggle, toggle_knob_key};
#[cfg(feature = "overlays")]
pub use toolbar::{Toolbar, ToolbarItem, toolbar};
#[cfg(feature = "overlays")]
pub use toolbar_overflow::{ToolbarOverflow, ToolbarPriority};
pub use tree_view::{TreeNode, TreeView, tree_view};
pub use viewport::{
    ForeignViewport, ViewportEvent, ViewportMagnifyEvent, ViewportResizeEvent, ViewportScrollEvent,
    foreign_viewport, sync_viewports,
};
pub(crate) use virtual_list::apply_measured_row_heights;
pub use virtual_list::{RowExtent, RowLayout, VirtualList, VirtualListState, virtual_list};
pub use xy_pad::{XyPad, xy_pad};
