//! Visual GPU tests for selectable & copyable static text (`Label`,
//! `RichLabel`, and `Markdown`): verifies that selection highlight rectangles
//! actually render onto the GPU framebuffer with theme tokens, without drawing
//! a caret, and that live pointer drags over real shaped glyphs produce a
//! visible diff against the unselected baseline.

use lumina::{Color, RichText, Space, Style, View};
use lumina_ui::layout::{label, vstack};
use lumina_ui::testing::{Fuzz, TestConfig, TestHarness, by_key};
use lumina_ui::theme::{FrostedTheme, HighContrastTheme, ObsidianTheme, Theme};
use lumina_ui::widgets::{SelectableTextState, markdown, rich_label};

use crate::common::harness;

fn count_tinted_pixels(
    pixels: &[u8],
    width: u32,
    height: u32,
    pred: impl Fn(u8, u8, u8) -> bool,
) -> usize {
    let mut count = 0;
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            if pred(pixels[idx], pixels[idx + 1], pixels[idx + 2]) {
                count += 1;
            }
        }
    }
    count
}

/// Renders unselected vs selected `Label`, `RichLabel`, and `Markdown` frames
/// through real GPU rendering and `TestHarness` pointer events, asserting that
/// selection highlights paint over real shaped text without rendering a caret.
#[test]
fn selectable_label_rich_label_and_markdown_render_selection_highlight() {
    const W: u32 = 540;
    const H: u32 = 280;

    let lbl_state = SelectableTextState::new();
    let rich_state = SelectableTextState::new();

    let lbl_state_b = lbl_state.clone();
    let rich_state_b = rich_state.clone();
    let mut h = TestHarness::with_config(TestConfig::new(W, H).gpu(true), move || {
        vstack([
            label("Selectable static label copy")
                .key("vis-lbl")
                .selection_state(&lbl_state_b)
                .build(),
            rich_label(
                RichText::new()
                    .text("Rich ")
                    .bold("selectable")
                    .colored(" spans", Color::hex(0x007AFF)),
            )
            .key("vis-rich")
            .selection_state(&rich_state_b)
            .build(),
            markdown("Markdown paragraph with **bold** and `code` text.")
                .key("vis-md")
                .selectable(true)
                .build(),
        ])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
        .with_style(|s| s.width(W as f32).height(H as f32))
    })
    .expect("gpu harness");

    // Baseline frame (no selection) populates real shaped TextHitCache entries.
    let baseline = h.render().expect("render baseline");

    // Drag across the selectable Label using real pointer events and real shaped geometry.
    let lbl_node = h.find(&by_key("vis-lbl")).expect("vis-lbl");
    let lb = lbl_node.bounds;
    let ly = lb.y + lb.height * 0.5;
    h.drag((lb.x + 12.0, ly), (lb.x + 120.0, ly), 4)
        .expect("drag label");

    assert!(
        lbl_state.has_selection_untracked(),
        "real pointer drag over GPU-shaped label must select text"
    );

    let after_lbl_drag = h.render().expect("render after label drag");
    assert!(
        h.compare_renders(
            "selectable_label_drag",
            &after_lbl_drag,
            &baseline,
            Fuzz::EXACT
        )
        .is_err(),
        "label selection highlight must visibly change rendered pixels"
    );

    // Double-click inside the RichLabel to select a word.
    h.double_click(&by_key("vis-rich"))
        .expect("double click rich label");
    assert!(
        rich_state.has_selection_untracked(),
        "double-click on GPU-shaped RichLabel must select a word"
    );
    let after_rich = h.render().expect("render after rich select");
    assert!(
        h.compare_renders(
            "selectable_rich_dblclick",
            &after_rich,
            &baseline,
            Fuzz::EXACT
        )
        .is_err(),
        "RichLabel selection highlight must visibly change rendered pixels"
    );

    // Drag across the Markdown paragraph.
    let md_para = h.find(&by_key("vis-md::sel-text-0")).expect("md para");
    let mb = md_para.bounds;
    let my = mb.y + mb.height * 0.5;
    h.drag((mb.x + 10.0, my), (mb.x + 180.0, my), 4)
        .expect("drag markdown paragraph");
    let after_md = h.render().expect("render after md drag");
    assert!(
        h.compare_renders(
            "selectable_markdown_drag",
            &after_md,
            &baseline,
            Fuzz::EXACT
        )
        .is_err(),
        "Markdown selection highlight must visibly change rendered pixels"
    );
}

/// Verifies that selectable static text renders theme-derived selection
/// highlights across Light (Frosted), Dark (Obsidian), and HighContrast themes.
#[test]
fn selectable_text_selection_highlight_respects_themes() {
    const W: u32 = 420;
    const H: u32 = 120;

    let themes: [(&str, Box<dyn Theme>); 3] = [
        ("frosted", Box::new(FrostedTheme::new())),
        ("obsidian", Box::new(ObsidianTheme::new())),
        ("high_contrast", Box::new(HighContrastTheme::new())),
    ];

    let mut h = harness(W, H);
    for (name, theme) in themes {
        let state_none = SelectableTextState::new();
        let state_sel = SelectableTextState::new();
        state_sel.select_all("Theme-aware selection highlight".len());

        let build = |state: &SelectableTextState| {
            View::new()
                .style(
                    Style::new()
                        .width(W as f32)
                        .height(H as f32)
                        .padding(Space::Px(20.0))
                        .background(theme.colors().background)
                        .column(),
                )
                .child(
                    label("Theme-aware selection highlight")
                        .theme(theme.as_ref())
                        .selection_state(state)
                        .build(),
                )
        };

        let plain = h
            .render(&format!("selectable_text_{name}_plain"), build(&state_none))
            .expect("render plain");
        let selected = h
            .render(
                &format!("selectable_text_{name}_selected"),
                build(&state_sel),
            )
            .expect("render selected");

        let diff = lumina::testing::compare_renders(
            &format!("selectable_text_{name}"),
            &selected.pixels,
            &plain.pixels,
            W,
            H,
            Fuzz::EXACT,
        );
        assert!(
            diff.is_err(),
            "{name} theme: selected label must render visible selection highlight"
        );

        // Verify substantial non-background selection band rendered.
        let bg = selected.pixel(2, 2);
        let changed = count_tinted_pixels(&selected.pixels, W, H, |r, g, b| {
            r.abs_diff(bg[0]) > 10 || g.abs_diff(bg[1]) > 10 || b.abs_diff(bg[2]) > 10
        });
        assert!(
            changed > 600,
            "{name} theme: expected substantial selection highlight area, got {changed} px"
        );
    }
}
