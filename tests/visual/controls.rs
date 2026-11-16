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
use lumina::{Color, PointerEvent, PointerEventKind, Signal, View, ViewId};
use lumina_ui::theme::{Space, TextTier};
use lumina_ui::widgets::{
    ButtonVariant, ColorSwatchState, Hsv, IconSource, TextFieldState, button, checkbox,
    color_swatch, radio_button, text_area, text_input, toggle,
};

use crate::common::inspect::{
    assert_border, assert_no_border, assert_reads, assert_same_color, bounds, children, contrast,
    icon_svg, keyed, over, page, parent, srgb, style, svg_of, text_color, text_view, theme,
};
use crate::common::{Rendered, WidgetTestHarness, harness, scenes};

const WIDGET_WIDTH: u32 = 400;
const WIDGET_HEIGHT: u32 = 200;
const LAYOUT_WIDTH: u32 = 600;
const TABS_WIDTH: u32 = 500;
const TABS_HEIGHT: u32 = 150;
const SELECT_WIDTH: u32 = 300;
const SELECT_HEIGHT: u32 = 200;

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
pub(crate) fn assert_focus_ring(
    harness: &mut WidgetTestHarness,
    name: &str,
    label: &str,
    scene: View,
    unfocused: View,
    ring: Color,
) {
    let shown = assert_tab_draws(harness, name, scene, unfocused);
    assert_ring_band(&shown, text_view(&shown.tree, label), ring);
}

/// Renders `scene`, a control with a static `.focused(true)`, and checks
/// that pressing Tab in `unfocused`, the same control without it, draws the
/// same frame. Returns the static render.
fn assert_tab_draws(
    harness: &mut WidgetTestHarness,
    name: &str,
    scene: View,
    unfocused: View,
) -> Rendered {
    let shown = harness.render(name, scene).expect("render");

    let mut live = harness.view_to_tree(unfocused).expect("layout");
    harness.press_tab(&mut live);
    let keyboard = harness.draw(&live).expect("render");
    let (width, height) = harness.dimensions();
    compare_renders(name, &keyboard, &shown.pixels, width, height, Fuzz::EXACT)
        .expect("keyboard focus draws the static ring");
    shown
}

/// The static ring on the control at `id` is its own outline: a band the
/// theme's width wide, its offset outside the control on every side, with the
/// page showing between.
pub(crate) fn assert_ring_band(shown: &Rendered, id: ViewId, ring: Color) {
    assert_band(shown, id, ring, true);
}

/// [`assert_ring_band`] for a control that is a circle, whose top and bottom
/// curve as its sides do.
fn assert_round_ring_band(shown: &Rendered, id: ViewId, ring: Color) {
    assert_band(shown, id, ring, false);
}

fn assert_band(shown: &Rendered, id: ViewId, ring: Color, straight_top_and_bottom: bool) {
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
    // A straight edge is straight at its middle, so the band's every pixel
    // and the gap inside it are exact there. A curved edge (a pill's sides, a
    // circle all round) leaves the band's edge pixels partly covered; its
    // middle pixel is whole on either kind of edge. Blending at alpha onto
    // the page lands near half levels.
    let middle = offset + 1 + width / 2;
    let steps = if straight_top_and_bottom {
        offset + 1..offset + 1 + width
    } else {
        middle..middle + 1
    };
    for out in steps {
        for (x, y, side) in [
            (mid_x, top - out, "top"),
            (mid_x, bottom - 1 + out, "bottom"),
        ] {
            assert_reads(shown.pixel(x, y), band, 1.0, &format!("the {side} band"));
        }
    }
    for (x, y, side) in [
        (left - middle, mid_y, "left"),
        (right - 1 + middle, mid_y, "right"),
    ] {
        assert_reads(shown.pixel(x, y), band, 1.0, &format!("the {side} band"));
    }
    // Above the control, since a control's own shadow (a toggle knob's)
    // falls below it. Between straight edges the gap is the page exactly.
    // Between a circle and its ring both edges curve through the gap pixel's
    // corners and tint it: by 2 levels measured, where the band itself is
    // over 100 levels from the page.
    let gap_tolerance = if straight_top_and_bottom { 0.5 } else { 4.0 };
    assert_reads(
        shown.pixel(mid_x, top - offset),
        srgb(page()),
        gap_tolerance,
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

/// The drawn control of the checkbox, toggle or radio button labelled
/// `label`: the box, track or circle that leads its row.
pub(crate) fn control_of(tree: &ViewTree, label: &str) -> ViewId {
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

/// A focused checkbox rings its box, not its row, and Tab onto the row
/// draws that ring.
#[test]
fn checkbox_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let shown = assert_tab_draws(
        &mut harness,
        "checkbox_focused",
        scenes::checkbox_focused(),
        scenes::center_in_frame(checkbox(true, "Focused").build()),
    );
    let ring = theme().focus_ring().color;
    assert_ring_band(&shown, control_of(&shown.tree, "Focused"), ring);
}

/// A focused toggle rings its track, not its row, and Tab onto the row
/// draws that ring.
#[test]
fn toggle_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let enabled = Signal::new(true);
    let shown = assert_tab_draws(
        &mut harness,
        "toggle_focused",
        scenes::toggle_focused(),
        scenes::center_in_frame(toggle(&enabled, "Focused").build()),
    );
    let ring = theme().focus_ring().color;
    assert_ring_band(&shown, control_of(&shown.tree, "Focused"), ring);
}

/// A focused radio button rings its circle, not its row, and Tab onto the
/// row draws that ring.
#[test]
fn radio_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let shown = assert_tab_draws(
        &mut harness,
        "radio_focused",
        scenes::radio_focused(),
        scenes::center_in_frame(radio_button("Focused", true).build()),
    );
    let ring = theme().focus_ring().color;
    assert_round_ring_band(&shown, control_of(&shown.tree, "Focused"), ring);
}

