//! High-level overlay components (Modal, Tooltip, Dropdown, ContextMenu).
//!
//! These components provide a container-based API familiar to web developers.
//! Each component wraps a trigger view and attaches registration data via `user_data`.
//!
//! All builders degrade gracefully when misconfigured: a missing trigger
//! returns an empty `View`, missing content returns the trigger unchanged.
//! No builder will panic.
//!
//! # Example
//!
//! ```ignore
//! use lumina::Signal;
//! use lumina_ui::{Modal, Tooltip, Dropdown, button, vstack, label};
//!
//! // Modal with trigger
//! let show_settings = Signal::new(false);
//! let modal = Modal::new(&show_settings)
//!     .trigger(button("Settings").build())
//!     .content(|| settings_panel())
//!     .build();
//!
//! // Tooltip
//! let tooltip = Tooltip::new("Keyboard shortcut: ⌘S")
//!     .trigger(button("Save").build())
//!     .build();
//!
//! // Dropdown
//! let show_menu = Signal::new(false);
//! let dropdown = Dropdown::new(&show_menu)
//!     .trigger(button("Options").build())
//!     .content(|| menu_items())
//!     .build();
//! ```

use std::sync::Arc;
use std::time::Duration;

use lumina::{EventResult, Signal, View};

use super::registration::{
    generate_overlay_key, ContextMenuRegistration, DropdownRegistration, ModalRegistration,
    OverlayRegistration, TooltipContent, TooltipRegistration, UserDismissReason,
};
use super::types::{Alignment, ModalBackdrop};

// =============================================================================
// Modal Component
// =============================================================================

/// Builder for modal dialogs.
///
/// Modals are centered overlays that optionally block background interaction,
/// trap focus, and show a backdrop (scrim or blur).
///
/// # Example
///
/// ```ignore
/// let show = Signal::new(false);
///
/// let modal = Modal::new(&show)
///     .trigger(button("Open").build())
///     .content(|| {
///         vstack([
///             label("Modal Content").build(),
///             button("Close")
///                 .on_click({
///                     let show = show.clone();
///                     move |_| {
///                         show.set(false);
///                         EventResult::Consume
///                     }
///                 })
///                 .build(),
///         ]).build()
///     })
///     .build();
/// ```
pub struct Modal {
    key: Option<String>,
    visible: Signal<bool>,
    trigger: Option<View>,
    content: Option<Arc<dyn Fn() -> View>>,
    backdrop: ModalBackdrop,
    dismiss_on_outside: bool,
    dismiss_on_escape: bool,
    trap_focus: bool,
    on_dismiss: Option<Arc<dyn Fn(UserDismissReason)>>,
}

impl Modal {
    /// Creates a modal bound to a visibility signal.
    ///
    /// The modal shows when the signal is true and hides when false.
    /// User interactions (Escape, click-outside) set the signal to false.
    pub fn new(visible: &Signal<bool>) -> Self {
        Self {
            key: None,
            visible: visible.clone(),
            trigger: None,
            content: None,
            backdrop: ModalBackdrop::default(),
            dismiss_on_outside: true,
            dismiss_on_escape: true,
            trap_focus: true,
            on_dismiss: None,
        }
    }

    /// Sets a stable key for this modal.
    ///
    /// If not set, a unique key is auto-generated. Use this when you need
    /// to reference the modal by a known key.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the trigger view (e.g., button that opens the modal).
    ///
    /// Click events on the trigger automatically set the visibility signal to true.
    /// If not provided, the modal is "headless" and controlled entirely via the signal.
    pub fn trigger(mut self, view: View) -> Self {
        self.trigger = Some(view);
        self
    }

