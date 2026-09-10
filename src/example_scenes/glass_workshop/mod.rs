//! Glass Workshop scene — interactive material inspector.
//!
//! The workshop is a `split_view` of two panes: a canvas that renders the
//! scene frame with backdrop + per-element glass panels and decorations, and
//! an inspector that binds to the selected element's properties. Every
//! canvas element is a `View` with `Style::with_material` applied and wrapped
//! in `rotatable(draggable(...))`, so per-quad rotation threads through the
//! standard ViewTree → ClippedQuadGroup pipeline (same path every widget
//! uses).
//!
//! This commit ships the scaffolding and default scene (a parameter replica
//! of `clipped_backdrop_nested_two_panels`). Selection, Inspector tabs,
//! presets, extra backdrops, keyboard shortcuts, and goldens ship in
//! subsequent commits — see `docs/completed/GLASS_WORKSHOP_PLAN.md` for the sequence.

mod backdrop;
mod canvas;
mod inspector;
mod shape_labels;
mod state;

pub use canvas::scene_frame;
pub use state::{
    BackdropImage, BackdropPattern, DecoSpec, Element, ElementId, Fill, IMAGE_EXTENSIONS,
    LensShape, LensSpec, SCENE_H, SCENE_W, WorkshopState, Zoom,
};

use lumina::{Style, View};

use crate::widgets::split_view;

/// Builds the workshop scene. The caller owns the [`WorkshopState`] so a
/// smoke test and the interactive binary can share the same scene function.
/// SVG chrome icons are read from the ambient [`ThemeContext`]; the app
/// installs them via `ThemeContext::set_current(...)` in `on_setup`.
///
/// With the inspector minified, the split view is dropped entirely: the
/// canvas takes the full window (its keyed root re-measures, so
/// zoom-to-fit expands with it) and a floating pill in the top-right
/// corner names the selection and restores the pane. `split_ratio` is
/// never written, so expanding returns to the exact previous split.
pub fn scene(state: &WorkshopState) -> View {
    if state.inspector_minified.get() {
        View::new()
            .style(Style::new().fill())
            .child(canvas::canvas(state))
            .child(inspector::minified_pill(state))
    } else {
        split_view(canvas::canvas(state), inspector::inspector(state))
            .ratio(&state.split_ratio)
            .build()
    }
}
