//! Navigation: a stack showing its top route's screen.
//!
//! The stack draws only the route on top, its screen filling the frame on
//! the theme's page, a divider across it between the header and the body in
//! the theme's divider colour. The tree states that; pixels confirm the
//! divider shows on the page, in light and dark.

use lumina::ViewId;
use lumina::layout::ViewTree;
use lumina_ui::theme::Theme;

use crate::golden::inspect::{
    assert_reads, bounds, children, over, parent, srgb, style, text_view, theme,
};
use crate::golden::{Rendered, harness, scenes};

const NAV_WIDTH: u32 = 420;
const NAV_HEIGHT: u32 = 320;

/// The screen `Item 1`'s header sits in.
fn screen(tree: &ViewTree) -> ViewId {
    parent(tree, parent(tree, text_view(tree, "Item 1")))
}

/// Asserts the stack shows route 1's screen alone, filling the frame on
/// `theme`'s page, its divider across the screen inside its padding in the
/// theme's divider colour, showing on the page.
#[track_caller]
fn assert_top_route(scene: &Rendered, theme: &dyn Theme) {
    let tree = &scene.tree;
    let colors = theme.colors();
    assert!(
        tree.generate_positioned_text(None)
            .iter()
            .all(|run| run.text != "Item 0"),
        "the route beneath draws nothing"
    );
    let screen = screen(tree);
    let s = bounds(tree, screen);
    assert_eq!(
        (s.x, s.y, s.width, s.height),
        (0.0, 0.0, NAV_WIDTH as f32, NAV_HEIGHT as f32),
        "the screen fills the frame"
    );
    assert_eq!(
        style(tree, screen).background,
        colors.background,
        "the screen's page"
    );

    let divider = children(tree, screen)[1];
    let d = bounds(tree, divider);
    let [_, right, _, left] = tree.get_computed_padding(screen).expect("laid out");
    assert_eq!(
        (d.x, d.width, d.height),
        (s.x + left, s.width - left - right, 1.0),
        "the divider spans the screen inside its padding"
    );
    assert_eq!(
        style(tree, divider).background,
        colors.divider,
        "the divider's colour"
    );

    let page = srgb(colors.background);
    assert_reads(
        scene.pixel(NAV_WIDTH - 1, NAV_HEIGHT - 1),
        page,
        0.5,
        "the page",
    );
    let line = over(colors.divider, colors.background);
    let (x, y) = ((d.x + d.width / 2.0) as u32, d.y as u32);
    assert_reads(scene.pixel(x, y), line, 1.0, "the divider");
    let apart = (0..3)
        .map(|c| (line[c] - page[c]).abs())
        .fold(0.0, f32::max);
    assert!(apart >= 8.0, "the divider is {apart} levels off the page");
}

/// The stack's top route in the light theme.
#[test]
fn navigation_screen() {
    let mut harness = harness(NAV_WIDTH, NAV_HEIGHT);
    let scene = harness
        .render("navigation_screen", scenes::navigation_screen())
        .expect("render");
    assert_top_route(&scene, &*theme());
}

/// The stack's top route in the dark theme, its divider showing on the dark
/// page as on the light one.
#[test]
fn navigation_screen_dark() {
    let mut harness = harness(NAV_WIDTH, NAV_HEIGHT);
    let scene = harness
        .render("navigation_screen_dark", scenes::navigation_screen_dark())
        .expect("render");
    let dark = theme();
    assert!(
        dark.colors().background.luminance() < 0.5,
        "the app is dark"
    );
    assert_top_route(&scene, &*dark);
}
