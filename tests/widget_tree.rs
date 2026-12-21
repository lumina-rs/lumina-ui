//! CPU-only widget layout, token, and interaction tests.
//!
//! These tests inspect the laid-out `ViewTree`, theme tokens, accessibility
//! properties, and keyboard/pointer/timer behavior using [`common::TreeTestHarness`]
//! (bundled Inter shaping, zero GPU context). GPU pixel assertions and reftests
//! live in `tests/visual.rs`.

#![cfg(feature = "testing")]

mod common;

#[path = "widget_tree/bench_transition.rs"]
mod bench_transition;
#[path = "widget_tree/collections.rs"]
mod collections;
#[path = "widget_tree/composition_seams.rs"]
mod composition_seams;
#[path = "widget_tree/compositions.rs"]
mod compositions;
#[path = "widget_tree/controls.rs"]
mod controls;
#[path = "widget_tree/dialogs.rs"]
mod dialogs;
#[path = "widget_tree/image_viewer_bar.rs"]
mod image_viewer_bar;
#[path = "widget_tree/image_viewer_hero.rs"]
mod image_viewer_hero;
#[path = "widget_tree/image_viewer_pointer.rs"]
mod image_viewer_pointer;
#[path = "widget_tree/menus.rs"]
mod menus;
#[path = "widget_tree/misc.rs"]
mod misc;
#[path = "widget_tree/themes.rs"]
mod themes;
#[path = "widget_tree/toasts.rs"]
mod toasts;
#[path = "widget_tree/toolbar_overflow.rs"]
mod toolbar_overflow;
