//! Interactive viewport widget for foreign GPU textures and shared input
//! forwarding for custom GPU surfaces.
//!
//! Two complementary paths embed custom `wgpu` rendering into a `lumina-ui`
//! layout:
//!
//! - [`canvas()`](crate::canvas) wraps a layout-managed
//!   [`GpuCanvas`](lumina::GpuCanvas) where Lumina owns texture allocation,
//!   HiDPI resizing, and `CommandEncoder` submission.
//! - [`foreign_viewport()`] wraps a caller-owned
//!   [`ForeignTextureId`](lumina::ForeignTextureId) rendered on the shared
//!   `wgpu::Device` (such as a web engine, PDF renderer, terminal grid, video
//!   decoder, or game viewport).
//!
//! Both share [`ViewportEvent`] for local-coordinate pointer, scroll, magnify,
//! keyboard, focus, optional IME, and layout-resize forwarding.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! let view = foreign_viewport(texture_id)
//!     .label("3D scene")
//!     .flex_grow(1.0)
//!     .cursor(CursorStyle::Crosshair)
//!     .on_input(|event| match event {
//!         ViewportEvent::PointerDown(_) => EventResult::ConsumeAndCapture,
//!         ViewportEvent::PointerUp(_) => EventResult::Release,
//!         ViewportEvent::Resize(r) => {
//!             // Recreate the foreign texture at (r.physical_width, r.physical_height)
//!             // and call `ctx.foreign_textures().update(texture_id, new_view)`.
//!             EventResult::Consume
//!         }
//!         _ => EventResult::Propagate,
//!     })
//!     .build();
//! ```

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use lumina::{
    CursorStyle, EventResult, ForeignTextureId, GesturePhase, ImeEvent, KeyEvent, MagnifyEvent,
    Modifiers, PointerEvent, Radius, Rect, Role, ScrollEvent, ScrollPhase, View, ViewTree,
};

use crate::theme::ThemeContext;
use crate::widgets::claim_scoped_key;
use crate::widgets::focus::focus_on_itself;

/// Scroll event translated into a viewport's local coordinate space.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ViewportScrollEvent {
    /// X position in window logical coordinates.
    pub x: f32,
    /// Y position in window logical coordinates.
    pub y: f32,
    /// X position relative to the viewport's rendered origin (logical pixels).
    pub local_x: f32,
    /// Y position relative to the viewport's rendered origin (logical pixels).
    pub local_y: f32,
    /// Width of the viewport in logical pixels.
    pub view_width: f32,
    /// Height of the viewport in logical pixels.
    pub view_height: f32,
    /// Horizontal scroll delta in logical pixels (positive scrolls right).
    pub delta_x: f32,
    /// Vertical scroll delta in logical pixels (positive scrolls toward content top).
    pub delta_y: f32,
    /// `true` for continuous pixel-precise trackpad scrolling; `false` for discrete
    /// mouse wheel (deltas are already normalized to logical pixels in both cases).
    pub precise: bool,
    /// Scroll gesture lifecycle phase.
    pub phase: ScrollPhase,
    /// `true` when this event is OS-provided post-lift momentum.
    pub momentum: bool,
    /// Active modifier keys.
    pub modifiers: Modifiers,
}

impl ViewportScrollEvent {
    /// Builds a viewport-local scroll event from a window-space [`ScrollEvent`]
    /// and the viewport's rendered `bounds`.
    pub(crate) fn from_event(event: ScrollEvent, bounds: Rect) -> Self {
        Self {
            x: event.x,
            y: event.y,
            local_x: event.x - bounds.x,
            local_y: event.y - bounds.y,
            view_width: bounds.width,
            view_height: bounds.height,
            delta_x: event.delta_x,
            delta_y: event.delta_y,
            precise: event.precise,
            phase: event.phase,
            momentum: event.momentum,
            modifiers: event.modifiers,
        }
    }

    /// Vertical scroll intent in document space: positive scrolls toward the
    /// content's top, negative toward the bottom.
    #[inline]
    pub fn scroll_up_amount(&self) -> f32 {
        self.delta_y
    }
}

