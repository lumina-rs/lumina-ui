//! Themes: high contrast, Aqua, Vista and Breeze, each over the widgets
//! whose look it restates.
//!
//! A theme is its tokens and the platform choices that go with them: gel,
//! gloss or flat faces, rims, rings. What these scenes were rendered for is
//! that those reach the widgets, and the tree states exactly which fill,
//! border, gradient and shadow each part takes, so that is where they are
//! checked. Pixels are read only where the frame alone can tell: a page that
//! must fill it, a border's rows, a focus band, a pinstripe's period.

use lumina::layout::{PositionedText, ViewTree};
use lumina::testing::{Fuzz, compare_renders};
use lumina::{
    Color, ColorScheme, PointerEvent, PointerEventKind, Radius, Role, Shadow, TextOverflow, View,
    ViewId,
};
use lumina_ui::theme::{
    AquaTheme, BreezeTheme, ButtonSurface, Gloss, HighContrastTheme, Space, Theme, VistaTheme,
    aqua_palette as aqua, breeze_palette as breeze, high_contrast_palette as hc,
    vista_palette as vista,
};
use lumina_ui::widgets::ButtonVariant;

use crate::common::inspect::{
    assert_border, assert_no_border, assert_reads, bounds, children, keyed, labelled, over, page,
    parent, srgb, style, text_color, text_view, theme,
};
use crate::common::scenes::Face;
use crate::common::{Rendered, WidgetTestHarness, harness, scenes};
use crate::controls::{
    ancestor_with_role, assert_focus_ring, assert_ring_band, assert_tabs, control_of,
};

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
            hc::DARK_ROW_STRIPE,
        ],
    }
}

