//! Dialogs: confirm, danger, alert and input, with title icons, and one
//! given the dark theme in a light app.
//!
//! A dialog is a panel of the theme's width holding a title, a message, an
//! optional field and a row of buttons ordered as the theme's platform
//! orders them. The laid-out tree states all of it; pixels confirm the
//! title icons drew and the dark dialog reads on its page.

use lumina::layout::{Rect, ViewTree};
use lumina::{Color, Shadow, ViewId};
use lumina_ui::theme::{ButtonOrder, ControlShape, Theme, ThemeContext};
use lumina_ui::widgets::IconSource;

use crate::common::inspect::{
    assert_border, assert_no_border, assert_reads, bounds, children, contrast, icon_svg, labelled,
    over, page, srgb, style, svg_of, text_color, text_run, text_view, theme,
};
use crate::common::{Rendered, harness, scenes};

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

/// The rect inside `id`'s padding.
fn inner(tree: &ViewTree, id: ViewId) -> Rect {
    let b = bounds(tree, id);
    let [top, right, bottom, left] = tree.get_computed_padding(id).expect("laid out");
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
    };
    assert_eq!(s.corner_radii_px(), [radius; 4], "the panel's radius");
    let shadow: Vec<Shadow> = (d.shadow > 0.0)
        .then(|| Shadow {
            offset: [0.0, d.shadow / 4.0],
            blur: d.shadow,
            spread: 0.0,
            color: Color::BLACK.with_alpha(0.15),
            inset: false,
        })
        .into_iter()
        .collect();
    assert_eq!(s.box_shadows, shadow, "the panel's shadow");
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
    let mut harness = harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let scene = harness
        .render("dialog_confirm", scenes::dialog_confirm())
        .expect("render");
    let theme = theme();
    let panel = assert_panel(
        &scene.tree,
        &*theme,
        "Confirm Action",
        "Are you sure you want to proceed with this action?",
    );
    assert_buttons(
        &scene.tree,
        &*theme,
        panel,
        &[("Cancel", Kind::Ghost), ("Confirm", Kind::Primary)],
    );
}

/// `.danger(true)` confirms in the danger fill, and a long message wraps
/// inside the panel.
#[test]
fn dialog_confirm_danger() {
    let mut harness = harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let scene = harness
        .render("dialog_confirm_danger", scenes::dialog_confirm_danger())
        .expect("render");
    let theme = theme();
    let message = "This action cannot be undone. All data will be permanently removed.";
    let panel = assert_panel(&scene.tree, &*theme, "Delete Item", message);
    assert_buttons(
        &scene.tree,
        &*theme,
        panel,
        &[("Cancel", Kind::Ghost), ("Delete", Kind::Danger)],
    );
    assert_eq!(lines(&scene.tree, message), 2.0, "the message wraps");
}

/// An alert has one button, OK, at the trailing edge.
#[test]
fn dialog_alert() {
    let mut harness = harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let scene = harness
        .render("dialog_alert", scenes::dialog_alert())
        .expect("render");
    let theme = theme();
    let panel = assert_panel(
        &scene.tree,
        &*theme,
        "Success",
        "Your changes have been saved successfully.",
    );
    assert_buttons(&scene.tree, &*theme, panel, &[("OK", Kind::Primary)]);
}

