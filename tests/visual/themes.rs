//! Themes: high contrast, Aqua, Vista and Breeze, each over the widgets
//! whose look it restates.
//!
//! A theme is its tokens and the platform choices that go with them: gel,
//! gloss or flat faces, rims, rings. What these scenes were rendered for is
//! that those reach the widgets, and the tree states exactly which fill,
//! border, gradient and shadow each part takes, so that is where they are
//! checked. Pixels are read only where the frame alone can tell: a page that
//! must fill it, a border's rows, a focus band, a pinstripe's period.

use lumina::layout::ViewTree;
use lumina::{Color, Role, ViewId};
use lumina_ui::theme::high_contrast_palette as hc;

use crate::controls::{assert_focus_ring, assert_tabs, control_of};
use crate::golden::inspect::{
    assert_border, assert_no_border, assert_reads, bounds, children, keyed, labelled, page, parent,
    srgb, style, text_color, text_view, theme,
};
use crate::golden::{Rendered, WidgetTestHarness, harness, scenes};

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

/// The frame's four corners are the page, exactly: the scene fills it.
#[track_caller]
fn assert_page_fills(scene: &Rendered) {
    let (width, height) = scene.size();
    for (x, y) in [
        (0, 0),
        (width - 1, 0),
        (0, height - 1),
        (width - 1, height - 1),
    ] {
        assert_reads(scene.pixel(x, y), srgb(page()), 0.5, "the page at a corner");
    }
}

/// The rows `id`'s top edge draws, `width` of them in `color`, read at its
/// middle, where the edge is straight; the row above it is `outside`.
#[track_caller]
fn assert_top_rows(scene: &Rendered, id: ViewId, width: f32, color: Color, outside: Color) {
    let b = bounds(&scene.tree, id);
    assert_eq!(b.y.fract(), 0.0, "the edge sits on a whole pixel: {b:?}");
    let x = (b.x + b.width / 2.0) as u32;
    for row in 0..width as u32 {
        assert_reads(
            scene.pixel(x, b.y as u32 + row),
            srgb(color),
            0.5,
            "the top edge",
        );
    }
    assert_reads(
        scene.pixel(x, b.y as u32 - 1),
        srgb(outside),
        0.5,
        "above the edge",
    );
}

// =============================================================================
// High contrast
// =============================================================================

const HC_WIDTH: u32 = 500;
const HC_HEIGHT: u32 = 250;

/// The colours high contrast may paint: its palette and its row stripe.
fn hc_colors() -> Vec<Color> {
    vec![
        hc::ACCENT,
        hc::ACCENT_HOVER,
        hc::ACCENT_PRESSED,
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
        theme().colors().row_stripe,
    ]
}

/// High contrast's contract, over everything the scene draws: no shadow,
/// gradient, glass or blur; every border at least 2 px and every ring at
/// least 3; every fill, border, ring and text in one of the palette's
/// colours, opaque. Text is read as the runner's selection state leaves it,
/// which is what shows a checked box's mark. The scene fills the frame with
/// the page.
#[track_caller]
fn assert_high_contrast(harness: &mut WidgetTestHarness, scene: &Rendered) {
    let tree = &scene.tree;
    let allowed = hc_colors();
    let paints = |c: Color| c.a > 0.0;
    let in_palette = |c: Color| c.a == 1.0 && allowed.contains(&c);
    let mut broken = Vec::new();
    tree.for_each_view(|view| {
        let id = view.id();
        let s = style(tree, id);
        let mut fault = |what: String| broken.push(format!("{id:?} {what}"));
        if s.box_shadows.iter().any(|shadow| paints(shadow.color)) {
            fault(format!("casts a shadow: {:?}", s.box_shadows));
        }
        if s.gradient_enabled || s.inline_gradient.is_some() || s.border_gradient.is_some() {
            fault("paints a gradient".into());
        }
        if s.inline_material.is_some() || s.backdrop || s.backdrop_blur > 0.0 {
            fault("is glass or blurs".into());
        }
        if !s.filter.is_empty() {
            fault(format!("filters: {:?}", s.filter));
        }
        if paints(s.background) && !in_palette(s.background) {
            fault(format!("fills {:?}", s.background));
        }
        for (width, color) in [s.border_top, s.border_right, s.border_bottom, s.border_left]
            .into_iter()
            .flatten()
        {
            if width > 0.0 && paints(color) && (width < 2.0 || !in_palette(color)) {
                fault(format!("draws a {width} px border in {color:?}"));
            }
        }
        if s.outline_width > 0.0 && (s.outline_width < 3.0 || !in_palette(s.outline_color)) {
            fault(format!(
                "draws a {} px ring in {:?}",
                s.outline_width, s.outline_color
            ));
        }
    });
    let state = harness.context_mut().interaction_state_mut();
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
    assert_page_fills(scene);
}

