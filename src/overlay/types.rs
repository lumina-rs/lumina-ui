//! Core types for the overlay system.

use lumina::{Color, Edge};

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

    /// Returns the callout [`Edge`] for the tooltip arrow.
    ///
    /// The callout edge is the side of the *tooltip* that faces the anchor.
    /// Tooltip above anchor → arrow on bottom edge; tooltip below → top edge.
    pub fn callout_edge(self) -> Edge {
        match self {
            Self::TopStart | Self::Top | Self::TopEnd => Edge::Bottom,
            Self::BottomStart | Self::Bottom | Self::BottomEnd => Edge::Top,
            Self::StartTop | Self::Start | Self::StartBottom => Edge::Right,
            Self::EndTop | Self::End | Self::EndBottom => Edge::Left,
        }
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn modal_backdrop_default_is_scrim() {
        match ModalBackdrop::default() {
            ModalBackdrop::Scrim(color) => {
                assert_eq!(color.a, 0.5);
            }
            _ => panic!("Expected Scrim as default"),
        }
    }
}
