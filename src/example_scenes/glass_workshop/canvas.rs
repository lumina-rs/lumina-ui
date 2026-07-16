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

use lumina::{Color, EventResult, Key, KeyEvent, PointerEvent, Signal, Style, View};

use crate::layout::label;
use crate::theme::ThemeContext;
use crate::widgets::{rotatable, select};

use super::backdrop::backdrop_view;
use super::state::{
    BackdropPattern, DecoSpec, Element, ElementId, Fill, LensShape, LensSpec, MoveGesture,
    Transform, WorkshopState, SCENE_H, SCENE_W,
};

/// Builds the 400×300 scene frame alone: the backdrop plus each element as
/// an absolutely-positioned child (later children render on top). This is
/// the exact view the canvas centers in its pane — exported so golden
/// tests render it at scene-frame size, chrome-free, and a workshop golden
/// diffs against what the user actually sees.
pub fn scene_frame(state: &WorkshopState) -> View {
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
        scene_children.push(element_view(el, selected, state));
    }

    View::new()
        .style(Style::new().size(SCENE_W, SCENE_H))
        .children(scene_children)
}

/// Builds the canvas pane: a fill-the-pane wrapper that centers the
/// fixed-size scene frame, with the backdrop selector pinned to the
/// pane's bottom-left corner.
pub fn canvas(state: &WorkshopState) -> View {
    let scene_frame = scene_frame(state);

    let bg = ThemeContext::current_theme().colors().background;
    // Clicks on the empty canvas clear selection. Element on_clicks consume
    // their own events so the parent only receives clicks that miss.
    let clear_selected = state.selected.clone();
    View::new()
        .style(Style::new().fill().center().background(bg))
        .child(scene_frame)
        .child(backdrop_selector(state))
        .on_click(move || {
            clear_selected.set(None);
        })
}

/// Backdrop pattern options in selector order. Each entry pairs the label
/// with the pattern instance the selector writes — the enum carries the
/// parameters (cell size, colors, font size), so a future per-pattern
/// options row can bind to them without changing the selector.
///
/// Palette notes: the gradients stay in the fixture vocabulary (pure blue /
/// pure red, like the golden's deco circle); Solid is the mid-gray neutral
/// for judging tint, brightness, and specular without pattern noise.
const BACKDROP_OPTIONS: &[(&str, BackdropPattern)] = &[
    ("Checkerboard", BackdropPattern::Checkerboard { cell: 20.0 }),
    ("Solid", BackdropPattern::Solid(Color::rgba(128, 128, 128, 255))),
    (
        "Linear Gradient",
        BackdropPattern::LinearGradient {
            start: Color::rgba(0, 0, 255, 255),
            end: Color::rgba(255, 0, 0, 255),
            angle_rad: std::f32::consts::FRAC_PI_2,
        },
    ),
    (
        "Radial Gradient",
        BackdropPattern::RadialGradient {
            center: Color::WHITE,
            edge: Color::rgba(0, 0, 255, 255),
        },
    ),
    ("Text", BackdropPattern::TextBlock { font_size: 14.0 }),
];

/// Backdrop pattern dropdown pinned to the canvas's bottom-left corner —
/// canvas chrome, outside the scene frame, so goldens (which render at
/// scene-frame size) never see it. Matching on discriminant keeps the
/// selection in sync even if the current pattern's parameters drift from
/// the option defaults.
fn backdrop_selector(state: &WorkshopState) -> View {
    let theme = ThemeContext::current_theme();
    let spacing = theme.spacing();

    let current = state.backdrop.get();
    let current_idx = BACKDROP_OPTIONS
        .iter()
        .position(|(_, p)| std::mem::discriminant(p) == std::mem::discriminant(&current));
    let selected_idx = Signal::new(current_idx);

    let labels: Vec<&str> = BACKDROP_OPTIONS.iter().map(|(l, _)| *l).collect();
    let backdrop = state.backdrop.clone();
    let selector = select(&labels, &selected_idx)
        .open_signal(&state.backdrop_select_open)
        .on_change(move |idx, _label| {
            let pattern = BACKDROP_OPTIONS[idx].1;
            if backdrop.get_untracked() != pattern {
                backdrop.set(pattern);
            }
        })
        .build();

    View::new()
        .style(
            Style::new()
                .absolute()
                .left(spacing.md)
                .bottom(spacing.md)
                .row()
                .center()
                .gap(spacing.sm),
        )
        .child(label("Backdrop").caption().build())
        .child(selector)
}

fn element_view(
    element: &Element,
    selected_id: Option<ElementId>,
    state: &WorkshopState,
) -> View {
    match element {
        Element::Lens(spec) => lens_view(spec, selected_id, state),
        Element::Decoration(spec) => deco_view(spec, selected_id, state),
    }
}

