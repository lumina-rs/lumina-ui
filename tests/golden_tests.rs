//! Golden image tests for lumina-ui widgets.
//!
//! These tests render widgets to images and compare against golden references.
//!
//! # Running Tests
//!
//! ```bash
//! # Run all golden tests
//! cargo test --features testing --test golden_tests
//!
//! # Run specific test
//! cargo test --features testing --test golden_tests button_primary
//!
//! # Update golden images (after visual review)
//! UPDATE_GOLDEN=1 cargo test --features testing --test golden_tests
//! ```
//!
//! # CI Configuration
//!
//! For CI environments without GPU, use software rendering:
//!
//! ```bash
//! LIBGL_ALWAYS_SOFTWARE=1 cargo test --features testing --test golden_tests
//! ```

#![cfg(feature = "testing")]

mod golden;

use golden::WidgetTestHarness;
use golden::scenes;
use lumina::{ColorScheme, GlassVariant};

// =============================================================================
// Glass Workshop Tests
// =============================================================================

/// Glass workshop goldens render at scene-frame size (`SCENE_W`×`SCENE_H`),
/// ignoring the canvas chrome around it.
const WORKSHOP_WIDTH: u32 = 400;
const WORKSHOP_HEIGHT: u32 = 300;

/// Shared body for the workshop goldens — same harness + assert shape as
/// every other test in this file, parameterized on the scene view.
fn glass_workshop_golden(name: &str, view: lumina::View) {
    // The workshop app is built with `.scroll(false)`.
    let mut harness = pollster::block_on(WidgetTestHarness::new(WORKSHOP_WIDTH, WORKSHOP_HEIGHT))
        .expect("Failed to create test harness")
        .scroll(false);

    let result = harness
        .render_and_compare(name, view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for '{}': {:.2}% different ({} pixels, max error: {})",
        name,
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn glass_workshop_default() {
    glass_workshop_golden("glass_workshop_default", scenes::glass_workshop_default());
}

#[test]
fn glass_workshop_rotated() {
    glass_workshop_golden("glass_workshop_rotated", scenes::glass_workshop_rotated());
}

#[test]
fn glass_workshop_selected() {
    glass_workshop_golden("glass_workshop_selected", scenes::glass_workshop_selected());
}

#[test]
fn glass_workshop_preset_glass_clear() {
    use lumina::backend::materials::Material;
    glass_workshop_golden(
        "glass_workshop_preset_glass_clear",
        scenes::glass_workshop_preset(Material::glass(GlassVariant::Clear, ColorScheme::Light)),
    );
}

#[test]
fn glass_workshop_preset_glass_regular() {
    use lumina::backend::materials::Material;
    glass_workshop_golden(
        "glass_workshop_preset_glass_regular",
        scenes::glass_workshop_preset(Material::glass(GlassVariant::Regular, ColorScheme::Light)),
    );
}

#[test]
fn glass_workshop_preset_glass_regular_dark() {
    use lumina::backend::materials::Material;
    glass_workshop_golden(
        "glass_workshop_preset_glass_regular_dark",
        scenes::glass_workshop_preset(Material::glass(GlassVariant::Regular, ColorScheme::Dark)),
    );
}

#[test]
fn glass_workshop_preset_liquid_glass_lens() {
    use lumina::backend::materials::Material;
    glass_workshop_golden(
        "glass_workshop_preset_liquid_glass_lens",
        scenes::glass_workshop_preset(Material::liquid_glass_lens()),
    );
}

#[test]
fn glass_workshop_preset_holographic() {
    use lumina::backend::materials::Material;
    glass_workshop_golden(
        "glass_workshop_preset_holographic",
        scenes::glass_workshop_preset(Material::holographic()),
    );
}

#[test]
fn glass_workshop_backdrop_image() {
    glass_workshop_golden(
        "glass_workshop_backdrop_image",
        scenes::glass_workshop_backdrop_image(),
    );
}

// =============================================================================
// Typography Tests
// =============================================================================

const TYPOGRAPHY_WIDTH: u32 = 760;
const TYPOGRAPHY_HEIGHT: u32 = 320;

/// Renders the scene `build` returns. It builds after the harness installs
/// its ambient theme, so a scene that sets its own theme is the one whose
/// tokens the tree resolves against.
fn typography_golden(name: &str, build: impl FnOnce() -> lumina::View) {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(TYPOGRAPHY_WIDTH, TYPOGRAPHY_HEIGHT))
            .expect("Failed to create test harness");
    let result = harness
        .render_and_compare(name, build())
        .expect("Failed to render and compare");
    assert!(
        result.matches,
        "Golden image mismatch for '{}': {:.2}% different ({} pixels, max error: {})",
        name,
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn typography_ramp() {
    typography_golden("typography_ramp", scenes::typography_ramp);
}

#[test]
fn typography_ramp_compact() {
    typography_golden("typography_ramp_compact", scenes::typography_compact);
}

#[test]
fn typography_aqua() {
    typography_golden("typography_aqua", || {
        scenes::typography_in(lumina_ui::theme::AquaTheme::new())
    });
}

#[test]
fn typography_vista() {
    typography_golden("typography_vista", || {
        scenes::typography_in(lumina_ui::theme::VistaTheme::new())
    });
}

#[test]
fn typography_ember() {
    typography_golden("typography_ember", || {
        scenes::typography_in(lumina_ui::theme::EmberTheme::new())
    });
}

#[test]
fn typography_solstice() {
    typography_golden("typography_solstice", || {
        scenes::typography_in(lumina_ui::theme::SolsticeTheme::new())
    });
}

#[test]
fn typography_breeze() {
    typography_golden("typography_breeze", || {
        scenes::typography_in(lumina_ui::theme::BreezeTheme::new())
    });
}

#[test]
fn typography_breeze_dark() {
    typography_golden("typography_breeze_dark", || {
        scenes::typography_in(lumina_ui::theme::BreezeTheme::dark())
    });
}
