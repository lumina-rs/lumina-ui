//! Controls: buttons, checkboxes, toggles, disclosure groups, selects, tabs,
//! colour pickers, text fields, badges, chips, shortcuts, breadcrumbs and the
//! XY pad.
//!
//! Most of what these scenes were rendered for is a token choice or a
//! position, and the laid-out tree states both exactly. Pixels are read where
//! only the frame can tell: a focus band that must show outside its control,
//! and opaque fills that must reach the frame unchanged.

use lumina::Role;
use lumina::layout::ViewTree;
use lumina::testing::{Fuzz, compare_renders};
use lumina::{Color, View, ViewId};
use lumina_ui::theme::{Space, TextTier, Theme, ThemeContext};
use lumina_ui::widgets::{
    ButtonVariant, ColorSwatchState, Hsv, IconSource, button, color_swatch, icon,
};

use crate::golden::inspect::{
    assert_reads, assert_same_color, bounds, children, over, parent, srgb, style, svg_of,
    text_color, text_view,
};
use crate::golden::{Rendered, WidgetTestHarness, scenes};

const WIDGET_WIDTH: u32 = 400;
const WIDGET_HEIGHT: u32 = 200;
const LAYOUT_WIDTH: u32 = 600;
const SELECT_WIDTH: u32 = 300;
const SELECT_HEIGHT: u32 = 200;

fn harness(width: u32, height: u32) -> WidgetTestHarness {
    pollster::block_on(WidgetTestHarness::new(width, height)).expect("test harness")
}

fn theme() -> std::rc::Rc<dyn Theme> {
    ThemeContext::current_theme()
}

/// The page every frame clears to.
fn page() -> Color {
    theme().colors().background
}

/// No edge of `id` draws a border.
fn assert_no_border(tree: &ViewTree, id: ViewId, what: &str) {
    let s = style(tree, id);
    for edge in [s.border_top, s.border_right, s.border_bottom, s.border_left] {
        assert!(
            edge.is_none_or(|(width, color)| width == 0.0 || color.a == 0.0),
            "{what} draws no border, but has {edge:?}"
        );
    }
}

/// Every edge of `id` draws a `width` border in `color`.
fn assert_border(tree: &ViewTree, id: ViewId, width: f32, color: Color, what: &str) {
    let s = style(tree, id);
    for edge in [s.border_top, s.border_right, s.border_bottom, s.border_left] {
        assert_eq!(edge, Some((width, color)), "{what}'s border");
    }
}

/// A point inside the control at `id`, left of centred text and clear of its
/// rounded corners, as frame coordinates.
fn inside_left(rendered: &Rendered, id: ViewId) -> (u32, u32) {
    let b = bounds(&rendered.tree, id);
    ((b.x + 4.0) as u32, (b.y + b.height / 2.0) as u32)
}

// =============================================================================
// Buttons
// =============================================================================

