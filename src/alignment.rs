//! Anchored overlay / context-menu alignment positions.

use lumina::{Edge, ResolvedDirection};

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
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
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

    /// Resolves logical `Start`/`End` positions to physical LTR-canonical
    /// positions for the given resolved layout direction.
    ///
    /// In LTR, returns `self` unchanged. In RTL, swaps the inline-start and
    /// inline-end edges (`TopStart` ↔ `TopEnd`, `BottomStart` ↔ `BottomEnd`,
    /// `StartTop` ↔ `EndTop`, `Start` ↔ `End`, `StartBottom` ↔ `EndBottom`).
    pub const fn resolve_for(self, dir: ResolvedDirection) -> Self {
        match dir {
            ResolvedDirection::Ltr => self,
            ResolvedDirection::Rtl => match self {
                Self::TopStart => Self::TopEnd,
                Self::Top => Self::Top,
                Self::TopEnd => Self::TopStart,
                Self::BottomStart => Self::BottomEnd,
                Self::Bottom => Self::Bottom,
                Self::BottomEnd => Self::BottomStart,
                Self::StartTop => Self::EndTop,
                Self::Start => Self::End,
                Self::StartBottom => Self::EndBottom,
                Self::EndTop => Self::StartTop,
                Self::End => Self::Start,
                Self::EndBottom => Self::StartBottom,
            },
        }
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
