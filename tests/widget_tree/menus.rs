//! Menus (CPU tree & layout tests): the standalone menu button.

use lumina::Color;
use lumina::layout::Rect;

use crate::common::inspect::{bounds, children, icon_svg, labelled, style, svg_of, theme};
use crate::common::{scenes, tree_harness};

/// The centre of `r` on each axis.
fn centre(r: Rect) -> (f32, f32) {
    (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

/// Outside a bar, a menu button takes an icon button's dress: a square a
/// quarter of its icon's size wider on each side, the icon centred in the
/// theme's text colour, and no fill at rest.
#[test]
fn menu_button_standalone() {
    let mut harness = tree_harness(140, 80);
    let tree = harness
        .view_to_tree(scenes::menu_button_standalone())
        .expect("layout");
    let tree = &tree;
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let trigger = labelled(tree, "Theme");
    let glyph = children(tree, trigger)[0];
    let (t, g) = (bounds(tree, trigger), bounds(tree, glyph));
    assert_eq!((g.width, g.height), (24.0, 24.0), "the icon's size");
    assert_eq!(
        (t.width, t.height),
        (36.0, 36.0),
        "the square: the icon and a quarter of it each side"
    );
    assert_eq!(centre(g), centre(t), "the icon is centred");
    assert!(svg_of(tree, glyph) == icon_svg(icons.palette), "the icon");
    assert_eq!(
        style(tree, glyph).background,
        theme.colors().text,
        "the icon's tint"
    );
    assert_eq!(
        style(tree, trigger).background,
        Color::TRANSPARENT,
        "no fill at rest"
    );
}
