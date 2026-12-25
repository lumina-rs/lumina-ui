//! CPU-only tree, token, surface, gloss, and high-contrast contract tests for
//! themes: high contrast (light & dark), Aqua, Vista, and Breeze.

use lumina::layout::{PositionedText, ViewTree};
use lumina::{Color, ColorScheme, Radius, Role, Shadow, TextOverflow, View, ViewId};
use lumina_ui::theme::{
    ButtonSurface, Gloss, HighContrastTheme, Space, breeze_palette as breeze,
    high_contrast_palette as hc,
};

use crate::common::inspect::{
    assert_border, assert_no_border, assert_same_color, assert_style_border, bounds, children,
    effective_style, keyed, labelled, page, parent, style, text_color, text_view, theme,
};
use crate::common::scenes::Face;
use crate::common::{TreeTestHarness, scenes, tree_harness};

/// The drawn control of the checkbox, toggle or radio button labelled
/// `label`: the box, track or circle that leads its row.
fn control_of(tree: &ViewTree, label: &str) -> ViewId {
    children(tree, parent(tree, text_view(tree, label)))[0]
}

/// The view with role `role` that holds `id`, or `id` itself.
fn ancestor_with_role(tree: &ViewTree, id: ViewId, role: Role) -> ViewId {
    let mut at = id;
    while tree.get_a11y(at).map(|a| a.role) != Some(role) {
        at = parent(tree, at);
    }
    at
}

/// The one view `tree` gives `role`.
#[track_caller]
fn with_role(tree: &ViewTree, role: Role) -> ViewId {
    let found = all_with_role(tree, role);
    assert_eq!(found.len(), 1, "exactly one view is a {role:?}");
    found[0]
}

/// Every view `tree` gives `role`, in the order it draws them.
fn all_with_role(tree: &ViewTree, role: Role) -> Vec<ViewId> {
    let mut found = Vec::new();
    tree.for_each_view(|view| {
        if view.a11y().role == role {
            found.push(view.id());
        }
    });
    found
}

// =============================================================================
// High contrast
// =============================================================================

const HC_WIDTH: u32 = 500;
const HC_HEIGHT: u32 = 250;
/// For the scenes of three rows.
const HC_TALL: u32 = 300;
const MENU_WIDTH: u32 = 300;
const MENU_HEIGHT: u32 = 350;

/// The colours high contrast may paint in `scheme`: that scheme's palette.
fn hc_colors(scheme: ColorScheme) -> Vec<Color> {
    match scheme {
        ColorScheme::Light => vec![
            hc::ACCENT,
            hc::ACCENT_HOVER,
            hc::ACCENT_PRESSED,
            hc::ON_FILL,
            hc::SUCCESS,
            hc::WARNING,
            hc::ERROR,
            hc::TEXT_PRIMARY,
            hc::TEXT_SECONDARY,
            hc::TEXT_TERTIARY,
            hc::BACKGROUND,
            hc::BORDER,
            hc::SELECTION,
            hc::HOVER_OVERLAY,
            hc::PRESS_OVERLAY,
            hc::DISABLED_BG,
            hc::DISABLED_TEXT,
            hc::TRACK_BG,
            hc::ROW_STRIPE,
        ],
        ColorScheme::Dark => vec![
            hc::DARK_ACCENT,
            hc::DARK_ACCENT_HOVER,
            hc::DARK_ACCENT_PRESSED,
            hc::DARK_ON_FILL,
            hc::DARK_SUCCESS,
            hc::DARK_WARNING,
            hc::DARK_ERROR,
            hc::DARK_TEXT_PRIMARY,
            hc::DARK_TEXT_SECONDARY,
            hc::DARK_TEXT_TERTIARY,
            hc::DARK_BACKGROUND,
            hc::DARK_BORDER,
            hc::DARK_SELECTION,
            hc::DARK_HOVER_OVERLAY,
            hc::DARK_PRESS_OVERLAY,
            hc::DARK_DISABLED_BG,
            hc::DARK_DISABLED_TEXT,
            hc::DARK_TRACK_BG,
            hc::DARK_ROW_STRIPE,
        ],
    }
}

