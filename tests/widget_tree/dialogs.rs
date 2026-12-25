//! Dialogs and popovers (CPU tree, token, and keyboard focus tests): confirm,
//! danger, alert, input, dark theme contrast, and popover Tab traversal.

use lumina::layout::{Rect, ViewTree};
use lumina::{Color, Key, KeyEvent, Modifiers, Shadow, Signal, View, ViewId};
use lumina_ui::overlay::Popover;
use lumina_ui::theme::{ButtonOrder, ControlShape, ShadowLevel, Theme, ThemeContext};
use lumina_ui::widgets::button;

use crate::common::inspect::{
    assert_border, assert_no_border, bounds, children, contrast, labelled, srgb, style, text_color,
    text_run, text_view, theme,
};
use crate::common::{TreeTestHarness, scenes, tree_harness};

const DIALOG_WIDTH: u32 = 500;
const DIALOG_HEIGHT: u32 = 250;

/// How a dialog's button is filled.
#[derive(Clone, Copy)]
enum Kind {
    /// The quiet button, with no fill at rest: Cancel.
    Ghost,
    /// The button that confirms.
    Primary,
    /// The button that confirms something destructive.
    Danger,
}

/// The rect inside `id`'s border and padding.
fn inner(tree: &ViewTree, id: ViewId) -> Rect {
    let b = bounds(tree, id);
    let [pt, pr, pb, pl] = tree.get_computed_padding(id).expect("laid out");
    let [bt, br, bb, bl] = tree.get_computed_border(id).unwrap_or([0.0; 4]);
    let (top, right, bottom, left) = (pt + bt, pr + br, pb + bb, pl + bl);
    Rect::new(
        b.x + left,
        b.y + top,
        b.width - left - right,
        b.height - top - bottom,
    )
}

/// The right edge of `r`.
fn right(r: Rect) -> f32 {
    r.x + r.width
}

/// Asserts the dialog titled `title` is the panel `theme` describes, its
/// title and `message` inside its padding in the theme's colours. Returns
/// the panel.
#[track_caller]
fn assert_panel(tree: &ViewTree, theme: &dyn Theme, title: &str, message: &str) -> ViewId {
    let (colors, d) = (theme.colors(), theme.dialog());
    let density = theme.density().scale;
    let panel = labelled(tree, title);
    let s = style(tree, panel);
    assert_eq!(
        s.background,
        d.background.unwrap_or(colors.surface_elevated),
        "the panel's fill"
    );
    assert_eq!(
        bounds(tree, panel).width,
        d.width * density,
        "the panel's width"
    );
    assert_eq!(
        s.padding_px(),
        [d.padding * density; 4],
        "the panel's padding"
    );
    let radius = match theme.control_shape() {
        ControlShape::Rounded { radius } | ControlShape::Squircle { radius } => {
            radius.max(d.corner_radius)
        }
        ControlShape::Pill => d.corner_radius,
        ControlShape::Sharp => 0.0,
        other => unreachable!("unhandled control shape {other:?}"),
    };
    assert_eq!(s.corner_radii_px(), [radius; 4], "the panel's radius");
    let shadow: Vec<Shadow> = (d.shadow > 0.0)
        .then(|| Shadow {
            offset: [0.0, d.shadow / 4.0],
            blur: d.shadow,
            spread: 0.0,
            color: theme.shadow_preset(ShadowLevel::Xl).color,
            inset: false,
        })
        .into_iter()
        .collect();
    assert_eq!(s.box_shadows(), shadow.as_slice(), "the panel's shadow");
    if d.border_width > 0.0 {
        let border = d.border_color.unwrap_or(colors.border);
        assert_border(tree, panel, d.border_width, border, "the panel");
    } else {
        assert_no_border(tree, panel, "the panel");
    }

    let room = inner(tree, panel);
    for (text, color, what) in [
        (title, d.title_color.unwrap_or(colors.text), "the title"),
        (
            message,
            d.body_color.unwrap_or(colors.text_secondary),
            "the message",
        ),
    ] {
        assert_eq!(text_color(tree, text), color, "{what}'s colour");
        let t = bounds(tree, text_view(tree, text));
        assert!(
            t.x >= room.x && right(t) <= right(room),
            "{what} lies inside the panel's padding"
        );
    }
    panel
}