/// Each variant takes its own fill, border and label colour, at the theme's
/// height, a medium gap apart. The single-variant scenes this replaced drew
/// these same four buttons alone.
#[test]
fn button_variants() {
    let mut harness = harness(LAYOUT_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("button_variants", scenes::button_variants())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let (colors, button) = (theme.colors(), theme.button());
    let accent = button.primary_background.expect("Frosted names its accent");
    let on_accent = button
        .primary_text
        .expect("Frosted names its accent's text");

    let expected = [
        ("Primary", accent, None, on_accent),
        (
            "Secondary",
            Color::TRANSPARENT,
            Some((button.border_width, accent)),
            accent,
        ),
        ("Ghost", Color::TRANSPARENT, None, colors.text),
        ("Danger", colors.error, None, on_accent),
    ];
    let height = button.height * theme.density().scale;
    let gap = tree.design_tokens().space(Space::Md);
    let mut previous_right = None;
    for (label, fill, border, text) in expected {
        let id = text_view(tree, label);
        assert_eq!(style(tree, id).background, fill, "{label}'s fill");
        match border {
            Some((width, color)) => assert_border(tree, id, width, color, label),
            None => assert_no_border(tree, id, label),
        }
        assert_eq!(text_color(tree, label), text, "{label}'s label colour");
        let b = bounds(tree, id);
        assert_eq!(b.height, height, "{label}'s height");
        if let Some(right) = previous_right {
            assert_eq!(b.x - right, gap, "the gap before {label}");
        }
        previous_right = Some(b.x + b.width);
    }

    // The filled variants reach the frame as their tokens.
    for (label, fill) in [("Primary", accent), ("Danger", colors.error)] {
        let (x, y) = inside_left(&scene, text_view(tree, label));
        assert_reads(scene.pixel(x, y), srgb(fill), 0.5, label);
    }
}

/// Static hover and press take the hover and pressed fills.
#[test]
fn button_states() {
    let mut harness = harness(LAYOUT_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("button_states", scenes::button_states())
        .expect("render");
    let button = theme().button().clone();
    for (label, fill) in [
        ("Normal", button.primary_background),
        ("Hovered", button.primary_hover),
        ("Pressed", button.primary_pressed),
    ] {
        let fill = fill.expect("Frosted names each state's fill");
        let id = text_view(&scene.tree, label);
        assert_eq!(style(&scene.tree, id).background, fill, "{label}'s fill");
        let (x, y) = inside_left(&scene, id);
        assert_reads(scene.pixel(x, y), srgb(fill), 0.5, label);
    }
}

/// Disabled buttons of every variant draw the disabled fill and label with no
/// border, and a disabled button draws no focus ring even when focused.
#[test]
fn button_disabled() {
    let mut harness = harness(LAYOUT_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("button_disabled", scenes::button_disabled())
        .expect("render");
    let tree = &scene.tree;
    let button = theme().button().clone();
    let fill = button.disabled_background.expect("Frosted names it");
    let text = button.disabled_text.expect("Frosted names it");
    for label in ["Primary", "Secondary", "Ghost", "Danger"] {
        let id = text_view(tree, label);
        assert_eq!(style(tree, id).background, fill, "{label}'s fill");
        assert_no_border(tree, id, label);
        assert_eq!(style(tree, id).outline_width, 0.0, "{label} draws no ring");
        assert_eq!(text_color(tree, label), text, "{label}'s label colour");
    }
    let (x, y) = inside_left(&scene, text_view(tree, "Primary"));
    assert_reads(scene.pixel(x, y), srgb(fill), 0.5, "the disabled fill");
}

/// Keyboard focus and a static `.focused(true)` draw the same ring, and the
/// ring is a band `width` wide, `offset` outside the button on every side,
/// with the page showing between.
fn assert_focus_ring(
    harness: &mut WidgetTestHarness,
    name: &str,
    label: &str,
    scene: View,
    unfocused: View,
    ring: Color,
) {
    let shown = harness.render(name, scene).expect("render");

    let mut live = harness.view_to_tree(unfocused).expect("layout");
    harness.press_tab(&mut live);
    let keyboard = harness.draw(&live).expect("render");
    compare_renders(
        name,
        &keyboard,
        &shown.pixels,
        WIDGET_WIDTH,
        WIDGET_HEIGHT,
        Fuzz::EXACT,
    )
    .expect("keyboard focus draws the static ring");

    assert_ring_band(&shown, text_view(&shown.tree, label), ring);
}

/// The static ring on the control at `id` is its own outline: a band the
/// theme's width wide, its offset outside the control on every side, with the
/// page showing between.
fn assert_ring_band(shown: &Rendered, id: ViewId, ring: Color) {
    let focus = theme().focus_ring().clone();
    let s = style(&shown.tree, id);
    assert_eq!(
        (s.outline_width, s.outline_offset, s.outline_color),
        (focus.width, focus.offset, ring),
        "the ring is the control's own outline"
    );
    let b = bounds(&shown.tree, id);
    assert!(
        [b.x, b.y, b.width, b.height]
            .iter()
            .all(|v| v.fract() == 0.0),
        "the control sits on whole pixels: {b:?}"
    );
    let band = over(ring, page());
    let (left, top) = (b.x as u32, b.y as u32);
    let (right, bottom) = ((b.x + b.width) as u32, (b.y + b.height) as u32);
    let (mid_x, mid_y) = (left + b.width as u32 / 2, top + b.height as u32 / 2);
    let (offset, width) = (focus.offset as u32, focus.width as u32);
    // The top and bottom edges are straight at their middle on any control,
    // so the band's every pixel and the gap inside it are exact there. A
    // pill's sides curve, which leaves the band's edge pixels partly covered;
    // its middle pixel is whole on either kind of side. Blending at alpha
    // onto the page lands near half levels.
    for step in 0..width {
        let out = offset + 1 + step;
        for (x, y, side) in [
            (mid_x, top - out, "top"),
            (mid_x, bottom - 1 + out, "bottom"),
        ] {
            assert_reads(shown.pixel(x, y), band, 1.0, &format!("the {side} band"));
        }
    }
    let middle = offset + 1 + width / 2;
    for (x, y, side) in [
        (left - middle, mid_y, "left"),
        (right - 1 + middle, mid_y, "right"),
    ] {
        assert_reads(shown.pixel(x, y), band, 1.0, &format!("the {side} band"));
    }
    // Above the control, since a control's own shadow (a toggle knob's)
    // falls below it.
    assert_reads(
        shown.pixel(mid_x, top - offset),
        srgb(page()),
        0.5,
        "the gap inside the band",
    );
}

#[test]
fn button_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    assert_focus_ring(
        &mut harness,
        "button_focused",
        "Focused",
        scenes::button_focused(),
        scenes::center_in_frame(button("Focused").build()),
        theme().focus_ring().color,
    );
}

#[test]
fn button_danger_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    assert_focus_ring(
        &mut harness,
        "button_danger_focused",
        "Danger Focused",
        scenes::button_danger_focused(),
        scenes::center_in_frame(
            button("Danger Focused")
                .variant(ButtonVariant::Danger)
                .build(),
        ),
        theme().focus_ring().danger_color,
    );
}

// =============================================================================
// Checkboxes and toggles
// =============================================================================

/// The drawn control of the checkbox or toggle labelled `label`: the box or
/// track that leads its row.
fn control_of(tree: &ViewTree, label: &str) -> ViewId {
    children(tree, parent(tree, text_view(tree, label)))[0]
}

/// Whether the text of `id` shows, through the selection the runner's
/// post-build pass made and the settled springs applied.
fn shows(harness: &mut WidgetTestHarness, tree: &ViewTree, id: ViewId) -> bool {
    let state = harness.context_mut().interaction_state_mut();
    tree.generate_positioned_text(Some(&*state))
        .into_iter()
        .find(|run| run.view_id == id)
        .is_some_and(|run| run.color[3] > 0.0)
}

fn faded(color: Color, factor: f32) -> Color {
    color.with_alpha(color.a * factor)
}

const STATES: [(&str, bool, bool); 4] = [
    ("Checked", true, false),
    ("Unchecked", false, false),
    ("Checked Disabled", true, true),
    ("Unchecked Disabled", false, true),
];

/// Each state's box takes its fill and border, the check mark shows only
/// when checked, a disabled label greys, and each row meets the minimum
/// target, in the ambient theme.
fn assert_checkbox_states(harness: &mut WidgetTestHarness, scene: &Rendered) {
    let tree = &scene.tree;
    let theme = theme();
    let (colors, cb) = (theme.colors(), theme.checkbox());
    let checked = cb.checked_background.expect("the theme names it");
    let unchecked = cb.unchecked_background.expect("the theme names it");
    let border = cb.unchecked_border.expect("the theme names it");
    for (label, is_checked, disabled) in STATES {
        let id = control_of(tree, label);
        let (fill, edge) = match (is_checked, disabled) {
            (true, false) => (checked, None),
            (false, false) => (unchecked, Some(border)),
            (true, true) => (faded(checked, 0.5), None),
            (false, true) => (faded(unchecked, 0.5), Some(faded(border, 0.3))),
        };
        assert_eq!(style(tree, id).background, fill, "{label}'s box");
        match edge {
            Some(color) => assert_border(tree, id, cb.border_width, color, label),
            None => assert_no_border(tree, id, label),
        }
        let mark = children(tree, id)[0];
        assert_eq!(
            shows(harness, tree, mark),
            is_checked,
            "{label}'s check mark"
        );
        let text = if disabled {
            colors.text_secondary
        } else {
            colors.text
        };
        assert_eq!(text_color(tree, label), text, "{label}'s label");
        let row = bounds(tree, parent(tree, id));
        assert!(
            row.height >= theme.density().min_target_size,
            "{label}'s row is a full target: {row:?}"
        );
    }
}

/// Each state's track takes its fill, the knob dims when disabled, and an
/// enabled knob sits at the end its state puts it: an opaque knob reads as
/// itself there and not at the other end.
fn assert_toggle_states(scene: &Rendered) {
    let tree = &scene.tree;
    let theme = theme();
    let (colors, t) = (theme.colors(), theme.toggle());
    let density = theme.density().scale;
    let knob = t.knob_color.expect("the theme names it");
    let states = [
        ("On", true, false),
        ("Off", false, false),
        ("On Disabled", true, true),
        ("Off Disabled", false, true),
    ];
    for (label, on, disabled) in states {
        let track = control_of(tree, label);
        let rest = if on { t.on_color } else { t.off_color }.expect("the theme names it");
        let fill = if disabled { faded(rest, 0.5) } else { rest };
        assert_eq!(style(tree, track).background, fill, "{label}'s track");
        let knob_id = children(tree, track)[0];
        let knob_fill = if disabled { faded(knob, 0.7) } else { knob };
        assert_eq!(style(tree, knob_id).background, knob_fill, "{label}'s knob");
        let text = if disabled {
            colors.text_secondary
        } else {
            colors.text
        };
        assert_eq!(text_color(tree, label), text, "{label}'s label");
        if !disabled {
            let b = bounds(tree, track);
            let half = t.knob_width * density / 2.0;
            let inset = t.knob_inset * density;
            let y = (b.y + b.height / 2.0) as u32;
            let left = (b.x + inset + half) as u32;
            let right = (b.x + b.width - inset - half) as u32;
            let (at, away) = if on { (right, left) } else { (left, right) };
            assert_reads(
                scene.pixel(at, y),
                srgb(knob),
                0.5,
                &format!("{label}'s knob"),
            );
            // The other end is the track, under the knob's shadow.
            let track_end = scene.pixel(away, y);
            let unlike_knob = (0..3)
                .map(|c| (f32::from(track_end[c]) - srgb(knob)[c]).abs())
                .fold(0.0, f32::max);
            assert!(
                unlike_knob > 32.0,
                "{label}'s knob is at one end only, but the other end reads {track_end:?}"
            );
        }
    }
}

#[test]
fn checkbox_states() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("checkbox_states", scenes::checkbox_states())
        .expect("render");
    assert_checkbox_states(&mut harness, &scene);
}

