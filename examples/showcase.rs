//! Visual Widget Showcase
//!
//! This example demonstrates all widget types with actual GPU rendering.
//!
//! Run with: `cargo run --example showcase`
//!
//! Controls:
//! - Tab: Move focus to next widget
//! - Shift+Tab: Move focus to previous widget
//! - Space/Enter: Activate focused widget
//! - Arrow keys: Adjust sliders, navigate lists
//! - Q/Escape: Quit

use std::sync::Arc;
use std::time::Instant;

use lumina::backend::buffers::QuadInstance;
use lumina::backend::pipelines::SdfPipeline;
use std::error::Error;
use lumina::compositor::Compositor;
use lumina::text::{GlyphAtlas, TextRenderer};
use lumina_ui::prelude::*;
use lumina_ui::ButtonStyle;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowAttributes, WindowId};

/// GPU rendering state.
struct GpuState {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    sdf_pipeline: SdfPipeline,
    sdf_instance_buffer: wgpu::Buffer,
    text_instance_buffer: wgpu::Buffer,
}

impl GpuState {
    async fn new(window: Arc<Window>, width: u32, height: u32) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let surface = instance.create_surface(window)?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Lumina Widgets Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
                ..Default::default()
            })
            .await?;

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        // Prefer Mailbox (triple buffering) for lower latency, fall back to Fifo (vsync)
        let present_mode = if surface_caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        let sdf_pipeline = SdfPipeline::new(&device, &queue, surface_format);

        let sdf_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("SDF Instance Buffer"),
            size: (2048 * std::mem::size_of::<QuadInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let text_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Text Instance Buffer"),
            size: (8192 * std::mem::size_of::<lumina::backend::buffers::TextInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Ok(Self {
            device,
            queue,
            surface,
            surface_config,
            sdf_pipeline,
            sdf_instance_buffer,
            text_instance_buffer,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.surface_config.width = width;
            self.surface_config.height = height;
            self.surface.configure(&self.device, &self.surface_config);
        }
    }
}

/// Widget showcase application.
struct App {
    window: Option<Arc<Window>>,
    gpu: Option<GpuState>,
    compositor: Compositor,
    text_renderer: TextRenderer,
    glyph_atlas: Option<GlyphAtlas>,
    start_time: Instant,

    // Widget input state
    input: InputState,
    focus_manager: FocusManager,

    // Widgets
    primary_button: Button,
    secondary_button: Button,
    ghost_button: Button,
    danger_button: Button,

    checkbox_dark_mode: Checkbox,
    checkbox_notifications: Checkbox,
    checkbox_sounds: Checkbox,

    volume_slider: Slider,
    brightness_slider: Slider,

    menu_list: List,
}

impl App {
    fn new() -> Self {
        let mut focus_manager = FocusManager::new();

        // Create buttons - positioned below the list (which ends at y=420)
        let mut primary_button = Button::new("Save Changes").style(ButtonStyle::Primary);
        primary_button.state.bounds = [40.0, 460.0, 140.0, 40.0];
        focus_manager.register(primary_button.state.id);

        let mut secondary_button = Button::new("Cancel").style(ButtonStyle::Secondary);
        secondary_button.state.bounds = [190.0, 460.0, 100.0, 40.0];
        focus_manager.register(secondary_button.state.id);

        let mut ghost_button = Button::new("Learn More").style(ButtonStyle::Ghost);
        ghost_button.state.bounds = [300.0, 460.0, 110.0, 40.0];
        focus_manager.register(ghost_button.state.id);

        let mut danger_button = Button::new("Delete").style(ButtonStyle::Danger);
        danger_button.state.bounds = [420.0, 460.0, 90.0, 40.0];
        focus_manager.register(danger_button.state.id);

        // Create checkboxes
        let mut checkbox_dark_mode = Checkbox::new().label("Dark Mode").checked(true);
        checkbox_dark_mode.state.bounds = [40.0, 130.0, 200.0, 28.0];
        focus_manager.register(checkbox_dark_mode.state.id);

        let mut checkbox_notifications = Checkbox::new().label("Enable Notifications").checked(true);
        checkbox_notifications.state.bounds = [40.0, 165.0, 200.0, 28.0];
        focus_manager.register(checkbox_notifications.state.id);

        let mut checkbox_sounds = Checkbox::new().label("Sound Effects").checked(false);
        checkbox_sounds.state.bounds = [40.0, 200.0, 200.0, 28.0];
        focus_manager.register(checkbox_sounds.state.id);

        // Create sliders
        let mut volume_slider = Slider::new().value(0.75).range(0.0, 1.0);
        volume_slider.state.bounds = [300.0, 145.0, 220.0, 24.0];
        focus_manager.register(volume_slider.state.id);

        let mut brightness_slider = Slider::new().value(60.0).range(0.0, 100.0).step(5.0);
        brightness_slider.state.bounds = [300.0, 200.0, 220.0, 24.0];
        focus_manager.register(brightness_slider.state.id);

        // Create list - needs 5 items × 32px = 160px height
        let mut menu_list = List::new().item_count(5);
        menu_list.style.item_height = 32.0;
        menu_list.state.bounds = [40.0, 260.0, 200.0, 160.0];
        menu_list.set_selected(Some(0));
        focus_manager.register(menu_list.state.id);

        Self {
            window: None,
            gpu: None,
            compositor: Compositor::new(),
            text_renderer: TextRenderer::new(),
            glyph_atlas: None,
            start_time: Instant::now(),
            input: InputState::new(),
            focus_manager,
            primary_button,
            secondary_button,
            ghost_button,
            danger_button,
            checkbox_dark_mode,
            checkbox_notifications,
            checkbox_sounds,
            volume_slider,
            brightness_slider,
            menu_list,
        }
    }

    fn update(&mut self) {
        // Handle Tab navigation
        if self.input.key_pressed(KeyCode::Tab) {
            if self.input.modifiers.shift {
                self.focus_manager.move_focus(FocusDirection::Previous);
            } else {
                self.focus_manager.move_focus(FocusDirection::Next);
            }
        }

        // Apply focus state
        let focused_id = self.focus_manager.focused();
        self.primary_button.state.focused = Some(self.primary_button.state.id) == focused_id;
        self.secondary_button.state.focused = Some(self.secondary_button.state.id) == focused_id;
        self.ghost_button.state.focused = Some(self.ghost_button.state.id) == focused_id;
        self.danger_button.state.focused = Some(self.danger_button.state.id) == focused_id;
        self.checkbox_dark_mode.state.focused = Some(self.checkbox_dark_mode.state.id) == focused_id;
        self.checkbox_notifications.state.focused = Some(self.checkbox_notifications.state.id) == focused_id;
        self.checkbox_sounds.state.focused = Some(self.checkbox_sounds.state.id) == focused_id;
        self.volume_slider.state.focused = Some(self.volume_slider.state.id) == focused_id;
        self.brightness_slider.state.focused = Some(self.brightness_slider.state.id) == focused_id;
        self.menu_list.state.focused = Some(self.menu_list.state.id) == focused_id;

        // Update widgets
        let _ = self.primary_button.update(&self.input);
        let _ = self.secondary_button.update(&self.input);
        let _ = self.ghost_button.update(&self.input);
        let _ = self.danger_button.update(&self.input);
        let _ = self.checkbox_dark_mode.update(&self.input);
        let _ = self.checkbox_notifications.update(&self.input);
        let _ = self.checkbox_sounds.update(&self.input);
        let _ = self.volume_slider.update(&self.input);
        let _ = self.brightness_slider.update(&self.input);
        let _ = self.menu_list.update(&self.input);
    }

    fn render(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(ref gpu) = self.gpu else {
            return Ok(());
        };
        let Some(ref mut atlas) = self.glyph_atlas else {
            return Ok(());
        };

        let (width, height) = self.compositor.logical_size();
        let time = self.start_time.elapsed().as_secs_f32();

        // Create theme
        let theme = DefaultTheme::new();

        // Collect all quads from widgets
        let mut all_quads: Vec<QuadInstance> = Vec::new();
        let mut all_text_instances = Vec::new();

        // Background
        all_quads.push(QuadInstance {
            position: [0.0, 0.0],
            size: [width, height],
            color: [0.067, 0.067, 0.09, 1.0], // Dark background
            ..QuadInstance::new()
        });

        // Main panel
        all_quads.push(QuadInstance {
            position: [20.0, 20.0],
            size: [width - 40.0, height - 40.0],
            color: [0.11, 0.11, 0.14, 1.0],
            radii: [12.0; 4],
            border_width: 1.0,
            border_color: [0.2, 0.2, 0.25, 1.0],
            shadow_softness: 20.0,
            shadow_color: [0.0, 0.0, 0.0, 0.4],
            shadow_offset: [0.0, 4.0],
            ..QuadInstance::new()
        });

        // Title text
        let title_buffer = self.text_renderer.create_buffer("Widget Showcase", 28.0, 34.0);
        let title_instances = self.text_renderer.prepare_buffer(
            &title_buffer,
            atlas,
            &gpu.queue,
            [40.0, 45.0],
            [1.0, 1.0, 1.0, 1.0],
        );
        all_text_instances.extend(title_instances);

        // Subtitle
        let subtitle_buffer = self.text_renderer.create_buffer(
            "Interactive demo of lumina-widgets",
            14.0,
            20.0,
        );
        let subtitle_instances = self.text_renderer.prepare_buffer(
            &subtitle_buffer,
            atlas,
            &gpu.queue,
            [40.0, 80.0],
            [0.6, 0.6, 0.7, 1.0],
        );
        all_text_instances.extend(subtitle_instances);

        // Section: Options
        let options_buffer = self.text_renderer.create_buffer("OPTIONS", 11.0, 16.0);
        let options_instances = self.text_renderer.prepare_buffer(
            &options_buffer,
            atlas,
            &gpu.queue,
            [40.0, 110.0],
            [0.5, 0.5, 0.6, 1.0],
        );
        all_text_instances.extend(options_instances);

        // Section: Sliders
        let sliders_label = self.text_renderer.create_buffer("VOLUME & BRIGHTNESS", 11.0, 16.0);
        let sliders_instances = self.text_renderer.prepare_buffer(
            &sliders_label,
            atlas,
            &gpu.queue,
            [300.0, 110.0],
            [0.5, 0.5, 0.6, 1.0],
        );
        all_text_instances.extend(sliders_instances);

        // Volume label
        let vol_label = self.text_renderer.create_buffer(
            &format!("Volume: {}%", (self.volume_slider.value * 100.0) as i32),
            12.0,
            18.0,
        );
        let vol_instances = self.text_renderer.prepare_buffer(
            &vol_label,
            atlas,
            &gpu.queue,
            [300.0, 130.0],
            [0.85, 0.85, 0.9, 1.0],
        );
        all_text_instances.extend(vol_instances);

        // Brightness label
        let bright_label = self.text_renderer.create_buffer(
            &format!("Brightness: {}%", self.brightness_slider.value as i32),
            12.0,
            18.0,
        );
        let bright_instances = self.text_renderer.prepare_buffer(
            &bright_label,
            atlas,
            &gpu.queue,
            [300.0, 185.0],
            [0.85, 0.85, 0.9, 1.0],
        );
        all_text_instances.extend(bright_instances);

        // Section: Navigation
        let nav_label = self.text_renderer.create_buffer("NAVIGATION", 11.0, 16.0);
        let nav_instances = self.text_renderer.prepare_buffer(
            &nav_label,
            atlas,
            &gpu.queue,
            [40.0, 242.0],
            [0.5, 0.5, 0.6, 1.0],
        );
        all_text_instances.extend(nav_instances);

        // Section: Actions (above buttons at y=460)
        let actions_label = self.text_renderer.create_buffer("ACTIONS", 11.0, 16.0);
        let actions_instances = self.text_renderer.prepare_buffer(
            &actions_label,
            atlas,
            &gpu.queue,
            [40.0, 442.0],
            [0.5, 0.5, 0.6, 1.0],
        );
        all_text_instances.extend(actions_instances);

        // Render widgets and collect their quads
        let widget_outputs = [
            self.primary_button.render(&theme),
            self.secondary_button.render(&theme),
            self.ghost_button.render(&theme),
            self.danger_button.render(&theme),
            self.checkbox_dark_mode.render(&theme),
            self.checkbox_notifications.render(&theme),
            self.checkbox_sounds.render(&theme),
            self.volume_slider.render(&theme),
            self.brightness_slider.render(&theme),
            self.menu_list.render(&theme),
        ];

        for output in &widget_outputs {
            all_quads.extend(output.quads.iter().cloned());

            // Process text layouts
            for positioned in &output.text_layouts {
                let buffer = self.text_renderer.create_buffer(
                    &positioned.layout.content,
                    positioned.layout.font_size,
                    positioned.layout.line_height,
                );

                // Calculate position based on alignment
                let (text_w, text_h) = self.text_renderer.measure(&buffer);
                let [x, y] = positioned.position;
                let [bounds_w, bounds_h] = positioned.bounds;

                let text_x = match positioned.layout.align {
                    TextAlign::Left => x,
                    TextAlign::Center => x + (bounds_w - text_w) / 2.0,
                    TextAlign::Right => x + bounds_w - text_w,
                };

                let text_y = match positioned.layout.vertical_align {
                    TextVerticalAlign::Top => y,
                    TextVerticalAlign::Middle => y + (bounds_h - text_h) / 2.0,
                    TextVerticalAlign::Bottom => y + bounds_h - text_h,
                };

                let instances = self.text_renderer.prepare_buffer(
                    &buffer,
                    atlas,
                    &gpu.queue,
                    [text_x, text_y],
                    positioned.layout.color,
                );
                all_text_instances.extend(instances);
            }
        }

        // Render list items
        let list_items = ["Dashboard", "Profile", "Settings", "Help", "Logout"];
        let [list_x, list_y, list_w, _] = self.menu_list.state.bounds;
        let item_height = self.menu_list.style.item_height;

        for (i, item) in list_items.iter().enumerate() {
            let is_selected = self.menu_list.selected_index() == Some(i);
            let item_y = list_y + (i as f32 * item_height);

            // Selection background
            if is_selected {
                all_quads.push(QuadInstance {
                    position: [list_x, item_y],
                    size: [list_w, item_height],
                    color: [0.23, 0.51, 0.98, 1.0], // Primary blue
                    radii: [4.0; 4],
                    ..QuadInstance::new()
                });
            }

            let color = if is_selected {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                [0.85, 0.85, 0.9, 1.0]
            };

            let item_buffer = self.text_renderer.create_buffer(item, 13.0, 18.0);
            let item_instances = self.text_renderer.prepare_buffer(
                &item_buffer,
                atlas,
                &gpu.queue,
                [list_x + 12.0, item_y + 7.0],
                color,
            );
            all_text_instances.extend(item_instances);
        }

        // Info panel on the right
        all_quads.push(QuadInstance {
            position: [540.0, 130.0],
            size: [180.0, 130.0],
            color: [0.14, 0.14, 0.18, 1.0],
            radii: [8.0; 4],
            border_width: 1.0,
            border_color: [0.2, 0.2, 0.25, 1.0],
            ..QuadInstance::new()
        });

        let info_title = self.text_renderer.create_buffer("Status", 13.0, 18.0);
        let info_title_instances = self.text_renderer.prepare_buffer(
            &info_title,
            atlas,
            &gpu.queue,
            [555.0, 145.0],
            [1.0, 1.0, 1.0, 1.0],
        );
        all_text_instances.extend(info_title_instances);

        let status_lines = [
            format!("Dark Mode: {}", if self.checkbox_dark_mode.checked { "On" } else { "Off" }),
            format!("Notifications: {}", if self.checkbox_notifications.checked { "On" } else { "Off" }),
            format!("Sounds: {}", if self.checkbox_sounds.checked { "On" } else { "Off" }),
        ];

        for (i, line) in status_lines.iter().enumerate() {
            let line_buffer = self.text_renderer.create_buffer(line, 11.0, 16.0);
            let line_instances = self.text_renderer.prepare_buffer(
                &line_buffer,
                atlas,
                &gpu.queue,
                [555.0, 170.0 + (i as f32 * 22.0)],
                [0.6, 0.6, 0.7, 1.0],
            );
            all_text_instances.extend(line_instances);
        }

        // Help text at bottom
        let help_buffer = self.text_renderer.create_buffer(
            "Tab: Navigate | Space/Enter: Activate | Arrow Keys: Adjust | Q: Quit",
            11.0,
            16.0,
        );
        let help_instances = self.text_renderer.prepare_buffer(
            &help_buffer,
            atlas,
            &gpu.queue,
            [40.0, height - 45.0],
            [0.4, 0.4, 0.5, 1.0],
        );
        all_text_instances.extend(help_instances);

        // GPU Render
        let output = gpu.surface.get_current_texture()?;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder"),
        });

        // Render quads
        self.compositor.render(
            &mut encoder,
            &gpu.queue,
            &view,
            &gpu.sdf_pipeline,
            &gpu.sdf_instance_buffer,
            &all_quads,
            wgpu::Color {
                r: 0.05,
                g: 0.05,
                b: 0.07,
                a: 1.0,
            },
            time,
            None,
        )?;

        // Render text
        self.compositor.render_text(
            &mut encoder,
            &gpu.device,
            &gpu.queue,
            &view,
            atlas.texture_view(),
            &gpu.text_instance_buffer,
            &all_text_instances,
        )?;

        gpu.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        Ok(())
    }

    fn handle_winit_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.input.handle_event(&InputEvent::PointerMove {
                    x: position.x as f32,
                    y: position.y as f32,
                });
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if *button == MouseButton::Left {
                    let (x, y) = self.input.pointer_pos.unwrap_or((0.0, 0.0));
                    match state {
                        ElementState::Pressed => {
                            self.input.handle_event(&InputEvent::PointerDown {
                                x,
                                y,
                                button: 0,
                            });
                        }
                        ElementState::Released => {
                            self.input.handle_event(&InputEvent::PointerUp {
                                x,
                                y,
                                button: 0,
                            });
                        }
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(keycode) = winit_key_to_keycode(&event.logical_key) {
                    let modifiers = self.input.modifiers;
                    match event.state {
                        ElementState::Pressed => {
                            self.input.handle_event(&InputEvent::KeyDown {
                                key: keycode,
                                modifiers,
                            });
                        }
                        ElementState::Released => {
                            self.input.handle_event(&InputEvent::KeyUp {
                                key: keycode,
                                modifiers,
                            });
                        }
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.input.modifiers = Modifiers {
                    shift: modifiers.state().shift_key(),
                    ctrl: modifiers.state().control_key(),
                    alt: modifiers.state().alt_key(),
                    meta: modifiers.state().super_key(),
                };
            }
            _ => {}
        }
    }
}