    /// Sets the content shown in the modal when visible.
    ///
    /// The content function is called each time the modal opens.
    /// If not set, `build()` returns the trigger view unchanged.
    pub fn content<F: Fn() -> View + 'static>(mut self, f: F) -> Self {
        self.content = Some(Arc::new(f));
        self
    }

    /// Sets the backdrop style (default: scrim with 50% black).
    pub fn backdrop(mut self, backdrop: ModalBackdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    /// Sets whether clicking outside dismisses the modal (default: true).
    pub fn dismiss_on_outside(mut self, dismiss: bool) -> Self {
        self.dismiss_on_outside = dismiss;
        self
    }

    /// Sets whether Escape key dismisses the modal (default: true).
    pub fn dismiss_on_escape(mut self, dismiss: bool) -> Self {
        self.dismiss_on_escape = dismiss;
        self
    }

    /// Sets whether to trap focus within the modal (default: true).
    pub fn trap_focus(mut self, trap: bool) -> Self {
        self.trap_focus = trap;
        self
    }

    /// Sets a callback invoked when the modal is dismissed by user interaction.
    pub fn on_dismiss<F: Fn(UserDismissReason) + 'static>(mut self, f: F) -> Self {
        self.on_dismiss = Some(Arc::new(f));
        self
    }

    /// Builds the modal container view.
    ///
    /// Returns the trigger (or an empty headless view) with the modal
    /// registration attached. If no content was set, returns the trigger
    /// unchanged.
    pub fn build(self) -> View {
        let Some(content) = self.content else {
            tracing::warn!("Modal::build() called without .content() — modal will not appear");
            return self.trigger.unwrap_or_default();
        };

        let stable_key = self.key.unwrap_or_else(|| generate_overlay_key("modal"));

        let registration = OverlayRegistration::Modal(ModalRegistration {
            visible: self.visible.clone(),
            content,
            backdrop: self.backdrop,
            dismiss_on_outside: self.dismiss_on_outside,
            dismiss_on_escape: self.dismiss_on_escape,
            trap_focus: self.trap_focus,
            on_dismiss: self.on_dismiss,
        });

        let trigger = self.trigger.unwrap_or_default();
        let visible = self.visible;
        trigger
            .key(stable_key)
            .user_data(registration)
            .on_click(move |_| {
                visible.set(true);
                EventResult::Consume
            })
    }
}

// =============================================================================
// Tooltip Component
// =============================================================================

/// Builder for tooltips.
///
/// Tooltips appear on hover after a delay and auto-dismiss when the mouse leaves.
///
/// # Example
///
/// ```ignore
/// // Simple text tooltip
/// let tooltip = Tooltip::new("Save document (⌘S)")
///     .trigger(button("Save").build())
///     .build();
///
/// // Custom content tooltip
/// let tooltip = Tooltip::custom(|| {
///         vstack([
///             label("Pro Tip").build(),
///             label("Hold Shift for more options").build(),
///         ]).build()
///     })
///     .trigger(button("Options").build())
///     .build();
/// ```
pub struct Tooltip {
    key: Option<String>,
    trigger: Option<View>,
    content: TooltipContent,
    placement: Alignment,
    delay: Duration,
    offset: f32,
    flip: bool,
}

