//! Collections: the list, the virtual list, the tree and the table.
//!
//! A collection is rows: where each lies, what fills it, and what its
//! content inherits from it. The laid-out tree states all three. Pixels are
//! read for the fills a row lays over the page (selection, stripes, a
//! header), where the frame alone shows what the composite came to.

use lumina::layout::{PositionedText, ViewTree};
use lumina::{Color, ViewId};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::widgets::IconSource;

use crate::golden::inspect::{
    assert_reads, assert_rect, bounds, children, icon_svg, keyed, over, page, parent, srgb, style,
    svg_of, text_color, text_view, theme,
};
use crate::golden::{Rendered, harness, scenes};

const LIST_WIDTH: u32 = 400;
const LIST_HEIGHT: u32 = 260;
const LIST_VIEWPORT: f32 = 200.0;
const LIST_ROW: f32 = 32.0;
const TREE_WIDTH: u32 = 400;
const TREE_HEIGHT: u32 = 350;
const TABLE_WIDTH: u32 = 500;
const TABLE_HEIGHT: u32 = 300;

/// How far a box's edge may land from where its neighbours put it: layout
/// rounds each edge to a whole pixel on its own, so text, whose box is of
/// fractional size, can sit a pixel from where centring puts it.
const ROUNDING: f32 = 1.0;

/// `inner` is centred down `outer`, to the rounding of `inner`'s edges.
#[track_caller]
fn assert_centred_down(tree: &ViewTree, inner: ViewId, outer: ViewId, what: &str) {
    let (i, o) = (bounds(tree, inner), bounds(tree, outer));
    let off = (i.y + i.height / 2.0) - (o.y + o.height / 2.0);
    assert!(
        off.abs() <= ROUNDING,
        "{what} sits {off} px off its row's middle"
    );
}

/// Asserts every pixel from row `top` to the frame's bottom reads `color`:
/// what a scroll viewport holds past its edge doesn't draw there.
#[track_caller]
fn assert_nothing_below(scene: &Rendered, top: u32, height: u32, width: u32, color: Color) {
    let expected = srgb(color);
    for y in top..height {
        for x in 0..width {
            assert_reads(
                scene.pixel(x, y),
                expected,
                0.5,
                &format!("({x}, {y}), below the list"),
            );
        }
    }
}

/// A point in the row at `id`, past its content, as frame coordinates.
fn past_content(scene: &Rendered, id: ViewId) -> (u32, u32) {
    let b = bounds(&scene.tree, id);
    ((b.x + b.width - 8.0) as u32, (b.y + b.height / 2.0) as u32)
}

// =============================================================================
// Lists
// =============================================================================

/// The row that holds the label reading `text`.
fn list_row(tree: &ViewTree, text: &str) -> ViewId {
    parent(tree, text_view(tree, text))
}

/// Asserts a list of eight rows `LIST_ROW` tall from the frame's top, each
/// as wide as the list less the theme's highlight inset, its label inset by
/// the theme's item padding and centred down it in `label_color`, and the
/// list showing `LIST_VIEWPORT` of them.
#[track_caller]
fn assert_list_rows(tree: &ViewTree, theme: &dyn Theme, label_color: impl Fn(usize) -> Color) {
    let list = theme.list();
    let width = LIST_WIDTH as f32 - 2.0 * list.highlight_inset;
    for i in 0..8 {
        let text = format!("Item {i}");
        let row = list_row(tree, &text);
        assert_rect(
            tree,
            row,
            [list.highlight_inset, i as f32 * LIST_ROW, width, LIST_ROW],
            &format!("row {i}"),
        );
        let label = text_view(tree, &text);
        assert_eq!(bounds(tree, label).x, list.item_padding, "{text}'s inset");
        assert_centred_down(tree, label, row, &text);
        assert_eq!(text_color(tree, &text), label_color(i), "{text}'s colour");
    }
    assert_rect(
        tree,
        keyed(tree, "list"),
        [0.0, 0.0, LIST_WIDTH as f32, LIST_VIEWPORT],
        "the list",
    );
}