/// High contrast's contract, over everything the scene draws: no shadow,
/// gradient, glass or blur; every border at least 2 px and every ring at
/// least 3; every fill, border, ring and text in one of the palette's
/// colours, opaque. Text is read as the runner's selection state leaves it,
/// which is what shows a checked box's mark.
#[track_caller]
fn assert_high_contrast(harness: &mut TreeTestHarness, tree: &ViewTree, scheme: ColorScheme) {
    let allowed = hc_colors(scheme);
    let paints = |c: Color| c.alpha() > 0.0;
    let in_palette = |c: Color| c.alpha() == 1.0 && allowed.contains(&c);
    let mut broken = Vec::new();
    tree.for_each_view(|view| {
        let id = view.id();
        let s = style(tree, id);
        let mut fault = |what: String| broken.push(format!("{id:?} {what}"));
        if s.box_shadows().iter().any(|shadow| paints(shadow.color)) {
            fault(format!("casts a shadow: {:?}", s.box_shadows()));
        }
        if s.gradient_enabled_val()
            || s.inline_gradient_ref().is_some()
            || s.border_gradient_def().is_some()
        {
            fault("paints a gradient".into());
        }
        if s.inline_material.is_some() || s.backdrop || s.backdrop_blur > 0.0 {
            fault("is glass or blurs".into());
        }
        if !s.filter_chain().is_empty() {
            fault(format!("filters: {:?}", s.filter_chain()));
        }
        if paints(s.background) && !in_palette(s.background) {
            fault(format!("fills {:?}", s.background));
        }
        for (width, color) in s.border_edges().into_iter().flatten() {
            if width > 0.0 && paints(color) && (width < 2.0 || !in_palette(color)) {
                fault(format!("draws a {width} px border in {color:?}"));
            }
        }
        if s.outline_width_val() > 0.0
            && (s.outline_width_val() < 3.0 || !in_palette(s.outline_color_val()))
        {
            fault(format!(
                "draws a {} px ring in {:?}",
                s.outline_width_val(),
                s.outline_color_val()
            ));
        }
    });
    let state = harness.interaction_state_mut();
    for run in tree.generate_positioned_text(Some(&*state)) {
        let color = Color::from_linear_array(run.color);
        if paints(color) && !in_palette(color) {
            broken.push(format!(
                "{:?} sets {:?} in {color:?}",
                run.view_id, run.text
            ));
        }
    }
    assert!(
        broken.is_empty(),
        "high contrast's contract:\n{}",
        broken.join("\n")
    );
}

/// A checked box fills with the accent; an unchecked one is white in a 2 px
/// black rim. A switch's track takes the accent on and the disabled grey
/// off, each in a 2 px rim of its own. The selected radio's ring and dot are
/// the accent, the others' rings black.
#[test]
fn hc_form_controls() {
    let mut harness = tree_harness(HC_WIDTH, HC_TALL);
    let tree = harness
        .view_to_tree(scenes::hc_form_controls(&HighContrastTheme::new()))
        .expect("layout");
    assert_high_contrast(&mut harness, &tree, ColorScheme::Light);
    let theme = theme();
    let (cb, toggle, radio) = (theme.checkbox(), theme.toggle(), theme.radio());

    let checked = control_of(&tree, "Checked");
    assert_eq!(
        effective_style(&tree, harness.interaction_state_mut(), checked).background,
        hc::ACCENT,
        "the checked box"
    );
    let unchecked = control_of(&tree, "Unchecked");
    assert_eq!(
        effective_style(&tree, harness.interaction_state_mut(), unchecked).background,
        Color::WHITE,
        "the unchecked box"
    );
    assert_style_border(
        &effective_style(&tree, harness.interaction_state_mut(), unchecked),
        2.0,
        hc::BORDER,
        "the unchecked box",
    );
    assert_eq!(cb.border_width, 2.0);

    for (label, fill, rim) in [
        ("On", hc::ACCENT, hc::ACCENT),
        ("Off", hc::TRACK_BG, hc::BORDER),
    ] {
        let track = control_of(&tree, label);
        let settled = effective_style(&tree, harness.interaction_state_mut(), track);
        assert_eq!(settled.background, fill, "{label}'s track");
        assert_style_border(&settled, toggle.track_border_width, rim, label);
    }
    assert_eq!(toggle.track_border_width, 2.0);

    for (label, selected) in [("Option A", false), ("Option B", true), ("Option C", false)] {
        let circle = children(&tree, labelled(&tree, label))[0];
        let rim = if selected { hc::ACCENT } else { hc::BORDER };
        assert_style_border(
            &effective_style(&tree, harness.interaction_state_mut(), circle),
            radio.border_width,
            rim,
            label,
        );
        let dots = children(&tree, circle);
        assert_eq!(
            dots.len(),
            1,
            "{label}'s dot stays mounted for spring animation"
        );
        let dot_bg = effective_style(&tree, harness.interaction_state_mut(), dots[0]).background;
        if selected {
            assert_eq!(dot_bg, hc::ACCENT, "{label}'s dot");
        } else {
            assert_eq!(
                dot_bg.alpha(),
                0.0,
                "{label}'s unselected dot is transparent"
            );
        }
    }
}

