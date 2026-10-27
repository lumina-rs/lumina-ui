//! The inspector panel: its element tree over the selected element's
//! properties, dark and light, with nothing selected, searched, and on each
//! property tab.
//!
//! Everything the panel shows comes from the mocks its scenes give it, so
//! the laid-out tree states what each scene must show. Pixels confirm what
//! the tree can't: that the light tree's labels ink on their ground, and
//! that the style tab's swatch is the colour its hex names.

use lumina::layout::{PositionedText, Rect, ViewTree};
use lumina::{Color, ViewId};
use lumina_ui::theme::{Theme, ThemeContext};

use crate::golden::inspect::{
    assert_reads, bounds, children, contrast, labelled, parent, srgb, style, text_run,
};
use crate::golden::{Rendered, harness, scenes};

const WIDTH: u32 = 280;
const HEIGHT: u32 = 600;
const EMPTY_HEIGHT: u32 = 400;
const TAB_HEIGHT: u32 = 500;

/// One row of the element tree the mock snapshot gives.
struct Row {
    /// The row's accessible label.
    name: &'static str,
    /// The type badge.
    badge: &'static str,
    /// The label beside it.
    label: &'static str,
    /// The quoted text the element shows, if it shows any.
    hint: Option<&'static str>,
    /// How deep in the snapshot the element is.
    depth: usize,
}

/// The mock snapshot's rows, top to bottom.
const ROWS: [Row; 4] = [
    Row {
        name: "View: 800×600",
        badge: "View",
        label: "800×600",
        hint: None,
        depth: 0,
    },
    Row {
        name: "Button: Submit",
        badge: "Button",
        label: "Submit",
        hint: Some("\"Submit\""),
        depth: 1,
    },
    Row {
        name: "View: 200×120",
        badge: "View",
        label: "200×120",
        hint: None,
        depth: 1,
    },
    Row {
        name: "Input: Search",
        badge: "Input",
        label: "Search",
        hint: Some("\"Hello world\""),
        depth: 1,
    },
];

/// The row the selection scenes select: the mock's Submit button.
const SUBMIT: usize = 1;

/// How far the tree indents each level.
const INDENT: f32 = 20.0;

/// Whether `id` is `root` or lies under it.
fn under(tree: &ViewTree, mut id: ViewId, root: ViewId) -> bool {
    loop {
        if id == root {
            return true;
        }
        match tree.find_parent(id) {
            Some(up) => id = up,
            None => return false,
        }
    }
}

/// The text runs drawn under `root`, in the order the tree draws them.
fn texts_under(tree: &ViewTree, root: ViewId) -> Vec<PositionedText> {
    tree.generate_positioned_text(None)
        .into_iter()
        .filter(|run| under(tree, run.view_id, root))
        .collect()
}

/// The one run outside the element tree that reads `text`: what the
/// properties side shows.
#[track_caller]
fn property_text(tree: &ViewTree, text: &str) -> PositionedText {
    let pane = labelled(tree, "Tree");
    let mut runs: Vec<PositionedText> = tree
        .generate_positioned_text(None)
        .into_iter()
        .filter(|run| run.text == text && !under(tree, run.view_id, pane))
        .collect();
    assert_eq!(runs.len(), 1, "exactly one property run reads {text:?}");
    runs.remove(0)
}

/// Whether any run outside the element tree reads `text`.
fn shows_property(tree: &ViewTree, text: &str) -> bool {
    let pane = labelled(tree, "Tree");
    tree.generate_positioned_text(None)
        .iter()
        .any(|run| run.text == text && !under(tree, run.view_id, pane))
}

/// The value the property row named `name` shows.
#[track_caller]
fn value(tree: &ViewTree, name: &str) -> String {
    let row = parent(tree, property_text(tree, name).view_id);
    let shown = *children(tree, row).last().expect("a row has a value");
    let runs = texts_under(tree, shown);
    assert_eq!(runs.len(), 1, "{name}'s value is one run");
    runs[0].text.clone()
}

