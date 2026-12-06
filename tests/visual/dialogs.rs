//! Dialogs with title icons.
//!
//! Pure layout, token, dark-contrast, and popover keyboard tests live in
//! `tests/widget_tree/dialogs.rs`. Pixels here confirm the title icons
//! actually rasterize inside their squares.

use lumina_ui::theme::Theme;
use lumina_ui::widgets::IconSource;

use crate::common::inspect::{
    bounds, children, icon_svg, labelled, over, page, srgb, style, svg_of, text_view, theme,
};
use crate::common::{Rendered, harness, scenes};

/// Asserts the title of `panel` leads with `source`'s icon at one and a half
/// times the title's size, centred on the title's line, in the title's
/// colour, and that the icon drew: some of its pixels reach the colour and
/// most do not, which neither an empty nor a solid square does.
#[track_caller]
fn assert_title_icon(scene: &Rendered, theme: &dyn Theme, title: &str, source: IconSource) {
    let tree = &scene.tree;
    let (colors, d) = (theme.colors(), theme.dialog());
    let tint = d.title_color.unwrap_or(colors.text);
    let words = text_view(tree, title);
    let row = children(tree, labelled(tree, title))[0];
    let glyph = children(tree, row)[0];
    assert_eq!(children(tree, row)[1], words, "the icon leads the title");
    assert!(svg_of(tree, glyph) == icon_svg(source), "{title}'s icon");
    let size = theme.text_style(d.title_text).size * 1.5;
    let (g, w) = (bounds(tree, glyph), bounds(tree, words));
    assert_eq!((g.width, g.height), (size, size), "{title}'s icon size");
    assert!(
        ((g.y + g.height / 2.0) - (w.y + w.height / 2.0)).abs() <= 0.5,
        "{title}'s icon is centred on the title"
    );
    assert_eq!(style(tree, glyph).background, tint, "{title}'s icon colour");

    let (ink, ground) = (
        srgb(tint),
        over(d.background.unwrap_or(colors.surface_elevated), page()),
    );
    let (mut inked, mut total) = (0, 0);
    for y in g.y as u32..(g.y + g.height) as u32 {
        for x in g.x as u32..(g.x + g.width) as u32 {
            let p = scene.pixel(x, y);
            let reached = (0..3)
                .filter(|&c| (ink[c] - ground[c]).abs() > 8.0)
                .map(|c| (f32::from(p[c]) - ground[c]) / (ink[c] - ground[c]))
                .fold(f32::MAX, f32::min);
            total += 1;
            inked += usize::from(reached >= 0.5);
        }
    }
    let share = inked as f32 / total as f32;
    assert!(
        (0.05..=0.7).contains(&share),
        "{title}'s icon inks {:.0}% of its square",
        share * 100.0
    );
}

/// Each dialog's title leads with the theme's icon for what it says: a
/// warning on the danger dialog, information on the alert.
#[test]
fn dialog_with_icons() {
    let mut harness = harness(550, 440);
    let scene = harness
        .render("dialog_with_icons", scenes::dialog_with_icons())
        .expect("render");
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let alert = bounds(&scene.tree, labelled(&scene.tree, "Settings Saved"));
    assert!(
        alert.y + alert.height <= 440.0,
        "both dialogs fit the frame"
    );
    assert_title_icon(&scene, &*theme, "Delete Project?", icons.warning);
    assert_title_icon(&scene, &*theme, "Settings Saved", icons.info);
}
