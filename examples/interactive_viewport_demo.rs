//! Interactive GPU viewport showcase exercising both custom-rendering paths
//! side by side inside a resizable `split_view`:
//!
//! - **Left pane — `canvas(&GpuCanvas).on_input(...)`**: Lumina manages the
//!   backing texture and HiDPI resize automatically. Drag to pan, scroll or
//!   pinch to zoom around the cursor, press `R` to reset.
//! - **Right pane — `foreign_viewport(ForeignTextureId).on_input(...)`**: An
//!   independent external `wgpu` renderer owns its `wgpu::Texture`, renders
//!   via `SetupContext::on_pre_render`, and swaps its texture on the same
//!   frame through `AppContext::foreign_textures()` whenever `ViewportEvent::Resize`
//!   fires (including while dragging the split divider). Click or drag to move
//!   the focal beacon, scroll to shift hue, press `C` to reset.
//!
//! ```bash
//! cargo run --example interactive_viewport_demo
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use lumina::{
    AlignItems, ColorScheme, CursorStyle, EventResult, Key, KeyEvent, PreferenceOverrides, Radius,
    Shortcut, Signal, Space, clone,
};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::prelude::*;
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};
use lumina_ui::widgets::{
    ButtonVariant, ControlSize, button, split_view, status_bar, with_control_size,
};

const SHADER_WGSL: &str = r#"
struct Uniforms {
    resolution: vec2<f32>,
    pan: vec2<f32>,
    cursor: vec2<f32>,
    zoom: f32,
    phase: f32,
    hue_shift: f32,
    mode: f32,
    _pad: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
    );
    let p = positions[vid];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