/// Asserts the panel's last child is its row of `buttons` (label, kind) in
/// the order `theme`'s platform puts them, the trailing one against the
/// panel's padding, the theme's gap apart, each filled and labelled as its
/// kind is in `theme`.
#[track_caller]
fn assert_buttons(tree: &ViewTree, theme: &dyn Theme, panel: ViewId, buttons: &[(&str, Kind)]) {
    let (colors, b) = (theme.colors(), theme.button());
    assert_eq!(
        theme.button_order(),
        ButtonOrder::ConfirmTrailing,
        "these scenes' themes put the confirming button last"
    );
    let row = *children(tree, panel).last().expect("the panel has content");
    let ids: Vec<ViewId> = buttons
        .iter()
        .map(|&(label, _)| text_view(tree, label))
        .collect();
    assert_eq!(children(tree, row), ids, "the buttons, in order");
    let last = bounds(tree, *ids.last().expect("a dialog has a button"));
    assert_eq!(
        right(last),
        right(inner(tree, panel)),
        "the last button ends at the panel's padding"
    );
    let gap = theme.dialog().button_gap * theme.density().scale;
    for pair in ids.windows(2) {
        let (before, after) = (bounds(tree, pair[0]), bounds(tree, pair[1]));
        assert_eq!(after.x - right(before), gap, "the gap between buttons");
    }
    let on_accent = b.primary_text.unwrap_or(Color::WHITE);
    for (&(label, kind), &id) in buttons.iter().zip(&ids) {
        let (fill, text) = match kind {
            Kind::Ghost => (Color::TRANSPARENT, colors.text),
            Kind::Primary => (b.primary_background.unwrap_or(colors.primary), on_accent),
            Kind::Danger => (b.danger_background.unwrap_or(colors.error), on_accent),
        };
        assert_eq!(style(tree, id).background, fill, "{label}'s fill");
        assert_eq!(text_color(tree, label), text, "{label}'s text");
    }
}

/// The number of lines `text` was laid out on.
fn lines(tree: &ViewTree, text: &str) -> f32 {
    let run = text_run(tree, text);
    (run.height / run.line_height).round()
}

/// The default confirm dialog: Cancel quiet and Confirm primary, at the
/// trailing edge.
#[test]
fn dialog_confirm() {
    let mut harness = tree_harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::dialog_confirm())
        .expect("layout");
    let theme = theme();
    let panel = assert_panel(
        &tree,
        &*theme,
        "Confirm Action",
        "Are you sure you want to proceed with this action?",
    );
    assert_buttons(
        &tree,
        &*theme,
        panel,
        &[("Cancel", Kind::Ghost), ("Confirm", Kind::Primary)],
    );
}

/// `.danger(true)` confirms in the danger fill, and a long message wraps
/// inside the panel.
#[test]
fn dialog_confirm_danger() {
    let mut harness = tree_harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::dialog_confirm_danger())
        .expect("layout");
    let theme = theme();
    let message = "This action cannot be undone. All data will be permanently removed.";
    let panel = assert_panel(&tree, &*theme, "Delete Item", message);
    assert_buttons(
        &tree,
        &*theme,
        panel,
        &[("Cancel", Kind::Ghost), ("Delete", Kind::Danger)],
    );
    assert_eq!(lines(&tree, message), 2.0, "the message wraps");
}

/// An alert has one button, OK, at the trailing edge.
#[test]
fn dialog_alert() {
    let mut harness = tree_harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::dialog_alert())
        .expect("layout");
    let theme = theme();
    let panel = assert_panel(
        &tree,
        &*theme,
        "Success",
        "Your changes have been saved successfully.",
    );
    assert_buttons(&tree, &*theme, panel, &[("OK", Kind::Primary)]);
}

