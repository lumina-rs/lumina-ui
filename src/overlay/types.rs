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

/// Surface treatment for a [`Popover`](super::Popover).
///
/// `Themed` is the default and the reason popovers exist as a distinct
/// component: every popover in the app shares the same panel chrome
/// (background, border, corner radius, shadow, padding) from
/// [`PopoverTheme`](crate::theme::PopoverTheme), so a color picker, an
/// xy pad, and a date picker all read as one design language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PopoverSurface {
    /// Wrap the content in the theme's popover panel.
    #[default]
    Themed,
    /// The caller owns the surface — the popover provides only anchoring,
    /// dismissal, and stacking. Use for edge-to-edge content (image
    /// previews, custom materials) that must paint its own chrome.
    Bare,
}

// =============================================================================
// Presentation
// =============================================================================

/// The logical edge a [`Presentation::Drawer`] slides in from.
///
/// `Leading`/`Trailing` are *logical* — they resolve to a physical [`Edge`]
/// based on the layout direction. Today lumina has no queryable tree-wide
/// layout direction (see lumina `docs/implementation_plans/RTL_SUPPORT.md`), so [`resolve`] maps
/// them under the **LTR** assumption: `Leading → Left`, `Trailing → Right`.
/// When the engine exposes resolved direction, only [`resolve`] changes —
/// the public `Leading`/`Trailing` vocabulary, which app code writes against,
/// stays correct for RTL automatically.
///
/// [`resolve`]: DrawerEdge::resolve
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerEdge {
    /// Inline-start edge (left in LTR, right in RTL).
    Leading,
    /// Inline-end edge (right in LTR, left in RTL).
    Trailing,
    /// Top edge (always physical — the block axis is direction-agnostic).
    Top,
    /// Bottom edge (always physical).
    Bottom,
}

impl DrawerEdge {
    /// Resolves to a physical [`Edge`] under the current layout direction.
    ///
    /// LTR-only today (see the type docs); the inline axis flips for RTL once
    /// lumina exposes resolved direction.
    pub fn resolve(self) -> Edge {
        match self {
            DrawerEdge::Leading => Edge::Left,
            DrawerEdge::Trailing => Edge::Right,
            DrawerEdge::Top => Edge::Top,
            DrawerEdge::Bottom => Edge::Bottom,
        }
    }

    /// Returns true if the drawer slides along the horizontal (inline) axis.
    pub fn is_horizontal(self) -> bool {
        matches!(self, DrawerEdge::Leading | DrawerEdge::Trailing)
    }
}

/// A rest position for a [`Presentation::Sheet`], measured from the bottom of
/// the viewport.
///
/// `Fraction` is a share of the viewport height (`0.5` = half-height);
/// `Height` is an absolute logical-pixel height. Use the [`MEDIUM`] / [`LARGE`]
/// presets for the common two-detent sheet.
///
/// [`MEDIUM`]: Detent::MEDIUM
/// [`LARGE`]: Detent::LARGE
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Detent {
    /// A fraction of the viewport height, clamped to `0.0..=1.0`.
    Fraction(f32),
    /// An absolute height in logical pixels.
    Height(f32),
}

impl Detent {
    /// A half-height sheet.
    pub const MEDIUM: Detent = Detent::Fraction(0.5);
    /// A near-full-height sheet.
    pub const LARGE: Detent = Detent::Fraction(0.92);

    /// Resolves this detent to a concrete pixel height for the given viewport
    /// height. Never exceeds the viewport.
    pub fn resolve(self, viewport_height: f32) -> f32 {
        match self {
            Detent::Fraction(f) => f.clamp(0.0, 1.0) * viewport_height,
            Detent::Height(h) => h.min(viewport_height).max(0.0),
        }
    }
}

/// How a presented view is anchored, sized, and animated over the current
/// content.
///
/// Each style maps to a single lumina `OverlayLayer` (anchor + backdrop +
/// entry transition) — the same mechanism `Modal` already uses. The existing
/// [`Modal`](crate::overlay::Modal) builder is the ergonomic centered case and
/// produces [`Presentation::Modal`] internally, so there is one presentation
/// code path, not two.
///
/// | Style | Anchor | Entry |
/// |-------|--------|-------|
/// | `Modal` | center | fade + scale |
/// | `Sheet` | bottom | slide up |
/// | `Drawer` | edge | slide from edge |
/// | `Fullscreen` | fill | fade |
#[derive(Debug, Clone, PartialEq)]
pub enum Presentation {
    /// Centered card over a backdrop. The classic dialog.
    Modal {
        /// Optional max content width in logical pixels.
        max_width: Option<f32>,
        /// Optional max content height in logical pixels.
        max_height: Option<f32>,
    },

    /// Bottom-anchored card that slides up to a detent height.
    Sheet {
        /// Available rest positions, bottom-anchored. Empty falls back to
        /// [`Detent::MEDIUM`].
        detents: Vec<Detent>,
        /// Index into `detents` to open at (clamped).
        initial: usize,
        /// Whether to draw a grab handle at the top of the sheet.
        grabber: bool,
    },

    /// Edge-anchored panel that slides in from `edge` and spans the cross axis.
    Drawer {
        /// Which edge the drawer is anchored to.
        edge: DrawerEdge,
        /// Drawer thickness in logical pixels (width for leading/trailing,
        /// height for top/bottom).
        size: f32,
    },

