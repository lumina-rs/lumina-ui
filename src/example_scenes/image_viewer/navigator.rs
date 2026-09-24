//! The navigator: a small copy of the open photograph at the top of the info
//! panel, with the part of it the pane is showing outlined.
//!
//! The outline moves the way the photograph does — through the per-frame
//! hook, not through a build. Pan rebuilds nothing on purpose (see
//! [`detail`](super::detail)), and an outline that read the pan in its build
//! would reintroduce for the whole scene exactly the per-move cost the pane
//! avoids. So the build sets the outline's *size* (zoom already rebuilds)
//! and its position at centred, and [`detail::transform_driver`] writes the
//! pan's share of the box onto it each frame.

use std::rc::Rc;

use lumina::{CursorStyle, EventResult, ImageFit, PointerEvent, Position, Role, Style, View};

use crate::theme::ThemeContext;
use crate::widgets::image_bytes;

use super::detail::{clamp_pan, drawn_size, pan_limit};
use super::state::{Photo, ViewerState};

/// The outline's key, which the per-frame hook writes its offset to.
pub(super) const OUTLINE_KEY: &str = "navigator-outline";

/// The stroke the outline is drawn with, in logical pixels.
const STROKE: f32 = 1.0;

// =============================================================================
// Geometry
// =============================================================================

/// The size the navigator draws the photograph at: `width` wide, unless the
/// photograph is taller than it is wide, in which case square is the cap —
/// a portrait plate at the panel's full width would take the panel.
pub fn box_size(photo: (u32, u32), width: f32) -> (f32, f32) {
    let (w, h) = (photo.0.max(1) as f32, photo.1.max(1) as f32);
    let scale = (width / w).min(width / h);
    (w * scale, h * scale)
}

/// Where the pane's viewport sits on the photograph, as fractions of it:
/// `(left, top, width, height)` in `0..=1`.
///
/// A pan of zero is centred, so the viewport's left edge is half the
/// photograph less half the pane, shifted by the pan; the pan moves the
/// photograph, so the viewport moves against it.
pub fn viewport(pan: (f32, f32), drawn: (f32, f32), pane: (f32, f32)) -> (f32, f32, f32, f32) {
    let axis = |pan: f32, drawn: f32, pane: f32| {
        if drawn <= 0.0 {
            return (0.0, 1.0);
        }
        let extent = (pane / drawn).min(1.0);
        let start = (0.5 - (pan + pane / 2.0) / drawn).clamp(0.0, 1.0 - extent);
        (start, extent)
    };
    let (left, width) = axis(pan.0, drawn.0, pane.0);
    let (top, height) = axis(pan.1, drawn.1, pane.1);
    (left, top, width, height)
}

/// The pan that puts the point `at` of the photograph (as fractions of it)
/// under the centre of the pane.
pub fn pan_centred_on(at: (f32, f32), drawn: (f32, f32), limit: (f32, f32)) -> (f32, f32) {
    clamp_pan((-(at.0 - 0.5) * drawn.0, -(at.1 - 0.5) * drawn.1), limit)
}

/// How far the outline moves per logical pixel the photograph pans, on each
/// axis. Negative: the outline travels against the photograph.
pub fn outline_scale(box_size: (f32, f32), drawn: (f32, f32)) -> (f32, f32) {
    let axis = |b: f32, d: f32| if d > 0.0 { -b / d } else { 0.0 };
    (axis(box_size.0, drawn.0), axis(box_size.1, drawn.1))
}

// =============================================================================
// The view
// =============================================================================

