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

use lumina::{
    Color, EventResult, Key, KeyEvent, Overflow, PointerEvent, Radius, Signal, Space, Style, View,
};

use crate::layout::{hstack, label, spacer, vstack};
use crate::overlay::{Alignment, Popover};
use crate::theme::{TextTier, ThemeContext};
use crate::widgets::{ButtonVariant, HandleVisibility, button, rotatable, select};

use super::backdrop::backdrop_view;
use super::state::{
    BackdropPattern, DecoSpec, Element, ElementId, Fill, LensShape, LensSpec, MoveGesture, SCENE_H,
    SCENE_W, Transform, WorkshopState, Zoom,
};

/// Breathing room around the scene frame at [`Zoom::Fit`].
const FIT_MARGIN: f32 = 24.0;
/// Bottom strip reserved for the backdrop/zoom selectors, so a fitted scene
/// never sits underneath them.
const CHROME_STRIP: f32 = 56.0;
/// Zoom clamp — below this the scene is an unreadable thumbnail, above it
/// a blur-radius pixel covers a quarter of the pane.
const ZOOM_MIN: f32 = 0.25;
/// Upper zoom clamp; pairs with [`ZOOM_MIN`].
const ZOOM_MAX: f32 = 4.0;

/// Resolves the zoom mode against the measured pane to a concrete factor.
fn zoom_factor(zoom: Zoom, pane: [f32; 2]) -> f32 {
    let k = match zoom {
        Zoom::Percent(p) => p,
        Zoom::Fit => {
            let avail_w = pane[0] - 2.0 * FIT_MARGIN;
            let avail_h = pane[1] - CHROME_STRIP - 2.0 * FIT_MARGIN;
            if avail_w <= 0.0 || avail_h <= 0.0 {
                1.0
            } else {
                (avail_w / SCENE_W).min(avail_h / SCENE_H)
            }
        }
    };
    k.clamp(ZOOM_MIN, ZOOM_MAX)
}

/// Builds the 400×300 scene frame alone: the backdrop plus each element as
/// an absolutely-positioned child (later children render on top). This is
/// the exact view the canvas scales into its pane — exported so visual
/// tests render it at scene-frame size, chrome-free and at 1:1, and check
/// what the user actually sees.
pub fn scene_frame(state: &WorkshopState) -> View {
    scene_frame_at_zoom(state, 1.0)
}