/// Pinch-to-zoom / magnify gesture translated into a viewport's local
/// coordinate space.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ViewportMagnifyEvent {
    /// X position in window logical coordinates.
    pub x: f32,
    /// Y position in window logical coordinates.
    pub y: f32,
    /// X position relative to the viewport's rendered origin (logical pixels).
    pub local_x: f32,
    /// Y position relative to the viewport's rendered origin (logical pixels).
    pub local_y: f32,
    /// Width of the viewport in logical pixels.
    pub view_width: f32,
    /// Height of the viewport in logical pixels.
    pub view_height: f32,
    /// Incremental magnification delta (positive zooms in, negative zooms out).
    pub delta: f32,
    /// Gesture lifecycle phase.
    pub phase: GesturePhase,
    /// Active modifier keys.
    pub modifiers: Modifiers,
}

impl ViewportMagnifyEvent {
    /// Builds a viewport-local magnify event from a window-space
    /// [`MagnifyEvent`] and the viewport's rendered `bounds`.
    pub(crate) fn from_event(event: MagnifyEvent, bounds: Rect) -> Self {
        Self {
            x: event.x,
            y: event.y,
            local_x: event.x - bounds.x,
            local_y: event.y - bounds.y,
            view_width: bounds.width,
            view_height: bounds.height,
            delta: event.delta,
            phase: event.phase,
            modifiers: event.modifiers,
        }
    }
}

/// Dimensions reported when a viewport's laid-out size or display scale factor
/// changes.
///
/// Only emitted when both `logical_width > 0.0` and `logical_height > 0.0`, so
/// `physical_width` and `physical_height` are always at least `1` and safe to
/// pass directly to `wgpu::Device::create_texture`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ViewportResizeEvent {
    /// Laid-out width in logical pixels.
    pub logical_width: f32,
    /// Laid-out height in logical pixels.
    pub logical_height: f32,
    /// Target texture width in physical pixels (always at least `1`).
    pub physical_width: u32,
    /// Target texture height in physical pixels (always at least `1`).
    pub physical_height: u32,
    /// Effective display scale factor (physical pixels per logical pixel).
    pub scale_factor: f32,
}

/// Input and lifecycle events forwarded by [`ForeignViewport`] and interactive
/// [`Canvas`](crate::Canvas) widgets.
///
/// Handlers return an [`EventResult`] to control propagation and pointer
/// capture: return [`EventResult::ConsumeAndCapture`] on
/// [`PointerDown`](Self::PointerDown) and [`EventResult::Release`] on
/// [`PointerUp`](Self::PointerUp) to keep receiving drag moves outside the
/// viewport bounds, or [`EventResult::Propagate`] to let unhandled scroll
/// wheels or shortcuts bubble to ancestor widgets.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ViewportEvent {
    /// Pointer button pressed inside the viewport (`local_x`/`local_y` are
    /// viewport-local logical coordinates).
    PointerDown(PointerEvent),
    /// Pointer button released (delivered to the viewport while captured or
    /// hovered).
    PointerUp(PointerEvent),
    /// Pointer moved across the viewport (or anywhere while captured).
    PointerMove(PointerEvent),
    /// Pointer entered the viewport bounds.
    MouseEnter(PointerEvent),
    /// Pointer left the viewport bounds.
    MouseLeave(PointerEvent),
    /// Scroll wheel or trackpad gesture over the viewport with local
    /// coordinates.
    Scroll(ViewportScrollEvent),
    /// Pinch-to-zoom / magnify gesture over the viewport with local
    /// coordinates.
    Magnify(ViewportMagnifyEvent),
    /// Key press or character input while the viewport is focused.
    KeyDown(KeyEvent),
    /// Key release while the viewport is focused.
    KeyUp(KeyEvent),
    /// IME composition or commit event while the viewport is focused (emitted
    /// only when `.accepts_ime(true)` is configured).
    Ime(ImeEvent),
    /// The viewport gained keyboard focus.
    Focus,
    /// The viewport lost keyboard focus.
    Blur,
    /// The viewport's laid-out size or display scale factor changed.
    Resize(ViewportResizeEvent),
}

type ViewportInputHandler = Rc<dyn Fn(&ViewportEvent) -> EventResult>;

struct ViewportRegistration {
    handler: ViewportInputHandler,
    bounds: Rc<Cell<Rect>>,
}

