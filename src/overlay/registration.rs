//! Registration types for overlay components.
//!
//! These types are attached to Views via `user_data` and discovered by
//! `OverlayContext::sync_with_tree()` to manage overlay lifecycle.

use std::rc::Rc;
use std::time::Duration;

use lumina::{Signal, View};

use super::types::{Alignment, ModalBackdrop, PopoverSurface, Presentation};

use crate::widgets::{KeySpace, generate_scoped_key, reset_scoped_keys};

/// Generates a deterministic key for custom overlay registrations.
///
/// Built-in overlay builders ([`Modal`](super::Modal), [`Tooltip`](super::Tooltip),
/// [`Dropdown`](super::Dropdown), [`Popover`](super::Popover), [`Presented`](super::Presented),
/// [`Floating`](super::Floating)) no longer rely on this counter — they preserve
/// explicit trigger keys or inherit structural auto-keys anchored to the nearest
/// declared ancestor key so conditional siblings never renumber them. This helper
/// remains available for custom overlay integrations that still want a scoped
/// build-cycle key.
pub fn generate_overlay_key(prefix: &str) -> String {
    generate_scoped_key(KeySpace::Overlay, prefix)
}

/// Resets the overlay key counter. Call at the start of each build cycle
/// so that `generate_overlay_key` produces deterministic keys.
pub fn reset_overlay_keys() {
    reset_scoped_keys(KeySpace::Overlay);
}

/// Reason an overlay was dismissed by user interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum UserDismissReason {
    /// User clicked outside the overlay.
    ClickedOutside,
    /// User pressed Escape key.
    PressedEscape,
    /// User swiped the surface toward its exit edge (sheet down, drawer out).
    Swiped,
    /// Programmatic close.
    Programmatic,
}

/// Overlay registration data attached to Views via `user_data`.
///
/// `OverlayContext::sync_with_tree()` discovers these registrations
/// and creates/destroys overlays based on their state.
#[derive(Clone)]
#[non_exhaustive]
pub enum OverlayRegistration {
    /// Presentation registration — modal, sheet, drawer, or fullscreen cover.
    ///
    /// The [`Modal`](super::Modal) builder produces a centered
    /// [`Presentation::Modal`](super::Presentation::Modal) through this variant,
    /// so there is one presentation code path.
    Presentation(PresentationRegistration),
    /// Tooltip registration.
    Tooltip(TooltipRegistration),
    /// Dropdown menu registration.
    Dropdown(DropdownRegistration),
    /// Popover panel registration (anchored non-menu control).
    Popover(PopoverRegistration),
    /// Context menu registration (right-click menu).
    ContextMenu(ContextMenuRegistration),
    /// Lightweight floating overlay — renders content as-is, no backdrop,
    /// does not block pointer events. Useful for transient visual indicators
    /// (selection marquees, drag previews) that must render above main-tree text.
    Floating(FloatingRegistration),
    /// Corner toast stack — a full-viewport, content-hit-tested layer above
    /// presentations (a toast must be visible over a modal). Attached once at
    /// the root via [`ToastLayerExt::toasts`](super::ToastLayerExt); the
    /// resolver rebuilds one keyed card per active toast every frame.
    #[cfg(feature = "toast")]
    ToastStack(ToastStackRegistration),
}

/// Registration data for a presented view (modal, sheet, drawer, fullscreen).
///
/// Discovered by [`StandardResolver`](super::StandardResolver) and turned into
/// a single `OverlayLayer` whose anchor, backdrop, and entry transition follow
/// the [`Presentation`] style. The existing [`Modal`](super::Modal) builder
/// emits this with [`Presentation::Modal`].
#[derive(Clone)]
#[non_exhaustive]
pub struct PresentationRegistration {
    /// Controls visibility — when true, the presentation is shown.
    pub visible: Signal<bool>,

    /// Content builder, called when the presentation opens to create the View.
    pub content: Rc<dyn Fn() -> View>,

    /// Which presentation style (modal / sheet / drawer / fullscreen).
    pub presentation: Presentation,

    /// Backdrop style (scrim, blur, or none).
    pub backdrop: ModalBackdrop,

    /// Dismiss when tapping the backdrop outside the content.
    pub dismiss_on_backdrop: bool,

    /// Dismiss when the Escape key is pressed.
    ///
    /// Honored by [`StandardResolver::handle_escape`](super::StandardResolver)
    /// once lumina routes Escape to the resolver; see the overlay keyboard
    /// dismiss note. Today, Escape dismissal is wired by the app (the engine
    /// hook is a separate, named follow-up).
    pub dismiss_on_escape: bool,

