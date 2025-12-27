//! Overlay entry - represents a single overlay in the stack.

use lumina::math::Spring1D;
use lumina::{Transition, ViewId};

use super::options::{DropdownOptions, ModalOptions, TooltipOptions};
use super::types::{
    Alignment, AnimationState, DismissReason, ModalBackdrop, OverlayId, OverlayKind,
    OverlayPosition,
};

/// Callback invoked when an overlay is dismissed.
pub type OnDismissCallback = Box<dyn Fn(DismissReason) + Send + Sync>;

/// A single overlay in the overlay stack.
///
/// Contains positioning, animation state, and behavior flags.
/// The actual View content is stored in a parallel ViewTree.
pub struct OverlayEntry {
    /// Unique identifier for this overlay.
    pub(crate) id: OverlayId,

    /// Type of overlay (determines behavior and z-priority).
    pub(crate) kind: OverlayKind,

    /// How the overlay should be positioned.
    pub(crate) position: OverlayPosition,

    /// Computed screen position (updated by positioning pass).
    pub(crate) computed_x: f32,
    pub(crate) computed_y: f32,

    /// Computed content size (from ViewTree layout).
    pub(crate) content_width: f32,
    pub(crate) content_height: f32,

    /// For anchored overlays, the actual alignment used (may differ from preferred if flipped).
    pub(crate) actual_alignment: Option<Alignment>,

    /// Base z-index for this overlay (computed from stack position and kind).
    pub(crate) z_base: f32,

    /// Whether Escape key dismisses this overlay.
    pub(crate) dismiss_on_escape: bool,

    /// Whether clicking outside dismisses this overlay.
    pub(crate) dismiss_on_outside: bool,

    /// Whether this overlay traps focus (Tab cycles within).
    pub(crate) trap_focus: bool,

    /// Callback invoked when overlay is dismissed.
    pub(crate) on_dismiss: Option<OnDismissCallback>,

    /// View that had focus before this overlay opened (for restoration).
    pub(crate) previous_focus: Option<ViewId>,

    /// Animation for entering (used to configure progress_spring on creation).
    #[allow(dead_code)]
    pub(crate) enter_transition: Transition,

    /// Animation for exiting (used to reconfigure progress_spring on close).
    pub(crate) exit_transition: Transition,

    /// Current animation state.
    pub(crate) animation_state: AnimationState,

    /// Spring for smooth animation (position = progress 0.0 to 1.0).
    pub(crate) progress_spring: Spring1D,

    /// For modals: backdrop configuration.
    pub(crate) backdrop: Option<ModalBackdrop>,

    /// Whether to show arrow (for dropdowns/popovers).
    /// TODO: Implement arrow rendering in Phase 10.
    #[allow(dead_code)]
    pub(crate) show_arrow: bool,

    /// Arrow size if shown.
    /// TODO: Implement arrow rendering in Phase 10.
    #[allow(dead_code)]
    pub(crate) arrow_size: f32,
}

impl OverlayEntry {
    /// Creates a spring configured for opening animation.
    fn create_opening_spring(transition: Transition) -> Spring1D {
        let mut spring = Spring1D::new(0.0).configure(transition.stiffness, transition.damping);
        spring.set_target(1.0); // Animate toward fully open
        spring
    }

    /// Creates a tooltip overlay entry.
    pub(crate) fn tooltip(id: OverlayId, x: f32, y: f32, options: TooltipOptions) -> Self {
        Self {
            id,
            kind: OverlayKind::Tooltip,
            position: OverlayPosition::Absolute { x, y },
            computed_x: x,
            computed_y: y,
            content_width: 0.0,
            content_height: 0.0,
            actual_alignment: Some(options.alignment),
            z_base: 0.0, // Computed by manager
            dismiss_on_escape: false,
            dismiss_on_outside: false,
            trap_focus: false,
            on_dismiss: None,
            previous_focus: None,
            enter_transition: options.enter_transition,
            exit_transition: options.exit_transition,
            animation_state: AnimationState::default(),
            progress_spring: Self::create_opening_spring(options.enter_transition),
            backdrop: None,
            show_arrow: false,
            arrow_size: 0.0,
        }
    }