impl Tooltip {
    /// Creates a text tooltip.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            key: None,
            trigger: None,
            content: TooltipContent::Text(text.into()),
            placement: Alignment::Top,
            delay: Duration::from_millis(500),
            offset: 4.0,
            flip: true,
        }
    }

    /// Creates a tooltip with custom content.
    pub fn custom<F: Fn() -> View + Send + Sync + 'static>(content: F) -> Self {
        Self {
            key: None,
            trigger: None,
            content: TooltipContent::Custom(Arc::new(content)),
            placement: Alignment::Top,
            delay: Duration::from_millis(500),
            offset: 4.0,
            flip: true,
        }
    }

    /// Sets a stable key for this tooltip.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the trigger view (hover target).
    ///
    /// If not set, `build()` returns an empty `View`.
    pub fn trigger(mut self, view: View) -> Self {
        self.trigger = Some(view);
        self
    }

    /// Sets the preferred placement (default: Top).
    pub fn placement(mut self, placement: Alignment) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the delay before showing (default: 500ms).
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Sets the offset from trigger edge (default: 4.0).
    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    /// Sets whether to flip if clipped by viewport (default: true).
    pub fn flip(mut self, flip: bool) -> Self {
        self.flip = flip;
        self
    }

    /// Builds the tooltip container view.
    ///
    /// If no trigger was set, returns an empty `View`.
    pub fn build(self) -> View {
        let Some(trigger) = self.trigger else {
            tracing::warn!("Tooltip::build() called without .trigger() — tooltip will not appear");
            return View::new();
        };

        let stable_key = self.key.unwrap_or_else(|| generate_overlay_key("tooltip"));

        let registration = OverlayRegistration::Tooltip(TooltipRegistration {
            content: self.content,
            placement: self.placement,
            delay: self.delay,
            offset: self.offset,
            flip: self.flip,
        });

        trigger.key(stable_key).user_data(registration)
    }
}

// =============================================================================
// Dropdown Component
// =============================================================================

/// Builder for dropdown menus.
///
/// Dropdowns are anchored overlays that appear on click and dismiss on
/// click-outside or selection.
///
/// # Example
///
/// ```ignore
/// let show_menu = Signal::new(false);
///
/// let dropdown = Dropdown::new(&show_menu)
///     .trigger(button("Options ▾").build())
///     .content(|| {
///         vstack([
///             menu_item("Edit"),
///             menu_item("Duplicate"),
///             divider(),
///             menu_item("Delete").variant(Danger),
///         ]).build()
///     })
///     .placement(Alignment::BottomStart)
///     .build();
/// ```
pub struct Dropdown {
    key: Option<String>,
    visible: Signal<bool>,
    trigger: Option<View>,
    content: Option<Arc<dyn Fn() -> View>>,
    placement: Alignment,
    offset: f32,
    flip: bool,
    dismiss_on_outside: bool,
    dismiss_on_select: bool,
    blocks_pointer: bool,
}

impl Dropdown {
    /// Creates a dropdown bound to a visibility signal.
    ///
    /// The dropdown shows when the signal is true and hides when false.
    pub fn new(visible: &Signal<bool>) -> Self {
        Self {
            key: None,
            visible: visible.clone(),
            trigger: None,
            content: None,
            placement: Alignment::BottomStart,
            offset: 4.0,
            flip: true,
            dismiss_on_outside: true,
            dismiss_on_select: true,
            blocks_pointer: true,
        }
    }

    /// Sets a stable key for this dropdown.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the trigger view (e.g., button that opens the dropdown).
    ///
    /// If not set, `build()` returns an empty `View`.
    pub fn trigger(mut self, view: View) -> Self {
        self.trigger = Some(view);
        self
    }