/// Eight rows, nothing selected: transparent rows over the page, their
/// labels inset by the theme's item padding in its text colour.
#[test]
fn list_basic() {
    let mut harness = harness(LIST_WIDTH, LIST_HEIGHT);
    let scene = harness
        .render("list_basic", scenes::list_basic())
        .expect("render");
    let theme = theme();
    let text = theme.colors().text;
    assert_list_rows(&scene.tree, &*theme, |_| text);
    assert_nothing_below(
        &scene,
        LIST_VIEWPORT as u32,
        LIST_HEIGHT,
        LIST_WIDTH,
        page(),
    );
    for i in 0..6 {
        let row = list_row(&scene.tree, &format!("Item {i}"));
        assert_eq!(
            style(&scene.tree, row).background,
            Color::TRANSPARENT,
            "row {i}'s fill"
        );
        let (x, y) = past_content(&scene, row);
        assert_reads(scene.pixel(x, y), srgb(page()), 0.5, &format!("row {i}"));
    }
}

/// Rows 1 and 3, selected, take the theme's selected fill across the row
/// and its selected text; the rest are as at rest.
#[test]
fn list_with_selection() {
    let mut harness = harness(LIST_WIDTH, LIST_HEIGHT);
    let scene = harness
        .render("list_with_selection", scenes::list_with_selection())
        .expect("render");
    let theme = theme();
    let list = theme.list();
    let fill = list
        .selected_background
        .expect("Frosted names its selection");
    let selected_text = list.selected_text.expect("Frosted names its selected text");
    let text = theme.colors().text;
    let selected = |i: usize| i == 1 || i == 3;
    assert_list_rows(&scene.tree, &*theme, |i| {
        if selected(i) { selected_text } else { text }
    });
    assert_nothing_below(
        &scene,
        LIST_VIEWPORT as u32,
        LIST_HEIGHT,
        LIST_WIDTH,
        page(),
    );
    for i in 0..6 {
        let row = list_row(&scene.tree, &format!("Item {i}"));
        let expected = if selected(i) { fill } else { page() };
        let (x, y) = past_content(&scene, row);
        assert_reads(scene.pixel(x, y), srgb(expected), 0.5, &format!("row {i}"));
        let left = (bounds(&scene.tree, row).x + 2.0) as u32;
        assert_reads(
            scene.pixel(left, y),
            srgb(expected),
            0.5,
            &format!("row {i}'s leading edge"),
        );
    }
}

/// `.striped(true)` tints every odd row with the theme's row stripe; even
/// rows stay clear.
#[test]
fn list_striped() {
    let mut harness = harness(LIST_WIDTH, LIST_HEIGHT);
    let scene = harness
        .render("list_striped", scenes::list_striped())
        .expect("render");
    let theme = theme();
    let stripe = theme.colors().row_stripe;
    let text = theme.colors().text;
    assert_list_rows(&scene.tree, &*theme, |_| text);
    assert_nothing_below(
        &scene,
        LIST_VIEWPORT as u32,
        LIST_HEIGHT,
        LIST_WIDTH,
        page(),
    );
    for i in 0..6 {
        let row = list_row(&scene.tree, &format!("Item {i}"));
        let fill = if i % 2 == 1 {
            stripe
        } else {
            Color::TRANSPARENT
        };
        assert_eq!(style(&scene.tree, row).background, fill, "row {i}'s fill");
        let (x, y) = past_content(&scene, row);
        assert_reads(
            scene.pixel(x, y),
            over(fill, page()),
            1.0,
            &format!("row {i}"),
        );
    }
}

/// A list given the dark theme lays its rows over the dark page, and its
/// labels take the dark theme's text.
#[test]
fn list_dark() {
    let mut harness = harness(LIST_WIDTH, LIST_HEIGHT);
    let scene = harness
        .render("list_dark", scenes::list_dark())
        .expect("render");
    let dark = ThemeContext::current_dark();
    let text = dark.colors().text;
    assert_list_rows(&scene.tree, &*dark, |_| text);
    let dark_page = dark.colors().background;
    assert_nothing_below(
        &scene,
        LIST_VIEWPORT as u32,
        LIST_HEIGHT,
        LIST_WIDTH,
        dark_page,
    );
    let background = srgb(dark.colors().background);
    for (x, y) in [
        (0, 0),
        (LIST_WIDTH - 1, 0),
        (0, LIST_HEIGHT - 1),
        (LIST_WIDTH - 1, LIST_HEIGHT - 1),
    ] {
        assert_reads(
            scene.pixel(x, y),
            background,
            0.5,
            &format!("the page at ({x}, {y})"),
        );
    }
}

