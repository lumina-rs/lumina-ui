//! The focus indicator a widget draws for a static `.focused(true)`.

use lumina::{Color, Position, Style, View};

use crate::theme::FocusIndicatorStyle;

/// Marks `control`, the drawn part of a widget (a checkbox's box, a toggle's
/// track, a select's trigger), as focused in the theme's style.
///
/// A ring is the control's own outline: a band on its SDF, `offset` outside
/// it, so it follows the control's shape and stays centred on it wherever
/// the control sits in its row. An underline is a child along the control's
/// bottom edge.
pub(crate) fn mark_focused(
    control: View,
    style: FocusIndicatorStyle,
    width: f32,
    color: Color,
    offset: f32,
) -> View {
    match style {
        FocusIndicatorStyle::Ring => {
            control.with_style(|s| s.outline(width, color).outline_offset(offset))
        }
        FocusIndicatorStyle::Underline => control.child(
            View::new()
                .style(
                    Style::new()
                        .position(Position::Absolute)
                        .left(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .height(width)
                        .background(color)
                        .pointer_events(false),
                )
                .a11y_hidden(true),
        ),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use lumina::{Quad, ViewTree};

    use super::*;

    /// Lays out a focused widget and returns its laid-out root bounds and the
    /// one quad that paints its focus ring.
    pub(crate) fn focus_ring(view: View) -> (lumina::Rect, Quad) {
        let root = view.id();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 200.0).expect("layout");
        let row = tree.get_bounds(root).expect("root bounds");
        let mut rings: Vec<Quad> = tree
            .generate_quads()
            .into_iter()
            .filter(|q| q.style.outline_only)
            .collect();
        assert_eq!(rings.len(), 1, "one quad paints the focus ring");
        (row, rings.remove(0))
    }

    #[test]
    fn a_ring_is_the_controls_own_outline() {
        let control = View::new().style(Style::new().size(18.0, 18.0));
        let (_, ring) = focus_ring(mark_focused(
            control,
            FocusIndicatorStyle::Ring,
            3.0,
            Color::rgb(0, 122, 255),
            1.0,
        ));
        assert_eq!(ring.size, [18.0, 18.0], "the ring is drawn on the control");
        assert_eq!(ring.style.outline_width, 3.0);
        assert_eq!(ring.style.outline_offset, 1.0);
    }

    #[test]
    fn an_underline_is_a_child_along_the_bottom_edge() {
        let control = View::new().style(Style::new().size(40.0, 20.0));
        let view = mark_focused(
            control,
            FocusIndicatorStyle::Underline,
            2.0,
            Color::rgb(0, 122, 255),
            1.0,
        );
        let line = view.child_views()[0].id();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 200.0).expect("layout");
        let line = tree.get_bounds(line).expect("underline bounds");
        assert_eq!(
            (line.x, line.y, line.width, line.height),
            (0.0, 18.0, 40.0, 2.0)
        );
    }
}
