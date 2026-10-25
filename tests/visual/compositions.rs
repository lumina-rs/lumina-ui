//! Compositions: stacks, the responsive grid, the page container, forms, the
//! sidebar and list-detail shells, split views, the status bar and the
//! content states.
//!
//! What these scenes were rendered for is where things go, and the laid-out
//! tree states it exactly: layout rounds every edge to a whole pixel. Pixels
//! are read where only the frame can tell: a fill that must reach the frame,
//! a placeholder resting mid-pulse, a divider over the page.

use lumina::ViewId;
use lumina::layout::{Rect, ViewTree};
use lumina_ui::layout::{hstack, label};
use lumina_ui::theme::{Space, ThemeContext};

use crate::golden::inspect::{
    assert_reads, assert_rect, bounds, children, icon_svg, keyed, over, parent, srgb, style,
    svg_of, text_color, text_view, theme,
};
use crate::golden::{Rendered, WidgetTestHarness, harness, scenes};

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
const MESSAGE_WIDTH: u32 = 420;
const MESSAGE_HEIGHT: u32 = 340;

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
    let mut harness = harness(400, LAYOUT_HEIGHT);
    let scene = harness
        .render("layout_vstack", scenes::layout_vstack())
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(LAYOUT_WIDTH, 200);
    let scene = harness
        .render("layout_hstack_spacer", scenes::layout_hstack_spacer())
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(GRID_WIDTH, GRID_HEIGHT);
    let scene = harness
        .render("layout_responsive_grid", scenes::layout_responsive_grid())
        .expect("render");
    let tree = &scene.tree;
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

/// `page` caps its content at `max_width` and centres it, padded by the
/// theme's large step, and the page's own fill shows in the margins.
#[test]
fn layout_page_container() {
    let mut harness = harness(LAYOUT_WIDTH, LAYOUT_HEIGHT);
    let scene = harness
        .render("layout_page_container", scenes::layout_page_container())
        .expect("render");
    let theme = theme();
    let pad = theme.spacing().lg * theme.density().scale;
    let cap = 400.0;
    let margin = (LAYOUT_WIDTH as f32 - cap) / 2.0;
    assert_rect(
        &scene.tree,
        keyed(&scene.tree, "block"),
        [margin + pad, pad, cap - 2.0 * pad, 180.0],
        "the capped block",
    );
    assert_reads(
        scene.pixel(margin as u32 / 2, 150),
        srgb(scenes::PLACEHOLDER_PAGE),
        0.5,
        "the left margin",
    );
    assert_reads(
        scene.pixel(LAYOUT_WIDTH - margin as u32 / 2, 150),
        srgb(scenes::PLACEHOLDER_PAGE),
        0.5,
        "the right margin",
    );
    assert_reads(
        scene.pixel(LAYOUT_WIDTH / 2, 100),
        srgb(scenes::PLACEHOLDER_BLUE),
        0.5,
        "the block",
    );
}

// =============================================================================
// Forms
// =============================================================================

/// The width a caption takes on its own: what an `Auto` label track holding
/// it as its widest label must be.
fn caption_width(harness: &mut WidgetTestHarness, caption: &str) -> f32 {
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
    let mut harness = harness(GRID_WIDTH, GRID_HEIGHT);
    let gutter = caption_width(&mut harness, "Phone number");
    let scene = harness
        .render(
            "layout_form_single_column",
            scenes::layout_form_single_column(),
        )
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(GRID_WIDTH, GRID_HEIGHT);
    let first_gutter = ["First name", "Email address", "City"]
        .map(|caption| caption_width(&mut harness, caption))
        .into_iter()
        .fold(0.0, f32::max);
    let second_gutter = ["Last name", "Phone", "Notes"]
        .map(|caption| caption_width(&mut harness, caption))
        .into_iter()
        .fold(0.0, f32::max);
    let scene = harness
        .render("layout_form_two_column", scenes::layout_form_two_column())
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(COMPACT_WIDTH, COMPACT_HEIGHT);
    let scene = harness
        .render("layout_form_compact", scenes::layout_form_compact())
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(820, SHELL_HEIGHT);
    let scene = harness
        .render("layout_sidebar_docked", scenes::layout_sidebar_docked())
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(1200, SHELL_HEIGHT);
    let scene = harness
        .render("layout_sidebar_expanded", scenes::layout_sidebar_expanded())
        .expect("render");
    let tree = &scene.tree;
    assert_docked(tree, keyed(tree, "nav"), keyed(tree, "main"), 1200);
}