/// An input dialog puts its field, holding the state's text, across the
/// panel between the prompt and the buttons.
#[test]
fn dialog_input() {
    let mut harness = harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let scene = harness
        .render("dialog_input", scenes::dialog_input())
        .expect("render");
    let tree = &scene.tree;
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

/// Asserts the title of `panel` leads with `source`'s icon at one and a half
/// times the title's size, centred on the title's line, in the title's
/// colour, and that the icon drew: some of its pixels reach the colour and
/// most do not, which neither an empty nor a solid square does.
#[track_caller]
fn assert_title_icon(scene: &Rendered, theme: &dyn Theme, title: &str, source: IconSource) {
    let tree = &scene.tree;
    let (colors, d) = (theme.colors(), theme.dialog());
    let tint = d.title_color.unwrap_or(colors.text);
    let words = text_view(tree, title);
    let row = children(tree, labelled(tree, title))[0];
    let glyph = children(tree, row)[0];
    assert_eq!(children(tree, row)[1], words, "the icon leads the title");
    assert!(svg_of(tree, glyph) == icon_svg(source), "{title}'s icon");
    let size = theme.text_style(d.title_text).size * 1.5;
    let (g, w) = (bounds(tree, glyph), bounds(tree, words));
    assert_eq!((g.width, g.height), (size, size), "{title}'s icon size");
    assert!(
        ((g.y + g.height / 2.0) - (w.y + w.height / 2.0)).abs() <= 0.5,
        "{title}'s icon is centred on the title"
    );
    assert_eq!(style(tree, glyph).background, tint, "{title}'s icon colour");

    let (ink, ground) = (
        srgb(tint),
        over(d.background.unwrap_or(colors.surface_elevated), page()),
    );
    let (mut inked, mut total) = (0, 0);
    for y in g.y as u32..(g.y + g.height) as u32 {
        for x in g.x as u32..(g.x + g.width) as u32 {
            let p = scene.pixel(x, y);
            let reached = (0..3)
                .filter(|&c| (ink[c] - ground[c]).abs() > 8.0)
                .map(|c| (f32::from(p[c]) - ground[c]) / (ink[c] - ground[c]))
                .fold(f32::MAX, f32::min);
            total += 1;
            inked += usize::from(reached >= 0.5);
        }
    }
    let share = inked as f32 / total as f32;
    assert!(
        (0.05..=0.7).contains(&share),
        "{title}'s icon inks {:.0}% of its square",
        share * 100.0
    );
}

/// Each dialog's title leads with the theme's icon for what it says: a
/// warning on the danger dialog, information on the alert.
#[test]
fn dialog_with_icons() {
    let mut harness = harness(550, 440);
    let scene = harness
        .render("dialog_with_icons", scenes::dialog_with_icons())
        .expect("render");
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let alert = bounds(&scene.tree, labelled(&scene.tree, "Settings Saved"));
    assert!(
        alert.y + alert.height <= 440.0,
        "both dialogs fit the frame"
    );
    assert_title_icon(&scene, &*theme, "Delete Project?", icons.warning);
    assert_title_icon(&scene, &*theme, "Settings Saved", icons.info);
}

/// Given the dark theme in a light app, the whole dialog wears it: the
/// panel, its text and both buttons, so Cancel reads on the dark panel.
#[test]
fn dialog_dark() {
    let mut harness = harness(DIALOG_WIDTH, DIALOG_HEIGHT);
    let scene = harness
        .render("dialog_dark", scenes::dialog_dark())
        .expect("render");
    let tree = &scene.tree;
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
    assert_reads(
        scene.pixel(0, 0),
        srgb(dark.colors().background),
        0.5,
        "the dark page",
    );
}

// =============================================================================
// Keyboard
// =============================================================================

/// Presses Tab `presses` times in `tree`, as a keyboard does, and returns
/// the key of the view each press lands on.
fn tab_lap(
    harness: &mut crate::common::WidgetTestHarness,
    tree: &mut lumina::layout::ViewTree,
    presses: usize,
) -> Vec<String> {
    let state = harness.context_mut().interaction_state_mut();
    (0..presses)
        .map(|_| {
            tree.handle_key_event(
                state,
                lumina::KeyEvent::down(lumina::Key::Tab, lumina::Modifiers::default()),
            );
            state.focused().expect("Tab focuses a view").to_owned()
        })
        .collect()
}

/// An open popover keyed `colour`, between a button before its trigger and
/// one after.
fn page_with_popover(open: &lumina::Signal<bool>, trap_focus: bool) -> lumina::View {
    use lumina_ui::overlay::Popover;
    use lumina_ui::widgets::button;
    lumina::View::new()
        .child(button("Before").key("before").build())
        .child(
            // The popover keys its trigger, the view that registers it.
            Popover::new(open)
                .key("colour")
                .trigger(button("Colour").build())
                .content(|| {
                    lumina::View::new()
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
    let mut harness = crate::common::harness(480, 360);
    let open = lumina::Signal::new(true);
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
    let mut harness = crate::common::harness(480, 360);
    let open = lumina::Signal::new(true);
    let mut tree = harness
        .view_to_tree(page_with_popover(&open, true))
        .expect("tree");

    assert_eq!(tab_lap(&mut harness, &mut tree, 3), ["red", "blue", "red"]);
}