/// A focused slider rings its thumb, the part the keys move, and nothing
/// rings the slider around it. Tab onto the slider draws that ring.
#[test]
fn slider_focused() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let shown = assert_tab_draws(
        &mut harness,
        "slider_focused",
        scenes::slider_at_half(true),
        scenes::slider_at_half(false),
    );
    let focus = theme().focus_ring().clone();
    let thumb = keyed(&shown.tree, "slider__thumb");
    let outline = style(&shown.tree, thumb);
    assert_eq!(
        (
            outline.outline_width,
            outline.outline_offset,
            outline.outline_color
        ),
        (focus.width, focus.offset, focus.color),
        "the ring is the thumb's own outline"
    );
    // The band is read above the thumb, where it lies on the page alone: the
    // thumb's shadow falls under its lower half and the track runs behind its
    // sides. A circle's band is whole only at its middle pixel.
    let b = bounds(&shown.tree, thumb);
    assert!(
        [b.x, b.y, b.width].iter().all(|v| v.fract() == 0.0),
        "the thumb sits on whole pixels: {b:?}"
    );
    let mid_x = (b.x + b.width / 2.0) as u32;
    let middle = (focus.offset + 1.0 + (focus.width / 2.0).floor()) as u32;
    assert_reads(
        shown.pixel(mid_x, b.y as u32 - middle),
        over(focus.color, page()),
        1.0,
        "the band above the thumb",
    );

    // Where a ring around the whole slider would run down its left side.
    let slider = bounds(&shown.tree, keyed(&shown.tree, "slider"));
    let mid_y = (slider.y + slider.height / 2.0) as u32;
    for out in 1..=(focus.offset + focus.width) as u32 {
        assert_reads(
            shown.pixel(slider.x as u32 - out, mid_y),
            srgb(page()),
            0.5,
            "the page beside the slider",
        );
    }
}

/// Where the pointer is put on a control's row.
#[derive(Clone, Copy)]
enum On {
    Control,
    Label,
}

/// Draws the control `build` makes, labelled `label` and centred in the
/// frame, with the pointer moved onto its control or its label and, for
/// `press`, held down there. Each draw has a harness of its own, so no hover
/// or press is left over from another.
fn drawn_with_pointer(build: &dyn Fn() -> View, label: &str, on: On, press: bool) -> Vec<u8> {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let mut tree = harness
        .view_to_tree(scenes::center_in_frame(build()))
        .expect("layout");
    let target = match on {
        On::Control => control_of(&tree, label),
        On::Label => text_view(&tree, label),
    };
    let b = bounds(&tree, target);
    let at = || PointerEvent::new(b.x + b.width / 2.0, b.y + b.height / 2.0);
    harness.pointer(&mut tree, PointerEventKind::Move, at());
    if press {
        harness.pointer(&mut tree, PointerEventKind::Down, at());
    }
    harness.draw(&tree).expect("render")
}

/// The pointer on a control's label hovers the control, and a press there
/// depresses it, exactly as on the control itself: the row takes the click
/// from either, so it shows from either.
fn assert_label_drives_control(name: &str, label: &str, build: &dyn Fn() -> View) {
    let mut at_rest = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let idle = {
        let tree = at_rest
            .view_to_tree(scenes::center_in_frame(build()))
            .expect("layout");
        at_rest.draw(&tree).expect("render")
    };
    let (width, height) = at_rest.dimensions();

    for (press, state) in [(false, "hovered"), (true, "pressed")] {
        let scene = format!("{name}_{state}_from_label");
        let on_control = drawn_with_pointer(build, label, On::Control, press);
        let on_label = drawn_with_pointer(build, label, On::Label, press);
        assert_ne!(on_control, idle, "the control shows it is {state}");
        compare_renders(&scene, &on_control, &on_label, width, height, Fuzz::EXACT)
            .expect("the label drives the control as the control does");
        lumina::testing::capture(&scene, &on_label, width, height).expect("capture");
    }
}

#[test]
fn checkbox_label_hovers_and_presses_the_box() {
    assert_label_drives_control("checkbox", "Remember me", &|| {
        checkbox(true, "Remember me").build()
    });
}

#[test]
fn toggle_label_hovers_and_presses_the_track() {
    let enabled = Signal::new(true);
    assert_label_drives_control("toggle", "Wi-Fi", &|| toggle(&enabled, "Wi-Fi").build());
}