/// The dark high-contrast theme keeps the contract across all 7 HC scenes on a
/// black page, with each role where the light theme has it: a primary's or a
/// danger's label is black on its light fill, a secondary's rim is 2 px of the
/// accent, and a field is black inside a 2 px white border.
#[test]
fn hc_dark_palette_contract() {
    type Scene = fn(&HighContrastTheme) -> View;
    let check = |name: &str, (width, height): (u32, u32), scene: Scene| {
        let mut harness = tree_harness(width, height);
        let tree = harness
            .view_to_tree(scene(&HighContrastTheme::dark()))
            .expect("layout");
        assert_high_contrast(&mut harness, &tree, ColorScheme::Dark);
        assert_eq!(page(), hc::DARK_BACKGROUND, "{name} is on a black page");
        tree
    };

    let buttons = check("hc_dark_buttons", (HC_WIDTH, HC_HEIGHT), scenes::hc_buttons);
    let primary = text_view(&buttons, "Primary");
    assert_eq!(style(&buttons, primary).background, hc::DARK_ACCENT);
    assert_eq!(text_color(&buttons, "Primary"), hc::DARK_ON_FILL);
    let secondary = text_view(&buttons, "Secondary");
    assert_border(&buttons, secondary, 2.0, hc::DARK_ACCENT, "Secondary");
    assert_eq!(text_color(&buttons, "Secondary"), hc::DARK_ACCENT);
    assert_eq!(text_color(&buttons, "Ghost"), hc::DARK_TEXT_PRIMARY);
    assert_eq!(
        style(&buttons, text_view(&buttons, "Danger")).background,
        hc::DARK_ERROR
    );
    assert_eq!(text_color(&buttons, "Danger"), hc::DARK_ON_FILL);
    assert_eq!(text_color(&buttons, "Disabled"), hc::DARK_DISABLED_TEXT);

    let inputs = check("hc_dark_inputs", (HC_WIDTH, HC_HEIGHT), scenes::hc_inputs);
    let field = keyed(&inputs, "field");
    assert_eq!(style(&inputs, field).background, hc::DARK_BACKGROUND);
    assert_border(&inputs, field, 2.0, hc::DARK_BORDER, "the field");
    assert_eq!(text_color(&inputs, "Hello, world!"), hc::DARK_TEXT_PRIMARY);

    check(
        "hc_dark_form_controls",
        (HC_WIDTH, HC_TALL),
        scenes::hc_form_controls,
    );
    check(
        "hc_dark_tabs_progress",
        (HC_WIDTH, HC_TALL),
        scenes::hc_tabs_progress,
    );
    check("hc_dark_panel", (HC_WIDTH, HC_HEIGHT), scenes::hc_panel);
    check("hc_dark_menu", (MENU_WIDTH, MENU_HEIGHT), scenes::hc_menu);
    let dialog = check("hc_dark_dialog", (HC_WIDTH, HC_TALL), scenes::hc_dialog);
    assert_eq!(text_color(&dialog, "Delete"), hc::DARK_ON_FILL);
}

// =============================================================================
// Surfaced buttons: Aqua's gel and Vista's Aero faces
// =============================================================================

/// The four static faces of a row of buttons, left to right.
const ROW: [Face; 4] = [Face::Rest, Face::Hovered, Face::Pressed, Face::Focused];

/// The text runs reading `text`, top to bottom and then left to right.
fn runs_reading(tree: &ViewTree, text: &str) -> Vec<PositionedText> {
    let mut runs: Vec<PositionedText> = tree
        .generate_positioned_text(None)
        .into_iter()
        .filter(|run| run.text == text)
        .collect();
    runs.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    runs
}

/// `color` moved `amount` of the way to white (positive) or black, in
/// linear light, as a live hover or press's brightness moves a fill.
fn brightened(color: Color, amount: f32) -> Color {
    if amount == 0.0 {
        return color;
    }
    let target = if amount > 0.0 { 1.0 } else { 0.0 };
    let t = amount.abs();
    Color::linear(
        color.linear_r() + (target - color.linear_r()) * t,
        color.linear_g() + (target - color.linear_g()) * t,
        color.linear_b() + (target - color.linear_b()) * t,
        color.alpha(),
    )
}

/// The gradient `id`'s face paints, as `(colour, position)` stops.
fn face_stops(tree: &ViewTree, id: ViewId) -> Vec<(Color, f32)> {
    style(tree, id)
        .inline_gradient_ref()
        .map(|gradient| {
            gradient
                .stops
                .iter()
                .map(|stop| (stop.color, stop.position))
                .collect()
        })
        .unwrap_or_default()
}

/// The shadows in `stack` that paint something.
fn painting(stack: &[Shadow]) -> Vec<Shadow> {
    stack
        .iter()
        .filter(|s| s.color.alpha() > 0.0)
        .copied()
        .collect()
}

