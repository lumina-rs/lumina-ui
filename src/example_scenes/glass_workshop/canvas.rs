//! Canvas pane.
//!
//! Lays out the 400×300 scene frame centered in the canvas pane, with the
//! backdrop at the bottom and each element wrapped in `rotatable(...)`.
//! Element rotation is applied by the `rotatable` wrapper via
//! `View::rotate`; material/rotation both thread through the standard
//! ViewTree → ClippedQuadGroup pipeline — the same path every widget uses.
//!
//! Clicking an element selects it (writes to [`WorkshopState::selected`]);
//! clicking the canvas chrome around the scene clears selection. The
//! selected element is outlined with the theme's focus-ring color.

use lumina::{Color, Signal, Style, View};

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
    wrap_interactive(base, spec.id, spec.transform.angle.clone(), selected_signal)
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
    wrap_interactive(base, spec.id, spec.transform.angle.clone(), selected_signal)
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

/// Composes `on_click` for selection with `rotatable(content)`. Selection
/// fires on pointer-release (so a drag-rotate via Alt+drag doesn't also
/// trigger selection), and the outer click-consumption stops the canvas
/// background from clearing selection on the same event.
///
/// `draggable()` (the lumina-ui D&D wrapper) is intentionally *not* in this
/// stack — D&D source semantics don't fit canvas repositioning; a plain-drag
/// move gesture composable with `rotatable`'s Alt+drag will ship in a later
/// commit once `rotatable` exposes a body-drag composition hook. For now,
/// position is edited via the inspector's number inputs.
fn wrap_interactive(
    content: View,
    id: ElementId,
    angle: Signal<f32>,
    selected: &Signal<Option<ElementId>>,
) -> View {
    let selected_on_click = selected.clone();
    let clickable = content.on_click(move || selected_on_click.set(Some(id)));
    rotatable(clickable, angle).build()
}