/// An input dialog puts its field, holding the state's text, across the
/// panel between the prompt and the buttons.
#[test]
fn dialog_input() {
    let mut harness = tree_harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::dialog_input())
        .expect("layout");
    let tree = &tree;
    let theme = theme();
    let prompt = "Enter the new filename:";
    let panel = assert_panel(tree, &*theme, "Rename File", prompt);
    assert_buttons(
        tree,
        &*theme,
        panel,
        &[("Cancel", Kind::Ghost), ("Rename", Kind::Primary)],
    );
    let parts = children(tree, panel);
    let (field, actions) = (parts[2], parts[3]);
    let (f, room) = (bounds(tree, field), inner(tree, panel));
    assert_eq!(
        (f.x, f.width),
        (room.x, room.width),
        "the field spans the panel"
    );
    let above = bounds(tree, text_view(tree, prompt));
    assert!(
        above.y + above.height <= f.y && f.y + f.height <= bounds(tree, actions).y,
        "the field sits between the prompt and the buttons"
    );
    let typed = text_view(tree, "untitled.rs");
    let t = bounds(tree, typed);
    assert!(
        t.x >= f.x && right(t) <= right(f) && t.y >= f.y && t.y + t.height <= f.y + f.height,
        "the field shows its text"
    );
}

/// Given the dark theme in a light app, the whole dialog wears it: the
/// panel, its text and both buttons, so Cancel reads on the dark panel.
#[test]
fn dialog_dark() {
    let mut harness = tree_harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let tree = harness.view_to_tree(scenes::dialog_dark()).expect("layout");
    let tree = &tree;
    assert!(
        theme().colors().background.luminance() > 0.5,
        "the app is light"
    );
    let dark = ThemeContext::current_dark();
    let panel = assert_panel(
        tree,
        &*dark,
        "Dark Dialog",
        "This dialog uses the Obsidian (dark) theme.",
    );
    assert_buttons(
        tree,
        &*dark,
        panel,
        &[("Cancel", Kind::Ghost), ("Accept", Kind::Primary)],
    );
    let fill = srgb(
        dark.dialog()
            .background
            .unwrap_or(dark.colors().surface_elevated),
    );
    let ratio = contrast(srgb(text_color(tree, "Cancel")), fill);
    assert!(ratio >= 4.5, "Cancel reads at {ratio:.2}:1 on the panel");
}

// =============================================================================
// Keyboard
// =============================================================================

/// Presses Tab `presses` times in `tree`, as a keyboard does, and returns
/// the key of the view each press lands on.
fn tab_lap(harness: &mut TreeTestHarness, tree: &mut ViewTree, presses: usize) -> Vec<String> {
    let state = harness.interaction_state_mut();
    (0..presses)
        .map(|_| {
            tree.handle_key_event(state, KeyEvent::down(Key::Tab, Modifiers::default()));
            state.focused().expect("Tab focuses a view").to_owned()
        })
        .collect()
}

/// An open popover keyed `colour`, between a button before its trigger and
/// one after.
fn page_with_popover(open: &Signal<bool>, trap_focus: bool) -> View {
    View::new()
        .child(button("Before").key("before").build())
        .child(
            // The popover keys its trigger, the view that registers it.
            Popover::new(open)
                .key("colour")
                .trigger(button("Colour").build())
                .content(|| {
                    View::new()
                        .child(button("Red").key("red").build())
                        .child(button("Blue").key("blue").build())
                })
                .trap_focus(trap_focus)
                .build(),
        )
        .child(button("After").key("after").build())
}

/// A popover that does not trap focus is part of the page: Tab goes from
/// its trigger through its controls and on to what follows the trigger.
#[test]
fn tab_passes_through_an_open_popover_after_its_trigger() {
    let mut harness = tree_harness(480, 360);
    let open = Signal::new(true);
    let mut tree = harness
        .view_to_tree(page_with_popover(&open, false))
        .expect("tree");

    assert_eq!(
        tab_lap(&mut harness, &mut tree, 6),
        ["before", "colour", "red", "blue", "after", "before"]
    );
}

/// A popover that traps focus keeps Tab among its own controls.
#[test]
fn tab_stays_in_a_popover_that_traps_focus() {
    let mut harness = tree_harness(480, 360);
    let open = Signal::new(true);
    let mut tree = harness
        .view_to_tree(page_with_popover(&open, true))
        .expect("tree");

    assert_eq!(tab_lap(&mut harness, &mut tree, 3), ["red", "blue", "red"]);
}

