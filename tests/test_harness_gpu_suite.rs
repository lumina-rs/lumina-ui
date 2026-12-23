//! GPU `TestHarness` integration suite (`required-features = ["test-harness-gpu"]`).
//!
//! Grouped into one binary so `cargo test` links them once.

#[cfg(not(target_arch = "wasm32"))]
#[path = "test_harness_gpu_suite/code_editor_gpu.rs"]
mod code_editor_gpu;
#[cfg(not(target_arch = "wasm32"))]
#[path = "test_harness_gpu_suite/interactive_viewport_gpu.rs"]
mod interactive_viewport_gpu;
#[cfg(not(target_arch = "wasm32"))]
#[path = "test_harness_gpu_suite/test_harness_gpu.rs"]
mod test_harness_gpu;
#[cfg(not(target_arch = "wasm32"))]
#[path = "test_harness_gpu_suite/typography_and_selection_captions_gpu.rs"]
mod typography_and_selection_captions_gpu;