/// [`scene_frame`] with the canvas zoom factor threaded into the element
/// gesture handlers. Zoom is paint-phase (`subtree_scale` on the canvas
/// wrapper — layout stays in scene coordinates), but drag deltas arrive in
/// screen px and must divide by the factor to become scene units.
fn scene_frame_at_zoom(state: &WorkshopState, zoom: f32) -> View {
    let backdrop = state.backdrop.get();
    // While the inspector is minified the selection ring (and the rotation
    // handle below) are suppressed for a clean look at the glass; the
    // selection itself stays live so the pill can name it.
    let selected = if state.inspector_minified.get() {
        None
    } else {
        state.selected.get()
    };
    let mut elements: Vec<Element> = state.elements.get();
    // Stable z-ordered render list: lower z first, later siblings render on top.
    // `partial_cmp` only returns `None` for NaN; Equal keeps the user's order
    // for ties.
    elements.sort_by(|a, b| {
        a.z()
            .partial_cmp(&b.z())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut scene_children: Vec<View> = Vec::with_capacity(elements.len() + 1);
    scene_children.push(backdrop_view(backdrop, SCENE_W, SCENE_H));
    for el in &elements {
        scene_children.push(element_view(el, selected, state, zoom));
    }

    View::new()
        .style(Style::new().size(SCENE_W, SCENE_H))
        .children(scene_children)
}

/// Builds the canvas pane: the scene frame scaled to the pane (zoom-to-fit
/// by default, fixed percentages via the zoom selector) with the
/// backdrop/zoom chrome pinned to the pane's bottom-left corner.
///
/// Scaling rides `subtree_scale` on an absolutely-positioned wrapper —
/// paint-phase only, so element coordinates, the inspector, and the visual
/// tests all keep working in scene units. The wrapper is centered in the
/// pane area above the chrome strip; at fixed zooms larger than the pane
/// the overflow clips at the pane edge instead of bleeding into the
/// inspector.
pub fn canvas(state: &WorkshopState) -> View {
    crate::register_measured_size("workshop-canvas", &state.canvas_pane);
    let measured = state.canvas_pane.get();
    let pane = [measured.width, measured.height];
    let zoom = zoom_factor(state.zoom.get(), pane);

    let scene_wrapper = View::new()
        .style(
            Style::new()
                .absolute()
                .left(((pane[0] - SCENE_W * zoom) / 2.0).round())
                .top(((pane[1] - CHROME_STRIP - SCENE_H * zoom) / 2.0).round())
                .size(SCENE_W, SCENE_H)
                .subtree_scale(zoom),
        )
        .child(scene_frame_at_zoom(state, zoom));

    let bg = ThemeContext::current_theme().colors().background;
    // Clicks on the empty canvas clear selection. Element on_clicks consume
    // their own events so the parent only receives clicks that miss.
    let clear_selected = state.selected.clone();
    View::new()
        .key("workshop-canvas")
        .style(
            Style::new()
                .fill()
                .background(bg)
                .overflow(Overflow::Hidden),
        )
        .child(scene_wrapper)
        .child(canvas_chrome(state))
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
/// pure red, like the default scene's deco circle); Solid is the mid-gray neutral
/// for judging tint, brightness, and specular without pattern noise.
const BACKDROP_OPTIONS: &[(&str, BackdropPattern)] = &[
    ("Checkerboard", BackdropPattern::Checkerboard { cell: 20.0 }),
    (
        "Solid",
        BackdropPattern::Solid(Color::rgba(128, 128, 128, 255)),
    ),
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

/// Zoom options in selector order. `Fit` rescales with the pane; the fixed
/// percentages are the standard design-tool steps.
const ZOOM_OPTIONS: &[(&str, Zoom)] = &[
    ("Fit", Zoom::Fit),
    ("50%", Zoom::Percent(0.5)),
    ("100%", Zoom::Percent(1.0)),
    ("150%", Zoom::Percent(1.5)),
    ("200%", Zoom::Percent(2.0)),
];

/// Canvas chrome row pinned to the pane's bottom-left corner: the backdrop
/// pattern and zoom dropdowns, each with a caption. Chrome lives outside
/// the scene frame, so visual tests (which render at scene-frame size)
/// never see it. Backdrop matching is by discriminant so the selection stays in
/// sync even if the current pattern's parameters drift from the option
/// defaults; zoom options are exact values, so plain equality works.
fn canvas_chrome(state: &WorkshopState) -> View {
    let theme = ThemeContext::current_theme();
    let spacing = theme.spacing();

    let current_backdrop = state.backdrop.get();
    let backdrop_idx = BACKDROP_OPTIONS
        .iter()
        .position(|(_, p)| std::mem::discriminant(p) == std::mem::discriminant(&current_backdrop));
    let backdrop_labels: Vec<&str> = BACKDROP_OPTIONS.iter().map(|(l, _)| *l).collect();
    let backdrop = state.backdrop.clone();
    // An image backdrop has no option entry (there is no default image),
    // so the discriminant lookup finds none; the placeholder names it.
    let backdrop_select = select(
        &backdrop_labels,
        &Signal::new(backdrop_idx),
        &state.backdrop_select_open,
    )
    .placeholder("Image")
    .on_change(move |idx, _label| {
        let pattern = BACKDROP_OPTIONS[idx].1.clone();
        if backdrop.get_untracked() != pattern {
            backdrop.set(pattern);
        }
    })
    .build();

    let current_zoom = state.zoom.get();
    let zoom_idx = ZOOM_OPTIONS.iter().position(|(_, z)| *z == current_zoom);
    let zoom_labels: Vec<&str> = ZOOM_OPTIONS.iter().map(|(l, _)| *l).collect();
    let zoom = state.zoom.clone();
    let zoom_select = select(
        &zoom_labels,
        &Signal::new(zoom_idx),
        &state.zoom_select_open,
    )
    .on_change(move |idx, _label| {
        zoom.set(ZOOM_OPTIONS[idx].1);
    })
    .build();

    // Caption+select pairs are tight (sm); the two pairs separate with a
    // wider gap (lg) so each caption reads as belonging to its own control.
    let pair = |caption: &str, control: View| {
        View::new()
            .style(Style::new().row().center().gap(Space::Sm))
            .child(label(caption).caption().build())
            .child(control)
    };

    let row = View::new()
        .style(
            Style::new()
                .absolute()
                .left(spacing.md)
                .bottom(spacing.md)
                .row()
                .center()
                .gap(Space::Lg),
        )
        .child(pair("Backdrop", backdrop_select))
        .child(pair("Zoom", zoom_select));
    #[cfg(all(
        feature = "file-dialogs",
        not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
    ))]
    let row = row.child(image_button(state));
    row.child(shortcuts_popover(state))
}

/// Compact toolbar popover listing the workshop's keyboard and drag shortcuts.
fn shortcuts_popover(state: &WorkshopState) -> View {
    let trigger = button("? Shortcuts")
        .variant(ButtonVariant::Secondary)
        .build();

    Popover::new(&state.shortcuts_open)
        .key("workshop-shortcuts-popover")
        .placement(Alignment::TopStart)
        .trigger(trigger)
        .content(|| {
            let theme = ThemeContext::current_theme();
            let colors = theme.colors();
            let row = |keys: &str, desc: &str| {
                hstack([
                    label(keys)
                        .tier(TextTier::Caption)
                        .color(colors.text)
                        .build(),
                    spacer().build(),
                    label(desc)
                        .tier(TextTier::Caption)
                        .color(colors.text_secondary)
                        .build(),
                ])
                .gap(Space::Lg)
                .build()
            };

            let rotate_hint = if lumina::platform::mac_keyboard_conventions() {
                "Option+drag · ← → · 0"
            } else {
                "Alt+drag · ← → · 0"
            };
            vstack([
                label("Shortcuts")
                    .tier(TextTier::Callout)
                    .color(colors.text)
                    .build(),
                row("Shift+D", "Duplicate element"),
                row("Delete / Backspace", "Delete element"),
                row("[ / ]", "Send down / bring up z-order"),
                row(rotate_hint, "Rotate / reset angle"),
                row("Drop image file", "Use as backdrop"),
                row("Esc", "Close popover / deselect"),
                row("Cmd/Ctrl+Q", "Quit"),
            ])
            .gap(Space::Xs)
            .build()
            .with_style(|s| s.min_width(240.0))
        })
        .build()
}

/// The **Image…** button: a tool action (secondary surface), not a sixth
/// select entry — an entry would flip the visible label before the dialog
/// opens, and a cancelled dialog leaves nothing to rebuild it back. The
/// dialog blocks the main thread; the window does not paint while it is
/// open, and nothing in the workshop depends on continuous frames.
#[cfg(all(
    feature = "file-dialogs",
    not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
))]
fn image_button(state: &WorkshopState) -> View {
    use lumina::{FileDialog, FileDialogConfig, FileFilter};

    use crate::widgets::IMAGE_EXTENSIONS;

    let state = state.clone();
    crate::widgets::button("Image…")
        .variant(crate::widgets::ButtonVariant::Secondary)
        .build()
        .on_click(move || {
            let config = FileDialogConfig::new()
                .title("Choose backdrop image")
                .filter(FileFilter::new("Images", IMAGE_EXTENSIONS));
            let Some(path) = FileDialog::open_file(config) else {
                return;
            };
            if let Err(e) = state.set_backdrop_image(&path) {
                FileDialog::error(
                    "Cannot use file as backdrop",
                    &format!("{}: {e}", path.display()),
                );
            }
        })
}