    /// Sets the content shown in the dropdown when visible.
    ///
    /// If not set, `build()` returns the trigger unchanged.
    pub fn content<F: Fn() -> View + 'static>(mut self, f: F) -> Self {
        self.content = Some(Arc::new(f));
        self
    }

    /// Sets the preferred placement (default: BottomStart).
    pub fn placement(mut self, placement: Alignment) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the offset from trigger edge (default: 4.0).
    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    /// Sets whether to flip if clipped by viewport (default: true).
    pub fn flip(mut self, flip: bool) -> Self {
        self.flip = flip;
        self
    }

    /// Sets whether clicking outside dismisses (default: true).
    pub fn dismiss_on_outside(mut self, dismiss: bool) -> Self {
        self.dismiss_on_outside = dismiss;
        self
    }

    /// Sets whether selection dismisses (default: true).
    pub fn dismiss_on_select(mut self, dismiss: bool) -> Self {
        self.dismiss_on_select = dismiss;
        self
    }

    /// Sets whether this dropdown blocks pointer events from reaching the main tree (default: true).
    ///
    /// Set to `false` for submenus or menu bar dropdowns where hover events
    /// should propagate to parent layers.
    pub fn blocks_pointer(mut self, blocks: bool) -> Self {
        self.blocks_pointer = blocks;
        self
    }

    /// Builds the dropdown container view.
    ///
    /// If no trigger was set, returns an empty `View`.
    /// If no content was set, returns the trigger unchanged.
    pub fn build(self) -> View {
        let Some(trigger) = self.trigger else {
            tracing::warn!("Dropdown::build() called without .trigger() — dropdown will not appear");
            return View::new();
        };

        let Some(content) = self.content else {
            tracing::warn!("Dropdown::build() called without .content() — dropdown will not appear");
            return trigger;
        };

        let stable_key = self.key.unwrap_or_else(|| generate_overlay_key("dropdown"));

        let registration = OverlayRegistration::Dropdown(DropdownRegistration {
            visible: self.visible.clone(),
            content,
            placement: self.placement,
            offset: self.offset,
            flip: self.flip,
            dismiss_on_outside: self.dismiss_on_outside,
            dismiss_on_select: self.dismiss_on_select,
            blocks_pointer: self.blocks_pointer,
        });

        let visible = self.visible;
        trigger
            .key(stable_key)
            .user_data(registration)
            .on_click(move |_| {
                visible.set(!visible.get());
                EventResult::Consume
            })
    }
}

// =============================================================================
// ContextMenu Component
// =============================================================================

/// Builder for context menus (right-click menus).
///
/// Attaches a right-click handler to a trigger view that opens a menu
/// at the pointer position.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::{ContextMenu, menu_item, menu_separator, MenuEntry};
///
/// let canvas = ContextMenu::new()
///     .trigger(View::new().text("Right-click me"))
///     .items(vec![
///         menu_item("Cut").shortcut("⌘X").build(),
///         menu_item("Copy").shortcut("⌘C").build(),
///         menu_item("Paste").shortcut("⌘V").build(),
///         menu_separator(),
///         menu_item("Select All").shortcut("⌘A").build(),
///     ])
///     .build();
/// ```
pub struct ContextMenu {
    key: Option<String>,
    trigger: Option<View>,
    content: ContextMenuContent,
    dismiss_on_outside: bool,
}

/// Content source for a context menu.
enum ContextMenuContent {
    /// No content set yet.
    None,
    /// Menu items — auto-wires close_signal.
    Items(Vec<crate::widgets::MenuEntry>),
    /// Custom content builder.
    Custom(Arc<dyn Fn() -> View>),
}

