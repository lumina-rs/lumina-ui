//! High-level overlay components (Modal, Tooltip, Dropdown).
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

use std::rc::Rc;
use std::time::Duration;

use lumina::{
    EventResult, PanAxis, PanEdge, PanGesture, PanPhase, Radius, Signal, Space, Style, View,
};

#[cfg(feature = "toast")]
use super::registration::ToastStackRegistration;
use super::registration::{
    DropdownRegistration, FloatingRegistration, OverlayRegistration, PopoverRegistration,
    PresentationRegistration, TooltipContent, TooltipRegistration, UserDismissReason,
};
use super::types::{Alignment, DrawerEdge, ModalBackdrop, PopoverSurface, Presentation};
use crate::theme::{Theme, ThemeContext};
#[cfg(feature = "toast")]
use crate::widgets::ToastHost;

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
///                     move || {
///                         show.set(false);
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
    content: Option<Rc<dyn Fn() -> View>>,
    backdrop: ModalBackdrop,
    dismiss_on_outside: bool,
    dismiss_on_escape: bool,
    trap_focus: bool,
    on_dismiss: Option<Rc<dyn Fn(UserDismissReason)>>,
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
        self.content = Some(Rc::new(f));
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
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Shorthand for [`on_dismiss`](Self::on_dismiss) when all user dismissal
    /// paths (Escape, click outside) share the same cancel/revert handler.
    pub fn on_cancel<F: Fn() + 'static>(self, f: F) -> Self {
        self.on_dismiss(move |_| f())
    }

    /// Builds the modal container view.
    ///
    /// Returns the trigger (or an out-of-flow zero-size carrier when headless)
    /// with the modal registration attached. If no content was set, returns
    /// the trigger (or an out-of-flow empty view) unchanged.
    pub fn build(self) -> View {
        let Some(content) = self.content else {
            crate::diagnostics::warn_once!(
                "Modal::build() called without .content() — modal will not appear"
            );
            return self.trigger.unwrap_or_else(headless_carrier);
        };

        // A modal is a centered Presentation — one presentation code path.
        let reg = PresentationRegistration {
            visible: self.visible.clone(),
            content,
            presentation: Presentation::modal(),
            backdrop: self.backdrop,
            dismiss_on_backdrop: self.dismiss_on_outside,
            dismiss_on_escape: self.dismiss_on_escape,
            dismiss_on_swipe: false,
            drag: Signal::new(None),
            drag_release: Signal::new(None),
            trap_focus: self.trap_focus,
            on_dismiss: self.on_dismiss,
            theme_scope: crate::theme::current_scoped_theme(),
        };

        match self.trigger {
            Some(trigger) => {
                let visible = self.visible;
                let trigger = match self.key {
                    Some(k) => trigger.key(k),
                    None => trigger,
                };
                trigger
                    .user_data(OverlayRegistration::Presentation(reg))
                    .on_click(move || {
                        visible.set(true);
                    })
            }
            None => presentation_carrier(self.key, reg),
        }
    }
}

impl From<Modal> for View {
    fn from(modal: Modal) -> Self {
        modal.build()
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
    shortcut: Option<String>,
    placement: Alignment,
    delay: Duration,
    offset: f32,
    flip: bool,
    interactive: bool,
    delay_group: Option<String>,
}

impl Tooltip {
    /// Creates a text tooltip.
    ///
    /// The show delay comes from the ambient theme; `.delay()` overrides it.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            key: None,
            trigger: None,
            content: TooltipContent::Text(text.into()),
            shortcut: None,
            placement: Alignment::Top,
            delay: ThemeContext::current_theme().timing().tooltip_delay,
            offset: 4.0,
            flip: true,
            interactive: false,
            delay_group: None,
        }
    }

    /// Creates a tooltip with custom content.
    ///
    /// The show delay comes from the ambient theme; `.delay()` overrides it.
    pub fn custom<F: Fn() -> View + 'static>(content: F) -> Self {
        Self {
            key: None,
            trigger: None,
            content: TooltipContent::Custom(Rc::new(content)),
            shortcut: None,
            placement: Alignment::Top,
            delay: ThemeContext::current_theme().timing().tooltip_delay,
            offset: 4.0,
            flip: true,
            interactive: false,
            delay_group: None,
        }
    }

    /// Creates a tooltip with rich (arbitrary view) content.
    ///
    /// The builder function is called each time the tooltip appears.
    /// This is an alias for `custom()` with a more discoverable name.
    ///
    /// # Example
    ///
    /// ```ignore
    /// Tooltip::rich(|| {
    ///     vstack([
    ///         label("User Profile").title().build(),
    ///         label("Click to view details").build(),
    ///     ]).padding(Space::Md).build()
    /// })
    /// .trigger(avatar_view)
    /// .interactive(true)
    /// .build()
    /// ```
    pub fn rich<F: Fn() -> View + 'static>(content: F) -> Self {
        Self::custom(content)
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

    /// Sets an optional keyboard shortcut hint shown beside the tooltip text
    /// (e.g., `"⌘S"`). An empty string clears the hint.
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        let s = shortcut.into();
        self.shortcut = if s.is_empty() { None } else { Some(s) };
        self
    }

    /// Renders a static, themed tooltip bubble (without hover overlay
    /// registration) for inline previews such as design inspectors.
    pub fn preview_view(text: &str, shortcut: Option<&str>, theme: &dyn Theme) -> View {
        super::resolver::create_tooltip_text_view_with_theme(text, shortcut, None, theme)
    }

    /// Sets the preferred placement (default: Top).
    pub fn placement(mut self, placement: Alignment) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the delay before showing, overriding the theme's.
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

    /// Makes the tooltip stay open while the cursor is over it.
    ///
    /// Use this for tooltips with clickable links, copy buttons, or other
    /// interactive content. Default is `false`.
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Assigns this tooltip to a delay group.
    ///
    /// When hovering between triggers in the same group, the show delay is
    /// skipped (like menu bar "armed" behavior). Pass `None` to remove from
    /// any group.
    pub fn delay_group(mut self, group: impl Into<String>) -> Self {
        self.delay_group = Some(group.into());
        self
    }

    /// Builds the tooltip container view.
    ///
    /// If the trigger already carries a [`Tooltip`] registration (such as an
    /// [`IconButton`](crate::widgets::IconButton)'s built-in label tooltip),
    /// this replaces it in place rather than stacking a second tooltip. If the
    /// trigger carries a different overlay registration (such as a [`Dropdown`]
    /// or [`Popover`]), it is wrapped in a parent view so both overlays
    /// survive.
    ///
    /// If no trigger was set, returns an empty `View`.
    pub fn build(self) -> View {
        let Some(trigger) = self.trigger else {
            crate::diagnostics::warn_once!(
                "Tooltip::build() called without .trigger() — tooltip will not appear"
            );
            return View::new();
        };

        let registration = OverlayRegistration::Tooltip(TooltipRegistration {
            content: self.content,
            shortcut: self.shortcut,
            placement: self.placement,
            delay: self.delay,
            offset: self.offset,
            flip: self.flip,
            interactive: self.interactive,
            delay_group: self.delay_group,
            theme_scope: crate::theme::current_scoped_theme(),
        });

        // Triggers that already carry a non-tooltip overlay registration (e.g.
        // Select's Dropdown or Popover) cannot share the same View slot without
        // clobbering their own overlay; wrap them so both registrations survive.
        // An existing Tooltip registration (e.g. IconButton's built-in label
        // tooltip or a closed MenuButton's outer tooltip) is replaced in place
        // so wrapping an icon button in a custom Tooltip overrides it cleanly
        // instead of emitting duplicate tooltips.
        match trigger.get_user_data::<OverlayRegistration>() {
            Some(OverlayRegistration::Tooltip(_)) | None => {
                let trigger = match self.key {
                    Some(k) => trigger.key(k),
                    None => trigger,
                };
                trigger.user_data(registration)
            }
            Some(_) => {
                let wrapper_key = self
                    .key
                    .or_else(|| trigger.get_key().map(|k| format!("{k}__tooltip")));
                let mut wrapper = View::new().user_data(registration).child(trigger);
                if let Some(k) = wrapper_key {
                    wrapper = wrapper.key(k);
                }
                wrapper
            }
        }
    }
}