/// Obsidian's checkboxes on Obsidian's page, which fills the frame.
#[test]
fn checkbox_dark() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("checkbox_dark", scenes::checkbox_dark())
        .expect("render");
    assert_checkbox_states(&mut harness, &scene);
    assert_reads(scene.pixel(0, 0), srgb(page()), 0.5, "the page's corner");
}

#[test]
fn toggle_states() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("toggle_states", scenes::toggle_states())
        .expect("render");
    assert_toggle_states(&scene);
}

/// Obsidian's toggles on Obsidian's page, which fills the frame.
#[test]
fn toggle_dark() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("toggle_dark", scenes::toggle_dark())
        .expect("render");
    assert_toggle_states(&scene);
    assert_reads(scene.pixel(0, 0), srgb(page()), 0.5, "the page's corner");
}

/// A focused checkbox rings its box, not its row.
#[test]
fn checkbox_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let shown = harness
        .render("checkbox_focused", scenes::checkbox_focused())
        .expect("render");
    let ring = theme().focus_ring().color;
    assert_ring_band(&shown, control_of(&shown.tree, "Focused"), ring);
}

/// A focused toggle rings its track, not its row.
#[test]
fn toggle_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let shown = harness
        .render("toggle_focused", scenes::toggle_focused())
        .expect("render");
    let ring = theme().focus_ring().color;
    assert_ring_band(&shown, control_of(&shown.tree, "Focused"), ring);
}

