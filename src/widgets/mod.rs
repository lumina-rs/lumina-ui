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
// Unique widget key generation
// =============================================================================
//
// Widget keys identify stateful widgets (sliders, text inputs, etc.) across
// rebuilds so hover, focus, animation, and cursor state can be transferred.
// Most widgets use Lumina's path-based auto-keys; the counter here is for
// widgets that need a deterministic key *before* the layout tree is built.
//
// Keys are generated positionally within a scope:
//
// - Outside any component, keys are counted by `ROOT_WIDGET_COUNTER` and
//   look like `slider-0`, `slider-1`, ... — exactly as before.
//
// - Inside a `component(key, ...)` build, keys are counted by that
//   component's own scope counter and prefixed with the component's key,
//   so two sliders in component `"form"` become `form::slider-0` and
//   `form::slider-1`.
//
// Scoping ensures that a component's widget keys are identical whether
// the parent built the component synchronously or the component rebuilt
// itself partially via its own Effect — a prerequisite for `patch_subtree`
// to transfer interaction state correctly during granular rebuilds.
//
// Nested components use only their *innermost* scope key, not the full
// stack. This keeps full-rebuild and partial-rebuild paths consistent:
// when the outer component is rebuilt synchronously the stack holds
// `[outer, inner]`, but when `inner` rebuilds on its own the stack holds
// only `[inner]`. Using the top of the stack produces `inner::slider-0`
// in both cases. Component keys are globally unique by contract, so the
// innermost key is sufficient scope.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};

thread_local! {
    /// Counter for widgets at the root (outside any component scope).
    static ROOT_WIDGET_COUNTER: Cell<u64> = const { Cell::new(0) };

    /// Active component scope stack. Each entry owns its own counter so
    /// nested components don't leak counts into their parent scope.
    static COMPONENT_SCOPES: RefCell<Vec<ComponentScope>> =
        const { RefCell::new(Vec::new()) };
}

struct ComponentScope {
    key: Cow<'static, str>,
    counter: u64,
}

/// Generates a unique default key for a widget within the current build
/// scope. Each widget type passes its own prefix (e.g. `"slider"`,
/// `"text-input"`).
///
/// If called inside a [`crate::component`] build, the returned key is
/// prefixed with the component's key: `counter::slider-0`. Outside any
/// component, keys match the historical format: `slider-0`, `slider-1`.
pub(crate) fn generate_widget_key(prefix: &str) -> String {
    COMPONENT_SCOPES.with(|scopes| {
        let mut scopes = scopes.borrow_mut();
        if let Some(scope) = scopes.last_mut() {
            let id = scope.counter;
            scope.counter += 1;
            format!("{}::{prefix}-{id}", scope.key)
        } else {
            drop(scopes);
            let id = ROOT_WIDGET_COUNTER.with(|c| {
                let v = c.get();
                c.set(v + 1);
                v
            });
            format!("{prefix}-{id}")
        }
    })
}

/// Resets all widget key counters for a new full build cycle.
///
/// Called at the start of each parent rebuild from `reset_build_ids`.
/// Also clears the component scope stack defensively — in normal
/// operation the [`ComponentScopeGuard`] ensures the stack is empty
/// at build boundaries, but clearing here provides a hard reset in
/// case any prior build panicked before guards dropped.
pub(crate) fn reset_widget_keys() {
    ROOT_WIDGET_COUNTER.with(|c| c.set(0));
    COMPONENT_SCOPES.with(|s| s.borrow_mut().clear());
}

/// Enters a widget-key scope for a component build.
///
/// Pushes `scope_key` onto the stack with a fresh counter starting at 0.
/// Widgets created while the returned guard is alive get keys prefixed
/// with `scope_key`. Drop the guard (explicitly or on scope exit) to
/// pop the scope and resume the parent scope's counter where it left off.
///
/// The guard is panic-safe: even if the component's build closure
/// panics, `Drop` pops the scope, preventing the stack from leaking
/// entries into subsequent builds.
pub(crate) fn enter_component_scope(scope_key: Cow<'static, str>) -> ComponentScopeGuard {
    COMPONENT_SCOPES.with(|scopes| {
        scopes.borrow_mut().push(ComponentScope {
            key: scope_key,
            counter: 0,
        });
    });
    ComponentScopeGuard { _priv: () }
}

/// RAII guard that pops the innermost component scope on drop.
///
/// Returned by [`enter_component_scope`]. The guard is intentionally
/// opaque: callers cannot construct one directly, ensuring every push
/// is paired with a pop.
pub(crate) struct ComponentScopeGuard {
    _priv: (),
}

