//! Overlay system for tooltips, dropdowns, and modals.
//!
//! The overlay system provides declarative components that render above the main
//! content with proper z-ordering, positioning, and event handling.
//!
//! # Architecture
//!
//! Overlays are fully integrated with Lumina's ViewTree:
//!
//! 1. **Components** (Modal, Tooltip, Dropdown) register via `View::user_data()`
//! 2. **StandardResolver** discovers registrations during layout
//! 3. **ViewTree** automatically manages overlay lifecycle, events, and rendering
//!
//! # Usage
//!
//! ```ignore
//! use lumina::{Signal, ViewTree};
//! use lumina_ui::overlay::{Modal, StandardResolver};
//!
//! // One-time setup - install the resolver
//! let mut tree = ViewTree::new(View::new())?;
//! tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
//!
//! // Build UI with declarative overlays
//! let show_modal = Signal::new(false);
//! let ui = vstack([
//!     Modal::new(&show_modal)
//!         .trigger(button("Open").build())
//!         .content(|| dialog_content())
//!         .build(),
//! ]).build();
//!
//! // Event loop - ZERO overlay-specific code!
//! tree.set_root(ui)?;
//! tree.compute_layout_with_text(w, h, &mut measurer)?;  // Discovers overlays
//! tree.handle_pointer_event(event, kind);               // Routes to overlays
//! renderer.frame(clear, time).view_tree(&tree).present()?;  // Renders overlays
//! ```
//!
//! # Components
//!
//! | Component | Description | Backdrop | Focus Trap |
//! |-----------|-------------|----------|------------|
//! | [`Modal`] | Centered dialog | Scrim/Blur | Yes |
//! | [`Tooltip`] | Hover hints | None | No |
//! | [`Dropdown`] | Anchored menus | None | Yes |
//! | [`Popover`] | Anchored panels (color picker, xy pad) | None | Opt-in |
mod components;
pub(crate) mod registration;
mod resolver;
mod types;

#[cfg(feature = "toast")]
pub use components::ToastLayerExt;
pub use components::{
    Dropdown, Floating, Modal, Popover, PresentExt, Presented, Tooltip, popover_panel,
};
#[cfg(feature = "toast")]
pub use registration::ToastStackRegistration;
pub use registration::{
    ContextMenuRegistration, DropdownRegistration, FloatingRegistration, OverlayRegistration,
    PopoverRegistration, PresentationRegistration, TooltipContent, TooltipRegistration,
    UserDismissReason, generate_overlay_key,
};
pub use resolver::StandardResolver;
pub use types::{Alignment, Detent, DrawerEdge, ModalBackdrop, PopoverSurface, Presentation};

// Re-export lumina's overlay types for convenience
pub use lumina::layout::{Backdrop, OverlayLayer, OverlayResolver};