/// At Compact the sidebar leaves the flow: a slim bar at the top holds the
/// toggle that opens it as a drawer, the main content fills the rest, and
/// the closed drawer puts no sidebar in the tree.
#[test]
fn layout_sidebar_compact() {
    let mut harness = harness(COMPACT_WIDTH, COMPACT_HEIGHT);
    let scene = harness
        .render("layout_sidebar_compact", scenes::layout_sidebar_compact())
        .expect("render");
    let tree = &scene.tree;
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
        .find(|request| request.source.data == icon_svg(icons.sidebar.clone()))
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
    let mut harness = harness(900, SHELL_HEIGHT);
    let scene = harness
        .render("layout_list_detail_wide", scenes::layout_list_detail_wide())
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(COMPACT_WIDTH, COMPACT_HEIGHT);
    let scene = harness
        .render(
            "layout_list_detail_compact_list",
            scenes::layout_list_detail_compact_list(),
        )
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(COMPACT_WIDTH, COMPACT_HEIGHT);
    let scene = harness
        .render(
            "layout_list_detail_compact_detail",
            scenes::layout_list_detail_compact_detail(),
        )
        .expect("render");
    let tree = &scene.tree;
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
    let mut harness = harness(SPLIT_WIDTH, SPLIT_HEIGHT);
    let scene = harness
        .render("split_basic", scenes::split_basic())
        .expect("render");
    let tree = &scene.tree;
    assert_split(tree, text_view(tree, "Left Pane"), 0.4, true);
}

/// A vertical split at ratio 0.5 divides the height the same way.
#[test]
fn split_vertical() {
    let mut harness = harness(SPLIT_WIDTH, SPLIT_HEIGHT);
    let scene = harness
        .render("split_vertical", scenes::split_vertical())
        .expect("render");
    let tree = &scene.tree;
    assert_split(tree, text_view(tree, "Top Pane"), 0.5, false);
}

/// `.dark()` takes the dark theme's divider and grip, over the dark page.
#[test]
fn split_dark() {
    let mut harness = harness(SPLIT_WIDTH, SPLIT_HEIGHT);
    let scene = harness
        .render("split_dark", scenes::split_dark())
        .expect("render");
    let tree = &scene.tree;
    let [_, divider, _] = assert_split(tree, text_view(tree, "Sidebar"), 0.3, true);

    let dark = ThemeContext::current_dark();
    let colors = dark.colors();
    let line = dark.split_view().divider_color.unwrap_or(colors.divider);
    assert_eq!(
        style(tree, divider).background,
        line,
        "the divider's colour"
    );
    let grip = children(tree, divider)[0];
    let handle = dark
        .split_view()
        .handle_color
        .unwrap_or(colors.text_secondary);
    assert_eq!(style(tree, grip).background, handle, "the grip's colour");

    // Away from the grip, the divider composites over the split's own fill.
    let b = bounds(tree, divider);
    assert_reads(
        scene.pixel((b.x + b.width / 2.0) as u32, 20),
        over(line, colors.background),
        1.0,
        "the divider",
    );
}

/// Asserts the split holding `first` divides its frame at `ratio` and
/// returns its parts.
#[track_caller]
fn assert_split(tree: &ViewTree, first: ViewId, ratio: f32, horizontal: bool) -> [ViewId; 3] {
    let parts @ [first_pane, divider, second_pane] = split_parts(tree, first);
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
    parts
}

// =============================================================================
// Status bar
// =============================================================================

