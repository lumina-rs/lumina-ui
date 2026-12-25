//! Compositions (CPU tree & layout tests): stacks, the responsive grid,
//! forms, the sidebar and list-detail shells, split views, and the status bar.
//!
//! Layout rounds every edge to a whole pixel, so where things go and what
//! tokens they resolve to are checked directly on the laid-out tree without
//! booting a GPU context.

use lumina::ViewId;
use lumina::layout::{Rect, ViewTree};
use lumina_ui::layout::{hstack, label};
use lumina_ui::theme::Space;

use crate::common::inspect::{
    assert_rect, bounds, children, icon_svg, keyed, parent, style, text_color, text_view, theme,
};
use crate::common::{TreeTestHarness, scenes, tree_harness};

const LAYOUT_WIDTH: u32 = 600;
const LAYOUT_HEIGHT: u32 = 300;
const GRID_WIDTH: u32 = 720;
const GRID_HEIGHT: u32 = 360;
const COMPACT_WIDTH: u32 = 420;
const COMPACT_HEIGHT: u32 = 640;
const SHELL_HEIGHT: u32 = 420;
const SPLIT_WIDTH: u32 = 500;
const SPLIT_HEIGHT: u32 = 300;
const STATUS_BAR_WIDTH: u32 = 500;
const STATUS_BAR_HEIGHT: u32 = 40;

/// The step `step` resolves to in `tree`.
fn space(tree: &ViewTree, step: Space) -> f32 {
    tree.design_tokens().space(step)
}

/// The rect's right edge.
fn right(b: Rect) -> f32 {
    b.x + b.width
}

/// The rect's bottom edge.
fn bottom(b: Rect) -> f32 {
    b.y + b.height
}

/// How far a box's edge may land from where its neighbours put it: layout
/// rounds each edge to a whole pixel on its own, so a box of fractional size
/// (text) can end a pixel from where the box after it begins.
const ROUNDING: f32 = 1.0;

/// `inner`'s centre is `outer`'s on the given axis, to the rounding of
/// `inner`'s two edges.
#[track_caller]
fn assert_centred(inner: Rect, outer: Rect, horizontally: bool, what: &str) {
    let (inner, outer) = if horizontally {
        (inner.x + inner.width / 2.0, outer.x + outer.width / 2.0)
    } else {
        (inner.y + inner.height / 2.0, outer.y + outer.height / 2.0)
    };
    assert!(
        (inner - outer).abs() <= ROUNDING,
        "{what} is centred at {inner}, expected {outer}"
    );
}

/// The whole frame, as a rect.
fn frame(width: u32, height: u32) -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        width: width as f32,
        height: height as f32,
    }
}

// =============================================================================
// Stacks and grids
// =============================================================================

/// A vstack stacks its buttons a medium gap apart, every one as wide as the
/// widest, and `center_in_frame` puts the stack in the frame's middle.
#[test]
fn layout_vstack() {
    let mut harness = tree_harness(400, LAYOUT_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_vstack())
        .expect("layout");
    let tree = &tree;
    let [top, middle, low] =
        ["Top", "Middle", "Bottom"].map(|label| bounds(tree, text_view(tree, label)));
    let gap = space(tree, Space::Md);
    for (b, label) in [(top, "Top"), (low, "Bottom")] {
        assert_eq!(
            (b.x, b.width),
            (middle.x, middle.width),
            "{label} lines up with Middle"
        );
    }
    assert_eq!(middle.y, bottom(top) + gap, "the gap above Middle");
    assert_eq!(low.y, bottom(middle) + gap, "the gap above Bottom");

    let stack = bounds(tree, parent(tree, text_view(tree, "Top")));
    assert_eq!(
        (stack.y, bottom(stack)),
        (top.y, bottom(low)),
        "the stack holds only its buttons"
    );
    let whole = frame(400, LAYOUT_HEIGHT);
    assert_centred(stack, whole, true, "the stack");
    assert_centred(stack, whole, false, "the stack");
}