/// Builds the navigator for the open `photo`, `width` wide.
///
/// The outline is omitted while the photograph fits the pane: it would trace
/// the whole thumbnail and read as a border, saying nothing.
pub fn navigator(state: &ViewerState, photo: &Photo, width: f32) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let size = state.detail_pane().get();
    let pane = (size.width, size.height);
    let zoom = state.zoom().get();
    let drawn = drawn_size(photo.size, pane, zoom);
    let limit = pan_limit(drawn, pane);
    let boxed = box_size(photo.size, width);
    state.set_navigator_scale(outline_scale(boxed, drawn));

    let thumbnail = image_bytes(std::sync::Arc::clone(&photo.bytes))
        .alt(format!("Navigator for {}", photo.name))
        .fit(ImageFit::Contain)
        .width(boxed.0)
        .height(boxed.1)
        .build()
        .with_style(move |s| s.background(colors.text.with_alpha(0.08)));

    let pannable = limit.0 > 0.0 || limit.1 > 0.0;

    let mut view = View::new()
        .style(
            Style::new()
                .position(Position::Relative)
                .width(boxed.0)
                .height(boxed.1)
                .cursor(if pannable {
                    CursorStyle::Pointer
                } else {
                    CursorStyle::Default
                }),
        )
        .child(thumbnail)
        .role(Role::Image)
        .label(format!("Navigator for {}", photo.name));

    if pannable {
        // Positioned for a pan of zero; the hook adds the pan's share.
        let (left, top, w, h) = viewport((0.0, 0.0), drawn, pane);
        let outline = View::new().key(OUTLINE_KEY).style(
            Style::new()
                .position(Position::Absolute)
                .left(left * boxed.0)
                .top(top * boxed.1)
                .width(w * boxed.0)
                .height(h * boxed.1)
                .border(STROKE, colors.primary)
                .pointer_events(false),
        );
        let navigate = {
            let pan = state.pan().clone();
            let drag = Rc::clone(state.drag());
            move |event: &PointerEvent| {
                let at = (event.local_x / boxed.0, event.local_y / boxed.1);
                pan.set(pan_centred_on(at, drawn, limit));
                drag.set(None);
            }
        };
        view = view
            .child(outline)
            .on_pointer_down({
                let navigate = navigate.clone();
                move |event: &PointerEvent| {
                    navigate(event);
                    EventResult::ConsumeAndCapture
                }
            })
            .on_pointer_move(move |event: &PointerEvent| {
                if event.buttons_down & 1 == 0 {
                    return EventResult::Propagate;
                }
                navigate(event);
                EventResult::Consume
            })
            .on_pointer_up(|_| EventResult::Release);
    }

    view
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHOTO: (u32, u32) = (800, 400);
    const PANE: (f32, f32) = (400.0, 400.0);

    #[test]
    fn the_box_is_the_panels_width_for_a_landscape() {
        assert_eq!(box_size(PHOTO, 200.0), (200.0, 100.0));
    }

    /// A portrait is capped square rather than running down the panel.
    #[test]
    fn the_box_is_capped_square_for_a_portrait() {
        assert_eq!(box_size((400, 800), 200.0), (100.0, 200.0));
        assert_eq!(box_size((400, 400), 200.0), (200.0, 200.0));
    }

    #[test]
    fn a_fitted_photograph_is_wholly_in_view() {
        let drawn = drawn_size(PHOTO, PANE, 1.0);
        assert_eq!(viewport((0.0, 0.0), drawn, PANE), (0.0, 0.0, 1.0, 1.0));
    }

    /// At four times, the pane shows a quarter of the width and half the
    /// height, centred.
    #[test]
    fn a_zoomed_viewport_is_the_panes_share_centred() {
        let drawn = drawn_size(PHOTO, PANE, 4.0);
        assert_eq!(viewport((0.0, 0.0), drawn, PANE), (0.375, 0.25, 0.25, 0.5));
    }

    /// Panning the photograph right moves the viewport left on it, and a pan
    /// at the limit puts the viewport on the edge.
    #[test]
    fn the_viewport_moves_against_the_pan() {
        let drawn = drawn_size(PHOTO, PANE, 4.0);
        let limit = pan_limit(drawn, PANE);
        let (left, top, ..) = viewport((limit.0, limit.1), drawn, PANE);
        assert_eq!((left, top), (0.0, 0.0));
        let (left, top, ..) = viewport((-limit.0, -limit.1), drawn, PANE);
        assert_eq!((left, top), (0.75, 0.5));
    }

    /// Clicking the middle of the navigator centres the pane on the middle of
    /// the photograph; clicking its corner goes as far as the pan allows.
    #[test]
    fn a_click_centres_the_pane_on_that_point() {
        let drawn = drawn_size(PHOTO, PANE, 4.0);
        let limit = pan_limit(drawn, PANE);
        assert_eq!(pan_centred_on((0.5, 0.5), drawn, limit), (0.0, 0.0));
        assert_eq!(pan_centred_on((0.0, 0.0), drawn, limit), (limit.0, limit.1));
        assert_eq!(
            pan_centred_on((1.0, 1.0), drawn, limit),
            (-limit.0, -limit.1)
        );
    }

    /// Where the click lands is where the viewport ends up: the two
    /// mappings are inverses.
    #[test]
    fn clicking_then_reading_back_is_a_round_trip() {
        let drawn = drawn_size(PHOTO, PANE, 4.0);
        let limit = pan_limit(drawn, PANE);
        let at = (0.6, 0.4);
        let pan = pan_centred_on(at, drawn, limit);
        let (left, top, w, h) = viewport(pan, drawn, PANE);
        assert!((left + w / 2.0 - at.0).abs() < 1e-5, "{left} {w}");
        assert!((top + h / 2.0 - at.1).abs() < 1e-5, "{top} {h}");
    }

    #[test]
    fn the_outline_travels_against_the_photograph_in_the_boxs_scale() {
        let drawn = drawn_size(PHOTO, PANE, 4.0);
        let boxed = box_size(PHOTO, 200.0);
        assert_eq!(outline_scale(boxed, drawn), (-0.125, -0.125));
        assert_eq!(outline_scale(boxed, (0.0, 0.0)), (0.0, 0.0));
    }
}