/// A virtual list lays each row at the sum of the extents before it, every
/// third row twice as tall, and the trail spacer holds the extent of the
/// rows past the window.
#[test]
fn virtual_list_variable_extents() {
    let mut harness = harness(LIST_WIDTH, LIST_HEIGHT);
    let scene = harness
        .render(
            "virtual_list_variable_extents",
            scenes::virtual_list_variable_extents(),
        )
        .expect("render");
    let tree = &scene.tree;
    let extent = |i: u64| if i.is_multiple_of(3) { 48.0 } else { 24.0 };

    // Each row is its label, padded to its extent.
    let first = text_view(tree, "Row 0");
    let content = parent(tree, first);
    let slots = children(tree, content);
    let lead = slots
        .iter()
        .position(|&id| id == first)
        .expect("row 0 is in the window");
    let rows = &slots[lead..];
    let (window, trail) = (&rows[..rows.len() - 1], rows[rows.len() - 1]);

    let top = bounds(tree, content).y;
    let mut y = top;
    for (i, &row) in window.iter().enumerate() {
        let i = i as u64;
        assert_eq!(
            row,
            text_view(tree, &format!("Row {i}")),
            "row {i} is in order"
        );
        let b = bounds(tree, row);
        assert_eq!((b.y, b.height), (y, extent(i)), "row {i}");
        y += extent(i);
    }
    let total: f32 = (0..40).map(extent).sum();
    let spacer = bounds(tree, trail);
    assert_eq!(
        (spacer.y, spacer.height),
        (y, top + total - y),
        "the trail spacer"
    );
    assert!(spacer.height > 0.0, "the window ends inside the content");
    assert_nothing_below(
        &scene,
        LIST_VIEWPORT as u32,
        LIST_HEIGHT,
        LIST_WIDTH,
        page(),
    );
}

// =============================================================================
// Trees
// =============================================================================

/// The tree's rows in order, with the depth of each and whether it is an
/// expanded folder (`Some(true)`), a collapsed one, or a file (`None`).
const TREE_ROWS: [(&str, usize, Option<bool>); 8] = [
    ("src", 0, Some(true)),
    ("widgets", 1, Some(true)),
    ("button.rs", 2, None),
    ("tabs.rs", 2, None),
    ("toast.rs", 2, None),
    ("lib.rs", 1, None),
    ("tests", 0, Some(true)),
    ("golden_tests.rs", 1, None),
];

/// Width a tree indents each level by.
const TREE_INDENT: f32 = 20.0;

/// The row that holds `text`'s label, and that row's chevron slot, icon and
/// content.
fn tree_row(tree: &ViewTree, text: &str) -> (ViewId, [ViewId; 3]) {
    let content = parent(tree, text_view(tree, text));
    let row = parent(tree, content);
    let parts = children(tree, row);
    (row, [parts[0], parts[1], content])
}

/// Asserts the eight rows of the sample tree: each the theme's item height,
/// stacked from the frame's top, indented by depth, with the disclosure an
/// expanded folder shows, an open or closed folder or a document, and its
/// label centred down the row in `text` (or, selected, `selected_text`).
#[track_caller]
fn assert_tree_rows(tree: &ViewTree, selected: Option<&str>) {
    let theme = theme();
    let (list, colors) = (theme.list(), theme.colors());
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let selected_text = list.selected_text.expect("Frosted names its selected text");
    for (i, (text, depth, folder)) in TREE_ROWS.into_iter().enumerate() {
        let (row, [chevron, glyph, content]) = tree_row(tree, text);
        let b = bounds(tree, row);
        assert_eq!(
            (b.y, b.height),
            (i as f32 * list.item_height, list.item_height),
            "{text}'s row"
        );
        let indent = list.item_padding + depth as f32 * TREE_INDENT;
        assert_eq!(bounds(tree, chevron).x, indent, "{text}'s indent");
        assert_centred_down(tree, text_view(tree, text), row, text);
        let is_selected = selected == Some(text);
        let ink = if is_selected {
            selected_text
        } else {
            colors.text
        };
        assert_eq!(text_color(tree, text), ink, "{text}'s colour");

        let (disclosure, kind): (Option<IconSource>, IconSource) = match folder {
            Some(true) => (Some(icons.disclosure_down), icons.folder_open),
            Some(false) => (Some(icons.disclosure_right), icons.folder),
            None => (None, icons.document),
        };
        match disclosure {
            Some(source) => assert!(
                svg_of(tree, chevron) == icon_svg(source),
                "{text}'s disclosure"
            ),
            None => assert!(
                children(tree, chevron).is_empty() && !has_svg(tree, chevron),
                "{text} has none"
            ),
        }
        assert!(svg_of(tree, glyph) == icon_svg(kind), "{text}'s icon");
        assert_eq!(style(tree, glyph).background, ink, "{text}'s icon tint");
        assert!(
            bounds(tree, content).x > bounds(tree, glyph).x,
            "{text}'s label follows its icon"
        );
    }
}

