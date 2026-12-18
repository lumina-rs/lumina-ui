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