// =============================================================================
// Disclosure groups
// =============================================================================

/// The SVG an icon of `source` draws.
fn icon_svg(source: IconSource) -> std::sync::Arc<[u8]> {
    let view = icon(source).size(16.0).build();
    let id = view.id();
    let mut tree = ViewTree::new(view).expect("tree");
    tree.compute_layout(64.0, 64.0).expect("layout");
    svg_of(&tree, id)
}

/// The header of the group titled "Shape Styling": a disclosure triangle
/// that reports its state, its chevron pointing the way the state does in
/// a slot the title's size, and the title after it.
fn assert_disclosure_header(tree: &ViewTree, open: bool) -> ViewId {
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let title = text_view(tree, "Shape Styling");
    let header = parent(tree, title);
    let a11y = tree.get_a11y(header).expect("the header is accessible");
    assert_eq!(a11y.role, Role::DisclosureTriangle);
    assert_eq!(a11y.expanded, Some(open), "the header reports its state");

    let chevron = children(tree, header)[0];
    let pointing = if open {
        icons.disclosure_down
    } else {
        icons.disclosure_right
    };
    assert!(
        svg_of(tree, chevron) == icon_svg(pointing),
        "the chevron points {}",
        if open { "down" } else { "right" }
    );
    let colors = theme.colors();
    assert_eq!(
        style(tree, chevron).background,
        colors.text_secondary,
        "the chevron's tint"
    );
    assert_eq!(
        text_color(tree, "Shape Styling"),
        colors.text,
        "the title's colour"
    );

    let (slot, title) = (bounds(tree, chevron), bounds(tree, title));
    assert_eq!(
        slot.width,
        theme.text_style(TextTier::Subheading).size,
        "the chevron's slot"
    );
    let gap = theme.spacing().xs * theme.density().scale;
    assert_eq!(
        title.x,
        slot.x + slot.width + gap,
        "the title follows the slot"
    );
    header
}

/// Collapsed, the group is its header alone: the body is never built.
#[test]
fn disclosure_collapsed() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("disclosure_collapsed", scenes::disclosure_collapsed())
        .expect("render");
    assert_disclosure_header(&scene.tree, false);
    let texts: Vec<String> = scene
        .tree
        .generate_positioned_text(None)
        .into_iter()
        .map(|run| run.text)
        .collect();
    assert!(
        !texts.iter().any(|text| text.starts_with("Blend mode")),
        "no body is built: {texts:?}"
    );
}

/// Expanded, the body sits below the header and shares the chevron's left
/// edge.
#[test]
fn disclosure_expanded() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("disclosure_expanded", scenes::disclosure_expanded())
        .expect("render");
    let tree = &scene.tree;
    let header_id = assert_disclosure_header(tree, true);
    let chevron = bounds(tree, children(tree, header_id)[0]);
    let header = bounds(tree, header_id);
    let theme = theme();
    let body_gap = theme.spacing().sm * theme.density().scale;
    let first = bounds(tree, text_view(tree, "Blend mode: Normal"));
    let second = bounds(tree, text_view(tree, "Opacity: 100%"));
    assert_eq!(first.x, chevron.x, "the body shares the chevron's edge");
    assert_eq!(second.x, chevron.x, "the body shares the chevron's edge");
    // Layout rounds each edge to a whole pixel, so the gap after a header
    // of fractional height comes out within a pixel of the theme's.
    let gap = first.y - (header.y + header.height);
    assert!(
        (gap - body_gap).abs() <= 1.0,
        "the body follows the header by {body_gap}, not {gap}"
    );
    assert!(second.y > first.y, "the body's rows keep their order");
}