/// Whether the view `id` draws an SVG.
fn has_svg(tree: &ViewTree, id: ViewId) -> bool {
    tree.collect_svg_image_requests(1.0)
        .iter()
        .any(|request| request.view_id == id)
}

/// An expanded tree: a row per visible node, indented by depth, folders
/// with their disclosure open, files with none.
#[test]
fn tree_basic() {
    let mut harness = harness(TREE_WIDTH, TREE_HEIGHT);
    let scene = harness
        .render("tree_basic", scenes::tree_basic())
        .expect("render");
    assert_tree_rows(&scene.tree, None);
}

/// The selected node's row takes the selected fill across the tree, and
/// its label and icon the selected text; no other row changes.
#[test]
fn tree_with_selection() {
    let mut harness = harness(TREE_WIDTH, TREE_HEIGHT);
    let scene = harness
        .render("tree_with_selection", scenes::tree_with_selection())
        .expect("render");
    assert_tree_rows(&scene.tree, Some("tabs.rs"));
    let fill = theme()
        .list()
        .selected_background
        .expect("Frosted names its selection");
    for (text, ..) in TREE_ROWS {
        let (row, _) = tree_row(&scene.tree, text);
        let expected = if text == "tabs.rs" { fill } else { page() };
        let (x, y) = past_content(&scene, row);
        assert_reads(scene.pixel(x, y), srgb(expected), 0.5, text);
    }
}

/// Every row ends in its two trailing actions, eye then lock, 14 px each at
/// the row's padding, tinted as the scene asks: the selected text on the
/// selected row, the secondary text elsewhere.
#[test]
fn tree_with_actions() {
    let mut harness = harness(TREE_WIDTH, TREE_HEIGHT);
    let scene = harness
        .render("tree_with_actions", scenes::tree_with_actions())
        .expect("render");
    let tree = &scene.tree;
    assert_tree_rows(tree, Some("tabs.rs"));
    let theme = theme();
    let (list, icons) = (theme.list(), theme.widget_icons().expect("widget icons"));
    let selected_text = list.selected_text.expect("Frosted names its selected text");
    for (text, ..) in TREE_ROWS {
        let (row, _) = tree_row(tree, text);
        let parts = children(tree, row);
        let actions = children(tree, *parts.last().expect("the row has parts"));
        let [eye, lock] = actions[..] else {
            panic!("{text} has two actions");
        };
        let row_box = bounds(tree, row);
        let tint = if text == "tabs.rs" {
            selected_text
        } else {
            theme.colors().text_secondary
        };
        for (id, source, what) in [(eye, icons.eye, "eye"), (lock, icons.lock, "lock")] {
            let b = bounds(tree, id);
            assert_eq!((b.width, b.height), (14.0, 14.0), "{text}'s {what}'s size");
            assert!(svg_of(tree, id) == icon_svg(source), "{text}'s {what}");
            assert_eq!(style(tree, id).background, tint, "{text}'s {what}'s tint");
            assert_centred_down(tree, id, row, &format!("{text}'s {what}"));
        }
        let lock_box = bounds(tree, lock);
        assert_eq!(
            lock_box.x + lock_box.width,
            row_box.x + row_box.width - (list.item_padding - list.highlight_inset),
            "{text}'s actions end at the row's padding"
        );
        assert!(bounds(tree, eye).x < lock_box.x, "{text}'s eye comes first");
    }
}