    /// Fills the viewport over a light backdrop. Explicit dismiss only — no
    /// backdrop-tap or Escape (see the per-style defaults in
    /// [`Presented`](crate::overlay::Presented)).
    Fullscreen,
}

impl Presentation {
    /// A centered modal with no size constraints.
    pub fn modal() -> Self {
        Presentation::Modal {
            max_width: None,
            max_height: None,
        }
    }

    /// A two-detent (medium + large) bottom sheet with a grabber, opening at
    /// the medium detent — the common configuration.
    pub fn sheet() -> Self {
        Presentation::Sheet {
            detents: vec![Detent::MEDIUM, Detent::LARGE],
            initial: 0,
            grabber: true,
        }
    }

    /// A single-detent bottom sheet at the given height, with a grabber.
    pub fn sheet_detents(detents: Vec<Detent>) -> Self {
        Presentation::Sheet {
            detents,
            initial: 0,
            grabber: true,
        }
    }

    /// An edge-anchored drawer of the given thickness.
    pub fn drawer(edge: DrawerEdge, size: f32) -> Self {
        Presentation::Drawer { edge, size }
    }

    /// A full-viewport cover.
    pub fn fullscreen() -> Self {
        Presentation::Fullscreen
    }

    /// The backdrop this style uses by default (overridable on
    /// [`Presented`](crate::overlay::Presented)).
    pub fn default_backdrop(&self) -> ModalBackdrop {
        match self {
            Presentation::Modal { .. } => ModalBackdrop::Scrim(Color::BLACK.with_alpha(0.5)),
            Presentation::Sheet { .. } | Presentation::Drawer { .. } => {
                ModalBackdrop::Scrim(Color::BLACK.with_alpha(0.4))
            }
            Presentation::Fullscreen => ModalBackdrop::Scrim(Color::BLACK.with_alpha(0.2)),
        }
    }

    /// Whether this style dismisses on a backdrop tap by default. Fullscreen is
    /// explicit-dismiss only.
    pub fn default_dismiss_on_backdrop(&self) -> bool {
        !matches!(self, Presentation::Fullscreen)
    }

    /// Whether this style dismisses on Escape by default. Fullscreen is
    /// explicit-dismiss only.
    pub fn default_dismiss_on_escape(&self) -> bool {
        !matches!(self, Presentation::Fullscreen)
    }

    /// Whether this style dismisses on a drag toward its exit edge by default.
    /// Only sheets and drawers have a natural drag axis.
    pub fn default_dismiss_on_swipe(&self) -> bool {
        matches!(
            self,
            Presentation::Sheet { .. } | Presentation::Drawer { .. }
        )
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

    #[test]
    fn drawer_edge_resolves_ltr() {
        // LTR mapping: leading→left, trailing→right; block axis is physical.
        assert_eq!(DrawerEdge::Leading.resolve(), Edge::Left);
        assert_eq!(DrawerEdge::Trailing.resolve(), Edge::Right);
        assert_eq!(DrawerEdge::Top.resolve(), Edge::Top);
        assert_eq!(DrawerEdge::Bottom.resolve(), Edge::Bottom);
    }

    #[test]
    fn drawer_edge_axis() {
        assert!(DrawerEdge::Leading.is_horizontal());
        assert!(DrawerEdge::Trailing.is_horizontal());
        assert!(!DrawerEdge::Top.is_horizontal());
        assert!(!DrawerEdge::Bottom.is_horizontal());
    }

    #[test]
    fn detent_resolves_fraction_and_height() {
        assert_eq!(Detent::Fraction(0.5).resolve(800.0), 400.0);
        assert_eq!(Detent::MEDIUM.resolve(800.0), 400.0);
        assert_eq!(Detent::Height(300.0).resolve(800.0), 300.0);
        // Never exceeds the viewport.
        assert_eq!(Detent::Height(1000.0).resolve(800.0), 800.0);
        assert_eq!(Detent::Fraction(2.0).resolve(800.0), 800.0);
        // Never negative.
        assert_eq!(Detent::Fraction(-1.0).resolve(800.0), 0.0);
    }

    #[test]
    fn presentation_per_style_defaults() {
        // Fullscreen is explicit-dismiss only; the rest dismiss on backdrop/Escape.
        assert!(!Presentation::fullscreen().default_dismiss_on_backdrop());
        assert!(!Presentation::fullscreen().default_dismiss_on_escape());
        assert!(Presentation::modal().default_dismiss_on_backdrop());
        assert!(Presentation::sheet().default_dismiss_on_escape());
        assert!(Presentation::drawer(DrawerEdge::Leading, 280.0).default_dismiss_on_backdrop());

        // Backdrop opacity tiers: modal darkest, fullscreen lightest.
        let alpha = |b: ModalBackdrop| match b {
            ModalBackdrop::Scrim(c) => c.a,
            _ => -1.0,
        };
        assert_eq!(alpha(Presentation::modal().default_backdrop()), 0.5);
        assert_eq!(alpha(Presentation::sheet().default_backdrop()), 0.4);
        assert_eq!(alpha(Presentation::fullscreen().default_backdrop()), 0.2);
    }

    #[test]
    fn presentation_sheet_preset() {
        match Presentation::sheet() {
            Presentation::Sheet {
                detents,
                initial,
                grabber,
            } => {
                assert_eq!(detents, vec![Detent::MEDIUM, Detent::LARGE]);
                assert_eq!(initial, 0);
                assert!(grabber);
            }
            _ => panic!("expected Sheet"),
        }
    }
}
