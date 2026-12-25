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

/// RL-1: Virtualized `TreeView` and `ListView` must re-resolve ambient theme
/// colors and icons inside `row_builder` when `ThemeContext` switches Dark -> Light
/// and only `VirtualList`'s `component()` subtree patches.
#[test]
fn tree_view_and_list_view_invalidate_colors_on_theme_switch() {
    use lumina::ColorScheme;
    use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};
    use lumina_ui::widgets::{
        ListItem, ListState, TreeNode, VirtualListState, list_view, tree_view,
    };
    use lumina_ui::{process_partial_updates, sync_components};
    use std::rc::Rc;

    struct ResetThemeGuard;
    impl Drop for ResetThemeGuard {
        fn drop(&mut self) {
            ThemeContext::set_current(ThemeContext::system());
        }
    }
    let _guard = ResetThemeGuard;

    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    assert!(
        ThemeContext::current_theme()
            .colors()
            .background
            .luminance()
            < 0.2
    );

    let tv_state = VirtualListState::new();
    let nodes = vec![
        TreeNode::new(1, "Folder".to_string())
            .children(vec![TreeNode::leaf(2, "Leaf".to_string())]),
    ];
    let tree_widget = tree_view(&nodes, |item, _depth, _selected| {
        lumina_ui::layout::label(item).build()
    })
    .key("rl1-tree")
    .state(&tv_state)
    .expanded([1u64].into())
    .viewport_height(160.0)
    .build();

    let lv_state = ListState::new();
    let list_items: Rc<[ListItem<String>]> = Rc::from([ListItem::new(10, "Row Item".to_string())]);
    let list_widget = list_view(&lv_state, list_items, |data, _selected| {
        lumina_ui::layout::label(data).build()
    })
    .key("rl1-list")
    .viewport_height(160.0)
    .build();

    // Explicit `.theme(&ObsidianTheme::new())` must stay dark across ambient switches.
    let pinned_state = VirtualListState::new();
    let pinned_nodes = vec![TreeNode::leaf(99, "Pinned".to_string())];
    let pinned_dark = tree_view(&pinned_nodes, |item, _depth, _selected| {
        lumina_ui::layout::label(item).build()
    })
    .key("rl1-pinned")
    .state(&pinned_state)
    .theme(&ObsidianTheme::new())
    .viewport_height(80.0)
    .build();

    let root = lumina_ui::layout::vstack([tree_widget, list_widget, pinned_dark]).build();
    let mut tree = ViewTree::new(root).expect("tree");
    sync_components(&tree);
    tree.compute_layout(360.0, 420.0).expect("initial layout");

    // In Dark mode, ambient labels are light (luminance > 0.7).
    let dark_leaf_color = text_color(&tree, "Leaf");
    let dark_row_color = text_color(&tree, "Row Item");
    assert!(
        dark_leaf_color.luminance() > 0.7,
        "dark tree ink: {dark_leaf_color:?}"
    );
    assert!(
        dark_row_color.luminance() > 0.7,
        "dark list ink: {dark_row_color:?}"
    );

    // Switch ambient theme to Light (FrostedTheme) WITHOUT rebuilding the parent root;
    // only VirtualList's `component` effect fires and patches via process_partial_updates.
    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));
    let patched = process_partial_updates(&mut tree, |k, e| {
        panic!("partial update failed for {k}: {e:?}");
    });
    assert!(
        patched >= 2,
        "expected VirtualList partial updates, got {patched}"
    );
    tree.compute_layout(360.0, 420.0).expect("light layout");

    let light_leaf_color = text_color(&tree, "Leaf");
    let light_row_color = text_color(&tree, "Row Item");
    assert!(
        light_leaf_color.luminance() < 0.3,
        "after Dark->Light switch, TreeView label luminance must be < 0.3, got {light_leaf_color:?}"
    );
    assert!(
        light_row_color.luminance() < 0.3,
        "after Dark->Light switch, ListView label luminance must be < 0.3, got {light_row_color:?}"
    );
    assert!(
        text_color(&tree, "Pinned").luminance() > 0.7,
        "explicit .theme(ObsidianTheme) TreeView must keep dark-mode ink"
    );

    tree.set_root(lumina::View::new()).expect("clear");
    sync_components(&tree);
}