/// Each variant takes the theme's fill, rim and label: the secondary's rim
/// is 2 px of accent, and the frame draws both its rows in it.
#[test]
fn hc_buttons() {
    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let scene = harness
        .render("hc_buttons", scenes::hc_buttons())
        .expect("render");
    assert_high_contrast(&mut harness, &scene);
    let tree = &scene.tree;
    let theme = theme();
    let (colors, button) = (theme.colors(), theme.button());
    let named = |token: Option<Color>| token.expect("high contrast names it");
    let accent = named(button.primary_background);
    let rim = (button.border_width, accent);
    let expected = [
        ("Primary", accent, None, named(button.primary_text)),
        (
            "Secondary",
            Color::TRANSPARENT,
            Some(rim),
            named(button.secondary_text),
        ),
        ("Ghost", Color::TRANSPARENT, None, colors.text),
        ("Danger", colors.error, None, named(button.primary_text)),
        (
            "Disabled",
            named(button.disabled_background),
            None,
            named(button.disabled_text),
        ),
    ];
    for (label, fill, border, text) in expected {
        let id = text_view(tree, label);
        assert_eq!(style(tree, id).background, fill, "{label}'s fill");
        match border {
            Some((width, color)) => assert_border(tree, id, width, color, label),
            None => assert_no_border(tree, id, label),
        }
        assert_eq!(text_color(tree, label), text, "{label}'s label");
    }
    assert_eq!(button.border_width, 2.0, "the rim is 2 px");
    assert_top_rows(&scene, text_view(tree, "Secondary"), 2.0, accent, page());
}

/// High contrast shows its ring whether or not focus came from the
/// keyboard, 3 px of accent, and keyboard focus draws the static ring.
#[test]
fn hc_focus_ring() {
    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let ring = hc::FOCUS_RING;
    assert_focus_ring(
        &mut harness,
        "hc_focus_ring",
        "Focused",
        scenes::hc_button(true),
        scenes::hc_button(false),
        ring,
    );
    assert_eq!(theme().focus_ring().width, 3.0);
    assert!(!theme().focus_ring().keyboard_only);
}

