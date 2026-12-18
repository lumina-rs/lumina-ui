//! What the drawn part of a widget shows of its state: the focus indicator,
//! and the hover and press of the row around it.

use lumina::{Color, InteractionState, Position, Style, StyleOverride, View};

use crate::theme::FocusIndicatorStyle;

/// Gives `control`, a view that takes keyboard focus itself (a button,
/// tab, select trigger, or input), the theme's focus indicator while it has
/// that focus.
///
/// A ring is the control's own outline: a band on its SDF, `offset` outside
/// it, so it follows the control's shape and stays centred on it wherever
/// the control sits in its row. An underline is a child along the control's
/// bottom edge, following the control as its interaction group.
pub(crate) fn focus_on_itself(
    control: View,
    style: FocusIndicatorStyle,
    width: f32,
    color: Color,
    offset: f32,
) -> View {
    focus_on_itself_with(control, style, width, color, offset, None, false)
}

/// Like [`focus_on_itself`], merging optional `extra` focused overrides (such
/// as a focused border colour on text inputs) and drawing the indicator from
/// rest when `shown` is `true` (static `.focused(true)` previews).
pub(crate) fn focus_on_itself_with(
    control: View,
    style: FocusIndicatorStyle,
    width: f32,
    color: Color,
    offset: f32,
    extra: Option<StyleOverride>,
    shown: bool,
) -> View {
    match style {
        FocusIndicatorStyle::Ring => {
            let ov = extra
                .unwrap_or_default()
                .outline(width, color)
                .outline_offset(offset);
            let control = control.focused_style(ov);
            if shown {
                control.with_style(|s| s.outline(width, color).outline_offset(offset))
            } else {
                control
            }
        }
        FocusIndicatorStyle::Underline => {
            let control = match extra {
                Some(ov) => control.focused_style(ov),
                None => control,
            };
            let resting = if shown { color } else { color.with_alpha(0.0) };
            control.interaction_group().child(
                View::new()
                    .style(underline(width, resting))
                    .focused_style(StyleOverride::new().background(color))
                    .follow_group(InteractionState::Focused)
                    .a11y_hidden(true),
            )
        }
    }
}

/// Gives `part`, the drawn part of a widget whose row takes focus (a
/// checkbox's box, a toggle's track, a radio button's circle, a slider's
/// thumb), the theme's focus indicator.
///
/// The row is the part's interaction group, and the indicator follows its
/// keyboard focus. `shown` draws it from the start, for a static
/// `.focused(true)`.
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