/// A spacer takes all the room its row's buttons leave, so they sit at the
/// row's two ends, inside its padding.
#[test]
fn layout_hstack_spacer() {
    let mut harness = tree_harness(LAYOUT_WIDTH, 200);
    let tree = harness
        .view_to_tree(scenes::layout_hstack_spacer())
        .expect("layout");
    let tree = &tree;
    let pad = space(tree, Space::Lg);
    let (left, right_button) = (
        bounds(tree, text_view(tree, "Left")),
        bounds(tree, text_view(tree, "Right")),
    );
    assert_eq!(left.x, pad, "Left starts at the row's padding");
    assert_eq!(
        right(right_button),
        LAYOUT_WIDTH as f32 - pad,
        "Right ends at the row's padding"
    );
    assert_eq!(left.y, right_button.y, "both on one line");
}

/// Each responsive grid takes its columns from its own width: the 656 px
/// pane fits three 200 px minimums with their gaps, the 240 px pane one,
/// though the viewport would fit three in both.
#[test]
fn layout_responsive_grid() {
    let mut harness = tree_harness(GRID_WIDTH, GRID_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_responsive_grid())
        .expect("layout");
    let tree = &tree;
    const GAP: f32 = 12.0;
    const CARD_HEIGHT: f32 = 64.0;

    let wide = bounds(tree, keyed(tree, "wide"));
    assert_eq!(wide.width, 656.0, "the wide pane's width");
    let column = (wide.width - 2.0 * GAP) / 3.0;
    for i in 0..5 {
        let (row, col) = ((i / 3) as f32, (i % 3) as f32);
        let left = wide.x + col * (column + GAP);
        let top = wide.y + row * (CARD_HEIGHT + GAP);
        assert_rect(
            tree,
            keyed(tree, &format!("wide-{i}")),
            [
                left.round(),
                top,
                (left + column).round() - left.round(),
                CARD_HEIGHT,
            ],
            &format!("wide card {i}"),
        );
    }

    let narrow = bounds(tree, keyed(tree, "narrow"));
    assert_eq!(narrow.width, 240.0, "the narrow pane's width");
    for i in 0..2 {
        let top = narrow.y + i as f32 * (CARD_HEIGHT + GAP);
        assert_rect(
            tree,
            keyed(tree, &format!("narrow-{i}")),
            [narrow.x, top, narrow.width, CARD_HEIGHT],
            &format!("narrow card {i}"),
        );
    }
}

// =============================================================================
// Forms
// =============================================================================

/// The width a caption takes on its own: what an `Auto` label track holding
/// it as its widest label must be.
fn caption_width(harness: &mut TreeTestHarness, caption: &str) -> f32 {
    let tree = harness
        .view_to_tree(hstack([label(caption).caption().build()]).build())
        .expect("layout");
    bounds(&tree, text_view(&tree, caption)).width
}

/// A wide single-column form lines every field up after one label gutter as
/// wide as its widest label, and its section header takes a row of its own
/// across both tracks.
#[test]
fn layout_form_single_column() {
    let mut harness = tree_harness(GRID_WIDTH, GRID_HEIGHT);
    let gutter = caption_width(&mut harness, "Phone number");
    let tree = harness
        .view_to_tree(scenes::layout_form_single_column())
        .expect("layout");
    let tree = &tree;
    let gap = space(tree, Space::Md);

    let mut previous = None;
    for (caption, key) in [
        ("Name", "name"),
        ("Email", "email"),
        ("Phone number", "phone number"),
        ("Body", "body"),
    ] {
        let field = bounds(tree, keyed(tree, key));
        assert_eq!(
            field.x,
            gutter + gap,
            "{caption}'s field starts after the gutter"
        );
        assert_eq!(
            right(field),
            GRID_WIDTH as f32,
            "{caption}'s field fills the row"
        );
        assert_eq!(
            bounds(tree, text_view(tree, caption)).x,
            0.0,
            "{caption} starts the row"
        );
        if let Some(above) = previous {
            assert!(field.y > above, "{caption} is below the field before it");
        }
        previous = Some(field.y);
    }

    let notes = bounds(tree, text_view(tree, "Notes"));
    assert_eq!(
        (notes.x, notes.width),
        (0.0, GRID_WIDTH as f32),
        "the section spans both tracks"
    );
    let (phone, body) = (
        bounds(tree, keyed(tree, "phone number")),
        bounds(tree, keyed(tree, "body")),
    );
    assert!(
        phone.y + phone.height <= notes.y && bottom(notes) <= body.y,
        "the section has its own row"
    );
}