impl From<Tooltip> for View {
    fn from(tooltip: Tooltip) -> Self {
        tooltip.build()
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
    content: Option<Rc<dyn Fn() -> View>>,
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
        self.content = Some(Rc::new(f));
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
            crate::diagnostics::warn_once!(
                "Dropdown::build() called without .trigger() — dropdown will not appear"
            );
            return View::new();
        };

        let Some(content) = self.content else {
            crate::diagnostics::warn_once!(
                "Dropdown::build() called without .content() — dropdown will not appear"
            );
            return trigger;
        };

        let registration = OverlayRegistration::Dropdown(DropdownRegistration {
            visible: self.visible.clone(),
            content,
            placement: self.placement,
            offset: self.offset,
            flip: self.flip,
            dismiss_on_outside: self.dismiss_on_outside,
            dismiss_on_select: self.dismiss_on_select,
            blocks_pointer: self.blocks_pointer,
            theme_scope: crate::theme::current_scoped_theme(),
        });

        let visible = self.visible;
        let trigger = match self.key {
            Some(k) => trigger.key(k),
            None => trigger,
        };
        trigger.user_data(registration).on_click(move || {
            visible.set(!visible.get());
        })
    }
}

impl From<Dropdown> for View {
    fn from(dropdown: Dropdown) -> Self {
        dropdown.build()
    }
}

// =============================================================================
// Popover Component
// =============================================================================

/// Builder for popover panels.
///
/// A popover is a floating, trigger-anchored panel hosting a non-menu
/// control — a color picker, an xy pad, a date grid. It differs from
/// [`Dropdown`] in one behavioral sentence: a dropdown is a menu of
/// selectable items and dismisses when one is clicked; a popover hosts a
/// control the user interacts with (drag, type, pick, adjust) and only
/// dismisses on outside click, Escape, or a programmatic signal write.
///
/// By default the content is wrapped in the theme's popover panel
/// ([`PopoverTheme`](crate::theme::PopoverTheme)) so every popover in the
/// app shares the same chrome. Opt out with
/// [`surface(PopoverSurface::Bare)`](Self::surface) for edge-to-edge
/// content that paints its own surface.
///
/// The visibility signal must be persistent (stored on app state, not
/// created inside a build closure) — a signal recreated on every rebuild
/// resets to closed the moment anything re-renders.
///
/// # Example
///
/// ```ignore
/// let open = Signal::new(false);  // persistent, on app state
///
/// let popover = Popover::new(&open)
///     .trigger(swatch_view)
///     .content(move || color_picker(&hsv).build())
///     .build();
/// ```
pub struct Popover {
    key: Option<String>,
    visible: Signal<bool>,
    trigger: Option<View>,
    content: Option<Rc<dyn Fn() -> View>>,
    placement: Alignment,
    offset: f32,
    flip: bool,
    dismiss_on_outside: bool,
    dismiss_on_escape: bool,
    trap_focus: bool,
    blocks_pointer: bool,
    match_anchor_width: bool,
    surface: PopoverSurface,
}

impl Popover {
    /// Creates a popover bound to a visibility signal.
    ///
    /// The popover shows when the signal is true and hides when false.
    /// User dismissal (outside click, Escape) sets the signal to false.
    pub fn new(visible: &Signal<bool>) -> Self {
        Self {
            key: None,
            visible: visible.clone(),
            trigger: None,
            content: None,
            placement: Alignment::BottomStart,
            offset: 6.0,
            flip: true,
            dismiss_on_outside: true,
            dismiss_on_escape: true,
            trap_focus: false,
            blocks_pointer: true,
            match_anchor_width: false,
            surface: PopoverSurface::Themed,
        }
    }