/// The views labelled `label`, however many there are.
fn all_labelled(tree: &ViewTree, label: &str) -> Vec<ViewId> {
    let mut found = Vec::new();
    tree.for_each_view(|view| {
        if view.a11y().label.as_deref() == Some(label) {
            found.push(view.id());
        }
    });
    found
}

/// Asserts the element tree shows `rows`, top to bottom, indented by depth,
/// with `selected` the only row drawn selected, each part in `theme`'s
/// colour: the label in its row's text colour, the badge on a raised chip,
/// the hint secondary except on the selected row, where it reads as the
/// label does.
#[track_caller]
fn assert_rows(tree: &ViewTree, theme: &dyn Theme, rows: &[&Row], selected: Option<&str>) {
    let (c, list) = (theme.colors(), theme.list());
    let selection = list.selected_background.unwrap_or(c.primary);
    let on_selection = list.selected_text.unwrap_or(Color::WHITE);
    let mut above: Option<Rect> = None;
    let mut root_x = None;
    for row in rows {
        let id = labelled(tree, row.name);
        let b = bounds(tree, id);
        if let Some(previous) = above {
            assert!(
                b.y > previous.y,
                "{} lies below the row before it",
                row.name
            );
        }
        above = Some(b);
        let is_selected = selected == Some(row.name);
        let (fill, text) = if is_selected {
            (selection, on_selection)
        } else {
            (Color::TRANSPARENT, c.text)
        };
        assert_eq!(style(tree, id).background, fill, "{}'s fill", row.name);

        let runs = texts_under(tree, id);
        let read: Vec<&str> = runs.iter().map(|run| run.text.as_str()).collect();
        let expected: Vec<&str> = [Some(row.badge), Some(row.label), row.hint]
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(read, expected, "{}'s text", row.name);
        let color = |run: &PositionedText| Color::from_linear_array(run.color);
        assert_eq!(color(&runs[0]), c.text_secondary, "{}'s badge", row.name);
        assert_eq!(
            style(tree, runs[0].view_id).background,
            c.surface_elevated,
            "{}'s badge chip",
            row.name
        );
        assert_eq!(color(&runs[1]), text, "{}'s label", row.name);
        if row.hint.is_some() {
            let hint = if is_selected {
                on_selection
            } else {
                c.text_secondary
            };
            assert_eq!(color(&runs[2]), hint, "{}'s hint", row.name);
        }

        let x = runs[0].x - INDENT * row.depth as f32;
        assert!(
            root_x.is_none_or(|root: f32| (x - root).abs() < 0.01),
            "{} is indented {INDENT} px a level",
            row.name
        );
        root_x = Some(x);
    }
    let shown = tree.generate_positioned_text(None);
    assert_eq!(
        ROWS.iter()
            .filter(|row| !all_labelled(tree, row.name).is_empty())
            .count(),
        rows.len(),
        "no other rows: {:?}",
        shown.iter().map(|run| &run.text).collect::<Vec<_>>()
    );
}

/// Asserts each unselected row's label reads on the ground the frame drew
/// beside it, at 4.5:1 or more, and that it inked: some pixel in its box
/// reaches 3:1 against that ground, which an invisible label never does.
#[track_caller]
fn assert_labels_read(scene: &Rendered, theme: &dyn Theme, selected: Option<&str>) {
    let tree = &scene.tree;
    let text = srgb(theme.colors().text);
    for row in ROWS.iter().filter(|row| selected != Some(row.name)) {
        let id = labelled(tree, row.name);
        let r = bounds(tree, id);
        let ground = scene.pixel((r.x + r.width - 4.0) as u32, (r.y + r.height / 2.0) as u32);
        let ground = [0, 1, 2].map(|c| f32::from(ground[c]));
        let ratio = contrast(text, ground);
        assert!(ratio >= 4.5, "{}'s label reads at {ratio:.2}:1", row.name);

        let run = &texts_under(tree, id)[1];
        let strongest = (run.y as u32..(run.y + run.height) as u32)
            .flat_map(|y| (run.x as u32..(run.x + run.width) as u32).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = scene.pixel(x, y);
                contrast([0, 1, 2].map(|c| f32::from(p[c])), ground)
            })
            .fold(1.0, f32::max);
        assert!(
            strongest >= 3.0,
            "{}'s label inks at most {strongest:.2}:1",
            row.name
        );
    }
}