#[test]
fn popover_in_split_view_clamps_to_viewport_captures_clicks_and_dismisses_on_escape() {
    use lumina::{PointerEvent, PointerEventKind};
    use lumina_ui::widgets::{ScrollController, scroll_view, split_view};
    use std::cell::Cell;
    use std::rc::Rc;

    let open = Signal::new(true);
    let ratio = Signal::new(0.5_f32);
    let scroll = ScrollController::new(220.0, 600.0);
    let popover_clicks = Rc::new(Cell::new(0u32));
    let right_pane_clicks = Rc::new(Cell::new(0u32));

    let left_content = scroll_view(
        View::new()
            .style(lumina::Style::new().column().width_percent(100.0))
            .child(
                Popover::new(&open)
                    .key("split-pop-trigger")
                    .trigger(button("Shortcuts").key("pop-btn").build())
                    .content({
                        let popover_clicks = Rc::clone(&popover_clicks);
                        move || {
                            button("Inside Popover")
                                .key("inside-pop-btn")
                                .build()
                                .with_style(|s| s.min_width(180.0))
                                .on_click({
                                    let popover_clicks = Rc::clone(&popover_clicks);
                                    move || popover_clicks.set(popover_clicks.get() + 1)
                                })
                        }
                    })
                    .build(),
            ),
    )
    .controller(&scroll)
    .build();

    let right_pane = button("Right Pane")
        .key("right-pane-btn")
        .build()
        .on_click({
            let right_pane_clicks = Rc::clone(&right_pane_clicks);
            move || right_pane_clicks.set(right_pane_clicks.get() + 1)
        });

    let root = split_view(left_content, right_pane)
        .ratio(&ratio)
        .divider_width(1.0)
        .build();

    // Narrow viewport (260x220) forces clamping while SplitView has Overflow::Hidden
    // panes and a z_index(1.0) divider.
    let mut harness = tree_harness(260, 220);
    let mut tree = harness.view_to_tree(root).expect("split + popover layout");

    let layer = tree
        .overlays()
        .next()
        .expect("popover overlay layer should be present");
    let offset = layer
        .tree
        .transform()
        .map(|t| t.offset)
        .unwrap_or((0.0, 0.0));
    let ob = layer.tree.cached_bounds().expect("overlay bounds");
    assert!(
        offset.0 >= 0.0 && offset.1 >= 0.0,
        "clamped origin: {offset:?}"
    );
    assert!(
        offset.0 + ob.width <= 260.0 + 0.5 && offset.1 + ob.height <= 220.0 + 0.5,
        "popover ({offset:?}, {ob:?}) must stay within narrow viewport 260x220"
    );

    // Click inside the overlay's button and confirm it routes to the popover,
    // not to the SplitView divider or right pane underneath.
    let inside_id = layer
        .tree
        .find_view_by_key("inside-pop-btn")
        .expect("inside-pop-btn");
    let inside_bounds = layer.tree.get_bounds(inside_id).expect("inside bounds");
    let click_x = offset.0 + inside_bounds.x + inside_bounds.width * 0.5;
    let click_y = offset.1 + inside_bounds.y + inside_bounds.height * 0.5;

    let state = harness.interaction_state_mut();
    tree.handle_pointer_event(
        state,
        PointerEvent::new(click_x, click_y),
        PointerEventKind::Down,
    );
    tree.handle_pointer_event(
        state,
        PointerEvent::new(click_x, click_y),
        PointerEventKind::Up,
    );
    assert_eq!(
        popover_clicks.get(),
        1,
        "popover button should receive click"
    );
    assert_eq!(
        right_pane_clicks.get(),
        0,
        "underlying split pane must not receive click"
    );

    // Pressing Escape dismisses the popover and consumes the key.
    let escape_consumed =
        tree.handle_key_event(state, KeyEvent::down(Key::Escape, Modifiers::default()));
    assert!(
        escape_consumed,
        "Escape must be consumed when dismissing popover"
    );
    assert!(
        !open.get(),
        "popover visibility signal must flip false on Escape"
    );
}