// =============================================================================
// Tables
// =============================================================================

/// The table's column widths, as the scenes declare them.
const COLUMNS: [f32; 3] = [140.0, 120.0, 100.0];

/// Asserts a table at `origin` and `width`: the header the theme's height
/// plus its rule, then each row of `cells` (one label per column) the
/// theme's row height, spanning the table, its cells at the column widths
/// with a rule between, and its label in `ink(row)`.
#[track_caller]
fn assert_table(
    tree: &ViewTree,
    theme: &dyn Theme,
    origin: (f32, f32),
    width: f32,
    cells: &[[&str; 3]],
    columns: [f32; 3],
    ink: impl Fn(usize) -> Color,
) {
    let table = theme.table();
    let rule = table.border_width;
    let header_bottom = origin.1 + table.header_height + rule;
    for (i, row_cells) in cells.iter().enumerate() {
        let row = table_row(tree, row_cells[0]);
        let top = header_bottom + i as f32 * table.row_height;
        assert_rect(
            tree,
            row,
            [origin.0, top, width, table.row_height],
            &format!("row {i}"),
        );
        // A cell, then a rule, between each pair of columns.
        let parts = children(tree, row);
        let mut x = origin.0;
        for (column, (&text, &w)) in row_cells.iter().zip(&columns).enumerate() {
            let cell = parts[2 * column];
            assert_rect(
                tree,
                cell,
                [x, top, w, table.row_height],
                &format!("{text}'s cell"),
            );
            let run = run_in(tree, cell);
            assert_eq!(run.text, text, "row {i}, column {column}");
            assert_eq!(
                Color::from_linear_array(run.color),
                ink(i),
                "{text}'s colour"
            );
            x += w + if column < 2 { rule } else { 0.0 };
        }
        let rule_view = *children(tree, row).last().expect("the row has a rule");
        assert_rect(
            tree,
            rule_view,
            [origin.0, top + table.row_height - rule, width, rule],
            &format!("row {i}'s rule"),
        );
    }
}

/// The table row whose first cell reads `first`.
fn table_row(tree: &ViewTree, first: &str) -> ViewId {
    parent(tree, parent(tree, text_view(tree, first)))
}

/// The text a table cell holds.
fn run_in(tree: &ViewTree, cell: ViewId) -> PositionedText {
    let content = children(tree, cell)[0];
    tree.generate_positioned_text(None)
        .into_iter()
        .find(|run| run.view_id == content)
        .unwrap_or_else(|| panic!("{cell:?} holds text"))
}

/// The sample table's rows, by cell.
const PEOPLE: [[&str; 3]; 5] = [
    ["Alice Chen", "Engineer", "Active"],
    ["Bob Smith", "Designer", "Active"],
    ["Carol Lee", "Manager", "Away"],
    ["Dan Park", "Engineer", "Active"],
    ["Eve Tanaka", "Designer", "Offline"],
];

/// The header the theme's height over its rule, the rows below it at the
/// theme's row height, each spanning the table as the header does.
#[test]
fn table_basic() {
    let mut harness = harness(TABLE_WIDTH, TABLE_HEIGHT);
    let scene = harness
        .render("table_basic", scenes::table_basic())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let text = theme.colors().text;
    let width = TABLE_WIDTH as f32;
    assert_table(tree, &*theme, (0.0, 0.0), width, &PEOPLE, COLUMNS, |_| text);

    let table = theme.table();
    let header = keyed(tree, "table-header");
    assert_rect(
        tree,
        header,
        [0.0, 0.0, width, table.header_height + table.border_width],
        "the header",
    );
    let header_fill = table
        .header_background
        .expect("Frosted names its header fill");
    assert_reads(
        scene.pixel(TABLE_WIDTH - 8, 10),
        over(header_fill, page()),
        1.0,
        "the header",
    );
    let rule = table.border_color.expect("Frosted names its rule");
    let first_row = table_row(tree, "Alice Chen");
    let below = bounds(tree, first_row);
    assert_reads(
        scene.pixel(TABLE_WIDTH - 8, (below.y + below.height - 1.0) as u32),
        over(rule, page()),
        1.0,
        "a row's rule past the last column",
    );
}

