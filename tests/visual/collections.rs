//! Collections: the list, the virtual list, the tree and the table.
//!
//! A collection is rows: where each lies, what fills it, and what its
//! content inherits from it. The laid-out tree states all three. Pixels are
//! read for the fills a row lays over the page (selection, stripes, a
//! header), where the frame alone shows what the composite came to. Pure tree
//! checks for tree trailing actions and table sort indicators live in
//! `tests/widget_tree/collections.rs`.

use lumina::layout::{PositionedText, ViewTree};
use lumina::{Color, ViewId};
use lumina_ui::theme::Theme;
use lumina_ui::widgets::IconSource;

use crate::common::inspect::{
    assert_reads, assert_rect, bounds, children, icon_svg, keyed, over, page, parent, srgb, style,
    svg_of, text_color, text_view, theme,
};
use crate::common::{Rendered, harness, scenes};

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
    let sv = lumina_ui::widgets::ScrollbarConfig::from_theme(theme);
    let gutter = if theme.scroll_view().auto_hide {
        0.0
    } else {
        sv.width + sv.padding * 2.0
    };
    let width = LIST_WIDTH as f32 - gutter - 2.0 * list.highlight_inset;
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

/// Lists with selection, alternating row stripes, and a virtual list with
/// variable per-item extents, each clipped cleanly at its scroll viewport.
#[test]
fn lists_selection_stripes_and_variable_extents() {
    let mut harness = harness(LIST_WIDTH, LIST_HEIGHT);

    // Selected rows take the theme's selected fill and selected text.
    {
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

    harness.reset_interaction_state();

    // `.striped(true)` tints every odd row with the theme's row stripe.
    {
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

    harness.reset_interaction_state();

    // Virtual list lays each row at the sum of prior extents, with a trail spacer.
    {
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

/// Expanding and collapsing a tree branch must smoothly rotate the rendered
/// GPU disclosure chevron from the very next frame rather than holding at 0°
/// until the spring settles (guards `Rotation3D::slerp` preserving `None` and
/// `Quad::to_instance` deferring to 2D `style.rotation` on identity `rotation_3d`).
#[test]
fn tree_chevron_rotates_smoothly_on_gpu_during_expand_and_collapse() {
    use lumina::{PointerEvent, PointerEventKind, Signal, Style, View};
    use lumina_ui::WidgetIcons;
    use lumina_ui::component::{component, process_partial_updates, sync_components};
    use lumina_ui::widgets::{ScrollAxis, ScrollController, TreeNode, scroll_view, tree_view};
    use std::collections::HashSet;

    const DT: f32 = 1.0 / 60.0;
    const W: u32 = 300;
    const H: u32 = 400;
    let clear = wgpu::Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    let nodes = vec![TreeNode::new(10, "Root").children(vec![
        TreeNode::new(11, "Parent").children(vec![TreeNode::leaf(12, "Child")]),
        TreeNode::leaf(20, "Sibling"),
    ])];
    let expanded = Signal::new([10u64].into_iter().collect::<HashSet<_>>());
    let selected = Signal::new(Some(10u64));
    let scroll = ScrollController::both(0.0, 0.0, 0.0, 0.0).key_prefix("layers");
    let chevron_key = format!("layers::tree-{:?}-chevron-11", expanded.id());
    let toggle_key = format!("layers::tree-{:?}-toggle-11", expanded.id());

    let mut h = harness(W, H);
    let root_view = h.app_root(
        View::new()
            .style(Style::new().width(W as f32).height(H as f32))
            .child(component("layers", {
                let nodes = nodes.clone();
                let expanded = expanded.clone();
                let selected = selected.clone();
                let scroll = scroll.clone();
                move || {
                    let sel = selected.get();
                    let mut tv = tree_view(&nodes, |name, _, _| lumina_ui::label(*name).build())
                        .expanded_signal(expanded.clone())
                        .on_select({
                            let selected = selected.clone();
                            move |id| selected.set(Some(id))
                        })
                        .icons(WidgetIcons::builtin());
                    if let Some(id) = sel {
                        tv = tv.selected(id);
                    }
                    scroll_view(tv.build())
                        .axis(ScrollAxis::Both)
                        .controller(&scroll)
                        .fill()
                        .build()
                }
            })),
    );

    let mut tree = ViewTree::new(root_view).expect("tree");
    sync_components(&tree);
    let ctx = h.context_mut();
    ctx.set_design_tokens(theme().tokens());

    let render_one = |ctx: &mut lumina::HeadlessContext, tree: &mut ViewTree| -> Vec<u8> {
        ctx.layout_view_tree(tree, W as f32, H as f32, DT)
            .expect("layout");
        ctx.resolve_images(tree, 1.0);
        lumina_ui::apply_measured_sizes(tree);
        ctx.frame(clear)
            .animated_view_tree(tree)
            .render()
            .expect("render")
    };

    let collapsed_rest = render_one(ctx, &mut tree);
    let (_, cb) = tree.view_by_key(&chevron_key).expect("chevron");
    let (_, tb) = tree.view_by_key(&toggle_key).expect("toggle");
    let (tx, ty) = (tb.x + tb.width / 2.0, tb.y + tb.height / 2.0);

    let diff_chevron = |a: &[u8], b: &[u8]| -> usize {
        let x0 = (cb.x as u32).saturating_sub(2);
        let y0 = (cb.y as u32).saturating_sub(2);
        let x1 = ((cb.x + cb.width) as u32 + 2).min(W);
        let y1 = ((cb.y + cb.height) as u32 + 2).min(H);
        let mut diffs = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * W + x) * 4) as usize;
                if (a[i] as i32 - b[i] as i32).abs() > 4
                    || (a[i + 1] as i32 - b[i + 1] as i32).abs() > 4
                    || (a[i + 2] as i32 - b[i + 2] as i32).abs() > 4
                {
                    diffs += 1;
                }
            }
        }
        diffs
    };

    let click_chevron = |ctx: &mut lumina::HeadlessContext, tree: &mut ViewTree| {
        tree.handle_pointer_event(
            ctx.interaction_state_mut(),
            PointerEvent::new(tx, ty),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            ctx.interaction_state_mut(),
            PointerEvent::new(tx, ty),
            PointerEventKind::Up,
        );
    };

    // Expand (0° -> 90°): mid-flight frame must visually differ from both endpoints.
    click_chevron(ctx, &mut tree);
    let mut expand_mid = None;
    for frame in 0..35 {
        ctx.interaction_state_mut().update_animations(DT);
        process_partial_updates(&mut tree, |k, e| panic!("patch {k}: {e}"));
        let px = render_one(ctx, &mut tree);
        if frame == 4 {
            expand_mid = Some(px);
        }
    }
    let expanded_rest = render_one(ctx, &mut tree);
    let expand_mid = expand_mid.expect("expand mid frame");
    assert!(
        diff_chevron(&collapsed_rest, &expanded_rest) > 10,
        "collapsed (0°) and expanded (90°) chevrons must visibly differ"
    );
    assert!(
        diff_chevron(&expand_mid, &collapsed_rest) > 10
            && diff_chevron(&expand_mid, &expanded_rest) > 10,
        "expanding chevron must render mid-rotation (~45°) rather than freezing at 0° until settle"
    );

    // Collapse (90° -> 0°): mid-flight frame must visually differ from both endpoints.
    click_chevron(ctx, &mut tree);
    let mut collapse_mid = None;
    for frame in 0..35 {
        ctx.interaction_state_mut().update_animations(DT);
        process_partial_updates(&mut tree, |k, e| panic!("patch {k}: {e}"));
        let px = render_one(ctx, &mut tree);
        if frame == 4 {
            collapse_mid = Some(px);
        }
    }
    let collapsed_again = render_one(ctx, &mut tree);
    let collapse_mid = collapse_mid.expect("collapse mid frame");
    assert!(
        diff_chevron(&collapse_mid, &expanded_rest) > 10
            && diff_chevron(&collapse_mid, &collapsed_again) > 10,
        "collapsing chevron must render mid-rotation (~45°) rather than snapping to 0° on frame 0"
    );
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

/// Basic table (header fill and row rules) and selected + striped table.
#[test]
fn tables_basic_and_selected() {
    let mut harness = harness(TABLE_WIDTH, TABLE_HEIGHT);

    // Basic table: header fill and rules spanning past the last column.
    {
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

    harness.reset_interaction_state();

    // Selected and striped table: selected row fill/text and row stripes.
    {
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
}
