//! Layout-managed GPU canvas widget.
//!
//! Wraps a [`GpuCanvas`](lumina::GpuCanvas) in a [`View`] with ergonomic
//! sizing, corner rounding, accessibility attributes, and optional interactive
//! input and resize forwarding via [`ViewportEvent`](crate::ViewportEvent).
//!
//! Construct the [`GpuCanvas`] once (outside your `build` closure, beside your
//! signals) and pass `&canvas` to [`canvas()`] on each rebuild. Lumina
//! allocates its backing texture on the shared `wgpu::Device`, resizes it when
//! layout or DPI scaling changes, invokes its painter before compositing (both
//! windowed and headless `--snap`), and frees the texture once unmounted.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! let plot = GpuCanvas::new(|cx: &mut CanvasContext<'_>| {
//!     let _pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
//!         label: Some("Chart Pass"),
//!         color_attachments: &[Some(wgpu::RenderPassColorAttachment {
//!             view: cx.target,
//!             resolve_target: None,
//!             ops: wgpu::Operations {
//!                 load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.08, g: 0.12, b: 0.22, a: 1.0 }),
//!                 store: wgpu::StoreOp::Store,
//!             },
//!             depth_slice: None,
//!         })],
//!         ..Default::default()
//!     });
//! });
//!
//! let card = canvas(&plot)
//!     .label("Revenue chart")
//!     .flex_grow(1.0)
//!     .corner_radius(Radius::Md)
//!     .on_input(|event| match event {
//!         ViewportEvent::PointerDown(_) => EventResult::ConsumeAndCapture,
//!         ViewportEvent::PointerUp(_) => EventResult::Release,
//!         _ => EventResult::Propagate,
//!     })
//!     .build();
//! ```

use std::rc::Rc;

use lumina::{CursorStyle, EventResult, GpuCanvas, Radius, Role, View};

use super::viewport::{ViewportConfig, ViewportEvent};

/// Builder for a layout-managed GPU canvas widget.
///
/// Created via [`canvas()`]. Configure sizing, corner rounding, accessibility
/// metadata, and optional [`on_input`](Self::on_input) forwarding, then call
/// [`.build()`](Self::build) (or `.into()`) to produce a [`View`].
pub struct Canvas {
    canvas: GpuCanvas,
    config: ViewportConfig,
}

/// Creates a layout-managed GPU canvas widget wrapping `canvas`.
///
/// Clones the lightweight [`GpuCanvas`] handle so the underlying painter state
/// and backing GPU texture persist across view rebuilds.
pub fn canvas(canvas: &GpuCanvas) -> Canvas {
    Canvas {
        canvas: canvas.clone(),
        config: ViewportConfig::default(),
    }
}

impl Canvas {
    /// Sets a stable key on the canvas view (useful for querying bounds or
    /// preserving pointer/hover/focus state across rebuilds).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.config.key = Some(key.into());
        self
    }

    /// Sets the accessibility label announced by screen readers.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.config.label = Some(label.into());
        self
    }

    /// Alias for [`label`](Self::label), matching [`Image::alt`](crate::Image::alt).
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

    /// Sets the flex-grow factor so the canvas expands to fill available space
    /// inside a flex container (and automatically resizes its GPU backing
    /// texture as the layout changes).
    pub fn flex_grow(mut self, grow: f32) -> Self {
        self.config.flex_grow = Some(grow);
        self
    }

    /// Sets the corner radius for rounded canvas presentation.
    pub fn corner_radius(mut self, radius: Radius) -> Self {
        self.config.corner_radius = radius;
        self
    }

    /// Sets the pointer cursor shown while hovering this canvas.
    pub fn cursor(mut self, cursor: CursorStyle) -> Self {
        self.config.cursor = Some(cursor);
        self
    }

    /// Controls whether the canvas participates in keyboard focus and Tab
    /// navigation.
    ///
    /// Defaults to `true` when [`on_input`](Self::on_input) is set, and
    /// `false` otherwise.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.config.focusable = Some(focusable);
        self
    }

    /// Controls whether the theme's focus ring is drawn when this canvas is
    /// keyboard-focused (defaults to `true`).
    pub fn show_focus_ring(mut self, show: bool) -> Self {
        self.config.show_focus_ring = show;
        self
    }

    /// Enables IME composition and commit forwarding
    /// ([`ViewportEvent::Ime`]) for text-editing GPU canvases (terminals,
    /// custom text editors).
    ///
    /// Defaults to `false` so charts, 3D viewports, and visualizers are not
    /// marked editable for screen readers or mobile soft keyboards.
    pub fn accepts_ime(mut self, accepts: bool) -> Self {
        self.config.accepts_ime = accepts;
        self
    }

    /// Registers a unified handler receiving pointer, scroll, magnify,
    /// keyboard, focus, optional IME, and layout-resize events for this canvas.
    pub fn on_input(mut self, handler: impl Fn(&ViewportEvent) -> EventResult + 'static) -> Self {
        self.config.on_input = Some(Rc::new(handler));
        self
    }

    /// Builds the canvas into a [`View`].
    pub fn build(self) -> View {
        let default_key = format!("canvas-{}", self.canvas.id().raw());
        let view = View::new().gpu_canvas(self.canvas);
        self.config.apply_to_view(view, &default_key, Role::Image)
    }
}

impl From<Canvas> for View {
    fn from(widget: Canvas) -> Self {
        widget.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::ViewTree;

    #[test]
    fn canvas_widget_attaches_handle_sizing_and_a11y_label() {
        let handle = GpuCanvas::new(|_| {});
        let view = canvas(&handle)
            .key("sales-plot")
            .label("Monthly revenue")
            .size(320.0, 180.0)
            .corner_radius(Radius::Md)
            .build();

        assert_eq!(view.get_key(), Some("sales-plot"));

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(640.0, 480.0).expect("layout");
        assert!(tree.has_foreign_textures());
        assert!(!tree.has_continuous_animations());

        let requests = tree.collect_gpu_canvas_requests(2.0);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].canvas.id(), handle.id());
        assert_eq!((requests[0].width, requests[0].height), (640, 360));
        assert_eq!(requests[0].logical_size, [320.0, 180.0]);
        assert!((requests[0].scale_factor - 2.0).abs() < 1e-6);
    }

    #[test]
    fn continuous_canvas_propagates_to_view_tree() {
        let handle = GpuCanvas::new(|_| {}).continuous(true);
        let view: View = canvas(&handle).flex_grow(1.0).into();
        let tree = ViewTree::new(view).expect("tree");
        assert!(tree.has_continuous_animations());
        assert!(tree.has_foreign_textures());
    }

    #[test]
    fn interactive_canvas_becomes_focusable_and_assigns_group_role() {
        let handle = GpuCanvas::new(|_| {});
        let view = canvas(&handle)
            .label("Orbit viewport")
            .cursor(CursorStyle::Grab)
            .on_input(|_| EventResult::Consume)
            .build();

        assert_eq!(view.a11y().role, Role::Group);
        assert!(!view.a11y().editable);
        assert!(view.get_key().is_some());
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(320.0, 200.0).expect("layout");
        assert!(
            tree.focus_next(&lumina::InteractionContext::new(), false)
                .is_some()
        );
    }
}