    /// Sets a stable key for this popover.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the trigger view (e.g., swatch or icon button that opens the
    /// popover). Clicking the trigger toggles visibility.
    ///
    /// If not set, `build()` returns an empty `View`.
    pub fn trigger(mut self, view: View) -> Self {
        self.trigger = Some(view);
        self
    }

    /// Sets the content shown in the popover when visible.
    ///
    /// If not set, `build()` returns the trigger unchanged.
    pub fn content<F: Fn() -> View + 'static>(mut self, f: F) -> Self {
        self.content = Some(Rc::new(f));
        self
    }

    /// Sets the preferred placement (default: BottomStart).
    pub fn placement(mut self, placement: Alignment) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the offset from trigger edge (default: 6.0).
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

    /// Sets whether Escape dismisses (default: true).
    pub fn dismiss_on_escape(mut self, dismiss: bool) -> Self {
        self.dismiss_on_escape = dismiss;
        self
    }

    /// Sets whether to trap focus within the popover (default: false).
    ///
    /// Enable for popovers hosting multiple focusable controls (a form,
    /// a date-picker grid) so Tab cycles inside instead of escaping to
    /// the document.
    pub fn trap_focus(mut self, trap: bool) -> Self {
        self.trap_focus = trap;
        self
    }

    /// Sets whether the popover blocks pointer events outside its bounds
    /// (default: true).
    ///
    /// Pass `false` for input-driven popovers (such as a combobox list) so
    /// clicking inside the popover preserves focus on the underlying field.
    pub fn blocks_pointer(mut self, blocks: bool) -> Self {
        self.blocks_pointer = blocks;
        self
    }

    /// Sets whether the popover's width matches its trigger's laid-out width
    /// (clamped to the viewport; default: false).
    pub fn match_anchor_width(mut self, match_width: bool) -> Self {
        self.match_anchor_width = match_width;
        self
    }

    /// Sets the surface treatment (default: [`PopoverSurface::Themed`]).
    pub fn surface(mut self, surface: PopoverSurface) -> Self {
        self.surface = surface;
        self
    }

    /// Builds the popover container view.
    ///
    /// If no trigger was set, returns an empty `View`.
    /// If no content was set, returns the trigger unchanged.
    pub fn build(self) -> View {
        let Some(trigger) = self.trigger else {
            crate::diagnostics::warn_once!(
                "Popover::build() called without .trigger() — popover will not appear"
            );
            return View::new();
        };

        let Some(content) = self.content else {
            crate::diagnostics::warn_once!(
                "Popover::build() called without .content() — popover will not appear"
            );
            return trigger;
        };

        let registration = OverlayRegistration::Popover(PopoverRegistration {
            visible: self.visible.clone(),
            content,
            placement: self.placement,
            offset: self.offset,
            flip: self.flip,
            dismiss_on_outside: self.dismiss_on_outside,
            dismiss_on_escape: self.dismiss_on_escape,
            trap_focus: self.trap_focus,
            blocks_pointer: self.blocks_pointer,
            match_anchor_width: self.match_anchor_width,
            surface: self.surface,
            control_size: crate::theme::current_control_size(),
            theme_scope: crate::theme::current_scoped_theme(),
        });

        let visible = self.visible;
        let trigger = match self.key {
            Some(k) => trigger.key(k),
            None => trigger,
        };
        trigger.user_data(registration).on_click(move || {
            visible.set(!visible.get());
        })
    }
}

impl From<Popover> for View {
    fn from(popover: Popover) -> Self {
        popover.build()
    }
}

/// Wraps content in the current theme's popover panel chrome.
///
/// This is the surface [`StandardResolver`](super::StandardResolver) applies
/// for [`PopoverSurface::Themed`](super::PopoverSurface) — background, border,
/// corner radius, shadow, and padding all from
/// [`PopoverTheme`](crate::theme::PopoverTheme) — so every popover in the app
/// reads as one designed surface. Public so static previews and visual tests
/// can render the exact chrome a live popover gets.
pub fn popover_panel(content: View) -> View {
    let theme = crate::theme::ThemeContext::current_theme();
    let pt = theme.popover_theme();
    pt.debug_validate();
    let colors = theme.colors();
    let shadow = theme.shadow_preset(pt.shadow_level);
    let border_color = pt.border_color.unwrap_or(colors.border);

    let mut style = if let Some(mut material) = pt.material.clone() {
        if pt.border_width > 0.0 {
            material = material.border(pt.border_width, border_color);
        }
        if shadow.softness > 0.0 {
            material = material.shadow(shadow.softness, shadow.color, shadow.offset);
        }
        Style::new()
            .background(lumina::Color::TRANSPARENT)
            .corner_radius(Radius::Px(pt.corner_radius))
            .padding(Space::Px(pt.padding))
            .with_material(material)
    } else {
        let mut style = Style::new()
            .background(pt.background.unwrap_or(colors.surface_elevated))
            .corner_radius(Radius::Px(pt.corner_radius))
            .padding(Space::Px(pt.padding))
            .shadow(shadow.softness, shadow.color, shadow.offset);

        if pt.border_width > 0.0 {
            style = style.border(pt.border_width, border_color);
        }
        style
    };

    if pt.min_width > 0.0 {
        style = style.min_width(pt.min_width);
    }

    View::new().style(style).child(content)
}

// =============================================================================
// Presentation (sheet / drawer / fullscreen / modal)
// =============================================================================

/// Default drawer thickness (a standard navigation-drawer width).
const DEFAULT_DRAWER_SIZE: f32 = 280.0;

/// Builds a zero-size carrier view that holds a [`PresentationRegistration`]
/// for the resolver to discover. The carrier is absolutely positioned and
/// sized to nothing, so it never disturbs the layout of whatever it rides on.
fn headless_carrier() -> View {
    View::new().style(Style::new().absolute().width(0.0).height(0.0))
}

fn presentation_carrier(key: Option<String>, reg: PresentationRegistration) -> View {
    let mut carrier = headless_carrier().user_data(OverlayRegistration::Presentation(reg));
    if let Some(k) = key {
        carrier = carrier.key(k);
    }
    carrier
}