/// Keyboard focus and a static `.focused(true)` draw the same ring on the
/// header.
#[test]
fn disclosure_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let shown = harness
        .render("disclosure_focused", scenes::disclosure_focused())
        .expect("render");
    let mut live = harness
        .view_to_tree(scenes::disclosure_collapsed())
        .expect("layout");
    harness.press_tab(&mut live);
    let keyboard = harness.draw(&live).expect("render");
    compare_renders(
        "disclosure_focused",
        &keyboard,
        &shown.pixels,
        WIDGET_WIDTH,
        WIDGET_HEIGHT,
        Fuzz::EXACT,
    )
    .expect("keyboard focus draws the static ring");
    let header = parent(&shown.tree, text_view(&shown.tree, "Shape Styling"));
    assert_ring_band(&shown, header, theme().focus_ring().color);
}

// =============================================================================
// Selects
// =============================================================================

/// The views that draw `text`, wherever it appears.
fn text_views(tree: &ViewTree, text: &str) -> Vec<ViewId> {
    tree.generate_positioned_text(None)
        .into_iter()
        .filter(|run| run.text == text)
        .map(|run| run.view_id)
        .collect()
}

/// The view with role `role` that holds the text `text`.
fn holding(tree: &ViewTree, text: &str, role: Role) -> ViewId {
    let found: Vec<ViewId> = text_views(tree, text)
        .into_iter()
        .filter_map(|id| {
            let mut at = id;
            loop {
                if tree.get_a11y(at).map(|a| a.role) == Some(role) {
                    return Some(at);
                }
                at = tree.find_parent(at)?;
            }
        })
        .collect();
    assert_eq!(found.len(), 1, "one {role:?} holds {text:?}");
    found[0]
}

/// The field-form trigger showing `value`: the text field's height, fill and
/// border, the select's minimum width, the value in `color`, and the theme's
/// down chevron in the same colour against the right padding.
fn assert_trigger(tree: &ViewTree, value: &str, color: Color) -> ViewId {
    let theme = theme();
    let (colors, field) = (theme.colors(), theme.text_input());
    let trigger = holding(tree, value, Role::ComboBox);
    let b = bounds(tree, trigger);
    assert_eq!(b.height, field.height, "{value}'s trigger height");
    assert!(
        b.width >= theme.select().trigger_min_width,
        "{value}'s trigger meets the minimum width: {b:?}"
    );
    assert_eq!(
        style(tree, trigger).background,
        field.background.unwrap_or(colors.background),
        "{value}'s trigger fill"
    );
    let border = field.border_color.unwrap_or(colors.border);
    assert_border(tree, trigger, field.border_width, border, value);
    let value_id = children(tree, trigger)
        .into_iter()
        .find(|&id| text_views(tree, value).contains(&id))
        .expect("the trigger shows the value");
    let run = tree
        .generate_positioned_text(None)
        .into_iter()
        .find(|run| run.view_id == value_id)
        .expect("the value draws");
    assert_eq!(
        Color::from_linear_array(run.color),
        color,
        "{value}'s colour"
    );

    let chevron = *children(tree, trigger).last().expect("a chevron");
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    assert!(
        svg_of(tree, chevron) == icon_svg(icons.chevron_down),
        "{value}'s chevron"
    );
    assert_eq!(
        style(tree, chevron).background,
        color,
        "{value}'s chevron colour"
    );
    let c = bounds(tree, chevron);
    assert_eq!(
        c.x + c.width,
        b.x + b.width - field.padding_horizontal,
        "{value}'s chevron sits against the right padding"
    );
    trigger
}

fn value_color() -> Color {
    let theme = theme();
    theme.text_input().text_color.unwrap_or(theme.colors().text)
}

fn placeholder_color() -> Color {
    let theme = theme();
    theme
        .text_input()
        .placeholder_color
        .unwrap_or(theme.colors().text_tertiary)
}

#[test]
fn select_basic() {
    let mut harness = harness(SELECT_WIDTH, SELECT_HEIGHT);
    let scene = harness
        .render("select_basic", scenes::select_basic())
        .expect("render");
    assert_trigger(&scene.tree, "Medium", value_color());
}

/// No selection and a selection past the options both show the
/// placeholder, chevron included, in the placeholder colour.
#[test]
fn select_placeholder() {
    let mut harness = harness(SELECT_WIDTH, SELECT_HEIGHT);
    let scene = harness
        .render("select_placeholder", scenes::select_placeholder())
        .expect("render");
    assert_trigger(&scene.tree, "Pick a color", placeholder_color());
    assert_trigger(&scene.tree, "Pick a size", placeholder_color());
}