#[test]
fn radio_label_hovers_and_presses_the_circle() {
    assert_label_drives_control("radio", "Small", &|| radio_button("Small", true).build());
}

// =============================================================================
// Disclosure groups
// =============================================================================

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
// Tabs
// =============================================================================

/// The view with role `role` that holds `id`, or `id` itself.
pub(crate) fn ancestor_with_role(tree: &ViewTree, id: ViewId, role: Role) -> ViewId {
    let mut at = id;
    while tree.get_a11y(at).map(|a| a.role) != Some(role) {
        at = parent(tree, at);
    }
    at
}

/// A tab bar of `labels` with `active` selected: the active label in the
/// active colour and the rest inactive, an indicator spanning exactly the
/// active tab along its bottom and drawn whole, and the bar's bottom rule
/// whole beneath every tab.
pub(crate) fn assert_tabs(scene: &Rendered, labels: &[&str], active: usize) {
    let tree = &scene.tree;
    let theme = theme();
    let (colors, t) = (theme.colors(), theme.tabs());
    let indicator_color = t.indicator_color.unwrap_or(colors.primary);
    let active_text = t.active_text.unwrap_or(colors.primary);
    let inactive_text = t.inactive_text.unwrap_or(colors.text_secondary);

    let tabs: Vec<ViewId> = labels
        .iter()
        .map(|label| ancestor_with_role(tree, text_view(tree, label), Role::Tab))
        .collect();
    for (i, label) in labels.iter().enumerate() {
        let expected = if i == active {
            active_text
        } else {
            inactive_text
        };
        assert_eq!(text_color(tree, label), expected, "{label}'s colour");
        let selected = tree.get_a11y(tabs[i]).expect("accessible").selected;
        assert_eq!(selected, Some(i == active), "{label} reports its selection");
    }

    let tab = bounds(tree, tabs[active]);
    let indicator_id = *children(tree, tabs[active])
        .last()
        .expect("the active tab holds its indicator");
    assert_eq!(style(tree, indicator_id).background, indicator_color);
    let indicator = bounds(tree, indicator_id);
    assert_eq!(
        (indicator.x, indicator.width),
        (tab.x, tab.width),
        "the indicator spans the active tab"
    );
    assert_eq!(indicator.height, t.indicator_height);
    assert_eq!(
        indicator.y + indicator.height,
        tab.y + tab.height,
        "the indicator runs along the tab's bottom"
    );

    // A border takes no layout space, so the bar pads by its rule: the
    // indicator ends inside the bar's content box, and the rule shows whole
    // beneath every tab, the active one too.
    let bar_id = parent(tree, tabs[active]);
    let bar = bounds(tree, bar_id);
    let rule = style(tree, bar_id).border_bottom;
    assert_eq!(rule, t.border_bottom, "the bar's bottom rule");
    let rule_width = rule.map_or(0.0, |(width, _)| width);
    assert!(
        indicator.y + indicator.height <= bar.y + bar.height - rule_width,
        "the indicator {indicator:?} ends above the bar's rule ({bar:?})"
    );
    let x = (indicator.x + indicator.width / 2.0) as u32;
    for y in indicator.y as u32..(indicator.y + indicator.height) as u32 {
        assert_reads(
            scene.pixel(x, y),
            srgb(indicator_color),
            0.5,
            "the indicator",
        );
    }
    if let Some((width, color)) = rule {
        let y = (bar.y + bar.height - width) as u32;
        for &tab in &tabs {
            let b = bounds(tree, tab);
            let x = (b.x + b.width / 2.0) as u32;
            assert_reads(
                scene.pixel(x, y),
                over(color, page()),
                1.0,
                "the bar's rule",
            );
        }
    }
}

#[test]
fn tabs_basic() {
    let mut harness = harness(TABS_WIDTH, TABS_HEIGHT);
    let scene = harness
        .render("tabs_basic", scenes::tabs_basic())
        .expect("render");
    assert_tabs(&scene, &["General", "Appearance", "Advanced"], 0);
}

#[test]
fn tabs_active_middle() {
    let mut harness = harness(TABS_WIDTH, TABS_HEIGHT);
    let scene = harness
        .render("tabs_active_middle", scenes::tabs_active_middle())
        .expect("render");
    assert_tabs(&scene, &["General", "Appearance", "Advanced"], 1);
}

/// Obsidian's tab bar on Obsidian's page, which fills the frame.
#[test]
fn tabs_dark() {
    let mut harness = harness(TABS_WIDTH, TABS_HEIGHT);
    let scene = harness
        .render("tabs_dark", scenes::tabs_dark())
        .expect("render");
    assert_tabs(&scene, &["General", "Appearance", "Advanced"], 0);
    for (x, y) in [(0, 0), (TABS_WIDTH - 1, TABS_HEIGHT - 1)] {
        assert_reads(scene.pixel(x, y), srgb(page()), 0.5, "the page's corner");
    }
}