/// Builds a registration with the per-style defaults (backdrop, dismiss
/// behavior) baked in. Fullscreen comes out explicit-dismiss only.
fn registration_with_defaults(
    visible: &Signal<bool>,
    presentation: Presentation,
    content: Rc<dyn Fn() -> View>,
) -> PresentationRegistration {
    PresentationRegistration {
        visible: visible.clone(),
        content,
        backdrop: presentation.default_backdrop(),
        dismiss_on_backdrop: presentation.default_dismiss_on_backdrop(),
        dismiss_on_escape: presentation.default_dismiss_on_escape(),
        dismiss_on_swipe: presentation.default_dismiss_on_swipe(),
        drag: Signal::new(None),
        drag_release: Signal::new(None),
        trap_focus: true,
        presentation,
        on_dismiss: None,
        theme_scope: crate::theme::current_scoped_theme(),
    }
}

/// The open-swipe axis and edge for a drawer anchored at `edge`. The logical
/// [`PanEdge`] mirrors the [`DrawerEdge`] one-to-one so both resolve LTR today
/// and flip together for RTL later; the axis is the drawer's slide axis.
fn drawer_open_gesture(edge: DrawerEdge) -> (PanAxis, PanEdge) {
    match edge {
        DrawerEdge::Leading => (PanAxis::Horizontal, PanEdge::Leading),
        DrawerEdge::Trailing => (PanAxis::Horizontal, PanEdge::Trailing),
        DrawerEdge::Top => (PanAxis::Vertical, PanEdge::Top),
        DrawerEdge::Bottom => (PanAxis::Vertical, PanEdge::Bottom),
    }
}

/// Wraps a drawer's host in an edge-swipe-to-open pan — the mirror of the
/// dismiss pan, run from the closed side.
///
/// Only a swipe-dismissable drawer gets one: the same `dismiss_on_swipe` flag
/// governs both directions, so a drawer you can swipe closed you can swipe
/// open, and `.dismiss_on_swipe(false)` opts out of both. Any other
/// presentation is returned untouched.
///
/// A press within the edge strip that crosses the threshold flips `visible` on
/// and drives the entry progress under the finger. It writes the *same* drag
/// signals as the dismiss pan; the resolver maps them from a base of 0 (see
/// [`swipe_base`](StandardResolver::swipe_base)), and a release that falls
/// short is finalized as a dismiss — so the drawer never half-opens.
///
/// The pan goes on a filling **wrapper**, never on the host itself, for two
/// load-bearing reasons. A view carries one pan config, and the host commonly
/// already has one — `NavigationStack::build()` returns the screen *with* its
/// back-swipe attached, so writing the open-pan onto it would silently replace
/// back-swiping with drawer-opening. And the wrapper's position — an ancestor
/// of everything the host contains — *is* the precedence: the engine arms the
/// nearest edge-matching pan first, so a screen's back-swipe is offered the
/// drag before the drawer, and only its decline (no pop to make, at the
/// navigation root) yields the gesture out here. Back where a pop exists,
/// drawer where it doesn't, with no per-app wiring.
///
/// The pan is armed only while the drawer is closed: once open, its blocking
/// backdrop intercepts presses, so the open- and dismiss-pans never contend.
fn attach_drawer_open_pan(host: View, reg: &PresentationRegistration) -> View {
    let Presentation::Drawer { edge, .. } = reg.presentation else {
        return host;
    };
    if !reg.dismiss_on_swipe {
        return host;
    }

    let (axis, pan_edge) = drawer_open_gesture(edge);
    let along = move |x: f32, y: f32| match axis {
        PanAxis::Horizontal => x,
        PanAxis::Vertical => y,
    };
    let visible = reg.visible.clone();
    let drag = reg.drag.clone();
    let release = reg.drag_release.clone();

    // Preserve an explicit `direction` on `host` onto the wrapper so both
    // `PanEdge::Leading`/`Trailing` on the wrapper and the sibling
    // presentation carrier resolve against the host's direction (not LTR).
    let mut host_dir = None;
    let host = host.with_style(|s| {
        host_dir = s.direction;
        s
    });
    let mut wrapper_style = Style::new().width_percent(100.0).height_percent(100.0);
    if let Some(dir) = host_dir {
        wrapper_style = wrapper_style.direction(dir);
    }

    // The wrapper fills its parent so the edge strip sits on the real screen
    // edge; leaving it unkeyed lets `ViewTree::assign_auto_keys` give it a
    // structural key anchored to the nearest declared ancestor so an in-flight
    // pan migrates cleanly across rebuilds.
    View::new().style(wrapper_style).child(host).on_pan(
        PanGesture::new(axis).from_edge(pan_edge),
        move |phase| match phase {
            PanPhase::Begin { .. } => {
                // Present now, and seed the drag at 0 so this same frame's
                // resolve pins the drawer closed at the finger rather than
                // letting the entry spring flash it open before the first
                // Update arrives.
                drag.set(Some(0.0));
                visible.set(true);
                EventResult::Consume
            }
            PanPhase::Update {
                translation_x,
                translation_y,
            } => {
                drag.set(Some(along(translation_x, translation_y)));
                EventResult::Consume
            }
            PanPhase::End {
                translation_x,
                translation_y,
                velocity_x,
                velocity_y,
            } => {
                drag.set(Some(along(translation_x, translation_y)));
                release.set(Some(along(velocity_x, velocity_y)));
                EventResult::Release
            }
            PanPhase::Cancel => {
                release.set(Some(0.0));
                EventResult::Release
            }
        },
    )
}