/// The highlight layers `id` holds: its children hidden from assistive
/// technology.
fn highlights(tree: &ViewTree, id: ViewId) -> Vec<ViewId> {
    children(tree, id)
        .into_iter()
        .filter(|&child| tree.get_a11y(child).is_some_and(|a| a.hidden))
        .collect()
}

/// The face and shadows `surface` gives a button in `face`. Hover and press
/// take the stops and shadows the theme restates for them and move the fill
/// by their brightness; focus adds the halo.
fn surface_face(surface: &ButtonSurface, face: Face) -> (Vec<(Color, f32)>, Vec<Shadow>) {
    let (fill, brightness, shadows) = match face {
        Face::Hovered => (
            surface.hover_fill.as_ref(),
            surface.hover_brightness,
            surface.hover_shadows.as_ref(),
        ),
        Face::Pressed => (
            surface.pressed_fill.as_ref(),
            surface.pressed_brightness,
            surface.pressed_shadows.as_ref(),
        ),
        Face::Rest | Face::Focused => (None, 0.0, None),
    };
    let fill = fill
        .unwrap_or(&surface.fill)
        .iter()
        .map(|&(color, at)| (brightened(color, brightness), at))
        .collect();
    let mut shadows = painting(shadows.unwrap_or(&surface.shadows));
    if face == Face::Focused {
        shadows.extend(surface.focus_shadow);
    }
    (fill, shadows)
}

/// The button drawing `run` wears `surface` in `face`, its label in `text`:
/// its face's stops and the shadows it paints, one highlight layer per
/// highlight inside it, its label's ink, and no ring where the halo is the
/// focus.
#[track_caller]
fn assert_surfaced(
    tree: &ViewTree,
    run: &PositionedText,
    surface: &ButtonSurface,
    face: Face,
    text: Color,
    what: &str,
) {
    let id = run.view_id;
    let (fill, shadows) = surface_face(surface, face);
    assert_eq!(face_stops(tree, id), fill, "{what}'s face");
    assert_eq!(
        painting(style(tree, id).box_shadows()),
        shadows,
        "{what}'s shadows"
    );
    if surface.focus_shadow.is_some() {
        assert_eq!(
            style(tree, id).outline_width_val(),
            0.0,
            "{what} draws no ring"
        );
    }
    let b = bounds(tree, id);
    let layers = highlights(tree, id);
    assert_eq!(
        layers.len(),
        surface.highlights.len(),
        "{what}'s highlights"
    );
    for layer in layers {
        let h = bounds(tree, layer);
        assert!(
            h.x >= b.x
                && h.y >= b.y
                && h.x + h.width <= b.x + b.width
                && h.y + h.height <= b.y + b.height,
            "{what}'s highlight {h:?} lies inside it {b:?}"
        );
    }
    assert_eq!(Color::from_linear_array(run.color), text, "{what}'s label");
    if let Some(ink) = surface.label {
        assert_eq!(run.letter_spacing, ink.letter_spacing, "{what}'s tracking");
        assert_eq!(
            run.shadow.is_some(),
            ink.shadow.is_some(),
            "{what}'s label shadow"
        );
        assert_eq!(
            run.outline.is_some(),
            ink.outline.is_some(),
            "{what}'s label outline"
        );
    }
}

/// A button with no surface: a flat `fill`, no face, nothing cast and no
/// highlight layers.
#[track_caller]
fn assert_faceless(tree: &ViewTree, label: &str, fill: Color, text: Color) {
    let id = text_view(tree, label);
    let s = style(tree, id);
    assert_eq!(s.background, fill, "{label}'s fill");
    assert!(s.inline_gradient_ref().is_none(), "{label} has no face");
    assert!(
        painting(s.box_shadows()).is_empty(),
        "{label} casts nothing"
    );
    assert!(highlights(tree, id).is_empty(), "{label} has no highlights");
    assert_eq!(text_color(tree, label), text, "{label}'s label");
}

// =============================================================================
// Aqua
// =============================================================================