/// Two pairs to a row: each label track is as wide as the widest label in
/// it, the two field tracks share what is left, and the section header spans
/// all four tracks on a row of its own.
#[test]
fn layout_form_two_column() {
    let mut harness = tree_harness(GRID_WIDTH, GRID_HEIGHT);
    let first_gutter = ["First name", "Email address", "City"]
        .map(|caption| caption_width(&mut harness, caption))
        .into_iter()
        .fold(0.0, f32::max);
    let second_gutter = ["Last name", "Phone", "Notes"]
        .map(|caption| caption_width(&mut harness, caption))
        .into_iter()
        .fold(0.0, f32::max);
    let tree = harness
        .view_to_tree(scenes::layout_form_two_column())
        .expect("layout");
    let tree = &tree;
    let gap = space(tree, Space::Md);
    let field_width = (GRID_WIDTH as f32 - first_gutter - second_gutter - 3.0 * gap) / 2.0;

    for (left_key, right_key) in [
        ("first name", "last name"),
        ("email address", "phone"),
        ("city", "notes"),
    ] {
        let (left, right_field) = (
            bounds(tree, keyed(tree, left_key)),
            bounds(tree, keyed(tree, right_key)),
        );
        assert_eq!(
            left.y, right_field.y,
            "{left_key} and {right_key} share a row"
        );
        assert_eq!(
            left.x,
            first_gutter + gap,
            "{left_key} starts after the first gutter"
        );
        assert!(
            (left.width - field_width).abs() <= 1.0,
            "{left_key} takes half the free width"
        );
        assert_eq!(
            right_field.x,
            (first_gutter + gap + field_width + gap + second_gutter + gap).round(),
            "{right_key} starts after the second gutter"
        );
        assert_eq!(
            right(right_field),
            GRID_WIDTH as f32,
            "{right_key} ends the row"
        );
    }

    let location = bounds(tree, text_view(tree, "Location"));
    assert_eq!(
        (location.x, location.width),
        (0.0, GRID_WIDTH as f32),
        "the section spans four tracks"
    );
    let (phone, city) = (
        bounds(tree, keyed(tree, "phone")),
        bounds(tree, keyed(tree, "city")),
    );
    assert!(
        bottom(phone) <= location.y && bottom(location) <= city.y,
        "the section has its own row"
    );
}

/// At a Compact width the form stacks each label above its field, a small
/// step apart, every field as wide as the form, the pairs a medium step
/// apart.
#[test]
fn layout_form_compact() {
    let mut harness = tree_harness(COMPACT_WIDTH, COMPACT_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_form_compact())
        .expect("layout");
    let tree = &tree;
    let (small, medium) = (space(tree, Space::Sm), space(tree, Space::Md));

    let mut previous_bottom = None;
    for (caption, key) in [
        ("Name", "name"),
        ("Email", "email"),
        ("Phone number", "phone number"),
    ] {
        let (label, field) = (
            bounds(tree, text_view(tree, caption)),
            bounds(tree, keyed(tree, key)),
        );
        assert!(
            (field.y - (bottom(label) + small)).abs() <= ROUNDING,
            "{caption} sits a small step above its field"
        );
        assert_eq!(
            (field.x, field.width),
            (0.0, COMPACT_WIDTH as f32),
            "{caption}'s field spans the form"
        );
        assert_eq!(label.x, 0.0, "{caption} starts at the form's edge");
        if let Some(above) = previous_bottom {
            assert_eq!(label.y, above + medium, "the gap above {caption}");
        }
        previous_bottom = Some(bottom(field));
    }
}

// =============================================================================
// Sidebar and list-detail shells
// =============================================================================

