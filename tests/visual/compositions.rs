//! Compositions: the page container, dark split view, content empty/error
//! states, and loading skeleton.
//!
//! Pure layout and token checks for stacks, grids, forms, sidebar/list-detail
//! shells, light splits, and the status bar live in
//! `tests/widget_tree/compositions.rs`. The scenes here keep GPU renders where
//! only the frame can confirm composited pixels: a fill reaching the margins,
//! a divider over a dark page, a primary action fill, and a placeholder
//! resting mid-pulse.

use lumina::ViewId;
use lumina::layout::{Rect, ViewTree};
use lumina_ui::theme::{Space, ThemeContext};

use crate::common::inspect::{
    assert_reads, assert_rect, bounds, children, icon_svg, keyed, over, parent, srgb, style,
    svg_of, text_view, theme,
};
use crate::common::{Rendered, harness, scenes};

const LAYOUT_WIDTH: u32 = 600;
const LAYOUT_HEIGHT: u32 = 300;
const SPLIT_WIDTH: u32 = 500;
const SPLIT_HEIGHT: u32 = 300;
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
// Page container
// =============================================================================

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
// Split view
// =============================================================================

/// The first pane, divider and second pane of the split whose first pane
/// holds `first`.
fn split_parts(tree: &ViewTree, first: ViewId) -> [ViewId; 3] {
    let parts = children(tree, parent(tree, parent(tree, first)));
    [parts[0], parts[1], parts[2]]
}

/// Asserts the horizontal split holding `first` divides its frame at `ratio`
/// and returns its parts.
#[track_caller]
fn assert_horizontal_split(tree: &ViewTree, first: ViewId, ratio: f32) -> [ViewId; 3] {
    let parts @ [first_pane, divider, second_pane] = split_parts(tree, first);
    let split = theme().split_view().clone();
    let (along, across) = (SPLIT_WIDTH as f32, SPLIT_HEIGHT as f32);
    let cut = (ratio * (along - split.divider_width)).round();
    assert_rect(tree, first_pane, [0.0, 0.0, cut, across], "the first pane");
    assert_rect(
        tree,
        divider,
        [cut, 0.0, split.divider_width, across],
        "the divider",
    );
    let after = cut + split.divider_width;
    assert_rect(
        tree,
        second_pane,
        [after, 0.0, along - after, across],
        "the second pane",
    );

    let (d, grip) = (
        bounds(tree, divider),
        bounds(tree, children(tree, divider)[0]),
    );
    assert_eq!(grip.height, split.handle_length, "the grip's length");
    assert_centred(grip, d, true, "the grip");
    assert_centred(grip, d, false, "the grip");
    parts
}

