//! Canvas pane.
//!
//! Lays out the 400×300 scene frame centered in the canvas pane, with the
//! backdrop at the bottom and each element wrapped in `rotatable(draggable)`.
//! Element rotation is applied by the `rotatable` wrapper via
//! `View::rotate`; material/rotation both thread through the standard
//! ViewTree → ClippedQuadGroup pipeline — the same path every widget uses.

use lumina::{DragData, Signal, Style, View};

use crate::theme::ThemeContext;
use crate::widgets::{draggable, rotatable};

use super::backdrop::backdrop_view;
use super::state::{
    DecoSpec, Element, ElementId, Fill, LensShape, LensSpec, WorkshopState, SCENE_H, SCENE_W,
};

/// Builds the canvas pane: a fill-the-pane wrapper that centers a fixed-size
/// scene frame. The scene frame holds the backdrop plus each element as an
/// absolutely-positioned child (later children render on top).
pub fn canvas(state: &WorkshopState) -> View {
    let backdrop = state.backdrop.get();
    let mut elements: Vec<Element> = state.elements.get();
    // Stable z-ordered render list: lower z first, later siblings render on top.
    // `partial_cmp` only returns `None` for NaN; Equal keeps the user's order
    // for ties.
    elements.sort_by(|a, b| a.z().partial_cmp(&b.z()).unwrap_or(std::cmp::Ordering::Equal));

    let mut scene_children: Vec<View> = Vec::with_capacity(elements.len() + 1);
    scene_children.push(backdrop_view(backdrop, SCENE_W, SCENE_H));
    for el in &elements {
        scene_children.push(element_view(el));
    }

    let scene_frame = View::new()
        .style(Style::new().size(SCENE_W, SCENE_H))
        .children(scene_children);

    let bg = ThemeContext::current_theme().colors().background;
    View::new()
        .style(Style::new().fill().center().background(bg))
        .child(scene_frame)
}

fn element_view(element: &Element) -> View {
    match element {
        Element::Lens(spec) => lens_view(spec),
        Element::Decoration(spec) => deco_view(spec),
    }
}

fn lens_view(spec: &LensSpec) -> View {
    let base = View::new().style(shape_style(
        spec.position.get(),
        spec.size.get(),
        spec.corner_radius.get(),
        spec.shape.get(),
    ).with_material(spec.material.get()));
    wrap_interactive(base, spec.id, spec.angle.clone())
}

fn deco_view(spec: &DecoSpec) -> View {
    let style = shape_style(
        spec.position.get(),
        spec.size.get(),
        spec.corner_radius.get(),
        spec.shape.get(),
    );
    let style = match spec.fill.get() {
        Fill::Solid(color) => style.background(color),
        Fill::Gradient { start, end, angle_rad } => style.gradient(start, end).gradient_angle(angle_rad),
    };
    let base = View::new().style(style);
    wrap_interactive(base, spec.id, spec.angle.clone())
}

/// Absolutely-positioned shape sized and radius'd to spec. Shape choice maps
/// `LensShape::Ellipse` to `Style::ellipse()`; `Rect` relies on the caller's
/// `corner_radius` for rounded-rect vs. sharp-rect.
fn shape_style(
    [x, y]: [f32; 2],
    [w, h]: [f32; 2],
    corner_radius: f32,
    shape: LensShape,
) -> Style {
    let s = Style::new()
        .absolute()
        .left(x)
        .top(y)
        .size(w, h)
        .corner_radius(corner_radius);
    match shape {
        LensShape::Rect => s,
        LensShape::Ellipse => s.ellipse(),
    }
}

/// Composes `rotatable(draggable(content))` so every canvas element supports
/// the full gesture set uniformly. Ordering: drag is the inner layer (plain
/// drag translates), rotation the outer (handle / Alt+drag rotates, keyboard
/// rotates when focused) — matches the interaction table in the plan. The
/// drag payload is the element id, so drop handlers (later commit) can look
/// the element up from `state.elements`.
fn wrap_interactive(content: View, id: ElementId, angle: Signal<f32>) -> View {
    let drag = draggable(content, DragData::new(id)).build();
    rotatable(drag, angle).build()
}
