//! Loading-skeleton content pattern.
//!
//! Animated placeholder shapes that stand in for content while it loads, laid
//! out to match what will replace them. A skeleton reads as "content is coming"
//! far better than a spinner does, because its shape previews the result.
//!
//! Three primitives compose any skeleton:
//!
//! - [`skeleton_line`] — a text-line placeholder (a rounded capsule).
//! - [`skeleton_block`] — a rectangular block (image, card, thumbnail).
//! - [`skeleton_circle`] — a circle (avatar, icon).
//!
//! and [`skeleton`] stacks a few lines into a paragraph placeholder.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{skeleton, skeleton_block, skeleton_circle, skeleton_line};
//! use lumina_ui::layout::{hstack, vstack};
//! use lumina_ui::theme::Space;
//!
//! // A list-row placeholder: avatar beside two lines.
//! hstack([
//!     skeleton_circle(40.0),
//!     vstack([
//!         skeleton_line().build(),
//!         skeleton_line().width_percent(60.0).build(),
//!     ]).gap(Space::Md).build(),
//! ]).gap(Space::Lg).build();
//!
//! // A paragraph of three lines, ragged last line.
//! skeleton().lines(3).build();
//! ```
//!
//! # Animation
//!
//! Each shape pulses via [`ContinuousAnimation::Pulse`], which the engine drives
//! on its own — no per-frame stepping and nothing for the caller to update. In a
//! still capture (a headless render) the pulse renders at its mid-opacity
//! resting point, so skeletons are deterministic under test.

use lumina::{ContinuousAnimation, Radius, Style, View};

use crate::theme::{Space, Theme, ThemeContext};

/// Default height of a single text-line placeholder, in logical pixels.
const LINE_HEIGHT: f32 = 14.0;

/// Pulse frequency in Hz — one calm breath every ~1.25s.
const PULSE_FREQUENCY: f32 = 0.8;
/// Minimum pulse opacity (the dim end of the breath).
const PULSE_MIN: f32 = 0.4;
/// Maximum pulse opacity (the bright end of the breath).
const PULSE_MAX: f32 = 1.0;

/// The fill tint of a skeleton shape: a neutral gray derived from the theme's
/// text color, weighted so it reads as a subtle placeholder on both light
/// surfaces (a faint darkening) and dark ones (a faint lightening).
fn skeleton_fill(theme: &dyn Theme) -> lumina::Color {
    let colors = theme.colors();
    let is_dark = colors.background.luminance() < 0.5;
    colors.text.with_alpha(if is_dark { 0.13 } else { 0.09 })
}

/// Applies the shared pulse animation to a fully-styled placeholder view.
fn pulsing(view: View) -> View {
    view.animate(ContinuousAnimation::Pulse {
        frequency: PULSE_FREQUENCY,
        min: PULSE_MIN,
        max: PULSE_MAX,
    })
}

// =============================================================================
// Line
// =============================================================================

/// How wide a [`skeleton_line`] is.
#[derive(Debug, Clone, Copy)]
enum LineWidth {
    /// A fraction of the parent's width (0–100).
    Percent(f32),
    /// A fixed pixel width.
    Fixed(f32),
}

/// Builder for a single text-line placeholder — a rounded capsule that fills
/// its parent's width by default. Created via [`skeleton_line`].
pub struct SkeletonLine {
    width: LineWidth,
    height: f32,
}

/// Creates a text-line placeholder.
///
/// Defaults to the full parent width at a body line's height. Narrow it with
/// [`width_percent`](SkeletonLine::width_percent) — a 60%-width last line is
/// what makes a stack of them read as a paragraph rather than a table.
pub fn skeleton_line() -> SkeletonLine {
    SkeletonLine {
        width: LineWidth::Percent(100.0),
        height: LINE_HEIGHT,
    }
}

impl SkeletonLine {
    /// Sets a fixed pixel width.
    pub fn width(mut self, px: f32) -> Self {
        self.width = LineWidth::Fixed(px);
        self
    }

