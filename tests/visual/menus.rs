//! Menus, menu bars and the standalone menu button.
//!
//! A menu is a column of rows at the theme's height, every label starting on
//! one edge and every shortcut ending on another; a selection paints one row
//! and the text over it. A menu bar is a row of titles at its height, or a
//! sidebar of square icon cells. The laid-out tree states all of that.
//! Pixels confirm what only a frame shows: Aqua's stripes, the page around a
//! dark menu, and the ink of a check mark, a chevron and an icon.

use lumina::layout::{Rect, ViewTree};
use lumina::{Color, CursorStyle, Role, Shadow, Shortcut, ViewId};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::widgets::IconSource;

use crate::common::inspect::{
    assert_border, assert_reads, bounds, children, icon_svg, labelled, over, page, parent, srgb,
    style, svg_of, text_color, text_view, theme,
};
use crate::common::{Rendered, harness, scenes};

const MENU_WIDTH: u32 = 300;
const MENU_HEIGHT: u32 = 250;
const MENU_FULL_HEIGHT: u32 = 350;
const BAR_WIDTH: u32 = 500;
const BAR_HEIGHT: u32 = 60;
const SIDEBAR_FRAME_WIDTH: u32 = 300;
const SIDEBAR_FRAME_HEIGHT: u32 = 200;

/// How far a box's centre may sit from where its neighbours put it: layout
/// rounds each edge to a whole pixel on its own, so text, whose box is of
/// fractional size, can land a pixel off.
const ROUNDING: f32 = 1.0;

/// The colours a menu resolves from `theme`, as the menu resolves them.
struct MenuTokens {
    surface: Color,
    text: Color,
    disabled_text: Color,
    shortcut: Color,
    chevron: Color,
    selected_fill: Color,
    selected_text: Color,
    separator: Color,
    section: Color,
}

impl MenuTokens {
    fn of(theme: &dyn Theme) -> Self {
        let (colors, m) = (theme.colors(), theme.menu());
        let shortcut = m.shortcut_color.unwrap_or(colors.text_secondary);
        Self {
            surface: m.background.unwrap_or(colors.surface_elevated),
            text: colors.text,
            disabled_text: colors.text.with_alpha(0.4),
            shortcut,
            chevron: m.chevron_color.unwrap_or(shortcut),
            selected_fill: m.selected_background.unwrap_or(colors.primary),
            selected_text: m.selected_text.unwrap_or(Color::WHITE),
            separator: m.separator_color.unwrap_or(colors.divider),
            section: m.section_color.unwrap_or(colors.text_secondary),
        }
    }
}

/// The right edge of `r`.
fn right(r: Rect) -> f32 {
    r.x + r.width
}