impl Drop for ComponentScopeGuard {
    fn drop(&mut self) {
        COMPONENT_SCOPES.with(|scopes| {
            scopes.borrow_mut().pop();
        });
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
    fn reset_clears_root_and_scopes() {
        reset();
        // Leak a scope on purpose (no guard drop).
        COMPONENT_SCOPES.with(|s| {
            s.borrow_mut().push(ComponentScope {
                key: Cow::Borrowed("leaked"),
                counter: 5,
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

mod badge;
mod breadcrumb;
mod button;
mod checkbox;
mod color_picker;
#[cfg(feature = "overlays")]
mod color_swatch;
mod dialog;
mod disclosure_group;
pub mod drag;
mod empty_state;
mod error_boundary;
mod icon;
mod image;
mod list;
#[cfg(feature = "overlays")]
pub(crate) mod menu;
mod number_input;
mod panel;
mod progress;
mod radio;
mod rich_label;
pub mod rotatable;
mod scroll_controller;
mod scroll_view;
mod scrollbar;
#[cfg(feature = "overlays")]
mod select;
mod shortcut_label;
mod skeleton;
mod slider;
mod split_view;
mod status_bar;
mod table;
mod tabs;
mod text_area;
mod text_input;
mod toast;
#[cfg(feature = "toast")]
pub(crate) mod toast_host;
mod toggle;
#[cfg(feature = "overlays")]
mod toolbar;
mod tree_view;
pub mod validation;
mod virtual_list;
mod xy_pad;

pub use badge::{Badge, BadgeVariant, Chip, badge, chip};
pub use breadcrumb::{Breadcrumb, breadcrumb};
pub use button::{Button, ButtonTextInfo, ButtonVariant, button};
pub use checkbox::{Checkbox, checkbox};
pub use color_picker::{ColorPicker, Hsl, Hsv, color_picker, color_picker_static};
#[cfg(feature = "overlays")]
pub use color_swatch::{ColorSwatch, ColorSwatchState, color_swatch};
pub use dialog::{Dialog, alert_dialog, confirm_dialog, input_dialog};
pub use disclosure_group::{DisclosureGroup, disclosure_group, disclosure_group_static};
pub use drag::{DragPreview, Draggable, DropZone, drag_preview, draggable, drop_zone};
pub use empty_state::{EmptyState, empty_state};
pub use error_boundary::{
    BoundaryReset, CaughtPanic, ErrorBoundary, ErrorState, error_boundary, error_state,
    install_panic_capture,
};
pub use icon::{EmbeddedIconSet, Icon, IconButton, IconSet, IconSource, icon, icon_button};
pub use image::{Image, image};
pub use list::{ListItem, ListState, ListView, SelectionState, list_view};
#[cfg(feature = "overlays")]
pub use menu::{ContextMenu, MenuBar, MenuBarDirection, menu_bar, menu_bar_item};
#[cfg(feature = "overlays")]
pub use menu::{
    Menu, MenuBarItem, MenuEntry, MenuItem, menu, menu_item, menu_section, menu_separator,
};
pub use number_input::{NumberInput, NumberInputState, number_input};
pub use panel::{Panel, panel};
pub use progress::{ProgressBar, Spinner, progress_bar, spinner};
pub use radio::{RadioButton, RadioGroup, radio_button, radio_group};
pub use rich_label::{RichLabel, rich_label};
pub use rotatable::{Rotatable, rotatable};
pub use scroll_controller::{
    DECELERATION_FAST, DECELERATION_NORMAL, DEFAULT_SCROLL_SENSITIVITY, INPUT_GRACE_PERIOD,
    MAX_MOMENTUM_VELOCITY, RUBBER_BAND_COEFFICIENT, ScrollAxis, ScrollController, ScrollState,
    Scroller, VELOCITY_THRESHOLD, VELOCITY_WINDOW,
};
pub use scroll_view::{ScrollViewBuilder, scroll_view};
pub use scrollbar::{ScrollbarConfig, ScrollbarState, scrollbar_view, scrollbar_view_horizontal};
#[cfg(feature = "overlays")]
pub use select::{Select, SelectOption, select, select_items, select_option, select_static};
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
pub use tree_view::{TreeNode, TreeView, tree_view};
pub use virtual_list::{RowExtent, RowLayout, VirtualList, VirtualListState, virtual_list};
pub use xy_pad::{XyPad, xy_pad};
