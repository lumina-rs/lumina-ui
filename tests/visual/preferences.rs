//! Display preferences: system `text_scale` and `accent_color` cascading
//! through `ThemeContext`, `TypeScale`, and rendered controls, while keeping
//! `HighContrastTheme` WCAG AAA colours intact under increased contrast.

use lumina::{Color, ContrastPreference, Signal, Space, SystemPreferences, View};
use lumina_ui::layout::{label, vstack};
use lumina_ui::theme::{
    FrostedTheme, HighContrastTheme, ObsidianTheme, TextTier, Theme, ThemeContext,
    high_contrast_palette as hc,
};
use lumina_ui::widgets::{ButtonVariant, button, checkbox, slider, toggle};

use crate::common::inspect::{assert_reads, bounds, srgb, style, text_view};
use crate::common::{Rendered, harness, scenes};

const WIDTH: u32 = 480;
const HEIGHT: u32 = 260;

/// Vivid magenta far from Frosted's `#0066D6` blue and HighContrast's `#004499`.
const OS_ACCENT: Color = Color::hex(0xD946EF);

fn controls_scene() -> View {
    let enabled = Signal::new(true);
    let value = Signal::new(60.0f32);
    scenes::center_in_frame(
        vstack([
            label("Preferences Title").title().build(),
            label("Body copy scales with system text size.")
                .body()
                .build(),
            button("Primary Action")
                .variant(ButtonVariant::Primary)
                .build(),
            toggle(&enabled, "Accent Toggle").build(),
            checkbox(true, "Accent Checkbox").build(),
            slider(&value).build().with_style(|s| s.width(220.0)),
        ])
        .gap(Space::Md)
        .build(),
    )
}

fn button_center_pixel(scene: &Rendered, label_text: &str) -> [u8; 4] {
    let id = text_view(&scene.tree, label_text);
    let b = bounds(&scene.tree, id);
    // Sample near the left padding of the button (clear of the centered label glyphs).
    scene.pixel((b.x + 6.0) as u32, (b.y + b.height / 2.0) as u32)
}

/// `text_scale: 1.5` enlarges rendered `TypeScale` font sizes, line heights,
/// and laid-out text boxes cleanly across tiered labels.
#[test]
fn text_scale_enlarges_rendered_typography_and_layout() {
    let mut harness = harness(WIDTH, HEIGHT);

    harness.set_preferences(SystemPreferences::default());
    ThemeContext::set_current(ThemeContext::system());
    let base = harness
        .render("prefs_text_scale_100", controls_scene())
        .expect("render 1.0x");

    harness.reset_interaction_state();
    harness.set_preferences(SystemPreferences::new().with_text_scale(1.5));
    ThemeContext::set_current(ThemeContext::system());
    let scaled = harness
        .render("prefs_text_scale_150", controls_scene())
        .expect("render 1.5x");

    let base_runs = base.tree.generate_positioned_text(None);
    let scaled_runs = scaled.tree.generate_positioned_text(None);

    for (text, tier) in [
        ("Preferences Title", TextTier::Title),
        ("Body copy scales with system text size.", TextTier::Body),
    ] {
        let r1 = base_runs
            .iter()
            .find(|r| r.text == text)
            .expect("base text run");
        let r2 = scaled_runs
            .iter()
            .find(|r| r.text == text)
            .expect("scaled text run");
        let expected_base = FrostedTheme::new().text_style(tier);
        assert_eq!(r1.font_size, expected_base.size, "{text} at 1.0x");
        assert!(
            (r2.font_size - r1.font_size * 1.5).abs() < 1e-3,
            "{text} font size scaled 1.5x: {} vs {}",
            r2.font_size,
            r1.font_size
        );
        assert!(
            (r2.line_height - r1.line_height * 1.5).abs() < 1e-3,
            "{text} line height scaled 1.5x: {} vs {}",
            r2.line_height,
            r1.line_height
        );

        let b1 = bounds(&base.tree, r1.view_id);
        let b2 = bounds(&scaled.tree, r2.view_id);
        assert!(
            b2.height > b1.height * 1.35,
            "{text} layout box grew vertically: {b1:?} -> {b2:?}"
        );
        assert!(
            b2.width > b1.width * 1.35,
            "{text} layout box grew horizontally: {b1:?} -> {b2:?}"
        );
    }

    assert_ne!(
        base.pixels, scaled.pixels,
        "1.5x text scale must change the rendered frame"
    );
}

