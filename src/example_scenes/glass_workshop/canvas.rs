//! Canvas pane.
//!
//! Lays out the 400×300 scene frame centered in the canvas pane, with the
//! backdrop at the bottom and each element wrapped in `rotatable(...)` so
//! keyboard, handle, and Alt+drag rotation all work. Plain-drag moves the
//! element: pointer_down captures the offset between the pointer and the
//! element's top-left, pointer_move writes the delta back to the element's
//! position signals, pointer_up ends. Rotatable composes with these via
//! its prior-handler chaining — Alt+drag rotates, plain drag moves.
//!
//! Clicking an element without dragging selects it (writes to
//! [`WorkshopState::selected`]); clicking the canvas chrome clears
//! selection. The selected element is outlined with the theme's focus-ring
//! color.

use std::cell::Cell;
use std::rc::Rc;

use lumina::{Color, EventResult, PointerEvent, Signal, Style, View};

use crate::theme::ThemeContext;
use crate::widgets::rotatable;

use super::backdrop::backdrop_view;
use super::state::{
    DecoSpec, Element, ElementId, Fill, LensShape, LensSpec, Transform, WorkshopState, SCENE_H,
    SCENE_W,
};

/// Builds the canvas pane: a fill-the-pane wrapper that centers a fixed-size
/// scene frame. The scene frame holds the backdrop plus each element as an
/// absolutely-positioned child (later children render on top).
pub fn canvas(state: &WorkshopState) -> View {
    let backdrop = state.backdrop.get();
    let selected = state.selected.get();
    let mut elements: Vec<Element> = state.elements.get();
    // Stable z-ordered render list: lower z first, later siblings render on top.
    // `partial_cmp` only returns `None` for NaN; Equal keeps the user's order
    // for ties.
    elements.sort_by(|a, b| a.z().partial_cmp(&b.z()).unwrap_or(std::cmp::Ordering::Equal));

    let mut scene_children: Vec<View> = Vec::with_capacity(elements.len() + 1);
    scene_children.push(backdrop_view(backdrop, SCENE_W, SCENE_H));
    for el in &elements {
        scene_children.push(element_view(el, selected, &state.selected));
    }

    let scene_frame = View::new()
        .style(Style::new().size(SCENE_W, SCENE_H))
        .children(scene_children);

    let bg = ThemeContext::current_theme().colors().background;
    // Clicks on the empty canvas clear selection. Element on_clicks consume
    // their own events so the parent only receives clicks that miss.
    let clear_selected = state.selected.clone();
    View::new()
        .style(Style::new().fill().center().background(bg))
        .child(scene_frame)
        .on_click(move || {
            clear_selected.set(None);
        })
}

fn element_view(
    element: &Element,
    selected_id: Option<ElementId>,
    selected_signal: &Signal<Option<ElementId>>,
) -> View {
    match element {
        Element::Lens(spec) => lens_view(spec, selected_id, selected_signal),
        Element::Decoration(spec) => deco_view(spec, selected_id, selected_signal),
    }
}

fn lens_view(
    spec: &LensSpec,
    selected_id: Option<ElementId>,
    selected_signal: &Signal<Option<ElementId>>,
) -> View {
    let is_selected = selected_id == Some(spec.id);
    let base = View::new()
        .style(shape_style(&spec.transform, is_selected).with_material(spec.material.get()));
    wrap_interactive(base, spec.id, &spec.transform, selected_signal)
}

fn deco_view(
    spec: &DecoSpec,
    selected_id: Option<ElementId>,
    selected_signal: &Signal<Option<ElementId>>,
) -> View {
    let is_selected = selected_id == Some(spec.id);
    let style = shape_style(&spec.transform, is_selected);
    let style = match spec.fill.get() {
        Fill::Solid(color) => style.background(color),
        Fill::Gradient { start, end, angle_rad } => {
            style.gradient(start, end).gradient_angle(angle_rad)
        }
    };
    let base = View::new().style(style);
    wrap_interactive(base, spec.id, &spec.transform, selected_signal)
}

/// Absolutely-positioned shape sized and radius'd to spec. Shape choice maps
/// `LensShape::Ellipse` to `Style::ellipse()`; `Rect` relies on the caller's
/// `corner_radius` for rounded-rect vs. sharp-rect. When `selected`, the
/// style gains a 2px focus-ring border — theme-colored so the indicator
/// reads under any palette.
fn shape_style(transform: &Transform, selected: bool) -> Style {
    let s = Style::new()
        .absolute()
        .left(transform.x.get())
        .top(transform.y.get())
        .size(transform.w.get(), transform.h.get())
        .corner_radius(transform.corner_radius.get());
    let s = match transform.shape.get() {
        LensShape::Rect => s,
        LensShape::Ellipse => s.ellipse(),
    };
    if selected {
        let ring = ThemeContext::current_theme().colors().focus_ring;
        s.border(2.0, solid(ring))
    } else {
        s
    }
}

