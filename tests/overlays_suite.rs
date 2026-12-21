//! Integration tests requiring the `overlays` feature.
//!
//! Grouped into one binary so `cargo test` links them once.

#[path = "overlays_suite/combobox_integration.rs"]
mod combobox_integration;
#[path = "overlays_suite/date_picker_integration.rs"]
mod date_picker_integration;
#[path = "overlays_suite/touch_selection.rs"]
mod touch_selection;