#[derive(Default)]
pub(crate) struct ViewportRegistryState {
    registry: HashMap<String, ViewportRegistration>,
    last_sizes: HashMap<String, ViewportResizeEvent>,
}

impl ViewportRegistryState {
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub(crate) fn clear(&mut self) {
        self.registry.clear();
        self.last_sizes.clear();
    }
}

fn register_viewport(key: String, handler: ViewportInputHandler, bounds: Rc<Cell<Rect>>) {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .viewport_registry
            .borrow_mut()
            .registry
            .insert(key, ViewportRegistration { handler, bounds });
    });
}

/// Clears thread-local viewport tracking state.
///
/// Called by [`TestHarness`](crate::testing::TestHarness) on drop so parallel
/// tests never leak viewport registrations across runs.
#[cfg(any(feature = "test-harness", test))]
pub(crate) fn clear_viewport_registry() {
    crate::window_scope::with_ambient(|ambient| {
        let mut state = ambient.viewport_registry.borrow_mut();
        state.registry.clear();
        state.last_sizes.clear();
    });
}

/// Updates cached on-screen bounds for every mounted interactive viewport and
/// emits [`ViewportEvent::Resize`] for any viewport whose laid-out size or
/// scale factor changed.
///
/// `AppBuilder`'s windowed, headless, and `TestHarness` runners invoke this
/// automatically after layout (before frame rendering, so a foreign renderer
/// that swaps its texture on `ViewportEvent::Resize` renders at the new size
/// on the very same frame). Custom embedders driving a `ViewTree` manually can
/// call this right after `ViewTree::compute_layout` alongside
/// [`apply_measured_sizes`](crate::apply_measured_sizes).
///
/// Returns `true` when at least one viewport emitted a resize event.
pub fn sync_viewports(tree: &ViewTree, scale_factor: f32) -> bool {
    let valid_scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };

    // Clone entries out before invoking any user handlers: a resize handler
    // may write a signal that triggers a synchronous rebuild and re-registers
    // into `VIEWPORT_REGISTRY`.
    let entries: Vec<(String, ViewportInputHandler, Rc<Cell<Rect>>)> =
        crate::window_scope::with_ambient(|ambient| {
            ambient
                .viewport_registry
                .borrow()
                .registry
                .iter()
                .map(|(k, reg)| (k.clone(), Rc::clone(&reg.handler), Rc::clone(&reg.bounds)))
                .collect()
        });

    if entries.is_empty() {
        return false;
    }

    let mut missing_keys: Vec<String> = Vec::new();
    let mut pending_resizes: Vec<(ViewportInputHandler, ViewportResizeEvent)> = Vec::new();

    for (key, handler, bounds_cell) in entries {
        let Some((owner_tree, id, layout_rect)) = crate::find_tree_with_key(tree, &key) else {
            missing_keys.push(key);
            continue;
        };

        let rendered_rect = owner_tree.get_rendered_bounds(id).unwrap_or(layout_rect);
        bounds_cell.set(rendered_rect);

        if !layout_rect.width.is_finite()
            || !layout_rect.height.is_finite()
            || layout_rect.width <= 0.0
            || layout_rect.height <= 0.0
        {
            continue;
        }

        let physical_width = (layout_rect.width * valid_scale)
            .round()
            .clamp(1.0, u32::MAX as f32) as u32;
        let physical_height = (layout_rect.height * valid_scale)
            .round()
            .clamp(1.0, u32::MAX as f32) as u32;

        let next = ViewportResizeEvent {
            logical_width: layout_rect.width,
            logical_height: layout_rect.height,
            physical_width,
            physical_height,
            scale_factor: valid_scale,
        };

        let changed = crate::window_scope::with_ambient(|ambient| {
            let mut state = ambient.viewport_registry.borrow_mut();
            let last_sizes = &mut state.last_sizes;
            let should_emit = match last_sizes.get(&key) {
                None => true,
                Some(prev) => {
                    (prev.logical_width - next.logical_width).abs() > 0.5
                        || (prev.logical_height - next.logical_height).abs() > 0.5
                        || prev.physical_width != next.physical_width
                        || prev.physical_height != next.physical_height
                        || (prev.scale_factor - next.scale_factor).abs() > 1e-4
                }
            };
            if should_emit {
                last_sizes.insert(key.clone(), next);
            }
            should_emit
        });

        if changed {
            tracing::trace!(
                key = key.as_str(),
                logical_width = next.logical_width,
                logical_height = next.logical_height,
                physical_width = next.physical_width,
                physical_height = next.physical_height,
                scale_factor = next.scale_factor,
                "viewport resized"
            );
            pending_resizes.push((handler, next));
        }
    }

    if !missing_keys.is_empty() {
        tracing::trace!(count = missing_keys.len(), "pruned unmounted viewports");
        crate::window_scope::with_ambient(|ambient| {
            let mut state = ambient.viewport_registry.borrow_mut();
            for key in &missing_keys {
                state.registry.remove(key);
                state.last_sizes.remove(key);
            }
        });
    }

    let resized = !pending_resizes.is_empty();
    for (handler, resize) in pending_resizes {
        let _ = handler(&ViewportEvent::Resize(resize));
    }
    resized
}

