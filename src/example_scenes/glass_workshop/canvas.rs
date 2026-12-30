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
    Color, ContentFit, EventResult, Key, KeyEvent, Overflow, PointerEvent, Radius, Space, Style,
    View,
};

use crate::layout::{hstack, label, spacer, vstack};
use crate::overlay::{Alignment, Popover};
use crate::theme::{TextTier, ThemeContext};
use crate::widgets::{ButtonVariant, HandleVisibility, button, rotatable};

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

/// Builds the 400×300 scene frame alone: the backdrop plus each element as
/// an absolutely-positioned child (later children render on top). This is
/// the exact view the canvas scales into its pane — exported so visual
/// tests render it at scene-frame size, chrome-free and at 1:1, and check
/// what the user actually sees.
pub fn scene_frame(state: &WorkshopState) -> View {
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
        scene_children.push(element_view(el, selected, state));
    }

    View::new()
        .key("workshop-scene")
        .style(Style::new().size(SCENE_W, SCENE_H))
        .children(scene_children)
}

/// Builds the canvas pane: the scene frame fitted to the pane in the same
/// layout pass via [`Style::content_fit`] (`Contain` for zoom-to-fit,
/// `Scale(p)` for fixed percentages) with the backdrop/zoom chrome pinned
/// to the pane's bottom-left corner.
///
/// Padding on the fit stage reserves [`FIT_MARGIN`] around the scene and
/// [`CHROME_STRIP`] at the bottom so fitted scenes never sit under the
/// controls; `Overflow::Hidden` on the outer pane clips zoomed scenes cleanly
/// at the pane edge without cropping inside `FIT_MARGIN`.
pub fn canvas(state: &WorkshopState) -> View {
    let fit = match state.zoom.get() {
        Zoom::Fit => ContentFit::Contain,
        Zoom::Percent(p) => ContentFit::Scale(p),
    };

    let stage = View::new()
        .key("workshop-stage")
        .style(
            Style::new()
                .fill()
                .padding_edges(
                    Space::Px(FIT_MARGIN),
                    Space::Px(FIT_MARGIN),
                    Space::Px(CHROME_STRIP + FIT_MARGIN),
                    Space::Px(FIT_MARGIN),
                )
                .content_fit(fit)
                .content_fit_scale_bounds(ZOOM_MIN, ZOOM_MAX),
        )
        .child(scene_frame(state));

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
        .child(stage)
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
    let backdrop_sel = state.canvas_store.select("backdrop", backdrop_idx);
    let backdrop = state.backdrop.clone();
    // An image backdrop has no option entry (there is no default image),
    // so the discriminant lookup finds none; the placeholder names it.
    let backdrop_select = crate::widgets::select_with_state(&backdrop_labels, &backdrop_sel)
        .placeholder("Image")
        .on_change(move |idx, _label| {
            let pattern = BACKDROP_OPTIONS[idx].1.clone();
            if backdrop.get_untracked() != pattern {
                backdrop.set(pattern);
            }
        })
        .build()
        .with_style(|s| s.width(148.0).min_width(0.0));

    let current_zoom = state.zoom.get();
    let zoom_idx = ZOOM_OPTIONS.iter().position(|(_, z)| *z == current_zoom);
    let zoom_labels: Vec<&str> = ZOOM_OPTIONS.iter().map(|(l, _)| *l).collect();
    let zoom_sel = state.canvas_store.select("zoom", zoom_idx);
    let zoom = state.zoom.clone();
    let zoom_select = crate::widgets::select_with_state(&zoom_labels, &zoom_sel)
        .on_change(move |idx, _label| {
            zoom.set(ZOOM_OPTIONS[idx].1);
        })
        .build()
        .with_style(|s| s.width(96.0).min_width(0.0));

    // Caption+select pairs are tight (sm); the two pairs separate with a
    // medium gap (md) so Backdrop, Zoom, Image…, and ? Shortcuts fit inside
    // the left pane without clipping.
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
                .right(spacing.md)
                .bottom(spacing.md)
                .row()
                .center()
                .gap(Space::Md),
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
        .placement(Alignment::TopEnd)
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
            let dup_hint = lumina::Shortcut::new(lumina::Modifier::Shift, lumina::Key::D).display();
            let theme_hint =
                lumina::Shortcut::new(lumina::Modifier::Primary, lumina::Key::D).display();
            let quit_hint = lumina::Shortcut::quit().display();
            vstack([
                label("Shortcuts")
                    .tier(TextTier::Callout)
                    .color(colors.text)
                    .build(),
                row(&dup_hint, "Duplicate element"),
                row("Delete / Backspace", "Delete element"),
                row("[ / ]", "Move layer back / forward"),
                row(rotate_hint, "Rotate / reset angle"),
                row("Drop image file", "Use as backdrop"),
                row("Esc", "Close popover / deselect"),
                row(&theme_hint, "Toggle Light / Dark theme"),
                row(&quit_hint, "Quit"),
            ])
            .gap(Space::Xs)
            .build()
            .with_style(|s| s.min_width(240.0))
        })
        .build()
}