#[cfg(feature = "example-scenes")]
#[test]
fn glass_workshop_shortcuts_popover_escape_and_size_fields() {
    use lumina::{ColorScheme, PointerEvent, PointerEventKind};
    use lumina_ui::example_scenes::glass_workshop::{self, ElementId, WorkshopState};

    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let ws = WorkshopState::default_scene();
    ws.selected.set(Some(ElementId(3)));

    let mut harness = tree_harness(1100, 720);
    let mut tree = harness
        .view_to_tree(glass_workshop::scene(&ws))
        .expect("glass workshop layout");

    // (c) Size W (240.0) & H (200.0) number inputs render full decimal text without clipping `.0`.
    for expected in ["240.0", "200.0"] {
        let run = text_run(&tree, expected);
        let value_box = bounds(&tree, run.view_id);
        let field_id = tree.find_parent(run.view_id).expect("number input parent");
        let field_bounds = bounds(&tree, field_id);
        assert!(
            run.x >= value_box.x - 0.5 && run.x + run.width <= value_box.x + value_box.width + 0.5,
            "Size field `{expected}` text (x={}, w={}) must fit inside value box ({value_box:?}) without clipping `.0`",
            run.x,
            run.width
        );
        if let Some(clip) = run.clip_bounds {
            assert!(
                clip[0] + clip[2] >= run.x + run.width - 0.5,
                "Size field `{expected}` clip ({clip:?}) must not truncate text (x={}, w={})",
                run.x,
                run.width
            );
        }
        assert!(
            value_box.x + value_box.width <= field_bounds.x + field_bounds.width + 0.5,
            "Size field `{expected}` value box ({value_box:?}) must fit inside NumberInput ({field_bounds:?})"
        );
    }

    // (a) `? Shortcuts` trigger, Backdrop "Checkerboard" label, and opened popover stay unclipped inside the 1100x720 viewport.
    let backdrop_text = text_run(&tree, "Checkerboard");
    let backdrop_box = bounds(&tree, backdrop_text.view_id);
    assert!(
        backdrop_text.x >= backdrop_box.x - 0.5
            && backdrop_text.x + backdrop_text.width <= backdrop_box.x + backdrop_box.width + 0.5,
        "`Checkerboard` label (x={}, w={}) must fit inside Backdrop select ({backdrop_box:?})",
        backdrop_text.x,
        backdrop_text.width
    );
    if let Some(clip) = backdrop_text.clip_bounds {
        assert!(
            clip[0] + clip[2] >= backdrop_text.x + backdrop_text.width - 1.5,
            "`Checkerboard` clip ({clip:?}) must not truncate label (x={}, w={})",
            backdrop_text.x,
            backdrop_text.width
        );
    }

    let trigger_text = text_run(&tree, "? Shortcuts");
    let trigger_id = trigger_text.view_id;
    let trigger_bounds = bounds(&tree, trigger_id);
    let chrome_id = tree.find_parent(trigger_id).expect("canvas chrome row");
    let chrome_bounds = bounds(&tree, chrome_id);
    assert!(
        trigger_bounds.x >= chrome_bounds.x - 0.5
            && trigger_bounds.y >= chrome_bounds.y - 0.5
            && trigger_bounds.x + trigger_bounds.width
                <= chrome_bounds.x + chrome_bounds.width + 0.5
            && trigger_bounds.y + trigger_bounds.height
                <= chrome_bounds.y + chrome_bounds.height + 0.5,
        "`? Shortcuts` trigger ({trigger_bounds:?}) must fit inside canvas chrome row ({chrome_bounds:?}) without clipping at the SplitView edge"
    );
    assert!(
        trigger_text.x >= trigger_bounds.x - 0.5
            && trigger_text.x + trigger_text.width <= trigger_bounds.x + trigger_bounds.width + 0.5,
        "`? Shortcuts` label (x={}, w={}) must fit inside trigger button ({trigger_bounds:?})",
        trigger_text.x,
        trigger_text.width
    );
    if let Some(clip) = trigger_text.clip_bounds {
        assert!(
            clip[0] + clip[2] >= trigger_text.x + trigger_text.width - 1.5,
            "`? Shortcuts` label clip ({clip:?}) must not truncate trigger text (x={}, w={})",
            trigger_text.x,
            trigger_text.width
        );
    }

    let click_x = trigger_bounds.x + trigger_bounds.width * 0.5;
    let click_y = trigger_bounds.y + trigger_bounds.height * 0.5;
    {
        let state = harness.interaction_state_mut();
        tree.handle_pointer_event(
            state,
            PointerEvent::new(click_x, click_y),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            state,
            PointerEvent::new(click_x, click_y),
            PointerEventKind::Up,
        );
    }
    assert!(
        ws.shortcuts_open.get(),
        "clicking `? Shortcuts` must open the shortcuts popover"
    );

    harness
        .set_root(&mut tree, glass_workshop::scene(&ws))
        .expect("rebuild with open shortcuts popover");
    harness
        .layout(&mut tree)
        .expect("layout with open shortcuts popover");

    let layer = tree
        .overlays()
        .next()
        .expect("shortcuts popover overlay must be mounted");
    let offset = layer
        .tree
        .transform()
        .map(|t| t.offset)
        .unwrap_or((0.0, 0.0));
    let ob = layer
        .tree
        .cached_bounds()
        .expect("shortcuts popover bounds");
    assert!(
        ob.width > 0.0 && ob.height > 0.0,
        "shortcuts popover must have non-zero size: {ob:?}"
    );
    assert!(
        offset.0 >= 0.0
            && offset.1 >= 0.0
            && offset.0 + ob.width <= 1100.0 + 0.5
            && offset.1 + ob.height <= 720.0 + 0.5,
        "shortcuts popover ({offset:?}, {ob:?}) must stay unclipped within 1100x720 viewport"
    );

    // (b) Pressing Escape closes the open popover WITHOUT clearing canvas element selection.
    let escape_consumed = tree.handle_key_event(
        harness.interaction_state_mut(),
        KeyEvent::down(Key::Escape, Modifiers::default()),
    );
    assert!(
        escape_consumed,
        "Escape must be consumed by the open shortcuts popover"
    );
    assert!(
        !ws.shortcuts_open.get(),
        "Escape must close the open shortcuts popover"
    );
    assert_eq!(
        ws.selected.get(),
        Some(ElementId(3)),
        "Escape closing the popover must preserve canvas element selection"
    );
}