/// The status bar spans its frame at the theme's height; its leading section
/// starts at the padding, its trailing section ends there, and its centre
/// section sits in the bar's middle whatever the other two hold.
#[test]
fn status_bar_basic() {
    let mut harness = harness(STATUS_BAR_WIDTH, STATUS_BAR_HEIGHT);
    let scene = harness
        .render("status_bar_basic", scenes::status_bar_basic())
        .expect("render");
    let tree = &scene.tree;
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

// =============================================================================
// Content states
// =============================================================================

/// Asserts the centred message whose title is `title`: icon, title,
/// description and action stacked in that order, each centred across the
/// pane, the stack centred down it. Returns the icon and the action.
#[track_caller]
fn assert_centred_message(
    tree: &ViewTree,
    title: &str,
    description: &str,
    action: &str,
) -> (ViewId, ViewId) {
    let pane = frame(MESSAGE_WIDTH, MESSAGE_HEIGHT);
    let text_group = parent(tree, text_view(tree, title));
    let parts = children(tree, parent(tree, text_group));
    let [icon, group, button] = parts[..] else {
        panic!("the message holds an icon, its text and an action");
    };
    assert_eq!(
        group, text_group,
        "the text sits between the icon and the action"
    );
    assert_eq!(button, text_view(tree, action), "the action comes last");

    let stacked = [
        (icon, "the icon"),
        (text_view(tree, title), "the title"),
        (text_view(tree, description), "the description"),
        (button, "the action"),
    ];
    let mut previous_bottom = 0.0;
    for (id, what) in stacked {
        let b = bounds(tree, id);
        assert_centred(b, pane, true, what);
        assert!(
            b.y >= previous_bottom,
            "{what} is below what comes before it"
        );
        assert!(b.x >= 0.0 && right(b) <= pane.width, "{what} fits the pane");
        previous_bottom = bottom(b);
    }
    let stack = Rect {
        y: bounds(tree, icon).y,
        height: previous_bottom - bounds(tree, icon).y,
        ..pane
    };
    assert_centred(stack, pane, false, "the message");
    (icon, button)
}

/// The action is a primary button, and its fill reaches the frame as the
/// accent.
#[track_caller]
fn assert_primary_action(scene: &Rendered, action: ViewId) {
    let accent = theme()
        .button()
        .primary_background
        .expect("the theme names its accent");
    assert_eq!(
        style(&scene.tree, action).background,
        accent,
        "the action's fill"
    );
    let b = bounds(&scene.tree, action);
    let (x, y) = ((b.x + 4.0) as u32, (b.y + b.height / 2.0) as u32);
    assert_reads(scene.pixel(x, y), srgb(accent), 0.5, "the action");
}

/// An empty state centres its icon, title, description and action in its
/// pane; the icon takes the tertiary text colour and the action the accent.
#[test]
fn content_empty_state() {
    let mut harness = harness(MESSAGE_WIDTH, MESSAGE_HEIGHT);
    let scene = harness
        .render("content_empty_state", scenes::content_empty_state())
        .expect("render");
    let tree = &scene.tree;
    let (icon, action) = assert_centred_message(
        tree,
        "No documents",
        "Documents you save will show up here.",
        "New document",
    );
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    assert!(
        svg_of(tree, icon) == icon_svg(icons.document.clone()),
        "the icon is the document"
    );
    assert_eq!(
        style(tree, icon).background,
        theme.colors().text_tertiary,
        "the icon's tint"
    );
    assert_primary_action(&scene, action);
}

/// An error state centres the icon set's error icon, tinted with the error
/// colour, over its headline, description and retry action.
#[test]
fn content_error_state() {
    let mut harness = harness(MESSAGE_WIDTH, MESSAGE_HEIGHT);
    let scene = harness
        .render("content_error_state", scenes::content_error_state())
        .expect("render");
    let tree = &scene.tree;
    let (icon, action) = assert_centred_message(
        tree,
        "Couldn't load messages",
        "Check your connection and try again.",
        "Try again",
    );
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    assert!(
        svg_of(tree, icon) == icon_svg(icons.error.clone()),
        "the icon is the error icon"
    );
    assert_eq!(
        style(tree, icon).background,
        theme.colors().error,
        "the icon's tint"
    );
    assert_primary_action(&scene, action);
}

/// The skeleton's shapes compose a card placeholder: a circle beside two
/// lines, a block, and a paragraph whose last line is 60% wide. At rest the
/// pulse holds each shape at the middle of its range, so every fill reads
/// the text colour at 0.7 of its alpha over the pane.
#[test]
fn content_skeleton() {
    let mut harness = harness(392, 360);
    let scene = harness
        .render("content_skeleton", scenes::content_skeleton())
        .expect("render");
    let tree = &scene.tree;
    let pad = space(tree, Space::Xl);
    let rect = |id: ViewId| {
        let b = bounds(tree, id);
        [b.x, b.y, b.width, b.height]
    };
    let [header, block, paragraph] = children(tree, keyed(tree, "skeleton"))[..] else {
        panic!("the skeleton is a header, a block and a paragraph");
    };
    let [circle, lines] = children(tree, header)[..] else {
        panic!("the header is a circle beside its lines");
    };
    let (circle, block) = (rect(circle), rect(block));
    let lines: Vec<[f32; 4]> = children(tree, lines).into_iter().map(rect).collect();
    let [first_line, second_line] = lines[..] else {
        panic!("the header has two lines");
    };
    let paragraph: Vec<[f32; 4]> = children(tree, paragraph).into_iter().map(rect).collect();
    let beside = pad + 48.0 + space(tree, Space::Lg);
    assert_eq!(circle, [pad, pad, 48.0, 48.0], "the circle");
    assert_eq!(
        [first_line[0], first_line[2], first_line[3]],
        [beside, 160.0, 14.0],
        "the first line"
    );
    assert_eq!(
        [second_line[0], second_line[2], second_line[3]],
        [beside, 100.0, 14.0],
        "the second line"
    );
    assert_eq!(
        [block[0], block[2], block[3]],
        [pad, 340.0, 120.0],
        "the block"
    );
    let full = 392.0 - 2.0 * pad;
    let widths: Vec<f32> = paragraph.iter().map(|line| line[2]).collect();
    assert_eq!(
        widths,
        [full, full, (0.6 * full + pad).round() - pad],
        "the paragraph's lines"
    );

    let theme = theme();
    let colors = theme.colors();
    let fill = colors.text.with_alpha(0.09 * 0.7);
    let (x, y) = (block[0] + block[2] / 2.0, block[1] + block[3] / 2.0);
    assert_reads(
        scene.pixel(x as u32, y as u32),
        over(fill, colors.surface),
        1.0,
        "the block at rest",
    );
}