/// Open in place, the options list straight below the trigger, as wide as
/// it, one row per option in order with the selected one highlighted.
#[test]
fn select_open() {
    let mut harness = harness(SELECT_WIDTH, SELECT_HEIGHT);
    let scene = harness
        .render("select_open", scenes::select_open())
        .expect("render");
    let tree = &scene.tree;
    let trigger = bounds(tree, assert_trigger(tree, "Medium", value_color()));
    let theme = theme();
    let (colors, menu) = (theme.colors(), theme.menu());
    let selected_fill = menu.selected_background.unwrap_or(colors.primary);
    let selected_text = menu.selected_text.unwrap_or(Color::WHITE);

    let rows: Vec<ViewId> = ["Small", "Medium", "Large"]
        .iter()
        .map(|option| holding(tree, option, Role::MenuItem))
        .collect();
    let list = bounds(tree, holding(tree, "Small", Role::Menu));
    assert_eq!(
        list.y,
        trigger.y + trigger.height,
        "the list opens under the trigger"
    );
    assert_eq!(
        list.width, trigger.width,
        "the list is as wide as the trigger"
    );
    let first = bounds(tree, rows[0]);
    for (i, &row) in rows.iter().enumerate() {
        let b = bounds(tree, row);
        assert_eq!(b.height, first.height, "rows share a height");
        assert_eq!(
            b.y,
            first.y + i as f32 * first.height,
            "rows keep option order"
        );
    }
    let options = [("Small", false), ("Medium", true), ("Large", false)];
    for ((option, selected), &row) in options.into_iter().zip(&rows) {
        let mut fills = 0;
        let mut pending = vec![row];
        while let Some(id) = pending.pop() {
            if style(tree, id).background == selected_fill {
                fills += 1;
            }
            pending.extend(children(tree, id));
        }
        assert_eq!(
            fills,
            usize::from(selected),
            "{option} is highlighted only if selected"
        );
        let run = tree
            .generate_positioned_text(None)
            .into_iter()
            .find(|run| run.text == option && holds(tree, row, run.view_id))
            .expect("the option draws");
        let expected = if selected { selected_text } else { colors.text };
        assert_eq!(
            Color::from_linear_array(run.color),
            expected,
            "{option}'s colour"
        );
    }
}

/// Whether `ancestor` holds `id`, or is it.
fn holds(tree: &ViewTree, ancestor: ViewId, id: ViewId) -> bool {
    let mut at = Some(id);
    while let Some(view) = at {
        if view == ancestor {
            return true;
        }
        at = tree.find_parent(view);
    }
    false
}

/// A leading icon sits first in the trigger, the value's size and colour,
/// and the value follows it after the field's gap.
#[test]
fn select_with_icon() {
    let mut harness = harness(SELECT_WIDTH, SELECT_HEIGHT);
    let scene = harness
        .render("select_with_icon", scenes::select_with_icon())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let size = theme.text_style(theme.text_input().text).size;
    for (value, color, source) in [
        ("Last 7 days", value_color(), icons.calendar),
        ("Filter by type", placeholder_color(), icons.filter),
    ] {
        let trigger = assert_trigger(tree, value, color);
        let parts = children(tree, trigger);
        let glyph = parts[0];
        assert!(svg_of(tree, glyph) == icon_svg(source), "{value}'s icon");
        assert_eq!(
            style(tree, glyph).background,
            color,
            "{value}'s icon colour"
        );
        let (g, words) = (bounds(tree, glyph), bounds(tree, parts[1]));
        assert_eq!((g.width, g.height), (size, size), "{value}'s icon size");
        // The field trigger's gap between its parts.
        assert_eq!(words.x, g.x + g.width + 6.0, "{value} follows its icon");
    }
}

/// Keyboard focus draws what a static `.focused(true)` draws: the focus
/// border and the ring.
#[test]
fn select_focused() {
    let mut harness = harness(SELECT_WIDTH, SELECT_HEIGHT);
    let shown = harness
        .render("select_focused", scenes::select_focused())
        .expect("render");
    let mut live = harness
        .view_to_tree(scenes::select_basic())
        .expect("layout");
    harness.press_tab(&mut live);
    let keyboard = harness.draw(&live).expect("render");
    compare_renders(
        "select_focused",
        &keyboard,
        &shown.pixels,
        SELECT_WIDTH,
        SELECT_HEIGHT,
        Fuzz::EXACT,
    )
    .expect("keyboard focus draws the static ring");
    let trigger = holding(&shown.tree, "Medium", Role::ComboBox);
    assert_ring_band(&shown, trigger, theme().focus_ring().color);
}

// =============================================================================
// Colour pickers
// =============================================================================

const PICKER_WIDTH: u32 = 250;
const PICKER_HEIGHT: u32 = 330;
const PICKER_ALPHA_HEIGHT: u32 = 355;

/// Asserts `actual` lies within `slack` of `expected` on each axis.
#[track_caller]
fn assert_at(actual: (f32, f32), expected: (f32, f32), slack: f32, what: &str) {
    assert!(
        (actual.0 - expected.0).abs() <= slack && (actual.1 - expected.1).abs() <= slack,
        "{what} sits at {actual:?}, expected {expected:?} to within {slack}"
    );
}

