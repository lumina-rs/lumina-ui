//! The detail pane: one photograph, filling the window, pannable and zoomable.
//!
//! Zoom and pan are driven by two different mechanisms, deliberately.
//!
//! **Zoom rebuilds.** It changes the size of the box the photograph is laid
//! out in, and the box is what the engine sizes the decode to — so a zoomed
//! photograph is *resampled* while the file has pixels left to give, and only
//! magnified past that. A zoom that scaled the drawn quad instead would go
//! soft the moment it passed the size it was decoded at. Only a photograph
//! larger than the pane has anything to gain from this, which of the samples
//! is Meridian alone; the files the viewer opens from disk are the case it
//! is there for.
//!
//! **Pan does not.** It writes a signal no build reads, and a per-frame hook
//! ([`transform_driver`]) pushes it into a `NodeTransform` on the image's key.
//! Dragging a photograph is the gesture that runs continuously for seconds,
//! and rebuilding for it would re-hash the file's bytes on every pointer
//! move. lumina-builder's canvas takes the other road — `.left(pan_x)
//! .top(pan_y).subtree_scale(zoom)` read from tracked signals — and pays a
//! full tree rebuild per move; this is the pattern lumina's node transforms
//! were added for.

use std::rc::Rc;

use lumina::{
    CursorStyle, EventResult, GesturePhase, ImageFit, Key, KeyEvent, NodeTransform, Overflow,
    PointerEvent, Position, Role, Style, StyleOverride, View, ViewTree,
};

use crate::theme::ThemeContext;
use crate::widgets::image_bytes;

use super::state::{Drag, Photo, ViewerState};

/// The photograph's key, which the per-frame hook writes its pan to.
const IMAGE_KEY: &str = "detail-image";
/// The pane's key: what the measured-size registry reports on, and what
/// takes the keyboard when a photograph opens.
pub(super) const PANE_KEY: &str = "detail";

/// How far past fitting the photograph will go. Eight times is past the point
/// where any file has detail left; it is a floor under the user's patience,
/// not a claim about resolution.
const MAX_ZOOM: f32 = 8.0;

/// What a step of the keyboard, a notch of the wheel, or a click of the
/// toolbar's zoom controls multiplies zoom by.
pub(super) const ZOOM_STEP: f32 = 1.25;

/// How far an arrow key pans, in logical pixels.
const PAN_STEP: f32 = 64.0;

// =============================================================================
// Geometry
// =============================================================================

/// The scale at which `photo` fits `pane`.
///
/// A photograph smaller than the pane is enlarged to fill it rather than
/// stranded as a stamp in the middle of a dark field: this is the full-bleed
/// detail view of a library, not a document window that sizes itself to its
/// content.
pub fn fit_scale(photo: (u32, u32), pane: (f32, f32)) -> f32 {
    let (w, h) = (photo.0.max(1) as f32, photo.1.max(1) as f32);
    if pane.0 <= 0.0 || pane.1 <= 0.0 {
        return 1.0;
    }
    (pane.0 / w).min(pane.1 / h)
}

/// The zoom at which the photograph is drawn at its own pixels.
///
/// Above 1.0 for a photograph larger than the pane and below it for a smaller
/// one — in both cases it is the same request, "show me the real thing".
pub fn native_zoom(photo: (u32, u32), pane: (f32, f32)) -> f32 {
    1.0 / fit_scale(photo, pane)
}

/// The zoom range: never so far out that the photograph is smaller than both
/// its own pixels and the pane, never further in than [`MAX_ZOOM`].
pub fn zoom_bounds(photo: (u32, u32), pane: (f32, f32)) -> (f32, f32) {
    (native_zoom(photo, pane).min(1.0), MAX_ZOOM)
}

/// What share of its own pixels the photograph is drawn at, as a percentage.
///
/// This is what a viewer's zoom readout has always meant, and it is not
/// [`ViewerState::zoom`](super::ViewerState::zoom), which is the multiplier
/// on *fitting*. A 2400px plate fitted into an 1100px pane is at 45%, and
/// its zoom is 1.0.
pub fn zoom_percent(photo: (u32, u32), pane: (f32, f32), zoom: f32) -> f32 {
    fit_scale(photo, pane) * zoom * 100.0
}

