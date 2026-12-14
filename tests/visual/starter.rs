//! The starter example's screen: the file a newcomer copies, drawn with
//! every theme default it relies on, so a change to a default that would
//! leave it looking wrong fails here instead of shipping.
//!
//! The screen measures nothing itself, so the tree states what the defaults
//! give it: a card spanning the page inside its padding, its regions apart
//! by the scale's xl step, a form whose labels share a column and whose
//! fields share a left edge and width, each label level with its field, and
//! the actions at the trailing edge with Save primary. Pixels show the
//! toggle drawn on, since its knob moves by a transform layout doesn't see.

use lumina::{Color, Signal};
use lumina_ui::TextFieldState;

use crate::common::harness;
use crate::common::inspect::{
    assert_reads, bounds, children, effective_style, labelled, parent, srgb, style, text_view,
    texts_under, theme,
};

#[allow(dead_code)]
#[path = "../../examples/starter.rs"]
mod example;

const WIDTH: u32 = 900;
const HEIGHT: u32 = 620;

#[test]
fn starter_screen() {
    let mut harness = harness(WIDTH, HEIGHT);
    let name = TextFieldState::new("Nightly archive");
    let destination = TextFieldState::new("/srv/backups");
    let schedule = TextFieldState::new("Daily at 02:00");
    let verify = Signal::new(true);
    let saved = Signal::new(example::SavedSettings::new(
        "Nightly archive",
        "/srv/backups",
        "Daily at 02:00",
        true,
    ));
    let status = Signal::new(String::new());
    let scene = harness
        .render(
            "starter_screen",
            example::screen(&name, &destination, &schedule, &verify, &saved, &status),
        )
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let step = |px: f32| px * theme.density().scale;
    let (md, lg, xl) = (
        step(theme.spacing().md),
        step(theme.spacing().lg),
        step(theme.spacing().xl),
    );

    let form = parent(tree, text_view(tree, "Name"));
    let regions = parent(tree, form);
    let card = bounds(tree, parent(tree, regions));
    let sv = lumina_ui::widgets::ScrollbarConfig::from_theme(&*theme);
    let gutter = sv.width + sv.padding * 2.0;
    assert_eq!(
        [card.x, card.y, card.width],
        [lg, lg, WIDTH as f32 - gutter - 2.0 * lg],
        "the card spans the page inside its padding and stable scrollbar gutter"
    );
    let parts: Vec<_> = children(tree, regions)
        .into_iter()
        .map(|id| bounds(tree, id))
        .collect();
    assert_eq!(parts.len(), 4, "heading, fields, options, actions");
    for pair in parts.windows(2) {
        assert_eq!(
            pair[1].y - (pair[0].y + pair[0].height),
            xl,
            "the card's regions are xl apart"
        );
    }

    // The form lays out as caption, field, caption, field, ...
    let grid = bounds(tree, form);
    let cells = children(tree, form);
    assert_eq!(cells.len(), 6, "three captioned fields");
    let (captions, fields): (Vec<_>, Vec<_>) = cells
        .chunks(2)
        .map(|pair| (pair[0], bounds(tree, pair[1])))
        .unzip();
    for (&caption, field) in captions.iter().zip(&fields) {
        // A grid cell stretches across its track: each caption spans the
        // label column, as wide as the widest label.
        let c = bounds(tree, caption);
        let runs = texts_under(tree, caption);
        assert_eq!(runs.len(), 1, "a caption is one run");
        let text = &runs[0];
        assert_eq!(c.x, grid.x, "{:?} starts the label column", text.text);
        assert_eq!(
            field.x,
            c.x + c.width + md,
            "{:?}'s field starts md past the label column",
            text.text
        );
        assert_eq!(
            field.x + field.width,
            grid.x + grid.width,
            "{:?}'s field fills the form",
            text.text
        );
        let (mid, level) = (text.y + text.height / 2.0, field.y + field.height / 2.0);
        assert!(
            (mid - level).abs() <= 1.0,
            "{:?} sits level with its field: centred at {mid}, the field at {level}",
            text.text
        );
    }

    let toggle = labelled(tree, "Verify each file after copying");
    assert_eq!(
        tree.view_at(toggle).expect("the toggle").a11y().checked,
        Some(true),
        "the toggle reports on"
    );
    let track = children(tree, toggle)[0];
    let (t, knob) = (bounds(tree, track), bounds(tree, children(tree, track)[0]));
    let inset = knob.x - t.x;
    let y = (t.y + t.height / 2.0) as u32;
    assert_reads(
        scene.pixel((t.x + t.width - inset - knob.width / 2.0) as u32, y),
        srgb(style(tree, children(tree, track)[0]).background),
        1.0,
        "the knob, at the track's trailing end",
    );
    let track_bg =
        effective_style(tree, harness.context_mut().interaction_state_mut(), track).background;
    assert_reads(
        scene.pixel((t.x + inset + 2.0) as u32, y),
        srgb(track_bg),
        1.0,
        "the track, where the knob rests when off",
    );

    let (cancel, save) = (text_view(tree, "Cancel"), text_view(tree, "Save"));
    let actions = bounds(tree, parent(tree, save));
    let (c, s) = (bounds(tree, cancel), bounds(tree, save));
    assert_eq!(
        s.x + s.width,
        actions.x + actions.width,
        "Save ends the actions row"
    );
    assert_eq!(c.x + c.width + md, s.x, "Cancel sits md before Save");
    assert_eq!(
        style(tree, save).background,
        theme.colors().primary,
        "Save is primary"
    );
    assert_eq!(
        style(tree, cancel).background,
        Color::TRANSPARENT,
        "Cancel is ghost"
    );
}