/// Shared configuration and input-forwarding builder state used by both
/// [`ForeignViewport`] and [`Canvas`](crate::Canvas).
pub(crate) struct ViewportConfig {
    pub(crate) key: Option<String>,
    pub(crate) label: Option<String>,
    pub(crate) role: Option<Role>,
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) min_width: Option<f32>,
    pub(crate) min_height: Option<f32>,
    pub(crate) flex_grow: Option<f32>,
    pub(crate) corner_radius: Radius,
    pub(crate) cursor: Option<CursorStyle>,
    pub(crate) focusable: Option<bool>,
    pub(crate) show_focus_ring: bool,
    pub(crate) accepts_ime: bool,
    pub(crate) on_input: Option<ViewportInputHandler>,
}

impl Default for ViewportConfig {
    fn default() -> Self {
        Self {
            key: None,
            label: None,
            role: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            flex_grow: None,
            corner_radius: Radius::None,
            cursor: None,
            focusable: None,
            show_focus_ring: true,
            accepts_ime: false,
            on_input: None,
        }
    }
}

impl ViewportConfig {
    pub(crate) fn apply_to_view(
        self,
        mut view: View,
        default_key_prefix: &str,
        default_non_interactive_role: Role,
    ) -> View {
        let is_interactive = self.on_input.is_some();
        let is_focusable = self.focusable.unwrap_or(is_interactive);
        let role = self.role.unwrap_or(if is_interactive {
            Role::Group
        } else {
            default_non_interactive_role
        });

        let resolved_key = if let Some(key) = self.key {
            Some(key)
        } else if is_interactive || is_focusable {
            Some(claim_scoped_key(default_key_prefix, None))
        } else {
            None
        };

        let width = self.width;
        let height = self.height;
        let min_width = self.min_width;
        let min_height = self.min_height;
        let flex_grow = self.flex_grow;
        let corner_radius = self.corner_radius;
        let cursor = self.cursor;

        // Mutate via `with_style` rather than replacing `Style::new()` so
        // texture bindings installed by `View::foreign_texture` / `gpu_canvas`
        // are preserved intact.
        view = view
            .with_style(move |mut style| {
                style = style.corner_radius(corner_radius);
                if let Some(w) = width {
                    style = style.width(w);
                }
                if let Some(h) = height {
                    style = style.height(h);
                }
                if let Some(mw) = min_width {
                    style = style.min_width(mw);
                }
                if let Some(mh) = min_height {
                    style = style.min_height(mh);
                }
                if let Some(grow) = flex_grow {
                    style = style.flex_grow(grow);
                }
                if let Some(c) = cursor {
                    style = style.cursor(c);
                }
                style
            })
            .role(role);
        if let Some(ref key) = resolved_key {
            view = view.key(key.clone());
        }
        if let Some(label) = self.label {
            view = view.label(label);
        }
        if is_focusable {
            view = view.focusable(true);
            if self.show_focus_ring {
                let theme = ThemeContext::current_theme();
                let focus = theme.focus_ring();
                view = focus_on_itself(view, focus.style, focus.width, focus.color, focus.offset);
            }
        }

        if let Some(handler) = self.on_input {
            let bounds = Rc::new(Cell::new(Rect::default()));
            if let Some(key) = resolved_key {
                // Seed bounds from any previous layout pass if already known so
                // scroll/magnify arriving before the next layout still have
                // valid local coordinates.
                crate::window_scope::with_ambient(|ambient| {
                    if let Some(prev) = ambient.viewport_registry.borrow().registry.get(&key) {
                        bounds.set(prev.bounds.get());
                    }
                });
                register_viewport(key, Rc::clone(&handler), Rc::clone(&bounds));
            }

            let h = Rc::clone(&handler);
            view = view.on_pointer_down(move |e| h(&ViewportEvent::PointerDown(*e)));

            let h = Rc::clone(&handler);
            view = view.on_pointer_up(move |e| h(&ViewportEvent::PointerUp(*e)));

            let h = Rc::clone(&handler);
            view = view.on_pointer_move(move |e| h(&ViewportEvent::PointerMove(*e)));

            let h = Rc::clone(&handler);
            view = view.on_mouse_enter(move |e| h(&ViewportEvent::MouseEnter(*e)));

            let h = Rc::clone(&handler);
            view = view.on_mouse_leave(move |e| h(&ViewportEvent::MouseLeave(*e)));

            let h = Rc::clone(&handler);
            let b = Rc::clone(&bounds);
            view = view.on_scroll(move |e| {
                h(&ViewportEvent::Scroll(ViewportScrollEvent::from_event(
                    *e,
                    b.get(),
                )))
            });

            let h = Rc::clone(&handler);
            let b = Rc::clone(&bounds);
            view = view.on_magnify(move |e| {
                h(&ViewportEvent::Magnify(ViewportMagnifyEvent::from_event(
                    *e,
                    b.get(),
                )))
            });

            let h = Rc::clone(&handler);
            view = view.on_key_down(move |e| h(&ViewportEvent::KeyDown(e.clone())));

            let h = Rc::clone(&handler);
            view = view.on_key_up(move |e| h(&ViewportEvent::KeyUp(e.clone())));

            let h = Rc::clone(&handler);
            view = view.on_focus(move || h(&ViewportEvent::Focus));

            let h = Rc::clone(&handler);
            view = view.on_blur(move || h(&ViewportEvent::Blur));

            // Only attach an IME handler when opted in: `View::on_ime` marks
            // the view as `a11y.editable = true`, which tells screen readers
            // it is a text input and summons mobile soft keyboards on tap.
            if self.accepts_ime {
                let h = Rc::clone(&handler);
                view = view.on_ime(move |e| h(&ViewportEvent::Ime(e.clone())));
            }
        }

        view
    }
}