/// The default width a docked sidebar or list pane holds.
const SIDE_PANE_WIDTH: f32 = 260.0;

/// Asserts a docked shell at `width`: the side pane holding `side` at its
/// fixed width, the split's divider after it, and the pane holding `main`
/// filling the rest, all the frame's height.
#[track_caller]
fn assert_docked(tree: &ViewTree, side: ViewId, main: ViewId, width: u32) {
    let height = SHELL_HEIGHT as f32;
    let divider_width = theme().split_view().divider_width;
    assert_rect(
        tree,
        side,
        [0.0, 0.0, SIDE_PANE_WIDTH, height],
        "the side pane",
    );
    let parts = children(tree, parent(tree, parent(tree, side)));
    assert_rect(
        tree,
        parts[1],
        [SIDE_PANE_WIDTH, 0.0, divider_width, height],
        "the divider",
    );
    let main_x = SIDE_PANE_WIDTH + divider_width;
    assert_rect(
        tree,
        main,
        [main_x, 0.0, width as f32 - main_x, height],
        "the main pane",
    );
}

/// Docked at Regular, the sidebar holds its fixed width and the main content
/// fills the rest, its card padded inside it.
#[test]
fn layout_sidebar_docked() {
    let mut harness = tree_harness(820, SHELL_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_sidebar_docked())
        .expect("layout");
    let tree = &tree;
    assert_docked(tree, keyed(tree, "nav"), keyed(tree, "main"), 820);
    let main = bounds(tree, keyed(tree, "main"));
    assert_rect(
        tree,
        keyed(tree, "card"),
        [main.x + 16.0, 16.0, main.width - 32.0, 120.0],
        "the card",
    );
}

/// At Expanded the sidebar keeps the same pixel width, where a ratio split
/// would widen it, and the main content takes all the extra room.
#[test]
fn layout_sidebar_expanded() {
    let mut harness = tree_harness(1200, SHELL_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_sidebar_expanded())
        .expect("layout");
    let tree = &tree;
    assert_docked(tree, keyed(tree, "nav"), keyed(tree, "main"), 1200);
}

/// At Compact the sidebar leaves the flow: a slim bar at the top holds the
/// toggle that opens it as a drawer, the main content fills the rest, and
/// the closed drawer puts no sidebar in the tree.
#[test]
fn layout_sidebar_compact() {
    let mut harness = tree_harness(COMPACT_WIDTH, COMPACT_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_sidebar_compact())
        .expect("layout");
    let tree = &tree;
    assert!(
        tree.find_view_by_key("nav").is_none(),
        "the closed drawer holds no sidebar"
    );

    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let glyph = tree
        .collect_svg_image_requests(1.0)
        .into_iter()
        .find(|request| request.source.data == icon_svg(icons.sidebar))
        .expect("the toggle draws the sidebar icon")
        .view_id;
    let toggle = parent(tree, glyph);
    let bar = bounds(tree, parent(tree, toggle));
    let sp = theme.spacing();
    assert_rect(
        tree,
        parent(tree, toggle),
        [
            0.0,
            0.0,
            COMPACT_WIDTH as f32,
            sp.sm + bounds(tree, toggle).height + space(tree, Space::Sm),
        ],
        "the bar",
    );
    assert_eq!(
        bounds(tree, toggle).x,
        sp.md,
        "the toggle sits at the bar's leading padding"
    );
    assert_eq!(
        style(tree, parent(tree, toggle)).background,
        theme.colors().surface,
        "the bar's fill"
    );
    assert_rect(
        tree,
        parent(tree, keyed(tree, "main")),
        [
            0.0,
            bottom(bar),
            COMPACT_WIDTH as f32,
            COMPACT_HEIGHT as f32 - bottom(bar),
        ],
        "the main pane",
    );
}

/// Wide, the list pane sits beside the selected item's detail, and the
/// placeholder isn't built.
#[test]
fn layout_list_detail_wide() {
    let mut harness = tree_harness(900, SHELL_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_list_detail_wide())
        .expect("layout");
    let tree = &tree;
    assert_docked(
        tree,
        parent(tree, keyed(tree, "nav")),
        parent(tree, keyed(tree, "detail 2")),
        900,
    );
    assert!(
        tree.find_view_by_key("placeholder").is_none(),
        "a selection shows no placeholder"
    );
}

