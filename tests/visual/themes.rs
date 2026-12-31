//! Themes: high contrast, Aqua, Vista and Breeze — GPU pixel checks and live
//! interaction reftests.
//!
//! Tree-only token, surface, gloss, and dark-palette checks live in
//! `tests/widget_tree/themes.rs`; this module keeps scenes that verify frame
//! pixels (borders, shadow absence, focus rings, pinstripes, backdrop blur) or
//! compare live pointer/keyboard renders against static faces.

use lumina::layout::{PositionedText, ViewTree};
use lumina::testing::{Fuzz, compare_renders};
use lumina::{Color, ColorScheme, PointerEvent, PointerEventKind, Role, Shadow, ViewId};
use lumina_ui::theme::{
    AdwaitaTheme, AquaTheme, BreezeTheme, ButtonSurface, HighContrastTheme, Theme, VistaTheme,
    Win11Theme, adwaita_palette as adwaita, aqua_palette as aqua, high_contrast_palette as hc,
    vista_palette as vista, win11_palette as win11,
};
use lumina_ui::widgets::ButtonVariant;

use crate::common::inspect::{
    assert_border, assert_no_border, assert_reads, assert_same_color, bounds, children,
    effective_style, keyed, over, page, parent, srgb, style, text_color, text_view, theme,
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
/// Tall enough for menu and dialog scenes alongside buttons, inputs, tabs and
/// panel on one shared harness.
const HC_SCENE_HEIGHT: u32 = 350;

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
/// which is what shows a checked box's mark. The scene fills the frame with
/// the page.
#[track_caller]
fn assert_high_contrast(harness: &mut WidgetTestHarness, scene: &Rendered, scheme: ColorScheme) {
    let tree = &scene.tree;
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

/// High-contrast buttons, inputs, tabs/progress, panel, menu, dialog, and dark
/// buttons all honour 2 px borders, cast no shadows, and fill their page on
/// one shared GPU harness.
#[test]
fn hc_scenes_borders_and_shadows() {
    let mut harness = harness(HC_WIDTH, HC_SCENE_HEIGHT);
    let hc_light = HighContrastTheme::new();

    // Buttons: each variant takes the theme's fill, rim and label; the
    // secondary's rim is 2 px of accent, and the frame draws both its rows.
    {
        let scene = harness
            .render("hc_buttons", scenes::hc_buttons(&hc_light))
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

    // Inputs: the field is white inside a 2 px black border (both rows drawn
    // black); the slider fills 60% of its grey track with the accent, under a
    // white thumb in a 2 px black rim.
    {
        harness.reset_interaction_state();
        let scene = harness
            .render("hc_inputs", scenes::hc_inputs(&hc_light))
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
        assert_eq!(style(tree, track).background, hc::TRACK_BG, "the track");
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

    // Tabs and progress: 2 px black rule under an accent indicator, 65%
    // progress fill, and accent spinner arc.
    {
        harness.reset_interaction_state();
        let scene = harness
            .render("hc_tabs_progress", scenes::hc_tabs_progress(&hc_light))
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
        assert_eq!(style(tree, track).background, hc::TRACK_BG, "the track");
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

    // Panel: white inside a 2 px black border and casts nothing.
    {
        harness.reset_interaction_state();
        let scene = harness
            .render("hc_panel", scenes::hc_panel(&hc_light))
            .expect("render");
        assert_high_contrast(&mut harness, &scene, ColorScheme::Light);
        let tree = &scene.tree;
        let panel = parent(tree, text_view(tree, "High Contrast Panel"));
        assert_eq!(style(tree, panel).background, Color::WHITE, "the panel");
        assert_border(tree, panel, 2.0, hc::BORDER, "the panel");
        assert_top_rows(&scene, panel, 2.0, hc::BORDER, page());
    }

    // Menu: white inside a 2 px black border with a black separator, and the
    // page resumes right past its border on every side.
    {
        harness.reset_interaction_state();
        let scene = harness
            .render("hc_menu", scenes::hc_menu(&hc_light))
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

    // Dialog: white inside a 2 px black border and casts nothing; confirm is
    // danger and cancel is ghost.
    {
        harness.reset_interaction_state();
        let scene = harness
            .render("hc_dialog", scenes::hc_dialog(&hc_light))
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

    // Dark high contrast: black page and 2 px dark accent rim on pixels (full
    // 7-scene dark palette contract runs CPU-only in widget_tree/themes.rs).
    {
        harness.reset_interaction_state();
        let hc_dark = HighContrastTheme::dark();
        let scene = harness
            .render("hc_dark_buttons", scenes::hc_buttons(&hc_dark))
            .expect("render");
        assert_high_contrast(&mut harness, &scene, ColorScheme::Dark);
        assert_eq!(
            page(),
            hc::DARK_BACKGROUND,
            "hc_dark_buttons is on a black page"
        );
        let secondary = text_view(&scene.tree, "Secondary");
        assert_top_rows(&scene, secondary, 2.0, hc::DARK_ACCENT, page());
    }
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
        || lone(Face::Focused),
        || lone(Face::Rest),
        hc::FOCUS_RING,
    );
    assert_eq!(theme().focus_ring().width, 3.0);
    assert!(!theme().focus_ring().keyboard_only);

    // Because HighContrast sets `keyboard_only: false`, clicking the button
    // with a pointer (then moving the pointer away to clear hover) must show
    // the exact same 3 px focus ring as static `.focused(true)`.
    harness.reset_interaction_state();
    let shown = harness
        .render("hc_focus_ring_static", lone(Face::Focused))
        .expect("render");
    harness.reset_interaction_state();
    let mut clicked = harness.view_to_tree(lone(Face::Rest)).expect("layout");
    let save_bounds = bounds(&clicked, text_view(&clicked, "Save"));
    let center = PointerEvent::new(
        save_bounds.x + save_bounds.width / 2.0,
        save_bounds.y + save_bounds.height / 2.0,
    );
    harness.pointer(&mut clicked, PointerEventKind::Down, center);
    harness.pointer(&mut clicked, PointerEventKind::Up, center);
    harness.pointer(
        &mut clicked,
        PointerEventKind::Move,
        PointerEvent::new(1.0, 1.0),
    );
    let pointer_focused = harness.draw(&clicked).expect("render");
    let (width, height) = harness.dimensions();
    lumina::testing::compare_renders(
        "hc_focus_ring_pointer",
        &pointer_focused,
        &shown.pixels,
        width,
        height,
        lumina::testing::Fuzz::EXACT,
    )
    .expect("HighContrast (keyboard_only = false) draws its focus ring after pointer click");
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

// =============================================================================
// Surfaced buttons: Aqua's gel, Vista's Aero and Breeze's live faces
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

/// Each static face of a lone `variant` button draws what the live pointer
/// or keyboard does to one at rest: a pointer over it, one held down on it,
/// and keyboard focus. Resets interaction state before each static and live
/// draw so no state carries from one to the next.
fn assert_faces_are_live<T: Theme + Clone + 'static>(
    harness: &mut WidgetTestHarness,
    name: &str,
    theme: &T,
    variant: ButtonVariant,
) {
    let (width, height) = harness.dimensions();
    for face in [Face::Hovered, Face::Pressed, Face::Focused] {
        harness.reset_interaction_state();
        // Themes with `keyboard_only: false` (such as Breeze) keep their focus
        // ring visible on pointer press, so a live pointer-down button shows
        // both its pressed face and its focus ring.
        let reference_view = if face == Face::Pressed && !theme.focus_ring().keyboard_only {
            lumina_ui::theme::ThemeContext::set_current(lumina_ui::theme::ThemeContext::new(
                theme.clone(),
                theme.clone(),
            ));
            scenes::center_in_frame(
                lumina_ui::widgets::button("Save")
                    .variant(variant)
                    .pressed(true)
                    .focused(true)
                    .build(),
            )
        } else {
            scenes::lone_button(theme, variant, face)
        };
        let shown = harness.view_to_tree(reference_view).expect("layout");
        let shown = harness.draw(&shown).expect("render");

        harness.reset_interaction_state();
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
                let mut held = at;
                held.buttons_down = 1;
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

/// Hovering, pressing and focusing Aqua, Vista and Breeze buttons live draws
/// their static faces, all verified on one shared GPU harness.
#[test]
fn theme_faces_are_live() {
    let mut harness = harness(300, 120);

    let aqua = AquaTheme::new();
    for variant in [ButtonVariant::Primary, ButtonVariant::Secondary] {
        assert_faces_are_live(&mut harness, "aqua", &aqua, variant);
    }

    let vista = VistaTheme::new();
    for variant in [ButtonVariant::Primary, ButtonVariant::Secondary] {
        assert_faces_are_live(&mut harness, "vista", &vista, variant);
    }

    let win11_light = Win11Theme::new();
    for variant in [ButtonVariant::Primary, ButtonVariant::Secondary] {
        assert_faces_are_live(&mut harness, "win11", &win11_light, variant);
    }

    let win11_dark = Win11Theme::dark();
    for variant in [ButtonVariant::Primary, ButtonVariant::Secondary] {
        assert_faces_are_live(&mut harness, "win11_dark", &win11_dark, variant);
    }

    let breeze = BreezeTheme::new();
    for variant in [
        ButtonVariant::Primary,
        ButtonVariant::Secondary,
        ButtonVariant::Danger,
    ] {
        assert_faces_are_live(&mut harness, "breeze", &breeze, variant);
    }

    let adwaita_light = AdwaitaTheme::new();
    for variant in [
        ButtonVariant::Primary,
        ButtonVariant::Secondary,
        ButtonVariant::Danger,
    ] {
        assert_faces_are_live(&mut harness, "adwaita", &adwaita_light, variant);
    }

    let adwaita_dark = AdwaitaTheme::dark();
    for variant in [
        ButtonVariant::Primary,
        ButtonVariant::Secondary,
        ButtonVariant::Danger,
    ] {
        assert_faces_are_live(&mut harness, "adwaita_dark", &adwaita_dark, variant);
    }
}

// =============================================================================
// Aqua
// =============================================================================

/// Every Aqua control carries its gel gloss over the 4px pinstripe wallpaper:
/// push buttons, raised active + silver inactive tabs, recessed text field,
/// rounded-square checkboxes, silver/blue radio orbs, glossy toggle and slider,
/// rippled progress bar with chasing-dots spinner, and an always-visible
/// vertical Aqua scrollbar.
#[test]
fn aqua_widgets() {
    let mut harness = harness(540, 560);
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

    let assert_has_gloss =
        |resolved: &lumina::Style, gloss: &lumina_ui::theme::Gloss, what: &str| {
            let stops: Vec<(Color, f32)> = resolved
                .inline_gradient_ref()
                .map(|g| g.stops.iter().map(|s| (s.color, s.position)).collect())
                .unwrap_or_default();
            assert_eq!(stops.len(), gloss.fill.len(), "{what} stop count");
            for ((got_c, got_p), (exp_c, exp_p)) in stops.iter().zip(gloss.fill.iter()) {
                assert_same_color(*got_c, *exp_c, &format!("{what} stop"));
                assert!((got_p - exp_p).abs() < 1e-5, "{what} stop position");
            }
            assert_eq!(
                resolved.box_shadows().len(),
                gloss.shadows.len(),
                "{what} shadow count"
            );
        };

    // Raised Aqua tabs: active tab uses blue gel, inactive tabs use silver gel.
    let tabs = theme.tabs();
    let active_gloss = tabs.active_gloss.as_ref().expect("active tab gloss");
    let inactive_gloss = tabs.inactive_gloss.as_ref().expect("inactive tab gloss");
    assert_eq!(
        text_color(tree, "General"),
        tabs.active_text.expect("named")
    );
    let general = ancestor_with_role(tree, text_view(tree, "General"), Role::Tab);
    assert_has_gloss(style(tree, general), active_gloss, "General tab");
    for label in ["Appearance", "Advanced"] {
        assert_eq!(text_color(tree, label), tabs.inactive_text.expect("named"));
        let tab = ancestor_with_role(tree, text_view(tree, label), Role::Tab);
        assert_has_gloss(style(tree, tab), inactive_gloss, label);
    }

    // Joined Aqua segmented control: blue gel active segment, silver gel
    // inactive segments, no recessed trough, capsule outer ends, 1px rims.
    let seg_theme = theme.segmented_control();
    let seg_active_gloss = seg_theme
        .active_gloss
        .as_ref()
        .expect("active segmented gloss");
    let seg_inactive_gloss = seg_theme
        .inactive_gloss
        .as_ref()
        .expect("inactive segmented gloss");
    let seg_root = keyed(tree, "aqua-seg");
    assert_eq!(style(tree, seg_root).background, Color::TRANSPARENT);
    assert!(!style(tree, seg_root).box_shadows().is_empty());
    let seg_day = keyed(tree, "aqua-seg-0");
    let seg_week = keyed(tree, "aqua-seg-1");
    let seg_month = keyed(tree, "aqua-seg-2");
    assert_has_gloss(style(tree, seg_day), seg_active_gloss, "Day segment");
    assert_has_gloss(style(tree, seg_week), seg_inactive_gloss, "Week segment");
    assert_has_gloss(style(tree, seg_month), seg_inactive_gloss, "Month segment");
    let seg_r = style(tree, seg_day).corner_radii_px()[0];
    assert!(seg_r >= 15.0, "Aqua segmented outer cap radius {seg_r}");
    assert_eq!(
        style(tree, seg_day).corner_radii_px(),
        [seg_r, 0.0, 0.0, seg_r]
    );
    assert_eq!(style(tree, seg_week).corner_radii_px(), [0.0; 4]);
    assert_eq!(
        style(tree, seg_month).corner_radii_px(),
        [0.0, seg_r, seg_r, 0.0]
    );

    // Recessed text field wears field_gloss and crisp (non-pill) corners.
    let field_style = style(tree, keyed(tree, "field"));
    assert_has_gloss(
        field_style,
        theme
            .text_input()
            .field_gloss
            .as_ref()
            .expect("field gloss"),
        "Aqua field",
    );
    assert_eq!(
        field_style.corner_radius_steps(),
        [lumina::Radius::Px(theme.text_input().corner_radius); 4],
        "Aqua text field stays crisp, not pill-shaped"
    );

    // Number input wears field_gloss on the box and silver/blue gel on its steppers.
    let qty_id = keyed(tree, "qty");
    assert_has_gloss(
        style(tree, qty_id),
        theme
            .text_input()
            .field_gloss
            .as_ref()
            .expect("field gloss"),
        "Aqua number input",
    );
    let stepper_col = children(tree, qty_id)[1];
    let stepper_btns = children(tree, stepper_col);
    assert_eq!(stepper_btns.len(), 2, "up and down stepper halves");
    let stepper_gloss = theme
        .text_input()
        .stepper_gloss
        .as_ref()
        .expect("stepper gloss");
    let pressed_gloss = theme
        .text_input()
        .stepper_pressed_gloss
        .as_ref()
        .expect("stepper pressed gloss");
    for (name, btn) in [("Increase", stepper_btns[0]), ("Decrease", stepper_btns[1])] {
        assert_has_gloss(style(tree, btn), stepper_gloss, name);
        let interactive = tree
            .view_at(btn)
            .expect("stepper view")
            .interactive_styles()
            .expect("stepper interactive styles");
        let pressed = interactive.pressed().expect("stepper pressed style");
        assert_eq!(
            pressed
                .inline_gradient
                .as_deref()
                .map(|g| g.stops.len())
                .unwrap_or(0),
            pressed_gloss.fill.len(),
            "{name} pressed gloss stop count"
        );
    }

    // Checkboxes are rounded squares (not circles) with silver/blue gel gloss.
    let cb = theme.checkbox();
    let checked_box = control_of(tree, "Checked");
    let unchecked_box = control_of(tree, "Unchecked");
    assert_eq!(
        style(tree, checked_box).corner_radius_steps(),
        [lumina::Radius::Px(cb.corner_radius); 4],
        "Aqua checkbox is a rounded square, not a circle"
    );
    let state = harness.context_mut().interaction_state_mut();
    assert_has_gloss(
        &effective_style(tree, state, checked_box),
        cb.checked_gloss.as_ref().expect("checked checkbox gloss"),
        "Aqua Checked checkbox",
    );
    assert_has_gloss(
        &effective_style(tree, state, unchecked_box),
        cb.unchecked_gloss
            .as_ref()
            .expect("unchecked checkbox gloss"),
        "Aqua Unchecked checkbox",
    );

    // Radios switch from silver orb to blue gel orb on selection.
    let radio = theme.radio();
    assert_has_gloss(
        &effective_style(tree, state, control_of(tree, "Small")),
        radio.circle_gloss.as_ref().expect("unselected radio gloss"),
        "Aqua Small radio",
    );
    assert_has_gloss(
        &effective_style(tree, state, control_of(tree, "Medium")),
        radio.checked_gloss.as_ref().expect("selected radio gloss"),
        "Aqua Medium radio",
    );

    // Toggle track uses Aqua on_gloss.
    assert_has_gloss(
        &effective_style(tree, state, control_of(tree, "On")),
        theme.toggle().on_gloss.as_ref().expect("toggle on gloss"),
        "Aqua On toggle",
    );

    // Slider groove, fill, and thumb wear Aqua glosses.
    let slider_children = children(tree, keyed(tree, "slider"));
    assert_has_gloss(
        style(tree, children(tree, slider_children[0])[0]),
        theme.slider().track_gloss.as_ref().expect("slider track"),
        "Aqua slider track",
    );
    assert_has_gloss(
        style(tree, children(tree, slider_children[1])[0]),
        theme.slider().fill_gloss.as_ref().expect("slider fill"),
        "Aqua slider fill",
    );

    // Progress bar wears sunken track gloss, cylindrical fill gloss, and wave overlay.
    let progress_views = all_with_role(tree, Role::ProgressBar);
    let progress_bar_id = progress_views[0];
    let p_theme = theme.progress();
    assert_has_gloss(
        style(tree, progress_bar_id),
        p_theme.track_gloss.as_ref().expect("progress track"),
        "Aqua progress track",
    );
    let fill_id = children(tree, progress_bar_id)[0];
    assert_has_gloss(
        style(tree, fill_id),
        p_theme.fill_gloss.as_ref().expect("progress fill"),
        "Aqua progress fill",
    );
    assert!(
        !children(tree, fill_id).is_empty(),
        "Aqua progress fill carries its repeating wave overlay child"
    );

    // Always-visible vertical scrollbar uses horizontal cross-axis gloss.
    let bar = with_role(tree, Role::ScrollBar);
    let bar_children = children(tree, bar);
    let track_grad = style(tree, bar_children[0])
        .inline_gradient_ref()
        .expect("scrollbar track gloss");
    assert_eq!(
        track_grad.stops.len(),
        theme
            .scroll_view()
            .track_gloss
            .as_ref()
            .expect("track gloss")
            .fill
            .len()
    );
    let thumb_visual = children(tree, bar_children[1])[0];
    let thumb_grad = style(tree, thumb_visual)
        .inline_gradient_ref()
        .expect("scrollbar thumb gloss");
    assert_eq!(
        thumb_grad.stops.len(),
        theme
            .scroll_view()
            .thumb_gloss
            .as_ref()
            .expect("thumb gloss")
            .fill
            .len()
    );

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

/// The Graphite appearance applies its desaturated gel family across every
/// glossy Aqua control (checkboxes, radios, progress bar, scrollbar, tabs).
#[test]
fn aqua_graphite_widgets() {
    let mut harness = harness(540, 560);
    let scene = harness
        .render("aqua_graphite_widgets", scenes::aqua_graphite_widgets())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    assert_eq!(theme.colors().primary, aqua::GRAPHITE);

    let state = harness.context_mut().interaction_state_mut();
    let checked_box = effective_style(tree, state, control_of(tree, "Checked"));
    let mid = checked_box
        .inline_gradient_ref()
        .expect("graphite checked gloss")
        .stops[3]
        .color;
    assert!(
        (mid.linear_r() - mid.linear_b()).abs() < 0.08,
        "graphite checked checkbox should stay desaturated: {mid:?}"
    );
}

// =============================================================================
// Vista
// =============================================================================

/// Every Vista Aero control wears its gloss: command buttons, raised active
/// and two-tone recessed inactive tabs, sunken text field, number input with
/// Aero steppers, bordered glossy select, dished checkboxes and radio circles,
/// sunken-track toggle, glossy slider, green progress bar, and framed Aero
/// scrollbar.
#[test]
fn vista_widgets() {
    let mut harness = harness(540, 560);
    let scene = harness
        .render("vista_widgets", scenes::vista_widgets())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let (colors, button) = (theme.colors(), theme.button());
    assert_eq!(colors.primary, vista::AERO);

    let text = |token: Option<Color>| token.expect("Vista names it");
    assert_surfaced(
        tree,
        &runs_reading(tree, "OK")[0],
        button.primary_surface.as_ref().expect("primary Aero"),
        Face::Rest,
        text(button.primary_text),
        "OK",
    );
    assert_surfaced(
        tree,
        &runs_reading(tree, "Cancel")[0],
        button.secondary_surface.as_ref().expect("secondary Aero"),
        Face::Rest,
        text(button.secondary_text),
        "Cancel",
    );

    let assert_has_gloss =
        |resolved: &lumina::Style, gloss: &lumina_ui::theme::Gloss, what: &str| {
            let stops: Vec<(Color, f32)> = resolved
                .inline_gradient_ref()
                .map(|g| g.stops.iter().map(|s| (s.color, s.position)).collect())
                .unwrap_or_default();
            assert_eq!(stops.len(), gloss.fill.len(), "{what} stop count");
            for ((got_c, got_p), (exp_c, exp_p)) in stops.iter().zip(gloss.fill.iter()) {
                assert_same_color(*got_c, *exp_c, &format!("{what} stop"));
                assert!((got_p - exp_p).abs() < 1e-5, "{what} stop position");
            }
            assert_eq!(
                resolved.box_shadows().len(),
                gloss.shadows.len(),
                "{what} shadow count"
            );
        };

    // Tabs: raised white active tab + two-tone recessed inactive tabs.
    let tabs = theme.tabs();
    let general = ancestor_with_role(tree, text_view(tree, "General"), Role::Tab);
    assert_has_gloss(
        style(tree, general),
        tabs.active_gloss.as_ref().expect("active tab gloss"),
        "General tab",
    );
    for label in ["Sharing", "Security"] {
        let tab = ancestor_with_role(tree, text_view(tree, label), Role::Tab);
        assert_has_gloss(
            style(tree, tab),
            tabs.inactive_gloss.as_ref().expect("inactive tab gloss"),
            label,
        );
    }

    // Text input, number input + steppers, and bordered glossy select trigger.
    let field_gloss = theme
        .text_input()
        .field_gloss
        .as_ref()
        .expect("field gloss");
    assert_has_gloss(
        style(tree, keyed(tree, "field")),
        field_gloss,
        "Vista field",
    );
    let qty_id = keyed(tree, "qty");
    assert_has_gloss(style(tree, qty_id), field_gloss, "Vista number input");
    let stepper_btns = children(tree, children(tree, qty_id)[1]);
    assert_eq!(stepper_btns.len(), 2, "up and down stepper halves");
    let stepper_gloss = theme
        .text_input()
        .stepper_gloss
        .as_ref()
        .expect("stepper gloss");
    let stepper_pressed = theme
        .text_input()
        .stepper_pressed_gloss
        .as_ref()
        .expect("stepper pressed gloss");
    for (name, btn) in [("Increase", stepper_btns[0]), ("Decrease", stepper_btns[1])] {
        assert_has_gloss(style(tree, btn), stepper_gloss, name);
        let pressed = tree
            .view_at(btn)
            .expect("stepper view")
            .interactive_styles()
            .expect("stepper interactive styles")
            .pressed()
            .expect("stepper pressed style");
        assert_eq!(
            pressed
                .inline_gradient
                .as_deref()
                .map(|g| g.stops.len())
                .unwrap_or(0),
            stepper_pressed.fill.len(),
            "{name} pressed gloss stop count"
        );
    }
    let trigger_gloss = theme
        .select()
        .trigger_gloss
        .as_ref()
        .expect("select trigger gloss");
    let select_trigger = with_role(tree, Role::ComboBox);
    assert_has_gloss(
        style(tree, select_trigger),
        trigger_gloss,
        "Vista select trigger",
    );

    // Dished checkboxes and radio circles.
    let state = harness.context_mut().interaction_state_mut();
    let cb = theme.checkbox();
    assert_has_gloss(
        &effective_style(tree, state, control_of(tree, "Read-only")),
        cb.checked_gloss.as_ref().expect("checked checkbox gloss"),
        "Vista Read-only checkbox",
    );
    assert_has_gloss(
        &effective_style(tree, state, control_of(tree, "Hidden")),
        cb.unchecked_gloss
            .as_ref()
            .expect("unchecked checkbox gloss"),
        "Vista Hidden checkbox",
    );
    for label in ["Small", "Medium", "Large"] {
        assert_has_gloss(
            &effective_style(tree, state, control_of(tree, label)),
            theme.radio().circle_gloss.as_ref().expect("radio gloss"),
            label,
        );
    }

    // Sunken-track toggle + glossy slider + green progress bar + framed scrollbar.
    assert_has_gloss(
        &effective_style(tree, state, control_of(tree, "Sync")),
        theme.toggle().on_gloss.as_ref().expect("toggle on gloss"),
        "Vista Sync toggle",
    );
    let slider_children = children(tree, keyed(tree, "slider"));
    assert_has_gloss(
        style(tree, children(tree, slider_children[0])[0]),
        theme.slider().track_gloss.as_ref().expect("slider track"),
        "Vista slider track",
    );
    assert_has_gloss(
        style(tree, children(tree, slider_children[1])[0]),
        theme.slider().fill_gloss.as_ref().expect("slider fill"),
        "Vista slider fill",
    );
    let progress_bar_id = with_role(tree, Role::ProgressBar);
    assert_has_gloss(
        style(tree, progress_bar_id),
        theme
            .progress()
            .track_gloss
            .as_ref()
            .expect("progress track"),
        "Vista progress track",
    );
    assert_has_gloss(
        style(tree, children(tree, progress_bar_id)[0]),
        theme.progress().fill_gloss.as_ref().expect("progress fill"),
        "Vista progress fill",
    );

    let bar = with_role(tree, Role::ScrollBar);
    let bar_children = children(tree, bar);
    let track_grad = style(tree, bar_children[0])
        .inline_gradient_ref()
        .expect("scrollbar track gloss");
    assert_eq!(
        track_grad.stops.len(),
        theme
            .scroll_view()
            .track_gloss
            .as_ref()
            .expect("track gloss")
            .fill
            .len()
    );
    let thumb_visual = children(tree, bar_children[1])[0];
    let thumb_grad = style(tree, thumb_visual)
        .inline_gradient_ref()
        .expect("scrollbar thumb gloss");
    assert_eq!(
        thumb_grad.stops.len(),
        theme
            .scroll_view()
            .thumb_gloss
            .as_ref()
            .expect("thumb gloss")
            .fill
            .len()
    );
}

/// The Vista Graphite appearance keeps accent-tinted controls (slider fill,
/// toggle trough, primary hover/pressed, scrollbar hover) slate-neutral
/// instead of leaking Aero Blue fills.
#[test]
fn vista_graphite_widgets() {
    let mut harness = harness(540, 560);
    let scene = harness
        .render("vista_graphite_widgets", scenes::vista_graphite_widgets())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    assert_eq!(theme.colors().primary, vista::GRAPHITE);

    let state = harness.context_mut().interaction_state_mut();
    let toggle_track = effective_style(tree, state, control_of(tree, "Sync"));
    let mid = toggle_track
        .inline_gradient_ref()
        .expect("graphite toggle gloss")
        .stops[1]
        .color;
    assert!(
        (mid.linear_r() - mid.linear_b()).abs() < 0.08,
        "graphite toggle track should stay desaturated: {mid:?}"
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

// =============================================================================
// Windows 11 (Fluent 2 / WinUI 3)
// =============================================================================

/// Windows 11 Light sweep: `#005FB8` accent with white ink, directional Control
/// Elevation Borders on buttons and select, bottom-accented text field, solid
/// accent radio disc with white dot, double-ring slider thumb, and pill
/// scrollbar inside an 8px Layer card.
#[test]
fn win11_widgets() {
    let mut harness = harness(580, 580);
    let scene = harness
        .render("win11_widgets", scenes::win11_widgets())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    assert_eq!(theme.colors().primary, win11::LIGHT_ACCENT);
    assert_eq!(theme.colors().background, win11::LIGHT_BACKGROUND);
    assert_page_fills(&scene);

    let button = theme.button();
    assert_surfaced(
        tree,
        &runs_reading(tree, "Save")[0],
        button.primary_surface.as_ref().expect("primary surface"),
        Face::Rest,
        Color::WHITE,
        "Save",
    );
    assert_surfaced(
        tree,
        &runs_reading(tree, "Cancel")[0],
        button
            .secondary_surface
            .as_ref()
            .expect("secondary surface"),
        Face::Rest,
        win11::LIGHT_TEXT,
        "Cancel",
    );

    let state = harness.context_mut().interaction_state_mut();
    assert_eq!(
        effective_style(tree, state, control_of(tree, "Mica")).background,
        win11::LIGHT_ACCENT,
        "on-state toggle fills with Windows 11 Light accent"
    );
    let thumb_id = keyed(tree, "slider__thumb");
    assert_eq!(style(tree, thumb_id).background, win11::LIGHT_ACCENT);
    assert_border(tree, thumb_id, 5.0, win11::LIGHT_THUMB_RING, "Light thumb");
}

/// Windows 11 Dark sweep: `#60CDFF` accent with black ink across accent
/// button, checked checkbox, solid-disc radio dot, and on-state toggle knob.
#[test]
fn win11_dark_widgets() {
    let mut harness = harness(580, 580);
    let scene = harness
        .render("win11_dark_widgets", scenes::win11_dark_widgets())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    assert_eq!(theme.colors().primary, win11::DARK_ACCENT);
    assert_eq!(theme.colors().background, win11::DARK_BACKGROUND);
    assert_page_fills(&scene);

    let button = theme.button();
    assert_surfaced(
        tree,
        &runs_reading(tree, "Save")[0],
        button.primary_surface.as_ref().expect("primary surface"),
        Face::Rest,
        Color::BLACK,
        "Dark Save",
    );
    let thumb_id = keyed(tree, "slider__thumb");
    assert_eq!(style(tree, thumb_id).background, win11::DARK_ACCENT);
    assert_border(tree, thumb_id, 5.0, win11::DARK_THUMB_RING, "Dark thumb");
}

/// Fluent 2 Acrylic flyout wears `Win11Theme::acrylic_material()` over a
/// vibrant backdrop.
#[test]
fn win11_acrylic() {
    let mut harness = harness(460, 260);
    let scene = harness
        .render("win11_acrylic", scenes::win11_acrylic())
        .expect("render");
    let pane = keyed(&scene.tree, "acrylic_pane");
    let material = style(&scene.tree, pane)
        .inline_material
        .as_ref()
        .expect("the flyout is Acrylic");
    assert_eq!(
        material.quad(),
        Win11Theme::dark().acrylic_material().quad(),
        "the flyout wears Fluent 2 Acrylic"
    );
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
        other => unreachable!("unhandled button variant {other:?}"),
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
        s.inline_gradient_ref().is_none() && !s.gradient_enabled_val(),
        "{what} is flat"
    );
    assert!(painting(s.box_shadows()).is_empty(), "{what} casts nothing");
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

// =============================================================================
// Adwaita (GNOME / libadwaita)
// =============================================================================

/// Adwaita Light sweep: `#3584E4` suggested-action button with white ink,
/// borderless tonal secondary button, solid `#E01B24` destructive button,
/// borderless filled text entry, borderless 46x26 pill switch, and white
/// circular slider thumb inside a 12px libadwaita card.
#[test]
fn adwaita_widgets() {
    let mut harness = harness(580, 580);
    let scene = harness
        .render("adwaita_widgets", scenes::adwaita_widgets())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    assert_eq!(theme.colors().primary, adwaita::ACCENT);
    assert_eq!(theme.colors().background, adwaita::LIGHT_BACKGROUND);
    assert_page_fills(&scene);

    let apply = runs_reading(tree, "Apply")[0].view_id;
    assert_eq!(style(tree, apply).background, adwaita::ACCENT);
    assert_no_border(tree, apply, "Adwaita Light primary");

    let cancel = runs_reading(tree, "Cancel")[0].view_id;
    assert_eq!(style(tree, cancel).background, adwaita::LIGHT_CONTROL_FILL);
    assert_no_border(tree, cancel, "Adwaita Light secondary");

    let delete = runs_reading(tree, "Delete")[0].view_id;
    assert_eq!(style(tree, delete).background, adwaita::LIGHT_ERROR);
    assert_no_border(tree, delete, "Adwaita Light danger");

    let field = keyed(tree, "field");
    assert_eq!(style(tree, field).background, adwaita::LIGHT_CONTROL_FILL);
    assert_no_border(tree, field, "Adwaita Light filled entry");

    let state = harness.context_mut().interaction_state_mut();
    assert_same_color(
        effective_style(tree, state, control_of(tree, "Wi-Fi")).background,
        adwaita::ACCENT,
        "on-state switch fills with GNOME blue",
    );
    let thumb_id = keyed(tree, "slider__thumb");
    assert_eq!(style(tree, thumb_id).background, Color::WHITE);
}

/// Adwaita Dark sweep: `#222226` window, `#303035` lifted card, borderless
/// tonal secondary button, `#C01C28` destructive fill, and GNOME blue accent
/// across suggested-action button and on-state switch.
#[test]
fn adwaita_dark_widgets() {
    let mut harness = harness(580, 580);
    let scene = harness
        .render("adwaita_dark_widgets", scenes::adwaita_dark_widgets())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    assert_eq!(theme.colors().primary, adwaita::ACCENT);
    assert_eq!(theme.colors().background, adwaita::DARK_BACKGROUND);
    assert_page_fills(&scene);

    let apply = runs_reading(tree, "Apply")[0].view_id;
    assert_eq!(style(tree, apply).background, adwaita::ACCENT);
    assert_no_border(tree, apply, "Adwaita Dark primary");

    let cancel = runs_reading(tree, "Cancel")[0].view_id;
    assert_eq!(style(tree, cancel).background, adwaita::DARK_CONTROL_FILL);
    assert_no_border(tree, cancel, "Adwaita Dark secondary");

    let delete = runs_reading(tree, "Delete")[0].view_id;
    assert_eq!(style(tree, delete).background, adwaita::DARK_DESTRUCTIVE);
    assert_no_border(tree, delete, "Adwaita Dark danger");

    let state = harness.context_mut().interaction_state_mut();
    assert_same_color(
        effective_style(tree, state, control_of(tree, "Wi-Fi")).background,
        adwaita::ACCENT,
        "dark on-state switch fills with GNOME blue",
    );
}

// =============================================================================
// Glass (light & dark surface hierarchy)
// =============================================================================

fn assert_glass_hierarchy(name: &str, scheme: lumina::ColorScheme) {
    use lumina::{GlassVariant, Material};

    let mut harness = harness(420, 440);
    let scene = harness
        .render(name, scenes::glass_hierarchy(scheme))
        .expect("render");
    let tree = &scene.tree;

    // Nested Content panel must never carry a backdrop-blur material.
    let content_id = keyed(tree, "glass-content");
    let content_style = style(tree, content_id);
    assert!(
        !content_style.backdrop,
        "{name}: nested Content panel must not blur"
    );
    assert!(
        content_style
            .inline_material
            .as_ref()
            .is_none_or(|m| !m.quad().backdrop_blur_enabled()),
        "{name}: nested Content panel must not attach a glass material"
    );

    // Every glass tier carries the exact measured GlassVariant for its scheme,
    // and samples both halves of the orange/navy split backdrop.
    let expected = [
        ("glass-toolbar", GlassVariant::Clear),
        ("glass-chrome", GlassVariant::Regular),
        ("glass-clear", GlassVariant::Clear),
        ("glass-elevated", GlassVariant::Menu),
        ("glass-popover", GlassVariant::Menu),
        ("glass-toast", GlassVariant::Menu),
    ];

    let split_delta = |key: &str| -> u8 {
        let b = bounds(tree, keyed(tree, key));
        let row = (b.y + b.height - 6.0) as u32;
        let left = scene.pixel((b.x + 14.0) as u32, row);
        let right = scene.pixel((b.x + b.width - 14.0) as u32, row);
        (0..3)
            .map(|c| left[c].abs_diff(right[c]))
            .max()
            .unwrap_or(0)
    };

    for (key, variant) in expected {
        let mat = style(tree, keyed(tree, key))
            .inline_material
            .as_ref()
            .unwrap_or_else(|| panic!("{name}: {key} must carry a material"));
        let expected_mat = Material::glass(variant, scheme);
        assert_eq!(
            mat.quad().backdrop_blur_radius(),
            expected_mat.quad().backdrop_blur_radius(),
            "{name}: {key} blur radius"
        );
        assert_eq!(
            mat.quad().backdrop_vibrancy(),
            expected_mat.quad().backdrop_vibrancy(),
            "{name}: {key} vibrancy"
        );
        assert_eq!(
            mat.quad().backdrop_brightness(),
            expected_mat.quad().backdrop_brightness(),
            "{name}: {key} brightness"
        );
        assert_eq!(
            mat.quad().backdrop_rim_fill_color(),
            expected_mat.quad().backdrop_rim_fill_color(),
            "{name}: {key} rim fill color"
        );
        let apart = split_delta(key);
        assert!(
            apart >= 16,
            "{name}: {key} must sample orange vs navy halves (max channel diff {apart})"
        );
    }

    // Clear glass transmits noticeably more backdrop contrast than Regular glass.
    let clear_diff = split_delta("glass-clear");
    let regular_diff = split_delta("glass-chrome");
    assert!(
        clear_diff > regular_diff,
        "{name}: Clear ({clear_diff}) should transmit more backdrop color than Regular ({regular_diff})"
    );
}

#[test]
fn glass_hierarchy_dark() {
    assert_glass_hierarchy("glass_hierarchy_dark", lumina::ColorScheme::Dark);
}

#[test]
fn glass_hierarchy_light() {
    assert_glass_hierarchy("glass_hierarchy_light", lumina::ColorScheme::Light);
}