fn lens_view(spec: &LensSpec, selected_id: Option<ElementId>, state: &WorkshopState) -> View {
    let is_selected = selected_id == Some(spec.id);
    let z = spec.z.get();

    // For lenses, the focus border has to ride on the material rather than
    // `Style::border` — once `with_material(...)` is set, the renderer skips
    // synthesizing border/shadow/gradient from the Style. Setting it via
    // `Material::border` writes the focus ring directly into QuadMaterial,
    // replacing the lens's own thin glass border for the duration of
    // selection. When deselected we read the material fresh from the
    // signal, restoring the original border.
    let material = if is_selected {
        let ring = ThemeContext::current_theme().colors().focus_ring;
        spec.material.get().border(2.0, solid(ring))
    } else {
        spec.material.get()
    };

    // `shape_style` passes `is_selected=false` because the lens border is
    // owned by the material above. Without this, both paths would try to
    // draw a border and the Style one would silently lose to the material.
    let base = View::new().style(shape_style(&spec.transform, z, false).with_material(material));
    wrap_interactive(base, spec.id, &spec.transform, state)
}

fn deco_view(spec: &DecoSpec, selected_id: Option<ElementId>, state: &WorkshopState) -> View {
    let is_selected = selected_id == Some(spec.id);
    let z = spec.z.get();
    let style = shape_style(&spec.transform, z, is_selected);
    let style = match spec.fill.get() {
        Fill::Solid(color) => style.background(color),
        Fill::Gradient { start, end, angle_rad } => {
            style.gradient(start, end).gradient_angle(angle_rad)
        }
    };
    let base = View::new().style(style);
    wrap_interactive(base, spec.id, &spec.transform, state)
}

/// Absolutely-positioned shape sized and radius'd to spec. Shape choice maps
/// `LensShape::Ellipse` to `Style::ellipse()`; `Rect` relies on the caller's
/// `corner_radius` for rounded-rect vs. sharp-rect. When `selected`, the
/// style gains a 2px focus-ring border — theme-colored so the indicator
/// reads under any palette.
fn shape_style(transform: &Transform, z: f32, selected: bool) -> Style {
    let s = Style::new()
        .absolute()
        .left(transform.x.get())
        .top(transform.y.get())
        .size(transform.w.get(), transform.h.get())
        .corner_radius(transform.corner_radius.get())
        .z_index(z);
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
    state: &WorkshopState,
) -> View {
    let movable = install_move_handlers(content, transform, &state.drag);

    // Selection fires on click (pointer-up-without-drag). A drag doesn't
    // generate a click, so dragging won't reselect.
    let selected_on_click = state.selected.clone();
    let clickable = movable.on_click(move || selected_on_click.set(Some(id)));

    // Selection also follows focus, so the engine's Tab traversal (which
    // visits these views — they're implicitly focusable via their
    // handlers) cycles the selection through the elements. This replaces
    // the plan's custom Tab handling: the engine consumes Tab for focus
    // navigation before any view handler sees it, and overriding that
    // would break keyboard access to the inspector.
    let selected_on_focus = state.selected.clone();
    let focusable = clickable.on_focus(move || {
        selected_on_focus.set(Some(id));
        EventResult::Propagate
    });

    // Element shortcuts. Scoped to the focused element (lumina routes keys
    // to the focused view only), so typing "d" in an inspector field can
    // never duplicate. Arrow keys and `0` are claimed by `rotatable`'s
    // chained handler below.
    let shortcuts = state.clone();
    let with_keys = focusable.on_key_down(move |e: &KeyEvent| {
        let KeyEvent::Down { key, modifiers } = e else {
            return EventResult::Propagate;
        };
        match key {
            Key::Escape => {
                shortcuts.selected.set(None);
                EventResult::Consume
            }
            Key::D if modifiers.shift => {
                shortcuts.duplicate_selected();
                EventResult::Consume
            }
            Key::Delete | Key::Backspace => {
                shortcuts.delete_selected();
                EventResult::Consume
            }
            Key::BracketRight => {
                shortcuts.shift_selected_z(true);
                EventResult::Consume
            }
            Key::BracketLeft => {
                shortcuts.shift_selected_z(false);
                EventResult::Consume
            }
            _ => EventResult::Propagate,
        }
    });

    rotatable(with_keys, transform.angle.clone()).build()
}

/// Wires pointer_down/move/up to the persistent [`MoveGesture`] on
/// [`WorkshopState`]. The gesture Rc must outlive a canvas rebuild, because
/// pointer_move writes x/y signals, which the canvas subscribes to, which
/// rebuilds the whole pane — a rebuild-local Rc would be reset mid-drag.
fn install_move_handlers(view: View, transform: &Transform, drag: &Rc<Cell<MoveGesture>>) -> View {
    let x = transform.x.clone();
    let y = transform.y.clone();

    let g_down = drag.clone();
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

    let g_move = drag.clone();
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

    let g_up = drag.clone();
    with_move.on_pointer_up(move |_: &PointerEvent| {
        g_up.set(MoveGesture::default());
        // Always Release — pointer_down captured, so the only way out is an
        // explicit release. `on_click` still fires via Lumina's click
        // synthesis when the pointer didn't move past the drag threshold.
        EventResult::Release
    })
}