/// A picker in `tree`, drawn in `scene`, showing `color`, written `hex`,
/// with its opacity written
/// `opacity` when it shows the alpha bar: each indicator anchored where the
/// colour's HSV puts it on its control, the square drawing the colour at its
/// indicator, the hex and opacity under the square, and the swatch filled
/// with the colour, over a checkerboard when translucent.
fn assert_picker(
    scene: &Rendered,
    tree: &ViewTree,
    color: Color,
    hex: &str,
    opacity: Option<&str>,
) {
    let theme = theme();
    let colors = theme.colors();
    let hsv = Hsv::from_color(color);
    let row = parent(tree, text_view(tree, hex));
    let parts = children(tree, parent(tree, row));
    assert_eq!(
        parts.len(),
        if opacity.is_some() { 4 } else { 3 },
        "the alpha bar shows only when asked"
    );

    // Layout rounds each anchor to a whole pixel.
    let anchor = |control: ViewId, index: usize| {
        let b = bounds(tree, children(tree, control)[index]);
        (b.x, b.y)
    };
    let square = bounds(tree, parts[0]);
    let point = anchor(parts[0], 3);
    assert_at(
        point,
        (
            square.x + hsv.s * square.width,
            square.y + (1.0 - hsv.v) * square.height,
        ),
        0.5,
        "the square's indicator",
    );
    let hue = bounds(tree, parts[1]);
    assert_at(
        anchor(parts[1], 2),
        (hue.x + hsv.h / 360.0 * hue.width, hue.y + hue.height / 2.0),
        0.5,
        "the hue thumb",
    );
    if opacity.is_some() {
        let alpha = bounds(tree, parts[2]);
        assert_at(
            anchor(parts[2], 2),
            (alpha.x + hsv.a * alpha.width, alpha.y + alpha.height / 2.0),
            0.5,
            "the opacity thumb",
        );
    }

    // The indicator is a hollow ring: through its middle the square shows
    // the colour of the point it marks. The pixel there is read at its
    // centre, half a pixel along each axis, and its 8-bit gradients and
    // their composite each round, so it is within a level and a half.
    // An overlay's tree is laid out at its own origin and placed by its
    // transform.
    let origin = tree.transform().map_or((0.0, 0.0), |t| t.offset);
    let (px, py) = ((origin.0 + point.0) as u32, (origin.1 + point.1) as u32);
    let at_centre = Hsv::new(
        hsv.h,
        (px as f32 + 0.5 - origin.0 - square.x) / square.width,
        1.0 - (py as f32 + 0.5 - origin.1 - square.y) / square.height,
    );
    assert_reads(
        scene.pixel(px, py),
        srgb(at_centre.to_color()),
        1.5,
        "the square at its indicator",
    );

    assert_eq!(text_color(tree, hex), colors.text, "the hex's colour");
    if let Some(opacity) = opacity {
        assert_eq!(
            text_color(tree, opacity),
            colors.text_secondary,
            "the opacity's colour"
        );
    }
    let swatch = children(tree, row)[0];
    let translucent = children(tree, swatch);
    let fill = if color.a < 1.0 {
        assert_eq!(
            translucent.len(),
            2,
            "a translucent swatch lies over a checkerboard"
        );
        style(tree, translucent[1]).background
    } else {
        assert!(translucent.is_empty(), "an opaque swatch is plain");
        style(tree, swatch).background
    };
    // The fill comes back through HSV: the same colour, not the same bits.
    assert_same_color(fill, color, "the swatch's fill");
}

#[test]
fn color_picker_basic() {
    let mut harness = harness(PICKER_WIDTH, PICKER_HEIGHT);
    let scene = harness
        .render("color_picker_basic", scenes::color_picker_basic())
        .expect("render");
    assert_picker(
        &scene,
        &scene.tree,
        Color::rgb(0xCC, 0x7A, 0x52),
        "#CC7A52",
        None,
    );
}

#[test]
fn color_picker_dark() {
    let mut harness = harness(PICKER_WIDTH, PICKER_HEIGHT);
    let scene = harness
        .render("color_picker_dark", scenes::color_picker_dark())
        .expect("render");
    assert_picker(
        &scene,
        &scene.tree,
        Color::rgb(0x38, 0x84, 0xC7),
        "#3884C7",
        None,
    );
    assert_reads(scene.pixel(0, 0), srgb(page()), 0.5, "the page's corner");
}

#[test]
fn color_picker_alpha() {
    let mut harness = harness(PICKER_WIDTH, PICKER_ALPHA_HEIGHT);
    let scene = harness
        .render("color_picker_alpha", scenes::color_picker_alpha())
        .expect("render");
    let color = Color::rgb(0xCC, 0x7A, 0x52).with_alpha(128.0 / 255.0);
    assert_picker(&scene, &scene.tree, color, "#CC7A5280", Some("50%"));
}