/// A checked box fills with the accent; an unchecked one is white in a 2 px
/// black rim. A switch's track takes the accent on and the disabled grey
/// off, each in a 2 px rim of its own. The selected radio's ring and dot are
/// the accent, the others' rings black.
#[test]
fn hc_form_controls() {
    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let scene = harness
        .render("hc_form_controls", scenes::hc_form_controls())
        .expect("render");
    assert_high_contrast(&mut harness, &scene);
    let tree = &scene.tree;
    let theme = theme();
    let (cb, toggle, radio) = (theme.checkbox(), theme.toggle(), theme.radio());

    let checked = control_of(tree, "Checked");
    assert_eq!(
        style(tree, checked).background,
        hc::ACCENT,
        "the checked box"
    );
    let unchecked = control_of(tree, "Unchecked");
    assert_eq!(
        style(tree, unchecked).background,
        Color::WHITE,
        "the unchecked box"
    );
    assert_border(tree, unchecked, 2.0, hc::BORDER, "the unchecked box");
    assert_eq!(cb.border_width, 2.0);

    for (label, fill, rim) in [
        ("On", hc::ACCENT, hc::ACCENT),
        ("Off", hc::DISABLED_BG, hc::BORDER),
    ] {
        let track = control_of(tree, label);
        assert_eq!(style(tree, track).background, fill, "{label}'s track");
        assert_border(tree, track, toggle.track_border_width, rim, label);
    }
    assert_eq!(toggle.track_border_width, 2.0);

    for (label, selected) in [("Option A", false), ("Option B", true), ("Option C", false)] {
        let circle = children(tree, labelled(tree, label))[0];
        let rim = if selected { hc::ACCENT } else { hc::BORDER };
        assert_border(tree, circle, radio.border_width, rim, label);
        let dots = children(tree, circle);
        assert_eq!(dots.len(), usize::from(selected), "{label}'s dot");
        if selected {
            assert_eq!(style(tree, dots[0]).background, hc::ACCENT, "{label}'s dot");
        }
    }
}

/// The field is white inside a 2 px black border, both rows of which the
/// frame draws black. The slider fills 60% of its grey track with the
/// accent, under a white thumb in a 2 px black rim.
#[test]
fn hc_inputs() {
    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let scene = harness
        .render("hc_inputs", scenes::hc_inputs())
        .expect("render");
    assert_high_contrast(&mut harness, &scene);
    let tree = &scene.tree;

    let field = keyed(tree, "field");
    assert_eq!(style(tree, field).background, Color::WHITE, "the field");
    assert_border(tree, field, 2.0, hc::BORDER, "the field");
    assert_top_rows(&scene, field, 2.0, hc::BORDER, page());

    let slider = keyed(tree, "slider");
    let parts = children(tree, slider);
    let track = children(tree, parts[0])[0];
    let fill = children(tree, parts[1])[0];
    assert_eq!(style(tree, track).background, hc::DISABLED_BG, "the track");
    assert_eq!(style(tree, fill).background, hc::ACCENT, "the fill");
    let (track, fill) = (bounds(tree, track), bounds(tree, fill));
    assert!(
        (fill.width - 0.6 * track.width).abs() <= 1.0,
        "the fill {fill:?} covers 60% of the track {track:?}"
    );
    let thumb = keyed(tree, "slider__thumb");
    assert_eq!(style(tree, thumb).background, Color::WHITE, "the thumb");
    assert_border(tree, thumb, 2.0, hc::BORDER, "the thumb");
}

/// The tab bar keeps every tab rule of the ambient theme, here a 2 px black
/// rule under an accent indicator. Progress fills 65% of its grey track with
/// the accent, and the spinner's arc is the accent.
#[test]
fn hc_tabs_progress() {
    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let scene = harness
        .render("hc_tabs_progress", scenes::hc_tabs_progress())
        .expect("render");
    assert_high_contrast(&mut harness, &scene);
    let tree = &scene.tree;
    assert_tabs(&scene, &["General", "Appearance", "Advanced"], 0);
    assert_eq!(theme().tabs().border_bottom, Some((2.0, hc::BORDER)));

    let bars = all_with_role(tree, Role::ProgressBar);
    let track = *bars
        .iter()
        .find(|&&id| tree.get_a11y(id).and_then(|a| a.label.clone()).is_none())
        .expect("the progress bar is the unnamed one");
    assert_eq!(style(tree, track).background, hc::DISABLED_BG, "the track");
    let fill = children(tree, track)[0];
    assert_eq!(style(tree, fill).background, hc::ACCENT, "the fill");
    let (t, f) = (bounds(tree, track), bounds(tree, fill));
    assert!(
        (f.width - 0.65 * t.width).abs() <= 1.0,
        "the fill {f:?} covers 65% of the track {t:?}"
    );

    let spinner = *bars
        .iter()
        .find(|&&id| id != track)
        .expect("the spinner announces itself as progress");
    let arc = children(tree, spinner)[0];
    assert_eq!(style(tree, arc).background, hc::ACCENT, "the spinner's arc");
}