/// The blue gel and the silver gel each reach their buttons in every static
/// face: the fill's stops, brightened for hover and press, the shadow stack
/// with the halo added for focus, both highlight layers inside the capsule
/// and the label's ink. Disabled and ghost buttons take no gel; danger takes
/// its own.
#[test]
fn aqua_buttons() {
    let mut harness = tree_harness(600, 240);
    let tree = harness
        .view_to_tree(scenes::aqua_buttons())
        .expect("layout");
    let theme = theme();
    let (colors, button) = (theme.colors(), theme.button());
    let named = |token: Option<Color>| token.expect("Aqua names it");
    let primary = button.primary_surface.as_ref().expect("the blue gel");
    let secondary = button.secondary_surface.as_ref().expect("the silver gel");
    let danger = button.danger_surface.as_ref().expect("the red gel");

    let saves = runs_reading(&tree, "Save");
    assert_eq!(saves.len(), 8);
    for (i, run) in saves.iter().enumerate() {
        let face = ROW[i % 4];
        let (surface, text, variant) = if i < 4 {
            (primary, named(button.primary_text), "primary")
        } else {
            (secondary, named(button.secondary_text), "secondary")
        };
        assert_surfaced(
            &tree,
            run,
            surface,
            face,
            text,
            &format!("the {face:?} {variant}"),
        );
    }
    assert_faceless(
        &tree,
        "Off",
        named(button.disabled_background),
        named(button.disabled_text),
    );
    assert_faceless(&tree, "Ghost", Color::TRANSPARENT, colors.text);
    let delete = &runs_reading(&tree, "Delete")[0];
    let on_danger = Color::from_linear_array(delete.color);
    assert_surfaced(
        &tree,
        delete,
        danger,
        Face::Rest,
        on_danger,
        "the danger button",
    );
}

/// A truncating gel button hugs its label where the row has room, and in
/// the narrow row shrinks to what Cancel leaves it, its label cut short
/// inside its padding and its highlights tracking the narrower capsule.
#[test]
fn aqua_button_truncated() {
    let mut harness = tree_harness(400, 180);
    let tree = harness
        .view_to_tree(scenes::aqua_button_truncated())
        .expect("layout");
    let theme = theme();
    let button = theme.button();
    let gel = button.primary_surface.as_ref().expect("the blue gel");
    let gap = tree.design_tokens().space(Space::Lg);
    let saves = runs_reading(&tree, "Save changes");
    let cancels = runs_reading(&tree, "Cancel");
    let [wide, narrow] = [0, 1].map(|row| bounds(&tree, saves[row].view_id));
    assert_eq!(bounds(&tree, parent(&tree, saves[0].view_id)).width, 320.0);
    assert_eq!(bounds(&tree, parent(&tree, saves[1].view_id)).width, 236.0);

    let cancel = bounds(&tree, cancels[1].view_id);
    assert_eq!(
        narrow.width,
        236.0 - cancel.width - gap,
        "the narrow row's button takes what Cancel leaves"
    );
    assert!(
        narrow.width < wide.width,
        "it shrank from {wide:?} to {narrow:?}"
    );
    assert!(
        saves[1].width < saves[0].width,
        "its label is cut short: {} of {}",
        saves[1].width,
        saves[0].width
    );
    assert_eq!(
        saves[1].overflow,
        TextOverflow::Ellipsis,
        "with an ellipsis"
    );
    let padding = button.padding_horizontal * theme.density().scale;
    let right_limit = narrow.x + narrow.width - padding;
    if let Some(clip) = saves[1].clip_bounds {
        assert!(
            clip[0] + clip[2] <= right_limit,
            "the label clip ends inside the button's padding: clip={clip:?} limit={right_limit}"
        );
    }
    // `breaking_width` adds 0.5 px of shaping slack so an exact-fit line does
    // not wrap by rounding; native letter-spacing shaping puts that width
    // directly in `PositionedText::width` while `clip_bounds` stays exact.
    assert!(
        saves[1].x + saves[1].width <= right_limit + 0.5,
        "the label ends inside the button's padding (+0.5px shaping slack): save=({}, w={}) narrow=({}, w={}) padding={}",
        saves[1].x,
        saves[1].width,
        narrow.x,
        narrow.width,
        padding,
    );
    for (run, b) in saves.iter().zip([wide, narrow]) {
        let text = button.primary_text.expect("Aqua names it");
        assert_surfaced(&tree, run, gel, Face::Rest, text, "the truncating button");
        for (layer, highlight) in highlights(&tree, run.view_id)
            .into_iter()
            .zip(&gel.highlights)
        {
            let h = bounds(&tree, layer);
            assert!(
                (h.width - (b.width - 2.0 * highlight.inset_x)).abs() <= 1.0,
                "the highlight {h:?} spans the capsule {b:?} less its inset"
            );
        }
    }
}

// =============================================================================
// Vista
// =============================================================================