/// Each tab leads with its icon, the label's size and colour, and the
/// label follows it; the indicator spans the widened active tab.
#[test]
fn tabs_with_icons() {
    let mut harness = harness(TABS_WIDTH, TABS_HEIGHT);
    let scene = harness
        .render("tabs_with_icons", scenes::tabs_with_icons())
        .expect("render");
    let labels = ["Home", "Settings", "User"];
    assert_tabs(&scene, &labels, 0);
    let tree = &scene.tree;
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let size = theme.text_style(theme.tabs().text).size;
    let gap = 6.0 * theme.density().scale;
    for (label, source) in labels.iter().zip([icons.home, icons.settings, icons.user]) {
        let text = text_view(tree, label);
        let icon_id = children(tree, parent(tree, text))[0];
        assert!(svg_of(tree, icon_id) == icon_svg(source), "{label}'s icon");
        let (glyph, words) = (bounds(tree, icon_id), bounds(tree, text));
        assert_eq!(
            (glyph.width, glyph.height),
            (size, size),
            "{label}'s icon size"
        );
        assert_eq!(
            words.x,
            glyph.x + glyph.width + gap,
            "{label} follows its icon"
        );
        assert_eq!(
            style(tree, icon_id).background,
            text_color(tree, label),
            "{label}'s icon takes its colour"
        );
    }
}

