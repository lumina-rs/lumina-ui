//! GPU integration tests for interactive `canvas(&GpuCanvas)` and
//! `foreign_viewport(ForeignTextureId)` with runtime resize texture swapping
//! and `SetupContext::on_pre_render`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use lumina::{EventResult, GpuCanvas};
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestError, TestHarness, by_label};

#[test]
fn interactive_canvas_gpu_click_updates_rendered_pixels() -> Result<(), TestError> {
    let active = Rc::new(Cell::new(false));
    let active_paint = Rc::clone(&active);

    let plot = GpuCanvas::new(move |cx: &mut CanvasContext<'_>| {
        let color = if active_paint.get() {
            wgpu::Color {
                r: 0.90,
                g: 0.25,
                b: 0.10,
                a: 1.0,
            }
        } else {
            wgpu::Color {
                r: 0.08,
                g: 0.55,
                b: 0.85,
                a: 1.0,
            }
        };
        let _pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("interactive_canvas_test"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: cx.target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        });
    });

    let active_in = Rc::clone(&active);
    let mut harness = TestHarness::new_gpu(240, 180, move || {
        let a = Rc::clone(&active_in);
        canvas(&plot)
            .key("gpu-canvas-vp")
            .label("Interactive GPU canvas")
            .size(200.0, 140.0)
            .on_input(move |event| {
                if matches!(event, ViewportEvent::PointerDown(_)) {
                    a.set(true);
                }
                EventResult::Consume
            })
            .build()
    })?;

    let before = harness.render()?;
    assert!(before.fidelity().is_complete());
    let px_before = before.pixel(100, 70).expect("pixel inside canvas");
    assert!(
        px_before[2] > px_before[0],
        "expected blue-dominant initial clear, got {px_before:?}"
    );

    harness.click(&by_label("Interactive GPU canvas"))?;
    let after = harness.render()?;
    assert!(after.fidelity().is_complete());
    let px_after = after.pixel(100, 70).expect("pixel inside canvas");
    assert!(
        px_after[0] > px_after[2],
        "expected red-dominant clear after click, got {px_after:?}"
    );

    Ok(())
}

#[cfg(feature = "app-runner")]
#[test]
fn foreign_viewport_setup_pre_render_click_and_same_frame_resize() -> Result<(), TestError> {
    use std::sync::Arc;

    struct ExternalRenderer {
        device: Arc<wgpu::Device>,
        _texture: wgpu::Texture,
        view: Arc<wgpu::TextureView>,
        width: u32,
        height: u32,
        clicked: bool,
    }

    impl ExternalRenderer {
        fn new(device: Arc<wgpu::Device>, width: u32, height: u32) -> Self {
            let (texture, view) = Self::alloc(&device, width, height);
            Self {
                device,
                _texture: texture,
                view,
                width,
                height,
                clicked: false,
            }
        }

        fn alloc(
            device: &wgpu::Device,
            width: u32,
            height: u32,
        ) -> (wgpu::Texture, Arc<wgpu::TextureView>) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("foreign_viewport_test_tex"),
                size: wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));
            (texture, view)
        }

        fn resize(&mut self, width: u32, height: u32) -> Arc<wgpu::TextureView> {
            let (texture, view) = Self::alloc(&self.device, width, height);
            self._texture = texture;
            self.view = Arc::clone(&view);
            self.width = width;
            self.height = height;
            view
        }

        fn render(&self, device: &wgpu::Device) -> wgpu::CommandBuffer {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("foreign_viewport_pre_render"),
            });
            let color = if self.clicked {
                wgpu::Color {
                    r: 0.95,
                    g: 0.45,
                    b: 0.05,
                    a: 1.0,
                }
            } else {
                wgpu::Color {
                    r: 0.05,
                    g: 0.80,
                    b: 0.25,
                    a: 1.0,
                }
            };
            {
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("foreign_clear"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(color),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    ..Default::default()
                });
            }
            encoder.finish()
        }
    }

    let external: Rc<RefCell<Option<ExternalRenderer>>> = Rc::new(RefCell::new(None));
    let tex_id: Signal<Option<ForeignTextureId>> = Signal::new(None);

    let ext_setup = Rc::clone(&external);
    let id_setup = tex_id.clone();

    let ext_build = Rc::clone(&external);
    let id_build = tex_id.clone();

    let app_builder = lumina_ui::app("Foreign Viewport Test")
        .size(300, 200)
        .on_setup(move |ctx| {
            let ext = ExternalRenderer::new(ctx.device_arc(), 64, 64);
            let id = ctx
                .register_foreign_texture(Arc::clone(&ext.view))
                .expect("register foreign texture");
            id_setup.set(Some(id));
            *ext_setup.borrow_mut() = Some(ext);

            let ext_render = Rc::clone(&ext_setup);
            ctx.on_pre_render(move |device, _queue| {
                ext_render.borrow().as_ref().map(|r| r.render(device))
            });
        })
        .build(move |cx| {
            let Some(id) = id_build.get() else {
                return vstack([]).build();
            };
            let foreign = cx.foreign_textures();
            let ext_in = Rc::clone(&ext_build);

            foreign_viewport(id)
                .key("ext-vp")
                .label("External renderer")
                .flex_grow(1.0)
                .on_input(move |event| match event {
                    ViewportEvent::PointerDown(_) => {
                        if let Some(ext) = ext_in.borrow_mut().as_mut() {
                            ext.clicked = true;
                        }
                        EventResult::Consume
                    }
                    ViewportEvent::Resize(r) => {
                        if let Some(ext) = ext_in.borrow_mut().as_mut() {
                            let new_view = ext.resize(r.physical_width, r.physical_height);
                            foreign.update(id, new_view);
                        }
                        EventResult::Consume
                    }
                    _ => EventResult::Propagate,
                })
                .build()
        });

    let mut harness = TestHarness::from_app_gpu(app_builder)?;

    // Initial layout should already have resized the foreign texture to 300×200.
    {
        let ext = external.borrow();
        let ext = ext.as_ref().expect("external renderer initialized");
        assert_eq!((ext.width, ext.height), (300, 200));
    }

    // Frame 1: pre-render clears foreign texture green, flushed resize applies on same frame.
    let frame1 = harness.render()?;
    assert!(frame1.fidelity().is_complete());
    let px1 = frame1.pixel(150, 100).expect("center pixel");
    assert!(
        px1[1] > px1[0] && px1[1] > px1[2],
        "expected green-dominant foreign texture before click, got {px1:?}"
    );

    // Click flips the external renderer to orange.
    harness.click(&by_label("External renderer"))?;
    let frame2 = harness.render()?;
    assert!(frame2.fidelity().is_complete());
    let px2 = frame2.pixel(150, 100).expect("center pixel");
    assert!(
        px2[0] > px2[1] && px2[0] > px2[2],
        "expected orange-dominant foreign texture after click, got {px2:?}"
    );

    // Resizing the harness resizes the external texture and composites cleanly at new size.
    harness.resize(460, 280)?;
    {
        let ext = external.borrow();
        let ext = ext.as_ref().expect("external renderer initialized");
        assert_eq!((ext.width, ext.height), (460, 280));
    }
    let frame3 = harness.render()?;
    assert!(frame3.fidelity().is_complete());
    let px3 = frame3.pixel(420, 250).expect("expanded corner pixel");
    assert!(
        px3[0] > px3[1] && px3[0] > px3[2],
        "expected resized foreign texture to fill expanded bounds, got {px3:?}"
    );

    Ok(())
}