#[test]
fn select_inside_modal_dialog_stacks_above_and_captures_clicks() {
    use lumina::{PointerEvent, PointerEventKind};
    use lumina_ui::overlay::{Modal, ModalBackdrop};
    use lumina_ui::theme::{FrostedTheme, ThemeContext};
    use lumina_ui::widgets::{SelectState, dialog_shell, scroll_view, select_with_state, toggle};
    use lumina_ui::{ScrollState, vstack};

    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));

    let modal_open = Signal::new(true);
    let scheme_state = SelectState::new(Some(0));
    let bg_state = SelectState::new(Some(0));
    let accent_enabled = Signal::new(false);
    let scroll = Signal::new(ScrollState::new());

    let build_ui = {
        let modal_open = modal_open.clone();
        let scheme_state = scheme_state.clone();
        let bg_state = bg_state.clone();
        let accent_enabled = accent_enabled.clone();
        let scroll = scroll.clone();
        move || {
            let scheme_state = scheme_state.clone();
            let bg_state = bg_state.clone();
            let accent_enabled = accent_enabled.clone();
            let scroll = scroll.clone();
            Modal::new(&modal_open)
                .key("preferences-modal")
                .dismiss_on_outside(false)
                .backdrop(ModalBackdrop::Blur {
                    radius: 4.0,
                    tint: Some(Color::BLACK.with_alpha(0.45)),
                })
                .content(move || {
                    let body = vstack([
                        select_with_state(
                            &["System", "Light", "Dark", "True Black", "High Contrast"],
                            &scheme_state,
                        )
                        .build(),
                        toggle(&accent_enabled, "Custom accent color").build(),
                        select_with_state(&["Theme Default", "System Window", "Custom"], &bg_state)
                            .build(),
                    ])
                    .gap(lumina_ui::theme::Space::Md)
                    .padding(lumina_ui::theme::Space::Md)
                    .build();
                    dialog_shell("Preferences", scroll_view(body).scroll(&scroll).build())
                        .size(600.0, 460.0)
                        .cancel_label("Cancel")
                        .confirm_label("Save")
                        .build()
                })
                .build()
        }
    };

    let mut harness = tree_harness(1000, 760);
    let mut tree = harness.view_to_tree(build_ui()).expect("initial modal");
    assert_eq!(tree.overlays().count(), 1);

    // Click the first Select ("System") inside the modal to open its menu.
    let modal_layer = tree.overlays().next().expect("modal overlay");
    let modal_offset = modal_layer
        .tree
        .transform()
        .map(|t| t.offset)
        .unwrap_or((0.0, 0.0));
    let trigger_run = text_run(&modal_layer.tree, "System");
    let trigger_rect = bounds(&modal_layer.tree, trigger_run.view_id);
    let tx = modal_offset.0 + trigger_rect.x + trigger_rect.width * 0.5;
    let ty = modal_offset.1 + trigger_rect.y + trigger_rect.height * 0.5;

    {
        let st = harness.interaction_state_mut();
        tree.handle_pointer_event(st, PointerEvent::new(tx, ty), PointerEventKind::Down);
        tree.handle_pointer_event(st, PointerEvent::new(tx, ty), PointerEventKind::Up);
    }
    assert!(
        scheme_state.is_open(),
        "clicking Select inside Dialog must open its dropdown"
    );

    harness
        .set_root(&mut tree, build_ui())
        .expect("rebuild with open dropdown");
    harness
        .layout(&mut tree)
        .expect("layout with open dropdown");

    let layers: Vec<_> = tree.overlays().collect();
    assert_eq!(layers.len(), 2, "expected modal + dropdown overlay");
    assert_eq!(layers[0].key, "preferences-modal");
    assert_eq!(layers[1].parent.as_deref(), Some("preferences-modal"));
    assert!(
        layers[1].z_index >= layers[0].z_index,
        "dropdown z_index ({}) must be >= modal z_index ({})",
        layers[1].z_index,
        layers[0].z_index
    );

    // Click the "Dark" item in the dropdown menu (which sits directly over
    // "Custom accent color" / "Theme Default" in the Dialog below).
    let menu_layer = &layers[1];
    let menu_offset = menu_layer
        .tree
        .transform()
        .map(|t| t.offset)
        .unwrap_or((0.0, 0.0));
    let dark_run = text_run(&menu_layer.tree, "Dark");
    let dark_bounds = bounds(&menu_layer.tree, dark_run.view_id);
    let dx = menu_offset.0 + dark_bounds.x + dark_bounds.width * 0.5;
    let dy = menu_offset.1 + dark_bounds.y + dark_bounds.height * 0.5;

    {
        let st = harness.interaction_state_mut();
        tree.handle_pointer_event(st, PointerEvent::new(dx, dy), PointerEventKind::Down);
        tree.handle_pointer_event(st, PointerEvent::new(dx, dy), PointerEventKind::Up);
    }
    assert_eq!(
        scheme_state.get(),
        Some(2),
        "clicking MenuItem inside Dialog must select item (not click through to Dialog)"
    );
    assert!(
        !accent_enabled.get(),
        "clicking MenuItem must NOT toggle Custom accent color underneath"
    );
}

