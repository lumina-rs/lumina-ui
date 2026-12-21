//! Default-feature integration test harness.
//!
//! Grouped into one binary so `cargo test` links these suites once instead of
//! linking a separate executable per file. Filter by module name:
//! `cargo test --test integration <module_name>`.

#[cfg(not(target_arch = "wasm32"))]
#[path = "integration/clipboard_shortcuts.rs"]
mod clipboard_shortcuts;
#[path = "integration/keyboard_value_controls.rs"]
mod keyboard_value_controls;
#[path = "integration/menu_button.rs"]
mod menu_button;
#[cfg(all(feature = "macros", not(target_arch = "wasm32")))]
#[path = "integration/reactive_e2e.rs"]
mod reactive_e2e;
#[path = "integration/screen_reader_names.rs"]
mod screen_reader_names;
#[path = "integration/screen_reader_roles.rs"]
mod screen_reader_roles;
#[path = "integration/screen_reader_state.rs"]
mod screen_reader_state;
#[path = "integration/target_size.rs"]
mod target_size;