#[test]
fn color_picker_alpha_dark() {
    let mut harness = harness(PICKER_WIDTH, PICKER_ALPHA_HEIGHT);
    let scene = harness
        .render("color_picker_alpha_dark", scenes::color_picker_alpha_dark())
        .expect("render");
    let color = Color::rgb(0x38, 0x84, 0xC7).with_alpha(191.0 / 255.0);
    assert_picker(&scene, &scene.tree, color, "#3884C7BF", Some("75%"));
    assert_reads(scene.pixel(0, 0), srgb(page()), 0.5, "the page's corner");
}

// =============================================================================
// Colour swatches
// =============================================================================

/// The view with role `role` that reads `label` to assistive technology.
fn labelled(tree: &ViewTree, role: Role, label: &str) -> ViewId {
    let found: Vec<ViewId> = tree
        .view_node_pairs()
        .map(|(id, _)| *id)
        .filter(|&id| {
            tree.get_a11y(id)
                .is_some_and(|a| a.role == role && a.label.as_deref() == Some(label))
        })
        .collect();
    assert_eq!(found.len(), 1, "one {role:?} reads {label:?}");
    found[0]
}

/// The colour wells are equal circles with the theme's hairline border: an
/// opaque well is filled with its colour, a translucent one lies over a
/// checkerboard, and a disabled one is half faded and takes no focus.
#[test]
fn color_swatch_row() {
    let mut harness = harness(220, 80);
    let scene = harness
        .render("color_swatch_row", scenes::color_swatch_row())
        .expect("render");
    let tree = &scene.tree;
    let border = theme().colors().border;
    let wells =
        ["Opaque", "Translucent", "Disabled"].map(|label| labelled(tree, Role::ColorWell, label));
    let size = bounds(tree, wells[0]);
    for (label, &well) in ["Opaque", "Translucent", "Disabled"].iter().zip(&wells) {
        let b = bounds(tree, well);
        assert_eq!(
            (b.width, b.height),
            (size.width, size.width),
            "{label} is an equal circle's box"
        );
        assert_border(tree, well, 1.0, border, label);
    }

    let red = Color::rgb(0xDB, 0x47, 0x38);
    assert_same_color(style(tree, wells[0]).background, red, "the opaque well");
    assert!(
        children(tree, wells[0]).is_empty(),
        "an opaque well is plain"
    );
    let o = bounds(tree, wells[0]);
    let centre = ((o.x + o.width / 2.0) as u32, (o.y + o.height / 2.0) as u32);
    assert_reads(
        scene.pixel(centre.0, centre.1),
        srgb(red),
        0.5,
        "the opaque well's middle",
    );

    let layers = children(tree, wells[1]);
    assert_eq!(
        layers.len(),
        2,
        "a translucent well lies over a checkerboard"
    );
    let blue = Color::rgba(0x33, 0x73, 0xE6, 0x73);
    assert_same_color(
        style(tree, layers[1]).background,
        blue,
        "the translucent well",
    );

    assert_eq!(
        style(tree, wells[2]).opacity,
        0.5,
        "the disabled well fades"
    );
    let mut alone = harness
        .view_to_tree(
            color_swatch(&ColorSwatchState::new(Color::rgb(0x4D, 0xB3, 0x66)))
                .disabled(true)
                .build(),
        )
        .expect("layout");
    harness.press_tab(&mut alone);
    assert_eq!(
        harness.context_mut().interaction_state_mut().focused(),
        None,
        "a disabled well takes no focus"
    );
}

/// Opening a swatch shows its picker in the theme's popover panel, through
/// the overlay host as an app opens it.
#[test]
fn color_swatch_open() {
    let mut harness = harness(360, 420).overlays();
    let scene = harness
        .render("color_swatch_open", scenes::color_swatch_open())
        .expect("render");
    let layer = scene
        .tree
        .overlays()
        .next()
        .expect("the open swatch shows its popover");
    let tree = &layer.tree;
    let placed = tree.transform().expect("the resolver places its overlay");
    assert_eq!(
        (placed.scale, placed.opacity),
        (1.0, 1.0),
        "the entrance has finished"
    );
    let blue = Color::rgba(0x33, 0x73, 0xE6, 0x73);
    assert_picker(&scene, tree, blue, "#3373E673", Some("45%"));

    let theme = theme();
    let (colors, popover) = (theme.colors(), theme.popover_theme());
    let picker = parent(tree, parent(tree, text_view(tree, "#3373E673")));
    let panel = parent(tree, picker);
    assert_eq!(
        style(tree, panel).background,
        popover.background.unwrap_or(colors.surface_elevated),
        "the panel's fill"
    );
    if popover.border_width > 0.0 {
        let border = popover.border_color.unwrap_or(colors.border);
        assert_border(tree, panel, popover.border_width, border, "the panel");
    }
    let (p, inner) = (bounds(tree, panel), bounds(tree, picker));
    assert_eq!(inner.x - p.x, popover.padding, "the panel's padding");
    let well = bounds(
        &scene.tree,
        labelled(&scene.tree, Role::ColorWell, "Translucent"),
    );
    assert!(
        placed.offset.1 + p.y >= well.y + well.height,
        "the popover opens below its swatch, clear of it"
    );
}
