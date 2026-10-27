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
// Test Dimensions
// =============================================================================

/// Test dimensions for inspector panel.
const INSPECTOR_WIDTH: u32 = 280;
const INSPECTOR_HEIGHT: u32 = 600;
const INSPECTOR_NARROW_HEIGHT: u32 = 400;
const INSPECTOR_TAB_HEIGHT: u32 = 500;

/// Test dimensions for menu widgets.
const MENU_WIDTH: u32 = 300;
const MENU_FULL_HEIGHT: u32 = 350;

// =============================================================================
// Inspector Panel Tests
// =============================================================================

#[test]
fn inspector_panel() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(INSPECTOR_WIDTH, INSPECTOR_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::inspector_panel();
    let result = harness
        .render_and_compare("inspector_panel", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'inspector_panel': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn inspector_panel_light() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(INSPECTOR_WIDTH, INSPECTOR_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::inspector_panel_light();
    let result = harness
        .render_and_compare("inspector_panel_light", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'inspector_panel_light': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn inspector_empty() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(
        INSPECTOR_WIDTH,
        INSPECTOR_NARROW_HEIGHT,
    ))
    .expect("Failed to create test harness");

    let view = scenes::inspector_empty();
    let result = harness
        .render_and_compare("inspector_empty", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'inspector_empty': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn inspector_style_tab() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(
        INSPECTOR_WIDTH,
        INSPECTOR_TAB_HEIGHT,
    ))
    .expect("Failed to create test harness");

    let view = scenes::inspector_style_tab();
    let result = harness
        .render_and_compare("inspector_style_tab", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'inspector_style_tab': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn inspector_state_tab() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(
        INSPECTOR_WIDTH,
        INSPECTOR_TAB_HEIGHT,
    ))
    .expect("Failed to create test harness");

    let view = scenes::inspector_state_tab();
    let result = harness
        .render_and_compare("inspector_state_tab", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'inspector_state_tab': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn inspector_search() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(
        INSPECTOR_WIDTH,
        INSPECTOR_TAB_HEIGHT,
    ))
    .expect("Failed to create test harness");

    let view = scenes::inspector_search();
    let result = harness
        .render_and_compare("inspector_search", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'inspector_search': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// High Contrast Theme Tests
// =============================================================================

/// Test dimensions for high contrast widget scenes.
const HC_WIDTH: u32 = 500;
const HC_HEIGHT: u32 = 250;

#[test]
fn hc_buttons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(HC_WIDTH, HC_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::hc_buttons();
    let result = harness
        .render_and_compare("hc_buttons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'hc_buttons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn hc_form_controls() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(HC_WIDTH, 300))
        .expect("Failed to create test harness");

    let view = scenes::hc_form_controls();
    let result = harness
        .render_and_compare("hc_form_controls", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'hc_form_controls': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn hc_inputs() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(HC_WIDTH, HC_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::hc_inputs();
    let result = harness
        .render_and_compare("hc_inputs", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'hc_inputs': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn hc_tabs_progress() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(HC_WIDTH, 300))
        .expect("Failed to create test harness");

    let view = scenes::hc_tabs_progress();
    let result = harness
        .render_and_compare("hc_tabs_progress", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'hc_tabs_progress': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn hc_panel() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(HC_WIDTH, HC_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::hc_panel();
    let result = harness
        .render_and_compare("hc_panel", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'hc_panel': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn hc_menu() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_WIDTH, MENU_FULL_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::hc_menu();
    let result = harness
        .render_and_compare("hc_menu", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'hc_menu': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn hc_dialog() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(HC_WIDTH, 300))
        .expect("Failed to create test harness");

    let view = scenes::hc_dialog();
    let result = harness
        .render_and_compare("hc_dialog", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'hc_dialog': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Aqua Theme
// =============================================================================

#[test]
fn aqua_buttons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(600, 240))
        .expect("Failed to create test harness");

    let view = scenes::aqua_buttons();
    let result = harness
        .render_and_compare("aqua_buttons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'aqua_buttons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn aqua_widgets() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(480, 420))
        .expect("Failed to create test harness");

    let view = scenes::aqua_widgets();
    let result = harness
        .render_and_compare("aqua_widgets", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'aqua_widgets': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn aqua_graphite_buttons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(440, 120))
        .expect("Failed to create test harness");

    let view = scenes::aqua_graphite_buttons();
    let result = harness
        .render_and_compare("aqua_graphite_buttons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'aqua_graphite_buttons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn aqua_button_truncated() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(400, 180))
        .expect("Failed to create test harness");

    let view = scenes::aqua_button_truncated();
    let result = harness
        .render_and_compare("aqua_button_truncated", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'aqua_button_truncated': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Profiler Panel
// =============================================================================

/// Test dimensions for profiler panel.
const PROFILER_WIDTH: u32 = 320;
const PROFILER_HEIGHT: u32 = 600;

#[test]
fn profiler_panel() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(PROFILER_WIDTH, PROFILER_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::profiler_panel();
    let result = harness
        .render_and_compare("profiler_panel", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'profiler_panel': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn profiler_panel_selected() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(PROFILER_WIDTH, PROFILER_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::profiler_panel_selected();
    let result = harness
        .render_and_compare("profiler_panel_selected", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'profiler_panel_selected': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Vista Theme
// =============================================================================

#[test]
fn vista_buttons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(560, 200))
        .expect("Failed to create test harness");

    let view = scenes::vista_buttons();
    let result = harness
        .render_and_compare("vista_buttons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'vista_buttons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn vista_widgets() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(460, 420))
        .expect("Failed to create test harness");

    let view = scenes::vista_widgets();
    let result = harness
        .render_and_compare("vista_widgets", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'vista_widgets': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn vista_glass() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(460, 260))
        .expect("Failed to create test harness");

    let view = scenes::vista_glass();
    let result = harness
        .render_and_compare("vista_glass", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'vista_glass': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn vista_list_selection() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(320, 160))
        .expect("Failed to create test harness");

    let view = scenes::vista_list_selection();
    let result = harness
        .render_and_compare("vista_list_selection", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'vista_list_selection': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn vista_graphite_buttons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(420, 110))
        .expect("Failed to create test harness");

    let view = scenes::vista_graphite_buttons();
    let result = harness
        .render_and_compare("vista_graphite_buttons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'vista_graphite_buttons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Breeze Theme
// =============================================================================

#[test]
fn breeze_buttons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(560, 200))
        .expect("Failed to create test harness");

    let view = scenes::breeze_buttons();
    let result = harness
        .render_and_compare("breeze_buttons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'breeze_buttons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn breeze_widgets() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(460, 420))
        .expect("Failed to create test harness");

    let view = scenes::breeze_widgets();
    let result = harness
        .render_and_compare("breeze_widgets", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'breeze_widgets': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn breeze_dark_widgets() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(460, 420))
        .expect("Failed to create test harness");

    let view = scenes::breeze_dark_widgets();
    let result = harness
        .render_and_compare("breeze_dark_widgets", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'breeze_dark_widgets': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn breeze_list_selection() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(320, 160))
        .expect("Failed to create test harness");

    let view = scenes::breeze_list_selection();
    let result = harness
        .render_and_compare("breeze_list_selection", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'breeze_list_selection': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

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

// =============================================================================
// Starter Example
// =============================================================================

/// The starter example is the crate's front door: the file a newcomer copies.
/// It is included here so that a change to a default which would leave that
/// screen looking wrong fails a test instead of shipping.
#[allow(dead_code)]
#[path = "../examples/starter.rs"]
mod starter;

#[test]
fn starter_screen() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(900, 620))
        .expect("Failed to create test harness");

    let name = lumina_ui::TextFieldState::new("Nightly archive");
    let destination = lumina_ui::TextFieldState::new("/srv/backups");
    let schedule = lumina_ui::TextFieldState::new("Daily at 02:00");
    let verify = lumina::Signal::new(true);

    let result = harness
        .render_and_compare(
            "starter_screen",
            starter::screen(&name, &destination, &schedule, &verify),
        )
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'starter_screen': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}