/// `.dark()` takes the dark theme's divider and grip, over the dark page.
#[test]
fn split_dark() {
    let mut harness = harness(SPLIT_WIDTH, SPLIT_HEIGHT);
    let scene = harness
        .render("split_dark", scenes::split_dark())
        .expect("render");
    let tree = &scene.tree;
    let [_, divider, _] = assert_horizontal_split(tree, text_view(tree, "Sidebar"), 0.3);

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

/// `.divider_inset(20.0)` + `.background(Color::TRANSPARENT)` keeps the divider
/// short of rounded pane corners and lets the backdrop show in the inset gaps.
#[test]
fn split_inset_rounded() {
    let mut harness = harness(SPLIT_WIDTH, SPLIT_HEIGHT);
    let scene = harness
        .render("split_inset_rounded", scenes::split_inset_rounded())
        .expect("render");
    let tree = &scene.tree;
    let [_, divider, _] = split_parts(tree, text_view(tree, "Sidebar"));

    let t = theme();
    let split = t.split_view().clone();
    let line = split.divider_color.unwrap_or(t.colors().divider);
    let backdrop = lumina::Color::hex(0x0F172A);

    let b = bounds(tree, divider);
    assert!(
        (b.y - 20.0).abs() <= ROUNDING,
        "inset divider starts at y=20, got {b:?}"
    );
    assert!(
        (b.height - (SPLIT_HEIGHT as f32 - 40.0)).abs() <= ROUNDING,
        "inset divider spans height - 40, got {b:?}"
    );

    let mid_x = (b.x + b.width / 2.0) as u32;
    assert_reads(
        scene.pixel(mid_x, 6),
        srgb(backdrop),
        1.0,
        "top inset gap shows backdrop, not divider or theme background",
    );
    assert_reads(
        scene.pixel(mid_x, SPLIT_HEIGHT - 6),
        srgb(backdrop),
        1.0,
        "bottom inset gap shows backdrop, not divider or theme background",
    );
    assert_reads(
        scene.pixel(mid_x, 40),
        over(line, backdrop),
        1.0,
        "inset divider composites over backdrop",
    );
}

/// `.divider_width(1.0)` draws a crisp 1px hairline at rest while its
/// decoupled 8px hit-slop zone triggers the 3px centered hover highlight when
/// the pointer sits 3px off the line.
#[test]
fn split_single_pixel() {
    let mut harness = harness(SPLIT_WIDTH, SPLIT_HEIGHT);
    let rest = harness
        .render("split_single_pixel", scenes::split_single_pixel())
        .expect("render rest");
    let tree = &rest.tree;
    let [first, divider, second] = split_parts(tree, text_view(tree, "Left"));

    let b = bounds(tree, divider);
    assert!(
        (b.width - 1.0).abs() <= ROUNDING,
        "1px visual divider width, got {b:?}"
    );
    assert!(
        (bounds(tree, first).right() - b.x).abs() <= ROUNDING,
        "first pane sits flush against 1px divider"
    );
    assert!(
        (bounds(tree, second).x - b.right()).abs() <= ROUNDING,
        "second pane sits flush against 1px divider"
    );

    // At rest, pixels 1px to the left and right of the hairline show pane fills.
    let left_bg = lumina::Color::hex(0xF8FAFC);
    let right_bg = lumina::Color::hex(0xF1F5F9);
    let dx = b.x.round() as u32;
    assert_reads(
        rest.pixel(dx.saturating_sub(1), 60),
        srgb(left_bg),
        1.0,
        "pixel immediately left of 1px hairline is untouched at rest",
    );
    assert_reads(
        rest.pixel(dx + 1, 60),
        srgb(right_bg),
        1.0,
        "pixel immediately right of 1px hairline is untouched at rest",
    );

    // Hovering 3px left of the 1px hairline (inside the 8px hit-slop zone)
    // must hit the divider and trigger the 3px centered hover highlight.
    let mut tree = rest.tree;
    let probe_x = b.x - 3.0;
    harness.pointer(
        &mut tree,
        lumina::PointerEventKind::Move,
        lumina::PointerEvent::new(probe_x, 60.0),
    );
    let hovered = harness
        .render_tree("split_single_pixel_hover", tree)
        .expect("render hovered");

    let t = theme();
    let hover_color = t
        .split_view()
        .divider_hover_color
        .unwrap_or(t.colors().primary.with_alpha(0.3));
    assert_reads(
        hovered.pixel(dx.saturating_sub(1), 60),
        over(hover_color, left_bg),
        2.0,
        "1px left of hairline shows the 3px hover bloom when hovered inside hit slop",
    );
    assert_reads(
        hovered.pixel(dx + 1, 60),
        over(hover_color, right_bg),
        2.0,
        "1px right of hairline shows the 3px hover bloom when hovered inside hit slop",
    );
    assert_reads(
        hovered.pixel(dx.saturating_sub(2), 60),
        srgb(left_bg),
        1.0,
        "2px left of hairline stays untouched pane background",
    );
    assert_reads(
        hovered.pixel(dx + 2, 60),
        srgb(right_bg),
        1.0,
        "2px right of hairline stays untouched pane background",
    );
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

/// Empty and error content states: each centres its icon, title, description
/// and primary action in its pane, tinted with tertiary text or the error
/// colour respectively.
#[test]
fn content_empty_and_error_states() {
    let mut harness = harness(MESSAGE_WIDTH, MESSAGE_HEIGHT);

    // Empty state
    {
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
            svg_of(tree, icon) == icon_svg(icons.document),
            "the icon is the document"
        );
        assert_eq!(
            style(tree, icon).background,
            theme.colors().text_tertiary,
            "the icon's tint"
        );
        assert_primary_action(&scene, action);
    }

    harness.reset_interaction_state();

    // Error state
    {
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
            svg_of(tree, icon) == icon_svg(icons.error),
            "the icon is the error icon"
        );
        assert_eq!(
            style(tree, icon).background,
            theme.colors().error,
            "the icon's tint"
        );
        assert_primary_action(&scene, action);
    }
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