fn element_view(
    element: &Element,
    selected_id: Option<ElementId>,
    state: &WorkshopState,
    zoom: f32,
) -> View {
    match element {
        Element::Lens(spec) => lens_view(spec, selected_id, state, zoom),
        Element::Decoration(spec) => deco_view(spec, selected_id, state, zoom),
    }
}

fn lens_view(
    spec: &LensSpec,
    selected_id: Option<ElementId>,
    state: &WorkshopState,
    zoom: f32,
) -> View {
    let is_selected = selected_id == Some(spec.id);
    let z = spec.z.get();
    let style = shape_style(&spec.transform, z, is_selected).with_material(spec.material.get());
    let base = View::new()
        .key(format!("workshop-el-{}", spec.id.0))
        .style(style);
    wrap_interactive(base, spec.id, &spec.transform, is_selected, state, zoom)
}

fn deco_view(
    spec: &DecoSpec,
    selected_id: Option<ElementId>,
    state: &WorkshopState,
    zoom: f32,
) -> View {
    let is_selected = selected_id == Some(spec.id);
    let z = spec.z.get();
    let style = shape_style(&spec.transform, z, is_selected);
    let style = match spec.fill.get() {
        Fill::Solid(color) => style.background(color),
        Fill::Gradient {
            start,
            end,
            angle_rad,
        } => style.gradient(start, end).gradient_angle(angle_rad),
    };
    let base = View::new()
        .key(format!("workshop-el-{}", spec.id.0))
        .style(style);
    wrap_interactive(base, spec.id, &spec.transform, is_selected, state, zoom)
}

