//! Visual tests: each scene renders as an app built from it does, its tree
//! and pixels are checked by assertions or same-run reftests
//! (`lumina::testing::compare_renders`), and its frame is collected for review
//! (`lumina::testing::capture`). Nothing is compared with a stored image, so
//! they run on any GPU.
//!
//! ```bash
//! cargo test --features testing --test visual
//!
//! # A process per test, as CI runs them: on Linux the Vulkan loader from
//! # 1.3.283 to 1.4.341 can crash when tests that each make a device share a
//! # process
//! cargo nextest run --features testing --test visual
//!
//! # Every scene the branch moved, against its merge-base, side by side
//! scripts/review_renders.sh
//! ```
//!
//! Submodules are by family; the scenes they render are in `common::scenes`.

#![cfg(feature = "testing")]

mod common;

#[path = "visual/collections.rs"]
mod collections;
#[path = "visual/combobox.rs"]
mod combobox;
#[path = "visual/compositions.rs"]
mod compositions;
#[path = "visual/controls.rs"]
mod controls;
#[path = "visual/date_picker.rs"]
mod date_picker;
#[path = "visual/dialogs.rs"]
mod dialogs;
#[path = "visual/drag_and_drop.rs"]
mod drag_and_drop;
#[path = "visual/glass_workshop.rs"]
mod glass_workshop;
#[path = "visual/icons_and_images.rs"]
mod icons_and_images;
#[path = "visual/inspector.rs"]
mod inspector;
#[path = "visual/markdown.rs"]
mod markdown;
#[path = "visual/menus.rs"]
mod menus;
#[path = "visual/preferences.rs"]
mod preferences;
#[path = "visual/profiler.rs"]
mod profiler;
#[path = "visual/selectable_text.rs"]
mod selectable_text;
#[path = "visual/starter.rs"]
mod starter;
#[path = "visual/styled_spans.rs"]
mod styled_spans;
#[path = "visual/themes.rs"]
mod themes;
#[path = "visual/toasts.rs"]
mod toasts;
#[path = "visual/toolbars.rs"]
mod toolbars;
#[path = "visual/tooltips.rs"]
mod tooltips;
#[path = "visual/touch_selection.rs"]
mod touch_selection;
#[path = "visual/transitions.rs"]
mod transitions;
#[path = "visual/typography.rs"]
mod typography;