/// The face `gloss` paints on `id`: its stops and its shadow stack.
#[track_caller]
fn assert_style_gloss(resolved: &lumina::Style, gloss: Option<&Gloss>, what: &str) {
    let gloss = gloss.unwrap_or_else(|| panic!("the theme gives {what} a gloss"));
    let stops: Vec<(Color, f32)> = resolved
        .inline_gradient_ref()
        .map(|g| g.stops.iter().map(|s| (s.color, s.position)).collect())
        .unwrap_or_default();
    assert_eq!(stops.len(), gloss.fill.len(), "{what}'s stop count");
    for ((got_c, got_p), (exp_c, exp_p)) in stops.iter().zip(gloss.fill.iter()) {
        assert_same_color(*got_c, *exp_c, &format!("{what}'s face stop"));
        assert!((got_p - exp_p).abs() < 1e-5, "{what}'s face stop position");
    }
    assert_eq!(
        resolved.box_shadows().len(),
        gloss.shadows.len(),
        "{what}'s shadow count"
    );
    for (got, exp) in resolved.box_shadows().iter().zip(gloss.shadows.iter()) {
        assert_eq!(got.offset, exp.offset, "{what}'s shadow offset");
        assert!((got.blur - exp.blur).abs() < 1e-5, "{what}'s shadow blur");
        assert!(
            (got.spread - exp.spread).abs() < 1e-5,
            "{what}'s shadow spread"
        );
        assert_eq!(got.inset, exp.inset, "{what}'s shadow inset");
        assert_same_color(got.color, exp.color, &format!("{what}'s shadow color"));
    }
}

fn assert_gloss(tree: &ViewTree, id: ViewId, gloss: Option<&Gloss>, what: &str) {
    assert_style_gloss(style(tree, id), gloss, what);
}

/// The "Save" buttons of `rows` rows (primary, then secondary) wear the
/// theme's surfaces in `faces`, and only the primary glows at rest.
#[track_caller]
fn assert_aero_rows(tree: &ViewTree, faces: &[Face], rows: usize) {
    let theme = theme();
    let button = theme.button();
    let primary = button.primary_surface.as_ref().expect("the default button");
    let secondary = button
        .secondary_surface
        .as_ref()
        .expect("the command button");
    assert!(
        painting(&primary.shadows).len() > painting(&secondary.shadows).len(),
        "the default button glows at rest and its sibling doesn't"
    );
    let saves = runs_reading(tree, "Save");
    assert_eq!(saves.len(), faces.len() * rows);
    for (i, run) in saves.iter().enumerate() {
        let face = faces[i % faces.len()];
        let (surface, text, variant) = if i < faces.len() {
            (primary, button.primary_text, "primary")
        } else {
            (secondary, button.secondary_text, "secondary")
        };
        let text = text.unwrap_or(theme.colors().text);
        assert_surfaced(
            tree,
            run,
            surface,
            face,
            text,
            &format!("the {face:?} {variant}"),
        );
    }
}

/// The Aero surface reaches every command button in every static face:
/// rest, hot, pressed and the focus halo, the default button glowing where
/// its sibling doesn't. Disabled and ghost buttons take no surface, and
/// danger, hot or not, its own.
#[test]
fn vista_buttons() {
    let mut harness = tree_harness(560, 200);
    let tree = harness
        .view_to_tree(scenes::vista_buttons())
        .expect("layout");
    assert_aero_rows(&tree, &ROW, 2);
    let theme = theme();
    let (colors, button) = (theme.colors(), theme.button());
    let named = |token: Option<Color>| token.expect("Vista names it");
    assert_faceless(
        &tree,
        "Off",
        named(button.disabled_background),
        named(button.disabled_text),
    );
    assert_faceless(&tree, "Ghost", Color::TRANSPARENT, colors.text);
    let danger = button.danger_surface.as_ref().expect("Vista's red button");
    for (run, face) in runs_reading(&tree, "Delete")
        .iter()
        .zip([Face::Rest, Face::Hovered])
    {
        let text = Color::from_linear_array(run.color);
        assert_surfaced(
            &tree,
            run,
            danger,
            face,
            text,
            &format!("the {face:?} danger"),
        );
    }
}

