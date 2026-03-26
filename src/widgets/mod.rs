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

thread_local! {
    static WIDGET_KEY_COUNTER: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Generates a unique default key for a widget within a single build cycle.
///
/// Each widget type passes its own prefix (e.g. `"slider"`, `"text-input"`).
/// The counter increments per call, producing keys like `"slider-0"`, `"slider-1"`.
/// Call [`reset_widget_keys`] at the start of each build cycle.
pub(crate) fn generate_widget_key(prefix: &str) -> String {
    let id = WIDGET_KEY_COUNTER.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    });
    format!("{prefix}-{id}")
}

/// Resets the widget key counter for a new build cycle.
pub(crate) fn reset_widget_keys() {
    WIDGET_KEY_COUNTER.with(|c| c.set(0));
}

// =============================================================================
// View-based widgets
// =============================================================================

mod button;
mod checkbox;
mod color_picker;
mod icon;
mod image;
mod list;
pub(crate) mod menu;
mod panel;
mod rich_label;
mod scroll_view;
mod select;
mod slider;
mod split_view;
mod table;
mod tabs;
mod text_input;
mod toast;
mod number_input;
mod progress;
mod radio;
mod text_area;
mod toggle;
mod tree_view;
mod dialog;
mod badge;
mod breadcrumb;
mod shortcut_label;
mod status_bar;
mod toolbar;
pub mod drag;
pub mod validation;

pub use button::{button, Button, ButtonTextInfo, ButtonVariant};
pub use icon::{icon, icon_button, EmbeddedIconSet, Icon, IconButton, IconSet, IconSource};
pub use image::{image, Image};
pub use checkbox::{checkbox, Checkbox};
pub use color_picker::{color_picker, ColorPicker, Hsl, Hsv};
pub use panel::{panel, Panel};
pub use progress::{progress_bar, spinner, ProgressBar, Spinner};
pub use radio::{radio_button, radio_group, RadioButton, RadioGroup};
pub use rich_label::{rich_label, RichLabel};
pub use select::{select, select_items, select_option, select_static, Select, SelectOption};
pub use slider::{slider, Slider};
pub use split_view::{split_view, SplitDirection, SplitView};
pub use table::{table, SortDirection, Table, TableColumn};
pub use tabs::{tabs, tabs_static, Tabs};
pub use text_input::{text_input, TextFieldState, TextInput};
pub use toast::{toast, Toast, ToastVariant};
pub use text_area::{text_area, TextArea};
pub use toggle::{toggle, toggle_knob_key, Toggle};
pub use number_input::{number_input, NumberInput, NumberInputState};
pub use tree_view::{tree_view, TreeNode, TreeView};
pub use dialog::{confirm_dialog, alert_dialog, input_dialog, Dialog};
pub use badge::{badge, chip, Badge, BadgeVariant, Chip};
pub use breadcrumb::{breadcrumb, Breadcrumb};
pub use shortcut_label::{shortcut_label, shortcut_overlay, ShortcutLabel, ShortcutOverlay};
pub use status_bar::{status_bar, StatusBar};
pub use toolbar::{toolbar, Toolbar, ToolbarItem};
pub use drag::{draggable, drop_zone, drag_preview, Draggable, DropZone, DragPreview};
pub use menu::{menu, menu_item, menu_section, menu_separator, Menu, MenuBarItem, MenuEntry, MenuItem};
#[cfg(feature = "overlays")]
pub use menu::{menu_bar, menu_bar_item, ContextMenu, MenuBar, MenuBarDirection};
pub use list::{
    list_view, scrollbar_view, ListItem, ListView, ScrollAxis, ScrollbarConfig, ScrollbarState,
    ScrollController, ScrollState, SelectionState, DECELERATION_FAST, DECELERATION_NORMAL,
    DEFAULT_FRICTION, DEFAULT_SCROLL_SENSITIVITY, INPUT_GRACE_PERIOD, MAX_MOMENTUM_VELOCITY,
    RUBBER_BAND_COEFFICIENT, VELOCITY_THRESHOLD, VELOCITY_WINDOW,
};
pub use scroll_view::{
    apply_scroll_offset, apply_scroll_offset_2d, apply_scroll_offset_2d_current,
    apply_scroll_offset_current, scroll_view, ScrollViewBuilder,
};
