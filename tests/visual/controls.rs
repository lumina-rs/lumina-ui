//! Controls: buttons, checkboxes, toggles, disclosure groups, selects, tabs,
//! colour pickers, chips, and focus/pointer reftests.
//!
//! Tree-only checks for these controls live in `tests/widget_tree/controls.rs`;
//! this module keeps only scenes that assert frame pixels or compare live
//! renders against static faces.

use lumina::Role;
use lumina::layout::ViewTree;
use lumina::testing::{Fuzz, compare_renders};
use lumina::{Color, PointerEvent, PointerEventKind, Signal, View, ViewId};
use lumina_ui::theme::Space;
use lumina_ui::widgets::{
    ButtonVariant, ColorSwatchState, Hsv, button, checkbox, color_swatch, radio_button, spinner,
    toggle,
};

use crate::common::inspect::{
    assert_border, assert_no_border, assert_reads, assert_same_color, bounds, children,
    effective_style, icon_svg, keyed, over, page, parent, srgb, style, svg_of, text_color,
    text_view, theme,
};
use crate::common::{Rendered, WidgetTestHarness, harness, scenes};

const WIDGET_WIDTH: u32 = 400;
const WIDGET_HEIGHT: u32 = 200;
const LAYOUT_WIDTH: u32 = 600;
const TABS_WIDTH: u32 = 500;
const TABS_HEIGHT: u32 = 150;
const PICKER_WIDTH: u32 = 250;
const PICKER_ALPHA_HEIGHT: u32 = 355;

/// A point inside the control at `id`, left of centred text and clear of its
/// rounded corners, as frame coordinates.
fn inside_left(rendered: &Rendered, id: ViewId) -> (u32, u32) {
    let b = bounds(&rendered.tree, id);
    ((b.x + 4.0) as u32, (b.y + b.height / 2.0) as u32)
}

// =============================================================================
// Buttons
// =============================================================================