    /// Trap focus within the presentation while open (Tab cycles within).
    pub trap_focus: bool,

    /// Dismiss by dragging the surface toward its exit edge — a sheet slides
    /// down, a drawer slides back out. Only sheets and drawers have a natural
    /// drag axis; the flag is inert for modal / fullscreen.
    pub dismiss_on_swipe: bool,

    /// Live swipe-to-dismiss drag state, written by the pan handler the
    /// resolver attaches to the surface: signed translation along the dismiss
    /// axis, in **pixels** (the handler doesn't know the surface extent; the
    /// resolver converts to progress-units). `None` outside a drag.
    pub(crate) drag: Signal<Option<f32>>,

    /// Release velocity along the dismiss axis in px/sec once the finger
    /// lifts; `None` while dragging. Cleared by the resolver after it maps the
    /// release into the engine.
    pub(crate) drag_release: Signal<Option<f32>>,

    /// Optional callback when the presentation is dismissed by user interaction.
    pub on_dismiss: Option<Rc<dyn Fn(UserDismissReason)>>,

    /// Active [`with_theme`](crate::theme::with_theme) scope captured when the
    /// presentation was registered, restored when building its content.
    pub(crate) theme_scope: Option<Rc<dyn crate::theme::Theme>>,
}

/// Content for a tooltip - either simple text or custom View.
#[derive(Clone)]
#[non_exhaustive]
pub enum TooltipContent {
    /// Simple text tooltip.
    Text(String),
    /// Custom content builder.
    Custom(Rc<dyn Fn() -> View>),
}

/// Registration data for a tooltip.
///
/// Tooltips appear on hover after a delay and auto-dismiss on mouse leave.
#[derive(Clone)]
#[non_exhaustive]
pub struct TooltipRegistration {
    /// Tooltip content (text or custom).
    pub content: TooltipContent,

    /// Optional keyboard shortcut hint displayed beside text content (e.g., `"⌘S"`).
    pub shortcut: Option<String>,

    /// Preferred placement relative to trigger.
    pub placement: Alignment,

    /// Delay before showing tooltip.
    ///
    /// [`Tooltip`](crate::Tooltip) fills this from the theme's
    /// `tooltip_delay`; the `Default` below is the neutral fallback for a
    /// registration built without one.
    pub delay: Duration,

    /// Gap between trigger and tooltip edge.
    pub offset: f32,

    /// Flip placement if tooltip would clip viewport.
    pub flip: bool,

    /// When true, tooltip stays open while the cursor is over the tooltip itself.
    /// Use for tooltips with clickable links, copy buttons, or other interactive content.
    pub interactive: bool,

    /// Optional delay group identifier.
    ///
    /// When hovering between tooltip triggers that share the same group,
    /// the show delay is skipped (like menu bar "armed" behavior).
    /// `None` means no group — each tooltip has its own independent delay.
    pub delay_group: Option<String>,

    /// Active [`with_theme`](crate::theme::with_theme) scope captured when the
    /// tooltip was registered, restored when resolving the tooltip.
    pub(crate) theme_scope: Option<Rc<dyn crate::theme::Theme>>,
}

impl Default for TooltipRegistration {
    fn default() -> Self {
        Self {
            content: TooltipContent::Text(String::new()),
            shortcut: None,
            placement: Alignment::Top,
            delay: Duration::from_millis(500),
            offset: 4.0,
            flip: true,
            interactive: false,
            delay_group: None,
            theme_scope: None,
        }
    }
}

/// Registration data for a dropdown menu.
///
/// Dropdowns are anchored overlays that dismiss on click-outside or selection.
#[derive(Clone)]
#[non_exhaustive]
pub struct DropdownRegistration {
    /// Controls visibility - when true, dropdown is shown.
    pub visible: Signal<bool>,

    /// Content builder function.
    pub content: Rc<dyn Fn() -> View>,

    /// Preferred placement relative to trigger.
    pub placement: Alignment,

    /// Gap between trigger and dropdown edge.
    pub offset: f32,

    /// Flip placement if dropdown would clip viewport.
    pub flip: bool,

    /// Dismiss when clicking outside the dropdown.
    pub dismiss_on_outside: bool,

    /// Dismiss when a child fires a click event.
    pub dismiss_on_select: bool,

