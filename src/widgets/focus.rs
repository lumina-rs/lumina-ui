//! What the drawn part of a widget shows of its state: the focus indicator,
//! and the hover and press of the row around it.

use lumina::{Color, InteractionState, Position, Style, StyleOverride, View};

use crate::theme::{FocusIndicatorStyle, Theme, ThemeContext};

/// Applies the ambient theme's [`FocusRingTheme::keyboard_only`](crate::theme::FocusRingTheme::keyboard_only)
/// policy to `state`.
///
/// The engine clears `focus_visible` on pointer down so clicks do not show
/// keyboard focus rings by default. Themes that set `keyboard_only: false`
/// (such as High Contrast and Breeze) keep the focus indicator visible
/// regardless of how focus arrived.
pub fn sync_focus_visibility(state: &mut lumina::InteractionContext) {
    let theme = ThemeContext::current_theme_untracked();
    sync_focus_visibility_with_theme(state, &*theme);
}

/// Like [`sync_focus_visibility`], reading `keyboard_only` from `theme`.
pub(crate) fn sync_focus_visibility_with_theme(
    state: &mut lumina::InteractionContext,
    theme: &dyn Theme,
) {
    if !theme.focus_ring().keyboard_only && state.focused().is_some() {
        state.set_focus_visible(true);
    }
}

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
/// Lifted to `z_index(1.0)` so it paints above cached scroll-view children
/// (lists, tables, trees) whose offscreen blit otherwise wins at z = 0.
fn underline(width: f32, color: Color) -> Style {
    Style::new()
        .position(Position::Absolute)
        .left(0.0)
        .right(0.0)
        .bottom(0.0)
        .height(width)
        .background(color)
        .z_index(1.0)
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
                .filter(|q| q.size == [40.0, 2.0] && q.style.background.alpha() > 0.0)
                .map(|q| q.style.background.alpha())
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
                        && (q.style.background.linear_r() - underline_color.linear_r()).abs() < 0.01
                        && (q.style.background.linear_g() - underline_color.linear_g()).abs() < 0.01
                        && (q.style.background.linear_b() - underline_color.linear_b()).abs() < 0.01
                        && q.style.background.alpha() > 0.1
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

    #[test]
    fn keyboard_only_controls_pointer_focus_visibility() {
        use crate::theme::{BreezeTheme, FrostedTheme, HighContrastTheme};
        use crate::widgets::button;
        use crate::widgets::pointer_test_support::{center_of, laid_out};
        use lumina::{PointerEvent, PointerEventKind};

        let click_and_count_rings = |theme: &dyn Theme| -> (bool, usize) {
            let btn = button("Save").key("btn").theme(theme).build();
            let root = View::new()
                .style(Style::new().size(400.0, 200.0))
                .child(btn);
            let mut tree = laid_out(root, 400.0, 200.0);
            let (btn_id, _) = tree.view_by_key("btn").expect("button");
            let (cx, cy) = center_of(&tree, btn_id);

            let mut state = InteractionContext::new();
            state.init_animations_from_tree(&tree, Transition::default());
            tree.handle_pointer_event(
                &mut state,
                PointerEvent::new(cx, cy),
                PointerEventKind::Down,
            );
            tree.handle_pointer_event(&mut state, PointerEvent::new(cx, cy), PointerEventKind::Up);
            sync_focus_visibility_with_theme(&mut state, theme);
            state.settle_animations();

            let rings = tree
                .generate_animated_quads(&state)
                .into_iter()
                .filter(|q| q.style.is_outline_only())
                .count();
            (state.is_focus_visible(), rings)
        };

        // HighContrast & Breeze set keyboard_only = false: pointer click keeps focus ring visible.
        let hc = HighContrastTheme::new();
        assert_eq!(
            click_and_count_rings(&hc),
            (true, 1),
            "HighContrast (keyboard_only = false) must show focus ring on pointer click"
        );
        let breeze = BreezeTheme::new();
        assert_eq!(
            click_and_count_rings(&breeze),
            (true, 1),
            "Breeze (keyboard_only = false) must show focus ring on pointer click"
        );

        // Frosted sets keyboard_only = true: pointer click hides focus ring.
        let frosted = FrostedTheme::new();
        assert_eq!(
            click_and_count_rings(&frosted),
            (false, 0),
            "Frosted (keyboard_only = true) must not show focus ring on pointer click"
        );

        // Clicking empty background clears focus even when keyboard_only = false.
        let btn = button("Save").key("btn").theme(&hc).build();
        let root = View::new()
            .style(Style::new().size(400.0, 200.0))
            .child(btn);
        let mut tree = laid_out(root, 400.0, 200.0);
        let (btn_id, _) = tree.view_by_key("btn").expect("button");
        let (cx, cy) = center_of(&tree, btn_id);
        let mut state = InteractionContext::new();
        state.init_animations_from_tree(&tree, Transition::default());
        tree.handle_pointer_event(
            &mut state,
            PointerEvent::new(cx, cy),
            PointerEventKind::Down,
        );
        sync_focus_visibility_with_theme(&mut state, &hc);
        assert!(state.is_focus_visible());
        tree.handle_pointer_event(
            &mut state,
            PointerEvent::new(390.0, 190.0),
            PointerEventKind::Down,
        );
        sync_focus_visibility_with_theme(&mut state, &hc);
        assert!(state.focused().is_none());
        assert!(!state.is_focus_visible());
    }

    #[test]
    fn tab_focus_shows_underline_across_controls() {
        use crate::theme::{DefaultTheme, with_theme};
        use crate::widgets::{
            ColorSwatchState, Hsv, IconSource, ListItem, ListState, NumberInputState, TableColumn,
            TextFieldState, TreeNode, breadcrumb, button, checkbox, chip, color_picker,
            color_swatch, disclosure_group, icon_button, interactive_surface, list_view,
            menu_button, number_input, radio_group, segmented_control_static, select, slider,
            table, tabs_static, text_area, text_input, toast, toggle, tree_view, xy_pad,
        };
        use lumina::Signal;

        let mut theme = DefaultTheme::new();
        theme.focus_ring.style = FocusIndicatorStyle::Underline;
        let underline_h = theme.focus_ring.width;
        let underline_color = theme.focus_ring.color;

        let count_visible_underlines = |tree: &ViewTree, state: &InteractionContext| -> usize {
            tree.generate_animated_quads(state)
                .into_iter()
                .filter(|q| {
                    (q.size[1] - underline_h).abs() < 0.01
                        && (q.style.background.linear_r() - underline_color.linear_r()).abs() < 0.01
                        && (q.style.background.linear_g() - underline_color.linear_g()).abs() < 0.01
                        && (q.style.background.linear_b() - underline_color.linear_b()).abs() < 0.01
                        && q.style.background.alpha() > 0.1
                })
                .count()
        };

        let toggled = Signal::new(false);
        let radio_val = Signal::new(0usize);
        let slider_val = Signal::new(0.5f32);
        let text_state = TextFieldState::new("hello");
        let area_state = TextFieldState::new("hello");
        let num_state = NumberInputState::new(5.0);
        let sel_idx = Signal::new(Some(0usize));
        let sel_open = Signal::new(false);
        let disc_open = Signal::new(false);
        let swatch_state = ColorSwatchState::new(Color::rgb(0x33, 0x66, 0x99));
        let hsv = Signal::new(Hsv::new(180.0, 0.5, 0.5));
        let xy_x = Signal::new(0.5f32);
        let xy_y = Signal::new(0.5f32);
        let list_state = ListState::new();
        let list_items = vec![ListItem::new(0, "One"), ListItem::new(1, "Two")];
        let table_cols = vec![TableColumn::new("Name", 140.0)];
        let table_rows = vec![vec!["Alice".to_string()]];
        let tree_nodes = vec![TreeNode::leaf(0, "Leaf".to_string())];

        let theme_rc: std::rc::Rc<dyn Theme> = std::rc::Rc::new(theme.clone());
        let build_case = |name: &str| -> View {
            with_theme(theme_rc.clone(), || match name {
                "Button" => button("Save").build(),
                "Checkbox" => checkbox(false, "Check").build().on_click(|| {}),
                "Toggle" => toggle(&toggled, "Switch").build(),
                "Radio" => radio_group(&["A", "B"], &radio_val).build(),
                "Slider" => slider(&slider_val).build(),
                "TextInput" => text_input(&text_state).build(),
                "TextArea" => text_area(&area_state).build(),
                "NumberInput" => number_input(&num_state).build(),
                "Select" => select(&["A", "B"], &sel_idx, &sel_open).build(),
                "Tabs" => tabs_static(&["One", "Two"], 0).build(),
                "SegmentedControl" => segmented_control_static(&["Day", "Week"], Some(0)).build(),
                "DisclosureGroup" => {
                    disclosure_group("Details", &disc_open, || View::new().text("Body")).build()
                }
                "Breadcrumb" => breadcrumb(&["Home", "Leaf"]).build(),
                "IconButton" => icon_button(IconSource::glyph('X'), "Close").build(),
                "MenuButton" => menu_button(IconSource::glyph('M'), "Menu").build(),
                "ColorSwatch" => color_swatch(&swatch_state).build(),
                "ColorPicker" => color_picker(&hsv).build(),
                "XyPad" => xy_pad(&xy_x, &xy_y).build(),
                "InteractiveSurface" => interactive_surface(View::new().text("Card"))
                    .on_click(|| {})
                    .build(),
                "ListView" => {
                    list_view(&list_state, list_items.clone(), |s, _| View::new().text(*s))
                        .viewport_height(120.0)
                        .build()
                }
                "Table" => table(&table_cols, &table_rows, |r, c, _| View::new().text(&r[c]))
                    .key("focus-table")
                    .viewport_height(120.0)
                    .build(),
                "TreeView" => tree_view(&tree_nodes, |s, _, _| View::new().text(s)).build(),
                "TreeViewVirtualized" => tree_view(&tree_nodes, |s, _, _| View::new().text(s))
                    .key("focus-tree")
                    .viewport_height(120.0)
                    .build(),
                "Toast" => toast("Saved").action("Undo").build(),
                "Chip" => chip("Rust").on_click(|| {}).build(),
                _ => unreachable!(),
            })
        };

        let names = [
            "Button",
            "Checkbox",
            "Toggle",
            "Radio",
            "Slider",
            "TextInput",
            "TextArea",
            "NumberInput",
            "Select",
            "Tabs",
            "SegmentedControl",
            "DisclosureGroup",
            "Breadcrumb",
            "IconButton",
            "MenuButton",
            "ColorSwatch",
            "ColorPicker",
            "XyPad",
            "InteractiveSurface",
            "ListView",
            "Table",
            "TreeView",
            "TreeViewVirtualized",
            "Toast",
            "Chip",
        ];

        for name in names {
            let mut idle_tree = ViewTree::new(build_case(name)).expect("idle tree");
            idle_tree.compute_layout(400.0, 200.0).expect("idle layout");
            let idle_state = InteractionContext::new();
            assert_eq!(
                count_visible_underlines(&idle_tree, &idle_state),
                0,
                "{name}: underline must be hidden before Tab focus"
            );

            let (tab_tree, tab_state) = tabbed_into(build_case(name));
            assert!(tab_state.is_focus_visible(), "{name}: Tab focused widget");
            assert_eq!(
                count_visible_underlines(&tab_tree, &tab_state),
                1,
                "{name}: live Tab focus must reveal the underline indicator"
            );
        }
    }
}
