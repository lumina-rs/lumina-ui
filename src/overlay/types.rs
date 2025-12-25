//! Core types for the overlay system.
//!
//! This module provides the fundamental enums and structs used throughout
//! the overlay system: overlay kinds, positioning, animations, and backdrops.

use lumina::{Color, ViewId};

/// Unique identifier for an overlay instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OverlayId(pub(crate) u64);

impl OverlayId {
    /// Creates a new overlay ID from a raw value.
    pub(crate) fn new(id: u64) -> Self {
        Self(id)
    }
}

/// Kind of overlay, which determines behavior and z-ordering priority.
///
/// Higher priority overlays render above lower priority ones and may
/// have different interaction behaviors (focus trapping, dismiss rules).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    /// Tooltip: lowest priority, no focus trap, auto-dismisses on mouse leave.
    /// Priority: 1
    Tooltip,

    /// Dropdown: medium priority, click-outside dismisses, no focus trap by default.
    /// Priority: 2
    Dropdown,

    /// Modal: high priority, focus trap, blocks background interaction.
    /// Priority: 3
    Modal,

    /// Alert: highest priority, focus trap, explicit dismiss only (no click-outside).
    /// Priority: 4
    Alert,
}

impl OverlayKind {
    /// Returns the priority level for z-ordering (higher = renders on top).
    pub fn priority(self) -> u32 {
        match self {
            Self::Tooltip => 1,
            Self::Dropdown => 2,
            Self::Modal => 3,
            Self::Alert => 4,
        }
    }

    /// Returns whether this overlay kind traps focus (Tab cycles within).
    pub fn traps_focus(self) -> bool {
        matches!(self, Self::Modal | Self::Alert)
    }

    /// Returns whether this overlay blocks background interaction.
    pub fn blocks_background(self) -> bool {
        matches!(self, Self::Modal | Self::Alert)
    }
}

/// Reason an overlay was dismissed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismissReason {
    /// User pressed Escape key.
    Escape,

    /// User clicked outside the overlay.
    ClickOutside,

    /// Programmatic close via `OverlayManager::close()`.
    Programmatic,

    /// For tooltips: mouse left the trigger element.
    MouseLeave,

    /// Another overlay took priority (e.g., modal opened above dropdown).
    Superseded,
}

/// Alignment position for anchored overlays.
///
/// Uses a 12-position system relative to the anchor element:
///
/// ```text
///         TopStart    Top    TopEnd
///            ┌─────────────────┐
/// StartTop   │                 │   EndTop
/// Start      │     Anchor      │   End
/// StartBottom│                 │   EndBottom
///            └─────────────────┘
///      BottomStart  Bottom  BottomEnd
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Alignment {
    /// Above the anchor, aligned to start edge.
    TopStart,
    /// Above the anchor, centered.
    Top,
    /// Above the anchor, aligned to end edge.
    TopEnd,

    /// Below the anchor, aligned to start edge (default for dropdowns).
    #[default]
    BottomStart,
    /// Below the anchor, centered.
    Bottom,
    /// Below the anchor, aligned to end edge.
    BottomEnd,

    /// Left of anchor, aligned to top.
    StartTop,
    /// Left of anchor, centered.
    Start,
    /// Left of anchor, aligned to bottom.
    StartBottom,

    /// Right of anchor, aligned to top.
    EndTop,
    /// Right of anchor, centered.
    End,
    /// Right of anchor, aligned to bottom.
    EndBottom,
}

impl Alignment {
    /// Returns the opposite alignment (for auto-flip when clipped).
    pub fn opposite(self) -> Self {
        match self {
            Self::TopStart => Self::BottomStart,
            Self::Top => Self::Bottom,
            Self::TopEnd => Self::BottomEnd,
            Self::BottomStart => Self::TopStart,
            Self::Bottom => Self::Top,
            Self::BottomEnd => Self::TopEnd,
            Self::StartTop => Self::EndTop,
            Self::Start => Self::End,
            Self::StartBottom => Self::EndBottom,
            Self::EndTop => Self::StartTop,
            Self::End => Self::Start,
            Self::EndBottom => Self::StartBottom,
        }
    }

    /// Returns true if this alignment places the overlay above or below the anchor.
    pub fn is_vertical(self) -> bool {
        matches!(
            self,
            Self::TopStart
                | Self::Top
                | Self::TopEnd
                | Self::BottomStart
                | Self::Bottom
                | Self::BottomEnd
        )
    }

    /// Returns true if this alignment places the overlay to the left or right of the anchor.
    pub fn is_horizontal(self) -> bool {
        !self.is_vertical()
    }
}

/// Animation state for overlay enter/exit transitions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimationState {
    /// Overlay is animating in. Progress goes from 0.0 to 1.0.
    Opening {
        /// Animation progress from 0.0 (invisible) to 1.0 (fully visible).
        progress: f32,
    },

    /// Overlay is fully visible.
    Open,

    /// Overlay is animating out. Progress goes from 1.0 to 0.0.
    Closing {
        /// Animation progress from 1.0 (visible) to 0.0 (invisible).
        progress: f32,
    },

    /// Overlay animation complete and should be removed.
    Closed,
}