/// The size the photograph is drawn at.
pub fn drawn_size(photo: (u32, u32), pane: (f32, f32), zoom: f32) -> (f32, f32) {
    let scale = fit_scale(photo, pane) * zoom;
    (photo.0.max(1) as f32 * scale, photo.1.max(1) as f32 * scale)
}

/// How far the pan may travel from centred on each axis before the pane shows
/// background on a side the photograph could have covered.
///
/// Zero on an axis the photograph does not overflow, which pins it centred —
/// the same rule at fit as at four times it, with no special case. A design
/// canvas wants the opposite (lumina-builder lets the artboard edge reach the
/// viewport centre, so there is somewhere to put a widget); a photograph has
/// no margin worth panning into.
pub fn pan_limit(drawn: (f32, f32), pane: (f32, f32)) -> (f32, f32) {
    (
        ((drawn.0 - pane.0) / 2.0).max(0.0),
        ((drawn.1 - pane.1) / 2.0).max(0.0),
    )
}

/// Clamps a pan to what [`pan_limit`] allows.
pub fn clamp_pan(pan: (f32, f32), limit: (f32, f32)) -> (f32, f32) {
    (
        pan.0.clamp(-limit.0, limit.0),
        pan.1.clamp(-limit.1, limit.1),
    )
}

/// The pan that keeps the point of the photograph under `cursor` in place
/// while the zoom changes by `ratio`.
///
/// `cursor` is measured from the centre of the pane, which is where a pan of
/// zero puts the centre of the photograph.
pub fn zoom_about(pan: (f32, f32), cursor: (f32, f32), ratio: f32) -> (f32, f32) {
    (
        cursor.0 * (1.0 - ratio) + pan.0 * ratio,
        cursor.1 * (1.0 - ratio) + pan.1 * ratio,
    )
}

// =============================================================================
// The per-frame hook
// =============================================================================

/// The hook that puts the pan on screen. Wire it with
/// [`AppBuilder::after_tick`](crate::AppBuilder::after_tick).
///
/// It compares against what the tree already holds rather than remembering
/// what it last wrote: `set_node_transform_by_key` invalidates the key's
/// cached scene fragment, so writing an unchanged transform every frame would
/// quietly cost the whole subtree its cache. Reading back also survives a
/// rebuild, which drops the transform and needs it put back.
pub fn transform_driver(state: &ViewerState) -> impl FnMut(&mut ViewTree) + use<> {
    let state = state.clone();
    move |tree| {
        if state.open().get_untracked().is_none() {
            return;
        }
        let pan = state.pan().get_untracked();
        let (sx, sy) = state.navigator_scale();
        let outline = (pan.0 * sx, pan.1 * sy);
        for (key, offset) in [(IMAGE_KEY, pan), (super::navigator::OUTLINE_KEY, outline)] {
            let want = NodeTransform {
                offset,
                scale: 1.0,
                opacity: 1.0,
            };
            let held = tree
                .id_for_key(key)
                .and_then(|id| tree.get_node_transform(id))
                .copied();
            if held != Some(want) && tree.id_for_key(key).is_some() {
                tree.set_node_transform_by_key(key, want);
            }
        }
    }
}

// =============================================================================
// The pane
// =============================================================================