fn winit_key_to_keycode(key: &Key) -> Option<KeyCode> {
    match key {
        Key::Named(NamedKey::Tab) => Some(KeyCode::Tab),
        Key::Named(NamedKey::Enter) => Some(KeyCode::Enter),
        Key::Named(NamedKey::Space) => Some(KeyCode::Space),
        Key::Named(NamedKey::Escape) => Some(KeyCode::Escape),
        Key::Named(NamedKey::ArrowUp) => Some(KeyCode::Up),
        Key::Named(NamedKey::ArrowDown) => Some(KeyCode::Down),
        Key::Named(NamedKey::ArrowLeft) => Some(KeyCode::Left),
        Key::Named(NamedKey::ArrowRight) => Some(KeyCode::Right),
        Key::Named(NamedKey::Home) => Some(KeyCode::Home),
        Key::Named(NamedKey::End) => Some(KeyCode::End),
        Key::Named(NamedKey::PageUp) => Some(KeyCode::PageUp),
        Key::Named(NamedKey::PageDown) => Some(KeyCode::PageDown),
        Key::Character(c) if c == "q" || c == "Q" => Some(KeyCode::Q),
        _ => None,
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window_attrs = WindowAttributes::default()
            .with_title("Lumina Widgets Showcase")
            .with_inner_size(winit::dpi::LogicalSize::new(760, 540));

        let window = Arc::new(event_loop.create_window(window_attrs).unwrap());
        let size = window.inner_size();
        let scale_factor = window.scale_factor() as f32;

        let gpu = pollster::block_on(GpuState::new(window.clone(), size.width, size.height))
            .expect("Failed to create GPU state");

        self.compositor.initialize(
            &gpu.device,
            &gpu.queue,
            size.width,
            size.height,
            gpu.surface_config.format,
        );
        self.compositor.set_scale_factor(scale_factor);
        self.text_renderer.set_scale_factor(scale_factor);

        self.glyph_atlas = Some(GlyphAtlas::with_default_size(&gpu.device));

        self.window = Some(window.clone());
        self.gpu = Some(gpu);
        self.start_time = Instant::now();

        // Request initial redraw
        window.request_redraw();

        println!("Lumina Widgets Showcase");
        println!("Press Q or Escape to quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Handle input and determine if we need a redraw
        let needs_redraw = matches!(
            &event,
            WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::KeyboardInput { .. }
                | WindowEvent::ModifiersChanged(_)
        );

        self.handle_winit_event(&event);

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state.is_pressed() {
                    match &event.logical_key {
                        Key::Named(NamedKey::Escape) => event_loop.exit(),
                        Key::Character(c) if c == "q" || c == "Q" => event_loop.exit(),
                        _ => {}
                    }
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(ref mut gpu) = self.gpu {
                    gpu.resize(size.width, size.height);
                    self.compositor.resize(&gpu.device, size.width, size.height);
                }
                if let Some(ref window) = self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                // Update widgets
                self.update();

                // Render
                if let Err(e) = self.render() {
                    eprintln!("Render error: {e}");
                }

                // Clear per-frame input state
                self.input.begin_frame();
            }
            _ => {}
        }

        // Request redraw immediately when input arrives for responsive UI
        if needs_redraw {
            if let Some(ref window) = self.window {
                window.request_redraw();
            }
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // No continuous redraw - we only redraw in response to events
        // This saves CPU/GPU when idle
    }
}

fn main() {
    env_logger::init();
    println!("Lumina Widgets v{}", env!("CARGO_PKG_VERSION"));

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    // Default is ControlFlow::Wait - only process events when they arrive
    // This is more efficient than Poll for GUI apps

    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}