/// Button variants, static hover/press states, and disabled variants all take
/// their theme tokens and reach the frame unchanged.
#[test]
fn button_variants_states_and_disabled() {
    let mut harness = harness(LAYOUT_WIDTH, WIDGET_HEIGHT);

    // Each variant takes its own fill, border and label colour, at the theme's
    // height, a medium gap apart.
    {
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
                button.secondary_background.unwrap_or(Color::TRANSPARENT),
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

    // Static hover and press take the hover and pressed fills.
    {
        harness.reset_interaction_state();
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

    // Disabled buttons of every variant draw the disabled fill and label with
    // no border, and a disabled button draws no focus ring even when focused.
    {
        harness.reset_interaction_state();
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
            assert_eq!(
                style(tree, id).outline_width_val(),
                0.0,
                "{label} draws no ring"
            );
            assert_eq!(text_color(tree, label), text, "{label}'s label colour");
        }
        let (x, y) = inside_left(&scene, text_view(tree, "Primary"));
        assert_reads(scene.pixel(x, y), srgb(fill), 0.5, "the disabled fill");
    }
}

/// Keyboard focus and a static `.focused(true)` draw the same ring, and the
/// ring is a band `width` wide, `offset` outside the button on every side,
/// with the page showing between.
pub(crate) fn assert_focus_ring(
    harness: &mut WidgetTestHarness,
    name: &str,
    label: &str,
    scene: impl FnOnce() -> View,
    unfocused: impl FnOnce() -> View,
    ring: Color,
) {
    let shown = assert_tab_draws(harness, name, scene, unfocused);
    assert_ring_band(&shown, text_view(&shown.tree, label), ring);
}

/// Renders `scene`, a control with a static `.focused(true)`, and checks
/// that pressing Tab in `unfocused`, the same control without it, draws the
/// same frame. Returns the static render.
///
/// Both builders run lazily so each view's post-build hooks (e.g. checkbox
/// checkmark sync) are queued and drained against its own reset interaction
/// state.
fn assert_tab_draws(
    harness: &mut WidgetTestHarness,
    name: &str,
    scene: impl FnOnce() -> View,
    unfocused: impl FnOnce() -> View,
) -> Rendered {
    harness.reset_interaction_state();
    let shown = harness.render(name, scene()).expect("render");

    harness.reset_interaction_state();
    let mut live = harness.view_to_tree(unfocused()).expect("layout");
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
        (
            s.outline_width_val(),
            s.outline_offset_val(),
            s.outline_color_val()
        ),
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

/// Keyboard focus and a static `.focused(true)` draw the same ring on buttons,
/// danger buttons, checkboxes, toggles, radio buttons, sliders, disclosure
/// headers, and selects, with the band outside the target control.
#[test]
fn controls_focus_rings() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let ring = theme().focus_ring().color;
    let danger_ring = theme().focus_ring().danger_color;

    // Primary button
    assert_focus_ring(
        &mut harness,
        "button_focused",
        "Focused",
        scenes::button_focused,
        || scenes::center_in_frame(button("Focused").build()),
        ring,
    );

    // Danger button
    assert_focus_ring(
        &mut harness,
        "button_danger_focused",
        "Danger Focused",
        scenes::button_danger_focused,
        || {
            scenes::center_in_frame(
                button("Danger Focused")
                    .variant(ButtonVariant::Danger)
                    .build(),
            )
        },
        danger_ring,
    );

    // Checkbox rings its box, not its row
    {
        let shown = assert_tab_draws(
            &mut harness,
            "checkbox_focused",
            scenes::checkbox_focused,
            || scenes::center_in_frame(checkbox(true, "Focused").build()),
        );
        assert_ring_band(&shown, control_of(&shown.tree, "Focused"), ring);
    }

    // Toggle rings its track, not its row
    {
        let enabled = Signal::new(true);
        let shown = assert_tab_draws(
            &mut harness,
            "toggle_focused",
            scenes::toggle_focused,
            || scenes::center_in_frame(toggle(&enabled, "Focused").build()),
        );
        assert_ring_band(&shown, control_of(&shown.tree, "Focused"), ring);
    }

    // Radio button rings its circle, not its row
    {
        let shown = assert_tab_draws(&mut harness, "radio_focused", scenes::radio_focused, || {
            scenes::center_in_frame(radio_button("Focused", true).build())
        });
        assert_round_ring_band(&shown, control_of(&shown.tree, "Focused"), ring);
    }

    // Slider rings its thumb, the part the keys move, and nothing rings the
    // slider around it.
    {
        let shown = assert_tab_draws(
            &mut harness,
            "slider_focused",
            || scenes::slider_at_half(true),
            || scenes::slider_at_half(false),
        );
        let focus = theme().focus_ring().clone();
        let thumb = keyed(&shown.tree, "slider__thumb");
        let outline = style(&shown.tree, thumb);
        assert_eq!(
            (
                outline.outline_width_val(),
                outline.outline_offset_val(),
                outline.outline_color_val()
            ),
            (focus.width, focus.offset, focus.color),
            "the ring is the thumb's own outline"
        );
        // The band is read above the thumb, where it lies on the page alone:
        // the thumb's shadow falls under its lower half and the track runs
        // behind its sides. A circle's band is whole only at its middle pixel.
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

    // Disclosure group rings its header
    {
        let shown = assert_tab_draws(
            &mut harness,
            "disclosure_focused",
            scenes::disclosure_focused,
            scenes::disclosure_collapsed,
        );
        let header = parent(&shown.tree, text_view(&shown.tree, "Shape Styling"));
        assert_ring_band(&shown, header, ring);
    }

    // Select rings its trigger
    {
        let shown = assert_tab_draws(
            &mut harness,
            "select_focused",
            scenes::select_focused,
            scenes::select_basic,
        );
        let trigger = holding(&shown.tree, "Medium", Role::ComboBox);
        assert_ring_band(&shown, trigger, ring);
    }
}

// =============================================================================
// Checkboxes, toggles and radios
// =============================================================================

/// The drawn control of the checkbox, toggle or radio button labelled
/// `label`: the box, track or circle that leads its row.
pub(crate) fn control_of(tree: &ViewTree, label: &str) -> ViewId {
    children(tree, parent(tree, text_view(tree, label)))[0]
}

fn faded(color: Color, factor: f32) -> Color {
    color.with_alpha(color.alpha() * factor)
}

/// Each state's track takes its fill, the knob dims when disabled, and an
/// enabled knob sits at the end its state puts it: an opaque knob reads as
/// itself there and not at the other end.
fn assert_toggle_states(harness: &mut WidgetTestHarness, scene: &Rendered) {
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
        let settled = effective_style(tree, harness.context_mut().interaction_state_mut(), track);
        assert_eq!(settled.background, fill, "{label}'s track");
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
fn toggle_states() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let scene = harness
        .render("toggle_states", scenes::toggle_states())
        .expect("render");
    assert_toggle_states(&mut harness, &scene);
}

/// Where the pointer is put on a control's row.
#[derive(Clone, Copy)]
enum On {
    Control,
    Label,
}

/// Draws the control `build` makes, labelled `label` and centred in the
/// frame, with the pointer moved onto its control or its label and, for
/// `press`, held down there. Resets interaction state before each draw so no
/// hover or press is left over from another.
fn drawn_with_pointer(
    harness: &mut WidgetTestHarness,
    build: &dyn Fn() -> View,
    label: &str,
    on: On,
    press: bool,
) -> Vec<u8> {
    harness.reset_interaction_state();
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
fn assert_label_drives_control(
    harness: &mut WidgetTestHarness,
    name: &str,
    label: &str,
    build: &dyn Fn() -> View,
) {
    harness.reset_interaction_state();
    let idle = {
        let tree = harness
            .view_to_tree(scenes::center_in_frame(build()))
            .expect("layout");
        harness.draw(&tree).expect("render")
    };
    let (width, height) = harness.dimensions();

    for (press, state) in [(false, "hovered"), (true, "pressed")] {
        let scene = format!("{name}_{state}_from_label");
        let on_control = drawn_with_pointer(harness, build, label, On::Control, press);
        let on_label = drawn_with_pointer(harness, build, label, On::Label, press);
        assert_ne!(on_control, idle, "the control shows it is {state}");
        compare_renders(&scene, &on_control, &on_label, width, height, Fuzz::EXACT)
            .expect("the label drives the control as the control does");
        lumina::testing::capture(&scene, &on_label, width, height).expect("capture");
    }
}

/// Hovering or pressing the label of a checkbox, toggle or radio button
/// drives its box, track or circle identically to hovering or pressing the
/// control itself.
#[test]
fn label_drives_toggle_controls() {
    let mut harness = harness(WIDGET_WIDTH, WIDGET_HEIGHT);

    assert_label_drives_control(&mut harness, "checkbox", "Remember me", &|| {
        checkbox(true, "Remember me").build()
    });

    let enabled = Signal::new(true);
    assert_label_drives_control(&mut harness, "toggle", "Wi-Fi", &|| {
        toggle(&enabled, "Wi-Fi").build()
    });

    assert_label_drives_control(&mut harness, "radio", "Small", &|| {
        radio_button("Small", true).build()
    });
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
    let rule = style(tree, bar_id).border_edges()[2];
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

/// First-active, middle-active, and icon-leading tab bars draw their
/// indicator and bottom rule cleanly across every tab.
#[test]
fn tabs_variants() {
    let mut harness = harness(TABS_WIDTH, TABS_HEIGHT);

    {
        let scene = harness
            .render("tabs_basic", scenes::tabs_basic())
            .expect("render");
        assert_tabs(&scene, &["General", "Appearance", "Advanced"], 0);
    }

    {
        harness.reset_interaction_state();
        let scene = harness
            .render("tabs_active_middle", scenes::tabs_active_middle())
            .expect("render");
        assert_tabs(&scene, &["General", "Appearance", "Advanced"], 1);
    }

    // Each tab leads with its icon, the label's size and colour, and the
    // label follows it; the indicator spans the widened active tab.
    {
        harness.reset_interaction_state();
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
}

/// A raised active tab overlaps the bar's bottom border by a negative margin
/// and carries an open-bottom rounded outline (`top`, `left`, `right`), so its
/// body covers the bar's rule and opens seamlessly into the pane below while
/// the bar's rule stays visible beneath the inactive tabs.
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
    let (_, active_border_color) = t
        .active_border
        .expect("Vista's raised active tab has an open-bottom border");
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
    let inactive = bounds(tree, tabs[1]);
    assert_eq!(
        tab.y + tab.height,
        bar.y + bar.height,
        "the raised tab {tab:?} reaches the bottom of its bar {bar:?}, covering the rule"
    );
    assert_eq!(
        inactive.y + inactive.height,
        bar.y + bar.height - rule_width,
        "inactive tab {inactive:?} stops above the bar's bottom rule"
    );

    let rule_y = (bar.y + bar.height - rule_width) as u32;
    // Active tab opens through the bar's bottom rule: its face fills `rule_y`.
    let active_x = (tab.x + tab.width / 2.0) as u32;
    assert_reads(
        scene.pixel(active_x, rule_y),
        srgb(face),
        2.0,
        "the raised active tab's body covers the bar's rule",
    );
    // Inactive tabs leave the bar's bottom rule visible beneath them.
    for &id in &tabs[1..] {
        let b = bounds(tree, id);
        let x = (b.x + b.width / 2.0) as u32;
        assert_reads(
            scene.pixel(x, rule_y),
            over(rule_color, page()),
            1.0,
            "the bar's rule under inactive tabs",
        );
    }
    // Active tab's open-bottom outline follows its rounded top corners:
    // top border at midpoint, page background outside the top-left corner arc.
    assert_reads(
        scene.pixel(active_x, tab.y as u32),
        over(active_border_color, page()),
        2.0,
        "the raised active tab's top border",
    );
    assert_reads(
        scene.pixel(tab.x as u32, tab.y as u32),
        srgb(page()),
        1.0,
        "outside the raised active tab's rounded top-left corner",
    );
}

// =============================================================================
// Selects (helper for controls_focus_rings)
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

// =============================================================================
// Colour pickers
// =============================================================================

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
    let fill = if color.alpha() < 1.0 {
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

/// Opaque and alpha-enabled colour pickers draw the square colour at the
/// indicator and place every HSV thumb and swatch readout accurately.
#[test]
fn color_pickers() {
    let mut harness = harness(PICKER_WIDTH, PICKER_ALPHA_HEIGHT);

    {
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

    {
        harness.reset_interaction_state();
        let scene = harness
            .render("color_picker_alpha", scenes::color_picker_alpha())
            .expect("render");
        let color = Color::rgb(0xCC, 0x7A, 0x52).with_alpha(128.0 / 255.0);
        assert_picker(&scene, &scene.tree, color, "#CC7A5280", Some("50%"));
    }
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

/// Closed colour wells (opaque, translucent over checkerboard, disabled) and
/// an open swatch popover picker drawn through the overlay host.
#[test]
fn color_swatches() {
    let mut harness = harness(360, 420);

    // Closed colour wells: equal circles with the theme's hairline border; an
    // opaque well reads as its fill, a translucent one lies over a
    // checkerboard, and a disabled one is half faded and takes no focus.
    {
        let scene = harness
            .render("color_swatch_row", scenes::color_swatch_row())
            .expect("render");
        let tree = &scene.tree;
        let border = theme().colors().border;
        let wells = ["Opaque", "Translucent", "Disabled"]
            .map(|label| labelled(tree, Role::ColorWell, label));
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
        harness.reset_interaction_state();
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

    // Opening a swatch shows its picker in the theme's popover panel, through
    // the overlay host as an app opens it.
    {
        harness.reset_interaction_state();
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
        assert_eq!(
            inner.x - p.x,
            popover.border_width + popover.padding,
            "the panel's border and padding"
        );
        let well = bounds(
            &scene.tree,
            labelled(&scene.tree, Role::ColorWell, "Translucent"),
        );
        assert!(
            placed.offset.1 + p.y >= well.y + well.height,
            "the popover opens below its swatch, clear of it"
        );
    }
}

// =============================================================================
// Chips
// =============================================================================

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
// Spinner
// =============================================================================

/// A gradient arc spinner sweeps smoothly clockwise from transparent at 12
/// o'clock to full accent colour at its rounded leading head (9 o'clock for
/// the default 0.75 sweep), with no internal wrap seam and a clean gap.
#[test]
fn spinner_gradient_arc_is_monotonic_and_seamless() {
    use lumina::{AlignItems, JustifyContent, Style};
    use lumina_ui::theme::{ObsidianTheme, Theme};

    let dark = ObsidianTheme::new();
    let bg = dark.colors().background;
    let accent = dark.colors().primary;
    let size = 64.0_f32;
    let stroke = dark.progress().spinner_stroke_width;
    let mid_r = (size - stroke) / 2.0;

    let view = View::new()
        .key("spinner-stage")
        .style(
            Style::new()
                .size(120.0, 120.0)
                .background(bg)
                .align(AlignItems::Center)
                .justify(JustifyContent::Center),
        )
        .children(vec![spinner().size(size).theme(&dark).build()]);

    let mut harness = harness(120, 120);
    let scene = harness
        .render("spinner_gradient_arc", view)
        .expect("render");
    let tree = &scene.tree;
    let spinner_id = children(tree, keyed(tree, "spinner-stage"))[0];
    let arc_id = children(tree, spinner_id)[0];
    let b = bounds(tree, arc_id);
    let cx = b.x + b.width / 2.0;
    let cy = b.y + b.height / 2.0;

    let sample_at = |degrees: f32| -> [u8; 4] {
        let rad = degrees.to_radians();
        let px = (cx + mid_r * rad.sin()).floor() as u32;
        let py = (cy - mid_r * rad.cos()).floor() as u32;
        scene.pixel(px, py)
    };

    // Blue intensity must rise strictly monotonically along the 270° sweep
    // (catches any conic-gradient wrap seam landing inside the visible arc).
    let angles = [
        30.0_f32, 60.0, 90.0, 120.0, 150.0, 180.0, 210.0, 240.0, 265.0,
    ];
    let blues: Vec<u8> = angles.iter().map(|&deg| sample_at(deg)[2]).collect();
    for pair in blues.windows(2) {
        assert!(
            pair[1] > pair[0],
            "spinner gradient should increase monotonically clockwise without a seam, got B={blues:?} at {angles:?}"
        );
    }

    // At 270° (center of the semicircular rounded leading cap), coverage is
    // 100% and the gradient has reached full accent colour.
    assert_reads(
        sample_at(270.0),
        srgb(accent),
        2.0,
        "spinner leading rounded head at full accent colour",
    );

    // Midpoint of the 90° gap (315°) stays untouched background.
    assert_reads(sample_at(315.0), srgb(bg), 0.5, "spinner empty gap");
}

// =============================================================================
// Segmented Control
// =============================================================================

/// Segmented control with icons renders SVG icons sized to the active control
/// tier and tinted to match active/inactive text; icon-only mode hides visual
/// labels while keeping compact targets, accessibility labels, and automatic
/// grouped hover tooltips.
#[test]
fn segmented_control_icons_and_tooltips() {
    use lumina::{PointerEvent, PointerEventKind, Role};

    let mut harness = harness(420, 140);

    // Icon + label: each segment leads with its SVG icon at font size, followed
    // by the label at the expected gap, tinted to match active/inactive text.
    {
        let scene = harness
            .render(
                "segmented_control_with_icons",
                scenes::segmented_control_with_icons(),
            )
            .expect("render");
        let tree = &scene.tree;
        let theme = theme();
        let icons = theme
            .widget_icons()
            .expect("the harness loads widget icons");
        let size = theme.text_style(theme.button().text).size;
        let gap = 6.0 * theme.density().scale;
        let labels = ["List", "Grid", "Split"];

        for (i, (label, source)) in labels
            .iter()
            .zip([icons.list_view, icons.grid_view, icons.sidebar])
            .enumerate()
        {
            let icon_id = keyed(tree, &format!("seg-icons-{i}-icon"));
            let label_id = keyed(tree, &format!("seg-icons-{i}-label"));
            assert!(svg_of(tree, icon_id) == icon_svg(source), "{label}'s icon");
            let (glyph, words) = (bounds(tree, icon_id), bounds(tree, label_id));
            assert_eq!(
                (glyph.width, glyph.height),
                (size, size),
                "{label}'s icon size"
            );
            assert!(
                (words.x - (glyph.x + glyph.width + gap)).abs() < 0.5,
                "{label} follows its icon (icon right={}, gap={gap}, text x={})",
                glyph.x + glyph.width,
                words.x
            );
            assert_eq!(
                style(tree, icon_id).background,
                text_color(tree, label),
                "{label}'s icon takes its text colour"
            );
        }
    }

    // Icon-only: labels are hidden visually, kept for a11y, and hovering shows
    // the automatic label tooltip (switching immediately across the delay group).
    {
        harness.reset_interaction_state();
        let mut tree = harness
            .view_to_tree(scenes::segmented_control_icon_only())
            .expect("layout");
        let theme = theme();
        let size = theme.text_style(theme.button().text).size;

        for (i, expected_label) in ["List view", "Grid view", "Split view"].iter().enumerate() {
            let seg_id = keyed(&tree, &format!("seg-icon-only-{i}"));
            let icon_id = keyed(&tree, &format!("seg-icon-only-{i}-icon"));
            assert!(
                tree.find_view_by_key(&format!("seg-icon-only-{i}-label"))
                    .is_none(),
                "icon-only segment {i} omits visual label"
            );
            let a11y = tree.view_at(seg_id).expect("seg").a11y();
            assert_eq!(a11y.role, Role::RadioButton);
            assert_eq!(a11y.label.as_deref(), Some(*expected_label));
            let b = bounds(&tree, icon_id);
            assert_eq!((b.width, b.height), (size, size));
            let expected_tint = if i == 1 {
                theme.colors().text
            } else {
                theme.colors().text_secondary
            };
            assert_eq!(style(&tree, icon_id).background, expected_tint);
        }

        // Hover segment 0, wait out the theme's tooltip delay, and verify the
        // automatic label tooltip appears.
        let seg0 = bounds(&tree, keyed(&tree, "seg-icon-only-0"));
        harness.pointer(
            &mut tree,
            PointerEventKind::Move,
            PointerEvent::new(seg0.x + seg0.width / 2.0, seg0.y + seg0.height / 2.0),
        );
        harness.layout(&mut tree).expect("start tooltip timer");
        std::thread::sleep(theme.timing().tooltip_delay + std::time::Duration::from_millis(20));
        harness.rest(&mut tree).expect("rest on seg 0");
        {
            let tip_layer = tree
                .overlays()
                .find(|o| !o.is_closing)
                .expect("hovering an icon-only segment shows its label tooltip");
            assert_eq!(tip_layer.tree.root().a11y().role, Role::Tooltip);
            assert_eq!(
                tip_layer.tree.root().a11y().label.as_deref(),
                Some("List view")
            );
        }

        // Sweep to segment 2 with no sleep: the shared delay group opens its
        // tooltip immediately.
        let seg2 = bounds(&tree, keyed(&tree, "seg-icon-only-2"));
        harness.pointer(
            &mut tree,
            PointerEventKind::Move,
            PointerEvent::new(seg2.x + seg2.width / 2.0, seg2.y + seg2.height / 2.0),
        );
        harness.rest(&mut tree).expect("immediate rest on seg 2");
        let scene = harness
            .render_tree("segmented_control_icon_only", tree)
            .expect("render icon-only with tooltip");
        let tip_layer = scene.tree.overlays().find(|o| !o.is_closing).expect(
            "sweeping across delay-grouped icon-only segments opens next tooltip immediately",
        );
        assert_eq!(tip_layer.tree.root().a11y().role, Role::Tooltip);
        assert_eq!(
            tip_layer.tree.root().a11y().label.as_deref(),
            Some("Split view")
        );
    }
}