impl ContextMenu {
    /// Creates a new context menu builder.
    pub fn new() -> Self {
        Self {
            key: None,
            trigger: None,
            content: ContextMenuContent::None,
            dismiss_on_outside: true,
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
    ///
    /// # Example
    ///
    /// ```ignore
    /// ContextMenu::new()
    ///     .trigger(my_view)
    ///     .items(vec![
    ///         menu_item("Cut").shortcut("⌘X").build(),
    ///         menu_item("Copy").shortcut("⌘C").build(),
    ///         menu_separator(),
    ///         menu_item("Delete").build(),
    ///     ])
    ///     .build()
    /// ```
    pub fn items(mut self, items: Vec<crate::widgets::MenuEntry>) -> Self {
        self.content = ContextMenuContent::Items(items);
        self
    }

    /// Sets custom content for the context menu.
    ///
    /// For menu-style content, prefer `.items()` which auto-wires close behavior.
    pub fn content<F: Fn() -> View + 'static>(mut self, f: F) -> Self {
        self.content = ContextMenuContent::Custom(Arc::new(f));
        self
    }

    /// Sets whether clicking outside dismisses (default: true).
    pub fn dismiss_on_outside(mut self, dismiss: bool) -> Self {
        self.dismiss_on_outside = dismiss;
        self
    }

    /// Builds the context menu container view.
    ///
    /// If no trigger was set, returns an empty `View`.
    /// If no content was set (or items is empty), returns the trigger unchanged.
    pub fn build(self) -> View {
        let Some(trigger) = self.trigger else {
            tracing::warn!("ContextMenu::build() called without .trigger() — context menu will not appear");
            return View::new();
        };

        let visible = Signal::new(false);
        let position = Signal::new((0.0_f32, 0.0_f32));

        let content: Arc<dyn Fn() -> View> = match self.content {
            ContextMenuContent::Items(items) if items.is_empty() => {
                tracing::warn!("ContextMenu::build() called with empty items — context menu will not appear");
                return trigger;
            }
            ContextMenuContent::None => {
                tracing::warn!("ContextMenu::build() called without .items() or .content() — context menu will not appear");
                return trigger;
            }
            ContextMenuContent::Items(items) => {
                let close_signal = visible.clone();
                Arc::new(move || {
                    crate::widgets::menu(items.clone())
                        .close_signal(&close_signal)
                        .build()
                })
            }
            ContextMenuContent::Custom(f) => f,
        };

        let stable_key = self.key.unwrap_or_else(|| generate_overlay_key("context-menu"));

        let registration = OverlayRegistration::ContextMenu(ContextMenuRegistration {
            visible: visible.clone(),
            position: position.clone(),
            content,
            dismiss_on_outside: self.dismiss_on_outside,
        });

        trigger
            .key(stable_key)
            .user_data(registration)
            .on_context_menu(move |e| {
                position.set((e.x, e.y));
                visible.set(true);
                EventResult::Consume
            })
    }
}

impl Default for ContextMenu {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_builder_defaults() {
        let visible = Signal::new(false);
        let modal = Modal::new(&visible);

        assert!(modal.dismiss_on_outside);
        assert!(modal.dismiss_on_escape);
        assert!(modal.trap_focus);
    }

    #[test]
    fn modal_without_content_returns_trigger() {
        let visible = Signal::new(false);
        let _view = Modal::new(&visible)
            .trigger(View::new())
            .build();
    }

    #[test]
    fn tooltip_text_builder() {
        let tooltip = Tooltip::new("Help text");

        assert_eq!(tooltip.delay, Duration::from_millis(500));
        assert_eq!(tooltip.offset, 4.0);
        assert!(tooltip.flip);
    }

    #[test]
    fn tooltip_without_trigger_returns_empty() {
        let _view = Tooltip::new("Test").build();
    }

    #[test]
    fn dropdown_builder_defaults() {
        let visible = Signal::new(false);
        let dropdown = Dropdown::new(&visible);

        assert_eq!(dropdown.placement, Alignment::BottomStart);
        assert!(dropdown.dismiss_on_outside);
        assert!(dropdown.dismiss_on_select);
    }

    #[test]
    fn dropdown_without_trigger_returns_empty() {
        let visible = Signal::new(false);
        let _view = Dropdown::new(&visible)
            .content(|| View::new())
            .build();
    }

    #[test]
    fn dropdown_without_content_returns_trigger() {
        let visible = Signal::new(false);
        let _view = Dropdown::new(&visible)
            .trigger(View::new())
            .build();
    }

    #[test]
    fn context_menu_builder_defaults() {
        let cm = ContextMenu::new();
        assert!(cm.dismiss_on_outside);
        assert!(cm.key.is_none());
        assert!(cm.trigger.is_none());
        assert!(matches!(cm.content, ContextMenuContent::None));
    }

    #[test]
    fn context_menu_without_trigger_returns_empty() {
        let _view = ContextMenu::new()
            .content(|| View::new())
            .build();
    }

    #[test]
    fn context_menu_without_content_returns_trigger() {
        let _view = ContextMenu::new()
            .trigger(View::new().text("hello"))
            .build();
    }
}