/// Compact with nothing selected, the list fills the screen alone.
#[test]
fn layout_list_detail_compact_list() {
    let mut harness = tree_harness(COMPACT_WIDTH, COMPACT_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_list_detail_compact_list())
        .expect("layout");
    let tree = &tree;
    let full = [0.0, 0.0, COMPACT_WIDTH as f32, COMPACT_HEIGHT as f32];
    assert_rect(tree, keyed(tree, "ld-list"), full, "the list");
    assert_rect(tree, keyed(tree, "nav"), full, "the list's content");
    assert!(
        tree.find_view_by_key("ld-detail").is_none(),
        "nothing selected shows no detail"
    );
}

/// Compact with a selection, the detail has replaced the list and fills the
/// screen.
#[test]
fn layout_list_detail_compact_detail() {
    let mut harness = tree_harness(COMPACT_WIDTH, COMPACT_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::layout_list_detail_compact_detail())
        .expect("layout");
    let tree = &tree;
    let full = [0.0, 0.0, COMPACT_WIDTH as f32, COMPACT_HEIGHT as f32];
    assert_rect(tree, keyed(tree, "ld-detail"), full, "the detail");
    assert_rect(
        tree,
        keyed(tree, "detail 2"),
        full,
        "the selected item's detail",
    );
    assert!(
        tree.find_view_by_key("ld-list").is_none(),
        "the detail replaces the list"
    );
}

// =============================================================================
// Split views
// =============================================================================

/// The first pane, divider and second pane of the split whose first pane
/// holds `first`.
fn split_parts(tree: &ViewTree, first: ViewId) -> [ViewId; 3] {
    let parts = children(tree, parent(tree, parent(tree, first)));
    [parts[0], parts[1], parts[2]]
}

/// A horizontal split at ratio 0.4 gives the first pane 0.4 of the width the
/// divider leaves, the divider its theme width, and the second pane the
/// rest; the grip is centred on the divider.
#[test]
fn split_basic() {
    let mut harness = tree_harness(SPLIT_WIDTH, SPLIT_HEIGHT);
    let tree = harness.view_to_tree(scenes::split_basic()).expect("layout");
    assert_split(&tree, text_view(&tree, "Left Pane"), 0.4, true);
}

/// A vertical split at ratio 0.5 divides the height the same way.
#[test]
fn split_vertical() {
    let mut harness = tree_harness(SPLIT_WIDTH, SPLIT_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::split_vertical())
        .expect("layout");
    assert_split(&tree, text_view(&tree, "Top Pane"), 0.5, false);
}

/// Asserts the split holding `first` divides its frame at `ratio`.
#[track_caller]
fn assert_split(tree: &ViewTree, first: ViewId, ratio: f32, horizontal: bool) {
    let [first_pane, divider, second_pane] = split_parts(tree, first);
    let split = theme().split_view().clone();
    let (along, across) = if horizontal {
        (SPLIT_WIDTH as f32, SPLIT_HEIGHT as f32)
    } else {
        (SPLIT_HEIGHT as f32, SPLIT_WIDTH as f32)
    };
    let cut = (ratio * (along - split.divider_width)).round();
    let rect = |start: f32, length: f32| {
        if horizontal {
            [start, 0.0, length, across]
        } else {
            [0.0, start, across, length]
        }
    };
    assert_rect(tree, first_pane, rect(0.0, cut), "the first pane");
    assert_rect(tree, divider, rect(cut, split.divider_width), "the divider");
    let after = cut + split.divider_width;
    assert_rect(
        tree,
        second_pane,
        rect(after, along - after),
        "the second pane",
    );

    let (d, grip) = (
        bounds(tree, divider),
        bounds(tree, children(tree, divider)[0]),
    );
    let length = if horizontal { grip.height } else { grip.width };
    assert_eq!(length, split.handle_length, "the grip's length");
    assert_centred(grip, d, true, "the grip");
    assert_centred(grip, d, false, "the grip");
}