/// Interactive viewport widget displaying a caller-owned
/// [`ForeignTextureId`](lumina::ForeignTextureId).
///
/// Created via [`foreign_viewport()`]. Configure layout sizing, corner
/// rounding, accessibility metadata, cursor, IME opt-in, and an
/// [`on_input`](Self::on_input) handler, then call [`.build()`](Self::build)
/// (or `.into()`) to produce a [`View`].
pub struct ForeignViewport {
    texture: ForeignTextureId,
    config: ViewportConfig,
}

/// Creates a viewport widget displaying the externally-rendered texture
/// registered as `texture`.
///
/// Register textures on [`SetupContext::register_foreign_texture`](crate::SetupContext::register_foreign_texture)
/// (or [`Renderer::register_foreign_texture`](lumina::Renderer::register_foreign_texture))
/// and push resized texture views at runtime through
/// [`AppContext::foreign_textures`](crate::AppContext::foreign_textures).
pub fn foreign_viewport(texture: ForeignTextureId) -> ForeignViewport {
    ForeignViewport {
        texture,
        config: ViewportConfig::default(),
    }
}

impl ForeignViewport {
    /// Sets a stable key on the viewport view.
    ///
    /// Recommended whenever viewports are added, removed, or reordered
    /// dynamically so focus, capture, and resize tracking stay attached to the
    /// same viewport across rebuilds.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.config.key = Some(key.into());
        self
    }

    /// Sets the accessibility label announced by screen readers.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.config.label = Some(label.into());
        self
    }

    /// Alias for [`label`](Self::label), matching [`Image::alt`](crate::Image::alt)
    /// and [`Canvas::alt`](crate::Canvas::alt).
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.config.label = Some(alt.into());
        self
    }

    /// Overrides the accessibility role.
    ///
    /// Defaults to [`Role::Group`] when [`on_input`](Self::on_input) is set
    /// and [`Role::Image`] when non-interactive.
    pub fn role(mut self, role: Role) -> Self {
        self.config.role = Some(role);
        self
    }

    /// Sets the width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.config.width = Some(width);
        self
    }

    /// Sets the height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.config.height = Some(height);
        self
    }

    /// Sets both width and height in logical pixels.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.config.width = Some(width);
        self.config.height = Some(height);
        self
    }

    /// Sets the minimum width in logical pixels.
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.config.min_width = Some(min_width);
        self
    }

    /// Sets the minimum height in logical pixels.
    pub fn min_height(mut self, min_height: f32) -> Self {
        self.config.min_height = Some(min_height);
        self
    }

    /// Sets both minimum width and minimum height in logical pixels.
    pub fn min_size(mut self, min_width: f32, min_height: f32) -> Self {
        self.config.min_width = Some(min_width);
        self.config.min_height = Some(min_height);
        self
    }

    /// Sets the flex-grow factor so the viewport expands to fill available
    /// space inside a flex container.
    pub fn flex_grow(mut self, grow: f32) -> Self {
        self.config.flex_grow = Some(grow);
        self
    }

    /// Sets the corner radius for rounded viewport presentation.
    pub fn corner_radius(mut self, radius: Radius) -> Self {
        self.config.corner_radius = radius;
        self
    }

    /// Sets the pointer cursor shown while hovering this viewport.
    pub fn cursor(mut self, cursor: CursorStyle) -> Self {
        self.config.cursor = Some(cursor);
        self
    }

    /// Controls whether the viewport participates in keyboard focus and Tab
    /// navigation.
    ///
    /// Defaults to `true` when [`on_input`](Self::on_input) is set, and
    /// `false` otherwise.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.config.focusable = Some(focusable);
        self
    }

    /// Controls whether the theme's focus ring is drawn when this viewport is
    /// keyboard-focused (defaults to `true`).
    pub fn show_focus_ring(mut self, show: bool) -> Self {
        self.config.show_focus_ring = show;
        self
    }

    /// Enables IME composition and commit forwarding
    /// ([`ViewportEvent::Ime`]) for embedded text-editing viewports (web
    /// browsers, terminals, code editors).
    ///
    /// Defaults to `false` so non-text viewports (3D scenes, charts, video
    /// surfaces) are not marked editable for screen readers or mobile soft
    /// keyboards.
    pub fn accepts_ime(mut self, accepts: bool) -> Self {
        self.config.accepts_ime = accepts;
        self
    }

    /// Registers a unified handler receiving pointer, scroll, magnify,
    /// keyboard, focus, optional IME, and layout-resize events for this
    /// viewport.
    pub fn on_input(mut self, handler: impl Fn(&ViewportEvent) -> EventResult + 'static) -> Self {
        self.config.on_input = Some(Rc::new(handler));
        self
    }

    /// Builds the viewport into a [`View`].
    pub fn build(self) -> View {
        let view = View::new().foreign_texture(self.texture);
        let default_key = format!("foreign-viewport-{:?}", self.texture);
        self.config.apply_to_view(view, &default_key, Role::Image)
    }
}