impl AnimationState {
    /// Returns the current animation progress (0.0 = invisible, 1.0 = fully visible).
    pub fn progress(self) -> f32 {
        match self {
            Self::Opening { progress } => progress,
            Self::Open => 1.0,
            Self::Closing { progress } => progress,
            Self::Closed => 0.0,
        }
    }

    /// Returns true if the overlay is visible (not Closed).
    pub fn is_visible(self) -> bool {
        !matches!(self, Self::Closed)
    }

    /// Returns true if the overlay is currently animating.
    pub fn is_animating(self) -> bool {
        matches!(self, Self::Opening { .. } | Self::Closing { .. })
    }
}

impl Default for AnimationState {
    fn default() -> Self {
        Self::Opening { progress: 0.0 }
    }
}

/// Backdrop effect for modal overlays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ModalBackdrop {
    /// Solid color scrim overlay.
    ///
    /// Default: semi-transparent black (50% opacity).
    Scrim(Color),

    /// Blur effect with optional color tint.
    ///
    /// Uses Lumina's Kawase blur (~0.3ms at 1080p).
    Blur {
        /// Blur radius in pixels.
        radius: f32,
        /// Optional tint color to apply over the blur.
        tint: Option<Color>,
    },

    /// No backdrop - background remains fully visible and interactive
    /// (though events are still blocked for modals).
    None,
}

impl Default for ModalBackdrop {
    fn default() -> Self {
        Self::Scrim(Color::BLACK.with_alpha(0.5))
    }
}

impl ModalBackdrop {
    /// Creates a scrim with the given color.
    pub fn scrim(color: Color) -> Self {
        Self::Scrim(color)
    }

    /// Creates a blur backdrop with the given radius.
    pub fn blur(radius: f32) -> Self {
        Self::Blur { radius, tint: None }
    }

    /// Creates a blur backdrop with radius and tint.
    pub fn blur_tinted(radius: f32, tint: Color) -> Self {
        Self::Blur {
            radius,
            tint: Some(tint),
        }
    }
}

/// Position specification for an overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OverlayPosition {
    /// Fixed screen coordinates (top-left of overlay content).
    Absolute {
        /// X coordinate in logical pixels.
        x: f32,
        /// Y coordinate in logical pixels.
        y: f32,
    },

    /// Positioned relative to an anchor view.
    Anchored {
        /// The view to anchor to.
        anchor_id: ViewId,
        /// Preferred alignment relative to anchor.
        alignment: Alignment,
        /// Gap between anchor and overlay edge.
        offset: f32,
        /// Whether to flip alignment if overlay would clip viewport.
        flip: bool,
    },

    /// Centered in the viewport (typical for modals).
    Centered,
}

impl Default for OverlayPosition {
    fn default() -> Self {
        Self::Centered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_kind_priority_ordering() {
        assert!(OverlayKind::Alert.priority() > OverlayKind::Modal.priority());
        assert!(OverlayKind::Modal.priority() > OverlayKind::Dropdown.priority());
        assert!(OverlayKind::Dropdown.priority() > OverlayKind::Tooltip.priority());
    }

    #[test]
    fn overlay_kind_behavior() {
        assert!(OverlayKind::Modal.traps_focus());
        assert!(OverlayKind::Alert.traps_focus());
        assert!(!OverlayKind::Dropdown.traps_focus());
        assert!(!OverlayKind::Tooltip.traps_focus());

        assert!(OverlayKind::Modal.blocks_background());
        assert!(!OverlayKind::Dropdown.blocks_background());
    }

    #[test]
    fn alignment_opposite() {
        assert_eq!(Alignment::Top.opposite(), Alignment::Bottom);
        assert_eq!(Alignment::Bottom.opposite(), Alignment::Top);
        assert_eq!(Alignment::Start.opposite(), Alignment::End);
        assert_eq!(Alignment::BottomStart.opposite(), Alignment::TopStart);
    }

    #[test]
    fn alignment_direction() {
        assert!(Alignment::Top.is_vertical());
        assert!(Alignment::BottomEnd.is_vertical());
        assert!(Alignment::Start.is_horizontal());
        assert!(Alignment::EndTop.is_horizontal());
    }

    #[test]
    fn animation_state_progress() {
        assert_eq!(AnimationState::Opening { progress: 0.5 }.progress(), 0.5);
        assert_eq!(AnimationState::Open.progress(), 1.0);
        assert_eq!(AnimationState::Closing { progress: 0.3 }.progress(), 0.3);
        assert_eq!(AnimationState::Closed.progress(), 0.0);
    }

    #[test]
    fn animation_state_visibility() {
        assert!(AnimationState::Opening { progress: 0.1 }.is_visible());
        assert!(AnimationState::Open.is_visible());
        assert!(AnimationState::Closing { progress: 0.9 }.is_visible());
        assert!(!AnimationState::Closed.is_visible());
    }

    #[test]
    fn modal_backdrop_default_is_scrim() {
        match ModalBackdrop::default() {
            ModalBackdrop::Scrim(color) => {
                assert_eq!(color.a, 0.5);
            }
            _ => panic!("Expected Scrim as default"),
        }
    }
}