// =============================================================================
// Status bar
// =============================================================================

/// The status bar spans its frame at the theme's height; its leading section
/// starts at the padding, its trailing section ends there, and its centre
/// section sits in the bar's middle whatever the other two hold.
#[test]
fn status_bar_basic() {
    let mut harness = tree_harness(STATUS_BAR_WIDTH, STATUS_BAR_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::status_bar_basic())
        .expect("layout");
    let tree = &tree;
    let theme = theme();
    let status = theme.status_bar();
    let width = STATUS_BAR_WIDTH as f32;

    let section = |item: &str| parent(tree, text_view(tree, item));
    let bar = parent(tree, section("Ready"));
    assert_rect(tree, bar, [0.0, 0.0, width, status.height], "the bar");
    assert_eq!(
        bounds(tree, section("Ready")).x,
        status.padding_horizontal,
        "the leading section's start"
    );
    assert_eq!(
        right(bounds(tree, section("Spaces: 4"))),
        width - status.padding_horizontal,
        "the trailing section's end"
    );
    let centre = bounds(tree, section("Ln 42, Col 8"));
    assert_centred(centre, bounds(tree, bar), true, "the centre section");

    let text = status.text_color.unwrap_or(theme.colors().text_secondary);
    for item in ["Ready", "Ln 42, Col 8", "UTF-8", "LF", "Spaces: 4"] {
        assert_eq!(text_color(tree, item), text, "{item}'s colour");
    }
}

/// A status-bar-dressed select fits inside the bar's inner content box, wears
/// no field border or fill, and sizes to its value instead of the field min
/// width.
#[test]
fn status_bar_with_select() {
    use lumina::Color;
    use lumina_ui::widgets::{select_static, status_bar};

    let bar_view = status_bar()
        .left(vec![lumina_ui::layout::label("Ready").build()])
        .right(vec![
            select_static(&["Obsidian", "Frosted"], Some(0))
                .in_status_bar()
                .build(),
            lumina_ui::layout::label("100%").build(),
        ])
        .build();

    let mut harness = tree_harness(STATUS_BAR_WIDTH, STATUS_BAR_HEIGHT);
    let tree = harness.view_to_tree(bar_view).expect("layout");
    let tree = &tree;
    let theme = theme();
    let status = theme.status_bar();

    let bar = parent(tree, parent(tree, text_view(tree, "Ready")));
    let bar_rect = bounds(tree, bar);
    let trigger = parent(tree, text_view(tree, "Obsidian"));
    let trigger_rect = bounds(tree, trigger);

    assert!(
        trigger_rect.y >= bar_rect.y + status.border_width,
        "select top ({}) must sit inside the status bar's top border ({})",
        trigger_rect.y,
        bar_rect.y + status.border_width
    );
    assert!(
        trigger_rect.y + trigger_rect.height <= bar_rect.y + bar_rect.height,
        "select bottom ({}) must not overflow the status bar ({})",
        trigger_rect.y + trigger_rect.height,
        bar_rect.y + bar_rect.height
    );
    assert!(
        trigger_rect.width < theme.select().trigger_min_width,
        "status-bar select ({}) should size to its value, not the field min width ({})",
        trigger_rect.width,
        theme.select().trigger_min_width
    );
    assert_eq!(style(tree, trigger).background, Color::TRANSPARENT);
    assert_eq!(style(tree, trigger).border_widths(), [0.0; 4]);
    let expected_text = status.text_color.unwrap_or(theme.colors().text_secondary);
    assert_eq!(text_color(tree, "Obsidian"), expected_text);
}