fn palette(t: f32, shift: f32) -> vec3<f32> {
    let a = vec3<f32>(0.45, 0.48, 0.55);
    let b = vec3<f32>(0.42, 0.38, 0.42);
    let c = vec3<f32>(1.0, 1.0, 1.0);
    let d = vec3<f32>(0.02 + shift, 0.33 + shift, 0.67 + shift);
    return a + b * cos(6.28318 * (c * t + d));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let res = max(u.resolution, vec2<f32>(1.0, 1.0));
    let aspect = res.x / res.y;
    let p = (in.uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(aspect, 1.0);
    let world = p / max(u.zoom, 0.1) - u.pan;

    // Subtle procedural grid in world space
    let grid_uv = fract(world * 4.0);
    let grid_dist = min(min(grid_uv.x, 1.0 - grid_uv.x), min(grid_uv.y, 1.0 - grid_uv.y));
    let grid_line = 1.0 - smoothstep(0.0, 0.035 / max(u.zoom, 0.25), grid_dist);

    // Cursor in normalized viewport UV space
    let cursor_dist = length((in.uv - u.cursor) * vec2<f32>(aspect, 1.0));
    let reticle = 1.0 - smoothstep(0.012, 0.020, abs(cursor_dist - 0.045));
    let cursor_dot = 1.0 - smoothstep(0.008, 0.014, cursor_dist);

    if u.mode < 0.5 {
        // Left viewport: zoomable interference field + coordinate grid
        let r = length(world);
        let wave = 0.5 + 0.5 * sin(r * 16.0 - u.phase * 2.4);
        let ring = exp(-r * 1.4) * wave;
        let base_col = vec3<f32>(0.04, 0.06, 0.11);
        let field_col = palette(r * 0.45 - u.phase * 0.08, u.hue_shift) * (0.18 + 0.72 * ring);
        let col = mix(base_col + field_col, vec3<f32>(0.75, 0.85, 1.0), grid_line * 0.16);
        let final_col = col + vec3<f32>(0.95, 0.98, 1.0) * (reticle * 0.55 + cursor_dot * 0.85);
        return vec4<f32>(clamp(final_col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    } else {
        // Right viewport: external foreign-texture beacon & concentric ripples
        let beacon_d = cursor_dist;
        let ripple = 0.5 + 0.5 * sin(beacon_d * 42.0 - u.phase * 3.0);
        let glow = exp(-beacon_d * 3.8);
        let bg = vec3<f32>(0.06, 0.05, 0.09);
        let accent = palette(beacon_d * 0.85, u.hue_shift);
        let col = bg + accent * (glow * 0.85 + exp(-beacon_d * 2.0) * ripple * 0.35);
        let with_grid = mix(col, vec3<f32>(0.90, 0.82, 1.0), grid_line * 0.10);
        let final_col = with_grid + vec3<f32>(1.0, 0.96, 0.90) * cursor_dot * 0.9;
        return vec4<f32>(clamp(final_col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShaderUniforms {
    resolution: [f32; 2],
    pan: [f32; 2],
    cursor: [f32; 2],
    zoom: f32,
    phase: f32,
    hue_shift: f32,
    mode: f32,
    _pad: [f32; 2],
}

struct ShaderPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl ShaderPipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, label: &str) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(SHADER_WGSL.into()),
        });
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport_uniforms"),
            size: std::mem::size_of::<ShaderUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport_pl"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            uniform_buffer,
            bind_group,
        }
    }

    fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        uniforms: &ShaderUniforms,
    ) {
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(uniforms));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("viewport_shader_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

struct ManagedCanvasState {
    pan: [f32; 2],
    zoom: f32,
    cursor_uv: [f32; 2],
    dragging: bool,
    last_local: [f32; 2],
    paused: bool,
    frozen_phase: f32,
    pipeline: Option<ShaderPipeline>,
}

impl Default for ManagedCanvasState {
    fn default() -> Self {
        Self {
            pan: [0.0, 0.0],
            zoom: 1.0,
            cursor_uv: [0.5, 0.5],
            dragging: false,
            last_local: [0.0, 0.0],
            paused: false,
            frozen_phase: 0.0,
            pipeline: None,
        }
    }
}

struct ExternalForeignRenderer {
    device: Arc<wgpu::Device>,
    _texture: wgpu::Texture,
    view: Arc<wgpu::TextureView>,
    pipeline: ShaderPipeline,
    width: u32,
    height: u32,
    beacon_uv: [f32; 2],
    hue_shift: f32,
    phase: f32,
    dragging: bool,
}

impl ExternalForeignRenderer {
    fn new(device: Arc<wgpu::Device>, width: u32, height: u32) -> Self {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let (texture, view) = Self::alloc_texture(&device, width, height, format);
        let pipeline = ShaderPipeline::new(&device, format, "foreign_viewport_shader");
        Self {
            device,
            _texture: texture,
            view,
            pipeline,
            width: width.max(1),
            height: height.max(1),
            beacon_uv: [0.5, 0.5],
            hue_shift: 0.15,
            phase: 0.0,
            dragging: false,
        }
    }

    fn alloc_texture(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> (wgpu::Texture, Arc<wgpu::TextureView>) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("external_viewport_texture"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));
        (texture, view)
    }

    fn resize(&mut self, width: u32, height: u32) -> Arc<wgpu::TextureView> {
        let (texture, view) = Self::alloc_texture(
            &self.device,
            width,
            height,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        self._texture = texture;
        self.view = Arc::clone(&view);
        self.width = width.max(1);
        self.height = height.max(1);
        view
    }

    fn render_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::CommandBuffer {
        self.phase += 0.016;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("external_viewport_encoder"),
        });
        let uniforms = ShaderUniforms {
            resolution: [self.width as f32, self.height as f32],
            pan: [0.0, 0.0],
            cursor: self.beacon_uv,
            zoom: 1.0,
            phase: self.phase,
            hue_shift: self.hue_shift,
            mode: 1.0,
            _pad: [0.0, 0.0],
        };
        self.pipeline
            .draw(queue, &mut encoder, &self.view, &uniforms);
        encoder.finish()
    }
}