    /// Whether this dropdown blocks pointer events from reaching the main tree.
    ///
    /// Default: `true`. Set to `false` for menu bars where hover on the main
    /// tree titles should work while a dropdown is open.
    pub blocks_pointer: bool,

    /// Active [`with_theme`](crate::theme::with_theme) scope captured when the
    /// dropdown was registered, restored when building its content.
    pub(crate) theme_scope: Option<Rc<dyn crate::theme::Theme>>,
}

/// Registration data for a popover panel.
///
/// A popover is the panel counterpart to a dropdown: it hosts a control the
/// user interacts with (drag inside a color picker, adjust an xy pad, type
/// in a field) before any close intent. Nothing auto-dismisses on child
/// clicks — the popover closes on outside click, Escape, or programmatic
/// signal write. Content sizes intrinsically; content that can grow tall
/// should wrap itself in a [`scroll_view`](crate::scroll_view).
#[derive(Clone)]
#[non_exhaustive]
pub struct PopoverRegistration {
    /// Controls visibility - when true, popover is shown.
    pub visible: Signal<bool>,

    /// Content builder function.
    pub content: Rc<dyn Fn() -> View>,

    /// Preferred placement relative to trigger.
    pub placement: Alignment,

    /// Gap between trigger and popover edge.
    pub offset: f32,

    /// Flip placement if popover would clip viewport.
    pub flip: bool,

    /// Dismiss when clicking outside the popover.
    pub dismiss_on_outside: bool,

    /// Dismiss when Escape is pressed (after the popover's own subtree
    /// declines the key).
    pub dismiss_on_escape: bool,

    /// Trap focus within the popover (Tab cycles within). Off by default —
    /// opt in for popovers hosting multiple focusable controls.
    pub trap_focus: bool,

    /// Whether this popover blocks pointer events from reaching the main tree.
    ///
    /// Default: `true`. Set to `false` for input-driven popovers (such as a
    /// combobox list) that must preserve focus on the underlying text field
    /// while options are hovered, scrolled, or clicked.
    pub blocks_pointer: bool,

    /// Match the popover's width to its anchor trigger's laid-out width
    /// (clamped to the viewport).
    ///
    /// Default: `false`. Useful for comboboxes and field-anchored panels whose
    /// trigger width comes from flex layout.
    pub match_anchor_width: bool,

    /// Surface treatment: theme-provided panel chrome, or bare content.
    pub surface: PopoverSurface,

    /// Ambient [`ControlSize`](crate::theme::ControlSize) active where the
    /// popover was registered, restored when the popover content builds.
    pub control_size: crate::theme::ControlSize,

    /// Active [`with_theme`](crate::theme::with_theme) scope captured when the
    /// popover was registered, restored when building its content.
    pub(crate) theme_scope: Option<Rc<dyn crate::theme::Theme>>,
}

impl Default for PopoverRegistration {
    fn default() -> Self {
        Self {
            visible: Signal::new(false),
            content: Rc::new(View::new),
            placement: Alignment::BottomStart,
            offset: 6.0,
            flip: true,
            dismiss_on_outside: true,
            dismiss_on_escape: true,
            trap_focus: false,
            blocks_pointer: true,
            match_anchor_width: false,
            surface: PopoverSurface::Themed,
            control_size: crate::theme::ControlSize::Regular,
            theme_scope: None,
        }
    }
}

/// Registration data for a context menu (right-click menu).
///
/// Context menus appear at the pointer position on right-click and dismiss
/// on click-outside, Escape, or item activation.
#[derive(Clone)]
#[non_exhaustive]
pub struct ContextMenuRegistration {
    /// Controls visibility - set to true by the `on_context_menu` handler.
    pub visible: Signal<bool>,

    /// Click position in window coordinates, set by the `on_context_menu` handler.
    pub position: Signal<(f32, f32)>,

    /// Content builder function.
    /// Called when the context menu opens to create the content View.
    pub content: Rc<dyn Fn() -> View>,

    /// Preferred placement relative to click position.
    pub placement: Alignment,

    /// Offset from click position in pixels.
    pub offset: f32,

    /// Whether to flip placement when clipped by viewport.
    pub flip: bool,

    /// Dismiss when clicking outside the context menu.
    pub dismiss_on_outside: bool,

    /// Active [`with_theme`](crate::theme::with_theme) scope captured when the
    /// context menu was registered, restored when building its content.
    pub(crate) theme_scope: Option<Rc<dyn crate::theme::Theme>>,
}