/// High contrast's contract, over everything the scene draws: no shadow,
/// gradient, glass or blur; every border at least 2 px and every ring at
/// least 3; every fill, border, ring and text in one of the palette's
/// colours, opaque. Text is read as the runner's selection state leaves it,
/// which is what shows a checked box's mark. The scene fills the frame with
/// the page.
#[track_caller]
fn assert_high_contrast(harness: &mut WidgetTestHarness, scene: &Rendered, scheme: ColorScheme) {
    let tree = &scene.tree;
    let allowed = hc_colors(scheme);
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
        .render("hc_buttons", scenes::hc_buttons(&HighContrastTheme::new()))
        .expect("render");
    assert_high_contrast(&mut harness, &scene, ColorScheme::Light);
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
    let hc_theme = HighContrastTheme::new();
    let lone = |face| scenes::lone_button(&hc_theme, ButtonVariant::Primary, face);
    assert_focus_ring(
        &mut harness,
        "hc_focus_ring",
        "Save",
        lone(Face::Focused),
        lone(Face::Rest),
        hc::FOCUS_RING,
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
    let mut harness = harness(HC_WIDTH, HC_TALL);
    let scene = harness
        .render(
            "hc_form_controls",
            scenes::hc_form_controls(&HighContrastTheme::new()),
        )
        .expect("render");
    assert_high_contrast(&mut harness, &scene, ColorScheme::Light);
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
        .render("hc_inputs", scenes::hc_inputs(&HighContrastTheme::new()))
        .expect("render");
    assert_high_contrast(&mut harness, &scene, ColorScheme::Light);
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

/// The pointer anywhere on the slider gives its thumb the hover look, and a
/// press there the pressed look: the black rim turns the accent, and the
/// pressed thumb grows past the hovered one. The thumb takes no pointer
/// events, so it has both from the slider around it.
#[test]
fn hc_slider_thumb_follows_the_slider() {
    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let mut tree = harness
        .view_to_tree(scenes::hc_inputs(&HighContrastTheme::new()))
        .expect("layout");
    let (width, height) = harness.dimensions();
    let slider = bounds(&tree, keyed(&tree, "slider"));
    let thumb = bounds(&tree, keyed(&tree, "slider__thumb"));
    assert_eq!(thumb.width, 22.0, "the idle thumb");
    // The idle rim is the outer 2 px of the thumb's 11 px radius, and the
    // hover and pressed looks grow the thumb about its centre with a rim at
    // least as wide. The pixel 10 to 11 px above the centre is rim in all
    // three. The thumb sits at 60% of the track, a fraction of a pixel, which
    // leaves that pixel a few percent short of whole: 4 levels measured, where
    // the black rim, the accent rim and the white page are over 50 apart.
    const RIM_TOLERANCE: f32 = 8.0;
    let centre = (thumb.x + thumb.width / 2.0, thumb.y + thumb.height / 2.0);
    let rim =
        |pixels: &[u8]| crate::common::pixel(pixels, width, centre.0 as u32, centre.1 as u32 - 11);
    // On the track at 10%, clear of the thumb at 60%.
    let on_track = || {
        PointerEvent::new(
            slider.x + slider.width * 0.1,
            slider.y + slider.height / 2.0,
        )
    };

    let idle = harness.draw(&tree).expect("render");
    assert_reads(rim(&idle), srgb(hc::BORDER), RIM_TOLERANCE, "the idle rim");

    harness.pointer(&mut tree, PointerEventKind::Move, on_track());
    let hovered = harness.draw(&tree).expect("render");
    assert_reads(
        rim(&hovered),
        srgb(hc::ACCENT),
        RIM_TOLERANCE,
        "the hovered rim",
    );
    lumina::testing::capture("hc_slider_hovered", &hovered, width, height).expect("capture");

    harness.pointer(&mut tree, PointerEventKind::Down, on_track());
    let pressed = harness.draw(&tree).expect("render");
    assert_reads(
        rim(&pressed),
        srgb(hc::ACCENT),
        RIM_TOLERANCE,
        "the pressed rim",
    );
    assert_ne!(pressed, hovered, "the pressed thumb is not the hovered one");
    lumina::testing::capture("hc_slider_pressed", &pressed, width, height).expect("capture");
}

/// A focused thumb that grows under the pointer takes its ring with it: the
/// ring is drawn at the thumb's scale, so the page still shows between the
/// two and the band has not drifted outward from the thumb.
#[test]
fn hc_slider_ring_grows_with_the_thumb() {
    use lumina::Signal;
    use lumina_ui::theme::ThemeContext;
    use lumina_ui::widgets::slider;

    let theme = HighContrastTheme::new();
    ThemeContext::set_current(ThemeContext::new(theme.clone(), theme.clone()));
    let focus = theme.focus_ring().clone();
    let (idle, hovered) = {
        let thumb = &theme.slider().thumb;
        let hovered = thumb.hover.as_ref().expect("a hover thumb");
        (thumb.idle.size, hovered.size)
    };
    assert_eq!(
        (idle, hovered, focus.offset, focus.width),
        (22.0, 24.0, 2.0, 3.0),
        "the sizes the pixels below are placed by"
    );

    let mut harness = harness(HC_WIDTH, HC_HEIGHT);
    let mut tree = harness
        .view_to_tree(scenes::center_in_frame(
            slider(&Signal::new(50.0f32))
                .theme(&theme)
                .key("slider")
                .focused(true)
                .build()
                .with_style(|s| s.width(280.0)),
        ))
        .expect("layout");
    let (width, height) = harness.dimensions();
    let slider = bounds(&tree, keyed(&tree, "slider"));
    let thumb = bounds(&tree, keyed(&tree, "slider__thumb"));
    assert!(
        [thumb.x, thumb.y].iter().all(|v| v.fract() == 0.0),
        "the thumb sits on whole pixels: {thumb:?}"
    );
    let on_track = PointerEvent::new(
        slider.x + slider.width * 0.1,
        slider.y + slider.height / 2.0,
    );
    harness.pointer(&mut tree, PointerEventKind::Move, on_track);
    let frame = harness.draw(&tree).expect("render");
    lumina::testing::capture("hc_slider_focused_hovered", &frame, width, height).expect("capture");

    // Up from the thumb's centre, in px: the hovered thumb ends at 12, and
    // at its scale of 24/22 the 2 px offset is a 2.2 px gap and the 3 px band
    // runs from 14.2 to 17.5. The pixel from 13 to 14 is gap and the one from
    // 15 to 16 is band, both whole.
    let centre = (
        (thumb.x + thumb.width / 2.0) as u32,
        (thumb.y + thumb.height / 2.0) as u32,
    );
    let above = |px: u32| crate::common::pixel(&frame, width, centre.0, centre.1 - px - 1);
    let page = crate::common::pixel(&frame, width, 0, 0);
    assert_eq!(above(13), page, "the gap is the page");
    assert_reads(above(15), srgb(focus.color), 0.5, "the band");
}

/// The tab bar keeps every tab rule of the ambient theme, here a 2 px black
/// rule under an accent indicator. Progress fills 65% of its grey track with
/// the accent, and the spinner's arc is the accent.
#[test]
fn hc_tabs_progress() {
    let mut harness = harness(HC_WIDTH, HC_TALL);
    let scene = harness
        .render(
            "hc_tabs_progress",
            scenes::hc_tabs_progress(&HighContrastTheme::new()),
        )
        .expect("render");
    assert_high_contrast(&mut harness, &scene, ColorScheme::Light);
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
        .render("hc_panel", scenes::hc_panel(&HighContrastTheme::new()))
        .expect("render");
    assert_high_contrast(&mut harness, &scene, ColorScheme::Light);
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
    let mut harness = harness(MENU_WIDTH, MENU_HEIGHT);
    let scene = harness
        .render("hc_menu", scenes::hc_menu(&HighContrastTheme::new()))
        .expect("render");
    assert_high_contrast(&mut harness, &scene, ColorScheme::Light);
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
    let mut harness = harness(HC_WIDTH, HC_TALL);
    let scene = harness
        .render("hc_dialog", scenes::hc_dialog(&HighContrastTheme::new()))
        .expect("render");
    assert_high_contrast(&mut harness, &scene, ColorScheme::Light);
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

/// The dark theme keeps the contract in every scene the light one is checked
/// in, on a black page, with each role where the light theme has it: a
/// primary's or a danger's label is black on its light fill, a secondary's
/// rim is 2 px of the accent, and a field is black inside a 2 px white
/// border.
#[test]
fn hc_dark() {
    // A harness installs its own ambient theme, so each scene is built
    // after its harness is.
    type Scene = fn(&HighContrastTheme) -> View;
    let render = |name: &str, (width, height): (u32, u32), scene: Scene| {
        let mut harness = harness(width, height);
        let scene = harness
            .render(name, scene(&HighContrastTheme::dark()))
            .expect("render");
        assert_high_contrast(&mut harness, &scene, ColorScheme::Dark);
        assert_eq!(page(), hc::DARK_BACKGROUND, "{name} is on a black page");
        scene
    };

    let buttons = render("hc_dark_buttons", (HC_WIDTH, HC_HEIGHT), scenes::hc_buttons);
    let tree = &buttons.tree;
    let primary = text_view(tree, "Primary");
    assert_eq!(style(tree, primary).background, hc::DARK_ACCENT);
    assert_eq!(text_color(tree, "Primary"), hc::DARK_ON_FILL);
    let secondary = text_view(tree, "Secondary");
    assert_border(tree, secondary, 2.0, hc::DARK_ACCENT, "Secondary");
    assert_eq!(text_color(tree, "Secondary"), hc::DARK_ACCENT);
    assert_top_rows(&buttons, secondary, 2.0, hc::DARK_ACCENT, page());
    assert_eq!(text_color(tree, "Ghost"), hc::DARK_TEXT_PRIMARY);
    assert_eq!(
        style(tree, text_view(tree, "Danger")).background,
        hc::DARK_ERROR
    );
    assert_eq!(text_color(tree, "Danger"), hc::DARK_ON_FILL);
    assert_eq!(text_color(tree, "Disabled"), hc::DARK_DISABLED_TEXT);

    let inputs = render("hc_dark_inputs", (HC_WIDTH, HC_HEIGHT), scenes::hc_inputs);
    let field = keyed(&inputs.tree, "field");
    assert_eq!(style(&inputs.tree, field).background, hc::DARK_BACKGROUND);
    assert_border(&inputs.tree, field, 2.0, hc::DARK_BORDER, "the field");
    assert_top_rows(&inputs, field, 2.0, hc::DARK_BORDER, page());
    assert_eq!(
        text_color(&inputs.tree, "Hello, world!"),
        hc::DARK_TEXT_PRIMARY
    );

    render(
        "hc_dark_form_controls",
        (HC_WIDTH, HC_TALL),
        scenes::hc_form_controls,
    );
    render(
        "hc_dark_tabs_progress",
        (HC_WIDTH, HC_TALL),
        scenes::hc_tabs_progress,
    );
    render("hc_dark_panel", (HC_WIDTH, HC_HEIGHT), scenes::hc_panel);
    let menu = render("hc_dark_menu", (MENU_WIDTH, MENU_HEIGHT), scenes::hc_menu);
    assert_clear_around(&menu, with_role(&menu.tree, Role::Menu));
    let dialog = render("hc_dark_dialog", (HC_WIDTH, HC_TALL), scenes::hc_dialog);
    assert_clear_around(&dialog, with_role(&dialog.tree, Role::Dialog));
    assert_eq!(text_color(&dialog.tree, "Delete"), hc::DARK_ON_FILL);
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
        color.r + (target - color.r) * t,
        color.g + (target - color.g) * t,
        color.b + (target - color.b) * t,
        color.a,
    )
}

/// The gradient `id`'s face paints, as `(colour, position)` stops.
fn face_stops(tree: &ViewTree, id: ViewId) -> Vec<(Color, f32)> {
    style(tree, id)
        .inline_gradient
        .as_ref()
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
    stack.iter().filter(|s| s.color.a > 0.0).copied().collect()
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
        painting(&style(tree, id).box_shadows),
        shadows,
        "{what}'s shadows"
    );
    if surface.focus_shadow.is_some() {
        assert_eq!(style(tree, id).outline_width, 0.0, "{what} draws no ring");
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
    assert!(s.inline_gradient.is_none(), "{label} has no face");
    assert!(painting(&s.box_shadows).is_empty(), "{label} casts nothing");
    assert!(highlights(tree, id).is_empty(), "{label} has no highlights");
    assert_eq!(text_color(tree, label), text, "{label}'s label");
}

/// Each static face of a lone `variant` button draws what the live pointer
/// or keyboard does to one at rest: a pointer over it, one held down on it,
/// and keyboard focus. Each face gets a harness of its own, so no
/// interaction state carries from one to the next.
fn assert_faces_are_live<T: Theme + Clone + 'static>(
    name: &str,
    theme: &T,
    variant: ButtonVariant,
) {
    let (width, height) = (300, 120);
    for face in [Face::Hovered, Face::Pressed, Face::Focused] {
        let mut harness = harness(width, height);
        let shown = harness
            .view_to_tree(scenes::lone_button(theme, variant, face))
            .expect("layout");
        let shown = harness.draw(&shown).expect("render");
        let mut harness = crate::common::harness(width, height);
        let mut live = harness
            .view_to_tree(scenes::lone_button(theme, variant, Face::Rest))
            .expect("layout");
        let b = bounds(&live, text_view(&live, "Save"));
        let at = PointerEvent::new(b.x + b.width / 2.0, b.y + b.height / 2.0);
        match face {
            Face::Focused => harness.press_tab(&mut live),
            Face::Hovered => harness.pointer(&mut live, PointerEventKind::Move, at),
            Face::Pressed => {
                harness.pointer(&mut live, PointerEventKind::Move, at);
                let held = PointerEvent {
                    buttons_down: 1,
                    ..at
                };
                harness.pointer(&mut live, PointerEventKind::Down, held);
            }
            Face::Rest => unreachable!(),
        }
        let live = harness.draw(&live).expect("render");
        compare_renders(
            &format!("{name}_{variant:?}_{face:?}"),
            &live,
            &shown,
            width,
            height,
            Fuzz::EXACT,
        )
        .unwrap_or_else(|e| {
            panic!("a live {face:?} {variant:?} button draws its static face: {e}")
        });
    }
}

// =============================================================================
// Aqua
// =============================================================================

/// The blue gel and the silver gel each reach their buttons in every static
/// face: the fill's stops, brightened for hover and press, the shadow stack
/// with the halo added for focus, both highlight layers inside the capsule
/// and the label's ink. Disabled and ghost buttons take no gel; danger takes
/// its own. All of it on the window grey, which fills the frame.
#[test]
fn aqua_buttons() {
    let mut harness = harness(600, 240);
    let scene = harness
        .render("aqua_buttons", scenes::aqua_buttons())
        .expect("render");
    assert_page_fills(&scene);
    let tree = &scene.tree;
    let theme = theme();
    let (colors, button) = (theme.colors(), theme.button());
    let named = |token: Option<Color>| token.expect("Aqua names it");
    let primary = button.primary_surface.as_ref().expect("the blue gel");
    let secondary = button.secondary_surface.as_ref().expect("the silver gel");
    let danger = button.danger_surface.as_ref().expect("the red gel");

    let saves = runs_reading(tree, "Save");
    assert_eq!(saves.len(), 8);
    for (i, run) in saves.iter().enumerate() {
        let face = ROW[i % 4];
        let (surface, text, variant) = if i < 4 {
            (primary, named(button.primary_text), "primary")
        } else {
            (secondary, named(button.secondary_text), "secondary")
        };
        assert_surfaced(
            tree,
            run,
            surface,
            face,
            text,
            &format!("the {face:?} {variant}"),
        );
    }
    assert_faceless(
        tree,
        "Off",
        named(button.disabled_background),
        named(button.disabled_text),
    );
    assert_faceless(tree, "Ghost", Color::TRANSPARENT, colors.text);
    let delete = &runs_reading(tree, "Delete")[0];
    let on_danger = Color::from_linear_array(delete.color);
    assert_surfaced(
        tree,
        delete,
        danger,
        Face::Rest,
        on_danger,
        "the danger button",
    );
}

/// Graphite's primary gel is its own, not the blue one, in every face.
#[test]
fn aqua_graphite_buttons() {
    let mut harness = harness(440, 120);
    let scene = harness
        .render("aqua_graphite_buttons", scenes::aqua_graphite_buttons())
        .expect("render");
    assert_page_fills(&scene);
    let tree = &scene.tree;
    let theme = theme();
    let button = theme.button();
    let gel = button.primary_surface.as_ref().expect("the graphite gel");
    let blue = AquaTheme::new()
        .button()
        .primary_surface
        .clone()
        .expect("the blue gel");
    assert_ne!(gel.fill, blue.fill, "graphite has a gel of its own");
    let text = button.primary_text.expect("Aqua names it");
    let faces = [Face::Rest, Face::Pressed, Face::Focused];
    for (run, face) in runs_reading(tree, "Save").iter().zip(faces) {
        assert_surfaced(
            tree,
            run,
            gel,
            face,
            text,
            &format!("the {face:?} graphite"),
        );
    }
}

/// Hovering, pressing and focusing a gel button live draws the static
/// faces.
#[test]
fn aqua_faces_are_live() {
    let aqua = AquaTheme::new();
    for variant in [ButtonVariant::Primary, ButtonVariant::Secondary] {
        assert_faces_are_live("aqua", &aqua, variant);
    }
}

/// A truncating gel button hugs its label where the row has room, and in
/// the narrow row shrinks to what Cancel leaves it, its label cut short
/// inside its padding and its highlights tracking the narrower capsule.
#[test]
fn aqua_button_truncated() {
    let mut harness = harness(400, 180);
    let scene = harness
        .render("aqua_button_truncated", scenes::aqua_button_truncated())
        .expect("render");
    assert_page_fills(&scene);
    let tree = &scene.tree;
    let theme = theme();
    let button = theme.button();
    let gel = button.primary_surface.as_ref().expect("the blue gel");
    let gap = tree.design_tokens().space(Space::Lg);
    let saves = runs_reading(tree, "Save changes");
    let cancels = runs_reading(tree, "Cancel");
    let [wide, narrow] = [0, 1].map(|row| bounds(tree, saves[row].view_id));
    assert_eq!(bounds(tree, parent(tree, saves[0].view_id)).width, 320.0);
    assert_eq!(bounds(tree, parent(tree, saves[1].view_id)).width, 236.0);

    let cancel = bounds(tree, cancels[1].view_id);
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
    assert!(
        saves[1].x + saves[1].width <= narrow.x + narrow.width - padding,
        "the label ends inside the button's padding"
    );
    for (run, b) in saves.iter().zip([wide, narrow]) {
        let text = button.primary_text.expect("Aqua names it");
        assert_surfaced(tree, run, gel, Face::Rest, text, "the truncating button");
        for (layer, highlight) in highlights(tree, run.view_id)
            .into_iter()
            .zip(&gel.highlights)
        {
            let h = bounds(tree, layer);
            assert!(
                (h.width - (b.width - 2.0 * highlight.inset_x)).abs() <= 1.0,
                "the highlight {h:?} spans the capsule {b:?} less its inset"
            );
        }
    }
}

/// The accent reaches every flat widget beside the gel: the checked box, the
/// switch's track, the slider's and progress bar's fills and the active
/// tab; the field is white. The page is a pinstripe of 4 px window-grey and
/// white bands, whole for the frame's full height.
#[test]
fn aqua_widgets() {
    let mut harness = harness(480, 420);
    let scene = harness
        .render("aqua_widgets", scenes::aqua_widgets())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let (colors, button) = (theme.colors(), theme.button());
    let accent = colors.primary;
    assert_eq!(accent, aqua::AQUA);

    let text = |token: Option<Color>| token.expect("Aqua names it");
    let save = &runs_reading(tree, "Save")[0];
    let gel = button.primary_surface.as_ref().expect("the blue gel");
    assert_surfaced(
        tree,
        save,
        gel,
        Face::Rest,
        text(button.primary_text),
        "Save",
    );
    let cancel = &runs_reading(tree, "Cancel")[0];
    let silver = button.secondary_surface.as_ref().expect("the silver gel");
    assert_surfaced(
        tree,
        cancel,
        silver,
        Face::Rest,
        text(button.secondary_text),
        "Cancel",
    );

    // The tab bar's rule falls on the pinstripe, not the page, so the tabs
    // are read on the tree alone.
    let tabs = theme.tabs();
    assert_eq!(
        text_color(tree, "General"),
        tabs.active_text.expect("named")
    );
    for label in ["Appearance", "Advanced"] {
        assert_eq!(text_color(tree, label), tabs.inactive_text.expect("named"));
    }
    let general = ancestor_with_role(tree, text_view(tree, "General"), Role::Tab);
    let indicator = *children(tree, general)
        .last()
        .expect("the active tab's indicator");
    assert_eq!(style(tree, indicator).background, accent, "the indicator");
    assert_eq!(style(tree, keyed(tree, "field")).background, Color::WHITE);
    assert_eq!(style(tree, control_of(tree, "Checked")).background, accent);
    assert_eq!(style(tree, control_of(tree, "On")).background, accent);
    let slider = children(tree, keyed(tree, "slider"));
    assert_eq!(style(tree, children(tree, slider[1])[0]).background, accent);
    let progress = with_role(tree, Role::ProgressBar);
    assert_eq!(style(tree, children(tree, progress)[0]).background, accent);

    let (_, height) = scene.size();
    for y in 0..height {
        let band = if (y / 4) % 2 == 0 {
            aqua::BACKGROUND
        } else {
            Color::WHITE
        };
        assert_reads(
            scene.pixel(4, y),
            srgb(band),
            0.5,
            &format!("the pinstripe at row {y}"),
        );
    }
}

// =============================================================================
// Vista
// =============================================================================

/// The face `gloss` paints on `id`: its stops and its shadow stack.
#[track_caller]
fn assert_gloss(tree: &ViewTree, id: ViewId, gloss: Option<&Gloss>, what: &str) {
    let gloss = gloss.unwrap_or_else(|| panic!("the theme gives {what} a gloss"));
    assert_eq!(face_stops(tree, id), gloss.fill, "{what}'s face");
    assert_eq!(
        style(tree, id).box_shadows,
        gloss.shadows,
        "{what}'s shadows"
    );
}

/// The Aero surface reaches every command button in every static face:
/// rest, hot, pressed and the focus halo, the default button glowing where
/// its sibling doesn't. Disabled and ghost buttons take no surface, and
/// danger, hot or not, its own. On Vista's window body, which fills the
/// frame.
#[test]
fn vista_buttons() {
    let mut harness = harness(560, 200);
    let scene = harness
        .render("vista_buttons", scenes::vista_buttons())
        .expect("render");
    assert_page_fills(&scene);
    assert_aero_rows(&scene.tree, &ROW, 2);
    let tree = &scene.tree;
    let theme = theme();
    let (colors, button) = (theme.colors(), theme.button());
    let named = |token: Option<Color>| token.expect("Vista names it");
    assert_faceless(
        tree,
        "Off",
        named(button.disabled_background),
        named(button.disabled_text),
    );
    assert_faceless(tree, "Ghost", Color::TRANSPARENT, colors.text);
    let danger = button.danger_surface.as_ref().expect("Vista's red button");
    for (run, face) in runs_reading(tree, "Delete")
        .iter()
        .zip([Face::Rest, Face::Hovered])
    {
        let text = Color::from_linear_array(run.color);
        assert_surfaced(
            tree,
            run,
            danger,
            face,
            text,
            &format!("the {face:?} danger"),
        );
    }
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

/// Graphite retints the hot and pressed faces but keeps the window body.
#[test]
fn vista_graphite_buttons() {
    let mut harness = harness(420, 110);
    let scene = harness
        .render("vista_graphite_buttons", scenes::vista_graphite_buttons())
        .expect("render");
    assert_page_fills(&scene);
    assert_aero_rows(&scene.tree, &[Face::Rest, Face::Hovered, Face::Pressed], 1);
    let blue = VistaTheme::new();
    assert_eq!(
        page(),
        blue.colors().background,
        "the window body is Vista's"
    );
    let blue_hot = blue
        .button()
        .primary_surface
        .clone()
        .expect("Aero")
        .hover_shadows;
    let graphite_hot = theme()
        .button()
        .primary_surface
        .clone()
        .expect("Aero")
        .hover_shadows;
    assert_ne!(graphite_hot, blue_hot, "the hot rim is graphite's own");
}

/// Hovering, pressing and focusing an Aero button live draws the static
/// faces.
#[test]
fn vista_faces_are_live() {
    let vista = VistaTheme::new();
    for variant in [ButtonVariant::Primary, ButtonVariant::Secondary] {
        assert_faces_are_live("vista", &vista, variant);
    }
}

/// Every control that takes a gloss in this theme wears it: the sunken
/// field, the checked and unchecked boxes, the radio circles, the raised
/// active tab and the progress bar's trough and fill, the fill at 65% of
/// the trough. The command buttons take their rest surfaces.
#[test]
fn vista_widgets() {
    let mut harness = harness(460, 420);
    let scene = harness
        .render("vista_widgets", scenes::vista_widgets())
        .expect("render");
    assert_page_fills(&scene);
    let tree = &scene.tree;
    let theme = theme();
    let button = theme.button();
    for (label, surface, text) in [
        ("OK", &button.primary_surface, button.primary_text),
        ("Cancel", &button.secondary_surface, button.secondary_text),
    ] {
        let surface = surface.as_ref().expect("Aero");
        let text = text.unwrap_or(theme.colors().text);
        assert_surfaced(
            tree,
            &runs_reading(tree, label)[0],
            surface,
            Face::Rest,
            text,
            label,
        );
    }

    assert_gloss(
        tree,
        keyed(tree, "field"),
        theme.text_input().field_gloss.as_ref(),
        "the field",
    );
    let cb = theme.checkbox();
    assert_gloss(
        tree,
        control_of(tree, "Read-only"),
        cb.checked_gloss.as_ref(),
        "the checked box",
    );
    assert_gloss(
        tree,
        control_of(tree, "Hidden"),
        cb.unchecked_gloss.as_ref(),
        "the unchecked box",
    );
    for label in ["Small", "Medium", "Large"] {
        let circle = children(tree, labelled(tree, label))[0];
        assert_gloss(tree, circle, theme.radio().circle_gloss.as_ref(), label);
    }
    let tab = |label| ancestor_with_role(tree, text_view(tree, label), Role::Tab);
    assert_gloss(
        tree,
        tab("General"),
        theme.tabs().active_gloss.as_ref(),
        "the active tab",
    );
    for label in ["Sharing", "Security"] {
        assert!(face_stops(tree, tab(label)).is_empty(), "{label} lies flat");
    }

    let progress = theme.progress();
    let track = with_role(tree, Role::ProgressBar);
    let fill = children(tree, track)[0];
    assert_gloss(tree, track, progress.track_gloss.as_ref(), "the trough");
    assert_gloss(tree, fill, progress.fill_gloss.as_ref(), "the fill");
    let (t, f) = (bounds(tree, track), bounds(tree, fill));
    assert!(
        (f.width - 0.65 * t.width).abs() <= 1.0,
        "the fill {f:?} covers 65% of the trough {t:?}"
    );
}

/// The window chrome wears `glass_material` and Vista's opaque body sits in
/// it, reaching the frame as itself. Past the pane's shadow the frame is the
/// desktop drawn alone, and under the pane the icons' hard edges soften.
#[test]
fn vista_glass() {
    let (width, height) = (460, 260);
    let mut harness = harness(width, height);
    let scene = harness
        .render("vista_glass", scenes::vista_glass())
        .expect("render");
    let tree = &scene.tree;
    let vista = VistaTheme::new();
    let pane = keyed(tree, "pane");
    let material = style(tree, pane)
        .inline_material
        .as_ref()
        .expect("the pane is glass");
    assert_eq!(
        material.quad(),
        vista.glass_material().quad(),
        "the pane's glass"
    );

    let body = parent(tree, parent(tree, text_view(tree, "Open")));
    assert_eq!(style(tree, body).background, vista::BACKGROUND, "the body");
    let b = bounds(tree, body);
    let (x, y) = ((b.x + b.width - 8.0) as u32, (b.y + b.height / 2.0) as u32);
    assert_reads(
        scene.pixel(x, y),
        srgb(vista::BACKGROUND),
        0.5,
        "the body past its buttons",
    );

    let desktop = harness
        .view_to_tree(scenes::vista_glass_desktop())
        .expect("layout");
    let desktop = harness.draw(&desktop).expect("render");
    let p = bounds(tree, pane);
    // The pane's shadow: 10 px of softness, 2 px down.
    let reach = 24.0;
    let near = |x: u32, y: u32| {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        x > p.x - reach
            && x < p.x + p.width + reach
            && y > p.y - reach
            && y < p.y + p.height + reach
    };
    for y in 0..height {
        for x in 0..width {
            if !near(x, y) {
                assert_eq!(
                    scene.pixel(x, y),
                    crate::common::pixel(&desktop, width, x, y),
                    "({x}, {y}), far from the pane, is the desktop's"
                );
            }
        }
    }

    // The green icon (240, 92, 34 × 34) has its left edge under the pane's
    // title strip, clear of the icon's corners and well right of the title's
    // one word. Drawn alone it steps from the field to the icon in a pixel;
    // through the glass the step spreads.
    let title = bounds(tree, text_view(tree, "Documents"));
    let (edge, row) = (240u32, (title.y + title.height / 2.0) as u32);
    assert!(
        p.x < edge as f32 && (97..121).contains(&row),
        "the edge at ({edge}, {row}) lies under the title strip {title:?}"
    );
    let spread = |pixels: &[u8]| {
        let level = |x: u32| f32::from(crate::common::pixel(pixels, width, x, row)[1]);
        let (low, high) = (level(edge - 12), level(edge + 12));
        (edge - 12..edge + 12)
            .filter(|&x| {
                let t = (level(x) - low) / (high - low);
                (0.1..0.9).contains(&t)
            })
            .count()
    };
    let bare = |x: u32| crate::common::pixel(&desktop, width, x, row)[1];
    assert!(
        bare(edge + 12) - bare(edge - 12) > 64,
        "the field steps up to the icon"
    );
    assert!(
        spread(&desktop) <= 1,
        "the bare icon's edge is a pixel wide"
    );
    assert!(
        spread(&scene.pixels) >= 4,
        "the glass blurs the icon's edge over {} px",
        spread(&scene.pixels)
    );
}

/// Explorer's selection is a gloss inside a rim, inset from the list's edges
/// and rounded; the other rows stay clear.
#[test]
fn vista_list_selection() {
    let mut harness = harness(320, 160);
    let scene = harness
        .render("vista_list_selection", scenes::vista_list_selection())
        .expect("render");
    let surface = theme().colors().surface;
    assert_reads(scene.pixel(0, 0), srgb(surface), 0.5, "the list's surface");
    let tree = &scene.tree;
    let theme = theme();
    let list = theme.list();
    let users = parent(tree, text_view(tree, "Users"));
    assert_gloss(
        tree,
        users,
        list.selected_gloss.as_ref(),
        "the selected row",
    );
    assert_list_selection(tree, users);
}

/// The selected row spans the list less the theme's highlight inset each
/// side, takes the theme's item radius and selected text, and the other rows
/// paint nothing.
#[track_caller]
fn assert_list_selection(tree: &ViewTree, selected: ViewId) {
    let theme = theme();
    let list = theme.list();
    let (whole, row) = (bounds(tree, keyed(tree, "list")), bounds(tree, selected));
    assert_eq!(
        (row.x, row.width),
        (
            whole.x + list.highlight_inset,
            whole.width - 2.0 * list.highlight_inset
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

/// What a flat Breeze button paints in `face`: its fill, rim and label.
fn flat_face(variant: ButtonVariant, face: Face) -> (Color, Option<(f32, Color)>, Color) {
    let theme = theme();
    let b = theme.button();
    let named = |token: Option<Color>| token.expect("Breeze names it");
    let pick = |rest, hovered, pressed| match face {
        Face::Rest | Face::Focused => named(rest),
        Face::Hovered => named(hovered),
        Face::Pressed => named(pressed),
    };
    match variant {
        ButtonVariant::Primary => (
            pick(b.primary_background, b.primary_hover, b.primary_pressed),
            b.primary_border,
            named(b.primary_text),
        ),
        ButtonVariant::Secondary => (
            pick(
                b.secondary_background,
                b.secondary_hover,
                b.secondary_pressed,
            ),
            b.secondary_border,
            named(b.secondary_text),
        ),
        ButtonVariant::Danger => (
            pick(b.danger_background, b.danger_hover, b.danger_pressed),
            b.danger_border,
            named(b.danger_text),
        ),
        ButtonVariant::Ghost => (Color::TRANSPARENT, None, named(b.ghost_text_color)),
    }
}

/// The flat button drawing `run` paints `face`'s fill, rim and label and
/// nothing else: no face gradient, no shadow.
#[track_caller]
fn assert_flat(scene: &Rendered, run: &PositionedText, variant: ButtonVariant, face: Face) {
    let tree = &scene.tree;
    let id = run.view_id;
    let what = format!("the {face:?} {variant:?}");
    let (fill, rim, text) = flat_face(variant, face);
    let s = style(tree, id);
    assert_eq!(s.background, fill, "{what}'s fill");
    match rim {
        Some((width, color)) => assert_border(tree, id, width, color, &what),
        None => assert_no_border(tree, id, &what),
    }
    assert!(
        s.inline_gradient.is_none() && !s.gradient_enabled,
        "{what} is flat"
    );
    assert!(painting(&s.box_shadows).is_empty(), "{what} casts nothing");
    assert_eq!(Color::from_linear_array(run.color), text, "{what}'s label");
    let b = bounds(tree, id);
    let (x, y) = ((b.x + 4.0) as u32, (b.y + b.height / 2.0) as u32);
    assert_reads(
        scene.pixel(x, y),
        over(fill, page()),
        0.5,
        &format!("{what}'s face"),
    );
}

/// Every variant and static face takes its own Breeze token: the accent
/// tinted default face in its accent rim, the plain face whose hover and
/// press are the scheme's alternate rows, the danger rim, disabled and
/// ghost. Nothing has a gradient or a shadow, and the focused buttons draw
/// the solid ring.
#[test]
fn breeze_buttons() {
    let mut harness = harness(560, 200);
    let scene = harness
        .render("breeze_buttons", scenes::breeze_buttons())
        .expect("render");
    assert_page_fills(&scene);
    let tree = &scene.tree;
    let saves = runs_reading(tree, "Save");
    for (i, run) in saves.iter().enumerate() {
        let variant = [ButtonVariant::Primary, ButtonVariant::Secondary][i / 4];
        let face = ROW[i % 4];
        assert_flat(&scene, run, variant, face);
        if face == Face::Focused {
            assert_ring_band(&scene, run.view_id, theme().focus_ring().color);
        }
    }
    let deletes = runs_reading(tree, "Delete");
    for (run, face) in deletes.iter().zip([Face::Rest, Face::Hovered]) {
        assert_flat(&scene, run, ButtonVariant::Danger, face);
    }
    assert_flat(
        &scene,
        &runs_reading(tree, "Ghost")[0],
        ButtonVariant::Ghost,
        Face::Rest,
    );
    let theme = theme();
    let b = theme.button();
    assert_faceless(
        tree,
        "Off",
        b.disabled_background.expect("Breeze names it"),
        b.disabled_text.expect("Breeze names it"),
    );
}

/// Hovering, pressing and focusing a Breeze button live draws the static
/// faces.
#[test]
fn breeze_faces_are_live() {
    let breeze = BreezeTheme::new();
    for variant in [
        ButtonVariant::Primary,
        ButtonVariant::Secondary,
        ButtonVariant::Danger,
    ] {
        assert_faces_are_live("breeze", &breeze, variant);
    }
}

/// The sweep in the ambient Breeze mode: the field in the view colour, the
/// accent on the checked box, the switch, the selected radio, the slider,
/// the progress fill and the active tab; and not a gradient anywhere. The
/// window colour fills the frame.
fn assert_breeze_sweep(scene: &Rendered) {
    assert_page_fills(scene);
    let tree = &scene.tree;
    let theme = theme();
    let colors = theme.colors();
    let accent = colors.primary;
    let field = keyed(tree, "field");
    assert_eq!(
        style(tree, field).background,
        theme.text_input().background.expect("named")
    );
    assert_eq!(
        style(tree, control_of(tree, "Read-only")).background,
        accent
    );
    assert_eq!(style(tree, control_of(tree, "Sync")).background, accent);
    let medium = children(tree, labelled(tree, "Medium"))[0];
    assert_eq!(
        style(tree, children(tree, medium)[0]).background,
        accent,
        "the dot"
    );
    let slider = children(tree, keyed(tree, "slider"));
    assert_eq!(style(tree, children(tree, slider[1])[0]).background, accent);
    let progress = with_role(tree, Role::ProgressBar);
    assert_eq!(style(tree, children(tree, progress)[0]).background, accent);
    assert_eq!(
        text_color(tree, "General"),
        theme.tabs().active_text.expect("named")
    );
    for label in ["Read-only", "Hidden", "Sync", "Small"] {
        assert_eq!(text_color(tree, label), colors.text, "{label}'s label");
    }
    let mut faces = Vec::new();
    tree.for_each_view(|view| {
        let s = style(tree, view.id());
        if s.inline_gradient.is_some() || s.gradient_enabled {
            faces.push(view.id());
        }
    });
    assert!(
        faces.is_empty(),
        "Breeze paints no gradient, but {faces:?} do"
    );
}

#[test]
fn breeze_widgets() {
    let mut harness = harness(460, 420);
    let scene = harness
        .render("breeze_widgets", scenes::breeze_widgets())
        .expect("render");
    assert_eq!(page(), breeze::LIGHT_BACKGROUND);
    assert_breeze_sweep(&scene);
}

#[test]
fn breeze_dark_widgets() {
    let mut harness = harness(460, 420);
    let scene = harness
        .render("breeze_dark_widgets", scenes::breeze_dark_widgets())
        .expect("render");
    assert_eq!(page(), breeze::DARK_BACKGROUND);
    assert_breeze_sweep(&scene);
}

/// Breeze's selection is the solid accent, full-bleed and square, with no
/// rim or gloss; the other rows stay clear.
#[test]
fn breeze_list_selection() {
    let mut harness = harness(320, 160);
    let scene = harness
        .render("breeze_list_selection", scenes::breeze_list_selection())
        .expect("render");
    let surface = theme().colors().surface;
    assert_reads(scene.pixel(0, 0), srgb(surface), 0.5, "the list's surface");
    let tree = &scene.tree;
    let theme = theme();
    let list = theme.list();
    let users = parent(tree, text_view(tree, "Users"));
    let s = style(tree, users);
    assert_eq!(
        Some(s.background),
        list.selected_background,
        "the selected row"
    );
    assert!(
        face_stops(tree, users).is_empty() && s.box_shadows.is_empty(),
        "no gloss"
    );
    assert_no_border(tree, users, "the selected row");
    assert_eq!(
        (list.highlight_inset, list.item_radius),
        (0.0, 0.0),
        "full-bleed, square"
    );
    assert_list_selection(tree, users);
}