fn main() {
    let dark_mode = Signal::new(true);
    let split_ratio = Signal::new(0.5_f32);
    let status_text = Signal::new(
        "Drag left to pan · Scroll to zoom · Click/drag right to move beacon".to_owned(),
    );
    let left_res = Signal::new("—".to_owned());
    let right_res = Signal::new("—".to_owned());
    let focused_pane = Signal::new("None".to_owned());

    let left_state = Rc::new(RefCell::new(ManagedCanvasState::default()));
    let right_renderer: Rc<RefCell<Option<ExternalForeignRenderer>>> = Rc::new(RefCell::new(None));
    let foreign_id: Signal<Option<ForeignTextureId>> = Signal::new(None);

    let gpu_canvas = GpuCanvas::new({
        let state = Rc::clone(&left_state);
        move |cx: &mut CanvasContext<'_>| {
            let mut st = state.borrow_mut();
            let phase = if st.paused {
                st.frozen_phase
            } else {
                st.frozen_phase = cx.time as f32;
                cx.time as f32
            };
            let uniforms = ShaderUniforms {
                resolution: [cx.width as f32, cx.height as f32],
                pan: st.pan,
                cursor: st.cursor_uv,
                zoom: st.zoom,
                phase,
                hue_shift: 0.0,
                mode: 0.0,
                _pad: [0.0, 0.0],
            };
            let pipeline = st
                .pipeline
                .get_or_insert_with(|| ShaderPipeline::new(cx.device, cx.format, "managed_canvas"));
            pipeline.draw(cx.queue, cx.encoder, cx.target, &uniforms);
        }
    })
    .continuous(true);

    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));
    lumina_ui::set_preference_overrides(PreferenceOverrides {
        color_scheme: Some(ColorScheme::Dark),
        ..Default::default()
    });

    let result = lumina_ui::app("Interactive Viewports — GpuCanvas & ForeignTexture")
        .size(960, 620)
        .min_size(640, 420)
        .global_shortcut(
            Shortcut::key_only(Key::Escape),
            "Quit",
            lumina_ui::request_close,
        )
        .on_setup({
            let ext_slot = Rc::clone(&right_renderer);
            let id_sig = foreign_id.clone();
            move |ctx| {
                let ext = ExternalForeignRenderer::new(ctx.device_arc(), 420, 480);
                if let Ok(id) = ctx.register_foreign_texture(Arc::clone(&ext.view)) {
                    id_sig.set(Some(id));
                    *ext_slot.borrow_mut() = Some(ext);
                    let ext_render = Rc::clone(&ext_slot);
                    ctx.on_pre_render(move |device, queue| {
                        ext_render
                            .borrow_mut()
                            .as_mut()
                            .map(|r| r.render_frame(device, queue))
                    });
                }
            }
        })
        .build(move |cx| {
            let is_dark = dark_mode.get();
            let theme = ThemeContext::current_theme();
            let tc = theme.colors();

            let header = with_control_size(ControlSize::Small, || {
                hstack([
                    label("Interactive GPU Viewports").subheading().build(),
                    spacer().into(),
                    button("Reset Both")
                        .variant(ButtonVariant::Secondary)
                        .build()
                        .on_click(clone!(
                            [left_state, right_renderer, status_text],
                            move || {
                                {
                                    let mut st = left_state.borrow_mut();
                                    st.pan = [0.0, 0.0];
                                    st.zoom = 1.0;
                                    st.cursor_uv = [0.5, 0.5];
                                    st.paused = false;
                                }
                                if let Some(ext) = right_renderer.borrow_mut().as_mut() {
                                    ext.beacon_uv = [0.5, 0.5];
                                    ext.hue_shift = 0.15;
                                }
                                status_text.set("Reset both viewports".to_owned());
                            }
                        )),
                    button(if is_dark { "Light Theme" } else { "Dark Theme" })
                        .variant(ButtonVariant::Ghost)
                        .build()
                        .on_click(clone!([dark_mode], move || {
                            let next = !dark_mode.get();
                            dark_mode.set(next);
                            let scheme = if next {
                                ColorScheme::Dark
                            } else {
                                ColorScheme::Light
                            };
                            lumina_ui::set_preference_overrides(PreferenceOverrides {
                                color_scheme: Some(scheme),
                                ..Default::default()
                            });
                        })),
                ])
                .align(AlignItems::Center)
                .gap(Space::Sm)
                .build()
                .with_style(|s| {
                    s.padding_inline(Space::Lg)
                        .padding_block(Space::Sm)
                        .background(tc.surface)
                        .border_bottom(1.0, tc.border)
                        .flex_shrink(0.0)
                })
            });

            let left_pane = vstack([
                hstack([
                    label("Managed GpuCanvas").caption().build(),
                    spacer().into(),
                    label(left_res.get()).caption().secondary().build(),
                ])
                .align(AlignItems::Center)
                .build()
                .with_style(|s| {
                    s.padding_inline(Space::Md)
                        .padding_block(Space::Xs)
                        .flex_shrink(0.0)
                }),
                canvas(&gpu_canvas)
                    .key("demo-managed-canvas")
                    .label("Managed GPU Canvas")
                    .flex_grow(1.0)
                    .min_size(120.0, 120.0)
                    .corner_radius(Radius::Md)
                    .cursor(CursorStyle::Grab)
                    .on_input(clone!(
                        [left_state, status_text, left_res, focused_pane],
                        move |event| match event {
                            ViewportEvent::PointerDown(e) => {
                                let mut st = left_state.borrow_mut();
                                st.dragging = true;
                                st.last_local = [e.local_x, e.local_y];
                                if e.view_width > 0.0 && e.view_height > 0.0 {
                                    st.cursor_uv =
                                        [e.local_x / e.view_width, e.local_y / e.view_height];
                                }
                                status_text.set(format!(
                                    "Canvas press ({:.0}, {:.0}) · zoom {:.2}×",
                                    e.local_x, e.local_y, st.zoom
                                ));
                                EventResult::ConsumeAndCapture
                            }
                            ViewportEvent::PointerMove(e) => {
                                let mut st = left_state.borrow_mut();
                                if e.view_width > 0.0 && e.view_height > 0.0 {
                                    st.cursor_uv =
                                        [e.local_x / e.view_width, e.local_y / e.view_height];
                                    if st.dragging && e.buttons_down != 0 {
                                        let dx = (e.local_x - st.last_local[0])
                                            / e.view_height.max(1.0)
                                            / st.zoom.max(0.1);
                                        let dy = (e.local_y - st.last_local[1])
                                            / e.view_height.max(1.0)
                                            / st.zoom.max(0.1);
                                        st.pan[0] += dx;
                                        st.pan[1] += dy;
                                        st.last_local = [e.local_x, e.local_y];
                                    }
                                }
                                EventResult::Consume
                            }
                            ViewportEvent::PointerUp(_) => {
                                left_state.borrow_mut().dragging = false;
                                EventResult::Release
                            }
                            ViewportEvent::Scroll(e) => {
                                let mut st = left_state.borrow_mut();
                                let factor = (1.0 + e.scroll_up_amount() * 0.005).clamp(0.5, 2.0);
                                st.zoom = (st.zoom * factor).clamp(0.25, 8.0);
                                status_text.set(format!(
                                    "Canvas zoom {:.2}× at ({:.0}, {:.0})",
                                    st.zoom, e.local_x, e.local_y
                                ));
                                EventResult::Consume
                            }
                            ViewportEvent::Magnify(e) => {
                                let mut st = left_state.borrow_mut();
                                st.zoom = (st.zoom * (1.0 + e.delta)).clamp(0.25, 8.0);
                                EventResult::Consume
                            }
                            ViewportEvent::KeyDown(KeyEvent::Down { key, .. }) => match key {
                                Key::R => {
                                    let mut st = left_state.borrow_mut();
                                    st.pan = [0.0, 0.0];
                                    st.zoom = 1.0;
                                    status_text.set("Canvas view reset (R)".to_owned());
                                    EventResult::Consume
                                }
                                Key::Space => {
                                    let mut st = left_state.borrow_mut();
                                    st.paused = !st.paused;
                                    status_text.set(if st.paused {
                                        "Canvas animation paused (Space)".to_owned()
                                    } else {
                                        "Canvas animation resumed (Space)".to_owned()
                                    });
                                    EventResult::Consume
                                }
                                _ => EventResult::Propagate,
                            },
                            ViewportEvent::Focus => {
                                focused_pane.set("Managed Canvas".to_owned());
                                EventResult::Consume
                            }
                            ViewportEvent::Blur => {
                                focused_pane.set("None".to_owned());
                                EventResult::Consume
                            }
                            ViewportEvent::Resize(r) => {
                                left_res.set(format!(
                                    "{}×{} px ({:.1}×)",
                                    r.physical_width, r.physical_height, r.scale_factor
                                ));
                                EventResult::Consume
                            }
                            _ => EventResult::Propagate,
                        }
                    ))
                    .build(),
            ])
            .padding(Space::Sm)
            .gap(Space::Xs)
            .build()
            .fill_width()
            .fill_height();

            let foreign_updater = cx.foreign_textures();
            let right_content = if let Some(id) = foreign_id.get() {
                foreign_viewport(id)
                    .key("demo-foreign-viewport")
                    .label("External ForeignTexture Viewport")
                    .flex_grow(1.0)
                    .min_size(120.0, 120.0)
                    .corner_radius(Radius::Md)
                    .cursor(CursorStyle::Crosshair)
                    .on_input(clone!(
                        [
                            right_renderer,
                            foreign_updater,
                            status_text,
                            right_res,
                            focused_pane
                        ],
                        move |event| match event {
                            ViewportEvent::PointerDown(e) => {
                                if let Some(ext) = right_renderer.borrow_mut().as_mut() {
                                    ext.dragging = true;
                                    if e.view_width > 0.0 && e.view_height > 0.0 {
                                        ext.beacon_uv = [
                                            (e.local_x / e.view_width).clamp(0.0, 1.0),
                                            (e.local_y / e.view_height).clamp(0.0, 1.0),
                                        ];
                                    }
                                    status_text.set(format!(
                                        "Foreign beacon ({:.0}, {:.0}) · hue {:.2}",
                                        e.local_x, e.local_y, ext.hue_shift
                                    ));
                                }
                                EventResult::ConsumeAndCapture
                            }
                            ViewportEvent::PointerMove(e) => {
                                if let Some(ext) = right_renderer.borrow_mut().as_mut()
                                    && ext.dragging
                                    && e.buttons_down != 0
                                    && e.view_width > 0.0
                                    && e.view_height > 0.0
                                {
                                    ext.beacon_uv = [
                                        (e.local_x / e.view_width).clamp(0.0, 1.0),
                                        (e.local_y / e.view_height).clamp(0.0, 1.0),
                                    ];
                                }
                                EventResult::Consume
                            }
                            ViewportEvent::PointerUp(_) => {
                                if let Some(ext) = right_renderer.borrow_mut().as_mut() {
                                    ext.dragging = false;
                                }
                                EventResult::Release
                            }
                            ViewportEvent::Scroll(e) => {
                                if let Some(ext) = right_renderer.borrow_mut().as_mut() {
                                    ext.hue_shift = (ext.hue_shift + e.scroll_up_amount() * 0.002)
                                        .rem_euclid(1.0);
                                    status_text.set(format!(
                                        "Foreign hue {:.2} at ({:.0}, {:.0})",
                                        ext.hue_shift, e.local_x, e.local_y
                                    ));
                                }
                                EventResult::Consume
                            }
                            ViewportEvent::KeyDown(KeyEvent::Down { key: Key::C, .. }) => {
                                if let Some(ext) = right_renderer.borrow_mut().as_mut() {
                                    ext.beacon_uv = [0.5, 0.5];
                                    ext.hue_shift = 0.15;
                                    status_text.set("Foreign beacon centered (C)".to_owned());
                                }
                                EventResult::Consume
                            }
                            ViewportEvent::Focus => {
                                focused_pane.set("Foreign Viewport".to_owned());
                                EventResult::Consume
                            }
                            ViewportEvent::Blur => {
                                focused_pane.set("None".to_owned());
                                EventResult::Consume
                            }
                            ViewportEvent::Resize(r) => {
                                if let Some(ext) = right_renderer.borrow_mut().as_mut() {
                                    let new_view = ext.resize(r.physical_width, r.physical_height);
                                    foreign_updater.update(id, new_view);
                                }
                                right_res.set(format!(
                                    "{}×{} px ({:.1}×)",
                                    r.physical_width, r.physical_height, r.scale_factor
                                ));
                                EventResult::Consume
                            }
                            _ => EventResult::Propagate,
                        }
                    ))
                    .build()
            } else {
                vstack([label("Initializing external renderer...")
                    .secondary()
                    .build()])
                .build()
                .fill_width()
                .fill_height()
            };

            let right_pane = vstack([
                hstack([
                    label("External ForeignTexture").caption().build(),
                    spacer().into(),
                    label(right_res.get()).caption().secondary().build(),
                ])
                .align(AlignItems::Center)
                .build()
                .with_style(|s| {
                    s.padding_inline(Space::Md)
                        .padding_block(Space::Xs)
                        .flex_shrink(0.0)
                }),
                right_content,
            ])
            .padding(Space::Sm)
            .gap(Space::Xs)
            .build()
            .fill_width()
            .fill_height();

            let body = split_view(left_pane, right_pane)
                .ratio(&split_ratio)
                .min_size(180.0)
                .build()
                .with_style(|s| s.flex_grow(1.0).min_height(0.0));

            let footer = status_bar()
                .left(vec![label(status_text.get()).caption().build()])
                .right(vec![
                    label(format!("Focus: {}", focused_pane.get()))
                        .caption()
                        .secondary()
                        .build(),
                ])
                .build();

            vstack([header, body, footer])
                .build()
                .fill_width()
                .fill_height()
        })
        .run();

    if let Err(err) = result {
        eprintln!("interactive_viewport_demo error: {err}");
    }
}