/// The selected row takes the selected fill and text across the table, and
/// the striped rows the theme's row stripe.
#[test]
fn table_with_selection() {
    let mut harness = harness(TABLE_WIDTH, TABLE_HEIGHT);
    let scene = harness
        .render("table_with_selection", scenes::table_with_selection())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let list = theme.list();
    let fill = list
        .selected_background
        .expect("Frosted names its selection");
    let selected_text = list.selected_text.expect("Frosted names its selected text");
    let text = theme.colors().text;
    assert_table(
        tree,
        &*theme,
        (0.0, 0.0),
        TABLE_WIDTH as f32,
        &PEOPLE,
        COLUMNS,
        |i| {
            if i == 1 { selected_text } else { text }
        },
    );
    let stripe = theme.colors().row_stripe;
    for (i, cells) in PEOPLE.iter().enumerate() {
        let row = table_row(tree, cells[0]);
        let expected = match i {
            1 => srgb(fill),
            _ if i % 2 == 1 => over(stripe, page()),
            _ => srgb(page()),
        };
        let (x, y) = past_content(&scene, row);
        assert_reads(scene.pixel(x, y), expected, 1.0, &format!("row {i}"));
    }
}

/// The sorted column's header carries the ascending indicator in the
/// theme's indicator colour; a sortable column that isn't sorted carries
/// none.
#[test]
fn table_sorted() {
    let mut harness = harness(TABLE_WIDTH, TABLE_HEIGHT);
    let scene = harness
        .render("table_sorted", scenes::table_sorted())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let text = theme.colors().text;
    let rows = [
        ["Bob", "25", "Portland"],
        ["Dan", "28", "Austin"],
        ["Alice", "30", "Seattle"],
        ["Carol", "35", "Denver"],
    ];
    assert_table(
        tree,
        &*theme,
        (0.0, 0.0),
        TABLE_WIDTH as f32,
        &rows,
        [140.0, 80.0, 140.0],
        |_| text,
    );

    let header_cell = |title: &str| parent(tree, text_view(tree, title));
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let indicator = children(tree, header_cell("Age"));
    let [_, arrow] = indicator[..] else {
        panic!("the sorted header holds its title and an indicator");
    };
    assert!(
        svg_of(tree, arrow) == icon_svg(icons.sort_asc),
        "the indicator points up"
    );
    let ink = theme
        .table()
        .sort_indicator_color
        .expect("Frosted names its indicator colour");
    assert_eq!(style(tree, arrow).background, ink, "the indicator's colour");
    for title in ["Name", "City"] {
        assert_eq!(
            children(tree, header_cell(title)).len(),
            1,
            "{title} shows no indicator"
        );
    }
}

/// `.dark()` gives the table the dark theme's header, stripes, rules and
/// text, on the dark page the scene pads it inside.
#[test]
fn table_dark() {
    let mut harness = harness(TABLE_WIDTH, TABLE_HEIGHT);
    let scene = harness
        .render("table_dark", scenes::table_dark())
        .expect("render");
    let tree = &scene.tree;
    let dark = ThemeContext::current_dark();
    let colors = dark.colors();
    let text = colors.text;
    let pad = 20.0;
    assert_table(
        tree,
        &*dark,
        (pad, pad),
        TABLE_WIDTH as f32 - 2.0 * pad,
        &PEOPLE,
        COLUMNS,
        |_| text,
    );

    let table = dark.table();
    let header = table
        .header_background
        .expect("Obsidian names its header fill");
    assert_reads(
        scene.pixel(TABLE_WIDTH - 30, 30),
        over(header, colors.background),
        1.0,
        "the header",
    );
    for (i, cells) in PEOPLE.iter().enumerate() {
        let row = table_row(tree, cells[0]);
        let fill = if i % 2 == 1 {
            colors.row_stripe
        } else {
            Color::TRANSPARENT
        };
        let (x, y) = past_content(&scene, row);
        assert_reads(
            scene.pixel(x, y),
            over(fill, colors.background),
            1.0,
            &format!("row {i}"),
        );
    }
    assert_reads(scene.pixel(4, 4), srgb(colors.background), 0.5, "the page");
}
