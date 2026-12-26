//! CPU-only `TestHarness` integration suite (`required-features =
//! ["test-harness", "toast", "overlays"]`).
//!
//! Grouped into one binary so `cargo test` links these suites once instead of
//! per file. `alloc_budgets` stays standalone because it installs a
//! `#[global_allocator]`.

#[path = "test_harness_suite/breadcrumb_ellipsis.rs"]
mod breadcrumb_ellipsis;
#[path = "test_harness_suite/code_editor.rs"]
mod code_editor;
#[path = "test_harness_suite/complexity_budgets.rs"]
mod complexity_budgets;
#[path = "test_harness_suite/interactive_viewport.rs"]
mod interactive_viewport;
#[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
#[path = "test_harness_suite/menu_bar_and_commands.rs"]
mod menu_bar_and_commands;
#[path = "test_harness_suite/motion_continuity.rs"]
mod motion_continuity;
#[cfg(not(target_arch = "wasm32"))]
#[path = "test_harness_suite/proptest_reactive_seams.rs"]
mod proptest_reactive_seams;
#[cfg(not(target_arch = "wasm32"))]
#[path = "test_harness_suite/proptest_text_edit.rs"]
mod proptest_text_edit;
#[path = "test_harness_suite/test_harness_public.rs"]
mod test_harness_public;
#[path = "test_harness_suite/typography_and_selection_captions.rs"]
mod typography_and_selection_captions;
