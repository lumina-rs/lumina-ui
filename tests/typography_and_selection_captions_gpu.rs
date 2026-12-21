//! GPU `TestHarness::new_gpu` verification for selected-row caption contrast.
//!
//! Renders a `list_view` containing both `Label::caption()` and
//! `RichLabel::caption()` over a dark-blue selection fill, clicks the row via
//! `TestHarness`, checks `FidelityReport::is_complete()`, confirms rendered
//! pixels change, and verifies bright high-contrast glyph pixels appear inside
//! both caption bounds on the selected row.

#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use lumina::{Color, RichText};
use lumina_ui::prelude::*;
use lumina_ui::testing::{Fuzz, TestConfig, TestError, TestHarness, by_text};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};

#[test]
fn gpu_selected_row_captions_render_high_contrast_pixels() -> Result<(), TestError> {
    let selected_bg = Color::hex(0x143366);
    let light = FrostedTheme::with_accent(selected_bg);

    let list_state = ListState::new();
    let items = vec![ListItem::new(1, "Primary Item".to_string())];
    let ls = list_state.clone();
    let ctx = ThemeContext::new(light, ObsidianTheme::new());

    let mut harness =
        TestHarness::with_config(TestConfig::new(420, 140).theme(ctx).gpu(true), move || {
            let ls_ref = ls.clone();
            vstack([list_view(&ls_ref, items.clone(), |title, _sel| {
                vstack([
                    label(title).build(),
                    hstack([
                        label("Label Caption").caption().build(),
                        rich_label(RichText::new().text("Rich Caption"))
                            .caption()
                            .build(),
                    ])
                    .gap(Space::Md)
                    .build(),
                ])
                .gap(Space::Xs)
                .build()
            })
            .item_height(64.0)
            .viewport_height(100.0)
            .build()])
            .padding(Space::Md)
            .build()
            .with_style(|s| s.width(420.0).height(140.0).background(Color::WHITE))
        })?;

    harness.settle_animations()?;
    let before = harness.render()?;
    assert!(
        before.fidelity().is_complete(),
        "unselected frame dropped/degraded content: {}",
        before.fidelity()
    );

    let target = harness.find(&by_text("Primary Item"))?.bounds;
    harness.click_at(
        target.x + target.width * 0.5,
        target.y + target.height * 0.5,
    )?;
    harness.run_until_idle(Duration::from_secs(2))?;
    assert!(list_state.selection.get().is_selected(1));

    let after = harness.render()?;
    assert!(
        after.fidelity().is_complete(),
        "selected frame dropped/degraded content: {}",
        after.fidelity()
    );
    assert!(
        harness
            .compare_renders(
                "selected_row_captions_changed",
                &after,
                &before,
                Fuzz::EXACT
            )
            .is_err(),
        "selecting row must visibly change rendered pixels"
    );

    // Sample pixels inside both caption boxes: bright light-ink glyph pixels
    // (luma > 180) must appear over the dark blue selection fill (#143366, R=20 G=51 B=102).
    for needle in ["Label Caption", "Rich Caption"] {
        let b = harness.find(&by_text(needle))?.bounds;
        let x0 = (b.x.floor().max(0.0) as u32).min(419);
        let y0 = (b.y.floor().max(0.0) as u32).min(139);
        let x1 = ((b.x + b.width).ceil().max(0.0) as u32).min(420);
        let y1 = ((b.y + b.height).ceil().max(0.0) as u32).min(140);
        let mut bright_glyph_pixels = 0usize;
        for y in y0..y1 {
            for x in x0..x1 {
                if let Some([r, g, b_ch, _]) = after.pixel(x, y) {
                    let luma =
                        (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b_ch) * 114) / 1000;
                    if luma > 175 {
                        bright_glyph_pixels += 1;
                    }
                }
            }
        }
        assert!(
            bright_glyph_pixels >= 12,
            "{needle}: expected >= 12 bright high-contrast glyph pixels over dark selection fill, got {bright_glyph_pixels} in bounds {b:?}"
        );
    }

    Ok(())
}