/// Headless builder for a presented view (sheet, drawer, fullscreen, or modal).
///
/// Unlike [`Modal`], `Presented` has no trigger — it is controlled entirely by
/// its visibility signal. Place the built carrier anywhere in the tree; the
/// resolver discovers it and lays the content over the current screen.
///
/// For the common cases, prefer the [`PresentExt`] view modifiers
/// (`.sheet`, `.drawer`, `.fullscreen_cover`, `.modal`).
///
/// # Example
///
/// ```ignore
/// let show_filters = Signal::new(false);
///
/// Presented::new(&show_filters)
///     .presentation(Presentation::sheet())
///     .on_dismiss(|_reason| { /* … */ })
///     .content(|| filter_panel())
///     .build()
/// ```
pub struct Presented {
    key: Option<String>,
    visible: Signal<bool>,
    content: Option<Rc<dyn Fn() -> View>>,
    presentation: Presentation,
    backdrop: Option<ModalBackdrop>,
    dismiss_on_backdrop: Option<bool>,
    dismiss_on_escape: Option<bool>,
    dismiss_on_swipe: Option<bool>,
    trap_focus: bool,
    on_dismiss: Option<Rc<dyn Fn(UserDismissReason)>>,
}

impl Presented {
    /// Creates a presentation bound to a visibility signal, defaulting to a
    /// centered modal. Use [`presentation`](Self::presentation) to choose a
    /// sheet, drawer, or fullscreen cover.
    pub fn new(visible: &Signal<bool>) -> Self {
        Self {
            key: None,
            visible: visible.clone(),
            content: None,
            presentation: Presentation::modal(),
            backdrop: None,
            dismiss_on_backdrop: None,
            dismiss_on_escape: None,
            dismiss_on_swipe: None,
            trap_focus: true,
            on_dismiss: None,
        }
    }

    /// Sets a stable key. Auto-generated if omitted.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the presentation style.
    pub fn presentation(mut self, presentation: Presentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// Overrides the backdrop (defaults to the style's backdrop).
    pub fn backdrop(mut self, backdrop: ModalBackdrop) -> Self {
        self.backdrop = Some(backdrop);
        self
    }

    /// Overrides whether a backdrop tap dismisses (defaults per style;
    /// fullscreen is explicit-only).
    pub fn dismiss_on_backdrop(mut self, dismiss: bool) -> Self {
        self.dismiss_on_backdrop = Some(dismiss);
        self
    }

    /// Overrides whether a drag toward the exit edge dismisses (defaults per
    /// style: sheets and drawers yes, modal / fullscreen no — they have no
    /// drag axis). Disable for a "required" sheet the user must complete.
    pub fn dismiss_on_swipe(mut self, dismiss: bool) -> Self {
        self.dismiss_on_swipe = Some(dismiss);
        self
    }

    /// Overrides whether Escape dismisses (defaults per style).
    pub fn dismiss_on_escape(mut self, dismiss: bool) -> Self {
        self.dismiss_on_escape = Some(dismiss);
        self
    }

    /// Sets whether focus is trapped within the presentation (default: true).
    pub fn trap_focus(mut self, trap: bool) -> Self {
        self.trap_focus = trap;
        self
    }

    /// Sets a callback invoked when dismissed by user interaction.
    pub fn on_dismiss<F: Fn(UserDismissReason) + 'static>(mut self, f: F) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Sets the content shown when the presentation is visible.
    pub fn content<F: Fn() -> View + 'static>(mut self, f: F) -> Self {
        self.content = Some(Rc::new(f));
        self
    }

    /// Builds the headless carrier view.
    ///
    /// Returns an empty `View` (logging a warning) if no content was set, so a
    /// misconfigured presentation never panics and never appears.
    pub fn build(self) -> View {
        let Some(content) = self.content else {
            crate::diagnostics::warn_once!(
                "Presented::build() called without .content() — presentation will not appear"
            );
            return View::new();
        };

        let presentation = self.presentation;
        let registration = PresentationRegistration {
            visible: self.visible.clone(),
            content,
            backdrop: self
                .backdrop
                .unwrap_or_else(|| presentation.default_backdrop()),
            dismiss_on_backdrop: self
                .dismiss_on_backdrop
                .unwrap_or_else(|| presentation.default_dismiss_on_backdrop()),
            dismiss_on_escape: self
                .dismiss_on_escape
                .unwrap_or_else(|| presentation.default_dismiss_on_escape()),
            dismiss_on_swipe: self
                .dismiss_on_swipe
                .unwrap_or_else(|| presentation.default_dismiss_on_swipe()),
            drag: Signal::new(None),
            drag_release: Signal::new(None),
            trap_focus: self.trap_focus,
            presentation,
            on_dismiss: self.on_dismiss,
            theme_scope: crate::theme::current_scoped_theme(),
        };

        presentation_carrier(self.key, registration)
    }
}

impl From<Presented> for View {
    fn from(presented: Presented) -> Self {
        presented.build()
    }
}

mod ext_sealed {
    pub trait Sealed {}
    impl Sealed for lumina::View {}
}

/// View modifiers that present a view over the receiver — the ergonomic sugar
/// over [`Presented`].
///
/// Each modifier attaches a zero-size presentation carrier as a child of the
/// receiver, so it is layout-neutral and **chainable**: a page can carry a
/// sheet *and* a drawer at once. [`drawer`](PresentExt::drawer) additionally
/// wraps the receiver in a filling edge-swipe surface — see its docs.
///
/// ```ignore
/// page_content
///     .sheet(&show_filters, || filter_panel())
///     .drawer(DrawerEdge::Leading, &menu_open, || nav_menu())
///     .fullscreen_cover(&onboarding, || onboarding_flow())
/// ```
pub trait PresentExt: ext_sealed::Sealed {
    /// Presents `content` over this view with an explicit [`Presentation`]
    /// style and the style's default backdrop/dismiss behavior.
    fn present(
        self,
        visible: &Signal<bool>,
        presentation: Presentation,
        content: impl Fn() -> View + 'static,
    ) -> View;