/// Asserts the tab bar marks `active` alone: its indicator underlines it,
/// across its width at its foot.
#[track_caller]
fn assert_active_tab(tree: &ViewTree, active: &str) {
    for tab in ["Layout", "Style", "State"] {
        let id = labelled(tree, tab);
        let parts = children(tree, id);
        if tab == active {
            assert_eq!(parts.len(), 2, "{tab} carries the indicator");
            let (t, bar) = (bounds(tree, id), bounds(tree, parts[1]));
            assert_eq!(
                (bar.x, bar.width, bar.y + bar.height),
                (t.x, t.width, t.y + t.height),
                "the indicator underlines {tab}"
            );
        } else {
            assert_eq!(parts.len(), 1, "{tab} carries no indicator");
        }
    }
}

/// Asserts the property section titled `title` is shown, open or closed.
#[track_caller]
fn assert_section(tree: &ViewTree, title: &str, open: bool) {
    let header = parent(tree, property_text(tree, title).view_id);
    let section = parent(tree, header);
    assert_eq!(
        children(tree, section).len(),
        if open { 2 } else { 1 },
        "{title} is {}",
        if open { "open" } else { "closed" }
    );
}

/// The dark inspector with the Submit button selected, on the Layout tab:
/// the tree with its row selected, the box model and dimensions the mock
/// gives, and the panel's look for review.
#[test]
fn inspector_panel() {
    let mut harness = harness(WIDTH, HEIGHT);
    let scene = harness
        .render("inspector_panel", scenes::inspector_panel())
        .expect("render");
    let tree = &scene.tree;
    let dark = ThemeContext::current_dark();
    assert_rows(tree, &*dark, &ROWS.each_ref(), Some(ROWS[SUBMIT].name));
    assert_labels_read(&scene, &*dark, Some(ROWS[SUBMIT].name));
    assert_active_tab(tree, "Layout");

    let diagram = parent(tree, parent(tree, property_text(tree, "margin").view_id));
    let read: Vec<String> = texts_under(tree, diagram)
        .into_iter()
        .map(|run| run.text)
        .collect();
    assert_eq!(
        read,
        [
            "margin",
            "0",
            "0",
            "padding",
            "8",
            "8",
            "100 × 40",
            "8",
            "8",
            "0",
            "0"
        ],
        "the box model: margin 0 and padding 8 all round a 100 × 40 box"
    );
    for (name, shown) in [
        ("Width", "100px"),
        ("Height", "40px"),
        ("X", "10px"),
        ("Y", "10px"),
        ("Padding", "8px"),
        ("Margin", "0px"),
        ("Gap", "8px"),
    ] {
        assert_eq!(value(tree, name), shown, "{name}");
    }
    for (title, open) in [
        ("Dimensions", true),
        ("Spacing", true),
        ("Flex Layout", false),
    ] {
        assert_section(tree, title, open);
    }
}

/// `set_dark_mode(false)` draws the whole panel in the light theme, its
/// element tree included: every label reads on the light ground.
#[test]
fn inspector_panel_light() {
    let mut harness = harness(WIDTH, HEIGHT);
    let scene = harness
        .render("inspector_panel_light", scenes::inspector_panel_light())
        .expect("render");
    let light = ThemeContext::current_light();
    assert_rows(
        &scene.tree,
        &*light,
        &ROWS.each_ref(),
        Some(ROWS[SUBMIT].name),
    );
    assert_labels_read(&scene, &*light, Some(ROWS[SUBMIT].name));
    assert_active_tab(&scene.tree, "Layout");
}

