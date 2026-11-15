//! The focus indicator a widget draws on its control.

use lumina::{Color, InteractionState, Position, Style, StyleOverride, View};

use crate::theme::FocusIndicatorStyle;

/// Marks `control`, the drawn part of a widget that takes focus itself (a
/// select's trigger, a disclosure group's header), as focused in the theme's
/// style, for a static `.focused(true)`.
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
        FocusIndicatorStyle::Underline => {
            control.child(View::new().style(underline(width, color)).a11y_hidden(true))
        }
    }
}

/// Gives `part`, the drawn part of a widget whose row takes focus (a
/// checkbox's box, a toggle's track, a radio button's circle), the theme's
/// focus indicator.
///
/// The row is the part's interaction group, and the indicator follows its
/// keyboard focus. `shown` draws it from the start, for a static
/// `.focused(true)`; either way it is the indicator [`mark_focused`] draws.
pub(crate) fn focus_with_row(
    part: View,
    style: FocusIndicatorStyle,
    width: f32,
    color: Color,
    offset: f32,
    shown: bool,
) -> View {
    match style {
        FocusIndicatorStyle::Ring => {
            let part = part
                .focused_style(
                    StyleOverride::new()
                        .outline(width, color)
                        .outline_offset(offset),
                )
                .follow_group(InteractionState::Focused);
            if shown {
                part.with_style(|s| s.outline(width, color).outline_offset(offset))
            } else {
                part
            }
        }
        FocusIndicatorStyle::Underline => {
            let resting = if shown { color } else { color.with_alpha(0.0) };
            part.child(
                View::new()
                    .style(underline(width, resting))
                    .focused_style(StyleOverride::new().background(color))
                    .follow_group(InteractionState::Focused)
                    .a11y_hidden(true),
            )
        }
    }
}

/// A line `width` thick along the bottom edge of the view it is a child of.
fn underline(width: f32, color: Color) -> Style {
    Style::new()
        .position(Position::Absolute)
        .left(0.0)
        .right(0.0)
        .bottom(0.0)
        .height(width)
        .background(color)
        .pointer_events(false)
}

#[cfg(test)]
pub(crate) mod tests {
    use lumina::{InteractionContext, Key, KeyEvent, Modifiers, Quad, Transition, ViewTree};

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

    /// Lays `view` out and presses Tab in it as a keyboard user does, then
    /// lets the focus springs finish.
    fn tabbed_into(view: View) -> (ViewTree, InteractionContext) {
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 200.0).expect("layout");
        let mut state = InteractionContext::new();
        tree.handle_key_event(&mut state, KeyEvent::down(Key::Tab, Modifiers::default()));
        state.init_animations_from_tree(&tree, Transition::default());
        state.settle_animations();
        (tree, state)
    }

    /// Asserts that Tab onto `unfocused`, a widget alone in its tree, draws
    /// the one ring the same widget draws for a static `.focused(true)`.
    pub(crate) fn assert_tab_draws_the_static_ring(unfocused: View, focused: View) {
        let (_, shown) = focus_ring(focused);

        let (tree, state) = tabbed_into(unfocused);
        assert!(state.is_focus_visible(), "Tab focused the widget");
        let rings: Vec<Quad> = tree
            .generate_animated_quads(&state)
            .into_iter()
            .filter(|q| q.style.outline_only)
            .collect();
        assert_eq!(rings.len(), 1, "keyboard focus draws one ring");
        let geometry = |q: &Quad| {
            (
                q.position,
                q.size,
                q.style.outline_width,
                q.style.outline_offset,
                q.style.outline_color,
            )
        };
        assert_eq!(geometry(&rings[0]), geometry(&shown));
    }

    /// A row that takes Tab, as a checkbox's does, holding `part`.
    fn row_holding(part: View) -> View {
        View::new()
            .style(Style::new().size(120.0, 44.0))
            .interaction_group()
            .focusable(true)
            .child(part)
    }

    #[test]
    fn tab_onto_the_row_rings_its_part() {
        let ringed = |shown| {
            row_holding(focus_with_row(
                View::new().style(Style::new().size(18.0, 18.0)),
                FocusIndicatorStyle::Ring,
                3.0,
                Color::rgb(0, 122, 255),
                1.0,
                shown,
            ))
        };
        let (_, ring) = focus_ring(ringed(true));
        assert_eq!(ring.size, [18.0, 18.0], "the ring is drawn on the part");
        assert_tab_draws_the_static_ring(ringed(false), ringed(true));
    }

    #[test]
    fn tab_onto_the_row_underlines_its_part() {
        let underlined = |shown| {
            row_holding(focus_with_row(
                View::new().style(Style::new().size(40.0, 20.0)),
                FocusIndicatorStyle::Underline,
                2.0,
                Color::rgb(0, 122, 255),
                1.0,
                shown,
            ))
        };
        // The alpha of every quad along the part's bottom edge that paints.
        let lines = |tree: &ViewTree, state: &InteractionContext| -> Vec<f32> {
            tree.generate_animated_quads(state)
                .into_iter()
                .filter(|q| q.size == [40.0, 2.0] && q.style.background.a > 0.0)
                .map(|q| q.style.background.a)
                .collect()
        };

        let mut tree = ViewTree::new(underlined(false)).expect("tree");
        tree.compute_layout(400.0, 200.0).expect("layout");
        let idle = InteractionContext::new();
        assert_eq!(lines(&tree, &idle), [0.0; 0], "hidden until focused");

        let (tree, state) = tabbed_into(underlined(false));
        assert_eq!(lines(&tree, &state), [1.0], "shown by keyboard focus");

        let mut tree = ViewTree::new(underlined(true)).expect("tree");
        tree.compute_layout(400.0, 200.0).expect("layout");
        assert_eq!(lines(&tree, &idle), [1.0], "shown when static");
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
