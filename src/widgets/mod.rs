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
//! use lumina::EventResult;
//!
//! // Simple button
//! let btn = button("Click me")
//!     .build()
//!     .on_click(|_| {
//!         println!("Clicked!");
//!         EventResult::Consume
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
// View-based widgets
// =============================================================================

mod button_view;
mod checkbox_view;
mod list_view;
mod panel_view;
mod scroll_view;
mod slider_view;

pub use button_view::{button, Button, ButtonTextInfo, ButtonVariant};
pub use checkbox_view::{checkbox, Checkbox};
pub use panel_view::{panel, Panel};
pub use slider_view::{slider, Slider};
pub use list_view::{
    list_view, scrollbar_view, ListItem, ListView, ScrollAxis, ScrollbarConfig, ScrollbarState,
    ScrollController, ScrollState, SelectionState, DECELERATION_FAST, DECELERATION_NORMAL,
    DEFAULT_FRICTION, DEFAULT_SCROLL_SENSITIVITY, INPUT_GRACE_PERIOD, MAX_MOMENTUM_VELOCITY,
    RUBBER_BAND_COEFFICIENT, VELOCITY_THRESHOLD, VELOCITY_WINDOW,
};
pub use scroll_view::{
    apply_scroll_offset, apply_scroll_offset_2d, apply_scroll_offset_2d_current,
    apply_scroll_offset_current, scroll_view, ScrollViewBuilder,
};