    /// Sets the width as a percentage (0–100) of the parent.
    pub fn width_percent(mut self, percent: f32) -> Self {
        self.width = LineWidth::Percent(percent);
        self
    }

    /// Sets the line height. Defaults to a body line (14px).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px;
        self
    }

    /// Builds the line into a [`View`].
    pub fn build(self) -> View {
        let theme = ThemeContext::current_theme();
        let fill = skeleton_fill(&*theme);
        // Capsule ends: a half-height radius reads as text, not a bar.
        let radius = self.height / 2.0;

        let mut style = Style::new()
            .height(self.height)
            .corner_radius(Radius::Px(radius))
            .background(fill)
            .pointer_events(false);
        style = match self.width {
            LineWidth::Percent(p) => style.width_percent(p),
            LineWidth::Fixed(px) => style.width(px),
        };

        pulsing(View::new().style(style))
    }
}

impl From<SkeletonLine> for View {
    fn from(line: SkeletonLine) -> Self {
        line.build()
    }
}

// =============================================================================
// Block & Circle
// =============================================================================

/// A rectangular block placeholder at the given size — for images, cards, and
/// thumbnails. Corners follow the theme's medium radius.
pub fn skeleton_block(width: f32, height: f32) -> View {
    let theme = ThemeContext::current_theme();
    let fill = skeleton_fill(&*theme);
    let radius = theme.radii().md;
    pulsing(
        View::new().style(
            Style::new()
                .size(width, height)
                .corner_radius(Radius::Px(radius))
                .background(fill)
                .pointer_events(false),
        ),
    )
}

/// A circular placeholder of the given diameter — for avatars and round icons.
pub fn skeleton_circle(diameter: f32) -> View {
    let theme = ThemeContext::current_theme();
    let fill = skeleton_fill(&*theme);
    pulsing(
        View::new().style(
            Style::new()
                .size(diameter, diameter)
                .corner_radius(Radius::Px(diameter / 2.0))
                .background(fill)
                .pointer_events(false),
        ),
    )
}

// =============================================================================
// Paragraph
// =============================================================================

/// Builder for a paragraph placeholder — a vertical stack of text lines with a
/// shortened last line. Created via [`skeleton`].
pub struct Skeleton {
    lines: usize,
}

/// Creates a paragraph placeholder (three lines by default).
///
/// The final line is rendered at 60% width so the block reads as running text.
pub fn skeleton() -> Skeleton {
    Skeleton { lines: 3 }
}

impl Skeleton {
    /// Sets the number of lines. A zero-line paragraph is empty.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    /// Builds the paragraph into a [`View`].
    pub fn build(self) -> View {
        let rows = (0..self.lines).map(|i| {
            let last = i + 1 == self.lines;
            if last {
                skeleton_line().width_percent(60.0).build()
            } else {
                skeleton_line().build()
            }
        });

        crate::layout::vstack(rows).gap(Space::Md).build()
    }
}

impl From<Skeleton> for View {
    fn from(skeleton: Skeleton) -> Self {
        skeleton.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_defaults_full_width() {
        let line = skeleton_line();
        assert!(matches!(line.width, LineWidth::Percent(p) if p == 100.0));
        assert_eq!(line.height, LINE_HEIGHT);
    }

    #[test]
    fn line_fixed_width() {
        let line = skeleton_line().width(120.0);
        assert!(matches!(line.width, LineWidth::Fixed(px) if px == 120.0));
    }

    #[test]
    fn line_builds() {
        let _ = skeleton_line().build().id();
        let _ = skeleton_line()
            .width_percent(50.0)
            .height(20.0)
            .build()
            .id();
    }

    #[test]
    fn block_and_circle_build() {
        let _ = skeleton_block(200.0, 120.0).id();
        let _ = skeleton_circle(40.0).id();
    }

    #[test]
    fn paragraph_line_count() {
        let view = skeleton().lines(4).build();
        assert_eq!(view.child_views().len(), 4);
    }

    #[test]
    fn paragraph_default_is_three_lines() {
        assert_eq!(skeleton().lines, 3);
        assert_eq!(skeleton().build().child_views().len(), 3);
    }
}