    /// Presents a bottom sheet (medium + large detents, with a grabber).
    fn sheet(self, visible: &Signal<bool>, content: impl Fn() -> View + 'static) -> View;

    /// Presents an edge-anchored drawer of the default width, openable by a
    /// swipe in from that screen edge as well as by the signal.
    ///
    /// The edge-open gesture is governed by the same `dismiss_on_swipe` flag as
    /// swipe-to-close (on by default for drawers): a drawer you can swipe shut
    /// you can swipe open. Dragging past halfway opens; releasing short closes
    /// again, so the drawer never rests half-open.
    ///
    /// Because it needs a real screen edge to arm against, this modifier wraps
    /// the receiver in a filling surface rather than only adding a child. Put
    /// it *outside* a [`NavigationStack`](crate::nav::NavigationStack) — the
    /// usual `nav.build().drawer(…)` — and the two leading-edge gestures sort
    /// themselves out: the back-swipe takes the drag wherever a pop exists, and
    /// yields it to the drawer at the navigation root.
    fn drawer(
        self,
        edge: DrawerEdge,
        visible: &Signal<bool>,
        content: impl Fn() -> View + 'static,
    ) -> View;

    /// Presents a full-viewport cover (explicit dismiss only).
    fn fullscreen_cover(self, visible: &Signal<bool>, content: impl Fn() -> View + 'static)
    -> View;

    /// Presents a centered modal — the alias for the `Presentation::Modal` case.
    fn modal(self, visible: &Signal<bool>, content: impl Fn() -> View + 'static) -> View;
}

impl PresentExt for View {
    fn present(
        self,
        visible: &Signal<bool>,
        presentation: Presentation,
        content: impl Fn() -> View + 'static,
    ) -> View {
        let reg = registration_with_defaults(visible, presentation, Rc::new(content));
        // A swipe-dismissable drawer also opens by edge swipe. The pan needs a
        // real edge to filter against, so it cannot ride the zero-size carrier;
        // it wraps the host instead (see `attach_drawer_open_pan` for why a
        // wrapper and not the host itself).
        let host = attach_drawer_open_pan(self, &reg);
        let carrier = presentation_carrier(None, reg);
        host.child(carrier)
    }

    fn sheet(self, visible: &Signal<bool>, content: impl Fn() -> View + 'static) -> View {
        self.present(visible, Presentation::sheet(), content)
    }

    fn drawer(
        self,
        edge: DrawerEdge,
        visible: &Signal<bool>,
        content: impl Fn() -> View + 'static,
    ) -> View {
        self.present(
            visible,
            Presentation::drawer(edge, DEFAULT_DRAWER_SIZE),
            content,
        )
    }

    fn fullscreen_cover(
        self,
        visible: &Signal<bool>,
        content: impl Fn() -> View + 'static,
    ) -> View {
        self.present(visible, Presentation::fullscreen(), content)
    }

    fn modal(self, visible: &Signal<bool>, content: impl Fn() -> View + 'static) -> View {
        self.present(visible, Presentation::modal(), content)
    }
}

// =============================================================================
// Floating overlay builder
// =============================================================================

/// Lightweight non-blocking floating overlay rendered above the main view tree.
///
/// Unlike [`Modal`] or [`Popover`], a floating overlay never blocks pointer
/// events outside its own rendered views (`hit_test_content = true` by default)
/// and stays outside the keyboard focus system (`OverlayFocus::Unreachable`),
/// so pressing controls inside it does not blur an underlying focused input.
pub struct Floating {
    visible: Signal<bool>,
    content: Option<Rc<dyn Fn() -> View>>,
    key: Option<String>,
    hit_test_content: bool,
    z_index: i32,
    instant: bool,
}

impl Floating {
    /// Creates a new floating overlay controlled by `visible`.
    pub fn new(visible: &Signal<bool>) -> Self {
        Self {
            visible: visible.clone(),
            content: None,
            key: None,
            hit_test_content: true,
            z_index: 0,
            instant: false,
        }
    }

    /// Sets the content builder called each frame while `visible` is true.
    pub fn content(mut self, f: impl Fn() -> View + 'static) -> Self {
        self.content = Some(Rc::new(f));
        self
    }

    /// Sets a stable overlay key.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Controls whether hit testing checks actual views inside the overlay
    /// (`true`, default) or the full overlay bounding box (`false`).
    pub fn hit_test_content(mut self, hit_test_content: bool) -> Self {
        self.hit_test_content = hit_test_content;
        self
    }

    /// Sets the overlay z-index band.
    pub fn z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }

    /// Skips entrance/exit spring interpolation so pointer-tracking content
    /// (such as selection handles or a magnifier loupe) updates with zero lag.
    pub fn instant(mut self, instant: bool) -> Self {
        self.instant = instant;
        self
    }

    /// Builds a layout-neutral zero-size carrier view holding the registration.
    pub fn build(self) -> View {
        let Some(content) = self.content else {
            return View::new();
        };
        let mut view = View::new()
            .style(
                Style::new()
                    .absolute()
                    .width(0.0)
                    .height(0.0)
                    .pointer_events(false),
            )
            .a11y_hidden(true)
            .user_data(OverlayRegistration::Floating(FloatingRegistration {
                visible: self.visible,
                content,
                hit_test_content: self.hit_test_content,
                z_index: self.z_index,
                instant: self.instant,
                theme_scope: crate::theme::current_scoped_theme(),
            }));
        if let Some(key) = self.key {
            view = view.key(key);
        }
        view
    }
}

// =============================================================================
// Toast layer attach
// =============================================================================

/// Renders a [`ToastHost`]'s stack over the receiver — attach **once, at the
/// root**, the same shape as the [`PresentExt`] modifiers.
///
/// ```ignore
/// fn build(app: &App) -> View {
///     main_content(app).toasts(&app.toasts)
/// }
/// ```
#[cfg(feature = "toast")]
pub trait ToastLayerExt: ext_sealed::Sealed {
    /// Attaches `host`'s toast stack as an overlay above this view (and above
    /// any presentations). Layout-neutral: the receiver gains a zero-size
    /// carrier child holding the registration.
    fn toasts(self, host: &ToastHost) -> View;
}

#[cfg(feature = "toast")]
impl ToastLayerExt for View {
    fn toasts(self, host: &ToastHost) -> View {
        let carrier = View::new()
            .style(Style::new().absolute().width(0.0).height(0.0))
            .user_data(OverlayRegistration::ToastStack(ToastStackRegistration {
                host: host.clone(),
            }));
        self.child(carrier)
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
        let _view = Modal::new(&visible).trigger(View::new()).build();
    }

    #[test]
    fn headless_modal_is_out_of_flow_and_adds_no_gap() {
        use lumina::layout::ViewTree;

        let visible_a = Signal::new(false);
        let visible_b = Signal::new(false);
        let visible_empty = Signal::new(false);

        let bar = View::new().style(Style::new().width(200.0).height(24.0));
        let bar_id = bar.id();
        let root = View::new()
            .style(Style::new().column().width(200.0))
            .children(vec![
                bar,
                Modal::new(&visible_a).content(View::new).build(),
                Modal::new(&visible_b).content(View::new).build(),
                Modal::new(&visible_empty).build(),
            ]);
        let root_id = root.id();

        let mut tree = ViewTree::new(root).expect("view tree");
        tree.compute_layout(200.0, 200.0).expect("layout");

        let root_bounds = tree.get_bounds(root_id).expect("root bounds");
        let bar_bounds = tree.get_bounds(bar_id).expect("bar bounds");
        assert_eq!(bar_bounds.height, 24.0);
        assert_eq!(
            root_bounds.height, 24.0,
            "headless modals must not occupy flex slots or add parent gaps"
        );
        assert_eq!(
            tree.query_user_data::<OverlayRegistration>().count(),
            2,
            "headless modals with content still register overlays"
        );
    }

    #[test]
    fn tooltip_text_builder() {
        let tooltip = Tooltip::new("Help text");

        assert_eq!(tooltip.delay, Duration::from_millis(500));
        assert_eq!(tooltip.offset, 4.0);
        assert!(tooltip.flip);
    }

    #[test]
    fn tooltip_delay_comes_from_the_theme() {
        // A theme that wants tooltips sooner — for a low-vision user, say —
        // says so here; this fails if the constructors go back to a literal.
        let mut theme = crate::theme::DefaultTheme::new();
        theme.timing.tooltip_delay = Duration::from_millis(90);
        ThemeContext::set_current(ThemeContext::new(theme, crate::theme::ObsidianTheme::new()));

        let text = Tooltip::new("Help text").delay;
        let custom = Tooltip::custom(View::new).delay;

        // The ambient theme is thread-local and a thread runs several tests,
        // so put back what an unset context resolves to.
        ThemeContext::set_current(ThemeContext::new(
            crate::theme::FrostedTheme::new(),
            crate::theme::ObsidianTheme::new(),
        ));

        assert_eq!(text, Duration::from_millis(90));
        assert_eq!(custom, Duration::from_millis(90));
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
    fn popover_builder_defaults() {
        let visible = Signal::new(false);
        let popover = Popover::new(&visible);

        assert_eq!(popover.placement, Alignment::BottomStart);
        assert_eq!(popover.offset, 6.0);
        assert!(popover.flip);
        assert!(popover.dismiss_on_outside);
        assert!(popover.dismiss_on_escape);
        assert!(!popover.trap_focus);
        assert_eq!(popover.surface, PopoverSurface::Themed);
    }

    #[test]
    fn popover_without_trigger_returns_empty() {
        let visible = Signal::new(false);
        let _view = Popover::new(&visible).content(View::new).build();
    }

    #[test]
    fn popover_without_content_returns_trigger() {
        let visible = Signal::new(false);
        let _view = Popover::new(&visible).trigger(View::new()).build();
    }

    #[test]
    fn dropdown_without_trigger_returns_empty() {
        let visible = Signal::new(false);
        let _view = Dropdown::new(&visible).content(View::new).build();
    }

    #[test]
    fn dropdown_without_content_returns_trigger() {
        let visible = Signal::new(false);
        let _view = Dropdown::new(&visible).trigger(View::new()).build();
    }

    #[test]
    fn presented_without_content_returns_empty() {
        let visible = Signal::new(false);
        // Must not panic; returns an empty carrier.
        let _view = Presented::new(&visible).build();
    }

    #[test]
    fn presented_defaults_to_modal() {
        let visible = Signal::new(false);
        let p = Presented::new(&visible);
        assert_eq!(p.presentation, Presentation::modal());
        assert!(p.trap_focus);
        assert!(
            p.backdrop.is_none(),
            "backdrop falls back to per-style default"
        );
    }

    #[test]
    fn presented_fullscreen_inherits_explicit_dismiss_defaults() {
        // Build a fullscreen presentation and confirm the carrier carries a
        // registration with explicit-only dismissal (no backdrop tap / Escape).
        let visible = Signal::new(true);
        let view = Presented::new(&visible)
            .presentation(Presentation::fullscreen())
            .content(View::new)
            .build();
        let reg = view
            .get_user_data::<OverlayRegistration>()
            .expect("carrier holds a registration");
        match reg {
            OverlayRegistration::Presentation(p) => {
                assert!(!p.dismiss_on_backdrop);
                assert!(!p.dismiss_on_escape);
                assert!(p.trap_focus);
            }
            _ => panic!("expected Presentation registration"),
        }
    }

    #[test]
    fn present_modifier_attaches_chainable_carriers() {
        // .sheet().drawer() must produce two independent registrations — the
        // carriers ride as zero-size children so neither overwrites the other.
        let show_sheet = Signal::new(false);
        let show_drawer = Signal::new(false);
        let page = View::new()
            .child(View::new().text("page"))
            .sheet(&show_sheet, View::new)
            .drawer(DrawerEdge::Leading, &show_drawer, View::new);

        let tree = lumina::ViewTree::new(page).expect("build tree");
        let count = tree.query_user_data::<OverlayRegistration>().count();
        assert_eq!(
            count, 2,
            "sheet + drawer should both survive as distinct carriers"
        );
    }

    #[test]
    fn tooltip_shortcut_and_safe_overlay_wrapping() {
        let open = Signal::new(false);
        let dropdown_trigger = Dropdown::new(&open)
            .trigger(View::new().text("Select"))
            .content(|| View::new().text("Option"))
            .build();

        let wrapped = Tooltip::new("Choose an item")
            .shortcut("⌘K")
            .placement(Alignment::Bottom)
            .trigger(dropdown_trigger)
            .build();

        let tree = lumina::ViewTree::new(wrapped).expect("build tree");
        let regs: Vec<_> = tree
            .query_user_data::<OverlayRegistration>()
            .map(|(_, _, r, _)| r)
            .collect();
        assert_eq!(
            regs.len(),
            2,
            "tooltip wrapping a dropdown trigger must preserve both registrations"
        );
        let tt = regs
            .iter()
            .find_map(|r| match r {
                OverlayRegistration::Tooltip(t) => Some(t),
                _ => None,
            })
            .expect("tooltip registration");
        assert_eq!(tt.shortcut.as_deref(), Some("⌘K"));
        assert_eq!(tt.placement, Alignment::Bottom);
    }

    #[test]
    fn tooltip_preview_view_renders_text_and_shortcut() {
        let theme = crate::theme::FrostedTheme::new();
        let view = Tooltip::preview_view("Save", Some("⌘S"), &theme);
        assert_eq!(view.a11y().role, lumina::Role::Tooltip);
        assert_eq!(view.a11y().label.as_deref(), Some("Save (⌘S)"));
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn tooltip_preserves_trigger_key_when_no_explicit_key_is_set() {
        // Plain trigger keeps its exact key so callers adding a tooltip never
        // break keyed lookups, animations, or layout tests.
        let plain = Tooltip::new("Add overlay")
            .trigger(View::new().key("add-overlay-btn").text("+ Overlay"))
            .build();
        assert_eq!(plain.get_key(), Some("add-overlay-btn"));

        // Explicit Tooltip::key(...) still overrides when desired.
        let explicit = Tooltip::new("Add overlay")
            .key("custom-tip-key")
            .trigger(View::new().key("add-overlay-btn").text("+ Overlay"))
            .build();
        assert_eq!(explicit.get_key(), Some("custom-tip-key"));

        // Trigger that already owns a non-tooltip OverlayRegistration keeps its
        // own key intact inside a distinctly-keyed wrapper.
        let open = Signal::new(false);
        let dropdown = Dropdown::new(&open)
            .key("my-dropdown")
            .trigger(View::new().text("Menu"))
            .content(|| View::new().text("Item"))
            .build();
        let wrapped = Tooltip::new("Open menu").trigger(dropdown).build();
        assert_eq!(wrapped.get_key(), Some("my-dropdown__tooltip"));
        assert_eq!(wrapped.child_views()[0].get_key(), Some("my-dropdown"));
    }

    #[test]
    fn tooltip_wrapping_icon_button_replaces_builtin_tooltip_in_place() {
        crate::widgets::reset_widget_keys();

        let btn =
            crate::widgets::icon_button(crate::widgets::IconSource::glyph('\u{2715}'), "Close")
                .build();
        let btn_key = btn.get_key().expect("icon button key").to_string();

        let wrapped = Tooltip::new("Close panel")
            .shortcut("⌘W")
            .placement(Alignment::Bottom)
            .trigger(btn)
            .build();

        assert_eq!(
            wrapped.get_key(),
            Some(btn_key.as_str()),
            "replacing an existing tooltip must keep the trigger key without adding a wrapper"
        );

        let tree = lumina::ViewTree::new(wrapped).expect("build tree");
        let regs: Vec<_> = tree
            .query_user_data::<OverlayRegistration>()
            .map(|(_, _, r, _)| r)
            .collect();
        assert_eq!(
            regs.len(),
            1,
            "wrapping icon_button in Tooltip must replace its built-in tooltip, not stack a second one"
        );
        let OverlayRegistration::Tooltip(tip) = &regs[0] else {
            panic!("expected Tooltip registration");
        };
        match &tip.content {
            TooltipContent::Text(text) => assert_eq!(text, "Close panel"),
            TooltipContent::Custom(_) => panic!("expected text tooltip"),
        }
        assert_eq!(tip.shortcut.as_deref(), Some("⌘W"));
        assert_eq!(tip.placement, Alignment::Bottom);
    }

    #[test]
    fn tooltip_wrapping_menu_button_replaces_outer_tooltip_and_preserves_dropdown() {
        crate::widgets::reset_widget_keys();

        let mb =
            crate::widgets::menu_button(crate::widgets::IconSource::glyph('\u{2699}'), "Options")
                .entries(vec![crate::widgets::menu_item("Edit").into()])
                .build();

        let wrapped = Tooltip::new("Workspace options")
            .shortcut("⌘,")
            .trigger(mb)
            .build();

        let tree = lumina::ViewTree::new(wrapped).expect("build tree");
        let regs: Vec<_> = tree
            .query_user_data::<OverlayRegistration>()
            .map(|(_, _, r, _)| r)
            .collect();
        let tooltip_count = regs
            .iter()
            .filter(|r| matches!(r, OverlayRegistration::Tooltip(_)))
            .count();
        let dropdown_count = regs
            .iter()
            .filter(|r| matches!(r, OverlayRegistration::Dropdown(_)))
            .count();
        assert_eq!(
            tooltip_count, 1,
            "wrapping menu_button in Tooltip must replace its outer tooltip"
        );
        assert_eq!(
            dropdown_count, 1,
            "wrapping menu_button in Tooltip must preserve its inner Dropdown registration"
        );
        let tip = regs
            .iter()
            .find_map(|r| match r {
                OverlayRegistration::Tooltip(t) => Some(t),
                _ => None,
            })
            .expect("tooltip registration");
        match &tip.content {
            TooltipContent::Text(text) => assert_eq!(text, "Workspace options"),
            TooltipContent::Custom(_) => panic!("expected text tooltip"),
        }
        assert_eq!(tip.shortcut.as_deref(), Some("⌘,"));
    }
}
