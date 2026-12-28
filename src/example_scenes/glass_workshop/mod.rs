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
//! The default scene is a parameter-for-parameter replica of lumina's
//! nested two-panel backdrop scene (`tests/visual/clipped_backdrop_nested.rs`).
//! `docs/completed/GLASS_WORKSHOP_PLAN.md` is the design.

mod backdrop;
mod canvas;
mod inspector;
mod shape_labels;
mod state;

pub use canvas::scene_frame;
pub use state::{
    BackdropImage, BackdropPattern, DecoSpec, Element, ElementId, Fill, LensShape, LensSpec,
    SCENE_H, SCENE_W, WorkshopState, Zoom,
};

use lumina::{EventResult, Key, KeyEvent, Style, View};

use crate::widgets::split_view;

/// Builds the workshop scene. The caller owns the [`WorkshopState`] so a
/// smoke test and the interactive binary can share the same scene function.
/// SVG chrome icons are read from the ambient [`ThemeContext`](crate::theme::ThemeContext); the app
/// installs them via `ThemeContext::set_current(...)` in `on_setup`.
///
/// With the inspector minified, the split view is dropped entirely: the
/// canvas takes the full window (its keyed root re-measures, so
/// zoom-to-fit expands with it) and a floating pill in the top-right
/// corner names the selection and restores the pane. `split_ratio` is
/// never written, so expanding returns to the exact previous split.
pub fn scene(state: &WorkshopState) -> View {
    let root = if state.inspector_minified.get() {
        View::new()
            .style(Style::new().fill())
            .child(canvas::canvas(state))
            .child(inspector::minified_pill(state))
    } else {
        split_view(canvas::canvas(state), inspector::inspector(state))
            .ratio(&state.split_ratio)
            .build()
    };

    // Handle Escape at the root so clearing selection works regardless of
    // whether focus is on a canvas element or inside the inspector pane.
    // Popovers and active NumberInput edits consume Escape before bubbling
    // here.
    let escape_state = state.clone();
    root.on_key_down(move |e: &KeyEvent| {
        if let KeyEvent::Down {
            key: Key::Escape, ..
        } = e
            && escape_state.handle_escape()
        {
            return EventResult::Consume;
        }
        EventResult::Propagate
    })
}