/// Gives `part`, the drawn part of a widget whose row takes the click, its
/// hover and pressed looks.
///
/// The row is the part's interaction group, and the part follows its hover
/// and press: a press on the label acts on the widget, so the pointer there
/// shows on the control as it does on the control itself.
pub(crate) fn pointer_with_row(part: View, hover: StyleOverride, pressed: StyleOverride) -> View {
    part.hover_style(hover)
        .pressed_style(pressed)
        .follow_group(InteractionState::Hover)
        .follow_group(InteractionState::Pressed)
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
            .filter(|q| q.style.is_outline_only())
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
            .filter(|q| q.style.is_outline_only())
            .collect();
        assert_eq!(rings.len(), 1, "keyboard focus draws one ring");
        let geometry = |q: &Quad| {
            (
                q.position,
                q.size,
                q.style.outline_width_val(),
                q.style.outline_offset_val(),
                q.style.outline_color_val(),
            )
        };
        assert_eq!(geometry(&rings[0]), geometry(&shown));
    }

    /// Asserts that the pointer anywhere on the row of the widget `build`
    /// makes hovers and depresses its drawn part, the row's first child, as
    /// the pointer on the part itself does.
    ///
    /// Text measures as nothing here, so the label has no area; the point off
    /// the part is in the row's gap before it.
    pub(crate) fn assert_the_row_hovers_and_presses_the_part(build: impl Fn() -> View) {
        use crate::widgets::pointer_test_support::{center_of, laid_out};
        use lumina::{PointerEvent, PointerEventKind};

        #[derive(Clone, Copy)]
        enum Pointer {
            Away,
            OnPart { press: bool },
            BesidePart { press: bool },
        }

        // The scene at rest with the pointer moved, and optionally pressed,
        // there.
        let drawn = |pointer: Pointer| {
            let view = build();
            let (row, part) = (view.id(), view.child_views()[0].id());
            let mut tree = laid_out(view, 400.0, 200.0);
            let mut state = InteractionContext::new();
            let target = match pointer {
                Pointer::Away => None,
                Pointer::OnPart { press } => Some((center_of(&tree, part), press)),
                Pointer::BesidePart { press } => {
                    let row = tree.get_bounds(row).expect("row bounds");
                    let part = tree.get_bounds(part).expect("part bounds");
                    let part_end = part.x + part.width;
                    let row_end = row.x + row.width;
                    assert!(row_end > part_end, "the row runs past its part");
                    let beside = ((part_end + row_end) / 2.0, row.y + row.height / 2.0);
                    Some((beside, press))
                }
            };
            if let Some(((x, y), press)) = target {
                let mut kinds = vec![PointerEventKind::Move];
                if press {
                    kinds.push(PointerEventKind::Down);
                }
                for kind in kinds {
                    tree.handle_pointer_event(&mut state, PointerEvent::new(x, y), kind);
                }
            }
            state.init_animations_from_tree(&tree, Transition::default());
            state.settle_animations();
            format!("{:?}", tree.generate_animated_quads(&state))
        };

        let idle = drawn(Pointer::Away);
        for (press, what) in [(false, "hover"), (true, "press")] {
            let on_part = drawn(Pointer::OnPart { press });
            assert_ne!(on_part, idle, "a {what} on the part shows");
            assert_eq!(
                drawn(Pointer::BesidePart { press }),
                on_part,
                "a {what} beside the part draws what one on it does"
            );
        }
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
        let (_, ring) = focus_ring(focus_on_itself_with(
            control,
            FocusIndicatorStyle::Ring,
            3.0,
            Color::rgb(0, 122, 255),
            1.0,
            None,
            true,
        ));
        assert_eq!(ring.size, [18.0, 18.0], "the ring is drawn on the control");
        assert_eq!(ring.style.outline_width_val(), 3.0);
        assert_eq!(ring.style.outline_offset_val(), 1.0);
    }

    #[test]
    fn an_underline_is_a_child_along_the_bottom_edge() {
        let control = View::new().style(Style::new().size(40.0, 20.0));
        let view = focus_on_itself_with(
            control,
            FocusIndicatorStyle::Underline,
            2.0,
            Color::rgb(0, 122, 255),
            1.0,
            None,
            true,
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

    #[test]
    fn tab_focus_shows_underline_on_button_tabs_and_segmented_control() {
        use crate::theme::DefaultTheme;
        use crate::widgets::{button, segmented_control_static, tabs_static};

        let mut theme = DefaultTheme::new();
        theme.focus_ring.style = FocusIndicatorStyle::Underline;
        let underline_h = theme.focus_ring.width;
        let underline_color = theme.focus_ring.color;

        let count_visible_underlines = |tree: &ViewTree, state: &InteractionContext| -> usize {
            tree.generate_animated_quads(state)
                .into_iter()
                .filter(|q| {
                    (q.size[1] - underline_h).abs() < 0.01
                        && (q.style.background.r - underline_color.r).abs() < 0.01
                        && (q.style.background.g - underline_color.g).abs() < 0.01
                        && (q.style.background.b - underline_color.b).abs() < 0.01
                        && q.style.background.a > 0.1
                })
                .count()
        };

        let cases: [(&str, View, View); 3] = [
            (
                "Button",
                button("Save").theme(&theme).build(),
                button("Save").theme(&theme).build(),
            ),
            (
                "Tabs",
                tabs_static(&["One", "Two"], 0).theme(&theme).build(),
                tabs_static(&["One", "Two"], 0).theme(&theme).build(),
            ),
            (
                "SegmentedControl",
                segmented_control_static(&["Day", "Week"], Some(0))
                    .theme(&theme)
                    .build(),
                segmented_control_static(&["Day", "Week"], Some(0))
                    .theme(&theme)
                    .build(),
            ),
        ];

        for (name, idle_view, tab_view) in cases {
            let mut idle_tree = ViewTree::new(idle_view).expect("idle tree");
            idle_tree.compute_layout(400.0, 200.0).expect("idle layout");
            let idle_state = InteractionContext::new();
            assert_eq!(
                count_visible_underlines(&idle_tree, &idle_state),
                0,
                "{name}: underline must be hidden before Tab focus"
            );

            let (tab_tree, tab_state) = tabbed_into(tab_view);
            assert!(tab_state.is_focus_visible(), "{name}: Tab focused widget");
            assert_eq!(
                count_visible_underlines(&tab_tree, &tab_state),
                1,
                "{name}: live Tab focus must reveal the underline indicator"
            );
        }
    }
}
