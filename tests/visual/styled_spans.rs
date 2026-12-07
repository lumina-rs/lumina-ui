//! Visual tests for styled spans in `lumina-ui` widgets:
//! - `rich_label` single-View inline wrapping, mixed weights/styles, colors,
//!   span backgrounds, underlines, and strikethroughs;
//! - `text_input` and `text_area` with live `.spans(...)` styling under the
//!   caret and selection.

use lumina::{Color, FontWeight, RichText, Space, SpanStyle, Style, StyledSpan, TextSpan, View};
use lumina_ui::widgets::{TextFieldState, rich_label, text_area, text_input};

use crate::common::inspect::bounds;
use crate::common::{Rendered, harness};

fn count_region(
    scene: &Rendered,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    pred: impl Fn(u8, u8, u8) -> bool,
) -> usize {
    let mut count = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let px = scene.pixel(x, y);
            if pred(px[0], px[1], px[2]) {
                count += 1;
            }
        }
    }
    count
}

/// `rich_label` renders mixed styles, decorations, and inline wrapping inside
/// a single `View` (no per-span child views).
#[test]
fn rich_label_inline_styled_spans() {
    const W: u32 = 420;
    const H: u32 = 160;

    let content = RichText::new()
        .text("Inline ")
        .push(
            TextSpan::new("HIGHLIGHT").style(
                SpanStyle::new()
                    .color(Color::srgb(0.08, 0.08, 0.1))
                    .background(Color::srgb(1.0, 0.85, 0.2))
                    .weight(FontWeight::Bold),
            ),
        )
        .text(" wraps cleanly with ")
        .push(
            TextSpan::new("underlined").style(
                SpanStyle::new()
                    .color(Color::srgb(0.15, 0.45, 0.95))
                    .underline_color(Color::srgb(0.15, 0.45, 0.95)),
            ),
        )
        .text(" and ")
        .push(
            TextSpan::new("struck").style(
                SpanStyle::new()
                    .color(Color::srgb(0.45, 0.45, 0.5))
                    .strikethrough_color(Color::srgb(0.95, 0.2, 0.25)),
            ),
        )
        .text(" spans across lines.");

    let root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .height(H as f32)
                .padding(Space::Px(20.0))
                .column(),
        )
        .child(
            View::new()
                .style(Style::new().width(320.0))
                .child(rich_label(content).font_size(18.0).build()),
        );

    let mut h = harness(W, H);
    let scene = h.render("styled_spans_rich_label", root).expect("render");
    let runs = scene.tree.generate_positioned_text(None);
    assert_eq!(
        runs.len(),
        1,
        "rich_label must emit a single PositionedText run"
    );
    assert_eq!(runs[0].spans.len(), 3, "three styled spans preserved");

    let b = bounds(&scene.tree, runs[0].view_id);
    assert!(
        b.height > runs[0].line_height * 1.5,
        "narrow rich_label should wrap across multiple lines, got height {} (lh {})",
        b.height,
        runs[0].line_height
    );

    let yellow_bg = count_region(&scene, 0, 0, W, H, |r, g, b| r > 200 && g > 170 && b < 90);
    let blue_ink = count_region(&scene, 0, 0, W, H, |r, _g, b| b > 170 && r < 100);
    let red_strike = count_region(&scene, 0, 0, W, H, |r, g, b| r > 180 && g < 90 && b < 100);
    assert!(
        yellow_bg > 150,
        "missing yellow span background: {yellow_bg}"
    );
    assert!(
        blue_ink > 30,
        "missing blue underlined span pixels: {blue_ink}"
    );
    assert!(
        red_strike > 10,
        "missing red strikethrough pixels: {red_strike}"
    );
}

/// `text_input` and `text_area` render caller-provided `.spans(...)` alongside
/// live caret and selection decorations.
#[test]
fn editable_fields_with_styled_spans() {
    const W: u32 = 500;
    const H: u32 = 260;

    let input_state = TextFieldState::new("Assign @alex #urgent");
    let input_spans = vec![
        StyledSpan::new(
            7..12,
            SpanStyle::new()
                .color(Color::srgb(0.08, 0.25, 0.7))
                .background(Color::srgb(0.8, 0.9, 1.0))
                .weight(FontWeight::Bold),
        ),
        StyledSpan::new(
            13..20,
            SpanStyle::new()
                .color(Color::srgb(0.85, 0.15, 0.2))
                .underline_color(Color::srgb(0.85, 0.15, 0.2)),
        ),
    ];

    let code = "fn greet(name: &str) {\n    println!(\"Hello, {}\", name);\n}";
    let area_state = TextFieldState::new(code);
    let area_spans = vec![
        StyledSpan::new(
            0..2,
            SpanStyle::new()
                .color(Color::srgb(0.65, 0.2, 0.85))
                .weight(FontWeight::Bold),
        ),
        StyledSpan::color(3..8, Color::srgb(0.1, 0.45, 0.9)),
        StyledSpan::color(36..47, Color::srgb(0.1, 0.6, 0.25)),
    ];

    let root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .height(H as f32)
                .padding(Space::Px(20.0))
                .column()
                .gap(Space::Px(16.0)),
        )
        .child(
            text_input(&input_state)
                .key("styled-input")
                .focused(true)
                .spans(input_spans)
                .build(),
        )
        .child(
            text_area(&area_state)
                .key("styled-area")
                .rows(4)
                .focused(true)
                .spans(area_spans)
                .build(),
        );

    let mut h = harness(W, H);
    let scene = h
        .render("styled_spans_editable_fields", root)
        .expect("render");
    let runs = scene.tree.generate_positioned_text(None);
    assert_eq!(
        runs.len(),
        2,
        "input and textarea should each emit one text run"
    );
    assert_eq!(runs[0].spans.len(), 2, "text_input should carry 2 spans");
    assert_eq!(runs[1].spans.len(), 3, "text_area should carry 3 spans");

    // Top half (text_input): light-blue mention chip + red #urgent tag.
    let mention_bg = count_region(&scene, 0, 0, W, 90, |r, g, b| b > 220 && g > 200 && r < 220);
    let red_tag = count_region(&scene, 0, 0, W, 90, |r, g, b| r > 170 && g < 90 && b < 90);
    assert!(
        mention_bg > 100,
        "text_input missing mention highlight bg: {mention_bg}"
    );
    assert!(
        red_tag > 20,
        "text_input missing red #urgent pixels: {red_tag}"
    );

    // Bottom half (text_area): purple `fn`, blue `greet`, green string literal.
    let purple_kw = count_region(&scene, 0, 80, W, H, |r, g, b| r > 130 && b > 170 && g < 110);
    let green_str = count_region(&scene, 0, 80, W, H, |r, g, b| g > 120 && r < 90 && b < 110);
    assert!(
        purple_kw > 15,
        "text_area missing purple keyword pixels: {purple_kw}"
    );
    assert!(
        green_str > 20,
        "text_area missing green string literal pixels: {green_str}"
    );
}
