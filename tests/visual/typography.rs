//! Typography: each theme's type ramp, every tier's sample beside its spec,
//! on the theme's page.
//!
//! A ramp's values are the theme's tokens, unit-tested where they're
//! defined. What these scenes guard is that the tokens reach a label through
//! the tree: each sample's run carries its tier's size, weight, leading and
//! tracking and is laid out at them, in the theme's text colour, inking the
//! frame inside its box.

use lumina::layout::PositionedText;
use lumina::{Color, View};
use lumina_ui::theme::{
    AquaTheme, BreezeTheme, DefaultTheme, EmberTheme, SolsticeTheme, TextTier, Theme, VistaTheme,
};

use crate::common::inspect::{assert_reads, bounds, children, page, parent, srgb, theme};
use crate::common::{Rendered, harness, scenes};

const WIDTH: u32 = 760;
const HEIGHT: u32 = 320;
const SAMPLE: &str = "Sphinx of black quartz, judge my vow";

/// Renders the ramp `build` returns and checks it against the theme it set.
/// The scene builds after the harness installs its ambient theme, so a scene
/// that sets its own is the one whose tokens the tree resolves against.
fn assert_ramp(name: &str, build: impl FnOnce() -> View) -> Rendered {
    let mut harness = harness(WIDTH, HEIGHT);
    let scene = harness.render(name, build()).expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let colors = theme.colors();

    for (x, y) in [
        (0, 0),
        (WIDTH - 1, 0),
        (0, HEIGHT - 1),
        (WIDTH - 1, HEIGHT - 1),
    ] {
        assert_reads(scene.pixel(x, y), srgb(page()), 0.5, "the page at a corner");
    }

    let samples = samples(&scene);
    assert_eq!(samples.len(), TextTier::ALL.len(), "a sample per tier");
    let mut above: Option<(f32, f32)> = None;
    for (tier, run) in TextTier::ALL.into_iter().zip(&samples) {
        // From the theme's own ramp, not the tokens the tree resolved with.
        let metrics = theme.type_scale().resolve(tier, &theme.density());
        let what = format!("the {} sample", tier.name());
        assert_eq!(run.font_size, metrics.size, "{what}'s size");
        assert_eq!(run.line_height, metrics.line_height, "{what}'s leading");
        assert_eq!(
            run.letter_spacing, metrics.letter_spacing,
            "{what}'s tracking"
        );
        assert_eq!(
            run.font_weight.unwrap_or(400),
            metrics.weight.to_value(),
            "{what}'s weight"
        );
        assert_eq!(
            Color::from_linear_array(run.color),
            colors.text,
            "{what}'s colour"
        );

        let b = bounds(tree, run.view_id);
        assert!(
            (b.height - metrics.line_height).abs() <= 1.0,
            "{what} is laid out a line tall: {b:?} for {}",
            metrics.line_height
        );
        assert!(
            b.x + b.width <= WIDTH as f32 && b.y + b.height <= HEIGHT as f32,
            "{what} fits the frame: {b:?}"
        );
        if let Some((y, size)) = above {
            assert!(b.y > y, "{what} sits below the tier before it");
            assert!(
                metrics.size <= size,
                "{what} is no larger than the tier before it"
            );
        }
        above = Some((b.y, metrics.size));

        let spec = children(tree, parent(tree, run.view_id))[0];
        let spec_run = tree
            .generate_positioned_text(None)
            .into_iter()
            .find(|r| r.view_id == spec)
            .expect("the spec beside the sample");
        assert!(
            spec_run.text.starts_with(tier.name()),
            "{what}'s spec reads {:?}",
            spec_run.text
        );
        assert_eq!(
            Color::from_linear_array(spec_run.color),
            colors.text_tertiary,
            "{what}'s spec colour"
        );

        assert!(inks(&scene, run), "{what} inks the frame inside its box");
    }
    scene
}

/// The sample runs, top to bottom.
fn samples(scene: &Rendered) -> Vec<PositionedText> {
    let mut runs: Vec<PositionedText> = scene
        .tree
        .generate_positioned_text(None)
        .into_iter()
        .filter(|run| run.text == SAMPLE)
        .collect();
    runs.sort_by(|a, b| a.y.total_cmp(&b.y));
    runs
}

/// Whether text ink stands out from the page inside `run`'s box: a dozen
/// pixels at least a quarter of the way from the page to the text colour.
fn inks(scene: &Rendered, run: &PositionedText) -> bool {
    let b = bounds(&scene.tree, run.view_id);
    let ground = srgb(page());
    let ink = srgb(theme().colors().text);
    let threshold = (0..3)
        .map(|c| (ink[c] - ground[c]).abs())
        .fold(0.0, f32::max)
        / 4.0;
    let mut inked = 0;
    for y in b.y as u32..(b.y + b.height) as u32 {
        for x in b.x as u32..(b.x + b.width) as u32 {
            let px = scene.pixel(x, y);
            let off = (0..3)
                .map(|c| (f32::from(px[c]) - ground[c]).abs())
                .fold(0.0, f32::max);
            if off >= threshold {
                inked += 1;
            }
        }
    }
    inked >= 12
}

/// The ambient theme's neutral ramp.
#[test]
fn typography_ramp() {
    assert_ramp("typography_ramp", scenes::typography_ramp);
}

/// Compact text density steps the tiers its ramp marks down from the
/// standard density's and holds the rest.
#[test]
fn typography_ramp_compact() {
    assert_ramp("typography_ramp_compact", scenes::typography_compact);
    let (compact, standard) = (theme(), DefaultTheme::new());
    let mut stepped = 0;
    for tier in TextTier::ALL {
        let step = compact.type_scale().ramp[tier].density_step;
        let (small, regular) = (
            compact.text_style(tier).size,
            standard.text_style(tier).size,
        );
        assert_eq!(small, regular - step, "{}'s compact size", tier.name());
        stepped += usize::from(step != 0.0);
    }
    assert!(stepped > 0, "compact steps some tier");
    for end in [TextTier::Display, TextTier::Footnote] {
        assert_eq!(
            compact.text_style(end).size,
            standard.text_style(end).size,
            "the {} end holds",
            end.name()
        );
    }
}

#[test]
fn typography_aqua() {
    assert_ramp(
        "typography_aqua",
        || scenes::typography_in(AquaTheme::new()),
    );
}

#[test]
fn typography_vista() {
    assert_ramp("typography_vista", || {
        scenes::typography_in(VistaTheme::new())
    });
}

#[test]
fn typography_ember() {
    assert_ramp("typography_ember", || {
        scenes::typography_in(EmberTheme::new())
    });
}

#[test]
fn typography_solstice() {
    assert_ramp("typography_solstice", || {
        scenes::typography_in(SolsticeTheme::new())
    });
}

#[test]
fn typography_breeze() {
    assert_ramp("typography_breeze", || {
        scenes::typography_in(BreezeTheme::new())
    });
}

/// Breeze Dark's ramp is Breeze's; its page and text are its own.
#[test]
fn typography_breeze_dark() {
    let dark = assert_ramp("typography_breeze_dark", || {
        scenes::typography_in(BreezeTheme::dark())
    });
    let light = BreezeTheme::new();
    for (tier, run) in TextTier::ALL.into_iter().zip(samples(&dark)) {
        assert_eq!(
            run.font_size,
            light.text_style(tier).size,
            "{}",
            tier.name()
        );
    }
    assert_ne!(page(), light.colors().background, "the dark page");
}