impl From<ForeignViewport> for View {
    fn from(widget: ForeignViewport) -> Self {
        widget.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{InteractionContext, Key};
    use std::cell::RefCell;

    #[test]
    fn viewport_scroll_and_magnify_translate_to_local_coords() {
        let bounds = Rect {
            x: 120.0,
            y: 40.0,
            width: 300.0,
            height: 200.0,
        };
        let scroll = ScrollEvent::new(170.0, 95.0, -4.0, 12.0)
            .with_precise(true)
            .with_phase(ScrollPhase::Moved);
        let local_scroll = ViewportScrollEvent::from_event(scroll, bounds);
        assert!((local_scroll.local_x - 50.0).abs() < 1e-4);
        assert!((local_scroll.local_y - 55.0).abs() < 1e-4);
        assert!((local_scroll.view_width - 300.0).abs() < 1e-4);
        assert!((local_scroll.view_height - 200.0).abs() < 1e-4);
        assert!((local_scroll.scroll_up_amount() - 12.0).abs() < 1e-4);
        assert!(local_scroll.precise);

        let mag = MagnifyEvent::new(200.0, 100.0, 0.25, GesturePhase::Changed);
        let local_mag = ViewportMagnifyEvent::from_event(mag, bounds);
        assert!((local_mag.local_x - 80.0).abs() < 1e-4);
        assert!((local_mag.local_y - 60.0).abs() < 1e-4);
        assert!((local_mag.delta - 0.25).abs() < 1e-4);
    }

    #[test]
    fn viewport_config_does_not_mark_editable_unless_ime_opted_in() {
        clear_viewport_registry();
        let non_ime = ViewportConfig {
            key: Some("vp-no-ime".into()),
            on_input: Some(Rc::new(|_| EventResult::Consume)),
            ..Default::default()
        }
        .apply_to_view(View::new(), "vp", Role::Image);
        assert!(!non_ime.a11y().editable);
        assert_eq!(non_ime.a11y().role, Role::Group);
        let mut tree = ViewTree::new(non_ime).expect("tree");
        tree.compute_layout(200.0, 100.0).expect("layout");
        assert!(tree.focus_next(&InteractionContext::new(), false).is_some());

        let with_ime = ViewportConfig {
            key: Some("vp-ime".into()),
            accepts_ime: true,
            on_input: Some(Rc::new(|_| EventResult::Consume)),
            ..Default::default()
        }
        .apply_to_view(View::new(), "vp", Role::Image);
        assert!(with_ime.a11y().editable);
        clear_viewport_registry();
    }

    #[test]
    fn sync_viewports_emits_resize_once_on_change_and_prunes_unmounted() {
        clear_viewport_registry();
        let resizes: Rc<RefCell<Vec<ViewportResizeEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let events_log: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));