/// Absolutely-positioned shape sized and radius'd to spec. Shape choice maps
/// `LensShape::Ellipse` to `Style::ellipse()`; `Rect` relies on the caller's
/// `corner_radius` for rounded-rect vs. sharp-rect. When `selected`, the
/// style gains a 2px focus-ring outline — theme-colored so the indicator
/// reads under any palette. The outline is a band on the element's own
/// SDF, so it follows the rotation, the ellipse and the material's corner
/// smoothing, and leaves a lens's own border untouched.
fn shape_style(transform: &Transform, z: f32, selected: bool) -> Style {
    let s = Style::new()
        .absolute()
        .left(transform.x.get())
        .top(transform.y.get())
        .size(transform.w.get(), transform.h.get())
        .corner_radius(Radius::Px(transform.corner_radius.get()))
        .z_index(z);
    let s = match transform.shape.get() {
        LensShape::Rect => s,
        LensShape::Ellipse => s.ellipse(),
    };
    if selected {
        let ring = ThemeContext::current_theme().colors().focus_ring;
        s.outline(2.0, solid(ring))
    } else {
        s
    }
}

/// Strips the focus-ring color's alpha so the 2px outline reads cleanly on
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
    is_selected: bool,
    state: &WorkshopState,
    zoom: f32,
) -> View {
    let movable = install_move_handlers(content, transform, &state.drag, zoom);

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

    // Element shortcuts. Keys reach an element only from focus on it or
    // inside it, and the inspector's fields are elsewhere, so typing "d" in
    // one can never duplicate. Arrow keys and `0` are claimed by
    // `rotatable`'s chained handler below.
    let shortcuts = state.clone();
    let with_keys = focusable.on_key_down(move |e: &KeyEvent| {
        let KeyEvent::Down { key, modifiers } = e else {
            return EventResult::Propagate;
        };
        match key {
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

    let handle_vis = if state.inspector_minified.get() {
        HandleVisibility::Never
    } else if is_selected {
        HandleVisibility::Always
    } else {
        HandleVisibility::WhenFocused
    };
    rotatable(with_keys, transform.angle.clone())
        .handle_visibility(handle_vis)
        .build()
}

/// Wires pointer_down/move/up to the persistent [`MoveGesture`] on
/// [`WorkshopState`]. The gesture Rc must outlive a canvas rebuild, because
/// pointer_move writes x/y signals, which the canvas subscribes to, which
/// rebuilds the whole pane — a rebuild-local Rc would be reset mid-drag.
///
/// `zoom` converts screen-px pointer deltas into scene units (the canvas
/// paints the scene at `subtree_scale(zoom)` but element coordinates stay
/// in scene space). Captured by value: a zoom change rebuilds the canvas
/// and reinstalls these handlers, and it can't change mid-drag.
fn install_move_handlers(
    view: View,
    transform: &Transform,
    drag: &Rc<Cell<MoveGesture>>,
    zoom: f32,
) -> View {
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
        // Slop is a screen-space feel threshold; the applied delta is in
        // scene units, so it divides by the zoom factor.
        if g.pending && dx.hypot(dy) >= DRAG_SLOP_PX {
            g.pending = false;
            g.active = true;
        }
        if g.active {
            x_move.set(g.element_start[0] + dx / zoom);
            y_move.set(g.element_start[1] + dy / zoom);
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

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{InteractionContext, PointerEventKind, ViewTree};

    fn click(tree: &mut ViewTree, cx: &mut InteractionContext, x: f32, y: f32) {
        tree.handle_pointer_event(cx, PointerEvent::new(x, y), PointerEventKind::Down);
        tree.handle_pointer_event(cx, PointerEvent::new(x, y), PointerEventKind::Up);
    }

    /// The default scene's upper panel (240×200 at (60,30), turned 25°)
    /// must select where it paints, not where it is laid out.
    #[test]
    fn clicks_select_the_rotated_panel_where_it_paints() {
        let state = WorkshopState::default_scene();
        let mut tree = ViewTree::new(scene_frame(&state)).expect("tree");
        tree.compute_layout(SCENE_W, SCENE_H).expect("layout");
        let mut cx = InteractionContext::new();

        // Below the layout rect's bottom edge (y=230), inside the turned
        // panel's swung-out bottom-right corner.
        click(&mut tree, &mut cx, 240.0, 250.0);
        assert_eq!(state.selected.get_untracked(), Some(ElementId(3)));

        // The layout rect's top-left corner is empty once the panel turns;
        // the lower panel underneath takes the click.
        click(&mut tree, &mut cx, 62.0, 32.0);
        assert_eq!(state.selected.get_untracked(), Some(ElementId(1)));
    }
}