/// Every control that takes a gloss in this theme wears it: the sunken
/// field, the checked and unchecked boxes, the radio circles, the raised
/// active tab and the progress bar's trough and fill, the fill at 65% of
/// the trough. The command buttons take their rest surfaces.
#[test]
fn vista_widgets() {
    let mut harness = tree_harness(540, 560);
    let tree = harness
        .view_to_tree(scenes::vista_widgets())
        .expect("layout");
    let theme = theme();
    let button = theme.button();
    for (label, surface, text) in [
        ("OK", &button.primary_surface, button.primary_text),
        ("Cancel", &button.secondary_surface, button.secondary_text),
    ] {
        let surface = surface.as_ref().expect("Aero");
        let text = text.unwrap_or(theme.colors().text);
        assert_surfaced(
            &tree,
            &runs_reading(&tree, label)[0],
            surface,
            Face::Rest,
            text,
            label,
        );
    }

    assert_gloss(
        &tree,
        keyed(&tree, "field"),
        theme.text_input().field_gloss.as_ref(),
        "the field",
    );
    let cb = theme.checkbox();
    assert_style_gloss(
        &effective_style(
            &tree,
            harness.interaction_state_mut(),
            control_of(&tree, "Read-only"),
        ),
        cb.checked_gloss.as_ref(),
        "the checked box",
    );
    assert_style_gloss(
        &effective_style(
            &tree,
            harness.interaction_state_mut(),
            control_of(&tree, "Hidden"),
        ),
        cb.unchecked_gloss.as_ref(),
        "the unchecked box",
    );
    for label in ["Small", "Medium", "Large"] {
        let circle = children(&tree, labelled(&tree, label))[0];
        assert_gloss(&tree, circle, theme.radio().circle_gloss.as_ref(), label);
    }
    let tab = |label| ancestor_with_role(&tree, text_view(&tree, label), Role::Tab);
    assert_gloss(
        &tree,
        tab("General"),
        theme.tabs().active_gloss.as_ref(),
        "the active tab",
    );
    for label in ["Sharing", "Security"] {
        assert_gloss(
            &tree,
            tab(label),
            theme.tabs().inactive_gloss.as_ref(),
            label,
        );
    }

    let progress = theme.progress();
    let track = with_role(&tree, Role::ProgressBar);
    let fill = children(&tree, track)[0];
    assert_gloss(&tree, track, progress.track_gloss.as_ref(), "the trough");
    assert_gloss(&tree, fill, progress.fill_gloss.as_ref(), "the fill");
    let (t, f) = (bounds(&tree, track), bounds(&tree, fill));
    let inner_width = t.width - 2.0 * progress.track_border.0;
    assert!(
        (f.width - 0.65 * inner_width).abs() <= 1.0,
        "the fill {f:?} covers 65% of the trough's inner width {inner_width} ({t:?})"
    );
}

/// Explorer's selection is a gloss inside a rim, inset from the list's edges
/// and rounded; the other rows stay clear.
#[test]
fn vista_list_selection() {
    let mut harness = tree_harness(320, 160);
    let tree = harness
        .view_to_tree(scenes::vista_list_selection())
        .expect("layout");
    let theme = theme();
    let list = theme.list();
    let users = parent(&tree, text_view(&tree, "Users"));
    assert_gloss(
        &tree,
        users,
        list.selected_gloss.as_ref(),
        "the selected row",
    );
    assert_list_selection(&tree, users);
}

/// The selected row spans the list less the theme's highlight inset each
/// side, takes the theme's item radius and selected text, and the other rows
/// paint nothing.
#[track_caller]
fn assert_list_selection(tree: &ViewTree, selected: ViewId) {
    let theme = theme();
    let list = theme.list();
    let sv = lumina_ui::widgets::ScrollbarConfig::from_theme(&*theme);
    let gutter = if theme.scroll_view().auto_hide {
        0.0
    } else {
        sv.width + sv.padding * 2.0
    };
    let (whole, row) = (bounds(tree, keyed(tree, "list")), bounds(tree, selected));
    assert_eq!(
        (row.x, row.width),
        (
            whole.x + list.highlight_inset,
            whole.width - gutter - 2.0 * list.highlight_inset
        ),
        "the selected row's span"
    );
    let corners = style(tree, selected).corner_radius_steps();
    assert!(
        corners.iter().all(|r| *r == Radius::Px(list.item_radius)),
        "the selected row's corners: {corners:?}"
    );
    let selected_text = list.selected_text.unwrap_or(theme.colors().text);
    assert_eq!(
        text_color(tree, "Users"),
        selected_text,
        "the selected label"
    );
    for label in ["Program Files", "Windows"] {
        let id = parent(tree, text_view(tree, label));
        assert_eq!(
            style(tree, id).background,
            Color::TRANSPARENT,
            "{label}'s row"
        );
        assert!(face_stops(tree, id).is_empty(), "{label}'s row has no face");
        assert_eq!(
            text_color(tree, label),
            theme.colors().text,
            "{label}'s label"
        );
    }
}

// =============================================================================
// Breeze
// =============================================================================