#[test]
fn dialog_shell_clamps_wide_widths_inside_narrow_viewport() {
    use lumina_ui::overlay::Modal;
    use lumina_ui::theme::{DefaultTheme, FrostedTheme, ThemeContext};
    use lumina_ui::widgets::dialog_shell;
    use lumina_ui::{label, vstack};

    for (theme_name, ctx) in [
        (
            "DefaultTheme",
            ThemeContext::new(DefaultTheme::new(), DefaultTheme::new()),
        ),
        (
            "FrostedTheme",
            ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()),
        ),
    ] {
        ThemeContext::set_current(ctx);

        for requested_w in [780.0_f32, 820.0_f32] {
            let visible = Signal::new(true);
            let modal = Modal::new(&visible)
                .key(format!("wide-dlg-{requested_w}"))
                .content(move || {
                    dialog_shell(
                        "Accessibility Audit Report",
                        vstack([label("Wide table summary row").build()])
                            .padding(lumina_ui::theme::Space::Md)
                            .build(),
                    )
                    .width(requested_w)
                    .cancel_label("Close")
                    .confirm_label("Export")
                    .build()
                })
                .build();

            let mut harness = tree_harness(720, 600);
            let tree = harness
                .view_to_tree(modal)
                .expect("wide dialog modal layout");
            let layer = tree.overlays().next().expect("modal layer");
            let dlg = labelled(&layer.tree, "Accessibility Audit Report");
            let db = bounds(&layer.tree, dlg);
            let offset = layer
                .tree
                .transform()
                .map(|t| t.offset)
                .unwrap_or((0.0, 0.0));

            assert!(
                db.width < requested_w && db.width <= 720.0 * 0.94 + 0.5,
                "{theme_name}: {requested_w}px DialogShell must clamp inside 720px viewport, got width={}",
                db.width
            );
            assert!(
                offset.0 >= 0.0 && offset.0 + db.width <= 720.0 + 0.5,
                "{theme_name}: clamped DialogShell ({offset:?}, {db:?}) must stay within 720px viewport"
            );

            let footer = layer
                .tree
                .find_view_by_key("dialog-shell-footer")
                .expect("footer");
            let fb = bounds(&layer.tree, footer);
            assert!(
                fb.x + fb.width <= db.x + db.width + 0.5,
                "{theme_name}: DialogShell footer ({fb:?}) must fit inside clamped dialog ({db:?})"
            );
        }
    }
}

