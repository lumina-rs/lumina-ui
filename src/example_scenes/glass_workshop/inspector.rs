//! Inspector pane.
//!
//! Renders the Transform section for the currently-selected element.
//! Number inputs bind directly to the element's [`Transform`]'s
//! [`NumberInputState`]s — no translation layer — so edits immediately
//! update the canvas. Rotation is stored as `Signal<f32>` in radians; the
//! inspector shows it in degrees through a per-build [`NumberInputState`]
//! that commits back into radians on change.
//!
//! Remaining inspector tabs (Composite, Displacement, Lighting, Surface
//! Effect, Shape Styling, Noise, Adaptive Vibrancy, Advanced) ship in
//! commits 3–5 — see `docs/GLASS_WORKSHOP_PLAN.md`.

use std::f32::consts::PI;

use lumina::{Signal, Style, View};

use crate::layout::{hstack, label, section, vstack};
use crate::theme::ThemeContext;
use crate::widgets::{number_input, select, NumberInputState};

use super::state::{Element, ElementId, LensShape, Transform, WorkshopState};

/// Builds the inspector pane. Widgets pick up SVG chrome icons from the
/// ambient [`ThemeContext`] — the app installs them via
/// `ThemeContext::set_current(...)` in `on_setup` — so no icons parameter
/// is threaded here.
pub fn inspector(state: &WorkshopState) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let spacing = theme.spacing();

    let selected = state.selected.get();
    let elements = state.elements.get();
    let selected_element = selected.and_then(|id| find_element(&elements, id));

    let body = match selected_element {
        Some(element) => element_inspector(&element, &state.inspector_shape_open),
        None => empty_inspector(),
    };

    View::new()
        .style(Style::new().fill().background(colors.surface).padding(spacing.lg))
        .child(body)
}

fn empty_inspector() -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let spacing = theme.spacing();
    vstack([
        label("Inspector").font_size(16.0).color(colors.text).build(),
        label("Select an element to edit its properties.")
            .font_size(13.0)
            .color(colors.text_secondary)
            .build(),
    ])
    .gap(spacing.sm)
    .build()
}

fn element_inspector(element: &Element, shape_open: &Signal<bool>) -> View {
    let theme = ThemeContext::current_theme();
    let spacing = theme.spacing();

    let header = label(element_header(element))
        .font_size(16.0)
        .color(theme.colors().text)
        .build();

    let transform_section = transform_tab(element.transform(), shape_open);

    vstack([header, transform_section])
        .gap(spacing.lg)
        .build()
}

fn element_header(element: &Element) -> String {
    let id = element.id().0;
    match element {
        Element::Lens(_) => format!("Lens #{id}"),
        Element::Decoration(_) => format!("Decoration #{id}"),
    }
}

/// Transform section: position, size, corner radius, rotation (in degrees),
/// and shape.
fn transform_tab(transform: &Transform, shape_open: &Signal<bool>) -> View {
    let theme = ThemeContext::current_theme();
    let spacing = theme.spacing();

    let position_row = number_row("Position", [("X", &transform.x), ("Y", &transform.y)]);
    let size_row = number_row("Size", [("W", &transform.w), ("H", &transform.h)]);
    let radius_row = vstack([
        caption("Corner radius"),
        scalar_number_input(&transform.corner_radius, "corner-radius", 0.0, 500.0),
    ])
    .gap(spacing.xs)
    .build();
    let rotation_row = vstack([
        caption("Rotation (deg)"),
        rotation_input(&transform.angle),
    ])
    .gap(spacing.xs)
    .build();
    let shape_row = vstack([
        caption("Shape"),
        shape_select(&transform.shape, shape_open),
    ])
    .gap(spacing.xs)
    .build();

    vstack([
        section("Transform").build(),
        position_row,
        size_row,
        radius_row,
        rotation_row,
        shape_row,
    ])
    .gap(spacing.md)
    .build()
}