    /// Creates an anchored tooltip overlay entry.
    pub(crate) fn tooltip_anchored(
        id: OverlayId,
        anchor_id: ViewId,
        options: TooltipOptions,
    ) -> Self {
        Self {
            id,
            kind: OverlayKind::Tooltip,
            position: OverlayPosition::Anchored {
                anchor_id,
                alignment: options.alignment,
                offset: options.offset,
                flip: options.flip,
            },
            computed_x: 0.0,
            computed_y: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            actual_alignment: None,
            z_base: 0.0,
            dismiss_on_escape: false,
            dismiss_on_outside: false,
            trap_focus: false,
            on_dismiss: None,
            previous_focus: None,
            enter_transition: options.enter_transition,
            exit_transition: options.exit_transition,
            animation_state: AnimationState::default(),
            progress_spring: Self::create_opening_spring(options.enter_transition),
            backdrop: None,
            show_arrow: false,
            arrow_size: 0.0,
        }
    }

    /// Creates a dropdown overlay entry.
    pub(crate) fn dropdown(id: OverlayId, anchor_id: ViewId, options: DropdownOptions) -> Self {
        Self {
            id,
            kind: OverlayKind::Dropdown,
            position: OverlayPosition::Anchored {
                anchor_id,
                alignment: options.preferred,
                offset: options.offset,
                flip: options.flip,
            },
            computed_x: 0.0,
            computed_y: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            actual_alignment: None,
            z_base: 0.0,
            dismiss_on_escape: options.dismiss_on_escape,
            dismiss_on_outside: options.dismiss_on_outside,
            trap_focus: false,
            on_dismiss: None,
            previous_focus: None,
            enter_transition: options.enter_transition,
            exit_transition: options.exit_transition,
            animation_state: AnimationState::default(),
            progress_spring: Self::create_opening_spring(options.enter_transition),
            backdrop: None,
            show_arrow: options.arrow,
            arrow_size: options.arrow_size,
        }
    }

    /// Creates a modal overlay entry.
    pub(crate) fn modal(id: OverlayId, options: ModalOptions) -> Self {
        Self {
            id,
            kind: OverlayKind::Modal,
            position: OverlayPosition::Centered,
            computed_x: 0.0,
            computed_y: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            actual_alignment: None,
            z_base: 0.0,
            dismiss_on_escape: options.dismiss_on_escape,
            dismiss_on_outside: options.dismiss_on_outside,
            trap_focus: options.trap_focus,
            on_dismiss: None,
            previous_focus: None,
            enter_transition: options.enter_transition,
            exit_transition: options.exit_transition,
            animation_state: AnimationState::default(),
            progress_spring: Self::create_opening_spring(options.enter_transition),
            backdrop: Some(options.backdrop),
            show_arrow: false,
            arrow_size: 0.0,
        }
    }

    /// Returns the overlay ID.
    pub fn id(&self) -> OverlayId {
        self.id
    }

    /// Returns the overlay kind.
    pub fn kind(&self) -> OverlayKind {
        self.kind
    }

    /// Returns the current animation state.
    pub fn animation_state(&self) -> AnimationState {
        self.animation_state
    }

    /// Returns the computed content dimensions (set after layout).
    pub fn content_size(&self) -> (f32, f32) {
        (self.content_width, self.content_height)
    }

    /// Returns the computed screen position (set after layout).
    pub fn computed_position(&self) -> (f32, f32) {
        (self.computed_x, self.computed_y)
    }

    /// Returns true if this overlay is fully visible (not animating).
    pub fn is_open(&self) -> bool {
        matches!(self.animation_state, AnimationState::Open)
    }

    /// Returns true if this overlay is closing or closed.
    pub fn is_closing(&self) -> bool {
        matches!(
            self.animation_state,
            AnimationState::Closing { .. } | AnimationState::Closed
        )
    }

    /// Sets the on_dismiss callback.
    pub fn on_dismiss(mut self, callback: impl Fn(DismissReason) + Send + Sync + 'static) -> Self {
        self.on_dismiss = Some(Box::new(callback));
        self
    }

    /// Triggers the close animation.
    pub(crate) fn start_closing(&mut self) {
        if !self.is_closing() {
            self.animation_state = AnimationState::Closing { progress: 1.0 };
            // Reconfigure spring with exit transition and animate toward 0
            self.progress_spring.stiffness = self.exit_transition.stiffness;
            self.progress_spring.damping = self.exit_transition.damping;
            self.progress_spring.set_target(0.0);
        }
    }

    /// Invokes the dismiss callback if set.
    pub(crate) fn invoke_dismiss(&self, reason: DismissReason) {
        if let Some(ref callback) = self.on_dismiss {
            callback(reason);
        }
    }
}

impl std::fmt::Debug for OverlayEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OverlayEntry")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("position", &self.position)
            .field("animation_state", &self.animation_state)
            .field("dismiss_on_escape", &self.dismiss_on_escape)
            .field("dismiss_on_outside", &self.dismiss_on_outside)
            .field("trap_focus", &self.trap_focus)
            .finish_non_exhaustive()
    }
}
