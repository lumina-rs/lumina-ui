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
// New View-based widgets
// =============================================================================

mod button_view;

pub use button_view::{button, Button, ButtonTextInfo, ButtonVariant};

// =============================================================================
// Legacy widgets (to be removed)
// =============================================================================

pub mod button;
pub mod label;
pub mod text_input;
pub mod slider;
pub mod panel;
pub mod scroll_view;
pub mod checkbox;
pub mod list;