/// Two number inputs side by side, each with its own caption — the standard
/// shape for (x, y) / (w, h) pairs.
fn number_row(section_label: &str, fields: [(&str, &NumberInputState); 2]) -> View {
    let theme = ThemeContext::current_theme();
    let spacing = theme.spacing();

    let [(a_label, a_state), (b_label, b_state)] = fields;
    let a = vstack([
        caption(a_label),
        scalar_number_input(a_state, a_label, f32::NEG_INFINITY, f32::INFINITY),
    ])
    .gap(spacing.xs)
    .build();
    let b = vstack([
        caption(b_label),
        scalar_number_input(b_state, b_label, f32::NEG_INFINITY, f32::INFINITY),
    ])
    .gap(spacing.xs)
    .build();

    vstack([
        caption(section_label),
        hstack([a, b]).gap(spacing.sm).build(),
    ])
    .gap(spacing.xs)
    .build()
}

/// Shared configuration for Transform number inputs: compact width, 1-decimal
/// precision. Stepper chevrons pick up SVG icons from the ambient theme.
/// Key is stable across rebuilds so pointer capture on the steppers
/// persists mid-click.
fn scalar_number_input(state: &NumberInputState, label: &str, min: f32, max: f32) -> View {
    number_input(state)
        .key(&format!("tx-{}-{:p}", label, state))
        .range(min, max)
        .precision(1)
        .width(FIELD_WIDTH)
        .build()
}

/// Rotation input shown in degrees with radian storage underneath.
///
/// A fresh [`NumberInputState`] is built each render seeded from the
/// authoritative radians signal; `on_change` converts back to radians and
/// writes the signal. Rebuilds reseed the state — mid-edit external writes
/// (e.g. `rotatable()` handle drag) will reset the field, but that's
/// acceptable since users rarely edit rotation while dragging.
fn rotation_input(angle_rad: &Signal<f32>) -> View {
    let degrees_state = NumberInputState::new(rad_to_deg(angle_rad.get()));
    let angle = angle_rad.clone();
    number_input(&degrees_state)
        .key(&format!("tx-rot-{:p}", angle_rad))
        .range(-360.0, 360.0)
        .precision(1)
        .width(FIELD_WIDTH)
        .on_change(move |deg| angle.set(deg_to_rad(deg)))
        .build()
}

/// Select between Rect and Ellipse. Written as a small wrapper so it can
/// grow (Polygon, etc.) without churning the Transform layout.
fn shape_select(shape: &Signal<LensShape>, open: &Signal<bool>) -> View {
    const OPTIONS: &[&str] = &["Rect", "Ellipse"];
    let current_idx = match shape.get() {
        LensShape::Rect => 0,
        LensShape::Ellipse => 1,
    };
    let selected_idx = Signal::new(Some(current_idx));

    // Mirror `selected_idx` back into `shape` via one-shot observation. The
    // inspector rebuilds on `shape.get()`, so we recreate the signal fresh
    // each build; on_change handles the write-back without an Effect.
    let shape_write = shape.clone();
    select(OPTIONS, &selected_idx)
        .open_signal(open)
        .on_change(move |idx, _label| {
            let new_shape = if idx == 1 { LensShape::Ellipse } else { LensShape::Rect };
            if shape_write.get_untracked() != new_shape {
                shape_write.set(new_shape);
            }
        })
        .build()
}

fn caption(text: &str) -> View {
    label(text).caption().build()
}

fn find_element(elements: &[Element], id: ElementId) -> Option<Element> {
    elements.iter().find(|e| e.id() == id).cloned()
}

fn rad_to_deg(rad: f32) -> f32 {
    rad * 180.0 / PI
}

fn deg_to_rad(deg: f32) -> f32 {
    deg * PI / 180.0
}

/// Compact column width for inspector number fields. Tuned so an (X, Y)
/// pair fits on one line in a typical inspector pane without wrapping.
const FIELD_WIDTH: f32 = 72.0;
