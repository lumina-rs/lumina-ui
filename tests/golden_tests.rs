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

/// Standard test dimensions for single widgets.
const WIDGET_WIDTH: u32 = 400;
const WIDGET_HEIGHT: u32 = 200;

/// Test dimensions for layouts and multi-widget scenes.
const LAYOUT_WIDTH: u32 = 600;
const LAYOUT_HEIGHT: u32 = 300;

/// Test dimensions for the responsive grid scene (wide + narrow pane).
const GRID_WIDTH: u32 = 720;
const GRID_HEIGHT: u32 = 360;

/// Test dimensions for list widget scenes.
const LIST_WIDTH: u32 = 400;
const LIST_HEIGHT: u32 = 260;

/// Test dimensions for phase 3.9 widgets.
const TABS_WIDTH: u32 = 500;
const TABS_HEIGHT: u32 = 150;
const SELECT_WIDTH: u32 = 300;
const SELECT_HEIGHT: u32 = 200;
const TOAST_WIDTH: u32 = 500;
const TOAST_HEIGHT: u32 = 300;
const TREE_WIDTH: u32 = 400;
const TREE_HEIGHT: u32 = 350;
const PICKER_WIDTH: u32 = 250;
const PICKER_HEIGHT: u32 = 330;
const PICKER_ALPHA_WIDTH: u32 = 250;
const PICKER_ALPHA_HEIGHT: u32 = 355;

/// Test dimensions for table widgets.
const TABLE_WIDTH: u32 = 500;
const TABLE_HEIGHT: u32 = 300;

/// Test dimensions for split view widgets.
const SPLIT_WIDTH: u32 = 500;
const SPLIT_HEIGHT: u32 = 300;

/// Test dimensions for inspector panel.
const INSPECTOR_WIDTH: u32 = 280;
const INSPECTOR_HEIGHT: u32 = 600;
const INSPECTOR_NARROW_HEIGHT: u32 = 400;
const INSPECTOR_TAB_HEIGHT: u32 = 500;

/// Test dimensions for menu widgets.
const MENU_WIDTH: u32 = 300;
const MENU_HEIGHT: u32 = 250;
const MENU_FULL_HEIGHT: u32 = 350;
const MENU_BAR_WIDTH: u32 = 500;
const MENU_BAR_HEIGHT: u32 = 60;
/// Vertical menu bar: sidebar + content area.
const MENU_BAR_VERTICAL_WIDTH: u32 = 300;
const MENU_BAR_VERTICAL_HEIGHT: u32 = 200;

// =============================================================================
// Button Tests
// =============================================================================