impl ContextMenuRegistration {
    /// Creates a context menu registration with standard defaults, capturing
    /// any active [`with_theme`](crate::theme::with_theme) scope.
    pub fn new(
        visible: Signal<bool>,
        position: Signal<(f32, f32)>,
        content: Rc<dyn Fn() -> View>,
    ) -> Self {
        Self {
            visible,
            position,
            content,
            placement: Alignment::BottomStart,
            offset: 0.0,
            flip: true,
            dismiss_on_outside: true,
            theme_scope: crate::theme::current_scoped_theme(),
        }
    }
}

impl Default for ContextMenuRegistration {
    fn default() -> Self {
        Self::new(
            Signal::new(false),
            Signal::new((0.0, 0.0)),
            Rc::new(View::new),
        )
    }
}

/// Registration for a lightweight floating overlay.
///
/// Content renders at viewport dimensions (caller handles positioning via
/// absolute layout), does not block pointer events, stays out of the focus
/// system ([`OverlayFocus::Unreachable`](lumina::layout::OverlayFocus::Unreachable)),
/// and has no backdrop. The overlay exists while `visible` is true.
#[derive(Clone)]
#[non_exhaustive]
pub struct FloatingRegistration {
    /// Controls visibility.
    pub visible: Signal<bool>,

    /// Content builder — called each frame while visible.
    pub content: Rc<dyn Fn() -> View>,

    /// When `true` (default), only views actually rendered inside the overlay
    /// receive pointer events; empty regions pass through to the tree below.
    pub hit_test_content: bool,

    /// Explicit z-order band (`0` is the presentation default, `100` is the
    /// toast stack, `1000` is devtools).
    pub z_index: i32,

    /// When `true`, skips entrance/exit overlay spring interpolation so
    /// pointer-tracking overlays (selection handles, magnifier loupes) follow
    /// the pointer with zero lag.
    pub instant: bool,

    /// Active [`with_theme`](crate::theme::with_theme) scope captured when the
    /// floating overlay was registered, restored when building its content.
    pub(crate) theme_scope: Option<Rc<dyn crate::theme::Theme>>,
}

impl Default for FloatingRegistration {
    fn default() -> Self {
        Self {
            visible: Signal::new(false),
            content: Rc::new(View::new),
            hit_test_content: true,
            z_index: 0,
            instant: false,
            theme_scope: None,
        }
    }
}

/// Registration for the toast stack layer.
///
/// The layer exists for as long as the attach does — an empty stack renders
/// nothing and (being content-hit-tested) consumes nothing, and keeping the
/// layer alive lets the engine capture exit ghosts when the last toast
/// dismisses.
#[cfg(feature = "toast")]
#[derive(Clone)]
#[non_exhaustive]
pub struct ToastStackRegistration {
    /// The host whose active toasts the resolver renders each frame.
    pub host: crate::widgets::ToastHost,
}

impl Default for DropdownRegistration {
    fn default() -> Self {
        Self {
            visible: Signal::new(false),
            content: Rc::new(View::new),
            placement: Alignment::BottomStart,
            offset: 4.0,
            flip: true,
            dismiss_on_outside: true,
            dismiss_on_select: true,
            blocks_pointer: true,
            theme_scope: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_registration_defaults() {
        let reg = TooltipRegistration::default();
        assert_eq!(reg.placement, Alignment::Top);
        assert_eq!(reg.delay, Duration::from_millis(500));
        assert_eq!(reg.offset, 4.0);
        assert!(reg.flip);
    }

    #[test]
    fn dropdown_registration_defaults() {
        let reg = DropdownRegistration::default();
        assert_eq!(reg.placement, Alignment::BottomStart);
        assert!(reg.dismiss_on_outside);
        assert!(reg.dismiss_on_select);
    }

    #[test]
    fn popover_registration_defaults() {
        let reg = PopoverRegistration::default();
        assert_eq!(reg.placement, Alignment::BottomStart);
        assert_eq!(reg.offset, 6.0);
        assert!(reg.flip);
        assert!(reg.dismiss_on_outside);
        assert!(reg.dismiss_on_escape);
        assert!(!reg.trap_focus);
        assert_eq!(reg.surface, PopoverSurface::Themed);
    }

    #[test]
    fn context_menu_registration_defaults() {
        let reg = ContextMenuRegistration::default();
        assert_eq!(reg.placement, Alignment::BottomStart);
        assert_eq!(reg.offset, 0.0);
        assert!(reg.flip);
        assert!(reg.dismiss_on_outside);
        assert!(reg.theme_scope.is_none());
    }
}