/// `accent_color` re-tints `ThemeContext::system()` controls in both the tree
/// and the rendered GPU pixels, leaves named themes untouched until they opt
/// in, and never overrides `HighContrastTheme` under increased contrast.
#[test]
fn accent_color_retints_system_controls_and_preserves_high_contrast() {
    let mut harness = harness(WIDTH, HEIGHT);

    // 1. ThemeContext::system() adopts OS accent on primary button pixels.
    harness.set_preferences(SystemPreferences::new().with_accent_color(Some(OS_ACCENT)));
    ThemeContext::set_current(ThemeContext::system());
    let accented = harness
        .render("prefs_accent_system", controls_scene())
        .expect("render accented system");

    let primary_id = text_view(&accented.tree, "Primary Action");
    assert_eq!(
        style(&accented.tree, primary_id).background,
        OS_ACCENT,
        "system() primary button adopts OS accent"
    );
    assert_reads(
        button_center_pixel(&accented, "Primary Action"),
        srgb(OS_ACCENT),
        1.5,
        "rendered system() primary button fill matches OS accent",
    );

    // 2. Named theme keeps its designed accent by default.
    harness.reset_interaction_state();
    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));
    let named = harness
        .render("prefs_accent_named_default", controls_scene())
        .expect("render named default");
    let frosted_accent = FrostedTheme::new().colors().primary;
    let named_btn = text_view(&named.tree, "Primary Action");
    assert_eq!(
        style(&named.tree, named_btn).background,
        frosted_accent,
        "named theme keeps its designed accent by default"
    );
    assert_reads(
        button_center_pixel(&named, "Primary Action"),
        srgb(frosted_accent),
        1.5,
        "rendered named theme button keeps Frosted accent",
    );

    // 3. Named theme opts in with .follow_system_accent(true).
    harness.reset_interaction_state();
    ThemeContext::set_current(
        ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()).follow_system_accent(true),
    );
    let opted_in = harness
        .render("prefs_accent_named_opt_in", controls_scene())
        .expect("render named opt-in");
    let opted_btn = text_view(&opted_in.tree, "Primary Action");
    assert_eq!(
        style(&opted_in.tree, opted_btn).background,
        OS_ACCENT,
        "named theme with follow_system_accent(true) adopts OS accent"
    );

    // 4. Increased contrast on ThemeContext::system() protects HighContrastTheme.
    harness.reset_interaction_state();
    harness.set_preferences(
        SystemPreferences::new()
            .with_contrast(ContrastPreference::More)
            .with_accent_color(Some(OS_ACCENT)),
    );
    ThemeContext::set_current(ThemeContext::system());
    let hc_scene = harness
        .render("prefs_accent_high_contrast", controls_scene())
        .expect("render high contrast with OS accent");

    let hc_btn = text_view(&hc_scene.tree, "Primary Action");
    let expected_hc = HighContrastTheme::new().colors().primary;
    assert_eq!(expected_hc, hc::ACCENT);
    assert_eq!(
        style(&hc_scene.tree, hc_btn).background,
        hc::ACCENT,
        "HighContrastTheme ignores arbitrary OS accent to preserve WCAG AAA"
    );
    assert_reads(
        button_center_pixel(&hc_scene, "Primary Action"),
        srgb(hc::ACCENT),
        1.5,
        "rendered HighContrastTheme button stays hc::ACCENT",
    );
}
