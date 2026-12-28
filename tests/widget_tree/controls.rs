//! CPU-only tree, layout, token, and accessibility tests for controls:
//! checkboxes, disclosure groups, selects, text fields, XY pads, badges,
//! breadcrumbs, and shortcuts.

use lumina::Role;
use lumina::layout::ViewTree;
use lumina::{Color, Shortcut, ViewId};
use lumina_ui::theme::{Space, TextTier};
use lumina_ui::widgets::{IconSource, TextFieldState, text_area, text_input};

use crate::common::inspect::{
    assert_border, assert_same_color, assert_style_border, assert_style_no_border, bounds,
    children, contrast, effective_style, icon_svg, keyed, over, page, parent, srgb, style, svg_of,
    text_color, text_view, theme,
};
use crate::common::{TreeTestHarness, scenes, tree_harness};

const WIDGET_WIDTH: u32 = 400;
const WIDGET_HEIGHT: u32 = 200;
const SELECT_WIDTH: u32 = 300;
const SELECT_HEIGHT: u32 = 200;

// =============================================================================
// Checkboxes
// =============================================================================

/// The drawn control of the checkbox labelled `label`: the box that leads its
/// row.
fn control_of(tree: &ViewTree, label: &str) -> ViewId {
    children(tree, parent(tree, text_view(tree, label)))[0]
}

/// Whether the text of `id` shows, through the selection the runner's
/// post-build pass made and the settled springs applied.
fn shows(harness: &mut TreeTestHarness, tree: &ViewTree, id: ViewId) -> bool {
    let state = harness.interaction_state_mut();
    tree.generate_positioned_text(Some(&*state))
        .into_iter()
        .find(|run| run.view_id == id)
        .is_some_and(|run| run.color[3] > 0.0)
}

