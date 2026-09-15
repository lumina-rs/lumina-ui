//! Smoke tests for example scenes.
//!
//! Verifies that every example's view tree builds and lays out without
//! panicking, and produces non-empty renderable output.
//!
//! These are NOT golden image tests — no pixel comparison happens. The bar is
//! intentionally low: "it compiles, constructs a view tree, and generates at
//! least one quad." This catches API breakage, missing theme fields, and
//! widget constructor panics without requiring golden baselines.
//!
//! # Running
//!
//! ```bash
//! cargo test --features "testing,example-scenes" --test example_smoke_tests
//! ```

#![cfg(all(feature = "testing", feature = "example-scenes"))]

mod golden;

use golden::WidgetTestHarness;
use lumina_ui::example_scenes;

/// Generates a smoke test for an example scene function.
macro_rules! smoke_test {
    ($name:ident, $width:expr, $height:expr) => {
        #[test]
        fn $name() {
            let mut harness = pollster::block_on(WidgetTestHarness::new($width, $height))
                .expect("Failed to create test harness");

            let view = example_scenes::$name();
            let result = harness.smoke_test(view);

            assert!(
                result.quad_count > 0,
                "Example '{}' produced zero renderable quads",
                stringify!($name),
            );
        }
    };
}

// =============================================================================
// Individual example smoke tests
// =============================================================================

smoke_test!(effects_showcase, 900, 700);
smoke_test!(menu_demo, 700, 500);
smoke_test!(horizontal_scroll_demo, 600, 350);
smoke_test!(scroll_quads_demo, 500, 500);
smoke_test!(scroll_demo, 600, 600);
smoke_test!(scroll_story, 480, 720);
smoke_test!(select_demo, 700, 500);
smoke_test!(overlay_demo, 800, 600);
smoke_test!(list_demo, 600, 700);
smoke_test!(form_demo, 640, 820);
smoke_test!(drag_demo, 740, 420);
smoke_test!(widgets_demo, 900, 700);
smoke_test!(component_os_shell, 1100, 720);
smoke_test!(glass_workshop, 1100, 720);
smoke_test!(image_viewer, 1100, 760);

// =============================================================================
// Meta-test: verify all_scenes() is in sync
// =============================================================================

#[test]
fn all_scenes_registered() {
    let scenes = example_scenes::all_scenes();
    // If a new scene function is added to the module but not to all_scenes(),
    // this count will drift. Update this when adding new scenes.
    assert_eq!(
        scenes.len(),
        15,
        "all_scenes() count doesn't match expected number of example scenes"
    );
}