        let r = Rc::clone(&resizes);
        let log = Rc::clone(&events_log);
        let view = ViewportConfig {
            key: Some("vp-resize".into()),
            width: Some(200.0),
            height: Some(100.0),
            on_input: Some(Rc::new(move |ev| {
                match ev {
                    ViewportEvent::Resize(sz) => r.borrow_mut().push(*sz),
                    ViewportEvent::KeyDown(KeyEvent::Down {
                        key: Key::Space, ..
                    }) => log.borrow_mut().push("space"),
                    _ => {}
                }
                EventResult::Consume
            })),
            ..Default::default()
        }
        .apply_to_view(View::new(), "vp", Role::Image);

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");

        assert!(sync_viewports(&tree, 2.0));
        assert_eq!(resizes.borrow().len(), 1);
        assert_eq!(resizes.borrow()[0].physical_width, 400);
        assert_eq!(resizes.borrow()[0].physical_height, 200);
        assert!((resizes.borrow()[0].scale_factor - 2.0).abs() < 1e-6);

        // Second sync at identical size/scale is a no-op.
        assert!(!sync_viewports(&tree, 2.0));
        assert_eq!(resizes.borrow().len(), 1);

        // Scale-factor change triggers a resize even when logical size is unchanged.
        assert!(sync_viewports(&tree, 1.0));
        assert_eq!(resizes.borrow().len(), 2);
        assert_eq!(resizes.borrow()[1].physical_width, 200);
        assert_eq!(resizes.borrow()[1].physical_height, 100);

        // Keyboard dispatch reaches the focused viewport.
        let mut interaction = InteractionContext::new();
        interaction.set_focused(Some("vp-resize"));
        let consumed = tree.handle_key_event(
            &mut interaction,
            KeyEvent::down(Key::Space, Modifiers::default()),
        );
        assert!(consumed);
        assert_eq!(*events_log.borrow(), vec!["space"]);

        // Unmounting prunes registry entries cleanly.
        let empty = ViewTree::new(View::new()).expect("empty");
        assert!(!sync_viewports(&empty, 1.0));
        crate::window_scope::with_ambient(|a| {
            let state = a.viewport_registry.borrow();
            assert!(state.registry.is_empty());
            assert!(state.last_sizes.is_empty());
        });
    }
}