/// Migrated from `examples/list_demo.rs`: 10,000-item virtualization mounts only
/// visible rows and supports single click, Cmd/Ctrl+click toggle, Shift+click
/// range, Cmd/Ctrl+A select all, and Escape clear.
#[test]
fn list_view_10k_virtualization_and_multi_select() {
    use crate::common::TreeTestHarness;
    use lumina::api::events::{PointerEvent, PointerEventKind};
    use lumina::{Key, KeyEvent, Modifiers};
    use lumina_ui::sync_components;
    use lumina_ui::widgets::{ListItem, ListState, list_view};
    use std::rc::Rc;

    const COUNT: u64 = 10_000;
    let items: Rc<[ListItem<String>]> = (0..COUNT)
        .map(|i| ListItem::new(i, format!("Item {i}")))
        .collect();
    let state = ListState::new();
    let view = list_view(&state, items, |data, _sel| {
        lumina_ui::layout::label(data).build()
    })
    .key("lv-10k")
    .item_height(44.0)
    .viewport_height(400.0)
    .build();

    let mut harness = tree_harness(500, 440);
    let mut tree = harness.view_to_tree(view).expect("layout");
    sync_components(&tree);

    assert!(tree.view_by_key("lv-10k-rows-row-0").is_some());
    assert!(tree.view_by_key("lv-10k-rows-row-9999").is_none());

    let row_center = |t: &ViewTree, idx: u64| {
        let (_, r) = t
            .view_by_key(&format!("lv-10k-rows-row-{idx}"))
            .expect("row");
        (r.x + r.width * 0.5, r.y + r.height * 0.5)
    };
    let click_row = |t: &mut ViewTree, h: &mut TreeTestHarness, idx: u64, mods: Modifiers| {
        let (x, y) = row_center(t, idx);
        let st = h.interaction_state_mut();
        let mut down = PointerEvent::new(x, y);
        down.modifiers = mods;
        let mut up = PointerEvent::new(x, y);
        up.modifiers = mods;
        t.handle_pointer_event(st, down, PointerEventKind::Down);
        t.handle_pointer_event(st, up, PointerEventKind::Up);
    };

    // Single click selects row 1.
    click_row(&mut tree, &mut harness, 1, Modifiers::default());
    assert!(state.selection.get_untracked().is_selected(1));
    assert_eq!(state.selection.get_untracked().selected.len(), 1);

    // Primary+click toggles row 3 without clearing row 1.
    let primary = if lumina::platform::mac_keyboard_conventions() {
        Modifiers {
            meta: true,
            ..Default::default()
        }
    } else {
        Modifiers {
            ctrl: true,
            ..Default::default()
        }
    };
    click_row(&mut tree, &mut harness, 3, primary);
    assert!(state.selection.get_untracked().is_selected(1));
    assert!(state.selection.get_untracked().is_selected(3));

    // Shift+click from anchor 3 to 5 selects 3..=5.
    click_row(
        &mut tree,
        &mut harness,
        5,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert_eq!(state.selection.get_untracked().selected.len(), 3);
    assert!(state.selection.get_untracked().is_selected(4));

    // Focus list: Primary+A selects all 10,000; Escape clears selection.
    let st = harness.interaction_state_mut();
    st.set_focused(Some(std::borrow::Cow::Borrowed("lv-10k")));
    assert!(tree.handle_key_event(
        st,
        KeyEvent::Down {
            key: Key::A,
            modifiers: primary
        }
    ));
    assert_eq!(
        state.selection.get_untracked().selected.len(),
        COUNT as usize
    );

    assert!(tree.handle_key_event(
        st,
        KeyEvent::Down {
            key: Key::Escape,
            modifiers: Modifiers::default()
        },
    ));
    assert!(state.selection.get_untracked().selected.is_empty());
}

/// Migrated from `examples/list_activate_demo.rs`: single-click selects without
/// activating, while double-click and Enter invoke `on_activate`.
#[test]
fn list_view_activates_on_double_click_and_enter() {
    use lumina::api::events::{PointerEvent, PointerEventKind};
    use lumina::{Key, KeyEvent, Modifiers};
    use lumina_ui::sync_components;
    use lumina_ui::widgets::{ListItem, ListState, list_view};
    use std::cell::Cell;
    use std::rc::Rc;

    let items: Rc<[ListItem<String>]> = (0..12)
        .map(|i| ListItem::new(i, format!("Row {i}")))
        .collect();
    let state = ListState::new();
    let activated = Rc::new(Cell::new(None::<u64>));
    let view = list_view(&state, items, |data, _sel| {
        lumina_ui::layout::label(data).build()
    })
    .key("lv-act")
    .on_activate({
        let activated = Rc::clone(&activated);
        move |id| activated.set(Some(id))
    })
    .build();

    let mut harness = tree_harness(400, 500);
    let mut tree = harness.view_to_tree(view).expect("layout");
    sync_components(&tree);

    let (_, r2) = tree.view_by_key("lv-act-rows-row-2").expect("row 2");
    let (x, y) = (r2.x + r2.width * 0.5, r2.y + r2.height * 0.5);
    let st = harness.interaction_state_mut();

    // First click selects row 2 but does not activate.
    tree.handle_pointer_event(st, PointerEvent::new(x, y), PointerEventKind::Down);
    tree.handle_pointer_event(st, PointerEvent::new(x, y), PointerEventKind::Up);
    assert!(state.selection.get_untracked().is_selected(2));
    assert_eq!(activated.get(), None);

    // Second click within double-click window activates row 2.
    let mut dbl = PointerEvent::new(x, y);
    dbl.click_count = 2;
    tree.handle_pointer_event(st, dbl, PointerEventKind::Down);
    tree.handle_pointer_event(st, PointerEvent::new(x, y), PointerEventKind::Up);
    assert_eq!(activated.get(), Some(2));

    // Down + Enter activates row 3.
    st.set_focused(Some(std::borrow::Cow::Borrowed("lv-act")));
    assert!(tree.handle_key_event(st, KeyEvent::down(Key::Down, Modifiers::default())));
    assert!(tree.handle_key_event(st, KeyEvent::down(Key::Enter, Modifiers::default())));
    assert_eq!(activated.get(), Some(3));
}

/// Migrated from `examples/list_view_fill_demo.rs`: a `list_view` with no
/// `viewport_height` sitting under a header fills remaining bounded height.
#[test]
fn list_view_fills_bounded_parent_below_header() {
    use crate::common::inspect::keyed;
    use lumina_ui::sync_components;
    use lumina_ui::widgets::{ListItem, ListState, list_view};
    use std::rc::Rc;

    let items: Rc<[ListItem<String>]> = (0..60)
        .map(|i| ListItem::new(i, format!("Row {i}")))
        .collect();
    let state = ListState::new();
    let view = lumina_ui::layout::vstack([
        lumina_ui::layout::label("Header").key("hdr").build(),
        list_view(&state, items, |data, _sel| {
            lumina_ui::layout::label(data).build()
        })
        .key("lv-fill")
        .build(),
    ])
    .build()
    .with_style(|s| s.fill());

    let mut harness = tree_harness(400, 600);
    let tree = harness.view_to_tree(view).expect("layout");
    sync_components(&tree);

    let hdr = bounds(&tree, keyed(&tree, "hdr"));
    let list_b = bounds(&tree, keyed(&tree, "lv-fill"));
    assert!(
        list_b.height > 500.0 && (hdr.height + list_b.height - 600.0).abs() <= 20.0,
        "list_view should fill below header ({hdr:?} + {list_b:?})"
    );
    assert!(tree.view_by_key("lv-fill-rows-row-0").is_some());
    assert!(tree.view_by_key("lv-fill-rows-row-59").is_none());
}
