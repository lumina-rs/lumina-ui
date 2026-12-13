//! Layout-managed GPU canvas widget.
//!
//! Wraps a [`GpuCanvas`](lumina::GpuCanvas) in a [`View`] with ergonomic
//! sizing, corner rounding, flex growth, and accessibility attributes.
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
//!     .build();
//! ```

use lumina::{GpuCanvas, Radius, Role, Style, View};

/// Builder for a layout-managed GPU canvas widget.
///
/// Created via [`canvas()`]. Configure sizing, corner rounding, and
/// accessibility label, then call [`.build()`](Self::build) (or `.into()`)
/// to produce a [`View`].
pub struct Canvas {
    canvas: GpuCanvas,
    key: Option<String>,
    label: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
    flex_grow: Option<f32>,
    corner_radius: Radius,
}

/// Creates a layout-managed GPU canvas widget wrapping `canvas`.
///
/// Clones the lightweight [`GpuCanvas`] handle so the underlying painter state
/// and backing GPU texture persist across view rebuilds.
pub fn canvas(canvas: &GpuCanvas) -> Canvas {
    Canvas {
        canvas: canvas.clone(),
        key: None,
        label: None,
        width: None,
        height: None,
        flex_grow: None,
        corner_radius: Radius::None,
    }
}

impl Canvas {
    /// Sets a stable key on the canvas view (useful for querying bounds or
    /// preserving pointer/hover state across rebuilds).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the accessibility label announced by screen readers.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Alias for [`label`](Self::label), matching [`Image::alt`](crate::Image::alt).
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.label = Some(alt.into());
        self
    }

    /// Sets the width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets both width and height in logical pixels.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    /// Sets the flex-grow factor so the canvas expands to fill available space
    /// inside a flex container (and automatically resizes its GPU backing
    /// texture as the layout changes).
    pub fn flex_grow(mut self, grow: f32) -> Self {
        self.flex_grow = Some(grow);
        self
    }

    /// Sets the corner radius for rounded canvas presentation.
    pub fn corner_radius(mut self, radius: Radius) -> Self {
        self.corner_radius = radius;
        self
    }

    /// Builds the canvas into a [`View`].
    pub fn build(self) -> View {
        let mut style = Style::new().corner_radius(self.corner_radius);
        if let Some(w) = self.width {
            style = style.width(w);
        }
        if let Some(h) = self.height {
            style = style.height(h);
        }
        if let Some(grow) = self.flex_grow {
            style = style.flex_grow(grow);
        }

        let mut view = View::new()
            .style(style)
            .gpu_canvas(self.canvas)
            .role(Role::Image);
        if let Some(key) = self.key {
            view = view.key(key);
        }
        if let Some(label) = self.label {
            view = view.label(label);
        }
        view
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
}