/// The centre of `r` on each axis.
fn centre(r: Rect) -> (f32, f32) {
    (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

/// Asserts the rows labelled `labels` are each the theme's row height, inset
/// from the menu's edges by the theme's highlight inset, and that their
/// labels start on one edge. Returns the rows in order.
#[track_caller]
fn assert_rows(tree: &ViewTree, theme: &dyn Theme, labels: &[&str]) -> Vec<ViewId> {
    let m = theme.menu();
    let rows: Vec<ViewId> = labels.iter().map(|&label| labelled(tree, label)).collect();
    let menu = bounds(tree, menu_holding(tree, rows[0]));
    let label_left = bounds(tree, text_view(tree, labels[0])).x;
    for (&row, &label) in rows.iter().zip(labels) {
        let r = bounds(tree, row);
        assert_eq!(r.height, m.item_height, "{label}'s row height");
        assert_eq!(
            (r.x, right(r)),
            (menu.x + m.highlight_inset, right(menu) - m.highlight_inset),
            "{label}'s row spans the menu inside its inset"
        );
        assert_eq!(
            bounds(tree, text_view(tree, label)).x,
            label_left,
            "{label} starts where every label does"
        );
    }
    rows
}

/// The menu a row sits in: a row with a submenu is wrapped in the trigger
/// that opens it.
fn menu_holding(tree: &ViewTree, row: ViewId) -> ViewId {
    let mut id = parent(tree, row);
    while tree
        .view_at(id)
        .is_some_and(|view| view.a11y().role != Role::Menu)
    {
        id = parent(tree, id);
    }
    id
}

/// Asserts the menu at `id` wears the theme's surface: its fill, border,
/// radius and shadow.
#[track_caller]
fn assert_surface(tree: &ViewTree, theme: &dyn Theme, id: ViewId) {
    let (colors, m) = (theme.colors(), theme.menu());
    let s = style(tree, id);
    assert_eq!(
        s.background,
        MenuTokens::of(theme).surface,
        "the menu's fill"
    );
    assert_border(
        tree,
        id,
        m.border_width,
        m.border_color.unwrap_or(colors.border),
        "the menu",
    );
    assert_eq!(
        s.corner_radii_px(),
        [m.corner_radius; 4],
        "the menu's radius"
    );
    assert_eq!(
        s.box_shadows,
        vec![Shadow {
            offset: [0.0, m.shadow / 3.0],
            blur: m.shadow,
            spread: 0.0,
            color: m.shadow_color,
            inset: false,
        }],
        "the menu's shadow"
    );
}

/// Asserts some pixel of `rect` reaches at least half way from `ground` to
/// `ink` in every channel that differs: a stroke drew there, which no
/// antialiasing rule can thin to nothing.
#[track_caller]
fn assert_ink(scene: &Rendered, rect: Rect, ink: [f32; 3], ground: [f32; 3], what: &str) {
    let reached = pixels_in(rect)
        .map(|(x, y)| {
            let p = scene.pixel(x, y);
            (0..3)
                .filter(|&c| (ink[c] - ground[c]).abs() > 8.0)
                .map(|c| (f32::from(p[c]) - ground[c]) / (ink[c] - ground[c]))
                .fold(f32::MAX, f32::min)
        })
        .fold(0.0, f32::max);
    assert!(
        reached >= 0.5,
        "{what} reaches only {reached:.2} of the way to its ink"
    );
}

/// Asserts no pixel of `rect` leaves `ground` by more than `tolerance`
/// levels: nothing drew there.
#[track_caller]
fn assert_no_ink(scene: &Rendered, rect: Rect, ground: [f32; 3], tolerance: f32, what: &str) {
    for (x, y) in pixels_in(rect) {
        assert_reads(scene.pixel(x, y), ground, tolerance, what);
    }
}

/// The pixels whose centres lie inside `rect`.
fn pixels_in(rect: Rect) -> impl Iterator<Item = (u32, u32)> {
    let (x0, x1) = (rect.x.round() as u32, right(rect).round() as u32);
    let (y0, y1) = (rect.y.round() as u32, (rect.y + rect.height).round() as u32);
    (y0..y1).flat_map(move |y| (x0..x1).map(move |x| (x, y)))
}

/// Asserts each of `points` shows `page`.
#[track_caller]
fn assert_page_at(scene: &Rendered, points: &[(u32, u32)], page: Color) {
    for &(x, y) in points {
        assert_reads(
            scene.pixel(x, y),
            srgb(page),
            0.5,
            &format!("the page at ({x}, {y})"),
        );
    }
}

/// The four corners of a `width × height` frame.
fn corners(width: u32, height: u32) -> [(u32, u32); 4] {
    [
        (0, 0),
        (width - 1, 0),
        (0, height - 1),
        (width - 1, height - 1),
    ]
}

/// Rows at the theme's height under the menu's top padding, labels on one
/// edge and shortcuts on another, on the theme's surface, floating clear of
/// the frame.
#[test]
fn menu_basic() {
    let mut harness = harness(MENU_WIDTH, MENU_HEIGHT);
    let scene = harness
        .render("menu_basic", scenes::menu_basic())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let m = theme.menu();
    let tokens = MenuTokens::of(&*theme);

    let entries = [
        ("Cut", Shortcut::cut()),
        ("Copy", Shortcut::copy()),
        ("Paste", Shortcut::paste()),
    ];
    let rows = assert_rows(tree, &*theme, &entries.each_ref().map(|(label, _)| *label));
    let menu = menu_holding(tree, rows[0]);
    let mb = bounds(tree, menu);
    assert!(
        mb.width >= m.min_width,
        "the menu is at least its min width"
    );
    for (i, &row) in rows.iter().enumerate() {
        assert_eq!(
            bounds(tree, row).y,
            mb.y + m.padding + i as f32 * m.item_height,
            "row {i} follows the one above it"
        );
        assert_eq!(
            style(tree, row).background,
            Color::TRANSPARENT,
            "row {i} at rest"
        );
    }
    for ((label, shortcut), &row) in entries.iter().zip(&rows) {
        assert_eq!(text_color(tree, label), tokens.text, "{label}'s colour");
        let display = shortcut.display();
        assert_eq!(
            right(bounds(tree, text_view(tree, &display))),
            right(bounds(tree, row)) - m.item_padding,
            "{display} ends at the row's padding"
        );
        assert_eq!(
            text_color(tree, &display),
            tokens.shortcut,
            "{display}'s colour"
        );
    }
    assert_surface(tree, &*theme, menu);

    let (cx, cy) = centre(mb);
    assert!(
        (cx - MENU_WIDTH as f32 / 2.0).abs() <= ROUNDING
            && (cy - MENU_HEIGHT as f32 / 2.0).abs() <= ROUNDING,
        "the menu floats at the frame's centre, its shadow clear of the edges"
    );
    // Between Cut's label and its shortcut, nothing but the surface.
    let gap = Rect::new(
        right(bounds(tree, text_view(tree, "Cut"))) + 2.0,
        bounds(tree, rows[0]).y + 2.0,
        8.0,
        m.item_height - 4.0,
    );
    assert_no_ink(
        &scene,
        gap,
        over(tokens.surface, page()),
        1.0,
        "the menu's surface",
    );
}

/// Section headers in the section style, a disabled row's dimmed text and no
/// pointer, a separator across the menu, and one label column for every
/// row: a check mark in Bold's slot, the slot empty for every other row.
#[test]
fn menu_full() {
    let mut harness = harness(MENU_WIDTH, MENU_FULL_HEIGHT);
    let scene = harness
        .render("menu_full", scenes::menu_full())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let m = theme.menu();
    let tokens = MenuTokens::of(&*theme);
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");

    let labels = ["Undo", "Redo", "Bold", "Italic"];
    let rows = assert_rows(tree, &*theme, &labels);
    let [undo, redo, bold, italic] = [rows[0], rows[1], rows[2], rows[3]];
    let menu = menu_holding(tree, undo);
    assert_surface(tree, &*theme, menu);

    for section in ["Edit", "Format"] {
        let header = labelled(tree, section);
        assert_eq!(
            bounds(tree, header).height,
            m.item_height,
            "the {section} header's height"
        );
        assert_eq!(
            text_color(tree, section),
            tokens.section,
            "the {section} header's colour"
        );
    }
    assert_eq!(text_color(tree, "Undo"), tokens.text, "Undo's colour");
    assert_eq!(
        text_color(tree, "Redo"),
        tokens.disabled_text,
        "Redo, disabled,"
    );
    assert_eq!(
        style(tree, undo).cursor,
        CursorStyle::Pointer,
        "Undo's cursor"
    );
    assert_ne!(
        style(tree, redo).cursor,
        CursorStyle::Pointer,
        "Redo, disabled, takes no pointer"
    );

    let items = children(tree, menu);
    let separator = items[items
        .iter()
        .position(|&id| id == redo)
        .expect("Redo is in the menu")
        + 1];
    let rule = children(tree, separator)[0];
    let (mb, r) = (bounds(tree, menu), bounds(tree, rule));
    assert_eq!(
        (r.x, right(r), r.height),
        (
            mb.x + m.separator_inset,
            right(mb) - m.separator_inset,
            m.separator_height
        ),
        "the separator spans the menu inside its inset"
    );
    assert_eq!(
        style(tree, rule).background,
        tokens.separator,
        "the separator's colour"
    );

    let surface = over(tokens.surface, page());
    let check = children(tree, bold)[0];
    assert!(
        svg_of(tree, check) == icon_svg(icons.checkmark),
        "Bold's slot holds the check mark"
    );
    assert_ink(
        &scene,
        bounds(tree, check),
        srgb(tokens.text),
        surface,
        "Bold's check mark",
    );
    for (row, label) in [(undo, "Undo"), (redo, "Redo"), (italic, "Italic")] {
        let slot = children(tree, row)[0];
        assert!(
            tree.collect_svg_image_requests(1.0)
                .iter()
                .all(|request| request.view_id != slot),
            "{label}'s slot holds nothing"
        );
        assert_eq!(
            bounds(tree, slot).width,
            bounds(tree, check).width,
            "{label} keeps the check slot"
        );
        let mut empty = bounds(tree, slot);
        empty.height = m.item_height - 4.0;
        empty.y = bounds(tree, row).y + 2.0;
        assert_no_ink(
            &scene,
            empty,
            surface,
            1.0,
            &format!("{label}'s check slot"),
        );
    }
}

/// Rows that open a submenu end in the theme's chevron where a leaf row's
/// shortcut would end, and show no shortcut; leaf rows show no chevron.
#[test]
fn menu_with_submenus() {
    let mut harness = harness(MENU_WIDTH, MENU_HEIGHT);
    let scene = harness
        .render("menu_with_submenus", scenes::menu_with_submenus())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let m = theme.menu();
    let tokens = MenuTokens::of(&*theme);
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let surface = over(tokens.surface, page());

    let rows = assert_rows(tree, &*theme, &["New", "Open Recent", "Format", "Save"]);
    for (&row, label) in rows.iter().zip(["New", "Open Recent", "Format", "Save"]) {
        let last = *children(tree, row).last().expect("a row has content");
        let ends = right(bounds(tree, last));
        assert_eq!(
            ends,
            right(bounds(tree, row)) - m.item_padding,
            "{label}'s row ends at its padding"
        );
        let opens = matches!(label, "Open Recent" | "Format");
        let chevron = tree
            .collect_svg_image_requests(1.0)
            .into_iter()
            .find(|request| request.view_id == last)
            .is_some_and(|request| *request.source.data == *icon_svg(icons.disclosure_right));
        assert_eq!(chevron, opens, "{label} ends in a chevron only if it opens");
        if opens {
            assert_eq!(
                children(tree, row).len(),
                2,
                "{label} shows its label and chevron, no shortcut"
            );
            assert_ink(
                &scene,
                bounds(tree, last),
                srgb(tokens.chevron),
                surface,
                label,
            );
        } else {
            assert_eq!(
                tree.generate_positioned_text(None)
                    .iter()
                    .find(|run| run.view_id == last)
                    .map(|run| run.text.clone()),
                Some(
                    if label == "New" {
                        Shortcut::new_file()
                    } else {
                        Shortcut::save()
                    }
                    .display()
                ),
                "{label} ends in its shortcut"
            );
        }
    }
}

/// Aqua's menu: the theme's pinstripe in 4 px bands from the menu's top
/// whatever its height, the selection over Save, on the window grey.
#[test]
fn menu_aqua() {
    let mut harness = harness(MENU_WIDTH, MENU_FULL_HEIGHT);
    let scene = harness
        .render("menu_aqua", scenes::menu_aqua())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let tokens = MenuTokens::of(&*theme);

    let rows = assert_rows(
        tree,
        &*theme,
        &["New File", "Open...", "Save", "Save As..."],
    );
    let save = rows[2];
    let menu = menu_holding(tree, save);
    assert_surface(tree, &*theme, menu);
    assert_eq!(
        style(tree, menu).inline_gradient.as_deref(),
        theme.menu().background_gradient.as_ref(),
        "the menu paints the theme's pinstripe"
    );
    assert_eq!(
        style(tree, save).background,
        tokens.selected_fill,
        "Save is selected"
    );
    assert_eq!(
        text_color(tree, "Save"),
        tokens.selected_text,
        "Save's text"
    );
    assert_page_at(
        &scene,
        &corners(MENU_WIDTH, MENU_FULL_HEIGHT),
        lumina_ui::theme::aqua_palette::BACKGROUND,
    );

    // Down a column right of every label and left of every shortcut, the
    // stripes alternate every 4 px from the menu's top; the selected row
    // covers its stretch.
    let mb = bounds(tree, menu);
    let x = (bounds(tree, text_view(tree, "Save As...")).x + 80.0) as u32;
    let (first, last) = (
        bounds(tree, rows[0]).y as u32,
        (bounds(tree, rows[1]).y + bounds(tree, rows[1]).height) as u32,
    );
    let band = |y: u32| ((y as f32 - mb.y) / 4.0).floor() as u32 % 2;
    let stripe = [scene.pixel(x, first), scene.pixel(x, first + 4)];
    assert!(
        (0..3).any(|c| stripe[0][c].abs_diff(stripe[1][c]) >= 5),
        "the two stripes differ: {stripe:?}"
    );
    for y in first..last {
        let expected = stripe[(band(y) + band(first)) as usize % 2];
        assert_reads(
            scene.pixel(x, y),
            [0, 1, 2].map(|c| f32::from(expected[c])),
            1.0,
            &format!("the stripe at y={y}"),
        );
    }
    let (sx, sy) = (
        (right(bounds(tree, save)) - 4.0) as u32,
        centre(bounds(tree, save)).1 as u32,
    );
    assert_reads(
        scene.pixel(sx, sy),
        srgb(tokens.selected_fill),
        1.0,
        "the selection over Save",
    );
}

/// A dark menu given a selection: Save in the dark theme's selection, the
/// other rows clear with the dark theme's text, on the dark page.
#[test]
fn menu_dark() {
    let mut harness = harness(MENU_WIDTH, MENU_HEIGHT);
    let scene = harness
        .render("menu_dark", scenes::menu_dark())
        .expect("render");
    let tree = &scene.tree;
    let dark = ThemeContext::current_dark();
    let tokens = MenuTokens::of(&*dark);

    let labels = ["New File", "Open...", "Save", "Save As..."];
    let rows = assert_rows(tree, &*dark, &labels);
    assert_surface(tree, &*dark, menu_holding(tree, rows[0]));
    for (&row, label) in rows.iter().zip(labels) {
        let (fill, text) = if label == "Save" {
            (tokens.selected_fill, tokens.selected_text)
        } else {
            (Color::TRANSPARENT, tokens.text)
        };
        assert_eq!(style(tree, row).background, fill, "{label}'s fill");
        assert_eq!(text_color(tree, label), text, "{label}'s text");
    }
    let save = bounds(tree, rows[2]);
    assert_reads(
        scene.pixel((right(save) - 4.0) as u32, centre(save).1 as u32),
        srgb(tokens.selected_fill),
        1.0,
        "the selection over Save",
    );
    assert_page_at(
        &scene,
        &corners(MENU_WIDTH, MENU_HEIGHT),
        dark.colors().background,
    );
}

/// The edges of a box.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

/// Asserts the bar at `id` draws the theme's border on `edge`, the one
/// facing the content, and on no other.
#[track_caller]
fn assert_rule(tree: &ViewTree, theme: &dyn Theme, id: ViewId, edge: Edge) {
    let (colors, mb) = (theme.colors(), theme.menu_bar());
    let rule = Some((mb.border_width, mb.border_color.unwrap_or(colors.border)));
    let s = style(tree, id);
    for (side, border) in [
        (Edge::Top, s.border_top),
        (Edge::Right, s.border_right),
        (Edge::Bottom, s.border_bottom),
        (Edge::Left, s.border_left),
    ] {
        let expected = if side == edge { rule } else { None };
        assert_eq!(border, expected, "the bar's {side:?} border");
    }
}

/// Asserts a horizontal bar of `titles`: across the frame at the theme's
/// height, each title padded by the theme's title padding and the theme's
/// gap after the one before it, in the theme's title colour.
#[track_caller]
fn assert_bar(scene: &Rendered, theme: &dyn Theme, titles: &[&str]) {
    let tree = &scene.tree;
    let (colors, mb) = (theme.colors(), theme.menu_bar());
    let first = labelled(tree, titles[0]);
    let bar = parent(tree, first);
    assert_eq!(
        bounds(tree, bar),
        Rect::new(0.0, 0.0, BAR_WIDTH as f32, mb.height),
        "the bar runs the frame's width at the theme's height"
    );
    assert_eq!(
        style(tree, bar).background,
        mb.background.unwrap_or(colors.surface),
        "the bar's fill"
    );
    assert_rule(tree, theme, bar, Edge::Bottom);
    let mut x = 0.0;
    for &title in titles {
        let id = labelled(tree, title);
        let (t, run) = (bounds(tree, id), text_view(tree, title));
        assert_eq!(id, run, "{title} is its own text");
        assert_eq!((t.x, t.y, t.height), (x, 0.0, mb.height), "{title}'s cell");
        let text = tree
            .generate_positioned_text(None)
            .into_iter()
            .find(|r| r.view_id == id)
            .expect("a title draws its text");
        // A run's width is the width it was shaped against, not its
        // advance, so only its start is exact.
        assert_eq!(
            text.x,
            t.x + mb.title_padding_horizontal,
            "{title} starts after the theme's title padding"
        );
        assert_eq!(
            text_color(tree, title),
            mb.title_color.unwrap_or(colors.text),
            "{title}'s colour"
        );
        x = right(t) + mb.gap;
    }
}

/// File, Edit and View across the frame on the bar's surface.
#[test]
fn menu_bar_basic() {
    let mut harness = harness(BAR_WIDTH, BAR_HEIGHT);
    let scene = harness
        .render("menu_bar_basic", scenes::menu_bar_basic())
        .expect("render");
    let theme = theme();
    assert_bar(&scene, &*theme, &["File", "Edit", "View"]);
    let (colors, mb) = (theme.colors(), theme.menu_bar());
    let fill = mb.background.unwrap_or(colors.surface);
    let x = BAR_WIDTH - 20;
    assert_reads(
        scene.pixel(x, (mb.height / 2.0) as u32),
        over(fill, page()),
        1.0,
        "the bar past its titles",
    );
}

/// A dark bar on the dark page.
#[test]
fn menu_bar_dark() {
    let mut harness = harness(BAR_WIDTH, BAR_HEIGHT);
    let scene = harness
        .render("menu_bar_dark", scenes::menu_bar_dark())
        .expect("render");
    let dark = ThemeContext::current_dark();
    assert_bar(&scene, &*dark, &["File", "Edit", "Help"]);
    let (colors, mb) = (dark.colors(), dark.menu_bar());
    assert_reads(
        scene.pixel(BAR_WIDTH - 20, (mb.height / 2.0) as u32),
        over(mb.background.unwrap_or(colors.surface), colors.background),
        1.0,
        "the bar past its titles",
    );
    // The bar covers the top corners.
    assert_page_at(
        &scene,
        &corners(BAR_WIDTH, BAR_HEIGHT)[2..],
        colors.background,
    );
}

/// Asserts a sidebar of `cells` (label, icon) on `page`: down the frame's
/// left edge, the theme's sidebar width, each cell a square of it holding its
/// icon at the theme's sidebar icon size, centred, in the title colour,
/// inked.
#[track_caller]
fn assert_sidebar(scene: &Rendered, theme: &dyn Theme, page: Color, cells: &[(&str, IconSource)]) {
    let tree = &scene.tree;
    let (colors, mb) = (theme.colors(), theme.menu_bar());
    let side = mb.sidebar_width;
    let bar = parent(tree, labelled(tree, cells[0].0));
    assert_eq!(
        bounds(tree, bar),
        Rect::new(0.0, 0.0, side, SIDEBAR_FRAME_HEIGHT as f32),
        "the sidebar runs the frame's height at the theme's width"
    );
    assert_rule(tree, theme, bar, Edge::Right);
    let fill = over(mb.background.unwrap_or(colors.surface), page);
    let tint = mb.title_color.unwrap_or(colors.text);
    let mut y = 0.0;
    for &(label, source) in cells {
        let cell = labelled(tree, label);
        assert_eq!(
            bounds(tree, cell),
            Rect::new(0.0, y, side, side),
            "{label}'s cell"
        );
        let glyph = children(tree, cell)[0];
        assert!(svg_of(tree, glyph) == icon_svg(source), "{label}'s icon");
        let (g, c) = (bounds(tree, glyph), bounds(tree, cell));
        assert_eq!(
            (g.width, g.height),
            (mb.sidebar_icon_size, mb.sidebar_icon_size),
            "{label}'s icon size"
        );
        assert_eq!(centre(g), centre(c), "{label}'s icon is centred");
        assert_eq!(style(tree, glyph).background, tint, "{label}'s tint");
        assert_ink(scene, g, srgb(tint), fill, &format!("{label}'s icon"));
        y += side + mb.gap;
    }
}

/// A sidebar of icon titles, each named for assistive technology by its
/// title, beside the content it runs the height of.
#[test]
fn menu_bar_vertical_icons() {
    let mut harness = harness(SIDEBAR_FRAME_WIDTH, SIDEBAR_FRAME_HEIGHT);
    let scene = harness
        .render("menu_bar_vertical_icons", scenes::menu_bar_vertical_icons())
        .expect("render");
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    assert_sidebar(
        &scene,
        &*theme,
        page(),
        &[
            ("Explorer", icons.folder_open),
            ("Search", icons.search),
            ("Settings", icons.settings),
            ("Extensions", icons.grid_view),
        ],
    );
}

/// A dark sidebar on the dark page.
#[test]
fn menu_bar_vertical_icons_dark() {
    let mut harness = harness(SIDEBAR_FRAME_WIDTH, SIDEBAR_FRAME_HEIGHT);
    let scene = harness
        .render(
            "menu_bar_vertical_icons_dark",
            scenes::menu_bar_vertical_icons_dark(),
        )
        .expect("render");
    let dark = ThemeContext::current_dark();
    let icons = theme()
        .widget_icons()
        .expect("the harness loads widget icons");
    let page = dark.colors().background;
    assert_sidebar(
        &scene,
        &*dark,
        page,
        &[
            ("Explorer", icons.folder_open),
            ("Search", icons.search),
            ("Settings", icons.settings),
        ],
    );
    // The sidebar covers the left corners.
    let [_, top_right, _, bottom_right] = corners(SIDEBAR_FRAME_WIDTH, SIDEBAR_FRAME_HEIGHT);
    assert_page_at(&scene, &[top_right, bottom_right], page);
}

/// Outside a bar, a menu button takes an icon button's dress: a square a
/// quarter of its icon's size wider on each side, the icon centred in the
/// theme's text colour, and no fill at rest.
#[test]
fn menu_button_standalone() {
    let mut harness = harness(140, 80);
    let scene = harness
        .render("menu_button_standalone", scenes::menu_button_standalone())
        .expect("render");
    let tree = &scene.tree;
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