/// With nothing selected, no row is, and the properties pane says so in
/// its centre.
#[test]
fn inspector_empty() {
    let mut harness = harness(WIDTH, EMPTY_HEIGHT);
    let scene = harness
        .render("inspector_empty", scenes::inspector_empty())
        .expect("render");
    let tree = &scene.tree;
    let dark = ThemeContext::current_dark();
    assert_rows(tree, &*dark, &ROWS.each_ref(), None);
    assert_labels_read(&scene, &*dark, None);

    let note = property_text(tree, "No element selected");
    let hint = property_text(tree, "Click an element in the tree above");
    let quiet = dark.colors().text_secondary;
    for run in [&note, &hint] {
        assert_eq!(
            Color::from_linear_array(run.color),
            quiet,
            "{:?}'s colour",
            run.text
        );
    }
    let message = parent(tree, note.view_id);
    assert_eq!(message, parent(tree, hint.view_id), "one message");
    let (m, pane) = (bounds(tree, message), bounds(tree, parent(tree, message)));
    for (inner, outer, axis) in [
        (m.x + m.width / 2.0, pane.x + pane.width / 2.0, "across"),
        (m.y + m.height / 2.0, pane.y + pane.height / 2.0, "down"),
    ] {
        assert!(
            (inner - outer).abs() <= 0.5,
            "the message is centred {axis} the pane: {inner} against {outer}"
        );
    }
}

/// A search keeps the rows that match and the ancestors that lead to them;
/// one that matches nothing says so.
#[test]
fn inspector_search() {
    let mut harness = harness(WIDTH, TAB_HEIGHT);
    let scene = harness
        .render("inspector_search", scenes::inspector_search("button"))
        .expect("render");
    let dark = ThemeContext::current_dark();
    assert_rows(&scene.tree, &*dark, &[&ROWS[0], &ROWS[SUBMIT]], None);

    let tree = harness
        .view_to_tree(scenes::inspector_search("zzz"))
        .expect("tree");
    assert!(
        ROWS.iter()
            .all(|row| all_labelled(&tree, row.name).is_empty()),
        "no row matches zzz"
    );
    let note = text_run(&tree, "No matching elements");
    assert_eq!(
        Color::from_linear_array(note.color),
        dark.colors().text_secondary,
        "the note's colour"
    );
}

/// The Style tab: the background's swatch and its hex, which name the same
/// colour, and the corner radius; borders, shadow and transform closed.
#[test]
fn inspector_style_tab() {
    let mut harness = harness(WIDTH, TAB_HEIGHT);
    let scene = harness
        .render("inspector_style_tab", scenes::inspector_style_tab())
        .expect("render");
    let tree = &scene.tree;
    assert_active_tab(tree, "Style");
    assert_section(tree, "Appearance", true);
    for title in ["Borders", "Shadow", "Transform"] {
        assert_section(tree, title, false);
    }
    assert_eq!(value(tree, "Background"), "#0066FF", "the background's hex");
    assert_eq!(value(tree, "Corner Radius"), "8px");

    let background = Color::hex(0x0066FF);
    let row = parent(tree, property_text(tree, "Background").view_id);
    let swatch = children(tree, row)[2];
    assert_eq!(style(tree, swatch).background, background, "the swatch");
    let s = bounds(tree, swatch);
    assert_reads(
        scene.pixel((s.x + s.width / 2.0) as u32, (s.y + s.height / 2.0) as u32),
        srgb(background),
        0.5,
        "the swatch's centre",
    );
}

/// The State tab: the element's role and label under Accessibility; its
/// text and element sections closed.
#[test]
fn inspector_state_tab() {
    let mut harness = harness(WIDTH, TAB_HEIGHT);
    let scene = harness
        .render("inspector_state_tab", scenes::inspector_state_tab())
        .expect("render");
    let tree = &scene.tree;
    assert_active_tab(tree, "State");
    assert_section(tree, "Accessibility", true);
    for title in ["Text", "Element"] {
        assert_section(tree, title, false);
    }
    assert_eq!(value(tree, "Role"), "Button");
    assert_eq!(value(tree, "Label"), "Submit");
    for hidden in ["Content", "View ID"] {
        assert!(
            !shows_property(tree, hidden),
            "{hidden} is in a closed section"
        );
    }
}