#[test]
fn select_inside_raised_floating_dialog_inherits_z_and_stacks_above() {
    use lumina::{PointerEvent, PointerEventKind};
    use lumina_ui::overlay::Floating;
    use lumina_ui::vstack;
    use lumina_ui::widgets::{SelectState, dialog_shell, select_with_state};

    let open = Signal::new(true);
    let sel = SelectState::new(Some(0));

    let build_ui = {
        let open = open.clone();
        let sel = sel.clone();
        move || {
            let sel = sel.clone();
            Floating::new(&open)
                .key("raised-floating-dialog")
                .z_index(50)
                .content(move || {
                    dialog_shell(
                        "Floating Inspector",
                        vstack([select_with_state(&["Alpha", "Beta", "Gamma"], &sel).build()])
                            .padding(lumina_ui::theme::Space::Md)
                            .build(),
                    )
                    .width(360.0)
                    .cancel_label("Close")
                    .build()
                })
                .build()
        }
    };

    let mut harness = tree_harness(900, 640);
    let mut tree = harness.view_to_tree(build_ui()).expect("floating layout");

    let parent_layer = tree.overlays().next().expect("floating dialog layer");
    let p_off = parent_layer
        .tree
        .transform()
        .map(|t| t.offset)
        .unwrap_or((0.0, 0.0));
    let trigger_run = text_run(&parent_layer.tree, "Alpha");
    let trigger_rect = bounds(&parent_layer.tree, trigger_run.view_id);
    let tx = p_off.0 + trigger_rect.x + trigger_rect.width * 0.5;
    let ty = p_off.1 + trigger_rect.y + trigger_rect.height * 0.5;

    {
        let st = harness.interaction_state_mut();
        tree.handle_pointer_event(st, PointerEvent::new(tx, ty), PointerEventKind::Down);
        tree.handle_pointer_event(st, PointerEvent::new(tx, ty), PointerEventKind::Up);
    }
    assert!(sel.is_open());

    harness
        .set_root(&mut tree, build_ui())
        .expect("rebuild with open dropdown");
    harness
        .layout(&mut tree)
        .expect("layout with open dropdown");

    let layers: Vec<_> = tree.overlays().collect();
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].key, "raised-floating-dialog");
    assert_eq!(layers[0].z_index, 50);
    assert_eq!(layers[1].parent.as_deref(), Some("raised-floating-dialog"));
    assert!(
        layers[1].z_index >= 50,
        "child Select dropdown inside z=50 Floating dialog must inherit z >= 50, got {}",
        layers[1].z_index
    );

    let menu_off = layers[1]
        .tree
        .transform()
        .map(|t| t.offset)
        .unwrap_or((0.0, 0.0));
    let gamma_run = text_run(&layers[1].tree, "Gamma");
    let gamma_rect = bounds(&layers[1].tree, gamma_run.view_id);
    let gx = menu_off.0 + gamma_rect.x + gamma_rect.width * 0.5;
    let gy = menu_off.1 + gamma_rect.y + gamma_rect.height * 0.5;
    {
        let st = harness.interaction_state_mut();
        tree.handle_pointer_event(st, PointerEvent::new(gx, gy), PointerEventKind::Down);
        tree.handle_pointer_event(st, PointerEvent::new(gx, gy), PointerEventKind::Up);
    }
    assert_eq!(sel.get(), Some(2));
}