/// The **Image…** button: a tool action (secondary surface), not a sixth
/// select entry — an entry would flip the visible label before the dialog
/// opens, and a cancelled dialog leaves nothing to rebuild it back. Opens a
/// non-blocking native file dialog so the window stays responsive.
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
            let state = state.clone();
            FileDialog::present_open_file(config, move |path| {
                let Some(path) = path else {
                    return;
                };
                if let Err(e) = state.set_backdrop_image(&path) {
                    FileDialog::present_error(
                        "Cannot use file as backdrop",
                        &format!("{}: {e}", path.display()),
                    );
                }
            });
        })
}

fn element_view(element: &Element, selected_id: Option<ElementId>, state: &WorkshopState) -> View {
    match element {
        Element::Lens(spec) => lens_view(spec, selected_id, state),
        Element::Decoration(spec) => deco_view(spec, selected_id, state),
    }
}

fn lens_view(spec: &LensSpec, selected_id: Option<ElementId>, state: &WorkshopState) -> View {
    let is_selected = selected_id == Some(spec.id);
    let z = spec.z.get();
    let style = shape_style(&spec.transform, z, is_selected).with_material(spec.material.get());
    let base = View::new()
        .key(format!("workshop-el-{}", spec.id.0))
        .style(style);
    wrap_interactive(base, spec.id, &spec.transform, is_selected, state)
}

fn deco_view(spec: &DecoSpec, selected_id: Option<ElementId>, state: &WorkshopState) -> View {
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
    wrap_interactive(base, spec.id, &spec.transform, is_selected, state)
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
/// `PointerEvent::scale` converts window-px pointer deltas into scene units
/// regardless of whether the stage is in [`Zoom::Fit`] or a fixed zoom step.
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
        // Slop is a screen-space feel threshold; the applied delta is in
        // scene units, so it divides by the view's painted scale.
        if g.pending && dx.hypot(dy) >= DRAG_SLOP_PX {
            g.pending = false;
            g.active = true;
        }
        if g.active {
            let scale = if e.scale > 0.0 { e.scale } else { 1.0 };
            x_move.set(g.element_start[0] + dx / scale);
            y_move.set(g.element_start[1] + dy / scale);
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

    /// `canvas()` fits the scene in the same layout pass when resized and
    /// divides pointer drag deltas by `PointerEvent::scale` so elements track
    /// the cursor 1:1 under `Zoom::Fit` without any `after_layout` loop.
    #[test]
    fn canvas_fits_in_same_layout_pass_and_drags_at_fitted_scale() {
        let state = WorkshopState::default_scene();
        let mut tree = ViewTree::new(canvas(&state)).expect("tree");

        // Pane 848×704 => content box (848 - 48) × (704 - 56 - 48) = 800×600 => exact 2.0× fit.
        tree.compute_layout(848.0, 704.0).expect("layout");
        let scene_id = tree.find_view_by_key("workshop-scene").expect("scene");
        let scale = tree.get_rendered_scale(scene_id).expect("scale");
        assert!((scale - 2.0).abs() < 1e-3, "expected 2.0× fit, got {scale}");
        let sb = tree.get_rendered_bounds(scene_id).expect("scene bounds");
        assert!((sb.x - 24.0).abs() < 1e-3 && (sb.y - 24.0).abs() < 1e-3);
        assert!((sb.width - 800.0).abs() < 1e-3 && (sb.height - 600.0).abs() < 1e-3);

        // Resize pane without rebuilding: fit updates in the same pass to 1.0×.
        tree.compute_layout(448.0, 404.0).expect("resize layout");
        let scale2 = tree.get_rendered_scale(scene_id).expect("scale2");
        assert!(
            (scale2 - 1.0).abs() < 1e-3,
            "expected immediate 1.0× fit after resize, got {scale2}"
        );

        // Back at 2.0×: drag the lower panel (ElementId(1)) by (+40, +20) window px.
        // Its scene coordinates should advance by (+20, +10) scene units.
        tree.compute_layout(848.0, 704.0).expect("2x layout");
        let el1_id = tree.find_view_by_key("workshop-el-1").expect("el 1");
        let el1_bounds = tree.get_rendered_bounds(el1_id).expect("el 1 bounds");
        let pos_of = |id: ElementId| -> (f32, f32) {
            let els = state.elements.get_untracked();
            let el = els.iter().find(|e| e.id() == id).expect("element");
            let t = el.transform();
            (t.x.get_untracked(), t.y.get_untracked())
        };
        let el1_before = pos_of(ElementId(1));
        let mut cx = InteractionContext::new();
        let start_x = el1_bounds.x + 12.0;
        let start_y = el1_bounds.y + 12.0;
        tree.handle_pointer_event(
            &mut cx,
            PointerEvent::new(start_x, start_y),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut cx,
            PointerEvent::new(start_x + 40.0, start_y + 20.0),
            PointerEventKind::Move,
        );
        tree.handle_pointer_event(
            &mut cx,
            PointerEvent::new(start_x + 40.0, start_y + 20.0),
            PointerEventKind::Up,
        );
        let el1_after = pos_of(ElementId(1));
        assert!(
            (el1_after.0 - (el1_before.0 + 20.0)).abs() < 1e-3
                && (el1_after.1 - (el1_before.1 + 10.0)).abs() < 1e-3,
            "expected (+20, +10) scene delta under 2× fit, got ({}, {}) -> ({}, {})",
            el1_before.0,
            el1_before.1,
            el1_after.0,
            el1_after.1
        );
    }
}