/// The sweep in the ambient Breeze mode: the field in the view colour, the
/// accent on the checked box, the switch, the selected radio, the slider,
/// the progress fill and the active tab; and not a gradient anywhere.
#[test]
fn breeze_widgets() {
    let mut harness = tree_harness(460, 420);
    let tree = harness
        .view_to_tree(scenes::breeze_widgets())
        .expect("layout");
    assert_eq!(page(), breeze::LIGHT_BACKGROUND);
    let theme = theme();
    let colors = theme.colors();
    let accent = colors.primary;
    let field = keyed(&tree, "field");
    assert_eq!(
        style(&tree, field).background,
        theme.text_input().background.expect("named")
    );
    assert_same_color(
        effective_style(
            &tree,
            harness.interaction_state_mut(),
            control_of(&tree, "Read-only"),
        )
        .background,
        accent,
        "Read-only checkbox",
    );
    assert_same_color(
        effective_style(
            &tree,
            harness.interaction_state_mut(),
            control_of(&tree, "Sync"),
        )
        .background,
        accent,
        "Sync toggle",
    );
    let medium = children(&tree, labelled(&tree, "Medium"))[0];
    assert_same_color(
        effective_style(
            &tree,
            harness.interaction_state_mut(),
            children(&tree, medium)[0],
        )
        .background,
        accent,
        "the dot",
    );
    let slider = children(&tree, keyed(&tree, "slider"));
    assert_eq!(
        style(&tree, children(&tree, slider[1])[0]).background,
        accent
    );
    let progress = with_role(&tree, Role::ProgressBar);
    assert_eq!(
        style(&tree, children(&tree, progress)[0]).background,
        accent
    );
    assert_eq!(
        text_color(&tree, "General"),
        theme.tabs().active_text.expect("named")
    );
    for label in ["Read-only", "Hidden", "Sync", "Small"] {
        assert_eq!(text_color(&tree, label), colors.text, "{label}'s label");
    }
    let mut faces = Vec::new();
    tree.for_each_view(|view| {
        let s = style(&tree, view.id());
        if s.inline_gradient_ref().is_some() || s.gradient_enabled_val() {
            faces.push(view.id());
        }
    });
    assert!(
        faces.is_empty(),
        "Breeze paints no gradient, but {faces:?} do"
    );
}

/// Breeze's selection is the solid accent, full-bleed and square, with no
/// rim or gloss; the other rows stay clear.
#[test]
fn breeze_list_selection() {
    let mut harness = tree_harness(320, 160);
    let tree = harness
        .view_to_tree(scenes::breeze_list_selection())
        .expect("layout");
    let theme = theme();
    let list = theme.list();
    let users = parent(&tree, text_view(&tree, "Users"));
    let s = style(&tree, users);
    assert_eq!(
        Some(s.background),
        list.selected_background,
        "the selected row"
    );
    assert!(
        face_stops(&tree, users).is_empty() && s.box_shadows().is_empty(),
        "no gloss"
    );
    assert_no_border(&tree, users, "the selected row");
    assert_eq!(
        (list.highlight_inset, list.item_radius),
        (0.0, 0.0),
        "full-bleed, square"
    );
    assert_list_selection(&tree, users);
}

#[test]
fn secondary_button_has_tonal_fill_and_expected_border_across_core_themes() {
    use lumina_ui::theme::{DefaultTheme, FrostedTheme, ObsidianTheme, Theme};
    use lumina_ui::widgets::{ButtonVariant, button};

    for (name, t) in [
        ("Default", &DefaultTheme::new() as &dyn Theme),
        ("Obsidian", &ObsidianTheme::new() as &dyn Theme),
        ("Frosted", &FrostedTheme::new() as &dyn Theme),
    ] {
        let bt = t.button();
        let bg = bt
            .secondary_background
            .expect("core theme sets secondary_background");
        assert!(
            bg.alpha() > 0.0,
            "{name} secondary_background must be non-transparent, got {bg:?}"
        );
        if name == "Frosted" {
            assert!(
                bt.secondary_border.is_none(),
                "Frosted keeps secondary_border: None so ButtonThemeColors falls back to accent border"
            );
        } else {
            let (bw, bc) = bt
                .secondary_border
                .expect("Default and Obsidian set explicit secondary_border");
            assert!(bw >= 1.0, "{name} secondary_border width must be >= 1.0");
            assert!(bc.alpha() > 0.0, "{name} secondary_border must be visible");
        }

        let mut harness = tree_harness(200, 80);
        let view = lumina_ui::theme::with_theme(
            match name {
                "Default" => std::rc::Rc::new(DefaultTheme::new()),
                "Obsidian" => std::rc::Rc::new(ObsidianTheme::new()),
                _ => std::rc::Rc::new(FrostedTheme::new()),
            },
            || {
                button("Secondary")
                    .key("sec-btn")
                    .variant(ButtonVariant::Secondary)
                    .build()
            },
        );
        let tree = harness.view_to_tree(view).expect("layout");
        let btn_id = keyed(&tree, "sec-btn");
        assert_eq!(style(&tree, btn_id).background, bg, "{name} button bg");
        let (expected_bw, expected_bc) = bt
            .secondary_border
            .unwrap_or((bt.border_width, t.colors().primary));
        assert_border(&tree, btn_id, expected_bw, expected_bc, name);
    }
}