/// Strips the focus-ring color's alpha so the 2px border reads cleanly on
/// any background. The themed `focus_ring` color is often pre-alpha'd for
/// ring-glow styling (e.g. the default `0x0066FF` with 50% alpha); as a
/// crisp outline we want full opacity.
fn solid(c: Color) -> Color {
    c.with_alpha(1.0)
}

/// Threshold beyond which a pointer down+drag is treated as a move gesture
/// rather than a click. Below this, pointer_up still produces a click (and
/// the usual on_click selects). Matches the default drag-start slop most
/// design tools use.
const DRAG_SLOP_PX: f32 = 4.0;

/// Composes plain-drag move, click-to-select, and rotate (via `rotatable`)
/// on the same element view.
///
/// Pointer flow:
/// - `on_pointer_down` (non-Alt): capture the `(pointer - element)` offset
///   and mark the gesture pending. Doesn't select yet — that's deferred to
///   `on_click` so a clean click still selects while a drag doesn't fire a
///   spurious selection.
/// - `on_pointer_move`: if pending and the pointer has moved past
///   `DRAG_SLOP_PX`, mark the gesture active and start writing position.
///   If already active, write the new position.
/// - `on_pointer_up`: clear the gesture state.
/// - `on_click`: fires only when pointer_up happens without a preceding
///   drag, selecting the element.
///
/// `rotatable` wraps the result. Its body Alt+drag handler claims Alt+drag
/// for rotation; non-Alt pointer events fall through to the handlers
/// installed here.
fn wrap_interactive(
    content: View,
    id: ElementId,
    transform: &Transform,
    selected: &Signal<Option<ElementId>>,
) -> View {
    let movable = install_move_handlers(content, transform);

    // Selection fires on click (pointer-up-without-drag). A drag doesn't
    // generate a click, so dragging won't reselect.
    let selected_on_click = selected.clone();
    let clickable = movable.on_click(move || selected_on_click.set(Some(id)));

    rotatable(clickable, transform.angle.clone()).build()
}

/// Move gesture state, per-element. Held in an Rc<Cell<...>> so the three
/// closures share it and the surrounding rebuild doesn't clear it between
/// events.
#[derive(Clone, Copy, Default)]
struct MoveGesture {
    /// Pointer position at gesture start (window coordinates).
    pointer_start: [f32; 2],
    /// Element's top-left at gesture start (scene-frame coordinates).
    element_start: [f32; 2],
    /// Pointer-down seen, move not yet exceeded DRAG_SLOP_PX.
    pending: bool,
    /// Move gesture is live and writing position on every move.
    active: bool,
}

fn install_move_handlers(view: View, transform: &Transform) -> View {
    let gesture = Rc::new(Cell::new(MoveGesture::default()));
    let x = transform.x.clone();
    let y = transform.y.clone();

    let g_down = gesture.clone();
    let x_down = x.clone();
    let y_down = y.clone();
    let down = view.on_pointer_down(move |e: &PointerEvent| {
        // Alt is rotatable's territory. Non-primary buttons we ignore.
        if e.button != 0 || e.modifiers.alt {
            return EventResult::Propagate;
        }
        g_down.set(MoveGesture {
            pointer_start: [e.x, e.y],
            element_start: [x_down.get_untracked(), y_down.get_untracked()],
            pending: true,
            active: false,
        });
        // ConsumeAndCapture so pointer_move/up are routed here even when
        // the pointer leaves the element's bounds mid-drag.
        EventResult::ConsumeAndCapture
    });

    let g_move = gesture.clone();
    let x_move = x.clone();
    let y_move = y.clone();
    let with_move = down.on_pointer_move(move |e: &PointerEvent| {
        let mut g = g_move.get();
        if !g.pending && !g.active {
            return EventResult::Propagate;
        }
        let dx = e.x - g.pointer_start[0];
        let dy = e.y - g.pointer_start[1];
        if g.pending && dx.hypot(dy) >= DRAG_SLOP_PX {
            g.pending = false;
            g.active = true;
        }
        if g.active {
            x_move.set(g.element_start[0] + dx);
            y_move.set(g.element_start[1] + dy);
            g_move.set(g);
            return EventResult::Consume;
        }
        g_move.set(g);
        EventResult::Propagate
    });

    let g_up = gesture;
    with_move.on_pointer_up(move |_: &PointerEvent| {
        let was_active = g_up.get().active;
        g_up.set(MoveGesture::default());
        if was_active {
            EventResult::Release
        } else {
            // No drag happened — on_click will fire next for selection.
            EventResult::Propagate
        }
    })
}
