//! Overlay system for tooltips, dropdowns, modals, and alerts.
//!
//! The overlay system provides a way to display UI elements that float above
//! the main content, with proper z-ordering, positioning, animations, and
//! event handling.
//!
//! # Architecture
//!
//! The overlay system sits alongside the main `ViewTree`, intercepting events
//! and rendering overlays above the main UI:
//!
//! ```text
//! Pointer/Key Event
//!        │
//!        ▼
//! OverlayManager::handle_event()
//!   1. Hit-test overlays (topmost first)
//!   2. If hit → dispatch to overlay
//!   3. If click-outside → dismiss eligible
//!   4. If modal blocking → consume event
//!        │
//!        ▼ (if not consumed)
//! ViewTree::handle_pointer_event()
//! ```
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::overlay::{OverlayManager, ModalOptions, DropdownOptions};
//!
//! // Create overlay manager
//! let mut overlays = OverlayManager::new(800.0, 600.0);
//!
//! // Show a modal
//! let modal_content = vstack([
//!     label("Confirm delete?").build(),
//!     hstack([
//!         button("Cancel").build(),
//!         button("Delete").variant(ButtonVariant::Danger).build(),
//!     ]).build(),
//! ]).build();
//!
//! let modal_id = overlays.modal(modal_content, ModalOptions::default())?;
//!
//! // In event loop:
//! if overlays.handle_pointer_event(event, kind) {
//!     // Event was consumed by overlay
//! } else {
//!     // Pass to main ViewTree
//!     tree.handle_pointer_event(event, kind);
//! }
//!
//! // In render loop:
//! overlays.tick(dt); // Advance animations
//! overlays.compute_layout(&tree, &mut measurer)?;
//!
//! // Combine quads
//! let mut quads = tree.generate_quads();
//! quads.extend(overlays.generate_quads());
//! ```
//!
//! # Overlay Types
//!
//! | Type | Focus Trap | Click-Outside | Escape | Backdrop |
//! |------|------------|---------------|--------|----------|
//! | Tooltip | No | No | No | None |
//! | Dropdown | No | Yes | Yes | None |
//! | Modal | Yes | Optional | Yes | Scrim/Blur |
//! | Alert | Yes | No | Optional | Scrim/Blur |
//!
//! # Z-Ordering
//!
//! Overlays are rendered above the main UI with z-index starting at 1000:
//!
//! ```text
//! Main ViewTree:    0 - 999
//! Overlay base:     1000
//! Per overlay:      +100 per stack level
//! Per kind:         +10 * priority
//! ```

mod entry;
mod manager;
mod options;
mod types;

pub use entry::OverlayEntry;
pub use manager::OverlayManager;
pub use options::{DropdownOptions, ModalOptions, TooltipOptions};
pub use types::{
    Alignment, AnimationState, DismissReason, ModalBackdrop, OverlayId, OverlayKind,
    OverlayPosition,
};

// Re-export FocusDirection for arrow key navigation in overlays
pub use lumina::FocusDirection;