/// A raised active tab stands on the bar's rule, its foot in the rule's row,
/// so one line runs beneath it as beneath the other tabs. A bar padded by its
/// rule lifts the tab off it, and the tab's own bottom edge draws a second
/// line above the rule.
#[test]
fn tabs_raised() {
    let mut harness = harness(TABS_WIDTH, TABS_HEIGHT);
    let scene = harness
        .render("tabs_raised", scenes::tabs_raised())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let t = theme.tabs();
    let (rule_width, rule_color) = t.border_bottom.expect("Vista's bar has a rule");
    let face = t
        .active_gloss
        .as_ref()
        .and_then(|gloss| gloss.fill.last())
        .expect("Vista raises its active tab")
        .0;

    let tabs: Vec<ViewId> = ["General", "Sharing", "Security"]
        .iter()
        .map(|label| ancestor_with_role(tree, text_view(tree, label), Role::Tab))
        .collect();
    let bar = bounds(tree, parent(tree, tabs[0]));
    let tab = bounds(tree, tabs[0]);
    assert_eq!(
        tab.y + tab.height,
        bar.y + bar.height,
        "the raised tab {tab:?} reaches the bottom of its bar {bar:?}, where the rule is"
    );

    let rule_y = (bar.y + bar.height - rule_width) as u32;
    for &id in &tabs {
        let b = bounds(tree, id);
        let x = (b.x + b.width / 2.0) as u32;
        assert_reads(
            scene.pixel(x, rule_y),
            over(rule_color, page()),
            1.0,
            "the bar's rule",
        );
    }
    // The face's foot lies between its last two stops, which Vista sets a
    // level apart.
    let x = (tab.x + tab.width / 2.0) as u32;
    assert_reads(
        scene.pixel(x, rule_y - 1),
        srgb(face),
        1.0,
        "the raised tab's face just above the rule",
    );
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
    let mut harness = harness(400, 200);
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
    let mut harness = harness(360, 420);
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

// =============================================================================
// Text fields
// =============================================================================

/// The text field's value, placeholder and focus-border colours.
fn field_colors() -> (Color, Color, Color) {
    let theme = theme();
    let (colors, field) = (theme.colors(), theme.text_input());
    (
        field.text_color.unwrap_or(colors.text),
        field.placeholder_color.unwrap_or(colors.text_tertiary),
        field.focus_border_color.unwrap_or(colors.primary),
    )
}

/// Leading and trailing icons take their slots: the leading one first with
/// the text after its gap, the trailing one against the field's right
/// padding, both the text's size, centred on the field and, while the field
/// is unfocused, in the placeholder colour.
#[test]
fn text_input_with_icons() {
    let mut harness = harness(400, 300);
    let scene = harness
        .render("text_input_with_icons", scenes::text_input_with_icons())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let size = theme.text_style(theme.text_input().text).size;
    let gap = 6.0 * theme.density().scale;
    let (text, placeholder, _) = field_colors();

    let check_icon = |field: ViewId, glyph: ViewId, source: IconSource, what: &str| {
        let (f, g) = (bounds(tree, field), bounds(tree, glyph));
        assert!(svg_of(tree, glyph) == icon_svg(source), "{what}'s icon");
        assert_eq!((g.width, g.height), (size, size), "{what}'s icon size");
        assert!(
            ((g.y + g.height / 2.0) - (f.y + f.height / 2.0)).abs() <= 0.5,
            "{what}'s icon is centred on the field"
        );
        assert_eq!(
            style(tree, glyph).background,
            placeholder,
            "{what}'s icon colour"
        );
    };
    let inner_right = |field: ViewId| {
        let f = bounds(tree, field);
        let padding = tree.get_computed_padding(field).expect("laid out");
        f.x + f.width - padding[1]
    };

    let search = keyed(tree, "search");
    let parts = children(tree, search);
    check_icon(search, parts[0], icons.search, "the search field");
    let (glyph, words) = (bounds(tree, parts[0]), bounds(tree, parts[1]));
    assert_eq!(
        words.x,
        glyph.x + glyph.width + gap,
        "the search text follows its icon"
    );
    assert_eq!(text_color(tree, "lumina widgets"), text, "typed text");

    let password = keyed(tree, "password");
    let parts = children(tree, password);
    check_icon(password, parts[1], icons.eye, "the password field");
    let glyph = bounds(tree, parts[1]);
    assert_eq!(
        glyph.x + glyph.width,
        inner_right(password),
        "the eye sits at the right padding"
    );

    let both = keyed(tree, "search-clear");
    let parts = children(tree, both);
    check_icon(both, parts[0], icons.search, "the clearable field");
    check_icon(both, parts[2], icons.close, "the clearable field's clear");
    let glyph = bounds(tree, parts[2]);
    assert_eq!(
        glyph.x + glyph.width,
        inner_right(both),
        "the clear sits at the right padding"
    );
    assert_eq!(
        text_color(tree, "Type to search..."),
        placeholder,
        "the placeholder"
    );
}

/// A focused empty field holds the caret where typed text will start, and
/// the dimmed placeholder exactly there too; its border takes the focus
/// colour. The same for a text area.
#[test]
fn text_fields_focused_empty() {
    let mut harness = harness(400, 220);
    let scene = harness
        .render(
            "text_fields_focused_empty",
            scenes::text_fields_focused_empty(),
        )
        .expect("render");
    let (_, placeholder, focus_border) = field_colors();
    let border_width = theme().text_input().border_width;

    // The same fields holding typed text, where the placeholder must sit.
    let typed = harness
        .view_to_tree(
            lumina_ui::layout::vstack([
                text_input(&TextFieldState::new("Typed"))
                    .key("name")
                    .focused(true)
                    .build(),
                text_area(&TextFieldState::new("Typed"))
                    .key("bio")
                    .rows(3)
                    .focused(true)
                    .build(),
            ])
            .gap(Space::Px(12.0))
            .padding(Space::Px(20.0))
            .build()
            .with_style(|s| s.width(350.0)),
        )
        .expect("layout");

    for (key, words) in [
        ("name", "Enter your name"),
        ("bio", "Tell us about yourself"),
    ] {
        let tree = &scene.tree;
        let field = keyed(tree, key);
        assert_border(tree, field, border_width, focus_border, key);
        let edit = keyed(tree, &format!("{key}-text"));
        let shown = bounds(tree, text_view(tree, words));
        let typed_at = bounds(&typed, keyed(&typed, &format!("{key}-text")));
        assert_eq!(
            bounds(tree, edit).x,
            typed_at.x,
            "{key}'s caret sits where text starts"
        );
        assert_eq!(
            shown.x, typed_at.x,
            "{key}'s placeholder sits where text starts"
        );
        let dimmed = text_color(tree, words);
        assert_same_color(dimmed, placeholder.with_alpha(placeholder.a * 0.5), key);
    }
}

/// A text area is as tall as its rows, a dragged one as tall as the drag
/// left it; an enabled resizable one carries its grip in the bottom-right
/// corner, and a fixed or disabled one has none.
#[test]
fn text_area_resizable() {
    let mut harness = harness(400, 460);
    let scene = harness
        .render("text_area_resizable", scenes::text_area_resizable())
        .expect("render");
    let tree = &scene.tree;
    let height = |key: &str| bounds(tree, keyed(tree, key)).height;
    // Three rows and two differ by one line: the field's size at its line
    // height, the body text's unless the theme sets one. Layout rounds each
    // height to a whole pixel.
    let line = height("fixed") - height("at-rest");
    let theme = theme();
    let field = theme.text_input();
    let expected_line = theme.text_style(field.text).size
        * field
            .line_height_multiplier
            .unwrap_or(theme.type_scale().ramp[TextTier::Body].line_height);
    assert!(
        (line - expected_line).abs() <= 1.0,
        "a row is a line: {line} vs {expected_line}"
    );
    assert_eq!(
        height("disabled"),
        height("at-rest"),
        "disabled keeps its rows"
    );
    assert_eq!(
        height("dragged"),
        110.0,
        "a dragged area keeps the drag's height"
    );

    let grip_size = 12.0 * theme.density().scale;
    for key in ["at-rest", "dragged"] {
        let area = bounds(tree, keyed(tree, key));
        let grip = bounds(tree, keyed(tree, &format!("{key}-grip")));
        assert_eq!(
            (grip.width, grip.height),
            (grip_size, grip_size),
            "{key}'s grip"
        );
        assert_eq!(
            (grip.x + grip.width, grip.y + grip.height),
            (area.x + area.width, area.y + area.height),
            "{key}'s grip sits in its bottom-right corner"
        );
    }
    for key in ["fixed", "disabled"] {
        assert!(
            tree.find_view_by_key(&format!("{key}-grip")).is_none(),
            "{key} has no grip"
        );
    }
}

// =============================================================================
// XY pad
// =============================================================================

/// The dot travels a track inset by its own size, so at either end of the
/// range its edge meets the pad's and at the middle it is centred; the
/// guides cross at the middle; and the pad tells assistive technology where
/// the dot is.
#[test]
fn xy_pad_positions() {
    let mut harness = harness(480, 180);
    let scene = harness
        .render("xy_pad_positions", scenes::xy_pad_positions())
        .expect("render");
    let tree = &scene.tree;
    let colors = theme().colors().clone();
    for (key, norm, value) in [
        ("pad-min", 0.0, "x 0.00, y 0.00"),
        ("pad-center", 0.5, "x 0.50, y 0.50"),
        ("pad-max", 1.0, "x 1.00, y 1.00"),
    ] {
        let pad = keyed(tree, key);
        let p = bounds(tree, pad);
        assert_eq!(
            style(tree, pad).background,
            colors.background,
            "{key}'s fill"
        );
        assert_border(tree, pad, 1.0, colors.border, key);
        let a11y = tree.get_a11y(pad).expect("accessible");
        assert_eq!(a11y.value.as_deref(), Some(value), "{key} reports the dot");

        let [across, down, dot] = children(tree, pad)[..] else {
            panic!("{key} holds two guides and a dot");
        };
        let d = bounds(tree, dot);
        assert_eq!(style(tree, dot).background, colors.primary, "{key}'s dot");
        let travel = p.width - d.width;
        // Layout rounds the dot's offset to a whole pixel.
        assert_at(
            (d.x, d.y),
            (p.x + norm * travel, p.y + norm * travel),
            0.5,
            &format!("{key}'s dot"),
        );
        let (h, v) = (bounds(tree, across), bounds(tree, down));
        assert_eq!(
            (h.x, h.width),
            (p.x, p.width),
            "{key}'s horizontal guide spans it"
        );
        assert_eq!(
            (v.y, v.height),
            (p.y, p.height),
            "{key}'s vertical guide spans it"
        );
        assert_at(
            (v.x + v.width / 2.0, h.y + h.height / 2.0),
            (p.x + p.width / 2.0, p.y + p.height / 2.0),
            0.5,
            &format!("{key}'s guides' crossing"),
        );
    }
}

// =============================================================================
// Badges and chips
// =============================================================================

/// Each badge variant tints its pill with its own meaning's colour (the
/// default with a neutral fill), labels it legibly on that tint as the page
/// shows it, and every pill shares the theme's height and full rounding, a
/// medium gap apart.
#[test]
fn badge_variants() {
    let mut harness = harness(500, 120);
    let scene = harness
        .render("badge_variants", scenes::badge_variants())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let (colors, badge) = (theme.colors(), theme.badge());
    let height = badge.height * theme.density().scale;
    let radius = badge.corner_radius.unwrap_or(badge.height / 2.0);
    let gap = tree.design_tokens().space(Space::Md);
    let variants = [
        ("Default", None),
        ("3", Some(colors.primary)),
        ("NEW", Some(colors.success)),
        ("!", Some(colors.warning)),
        ("Error", Some(colors.error)),
    ];
    let mut previous_right = None;
    for (label, meaning) in variants {
        let id = text_view(tree, label);
        let fill = style(tree, id).background;
        match meaning {
            Some(meaning) => {
                assert_eq!(
                    fill.with_alpha(meaning.a),
                    meaning,
                    "{label} tints with its meaning"
                );
                assert!(fill.a < 1.0, "{label}'s tint is translucent");
            }
            None => assert_eq!(fill.a, 1.0, "the default badge is filled"),
        }
        let text = srgb(text_color(tree, label));
        let ratio = contrast(text, over(fill, page()));
        assert!(ratio >= 4.5, "{label} reads at {ratio:.2}:1 on its tint");
        let b = bounds(tree, id);
        assert_eq!(b.height, height, "{label}'s height");
        assert_eq!(
            style(tree, id).corner_radii_px(),
            [radius; 4],
            "{label} is a pill"
        );
        // A pill as wide as its text has a fractional width, and layout
        // rounds each edge to a whole pixel.
        if let Some(right) = previous_right {
            let between: f32 = b.x - right;
            assert!((between - gap).abs() <= 1.0, "the gap before {label}");
        }
        previous_right = Some(b.x + b.width);
    }
}

/// A chip sits on the surface with the theme's border; a selected one fills
/// with the accent and says it is checked; a removable one carries its
/// remove mark after its label; all share the theme's height and rounding.
#[test]
fn chip_states() {
    let mut harness = harness(500, 120);
    let scene = harness
        .render("chip_states", scenes::chip_states())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let (colors, badge) = (theme.colors(), theme.badge());
    let height = badge.chip_height * theme.density().scale;
    let radius = badge.chip_corner_radius.unwrap_or(badge.chip_height / 2.0);
    let chip_of = |label: &str| parent(tree, text_view(tree, label));

    for (label, selected) in [("Rust", false), ("Go", true), ("Python", false)] {
        let chip = chip_of(label);
        let (fill, border, text) = if selected {
            (colors.primary, colors.primary, Color::WHITE)
        } else {
            (colors.surface, colors.border, colors.text)
        };
        assert_eq!(style(tree, chip).background, fill, "{label}'s fill");
        assert_border(tree, chip, badge.chip_border_width, border, label);
        assert_eq!(text_color(tree, label), text, "{label}'s label");
        assert_eq!(
            tree.get_a11y(chip).expect("accessible").checked,
            Some(selected),
            "{label} says whether it is selected"
        );
        let b = bounds(tree, chip);
        assert_eq!(b.height, height, "{label}'s height");
        assert_eq!(
            style(tree, chip).corner_radii_px(),
            [radius; 4],
            "{label}'s rounding"
        );
    }

    let parts = children(tree, chip_of("Python"));
    assert_eq!(parts.len(), 2, "a removable chip carries a remove mark");
    let (words, mark) = (bounds(tree, parts[0]), bounds(tree, parts[1]));
    assert!(
        mark.x >= words.x + words.width,
        "the mark follows the label"
    );
    for label in ["Rust", "Go"] {
        assert_eq!(
            children(tree, chip_of(label)).len(),
            1,
            "{label} has no remove mark"
        );
    }
    let rust = bounds(tree, chip_of("Rust"));
    let (x, y) = ((rust.x + 3.0) as u32, (rust.y + rust.height / 2.0) as u32);
    assert_reads(
        scene.pixel(x, y),
        srgb(colors.surface),
        0.5,
        "the chip's surface",
    );
}

// =============================================================================
// Breadcrumbs
// =============================================================================

/// The breadcrumb's segment and separator texts, in order, each with its
/// colour and role.
fn trail(tree: &ViewTree, first: &str) -> Vec<(String, Color, Option<Role>)> {
    let row = parent(tree, text_view(tree, first));
    let runs = tree.generate_positioned_text(None);
    children(tree, row)
        .into_iter()
        .map(|id| {
            let run = runs
                .iter()
                .find(|run| run.view_id == id)
                .expect("every part draws");
            let a11y = tree.get_a11y(id).filter(|a| !a.hidden).map(|a| a.role);
            (run.text.clone(), Color::from_linear_array(run.color), a11y)
        })
        .collect()
}

/// Ancestors are links in the link colour, the current page last in the
/// active colour, a separator between each pair in the separator colour,
/// all on one line.
#[test]
fn breadcrumb_basic() {
    let mut harness = harness(500, 80);
    let scene = harness
        .render("breadcrumb_basic", scenes::breadcrumb_basic())
        .expect("render");
    let tree = &scene.tree;
    let colors = theme().colors().clone();
    let separator = theme().breadcrumb().separator.clone();
    let link = (colors.primary, Some(Role::Link));
    let sep = (colors.text_secondary, None);
    let expected: Vec<(String, Color, Option<Role>)> = [
        ("Home", link),
        (separator.as_str(), sep),
        ("Documents", link),
        (separator.as_str(), sep),
        ("Projects", link),
        (separator.as_str(), sep),
        ("lumina-ui", (colors.text, Some(Role::Label))),
    ]
    .into_iter()
    .map(|(text, (color, role))| (text.to_owned(), color, role))
    .collect();
    assert_eq!(trail(tree, "Home"), expected);

    let row = parent(tree, text_view(tree, "Home"));
    let parts = children(tree, row);
    let first = bounds(tree, parts[0]);
    let gap = theme().breadcrumb().gap;
    for pair in parts.windows(2) {
        let (a, b) = (bounds(tree, pair[0]), bounds(tree, pair[1]));
        assert_eq!(b.x, a.x + a.width + gap, "parts run left to right");
        assert_eq!(
            b.y + b.height / 2.0,
            first.y + first.height / 2.0,
            "on one line"
        );
    }
}

/// Truncated to four, the trail keeps its first segment and its last two,
/// and an ellipsis between them that says how many levels it stands for
/// and, doing nothing, reads as the separators do rather than as a link.
#[test]
fn breadcrumb_truncated() {
    let mut harness = harness(500, 80);
    let scene = harness
        .render("breadcrumb_truncated", scenes::breadcrumb_truncated())
        .expect("render");
    let tree = &scene.tree;
    let colors = theme().colors().clone();
    let segments: Vec<(String, Color, Option<Role>)> = trail(tree, "Root")
        .into_iter()
        .filter(|(_, _, role)| role.is_some())
        .collect();
    let link = (colors.primary, Some(Role::Link));
    let expected: Vec<(String, Color, Option<Role>)> = [
        ("Root", link),
        ("\u{2026}", (colors.text_secondary, Some(Role::Label))),
        ("Item B", link),
        ("Detail", (colors.text, Some(Role::Label))),
    ]
    .into_iter()
    .map(|(text, (color, role))| (text.to_owned(), color, role))
    .collect();
    assert_eq!(segments, expected);
    let ellipsis = text_view(tree, "\u{2026}");
    assert_eq!(
        tree.get_a11y(ellipsis)
            .expect("accessible")
            .label
            .as_deref(),
        Some("4 more levels"),
        "the ellipsis says what it stands for"
    );
}

// =============================================================================
// Shortcuts
// =============================================================================

/// The texts `tree` draws, left to right.
fn texts_left_to_right(tree: &ViewTree) -> Vec<String> {
    let mut runs = tree.generate_positioned_text(None);
    runs.sort_by(|a, b| a.x.total_cmp(&b.x));
    runs.into_iter().map(|run| run.text).collect()
}

/// Shortcut labels read as the platform writes them, the modifiers in its
/// order (⇧⌘Z on macOS, Ctrl+Shift+Z elsewhere), in a row a large gap
/// apart. The render pins macOS conventions; the thread-local override is
/// cleared before the test ends.
#[test]
fn shortcut_labels() {
    let mut harness = harness(400, 80);
    lumina::platform::set_mac_keyboard_conventions(Some(true));
    let scene = harness
        .render("shortcut_labels", scenes::shortcut_labels())
        .expect("render");
    lumina::platform::set_mac_keyboard_conventions(Some(false));
    let elsewhere = harness
        .view_to_tree(scenes::shortcut_labels())
        .expect("layout");
    lumina::platform::set_mac_keyboard_conventions(None);

    let tree = &scene.tree;
    assert_eq!(texts_left_to_right(tree), ["⌘S", "⇧⌘Z", "⌥⌘T", "F5"]);
    assert_eq!(
        texts_left_to_right(&elsewhere),
        ["Ctrl+S", "Ctrl+Shift+Z", "Ctrl+Alt+T", "F5"]
    );
    let gap = tree.design_tokens().space(Space::Lg);
    let labels = ["⌘S", "⇧⌘Z", "⌥⌘T", "F5"].map(|text| bounds(tree, text_view(tree, text)));
    for pair in labels.windows(2) {
        // Labels are as wide as their text, and layout rounds each edge.
        let between: f32 = pair[1].x - (pair[0].x + pair[0].width);
        assert!((between - gap).abs() <= 1.0, "labels sit a large gap apart");
        assert_eq!(pair[1].y, pair[0].y, "on one line");
    }
}

/// The overlay lists every registered shortcut in registration order,
/// action left and keys against the panel's right padding, under its title,
/// on the theme's elevated surface.
#[test]
fn shortcut_overlay_panel() {
    use lumina::Shortcut;

    let mut harness = harness(500, 400);
    lumina::platform::set_mac_keyboard_conventions(Some(true));
    let scene = harness
        .render("shortcut_overlay_panel", scenes::shortcut_overlay_panel())
        .expect("render");
    let expected: Vec<(&str, String)> = [
        ("Save", Shortcut::save()),
        ("Open", Shortcut::open()),
        ("Copy", Shortcut::copy()),
        ("Paste", Shortcut::paste()),
        ("Undo", Shortcut::undo()),
        ("Redo", Shortcut::redo()),
        ("Find", Shortcut::find()),
    ]
    .into_iter()
    .map(|(action, shortcut)| (action, shortcut.display()))
    .collect();
    lumina::platform::set_mac_keyboard_conventions(None);

    let tree = &scene.tree;
    let theme = theme();
    let (colors, shortcut) = (theme.colors(), theme.shortcut());
    let panel = labelled(tree, Role::Dialog, "Keyboard Shortcuts");
    assert_eq!(
        style(tree, panel).background,
        colors.surface_elevated,
        "the panel's fill"
    );
    assert_border(tree, panel, 1.0, colors.border, "the panel");
    let parts = children(tree, panel);
    assert_eq!(
        text_color(tree, "Keyboard Shortcuts"),
        colors.text,
        "the title"
    );
    assert_eq!(
        parts.len(),
        1 + expected.len(),
        "a title and a row per shortcut"
    );

    let p = bounds(tree, panel);
    let inner_right = p.x + p.width - shortcut.overlay_padding;
    let keys_color = shortcut.text_color.unwrap_or(colors.text_secondary);
    let runs = tree.generate_positioned_text(None);
    let mut previous_y = bounds(tree, parts[0]).y;
    for (row, (action, keys)) in parts[1..].iter().zip(&expected) {
        let [label, combo] = children(tree, *row)[..] else {
            panic!("{action}'s row holds an action and its keys");
        };
        let text_of = |id| {
            runs.iter()
                .find(|run| run.view_id == id)
                .map(|run| run.text.clone())
                .expect("it draws")
        };
        assert_eq!(text_of(label), *action, "rows keep registration order");
        assert_eq!(text_of(combo), *keys, "{action}'s keys");
        let c = bounds(tree, combo);
        assert!(
            (c.x + c.width - inner_right).abs() <= 0.5,
            "{action}'s keys meet the right padding"
        );
        let run = runs.iter().find(|run| run.view_id == combo).expect("drawn");
        assert_eq!(
            Color::from_linear_array(run.color),
            keys_color,
            "{action}'s keys colour"
        );
        let y = bounds(tree, *row).y;
        assert!(y > previous_y, "{action}'s row sits below the one before");
        previous_y = y;
    }
}
