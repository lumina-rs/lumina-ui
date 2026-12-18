//! Toolbars: icon and menu items in one bar's rhythm.
//!
//! A bar is a row of items the same height on one centre line, a spacer
//! pushing what follows it to the trailing end. The laid-out tree states
//! that, and each item's tint and fill; pixels confirm the icons drew.
//! Text and select toolbar layout checks live in `tests/widget_tree/misc.rs`.

use lumina::layout::ViewTree;
use lumina::{Color, TextureId, ViewId};
use lumina_ui::widgets::IconSource;

use crate::common::inspect::{
    bounds, children, icon_svg, labelled, parent, srgb, style, svg_of, theme,
};
use crate::common::{Rendered, harness, scenes};

const TOOLBAR_WIDTH: u32 = 500;
const TOOLBAR_HEIGHT: u32 = 60;

/// How far a box's centre may sit from where its neighbours put it: layout
/// rounds each edge to a whole pixel on its own, so text, whose box is of
/// fractional size, can land a pixel off.
const ROUNDING: f32 = 1.0;

/// The bar holding the item `id`.
fn bar_of(tree: &ViewTree, id: ViewId) -> ViewId {
    parent(tree, id)
}

/// Asserts each of `items` sits on the bar's centre line.
#[track_caller]
fn assert_on_centre_line(tree: &ViewTree, bar: ViewId, items: &[(ViewId, &str)]) {
    let b = bounds(tree, bar);
    let line = b.y + b.height / 2.0;
    for &(id, what) in items {
        let i = bounds(tree, id);
        let off = i.y + i.height / 2.0 - line;
        assert!(
            off.abs() <= ROUNDING,
            "{what} sits {off} px off the bar's centre line"
        );
    }
}

/// Asserts the icon item `id` draws `source`'s SVG at the theme's icon size
/// in `tint`, resolved to a texture, and that some pixel of it reaches the
/// tint where a stroke covers it.
#[track_caller]
fn assert_icon_item(scene: &Rendered, id: ViewId, source: IconSource, tint: Color, what: &str) {
    let tree = &scene.tree;
    let glyph = children(tree, id)[0];
    assert!(svg_of(tree, glyph) == icon_svg(source), "{what}'s icon");
    assert_ne!(
        style(tree, glyph).texture_id(),
        TextureId::NONE,
        "{what}'s icon resolved"
    );
    assert_eq!(style(tree, glyph).background, tint, "{what}'s tint");
    let size = theme().toolbar().icon_size;
    let g = bounds(tree, glyph);
    assert!(
        (g.width - size).abs() <= ROUNDING && (g.height - size).abs() <= ROUNDING,
        "{what}'s icon is {}×{}, expected {size}",
        g.width,
        g.height
    );
    let target = srgb(tint);
    let nearest = (g.y as u32..(g.y + g.height) as u32)
        .flat_map(|y| (g.x as u32..(g.x + g.width) as u32).map(move |x| (x, y)))
        .map(|(x, y)| {
            let pixel = scene.pixel(x, y);
            (0..3)
                .map(|c| (f32::from(pixel[c]) - target[c]).abs())
                .fold(0.0, f32::max)
        })
        .fold(f32::MAX, f32::min);
    assert!(
        nearest <= 1.0,
        "{what}'s icon reaches its tint only to {nearest} levels"
    );
}

/// Icon items and menu item on one shared GPU harness: icon items in squares
/// on one line with a separator, disabled tint, and spacer pushing Settings to
/// the trailing padding; and the palette menu item wearing the same icon-item
/// square, radius, and resolved icon.
#[test]
fn toolbar_icon_and_menu_items() {
    let mut harness = harness(TOOLBAR_WIDTH, TOOLBAR_HEIGHT);
    let scene = harness
        .render("toolbar_basic", scenes::toolbar_basic())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let (tb, colors) = (theme.toolbar(), theme.colors());
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");

    let [undo, redo, cut, copy, paste, settings] =
        ["Undo", "Redo", "Cut", "Copy", "Paste", "Settings"].map(|label| labelled(tree, label));
    let bar = bar_of(tree, undo);
    let b = bounds(tree, bar);
    assert_eq!(
        [b.x, b.y, b.width, b.height],
        [0.0, 0.0, TOOLBAR_WIDTH as f32, tb.height],
        "the bar"
    );
    assert_eq!(
        bounds(tree, undo).x,
        tb.padding_horizontal,
        "Undo starts at the padding"
    );
    let end = bounds(tree, settings);
    assert_eq!(
        end.x + end.width,
        TOOLBAR_WIDTH as f32 - tb.padding_horizontal,
        "Settings ends at the padding"
    );

    let square = bounds(tree, undo);
    assert_eq!(square.width, square.height, "an icon item is square");
    for (id, what) in [
        (redo, "Redo"),
        (cut, "Cut"),
        (copy, "Copy"),
        (paste, "Paste"),
        (settings, "Settings"),
    ] {
        let i = bounds(tree, id);
        assert_eq!(
            (i.width, i.height),
            (square.width, square.height),
            "{what}'s square"
        );
    }
    assert_on_centre_line(
        tree,
        bar,
        &[
            (undo, "Undo"),
            (cut, "Cut"),
            (paste, "Paste"),
            (settings, "Settings"),
        ],
    );

    let items = children(tree, bar);
    let separator = items[items
        .iter()
        .position(|&id| id == redo)
        .expect("Redo is an item")
        + 1];
    let (s, r, c) = (
        bounds(tree, separator),
        bounds(tree, redo),
        bounds(tree, cut),
    );
    assert!(
        r.x + r.width <= s.x && s.x + s.width <= c.x,
        "the separator sits between Redo and Cut"
    );
    assert_eq!(
        (s.width, s.height),
        (tb.separator_width, tb.height - 2.0 * tb.separator_margin),
        "the separator's size"
    );
    let rule = tb.separator_color.unwrap_or(colors.divider);
    assert_eq!(
        style(tree, separator).background,
        rule,
        "the separator's colour"
    );

    for (id, source, tint, what) in [
        (undo, icons.undo, colors.text, "Undo"),
        (cut, icons.cut, colors.text, "Cut"),
        (
            paste,
            icons.paste,
            colors.text_secondary,
            "Paste, disabled,",
        ),
        (settings, icons.settings, colors.text, "Settings"),
    ] {
        assert_icon_item(&scene, id, source, tint, what);
    }

    // The palette's menu item wears the bar's icon-item dress: Undo's square
    // and radius, the theme's icon size, its icon resolved.
    harness.reset_interaction_state();
    let menu_scene = harness
        .render("toolbar_menu_item", scenes::toolbar_menu_item())
        .expect("render");
    let tree = &menu_scene.tree;
    let (undo, menu) = (labelled(tree, "Undo"), labelled(tree, "Theme"));
    let (u, m) = (bounds(tree, undo), bounds(tree, menu));
    assert_eq!(
        (m.width, m.height),
        (u.width, u.height),
        "the menu item has Undo's square"
    );
    assert_eq!(
        style(tree, menu).corner_radius_steps(),
        style(tree, undo).corner_radius_steps(),
        "and its radius"
    );
    assert_icon_item(&menu_scene, menu, icons.palette, colors.text, "Theme");
    assert_on_centre_line(tree, bar_of(tree, undo), &[(undo, "Undo"), (menu, "Theme")]);
}