/// Caller `.color(...)` overrides on status bar items win over the section's
/// inherited text color while plain and nested items inherit the bar's default.
#[test]
fn status_bar_preserves_caller_color_override() {
    use lumina::Color;
    use lumina_ui::layout::{hstack, label};
    use lumina_ui::widgets::status_bar;

    let accent_red = Color::hex(0xD93025);
    let accent_blue = Color::hex(0x1A73E8);

    let bar_view = status_bar()
        .left(vec![
            label("Ready").build(),
            label("2 Errors").color(accent_red).build(),
        ])
        .center(vec![label("Custom Center").color(accent_blue).build()])
        .right(vec![
            hstack([
                label("UTF-8").build(),
                label("Warn").color(accent_red).build(),
            ])
            .build(),
        ])
        .build();

    let mut harness = tree_harness(STATUS_BAR_WIDTH, STATUS_BAR_HEIGHT);
    let tree = harness.view_to_tree(bar_view).expect("layout");
    let tree = &tree;
    let theme = theme();
    let expected_default = theme
        .status_bar()
        .text_color
        .unwrap_or(theme.colors().text_secondary);

    assert_eq!(text_color(tree, "Ready"), expected_default);
    assert_eq!(text_color(tree, "2 Errors"), accent_red);
    assert_eq!(text_color(tree, "Custom Center"), accent_blue);
    assert_eq!(text_color(tree, "UTF-8"), expected_default);
    assert_eq!(text_color(tree, "Warn"), accent_red);
}

#[test]
fn list_detail_compact_detail_pane_has_opaque_background() {
    use lumina::{Signal, View};
    use lumina_ui::layout::list_detail;
    use lumina_ui::theme::ThemeContext;

    let selection = Signal::new(Some(1_u64));
    let _vp = crate::common::ViewportGuard::set(360.0, 640.0);
    let view = list_detail(&selection, View::new().text("List"), |_id| {
        View::new().text("Detail")
    })
    .build();

    let mut harness = tree_harness(360, 640);
    let tree = harness.view_to_tree(view).expect("layout");
    let detail_pane = keyed(&tree, "ld-detail");
    let expected_bg = ThemeContext::current_theme().colors().background;
    assert_eq!(
        style(&tree, detail_pane).background,
        expected_bg,
        "compact detail wrapper must carry opaque theme background"
    );
    assert_eq!(style(&tree, detail_pane).background.alpha(), 1.0);
}

/// Migrated from `examples/page_container_demo.rs`: `page(card).max_width(720.0)`
/// caps and centers content on wide viewports and fills available width on narrow ones.
#[test]
fn page_container_caps_and_centers_wide_and_fills_narrow() {
    use lumina_ui::layout::{label, page, section, vstack};
    use lumina_ui::theme::Space;
    use lumina_ui::widgets::panel;

    let make_page = || {
        let card = panel()
            .build(vec![
                vstack([
                    section("Readable measure").build(),
                    label("Page body text").build(),
                ])
                .gap(Space::Sm)
                .build(),
            ])
            .key("page-card");
        page(card).max_width(720.0).build()
    };

    let mut wide_harness = tree_harness(1200, 640);
    let wide_tree = wide_harness.view_to_tree(make_page()).expect("wide layout");
    let wide_card = bounds(&wide_tree, keyed(&wide_tree, "page-card"));
    let pad_lg = lumina_ui::theme::ThemeContext::current_theme().spacing().lg;
    let expected_wide = 720.0 - 2.0 * pad_lg;
    assert!(
        (wide_card.width - expected_wide).abs() <= 1.0,
        "wide viewport should cap card at 720px minus page padding ({expected_wide}), got {}",
        wide_card.width
    );
    let left_margin = wide_card.x;
    let right_margin = 1200.0 - (wide_card.x + wide_card.width);
    assert!(
        (left_margin - right_margin).abs() <= 1.0 && left_margin > 100.0,
        "wide viewport should center card (margins L={left_margin}, R={right_margin})"
    );

    let mut narrow_harness = tree_harness(420, 640);
    let narrow_tree = narrow_harness
        .view_to_tree(make_page())
        .expect("narrow layout");
    let narrow_card = bounds(&narrow_tree, keyed(&narrow_tree, "page-card"));
    assert!(
        narrow_card.width < 420.0 && narrow_card.width > 340.0,
        "narrow viewport should fill available measure inside page padding, got {}",
        narrow_card.width
    );
}
