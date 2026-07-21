//! Page-composition widgets — reusable page structures assembled from the
//! layout primitives and the responsive layer, so apps stop rebuilding
//! sidebar/form/master-detail scaffolding by hand.
//!
//! Design of record: `docs/COMPOSITION_WIDGETS_PLAN.md`.

use lumina::{AlignItems, FlexDirection, Style, View};

use crate::safe_area_insets;
use crate::theme::ThemeContext;

/// Default content cap — a readable measure that keeps body content from
/// stretching across an ultrawide display.
const DEFAULT_MAX_WIDTH: f32 = 960.0;

/// A page body wrapper: caps content width, centers it horizontally, and keeps
/// it off the window edges with density-scaled padding plus the platform
/// safe-area.
///
/// Above the cap the content centers and the side margins grow; below it the
/// content fills the available width. Every other composition sits inside one.
///
/// # Example
///
/// ```ignore
/// page(
///     vstack([heading, body_text]).gap(spacing.md).build(),
/// )
/// .max_width(720.0)
/// .build()
/// ```
pub struct PageContainer {
    content: View,
    max_width: f32,
}

/// Wraps `content` in a [`PageContainer`] with the default content cap.
pub fn page(content: impl Into<View>) -> PageContainer {
    PageContainer {
        content: content.into(),
        max_width: DEFAULT_MAX_WIDTH,
    }
}

impl PageContainer {
    /// Sets the width the content caps at. Above this the content centers with
    /// growing side margins; below it the content fills. Default: 960.
    pub fn max_width(mut self, px: f32) -> Self {
        self.max_width = px;
        self
    }

    /// Builds the wrapper as a [`View`].
    pub fn build(self) -> View {
        let theme = ThemeContext::current_theme();
        // Base gutter scales with the theme's density; the safe-area insets
        // add on top per edge so content clears the notch / on-screen keyboard.
        let pad = theme.spacing().lg * theme.density().scale;
        let safe = safe_area_insets();

        // Inner column: caps at `max_width`, fills below it, padded off the
        // edges. Wraps the content rather than restyling it, so the content
        // keeps its own layout.
        let inner = View::new()
            .style(
                Style::new()
                    .flex_direction(FlexDirection::Column)
                    .width_percent(100.0)
                    .max_width(self.max_width)
                    .padding_edges(
                        pad + safe.top,
                        pad + safe.right,
                        pad + safe.bottom,
                        pad + safe.left,
                    ),
            )
            .children(vec![self.content]);

        // Outer column fills the window and centers the inner on the cross
        // axis — once `max_width` caps the inner, the leftover space becomes
        // the side margins.
        View::new()
            .style(
                Style::new()
                    .flex_direction(FlexDirection::Column)
                    .width_percent(100.0)
                    .height_percent(100.0)
                    .align(AlignItems::Center),
            )
            .children(vec![inner])
    }
}

impl From<PageContainer> for View {
    fn from(container: PageContainer) -> Self {
        container.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_builds_and_converts() {
        let _: View = page(View::new()).build();
        let _: View = page(View::new()).into();
    }

    #[test]
    fn default_max_width_is_applied() {
        // The default is the readable-measure cap; the setter overrides it.
        assert_eq!(page(View::new()).max_width, DEFAULT_MAX_WIDTH);
        assert_eq!(page(View::new()).max_width(720.0).max_width, 720.0);
    }
}