/// Builds the detail pane for `photo`.
pub fn detail(state: &ViewerState, id: u64, photo: &Photo) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    // Measured the same way the library pane is, and for the same reason: the
    // fit scale is a function of a size layout resolves after this build.
    let measured = state.detail_pane();
    if measured.get_untracked().width <= 0.0 {
        measured.set_quiet(crate::viewport().get_untracked());
    }
    crate::register_measured_size(PANE_KEY, measured);

    let size = measured.get();
    let pane = (size.width, size.height);
    let zoom = state.zoom().get();
    let drawn = drawn_size(photo.size, pane, zoom);
    let limit = pan_limit(drawn, pane);

    // The pan may be stale by one frame if the zoom just shrank the overflow,
    // so it is clamped here too rather than trusting every writer.
    let pan = clamp_pan(state.pan().get_untracked(), limit);
    state.pan().set_quiet(pan);

    let image = image_bytes(std::sync::Arc::clone(&photo.bytes))
        .alt(format!(
            "{}, {} by {}",
            photo.name, photo.size.0, photo.size.1
        ))
        .fit(ImageFit::Contain)
        .width(drawn.0)
        .height(drawn.1)
        .build()
        .key(IMAGE_KEY)
        .transition_id(super::library::hero_id(id))
        .with_style(move |s| {
            // The same placeholder tone the tiles use, for the one case the
            // engine cannot stand in on: a photograph opened before anything
            // has ever decoded it, which is what opening a file from disk is.
            let s = s.background(colors.text.with_alpha(0.08));
            // Absolutely positioned at centred, so a photograph larger than
            // the pane overflows it symmetrically and clips instead of
            // pushing the pane around. The pan rides on top as a node
            // transform; this is only where zero sits.
            s.position(Position::Absolute)
                .left((pane.0 - drawn.0) / 2.0)
                .top((pane.1 - drawn.1) / 2.0)
        });

    // Whether there is anything to drag. A fitted photograph has no overflow
    // to pull into view, so it offers no drag and claims no press: a capture
    // there is a live pointer grab that moves nothing, with nothing to say
    // so.
    let pannable = limit.0 > 0.0 || limit.1 > 0.0;

    View::new()
        .key(PANE_KEY)
        .style(
            Style::new()
                .fill()
                .position(Position::Relative)
                .overflow(Overflow::Hidden)
                .background(colors.background)
                .cursor(if pannable {
                    CursorStyle::Grab
                } else {
                    CursorStyle::Default
                }),
        )
        .pressed_style(StyleOverride::new().cursor(if pannable {
            CursorStyle::Grabbing
        } else {
            CursorStyle::Default
        }))
        .child(image)
        .role(Role::Image)
        .label(format!(
            "{}, {} by {}",
            photo.name, photo.size.0, photo.size.1
        ))
        .focusable(true)
        .focused_style(
            StyleOverride::new()
                .outline(2.0, colors.focus_ring)
                .outline_offset(-2.0),
        )
        .on_pointer_down({
            let drag = Rc::clone(state.drag());
            let pan = state.pan().clone();
            move |event: &PointerEvent| {
                if !pannable {
                    return EventResult::Propagate;
                }
                drag.set(Some(Drag {
                    pointer: (event.x, event.y),
                    pan: pan.get_untracked(),
                }));
                EventResult::ConsumeAndCapture
            }
        })
        .on_pointer_move({
            let drag = Rc::clone(state.drag());
            let pan_signal = state.pan().clone();
            move |event: &PointerEvent| {
                let Some(start) = drag.get() else {
                    return EventResult::Propagate;
                };
                // Writing this signal rebuilds nothing: only the per-frame
                // hook reads it, and it reads without tracking.
                pan_signal.set(clamp_pan(
                    (
                        start.pan.0 + event.x - start.pointer.0,
                        start.pan.1 + event.y - start.pointer.1,
                    ),
                    limit,
                ));
                EventResult::Consume
            }
        })
        .on_pointer_up({
            let drag = Rc::clone(state.drag());
            move |_| {
                drag.set(None);
                EventResult::Release
            }
        })
        .on_double_click({
            let state = state.clone();
            let photo_size = photo.size;
            move |_| {
                let native = native_zoom(photo_size, pane);
                let target = if (state.zoom().get_untracked() - 1.0).abs() < 0.001 {
                    native
                } else {
                    1.0
                };
                state.set_zoom(target, (0.0, 0.0), photo_size, pane);
                EventResult::Consume
            }
        })
        .on_scroll({
            let state = state.clone();
            let photo_size = photo.size;
            move |event| {
                let cursor = (event.x - pane.0 / 2.0, event.y - pane.1 / 2.0);
                if event.modifiers.ctrl || event.modifiers.meta {
                    let factor = ZOOM_STEP.powf(event.delta_y / 50.0);
                    let zoom = state.zoom().get_untracked() * factor;
                    state.set_zoom(zoom, cursor, photo_size, pane);
                } else {
                    let pan = state.pan().get_untracked();
                    state.pan().set(clamp_pan(
                        (pan.0 + event.delta_x, pan.1 + event.delta_y),
                        limit,
                    ));
                }
                EventResult::Consume
            }
        })
        .on_magnify({
            let state = state.clone();
            let photo_size = photo.size;
            move |event| {
                if matches!(event.phase, GesturePhase::Cancelled) {
                    return EventResult::Propagate;
                }
                let cursor = (event.x - pane.0 / 2.0, event.y - pane.1 / 2.0);
                let zoom = state.zoom().get_untracked() * (1.0 + event.delta);
                state.set_zoom(zoom, cursor, photo_size, pane);
                EventResult::Consume
            }
        })
        .on_key_down({
            let state = state.clone();
            let photo_size = photo.size;
            move |event| {
                let KeyEvent::Down { key, .. } = event else {
                    return EventResult::Propagate;
                };
                let zoomed = limit.0 > 0.0 || limit.1 > 0.0;
                let step = |dx: f32, dy: f32| {
                    let pan = state.pan().get_untracked();
                    state.pan().set(clamp_pan((pan.0 + dx, pan.1 + dy), limit));
                };
                match key {
                    Key::Escape => state.close(),
                    // Arrows pan a photograph that has somewhere to pan to,
                    // and otherwise walk the library — the same keys reading
                    // as "move within this" or "move between these"
                    // depending on which one has room.
                    Key::Left if zoomed => step(PAN_STEP, 0.0),
                    Key::Right if zoomed => step(-PAN_STEP, 0.0),
                    Key::Up if zoomed => step(0.0, PAN_STEP),
                    Key::Down if zoomed => step(0.0, -PAN_STEP),
                    Key::Left | Key::Up => state.step_open(-1),
                    Key::Right | Key::Down => state.step_open(1),
                    Key::Home => state.open_index(0),
                    Key::End => state.open_index(state.photos().len().saturating_sub(1)),
                    Key::Plus | Key::Equal => {
                        let zoom = state.zoom().get_untracked() * ZOOM_STEP;
                        state.set_zoom(zoom, (0.0, 0.0), photo_size, pane);
                    }
                    Key::Minus => {
                        let zoom = state.zoom().get_untracked() / ZOOM_STEP;
                        state.set_zoom(zoom, (0.0, 0.0), photo_size, pane);
                    }
                    Key::Num0 => state.set_zoom(1.0, (0.0, 0.0), photo_size, pane),
                    Key::Num1 => {
                        state.set_zoom(native_zoom(photo_size, pane), (0.0, 0.0), photo_size, pane)
                    }
                    _ => return EventResult::Propagate,
                }
                EventResult::Consume
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2:1 photograph and a 1:1 pane, so width binds and the letterboxing
    /// is on the axis the tests can see.
    const PHOTO: (u32, u32) = (800, 400);
    const PANE: (f32, f32) = (400.0, 400.0);

    #[test]
    fn fitting_binds_on_the_tighter_axis() {
        assert_eq!(fit_scale(PHOTO, PANE), 0.5);
        assert_eq!(drawn_size(PHOTO, PANE, 1.0), (400.0, 200.0));
    }

    /// A photograph smaller than the pane fills it rather than sitting in the
    /// middle of a dark field.
    #[test]
    fn a_small_photograph_is_enlarged_to_fit() {
        assert_eq!(fit_scale((200, 100), PANE), 2.0);
        assert_eq!(drawn_size((200, 100), PANE, 1.0), (400.0, 200.0));
    }

    /// Fitting a photograph larger than the pane is a zoom *out*, and the
    /// readout says so; at native zoom it reads 100% whatever the pane is.
    #[test]
    fn the_readout_is_the_share_of_the_photographs_own_pixels() {
        assert_eq!(zoom_percent(PHOTO, PANE, 1.0), 50.0);
        assert_eq!(zoom_percent(PHOTO, PANE, native_zoom(PHOTO, PANE)), 100.0);
        assert_eq!(zoom_percent((200, 100), PANE, 1.0), 200.0);
    }

    #[test]
    fn native_is_where_the_photograph_is_its_own_size() {
        assert_eq!(native_zoom(PHOTO, PANE), 2.0);
        assert_eq!(drawn_size(PHOTO, PANE, 2.0), (800.0, 400.0));
    }

    /// Zooming out stops at whichever of fitting and native shows more of
    /// the photograph, so neither is ever unreachable.
    #[test]
    fn zooming_out_stops_at_fitting_or_at_native() {
        assert_eq!(
            zoom_bounds(PHOTO, PANE).0,
            1.0,
            "a large photo stops at fit"
        );
        assert_eq!(
            zoom_bounds((200, 100), PANE).0,
            0.5,
            "a small photo may go back to its own pixels"
        );
    }

    // ==================== Panning ====================

    #[test]
    fn a_fitted_photograph_is_pinned_centred() {
        let drawn = drawn_size(PHOTO, PANE, 1.0);
        assert_eq!(pan_limit(drawn, PANE), (0.0, 0.0));
        assert_eq!(clamp_pan((90.0, -40.0), pan_limit(drawn, PANE)), (0.0, 0.0));
    }

    /// The travel on each axis is exactly the overflow, halved because the
    /// pan is measured from centred.
    #[test]
    fn the_pan_range_is_the_overflow() {
        let drawn = drawn_size(PHOTO, PANE, 4.0);
        assert_eq!(drawn, (1600.0, 800.0));
        assert_eq!(pan_limit(drawn, PANE), (600.0, 200.0));
    }

    /// An axis that overflows pans while one that does not stays pinned —
    /// the common case for a wide photograph in a tall pane.
    #[test]
    fn axes_are_clamped_independently() {
        let drawn = (900.0, 300.0);
        let limit = pan_limit(drawn, PANE);
        assert_eq!(limit, (250.0, 0.0));
        assert_eq!(clamp_pan((400.0, 90.0), limit), (250.0, 0.0));
    }

    #[test]
    fn a_pan_past_the_edge_saturates() {
        let limit = pan_limit(drawn_size(PHOTO, PANE, 4.0), PANE);
        assert_eq!(clamp_pan((10_000.0, -10_000.0), limit), (600.0, -200.0));
    }

    // ==================== Zooming about a point ====================

    /// Zooming about the centre of the pane leaves a centred photograph
    /// centred.
    #[test]
    fn zooming_about_the_centre_does_not_pan() {
        assert_eq!(zoom_about((0.0, 0.0), (0.0, 0.0), 2.0), (0.0, 0.0));
    }

    /// The point under the cursor is the fixed point: doubling the zoom about
    /// a cursor 100px right of centre moves that part of the photograph back
    /// under it, which means panning left by 100.
    #[test]
    fn zooming_holds_the_point_under_the_cursor() {
        assert_eq!(zoom_about((0.0, 0.0), (100.0, 0.0), 2.0), (-100.0, 0.0));
    }

    /// Zooming in and back out about the same point returns exactly where it
    /// started, or a pinch would drift.
    #[test]
    fn zooming_in_and_out_about_one_point_is_a_round_trip() {
        let cursor = (73.0, -41.0);
        let there = zoom_about((12.0, -5.0), cursor, 2.5);
        let back = zoom_about(there, cursor, 1.0 / 2.5);
        assert!((back.0 - 12.0).abs() < 1e-3, "{back:?}");
        assert!((back.1 + 5.0).abs() < 1e-3, "{back:?}");
    }

    /// A pane layout has not measured yet must not divide by zero.
    #[test]
    fn an_unmeasured_pane_is_inert() {
        assert_eq!(fit_scale(PHOTO, (0.0, 0.0)), 1.0);
        assert_eq!(pan_limit((0.0, 0.0), (0.0, 0.0)), (0.0, 0.0));
    }

    // ==================== The per-frame hook ====================

    /// A zoomed photograph with room to move, built and laid out.
    fn open_and_zoomed(zoom: f32, pan: (f32, f32)) -> (ViewerState, ViewTree) {
        let state = ViewerState::with_samples();
        state.open_index(0);
        state.zoom().set_quiet(zoom);
        state.pan().set_quiet(pan);
        let item = state.photos()[0].clone();
        let photo = item.data.clone();
        let mut tree = ViewTree::new(detail(&state, item.id, &photo)).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");
        (state, tree)
    }

    fn applied_offset(tree: &ViewTree) -> Option<(f32, f32)> {
        tree.id_for_key(IMAGE_KEY)
            .and_then(|id| tree.get_node_transform(id))
            .map(|t| t.offset)
    }

    #[test]
    fn the_hook_puts_the_pan_on_the_photograph() {
        let (state, mut tree) = open_and_zoomed(4.0, (30.0, -20.0));
        assert_eq!(applied_offset(&tree), None, "nothing until the hook runs");

        transform_driver(&state)(&mut tree);

        assert_eq!(applied_offset(&tree), Some((30.0, -20.0)));
    }

    /// A rebuild drops node transforms, so the hook has to be able to put one
    /// back rather than trusting what it last wrote.
    #[test]
    fn the_hook_restores_the_pan_after_a_rebuild() {
        let (state, mut tree) = open_and_zoomed(4.0, (30.0, -20.0));
        let mut drive = transform_driver(&state);
        drive(&mut tree);

        let item = state.photos()[0].clone();
        let photo = item.data.clone();
        let mut rebuilt = ViewTree::new(detail(&state, item.id, &photo)).expect("tree");
        rebuilt.compute_layout(800.0, 600.0).expect("layout");
        drive(&mut rebuilt);

        assert_eq!(applied_offset(&rebuilt), Some((30.0, -20.0)));
    }

    /// The navigator's outline rides the same hook, scaled to its box and
    /// against the photograph: a pan of 30 right at four times, in a box an
    /// eighth the drawn width, moves the outline 3.75 left.
    #[test]
    fn the_hook_moves_the_outline_against_the_pan() {
        let state = ViewerState::with_samples();
        state.open_index(0);
        state.toggle_info();
        state.zoom().set_quiet(4.0);
        state.pan().set_quiet((30.0, -20.0));
        let mut tree = ViewTree::new(super::super::scene(&state)).expect("tree");
        tree.compute_layout(1100.0, 760.0).expect("layout");
        state.detail_pane().set_quiet(crate::Viewport {
            width: 800.0,
            height: 600.0,
        });
        let item = state.photos()[0].clone();
        let drawn = drawn_size(item.data.size, (800.0, 600.0), 4.0);
        let inset = ThemeContext::current_theme()
            .tokens()
            .space(crate::theme::Space::Lg);
        let boxed = super::super::navigator::box_size(item.data.size, 260.0 - 2.0 * inset);
        // Rebuilt against the pane size the assertion is computed from.
        tree.set_root(super::super::scene(&state))
            .expect("set_root");
        tree.compute_layout(1100.0, 760.0).expect("layout");

        transform_driver(&state)(&mut tree);

        let offset = tree
            .id_for_key(super::super::navigator::OUTLINE_KEY)
            .and_then(|id| tree.get_node_transform(id))
            .map(|t| t.offset)
            .expect("the outline is in the tree and carries the pan");
        let expect = (-30.0 * boxed.0 / drawn.0, 20.0 * boxed.1 / drawn.1);
        assert!(
            (offset.0 - expect.0).abs() < 1e-3,
            "{offset:?} vs {expect:?}"
        );
        assert!(
            (offset.1 - expect.1).abs() < 1e-3,
            "{offset:?} vs {expect:?}"
        );
    }

    #[test]
    fn the_hook_leaves_the_library_alone() {
        let (state, mut tree) = open_and_zoomed(4.0, (30.0, -20.0));
        state.close();

        transform_driver(&state)(&mut tree);

        assert_eq!(applied_offset(&tree), None);
    }

    /// Building clamps too: a zoom that shrank the overflow must not leave a
    /// pan pointing off the photograph.
    #[test]
    fn building_at_fit_pulls_a_stale_pan_back_to_centred() {
        let (state, _) = open_and_zoomed(1.0, (400.0, 400.0));
        assert_eq!(state.pan().get_untracked(), (0.0, 0.0));
    }
}