/// The panel is white inside a 2 px black border and casts nothing: the page
/// resumes the row above its edge.
#[test]
fn hc_panel() {
    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let scene = harness
        .render("hc_panel", scenes::hc_panel())
        .expect("render");
    assert_high_contrast(&mut harness, &scene);
    let tree = &scene.tree;
    let panel = parent(tree, text_view(tree, "High Contrast Panel"));
    assert_eq!(style(tree, panel).background, Color::WHITE, "the panel");
    assert_border(tree, panel, 2.0, hc::BORDER, "the panel");
    assert_top_rows(&scene, panel, 2.0, hc::BORDER, page());
}

/// The menu is white inside a 2 px black border with a black separator,
/// and the page resumes right past its border on every side.
#[test]
fn hc_menu() {
    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let scene = harness
        .render("hc_menu", scenes::hc_menu())
        .expect("render");
    assert_high_contrast(&mut harness, &scene);
    let tree = &scene.tree;
    let menu = with_role(tree, Role::Menu);
    assert_border(tree, menu, 2.0, hc::BORDER, "the menu");
    assert_top_rows(&scene, menu, 2.0, hc::BORDER, page());
    let separator = children(tree, menu)
        .into_iter()
        .find_map(|id| {
            let line = children(tree, id).first().copied()?;
            (tree.get_a11y(id).is_some_and(|a| a.hidden)
                && style(tree, line).background == hc::BORDER)
                .then_some(line)
        })
        .expect("the menu draws a black separator");
    assert!(bounds(tree, separator).height >= 1.0, "the separator shows");
    assert_clear_around(&scene, menu);
}

/// The dialog is white inside a 2 px black border and casts nothing; its
/// confirm is the danger fill and its cancel a ghost.
#[test]
fn hc_dialog() {
    let mut harness = harness(HC_WIDTH, 300);
    let scene = harness
        .render("hc_dialog", scenes::hc_dialog())
        .expect("render");
    assert_high_contrast(&mut harness, &scene);
    let tree = &scene.tree;
    let theme = theme();
    let dialog = with_role(tree, Role::Dialog);
    assert_eq!(style(tree, dialog).background, Color::WHITE, "the dialog");
    assert_border(tree, dialog, 2.0, hc::BORDER, "the dialog");
    assert_eq!(style(tree, text_view(tree, "Delete")).background, hc::ERROR);
    let cancel = text_view(tree, "Cancel");
    assert_eq!(style(tree, cancel).background, Color::TRANSPARENT);
    assert_no_border(tree, cancel, "Cancel");
    assert_eq!(text_color(tree, "Cancel"), theme.colors().text);
    assert_clear_around(&scene, dialog);
}

/// The page shows the pixel past `id`'s box on every side, at its middle:
/// nothing it casts reaches out of it.
#[track_caller]
fn assert_clear_around(scene: &Rendered, id: ViewId) {
    let b = bounds(&scene.tree, id);
    let (mid_x, mid_y) = ((b.x + b.width / 2.0) as u32, (b.y + b.height / 2.0) as u32);
    let (left, top) = (b.x as u32, b.y as u32);
    let (right, bottom) = ((b.x + b.width) as u32, (b.y + b.height) as u32);
    for (x, y, side) in [
        (mid_x, top - 1, "above"),
        (mid_x, bottom, "below"),
        (left - 1, mid_y, "left of"),
        (right, mid_y, "right of"),
    ] {
        assert_reads(scene.pixel(x, y), srgb(page()), 0.5, &format!("{side} it"));
    }
}
