//! Collections (CPU tree & layout tests): tree trailing actions and table
//! sort indicators, checked directly on the laid-out tree.

use lumina::layout::{PositionedText, ViewTree};
use lumina::{Color, ViewId};
use lumina_ui::theme::Theme;
use lumina_ui::widgets::IconSource;

use crate::common::inspect::{
    assert_rect, bounds, children, icon_svg, parent, style, svg_of, text_color, text_view, theme,
};
use crate::common::{scenes, tree_harness};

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

        let (disclosure, expected_deg, kind): (Option<IconSource>, f32, IconSource) = match folder {
            Some(true) => (Some(icons.disclosure_right), 90.0, icons.folder_open),
            Some(false) => (Some(icons.disclosure_right), 0.0, icons.folder),
            None => (None, 0.0, icons.document),
        };
        match disclosure {
            Some(source) => {
                let disclosure_icon = children(tree, chevron)[0];
                assert!(
                    svg_of(tree, disclosure_icon) == icon_svg(source),
                    "{text}'s disclosure"
                );
                assert!(
                    (style(tree, disclosure_icon).rotation.to_degrees() - expected_deg).abs() < 0.1,
                    "{text}'s disclosure rotation"
                );
            }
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

/// Every row ends in its two trailing actions, eye then lock, 14 px each at
/// the row's padding, tinted as the scene asks: the selected text on the
/// selected row, the secondary text elsewhere.
#[test]
fn tree_with_actions() {
    let mut harness = tree_harness(TREE_WIDTH, TREE_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::tree_with_actions())
        .expect("layout");
    let tree = &tree;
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

/// The sorted column's header carries the ascending indicator in the
/// theme's indicator colour; a sortable column that isn't sorted carries
/// none.
#[test]
fn table_sorted() {
    let mut harness = tree_harness(TABLE_WIDTH, TABLE_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::table_sorted())
        .expect("layout");
    let tree = &tree;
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
