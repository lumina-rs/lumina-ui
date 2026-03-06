//! Golden image tests for lumina-ui widgets.
//!
//! These tests render widgets to images and compare against golden references.
//!
//! # Running Tests
//!
//! ```bash
//! # Run all golden tests
//! cargo test --features golden-tests --test golden_tests
//!
//! # Run specific test
//! cargo test --features golden-tests --test golden_tests button_primary
//!
//! # Update golden images (after visual review)
//! GOLDEN_UPDATE=1 cargo test --features golden-tests --test golden_tests
//! ```
//!
//! # CI Configuration
//!
//! For CI environments without GPU, use software rendering:
//!
//! ```bash
//! LIBGL_ALWAYS_SOFTWARE=1 cargo test --features golden-tests --test golden_tests
//! ```

#![cfg(feature = "golden-tests")]

mod golden;

use golden::scenes;
use golden::WidgetTestHarness;

// =============================================================================
// Test Dimensions
// =============================================================================

/// Standard test dimensions for single widgets.
const WIDGET_WIDTH: u32 = 400;
const WIDGET_HEIGHT: u32 = 200;

/// Test dimensions for layouts and multi-widget scenes.
const LAYOUT_WIDTH: u32 = 600;
const LAYOUT_HEIGHT: u32 = 300;

/// Test dimensions for list widget scenes.
const LIST_WIDTH: u32 = 400;
const LIST_HEIGHT: u32 = 260;

// =============================================================================
// Button Tests
// =============================================================================

#[test]
fn button_primary() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_primary();
    let result = harness.render_and_compare("button_primary", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_primary': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_secondary() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_secondary();
    let result = harness.render_and_compare("button_secondary", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_secondary': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_ghost() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_ghost();
    let result = harness.render_and_compare("button_ghost", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_ghost': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_danger() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_danger();
    let result = harness.render_and_compare("button_danger", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_danger': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_variants() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_variants();
    let result = harness.render_and_compare("button_variants", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_variants': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_states() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_states();
    let result = harness.render_and_compare("button_states", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_states': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_focused() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_focused();
    let result = harness.render_and_compare("button_focused", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_focused': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_disabled() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_disabled();
    let result = harness.render_and_compare("button_disabled", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_disabled': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_danger_focused() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::button_danger_focused();
    let result = harness.render_and_compare("button_danger_focused", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'button_danger_focused': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Layout Tests
// =============================================================================

#[test]
fn layout_vstack() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(WIDGET_WIDTH, LAYOUT_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::layout_vstack();
    let result = harness.render_and_compare("layout_vstack", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_vstack': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_hstack_spacer() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::layout_hstack_spacer();
    let result = harness.render_and_compare("layout_hstack_spacer", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_hstack_spacer': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_form() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::layout_form();
    let result = harness.render_and_compare("layout_form", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_form': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// List Tests
// =============================================================================

#[test]
fn list_basic() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::list_basic();
    let result = harness.render_and_compare("list_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'list_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn list_with_selection() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::list_with_selection();
    let result = harness.render_and_compare("list_with_selection", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'list_with_selection': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn list_striped() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::list_striped();
    let result = harness.render_and_compare("list_striped", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'list_striped': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn list_dark() {
    let mut harness = pollster::block_on(
        WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT)
    ).expect("Failed to create test harness");

    let view = scenes::list_dark();
    let result = harness.render_and_compare("list_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'list_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}