fn faded(color: Color, factor: f32) -> Color {
    color.with_alpha(color.alpha() * factor)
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
fn assert_checkbox_states(harness: &mut TreeTestHarness, tree: &ViewTree) {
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
        let settled = effective_style(tree, harness.interaction_state_mut(), id);
        assert_same_color(settled.background, fill, &format!("{label}'s box"));
        match edge {
            Some(color) => assert_style_border(&settled, cb.border_width, color, label),
            None => assert_style_no_border(&settled, label),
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

#[test]
fn checkbox_states() {
    let mut harness = tree_harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::checkbox_states())
        .expect("layout");
    assert_checkbox_states(&mut harness, &tree);
}

// =============================================================================
// Disclosure groups
// =============================================================================

/// The header of the group titled "Shape Styling": a disclosure triangle
/// that reports its state, its chevron rotated to match the state in a slot
/// the title's size, and the title after it.
fn assert_disclosure_header(harness: &mut TreeTestHarness, tree: &ViewTree, open: bool) -> ViewId {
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
    assert!(
        svg_of(tree, chevron) == icon_svg(icons.disclosure_right),
        "the chevron uses the right-pointing icon and rotates on a spring"
    );
    let chevron_style = effective_style(tree, harness.interaction_state_mut(), chevron);
    let expected_rot = if open {
        std::f32::consts::FRAC_PI_2
    } else {
        0.0
    };
    assert!(
        (chevron_style.rotation - expected_rot).abs() < 0.01,
        "the chevron rotation is {} (expected {expected_rot})",
        chevron_style.rotation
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

/// Collapsed, the drawer clips the body to 0px and marks it inert and hidden
/// from assistive technology so closing clips live content smoothly.
#[test]
fn disclosure_collapsed() {
    let mut harness = tree_harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::disclosure_collapsed())
        .expect("layout");
    let header_id = assert_disclosure_header(&mut harness, &tree, false);
    let group = parent(&tree, header_id);
    let drawer = children(&tree, group)[1];
    assert_eq!(bounds(&tree, drawer).height, 0.0, "drawer collapsed to 0px");
    assert!(style(&tree, drawer).inert, "collapsed drawer is inert");
    assert!(
        tree.get_a11y(drawer).expect("drawer a11y").hidden,
        "collapsed drawer is hidden from assistive technology"
    );
}

/// Expanded, the body sits below the header and shares the chevron's left
/// edge.
#[test]
fn disclosure_expanded() {
    let mut harness = tree_harness(WIDGET_WIDTH, WIDGET_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::disclosure_expanded())
        .expect("layout");
    let header_id = assert_disclosure_header(&mut harness, &tree, true);
    let chevron = bounds(&tree, children(&tree, header_id)[0]);
    let header = bounds(&tree, header_id);
    let theme = theme();
    let body_gap = theme.spacing().sm * theme.density().scale;
    let first = bounds(&tree, text_view(&tree, "Blend mode: Normal"));
    let second = bounds(&tree, text_view(&tree, "Opacity: 100%"));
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
    let border_right = tree.get_computed_border(trigger).unwrap_or([0.0; 4])[1];
    assert_eq!(
        c.x + c.width,
        b.x + b.width - border_right - field.padding_horizontal,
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

/// No selection and a selection past the options both show the
/// placeholder, chevron included, in the placeholder colour.
#[test]
fn select_placeholder() {
    let mut harness = tree_harness(SELECT_WIDTH, SELECT_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::select_placeholder())
        .expect("layout");
    assert_trigger(&tree, "Pick a color", placeholder_color());
    assert_trigger(&tree, "Pick a size", placeholder_color());
}

/// Open in place, the options list straight below the trigger, as wide as
/// it, one row per option in order with the selected one highlighted.
#[test]
fn select_open() {
    let mut harness = tree_harness(SELECT_WIDTH, SELECT_HEIGHT);
    let tree = harness.view_to_tree(scenes::select_open()).expect("layout");
    let trigger = bounds(&tree, assert_trigger(&tree, "Medium", value_color()));
    let theme = theme();
    let (colors, menu) = (theme.colors(), theme.menu());
    let selected_fill = menu.selected_background.unwrap_or(colors.primary);
    let selected_text = menu.selected_text.unwrap_or(Color::WHITE);

    let rows: Vec<ViewId> = ["Small", "Medium", "Large"]
        .iter()
        .map(|option| holding(&tree, option, Role::MenuItem))
        .collect();
    let list = bounds(&tree, holding(&tree, "Small", Role::Menu));
    assert_eq!(
        list.y,
        trigger.y + trigger.height,
        "the list opens under the trigger"
    );
    assert_eq!(
        list.width, trigger.width,
        "the list is as wide as the trigger"
    );
    let first = bounds(&tree, rows[0]);
    for (i, &row) in rows.iter().enumerate() {
        let b = bounds(&tree, row);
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
            if style(&tree, id).background == selected_fill {
                fills += 1;
            }
            pending.extend(children(&tree, id));
        }
        assert_eq!(
            fills,
            usize::from(selected),
            "{option} is highlighted only if selected"
        );
        let run = tree
            .generate_positioned_text(None)
            .into_iter()
            .find(|run| run.text == option && holds(&tree, row, run.view_id))
            .expect("the option draws");
        let expected = if selected { selected_text } else { colors.text };
        assert_eq!(
            Color::from_linear_array(run.color),
            expected,
            "{option}'s colour"
        );
    }
}

/// A leading icon sits first in the trigger, the value's size and colour,
/// and the value follows it after the field's gap.
#[test]
fn select_with_icon() {
    let mut harness = tree_harness(400, 200);
    let tree = harness
        .view_to_tree(scenes::select_with_icon())
        .expect("layout");
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let size = theme.text_style(theme.text_input().text).size;
    for (value, color, source) in [
        ("Last 7 days", value_color(), icons.calendar),
        ("Filter by type", placeholder_color(), icons.filter),
    ] {
        let trigger = assert_trigger(&tree, value, color);
        let parts = children(&tree, trigger);
        let glyph = parts[0];
        assert!(svg_of(&tree, glyph) == icon_svg(source), "{value}'s icon");
        assert_eq!(
            style(&tree, glyph).background,
            color,
            "{value}'s icon colour"
        );
        let (g, words) = (bounds(&tree, glyph), bounds(&tree, parts[1]));
        assert_eq!((g.width, g.height), (size, size), "{value}'s icon size");
        // The field trigger's gap between its parts.
        assert_eq!(words.x, g.x + g.width + 6.0, "{value} follows its icon");
    }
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
    let mut harness = tree_harness(400, 300);
    let tree = harness
        .view_to_tree(scenes::text_input_with_icons())
        .expect("layout");
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let size = theme.text_style(theme.text_input().text).size;
    let gap = 6.0 * theme.density().scale;
    let (text, placeholder, _) = field_colors();

    let check_icon = |field: ViewId, glyph: ViewId, source: IconSource, what: &str| {
        let (f, g) = (bounds(&tree, field), bounds(&tree, glyph));
        assert!(svg_of(&tree, glyph) == icon_svg(source), "{what}'s icon");
        assert_eq!((g.width, g.height), (size, size), "{what}'s icon size");
        assert!(
            ((g.y + g.height / 2.0) - (f.y + f.height / 2.0)).abs() <= 0.5,
            "{what}'s icon is centred on the field"
        );
        assert_eq!(
            style(&tree, glyph).background,
            placeholder,
            "{what}'s icon colour"
        );
    };
    let inner_right = |field: ViewId| {
        let f = bounds(&tree, field);
        let padding = tree.get_computed_padding(field).expect("laid out");
        let border = tree.get_computed_border(field).unwrap_or([0.0; 4]);
        f.x + f.width - padding[1] - border[1]
    };

    let search = keyed(&tree, "search");
    let parts = children(&tree, search);
    check_icon(search, parts[0], icons.search, "the search field");
    let (glyph, words) = (bounds(&tree, parts[0]), bounds(&tree, parts[1]));
    assert_eq!(
        words.x,
        glyph.x + glyph.width + gap,
        "the search text follows its icon"
    );
    assert_eq!(text_color(&tree, "lumina widgets"), text, "typed text");

    let password = keyed(&tree, "password");
    let parts = children(&tree, password);
    check_icon(password, parts[1], icons.eye, "the password field");
    let glyph = bounds(&tree, parts[1]);
    assert_eq!(
        glyph.x + glyph.width,
        inner_right(password),
        "the eye sits at the right padding"
    );

    let both = keyed(&tree, "search-clear");
    let parts = children(&tree, both);
    check_icon(both, parts[0], icons.search, "the clearable field");
    check_icon(both, parts[2], icons.close, "the clearable field's clear");
    let glyph = bounds(&tree, parts[2]);
    assert_eq!(
        glyph.x + glyph.width,
        inner_right(both),
        "the clear sits at the right padding"
    );
    assert_eq!(
        text_color(&tree, "Type to search..."),
        placeholder,
        "the placeholder"
    );
}

/// A focused empty field holds the caret where typed text will start, and
/// the dimmed placeholder exactly there too; its border takes the focus
/// colour. The same for a text area.
#[test]
fn text_fields_focused_empty() {
    let mut harness = tree_harness(400, 220);
    let tree = harness
        .view_to_tree(scenes::text_fields_focused_empty())
        .expect("layout");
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
        let field = keyed(&tree, key);
        assert_border(&tree, field, border_width, focus_border, key);
        let edit = keyed(&tree, &format!("{key}-text"));
        let shown = bounds(&tree, text_view(&tree, words));
        let typed_at = bounds(&typed, keyed(&typed, &format!("{key}-text")));
        assert_eq!(
            bounds(&tree, edit).x,
            typed_at.x,
            "{key}'s caret sits where text starts"
        );
        assert_eq!(
            shown.x, typed_at.x,
            "{key}'s placeholder sits where text starts"
        );
        let dimmed = text_color(&tree, words);
        assert_same_color(
            dimmed,
            placeholder.with_alpha(placeholder.alpha() * 0.5),
            key,
        );
    }
}

/// A text area is as tall as its rows, a dragged one as tall as the drag
/// left it; an enabled resizable one carries its grip in the bottom-right
/// corner, and a fixed or disabled one has none.
#[test]
fn text_area_resizable() {
    let mut harness = tree_harness(400, 460);
    let tree = harness
        .view_to_tree(scenes::text_area_resizable())
        .expect("layout");
    let height = |key: &str| bounds(&tree, keyed(&tree, key)).height;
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
        let area_id = keyed(&tree, key);
        let area = bounds(&tree, area_id);
        let [_, border_r, border_b, _] = tree.get_computed_border(area_id).unwrap_or([0.0; 4]);
        let grip = bounds(&tree, keyed(&tree, &format!("{key}-grip")));
        assert_eq!(
            (grip.width, grip.height),
            (grip_size, grip_size),
            "{key}'s grip"
        );
        assert_eq!(
            (grip.x + grip.width, grip.y + grip.height),
            (
                area.x + area.width - border_r,
                area.y + area.height - border_b
            ),
            "{key}'s grip sits in its bottom-right corner inside its border"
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

/// Asserts `actual` lies within `slack` of `expected` on each axis.
#[track_caller]
fn assert_at(actual: (f32, f32), expected: (f32, f32), slack: f32, what: &str) {
    assert!(
        (actual.0 - expected.0).abs() <= slack && (actual.1 - expected.1).abs() <= slack,
        "{what} sits at {actual:?}, expected {expected:?} to within {slack}"
    );
}

/// The dot travels a track inset by its own size, so at either end of the
/// range its edge meets the pad's and at the middle it is centred; the
/// guides cross at the middle; and the pad tells assistive technology where
/// the dot is.
#[test]
fn xy_pad_positions() {
    let mut harness = tree_harness(480, 180);
    let tree = harness
        .view_to_tree(scenes::xy_pad_positions())
        .expect("layout");
    let colors = theme().colors().clone();
    for (key, norm, value) in [
        ("pad-min", 0.0, "x 0.00, y 0.00"),
        ("pad-center", 0.5, "x 0.50, y 0.50"),
        ("pad-max", 1.0, "x 1.00, y 1.00"),
    ] {
        let pad = keyed(&tree, key);
        let p = bounds(&tree, pad);
        assert_eq!(
            style(&tree, pad).background,
            colors.background,
            "{key}'s fill"
        );
        assert_border(&tree, pad, 1.0, colors.border, key);
        let a11y = tree.get_a11y(pad).expect("accessible");
        assert_eq!(a11y.value.as_deref(), Some(value), "{key} reports the dot");

        let [across, down, dot] = children(&tree, pad)[..] else {
            panic!("{key} holds two guides and a dot");
        };
        let d = bounds(&tree, dot);
        assert_eq!(style(&tree, dot).background, colors.primary, "{key}'s dot");
        let [bt, br, bb, bl] = tree.get_computed_border(pad).unwrap_or([0.0; 4]);
        let inner_x = p.x + bl;
        let inner_y = p.y + bt;
        let inner_w = p.width - bl - br;
        let inner_h = p.height - bt - bb;
        let travel = inner_w - d.width;
        // Layout rounds the dot's offset to a whole pixel.
        assert_at(
            (d.x, d.y),
            (inner_x + norm * travel, inner_y + norm * travel),
            0.5,
            &format!("{key}'s dot"),
        );
        let (h, v) = (bounds(&tree, across), bounds(&tree, down));
        assert_eq!(
            (h.x, h.width),
            (inner_x, inner_w),
            "{key}'s horizontal guide spans its padding box"
        );
        assert_eq!(
            (v.y, v.height),
            (inner_y, inner_h),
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
// Badges
// =============================================================================

/// Each badge variant tints its pill with its own meaning's colour (the
/// default with a neutral fill), labels it legibly on that tint as the page
/// shows it, and every pill shares the theme's height and full rounding, a
/// medium gap apart.
#[test]
fn badge_variants() {
    let mut harness = tree_harness(500, 120);
    let tree = harness
        .view_to_tree(scenes::badge_variants())
        .expect("layout");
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
        let id = text_view(&tree, label);
        let fill = style(&tree, id).background;
        match meaning {
            Some(meaning) => {
                assert_eq!(
                    fill.with_alpha(meaning.alpha()),
                    meaning,
                    "{label} tints with its meaning"
                );
                assert!(fill.alpha() < 1.0, "{label}'s tint is translucent");
            }
            None => assert_eq!(fill.alpha(), 1.0, "the default badge is filled"),
        }
        let text = srgb(text_color(&tree, label));
        let ratio = contrast(text, over(fill, page()));
        assert!(ratio >= 4.5, "{label} reads at {ratio:.2}:1 on its tint");
        let b = bounds(&tree, id);
        assert_eq!(b.height, height, "{label}'s height");
        assert_eq!(
            style(&tree, id).corner_radii_px(),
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
    let mut harness = tree_harness(500, 80);
    let tree = harness
        .view_to_tree(scenes::breadcrumb_basic())
        .expect("layout");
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
    assert_eq!(trail(&tree, "Home"), expected);

    let row = parent(&tree, text_view(&tree, "Home"));
    let parts = children(&tree, row);
    let first = bounds(&tree, parts[0]);
    let gap = theme().breadcrumb().gap;
    for pair in parts.windows(2) {
        let (a, b) = (bounds(&tree, pair[0]), bounds(&tree, pair[1]));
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
    let mut harness = tree_harness(500, 80);
    let tree = harness
        .view_to_tree(scenes::breadcrumb_truncated())
        .expect("layout");
    let colors = theme().colors().clone();
    let segments: Vec<(String, Color, Option<Role>)> = trail(&tree, "Root")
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
    let ellipsis = text_view(&tree, "\u{2026}");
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

/// The texts `tree` draws, left to right.
fn texts_left_to_right(tree: &ViewTree) -> Vec<String> {
    let mut runs = tree.generate_positioned_text(None);
    runs.sort_by(|a, b| a.x.total_cmp(&b.x));
    runs.into_iter().map(|run| run.text).collect()
}

/// Shortcut labels read as the platform writes them, the modifiers in its
/// order (⇧⌘Z on macOS, Ctrl+Shift+Z elsewhere), in a row a large gap
/// apart. The thread-local override is cleared before the test ends.
#[test]
fn shortcut_labels() {
    let mut harness = tree_harness(400, 80);
    lumina::platform::set_mac_keyboard_conventions(Some(true));
    let tree = harness
        .view_to_tree(scenes::shortcut_labels())
        .expect("layout");
    lumina::platform::set_mac_keyboard_conventions(Some(false));
    let elsewhere = harness
        .view_to_tree(scenes::shortcut_labels())
        .expect("layout");
    lumina::platform::set_mac_keyboard_conventions(None);

    assert_eq!(texts_left_to_right(&tree), ["⌘S", "⇧⌘Z", "⌥⌘T", "F5"]);
    assert_eq!(
        texts_left_to_right(&elsewhere),
        ["Ctrl+S", "Ctrl+Shift+Z", "Ctrl+Alt+T", "F5"]
    );
    let gap = tree.design_tokens().space(Space::Lg);
    let labels = ["⌘S", "⇧⌘Z", "⌥⌘T", "F5"].map(|text| bounds(&tree, text_view(&tree, text)));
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
    let mut harness = tree_harness(500, 400);
    lumina::platform::set_mac_keyboard_conventions(Some(true));
    let tree = harness
        .view_to_tree(scenes::shortcut_overlay_panel())
        .expect("layout");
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

    let theme = theme();
    let (colors, shortcut) = (theme.colors(), theme.shortcut());
    let panel = labelled(&tree, Role::Dialog, "Keyboard Shortcuts");
    assert_eq!(
        style(&tree, panel).background,
        colors.surface_elevated,
        "the panel's fill"
    );
    assert_border(&tree, panel, 1.0, colors.border, "the panel");
    let parts = children(&tree, panel);
    assert_eq!(
        text_color(&tree, "Keyboard Shortcuts"),
        colors.text,
        "the title"
    );
    assert_eq!(
        parts.len(),
        1 + expected.len(),
        "a title and a row per shortcut"
    );

    let p = bounds(&tree, panel);
    let panel_border_r = tree.get_computed_border(panel).unwrap_or([0.0; 4])[1];
    let inner_right = p.x + p.width - panel_border_r - shortcut.overlay_padding;
    let keys_color = shortcut.text_color.unwrap_or(colors.text_secondary);
    let runs = tree.generate_positioned_text(None);
    let mut previous_y = bounds(&tree, parts[0]).y;
    for (row, (action, keys)) in parts[1..].iter().zip(&expected) {
        let [label, combo] = children(&tree, *row)[..] else {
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
        let c = bounds(&tree, combo);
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
        let y = bounds(&tree, *row).y;
        assert!(y > previous_y, "{action}'s row sits below the one before");
        previous_y = y;
    }
}

/// RL-2: Invalid `TextInput` under `AdwaitaTheme` (`Filled` variant with default
/// `border_width: 0.0`) enforces a `>= 1.5px` error border for both
/// `ValidationResult::Error` and `.invalid(true)`, and honors `.width`/`.min_width`.
#[test]
fn adwaita_invalid_text_input_shows_error_border_and_explicit_width_applies() {
    use lumina_ui::theme::{AdwaitaTheme, Theme, ThemeContext};
    use lumina_ui::widgets::validation::ValidationResult;

    let adwaita = std::rc::Rc::new(AdwaitaTheme::new());
    assert_eq!(adwaita.text_input().border_width, 0.0);

    let err_state = TextFieldState::new("bad");
    let invalid_state = TextFieldState::new("bad2");
    let sized_state = TextFieldState::new("wide");

    let ui = lumina_ui::theme::with_theme(adwaita.clone(), || {
        lumina_ui::layout::vstack([
            text_input(&err_state)
                .key("adw-err")
                .validation(ValidationResult::Error("Required".into()))
                .build(),
            text_input(&invalid_state)
                .key("adw-inv")
                .invalid(true)
                .build(),
            text_input(&sized_state)
                .key("adw-sized")
                .min_width(140.0)
                .width(180.0)
                .build(),
        ])
        .build()
    });

    let mut harness = tree_harness(400, 260);
    let tree = harness.view_to_tree(ui).expect("layout");
    let err_color = adwaita.colors().error;

    for key in ["adw-err", "adw-inv"] {
        let id = keyed(&tree, key);
        let widths = style(&tree, id).border_widths();
        assert!(
            widths.iter().all(|&w| w >= 1.5),
            "{key} in Adwaita must show >= 1.5px error border, got {widths:?}"
        );
        assert_border(&tree, id, widths[0], err_color, key);
    }

    let sized = bounds(&tree, keyed(&tree, "adw-sized"));
    assert!(
        (sized.width - 180.0).abs() <= 0.5,
        "explicit .width(180.0) must apply, got {}",
        sized.width
    );
    let _ = ThemeContext::current_theme();
}

/// RL-4: `ColorSwatch` and `ColorPicker` translucent checkerboards clip strictly
/// to `width × height` with `Overflow::Hidden` and `Shape::RoundedRect`.
#[test]
fn color_swatch_and_picker_checkerboard_clamp_to_bounds() {
    use lumina::{Overflow, Shape};
    use lumina_ui::widgets::{ColorSwatchState, Hsv, color_picker, color_swatch};

    let swatch_state = ColorSwatchState::new(Color::srgba(0.2, 0.5, 0.9, 0.4));
    let hsv_sig = lumina::Signal::new(Hsv::new(210.0, 0.7, 0.9).with_alpha(0.4));

    let view = lumina_ui::layout::vstack([
        color_swatch(&swatch_state)
            .key("rl4-swatch")
            .size(17.0)
            .build(),
        color_picker(&hsv_sig)
            .key("rl4-picker")
            .swatch_size(17.0)
            .build(),
    ])
    .build();

    let mut harness = tree_harness(320, 420);
    let tree = harness.view_to_tree(view).expect("layout");

    let swatch_id = keyed(&tree, "rl4-swatch");
    let sb = bounds(&tree, swatch_id);
    let ss = style(&tree, swatch_id);
    assert_eq!(ss.overflow, Overflow::Hidden);
    assert_eq!(ss.clip_shape_ref(), Some(&Shape::RoundedRect));

    // No descendant checkerboard cell may extend past the swatch's outer bounds.
    let mut queue = children(&tree, swatch_id);
    while let Some(id) = queue.pop() {
        let b = bounds(&tree, id);
        assert!(
            b.x >= sb.x - 0.5
                && b.y >= sb.y - 0.5
                && b.x + b.width <= sb.x + sb.width + 0.5
                && b.y + b.height <= sb.y + sb.height + 0.5,
            "checkerboard child {b:?} overhangs swatch {sb:?}"
        );
        queue.extend(children(&tree, id));
    }
}

/// RL-6: Disabled stepper chevrons in `NumberInput` maintain legible contrast
/// against the field background in both Obsidian Dark and Frosted Light.
#[test]
fn number_input_disabled_chevrons_have_legible_contrast() {
    use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme, with_theme};
    use lumina_ui::widgets::{NumberInputState, number_input};

    for (name, theme_rc) in [
        (
            "Obsidian",
            std::rc::Rc::new(ObsidianTheme::new()) as std::rc::Rc<dyn Theme>,
        ),
        (
            "Frosted",
            std::rc::Rc::new(FrostedTheme::new()) as std::rc::Rc<dyn Theme>,
        ),
    ] {
        let field_bg = theme_rc
            .text_input()
            .background
            .unwrap_or(theme_rc.colors().background);
        let disabled_fill = theme_rc.colors().disabled;

        // Value pinned at max=10.0 so increment chevron is disabled while decrement is enabled.
        let num = NumberInputState::new(10.0);
        let view = with_theme(theme_rc.clone(), || {
            number_input(&num)
                .key("ni-disabled-chev")
                .range(0.0, 10.0)
                .step(1.0)
                .build()
        });

        let mut harness = tree_harness(240, 100);
        let tree = harness.view_to_tree(view).expect("layout");
        let inc_btn = labelled(&tree, Role::Button, "Increase");
        let inc_icon = children(&tree, inc_btn)[0];
        let chevron_color = style(&tree, inc_icon).background;

        assert_ne!(
            chevron_color, disabled_fill,
            "{name} disabled chevron must not reuse background token colors.disabled"
        );
        let ratio = contrast(srgb(chevron_color), srgb(field_bg));
        assert!(
            ratio >= 2.2,
            "{name} disabled chevron contrast {ratio:.2}:1 is too faint against {field_bg:?}"
        );
    }
}

/// RL-8: `SegmentedControl` shrink-wraps its track inside `AlignItems::Stretch`
/// `vstack` parents unless `.full_width(true)` is set.
#[test]
fn segmented_control_shrink_wraps_unless_full_width() {
    use lumina_ui::widgets::segmented_control_static;

    let view = lumina_ui::layout::vstack([
        segmented_control_static(&["Day", "Week"], Some(0))
            .key("seg-compact")
            .build(),
        segmented_control_static(&["Day", "Week"], Some(0))
            .key("seg-full")
            .full_width(true)
            .build(),
    ])
    .build()
    .with_style(|s| s.width(420.0));

    let mut harness = tree_harness(420, 200);
    let tree = harness.view_to_tree(view).expect("layout");

    let compact_b = bounds(&tree, keyed(&tree, "seg-compact"));
    let full_b = bounds(&tree, keyed(&tree, "seg-full"));
    assert!(
        compact_b.width < 300.0,
        "non-full-width segmented control must shrink-wrap, got {}",
        compact_b.width
    );
    assert!(
        (full_b.width - 420.0).abs() <= 1.0,
        "full-width segmented control must span container, got {}",
        full_b.width
    );
}

/// Regression: `color_swatch`'s popover picker must keep a usable width even
/// when `show_alpha(false)` or `show_hex(false)` leaves little bottom-row text.
#[test]
fn color_swatch_popover_keeps_usable_picker_width() {
    use lumina::{Role, Style, View};
    use lumina_ui::widgets::{ColorSwatchState, color_swatch};

    for (show_alpha, show_hex) in [(false, true), (false, false), (true, true)] {
        let state = ColorSwatchState::new(Color::hex(0x38C6D4));
        state.open.set(true);
        let view = View::new()
            .style(
                Style::new()
                    .width_percent(100.0)
                    .height_percent(100.0)
                    .padding(Space::Px(24.0)),
            )
            .child(
                color_swatch(&state)
                    .show_alpha(show_alpha)
                    .show_hex(show_hex)
                    .label("Accent")
                    .build(),
            );

        let mut harness = tree_harness(480, 480);
        let tree = harness.view_to_tree(view).expect("layout");
        let layer = tree
            .overlays()
            .next()
            .expect("open color_swatch must mount popover overlay");
        let overlay = &layer.tree;

        let sv_id = overlay
            .view_node_pairs()
            .map(|(id, _)| *id)
            .find(|&id| {
                overlay.get_a11y(id).is_some_and(|a| {
                    a.role == Role::Slider
                        && a.label
                            .as_deref()
                            .is_some_and(|l| l.starts_with("Saturation:"))
                })
            })
            .expect("SV slider in popover");
        let sv_b = bounds(overlay, sv_id);
        assert!(
            sv_b.width >= 180.0,
            "color_swatch popover SV area collapsed (show_alpha={show_alpha}, show_hex={show_hex}): {sv_b:?}"
        );
    }
}