/// A photograph the engine decodes, sized and cropped to a rounded tile —
/// the gallery-card case `image_bytes` exists for.
#[test]
fn image_bytes_card() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::image_bytes_card();
    let result = harness
        .render_and_compare("image_bytes_card", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'image_bytes_card': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

/// The same source letterboxed rather than cropped.
#[test]
fn image_bytes_contain() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::image_bytes_contain();
    let result = harness
        .render_and_compare("image_bytes_contain", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'image_bytes_contain': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn button_primary() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_primary();
    let result = harness
        .render_and_compare("button_primary", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_secondary();
    let result = harness
        .render_and_compare("button_secondary", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_ghost();
    let result = harness
        .render_and_compare("button_ghost", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_danger();
    let result = harness
        .render_and_compare("button_danger", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_variants();
    let result = harness
        .render_and_compare("button_variants", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_states();
    let result = harness
        .render_and_compare("button_states", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_focused();
    let result = harness
        .render_and_compare("button_focused", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_disabled();
    let result = harness
        .render_and_compare("button_disabled", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::button_danger_focused();
    let result = harness
        .render_and_compare("button_danger_focused", view)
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
// Disclosure Group Tests
// =============================================================================

#[test]
fn disclosure_collapsed() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::disclosure_collapsed();
    let result = harness
        .render_and_compare("disclosure_collapsed", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'disclosure_collapsed': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn disclosure_expanded() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::disclosure_expanded();
    let result = harness
        .render_and_compare("disclosure_expanded", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'disclosure_expanded': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn disclosure_focused() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::disclosure_focused();
    let result = harness
        .render_and_compare("disclosure_focused", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'disclosure_focused': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Checkbox Tests
// =============================================================================

#[test]
fn checkbox_checked() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::checkbox_checked();
    let result = harness
        .render_and_compare("checkbox_checked", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'checkbox_checked': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn checkbox_unchecked() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::checkbox_unchecked();
    let result = harness
        .render_and_compare("checkbox_unchecked", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'checkbox_unchecked': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn checkbox_states() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::checkbox_states();
    let result = harness
        .render_and_compare("checkbox_states", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'checkbox_states': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn checkbox_focused() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::checkbox_focused();
    let result = harness
        .render_and_compare("checkbox_focused", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'checkbox_focused': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn checkbox_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::checkbox_dark();
    let result = harness
        .render_and_compare("checkbox_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'checkbox_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Toggle Tests
// =============================================================================

#[test]
fn toggle_on() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toggle_on();
    let result = harness
        .render_and_compare("toggle_on", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toggle_on': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn toggle_off() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toggle_off();
    let result = harness
        .render_and_compare("toggle_off", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toggle_off': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn toggle_states() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toggle_states();
    let result = harness
        .render_and_compare("toggle_states", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toggle_states': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn toggle_focused() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toggle_focused();
    let result = harness
        .render_and_compare("toggle_focused", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toggle_focused': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn toggle_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toggle_dark();
    let result = harness
        .render_and_compare("toggle_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toggle_dark': {:.2}% different ({} pixels, max error: {})",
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(WIDGET_WIDTH, LAYOUT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::layout_vstack();
    let result = harness
        .render_and_compare("layout_vstack", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::layout_hstack_spacer();
    let result = harness
        .render_and_compare("layout_hstack_spacer", view)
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
fn layout_responsive_grid() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(GRID_WIDTH, GRID_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::layout_responsive_grid();
    let result = harness
        .render_and_compare("layout_responsive_grid", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_responsive_grid': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_page_container() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(LAYOUT_WIDTH, LAYOUT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::layout_page_container();
    let result = harness
        .render_and_compare("layout_page_container", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_page_container': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_form_single_column() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(GRID_WIDTH, GRID_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::layout_form_single_column();
    let result = harness
        .render_and_compare("layout_form_single_column", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_form_single_column': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_form_two_column() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(GRID_WIDTH, GRID_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::layout_form_two_column();
    let result = harness
        .render_and_compare("layout_form_two_column", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_form_two_column': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_sidebar_docked() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(820, 420))
        .expect("Failed to create test harness");

    let view = scenes::layout_sidebar_docked();
    let result = harness
        .render_and_compare("layout_sidebar_docked", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_sidebar_docked': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_sidebar_expanded() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(1200, 420))
        .expect("Failed to create test harness");

    let view = scenes::layout_sidebar_expanded();
    let result = harness
        .render_and_compare("layout_sidebar_expanded", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_sidebar_expanded': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_sidebar_compact() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(420, 640))
        .expect("Failed to create test harness");

    let view = scenes::layout_sidebar_compact();
    let result = harness
        .render_and_compare("layout_sidebar_compact", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_sidebar_compact': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_list_detail_wide() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(900, 420))
        .expect("Failed to create test harness");

    let view = scenes::layout_list_detail_wide();
    let result = harness
        .render_and_compare("layout_list_detail_wide", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_list_detail_wide': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_list_detail_compact_list() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(420, 640))
        .expect("Failed to create test harness");

    let view = scenes::layout_list_detail_compact_list();
    let result = harness
        .render_and_compare("layout_list_detail_compact_list", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_list_detail_compact_list': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_list_detail_compact_detail() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(420, 640))
        .expect("Failed to create test harness");

    let view = scenes::layout_list_detail_compact_detail();
    let result = harness
        .render_and_compare("layout_list_detail_compact_detail", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'layout_list_detail_compact_detail': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn content_empty_state() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(420, 340))
        .expect("Failed to create test harness");

    let view = scenes::content_empty_state();
    let result = harness
        .render_and_compare("content_empty_state", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'content_empty_state': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn content_skeleton() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(392, 360))
        .expect("Failed to create test harness");

    let view = scenes::content_skeleton();
    let result = harness
        .render_and_compare("content_skeleton", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'content_skeleton': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn content_error_state() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(420, 340))
        .expect("Failed to create test harness");

    let view = scenes::content_error_state();
    let result = harness
        .render_and_compare("content_error_state", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'content_error_state': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn layout_form() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(LAYOUT_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::layout_form();
    let result = harness
        .render_and_compare("layout_form", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::list_basic();
    let result = harness
        .render_and_compare("list_basic", view)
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
fn virtual_list_variable_extents() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::virtual_list_variable_extents();
    let result = harness
        .render_and_compare("virtual_list_variable_extents", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'virtual_list_variable_extents': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn list_with_selection() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::list_with_selection();
    let result = harness
        .render_and_compare("list_with_selection", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::list_striped();
    let result = harness
        .render_and_compare("list_striped", view)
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
    let mut harness = pollster::block_on(WidgetTestHarness::new(LIST_WIDTH, LIST_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::list_dark();
    let result = harness
        .render_and_compare("list_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'list_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Tabs Tests
// =============================================================================

#[test]
fn tabs_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TABS_WIDTH, TABS_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tabs_basic();
    let result = harness
        .render_and_compare("tabs_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tabs_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tabs_active_middle() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TABS_WIDTH, TABS_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tabs_active_middle();
    let result = harness
        .render_and_compare("tabs_active_middle", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tabs_active_middle': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tabs_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TABS_WIDTH, TABS_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tabs_dark();
    let result = harness
        .render_and_compare("tabs_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tabs_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Select Tests
// =============================================================================

#[test]
fn select_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(SELECT_WIDTH, SELECT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::select_basic();
    let result = harness
        .render_and_compare("select_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'select_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn select_placeholder() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(SELECT_WIDTH, SELECT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::select_placeholder();
    let result = harness
        .render_and_compare("select_placeholder", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'select_placeholder': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn select_open() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(SELECT_WIDTH, SELECT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::select_open();
    let result = harness
        .render_and_compare("select_open", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'select_open': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Toast Tests
// =============================================================================

#[test]
fn toast_variants() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOAST_WIDTH, TOAST_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toast_variants();
    let result = harness
        .render_and_compare("toast_variants", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toast_variants': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn toast_with_action() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOAST_WIDTH, WIDGET_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toast_with_action();
    let result = harness
        .render_and_compare("toast_with_action", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toast_with_action': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Tree View Tests
// =============================================================================

#[test]
fn tree_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TREE_WIDTH, TREE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tree_basic();
    let result = harness
        .render_and_compare("tree_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tree_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tree_with_selection() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TREE_WIDTH, TREE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tree_with_selection();
    let result = harness
        .render_and_compare("tree_with_selection", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tree_with_selection': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tree_with_actions() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TREE_WIDTH, TREE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tree_with_actions();
    let result = harness
        .render_and_compare("tree_with_actions", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tree_with_actions': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Color Picker Tests
// =============================================================================

#[test]
fn color_picker_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(PICKER_WIDTH, PICKER_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::color_picker_basic();
    let result = harness
        .render_and_compare("color_picker_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'color_picker_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn color_picker_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(PICKER_WIDTH, PICKER_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::color_picker_dark();
    let result = harness
        .render_and_compare("color_picker_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'color_picker_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn color_picker_alpha() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(
        PICKER_ALPHA_WIDTH,
        PICKER_ALPHA_HEIGHT,
    ))
    .expect("Failed to create test harness");

    let view = scenes::color_picker_alpha();
    let result = harness
        .render_and_compare("color_picker_alpha", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'color_picker_alpha': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn color_picker_alpha_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(
        PICKER_ALPHA_WIDTH,
        PICKER_ALPHA_HEIGHT,
    ))
    .expect("Failed to create test harness");

    let view = scenes::color_picker_alpha_dark();
    let result = harness
        .render_and_compare("color_picker_alpha_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'color_picker_alpha_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Menu Tests
// =============================================================================

#[test]
fn menu_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_WIDTH, MENU_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::menu_basic();
    let result = harness
        .render_and_compare("menu_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_highlighted() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_WIDTH, MENU_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::menu_highlighted();
    let result = harness
        .render_and_compare("menu_highlighted", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_highlighted': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_full() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_WIDTH, MENU_FULL_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::menu_full();
    let result = harness
        .render_and_compare("menu_full", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_full': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_aqua() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_WIDTH, MENU_FULL_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::menu_aqua();
    let result = harness
        .render_and_compare("menu_aqua", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_aqua': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_with_submenus() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_WIDTH, MENU_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::menu_with_submenus();
    let result = harness
        .render_and_compare("menu_with_submenus", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_with_submenus': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_WIDTH, MENU_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::menu_dark();
    let result = harness
        .render_and_compare("menu_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Menu Bar Tests
// =============================================================================

#[test]
fn menu_bar_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_BAR_WIDTH, MENU_BAR_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::menu_bar_basic();
    let result = harness
        .render_and_compare("menu_bar_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_bar_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_bar_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(MENU_BAR_WIDTH, MENU_BAR_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::menu_bar_dark();
    let result = harness
        .render_and_compare("menu_bar_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_bar_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_bar_vertical_icons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(
        MENU_BAR_VERTICAL_WIDTH,
        MENU_BAR_VERTICAL_HEIGHT,
    ))
    .expect("Failed to create test harness");

    let view = scenes::menu_bar_vertical_icons();
    let result = harness
        .render_and_compare("menu_bar_vertical_icons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_bar_vertical_icons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_bar_vertical_icons_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(
        MENU_BAR_VERTICAL_WIDTH,
        MENU_BAR_VERTICAL_HEIGHT,
    ))
    .expect("Failed to create test harness");

    let view = scenes::menu_bar_vertical_icons_dark();
    let result = harness
        .render_and_compare("menu_bar_vertical_icons_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_bar_vertical_icons_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Split View Tests
// =============================================================================

#[test]
fn split_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(SPLIT_WIDTH, SPLIT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::split_basic();
    let result = harness
        .render_and_compare("split_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'split_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn split_vertical() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(SPLIT_WIDTH, SPLIT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::split_vertical();
    let result = harness
        .render_and_compare("split_vertical", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'split_vertical': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn split_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(SPLIT_WIDTH, SPLIT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::split_dark();
    let result = harness
        .render_and_compare("split_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'split_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Table Tests
// =============================================================================

#[test]
fn table_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TABLE_WIDTH, TABLE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::table_basic();
    let result = harness
        .render_and_compare("table_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'table_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn table_with_selection() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TABLE_WIDTH, TABLE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::table_with_selection();
    let result = harness
        .render_and_compare("table_with_selection", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'table_with_selection': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn table_sorted() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TABLE_WIDTH, TABLE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::table_sorted();
    let result = harness
        .render_and_compare("table_sorted", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'table_sorted': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn table_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TABLE_WIDTH, TABLE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::table_dark();
    let result = harness
        .render_and_compare("table_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'table_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Dialog Tests
// =============================================================================

/// Test dimensions for navigation screens.
const NAV_WIDTH: u32 = 420;
const NAV_HEIGHT: u32 = 320;

#[test]
fn navigation_screen() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(NAV_WIDTH, NAV_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::navigation_screen();
    let result = harness
        .render_and_compare("navigation_screen", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'navigation_screen': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn navigation_screen_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(NAV_WIDTH, NAV_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::navigation_screen_dark();
    let result = harness
        .render_and_compare("navigation_screen_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'navigation_screen_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

/// Test dimensions for dialog widgets.
const DIALOG_WIDTH: u32 = 500;
const DIALOG_HEIGHT: u32 = 250;

#[test]
fn dialog_confirm() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DIALOG_WIDTH, DIALOG_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::dialog_confirm();
    let result = harness
        .render_and_compare("dialog_confirm", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'dialog_confirm': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn dialog_confirm_danger() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DIALOG_WIDTH, DIALOG_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::dialog_confirm_danger();
    let result = harness
        .render_and_compare("dialog_confirm_danger", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'dialog_confirm_danger': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn dialog_alert() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DIALOG_WIDTH, DIALOG_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::dialog_alert();
    let result = harness
        .render_and_compare("dialog_alert", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'dialog_alert': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn dialog_input() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DIALOG_WIDTH, DIALOG_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::dialog_input();
    let result = harness
        .render_and_compare("dialog_input", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'dialog_input': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn dialog_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DIALOG_WIDTH, DIALOG_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::dialog_dark();
    let result = harness
        .render_and_compare("dialog_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'dialog_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Icon Slot Tests
// =============================================================================

const ICON_SLOT_WIDTH: u32 = 400;
const ICON_SLOT_HEIGHT: u32 = 300;

#[test]
fn text_input_with_icons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(ICON_SLOT_WIDTH, ICON_SLOT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::text_input_with_icons();
    let result = harness
        .render_and_compare("text_input_with_icons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'text_input_with_icons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn text_fields_focused_empty() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(400, 220))
        .expect("Failed to create test harness");

    let view = scenes::text_fields_focused_empty();
    let result = harness
        .render_and_compare("text_fields_focused_empty", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'text_fields_focused_empty': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn text_area_resizable() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(400, 460))
        .expect("Failed to create test harness");

    let view = scenes::text_area_resizable();
    let result = harness
        .render_and_compare("text_area_resizable", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'text_area_resizable': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn text_area_wrapping() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(340, 460))
        .expect("Failed to create test harness");

    let view = scenes::text_area_wrapping();
    let result = harness
        .render_and_compare("text_area_wrapping", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'text_area_wrapping': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn password_fields() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(340, 300))
        .expect("Failed to create test harness");

    let view = scenes::password_fields();
    let result = harness
        .render_and_compare("password_fields", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'password_fields': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn dialog_with_icons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(550, 380))
        .expect("Failed to create test harness");

    let view = scenes::dialog_with_icons();
    let result = harness
        .render_and_compare("dialog_with_icons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'dialog_with_icons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tabs_with_icons() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(500, 150))
        .expect("Failed to create test harness");

    let view = scenes::tabs_with_icons();
    let result = harness
        .render_and_compare("tabs_with_icons", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tabs_with_icons': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn select_with_icon() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(ICON_SLOT_WIDTH, 200))
        .expect("Failed to create test harness");

    let view = scenes::select_with_icon();
    let result = harness
        .render_and_compare("select_with_icon", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'select_with_icon': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Icon Catalog Tests
// =============================================================================

/// Test dimensions for icon catalog scenes.
const ICONS_WIDTH: u32 = 700;
const ICONS_HEIGHT: u32 = 420;
const ICONS_SMALL_HEIGHT: u32 = 220;

#[test]
fn icons_chrome_and_actions() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(ICONS_WIDTH, ICONS_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::icons_chrome_and_actions();
    let result = harness
        .render_and_compare("icons_chrome_and_actions", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'icons_chrome_and_actions': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn icons_nav_status_view() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(ICONS_WIDTH, ICONS_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::icons_nav_status_view();
    let result = harness
        .render_and_compare("icons_nav_status_view", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'icons_nav_status_view': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn icons_file_media_text() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(ICONS_WIDTH, ICONS_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::icons_file_media_text();
    let result = harness
        .render_and_compare("icons_file_media_text", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'icons_file_media_text': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn icons_misc() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(ICONS_WIDTH, ICONS_SMALL_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::icons_misc();
    let result = harness
        .render_and_compare("icons_misc", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'icons_misc': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn icons_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(ICONS_WIDTH, ICONS_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::icons_dark();
    let result = harness
        .render_and_compare("icons_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'icons_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Drag and Drop Tests
// =============================================================================

const DRAG_WIDTH: u32 = 500;
const DRAG_HEIGHT: u32 = 200;

#[test]
fn drag_sources() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DRAG_WIDTH, DRAG_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::drag_sources();
    let result = harness
        .render_and_compare("drag_sources", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'drag_sources': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn drop_zones() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DRAG_WIDTH, DRAG_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::drop_zones();
    let result = harness
        .render_and_compare("drop_zones", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'drop_zones': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn drag_and_drop_full() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DRAG_WIDTH, 250))
        .expect("Failed to create test harness");

    let view = scenes::drag_and_drop_full();
    let result = harness
        .render_and_compare("drag_and_drop_full", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'drag_and_drop_full': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn drag_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(DRAG_WIDTH, DRAG_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::drag_dark();
    let result = harness
        .render_and_compare("drag_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'drag_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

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
// Shortcut Label Tests
// =============================================================================

const SHORTCUT_WIDTH: u32 = 400;
const SHORTCUT_HEIGHT: u32 = 80;

#[test]
fn shortcut_labels() {
    // Shortcut labels render per keyboard convention (⌘S vs Ctrl+S); pin to
    // the mac style the baselines were rendered with so the golden is
    // deterministic on any platform. Thread-local, so no cross-test leak.
    lumina::platform::set_mac_keyboard_conventions(Some(true));

    let mut harness = pollster::block_on(WidgetTestHarness::new(SHORTCUT_WIDTH, SHORTCUT_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::shortcut_labels();
    let result = harness
        .render_and_compare("shortcut_labels", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'shortcut_labels': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn shortcut_overlay_panel() {
    // See shortcut_labels: pin the convention the baselines use.
    lumina::platform::set_mac_keyboard_conventions(Some(true));

    let mut harness = pollster::block_on(WidgetTestHarness::new(500, 400))
        .expect("Failed to create test harness");

    let view = scenes::shortcut_overlay_panel();
    let result = harness
        .render_and_compare("shortcut_overlay_panel", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'shortcut_overlay_panel': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Tooltip Theme Tests
// =============================================================================

const TOOLTIP_WIDTH: u32 = 300;
const TOOLTIP_HEIGHT: u32 = 80;
const TOOLTIP_ARROW_HEIGHT: u32 = 100;

#[test]
fn tooltip_glass() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOOLTIP_WIDTH, TOOLTIP_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tooltip_glass();
    let result = harness
        .render_and_compare("tooltip_glass", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tooltip_glass': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tooltip_themed() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOOLTIP_WIDTH, TOOLTIP_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tooltip_themed();
    let result = harness
        .render_and_compare("tooltip_themed", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tooltip_themed': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tooltip_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOOLTIP_WIDTH, TOOLTIP_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::tooltip_dark();
    let result = harness
        .render_and_compare("tooltip_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tooltip_dark': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tooltip_with_arrow_down() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(TOOLTIP_WIDTH, TOOLTIP_ARROW_HEIGHT))
            .expect("Failed to create test harness");

    let view = scenes::tooltip_with_arrow_down();
    let result = harness
        .render_and_compare("tooltip_with_arrow_down", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tooltip_with_arrow_down': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tooltip_with_arrow_up() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(TOOLTIP_WIDTH, TOOLTIP_ARROW_HEIGHT))
            .expect("Failed to create test harness");

    let view = scenes::tooltip_with_arrow_up();
    let result = harness
        .render_and_compare("tooltip_with_arrow_up", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tooltip_with_arrow_up': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn tooltip_arrow_offset() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(TOOLTIP_WIDTH, TOOLTIP_ARROW_HEIGHT))
            .expect("Failed to create test harness");

    let view = scenes::tooltip_arrow_offset();
    let result = harness
        .render_and_compare("tooltip_arrow_offset", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'tooltip_arrow_offset': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Popover Theme Tests
// =============================================================================

#[test]
fn popover_panel_themed() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(300, 180))
        .expect("Failed to create test harness");

    let view = scenes::popover_panel_themed();
    let result = harness
        .render_and_compare("popover_panel_themed", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'popover_panel_themed': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn color_swatch_row() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(220, 80)).expect("Failed to create test harness");

    let view = scenes::color_swatch_row();
    let result = harness
        .render_and_compare("color_swatch_row", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'color_swatch_row': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn color_swatch_open() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(360, 420))
        .expect("Failed to create test harness");

    let view = scenes::color_swatch_open();
    let result = harness
        .render_and_compare("color_swatch_open", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'color_swatch_open': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn xy_pad_positions() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(480, 180))
        .expect("Failed to create test harness");

    let view = scenes::xy_pad_positions();
    let result = harness
        .render_and_compare("xy_pad_positions", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'xy_pad_positions': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Toolbar Tests
// =============================================================================

const TOOLBAR_WIDTH: u32 = 500;
const TOOLBAR_HEIGHT: u32 = 60;

#[test]
fn toolbar_basic() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOOLBAR_WIDTH, TOOLBAR_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toolbar_basic();
    let result = harness
        .render_and_compare("toolbar_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toolbar_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn toolbar_menu_item() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOOLBAR_WIDTH, TOOLBAR_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toolbar_menu_item();
    let result = harness
        .render_and_compare("toolbar_menu_item", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toolbar_menu_item': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn menu_button_standalone() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(140, 80)).expect("Failed to create test harness");

    let view = scenes::menu_button_standalone();
    let result = harness
        .render_and_compare("menu_button_standalone", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'menu_button_standalone': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn toolbar_text_and_select() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOOLBAR_WIDTH, TOOLBAR_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toolbar_text_and_select();
    let result = harness
        .render_and_compare("toolbar_text_and_select", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toolbar_text_and_select': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Status Bar Tests
// =============================================================================

const STATUS_BAR_WIDTH: u32 = 500;
const STATUS_BAR_HEIGHT: u32 = 40;

#[test]
fn status_bar_basic() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(STATUS_BAR_WIDTH, STATUS_BAR_HEIGHT))
            .expect("Failed to create test harness");

    let view = scenes::status_bar_basic();
    let result = harness
        .render_and_compare("status_bar_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'status_bar_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Breadcrumb Tests
// =============================================================================

const BREADCRUMB_WIDTH: u32 = 500;
const BREADCRUMB_HEIGHT: u32 = 80;

#[test]
fn breadcrumb_basic() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(BREADCRUMB_WIDTH, BREADCRUMB_HEIGHT))
            .expect("Failed to create test harness");

    let view = scenes::breadcrumb_basic();
    let result = harness
        .render_and_compare("breadcrumb_basic", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'breadcrumb_basic': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn breadcrumb_truncated() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(BREADCRUMB_WIDTH, BREADCRUMB_HEIGHT))
            .expect("Failed to create test harness");

    let view = scenes::breadcrumb_truncated();
    let result = harness
        .render_and_compare("breadcrumb_truncated", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'breadcrumb_truncated': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

// =============================================================================
// Badge & Chip Tests
// =============================================================================

const BADGE_WIDTH: u32 = 500;
const BADGE_HEIGHT: u32 = 120;

#[test]
fn badge_variants() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(BADGE_WIDTH, BADGE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::badge_variants();
    let result = harness
        .render_and_compare("badge_variants", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'badge_variants': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn chip_states() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(BADGE_WIDTH, BADGE_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::chip_states();
    let result = harness
        .render_and_compare("chip_states", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'chip_states': {:.2}% different ({} pixels, max error: {})",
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
// Toast host motion goldens (enter + middle-dismiss frame series)
// =============================================================================
//
// The with-text counterpart of lumina's quad-only `presence_toast_enter` /
// `presence_middle_dismiss_flip` goldens: real themed cards, shown through a
// real `ToastHost`, rendered through the overlay resolver each frame exactly
// as the production loop does (layout → presence tick → overlay scene cache →
// present). The engine owns all the motion; these frames pin our wiring —
// keys, stacking order, anchoring, and the exit ghost surviving the
// resolver's per-frame overlay rebuild.
//
// The earliest frames (00–01) also pin the engine's current mid-fade
// rendering: text-bearing content takes the per-quad premultiply fade, not
// the group-opacity flatten, so shadows/icons read slightly non-uniform for
// the first ~0.1s. That is the documented engine follow-up
// (PER_VIEW_PRESENCE_AND_LAYOUT_ANIMATION_PLAN.md); re-baseline these frames
// when it lands.
mod toast_host_motion {
    use lumina::backend::headless::{HeadlessConfig, HeadlessContext};
    use lumina::testing::GoldenTest;
    use lumina::{Style, View, ViewTree};
    use lumina_ui::overlay::{StandardResolver, ToastLayerExt};
    use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};
    use lumina_ui::{ToastHost, ToastId, ToastVariant, toast};
    use std::time::Duration;

    const W: u32 = 420;
    const H: u32 = 320;
    /// 20 fps spreads the SNAPPY spring across the series (mirrors lumina's
    /// presence goldens).
    const DT: f32 = 1.0 / 20.0;
    const FRAME_COUNT: usize = 6;
    const CLEAR: wgpu::Color = wgpu::Color {
        r: 0.95,
        g: 0.95,
        b: 0.97,
        a: 1.0,
    };

    struct MotionHarness {
        context: HeadlessContext,
        golden: GoldenTest,
        tree: ViewTree,
        host: ToastHost,
    }

    impl MotionHarness {
        fn new() -> Self {
            // Gamma-sRGB compositing, matching WidgetTestHarness and the app
            // runner default (see tests/golden/mod.rs).
            let config = HeadlessConfig::new(W, H)
                .with_text()
                .format(wgpu::TextureFormat::Rgba8Unorm)
                .adapter(super::golden::golden_adapter());
            let mut context = pollster::block_on(HeadlessContext::new(config)).expect("context");
            super::golden::install_font_defaults(&mut context);

            // Same theme/icon setup as WidgetTestHarness, so the cards render
            // with the real close icon and Frosted palette.
            let theme: Box<dyn lumina_ui::theme::Theme> = {
                #[cfg(feature = "svg")]
                {
                    Box::new(
                        FrostedTheme::new().with_widget_icons(lumina_ui::WidgetIcons::builtin()),
                    )
                }
                #[cfg(not(feature = "svg"))]
                {
                    Box::new(FrostedTheme::new())
                }
            };
            ThemeContext::set_current(ThemeContext::from_boxed(
                theme,
                Box::new(ObsidianTheme::new()),
            ));

            // Same cross-rasterizer diff budget as WidgetTestHarness: CI
            // compares against baselines from a different rasterizer.
            let max_diff_percent = std::env::var("GOLDEN_MAX_DIFF_PERCENT")
                .ok()
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let golden = GoldenTest::new(super::golden::golden_dir())
                .with_tolerance(2)
                .with_max_diff_fraction(max_diff_percent / 100.0)
                .with_create_if_missing(super::golden::should_update_golden())
                .with_adapter(context.adapter_info());

            let host = ToastHost::new();
            lumina_ui::reset_build_ids();
            let root = View::new()
                .style(
                    Style::new()
                        .width_percent(100.0)
                        .height_percent(100.0)
                        .background(ThemeContext::current_theme().colors().background),
                )
                .toasts(&host);
            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));

            let mut harness = Self {
                context,
                golden,
                tree,
                host,
            };
            harness.layout();
            harness
        }

        /// One production-shaped layout pass: the resolver rebuilds the toast
        /// overlay and `set_overlay` migrates presence state across the swap.
        fn layout(&mut self) {
            let measurer = self
                .context
                .compositor_mut()
                .text_renderer_mut()
                .expect("text measurer");
            self.tree
                .compute_layout_with_text(W as f32, H as f32, measurer)
                .expect("layout");
            // Same post-layout pass as the app runner: the toast close icon
            // is an SVG source that resolves at its laid-out size.
            self.context.resolve_images(&mut self.tree, 1.0);
        }

        /// Ticks presence by `dt` and re-warms the overlay trees' scene
        /// caches — the production overlay pass does this every frame, and
        /// exit-ghost capture freezes fragments from exactly this cache.
        fn tick_and_warm(&mut self, dt: f32) -> bool {
            let animating = self
                .context
                .interaction_state_mut()
                .update_presence_animations(&mut self.tree, dt);
            let keys: Vec<String> = self.tree.overlays().map(|o| o.key.clone()).collect();
            for key in keys {
                // Split borrows: end the overlay borrow before touching state.
                if let Some(overlay_tree) = self.tree.overlay_mut(&key) {
                    let scratch = overlay_tree;
                    let state = lumina::InteractionContext::new();
                    let _ = scratch.generate_clipped_scene(&state, 0.0);
                }
            }
            animating
        }

        fn render_and_compare(&mut self, name: &str) {
            let pixels = self
                .context
                .render_clipped_view_tree(&self.tree, CLEAR)
                .expect("render");
            let result = self
                .golden
                .compare(name, &pixels, W, H)
                .expect("golden comparison");
            assert!(
                result.matches,
                "{name}: {} differing pixels ({:.2}%)",
                result.differing_pixels,
                result.diff_percentage()
            );
        }

        /// Drives layout + presence until every spring and ghost settles.
        fn settle(&mut self) {
            for _ in 0..600 {
                self.layout();
                if !self.tick_and_warm(DT) {
                    return;
                }
            }
            panic!("presence did not settle in 30s of simulated time");
        }

        fn show_three(&mut self) -> Vec<ToastId> {
            vec![
                self.host.show(
                    toast("File saved").variant(ToastVariant::Success),
                    Duration::ZERO,
                ),
                self.host
                    .show(toast("Item deleted").action("Undo"), Duration::ZERO),
                self.host.show(
                    toast("Connection lost").variant(ToastVariant::Error),
                    Duration::ZERO,
                ),
            ]
        }
    }

    #[test]
    fn toast_host_enter() {
        let mut h = MotionHarness::new();
        h.show_three();
        for frame in 0..FRAME_COUNT {
            h.layout();
            h.tick_and_warm(DT);
            h.render_and_compare(&format!("toast_host_enter_{frame:02}"));
        }
    }

    #[test]
    fn toast_host_middle_dismiss() {
        let mut h = MotionHarness::new();
        let ids = h.show_three();
        h.settle();

        // Dismiss the middle toast: its ghost slides out from its last slot
        // while the neighbors FLIP to close the gap.
        h.host.dismiss(ids[1]);
        for frame in 0..FRAME_COUNT {
            h.layout();
            h.tick_and_warm(DT);
            h.render_and_compare(&format!("toast_host_middle_dismiss_{frame:02}"));
        }
    }
}

#[test]
fn toast_dismissible() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOAST_WIDTH, TOAST_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toast_dismissible(false);
    let result = harness
        .render_and_compare("toast_dismissible", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toast_dismissible': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}

#[test]
fn toast_dismissible_dark() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(TOAST_WIDTH, TOAST_HEIGHT))
        .expect("Failed to create test harness");

    let view = scenes::toast_dismissible(true);
    let result = harness
        .render_and_compare("toast_dismissible_dark", view)
        .expect("Failed to render and compare");

    assert!(
        result.matches,
        "Golden image mismatch for 'toast_dismissible_dark': {:.2}% different ({} pixels, max error: {})",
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
