//! Effects Showcase — Material Effect Test Bench
//!
//! One large card at a time, arrow keys to page through each material preset
//! and compositor effect. Effects are cranked up for visibility so we can
//! verify each one actually renders.
//!
//! # Controls
//!
//! - **Left/Right** — Page through effects
//! - **D** — Toggle dark/light theme
//! - **Space** — Pause/resume animations
//! - **Mouse** — Move over card for cursor-tracking effects
//! - **Q/Escape** — Quit

use std::sync::Arc;
use std::time::Instant;

use lumina::{Engine, Signal, ViewTree};
use lumina_ui::prelude::*;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

// =============================================================================
// Effect Definitions — cranked up for visibility
// =============================================================================

struct EffectEntry {
    name: &'static str,
    description: &'static str,
    material: Material,
    bg_dark: Color,
    bg_light: Color,
}

fn effect_catalog() -> Vec<EffectEntry> {
    vec![
        // --- Presets (original values from lumina) ---
        EffectEntry {
            name: "Holographic",
            description: "Preset: shimmer + chromatic aberration + fresnel",
            material: Material::holographic(),
            bg_dark: Color::from_hex(0x2e1a4a),
            bg_light: Color::from_hex(0xd8d0e8),
        },
        EffectEntry {
            name: "Energy Field",
            description: "Preset: shimmer + fresnel + dynamic lighting",
            material: Material::energy_field(),
            bg_dark: Color::from_hex(0x1a2e3a),
            bg_light: Color::from_hex(0xd0dce8),
        },
        EffectEntry {
            name: "Liquid Glass",
            description: "Preset: displacement (convex lens) + specular",
            material: Material::liquid_glass(),
            bg_dark: Color::from_hex(0x2a3a4e),
            bg_light: Color::from_hex(0xd0d8e4),
        },
        EffectEntry {
            name: "Machined Metal",
            description: "Preset: specular(0.25,32) + inset(0.3,6) + cursor light(0.15)",
            material: Material::machined_metal(),
            bg_dark: Color::from_hex(0x404858),
            bg_light: Color::from_hex(0xc8ccd4),
        },
        EffectEntry {
            name: "Chrome Bar",
            description: "Preset: backdrop blur(20) + specular(0.2,28) + inset(0.08,3)",
            material: Material::chrome_bar(),
            bg_dark: Color::from_hex(0x383848),
            bg_light: Color::from_hex(0xd4d4dc),
        },
        EffectEntry {
            name: "Recessed Display",
            description: "Preset: specular(0.15,24) + deep inset(0.4,12) + border",
            material: Material::recessed_display(),
            bg_dark: Color::from_hex(0x181820),
            bg_light: Color::from_hex(0xb8bcc4),
        },
        EffectEntry {
            name: "Touch Surface",
            description: "Preset: specular(0.2,20) + inset(0.15,10) + cursor light(0.4)",
            material: Material::touch_surface(),
            bg_dark: Color::from_hex(0x30384a),
            bg_light: Color::from_hex(0xc4ccd8),
        },
        EffectEntry {
            name: "Modal Panel",
            description: "Preset: backdrop blur(40) + specular(0.15,24) + inset(0.2,16) + border",
            material: Material::modal_panel(),
            bg_dark: Color::from_hex(0x282838),
            bg_light: Color::from_hex(0xc8c8d4),
        },
        // --- Individual effects cranked up ---
        EffectEntry {
            name: "Specular Only",
            description: "specular(0.8, 12.0) — big glossy highlight",
            material: Material::new().specular(0.8, 12.0),
            bg_dark: Color::from_hex(0x3a3a5a),
            bg_light: Color::from_hex(0xc0c0d8),
        },
        EffectEntry {
            name: "Fresnel Only",
            description: "fresnel(0.8) — bright edge glow",
            material: Material::new().fresnel(0.8),
            bg_dark: Color::from_hex(0x2a2a4a),
            bg_light: Color::from_hex(0xc8c8e0),
        },
        EffectEntry {
            name: "Shimmer",
            description: "surface_effect(Shimmer, 0.3) — animated shimmer",
            material: Material::new().surface_effect(SurfaceEffect::Shimmer, 0.3),
            bg_dark: Color::from_hex(0x2e2e4e),
            bg_light: Color::from_hex(0xd0d0e4),
        },
        EffectEntry {
            name: "Pulse",
            description: "surface_effect(Pulse, 0.2) — animated pulse",
            material: Material::new().surface_effect(SurfaceEffect::Pulse, 0.2),
            bg_dark: Color::from_hex(0x2a3040),
            bg_light: Color::from_hex(0xd0d4dc),
        },
        EffectEntry {
            name: "Cursor Light",
            description: "dynamic_lighting(Cursor, 0.8) — move mouse over card",
            material: Material::new().dynamic_lighting(LightingMode::Cursor, 0.8),
            bg_dark: Color::from_hex(0x303050),
            bg_light: Color::from_hex(0xc8c8e0),
        },
        EffectEntry {
            name: "Animated Light",
            description: "dynamic_lighting(Animated, 0.6) — auto-moving light",
            material: Material::new().dynamic_lighting(LightingMode::Animated, 0.6),
            bg_dark: Color::from_hex(0x2a2a48),
            bg_light: Color::from_hex(0xccccdc),
        },
        EffectEntry {
            name: "Inset Shadow",
            description: "inset(0.7, 20.0) — deep inner shadow",
            material: Material::new().inset(0.7, 20.0),
            bg_dark: Color::from_hex(0x404060),
            bg_light: Color::from_hex(0xc0c0d4),
        },
        EffectEntry {
            name: "Displacement (Lens)",
            description: "displacement(ConvexLens, 0.5, 1.5) — UV distortion",
            material: Material::new().displacement(DisplacementShape::ConvexLens, 0.5, 0.3, 1.5),
            bg_dark: Color::from_hex(0x2e3848),
            bg_light: Color::from_hex(0xd0d8e0),
        },
        EffectEntry {
            name: "Border + Shadow",
            description: "border(3, cyan) + shadow(30, blue, offset) — basic compositor",
            material: Material::new()
                .border(3.0, Color::from_hex(0x00CCFF))
                .shadow(30.0, Color::from_hex(0x0066FF).with_alpha(0.8), [0.0, 4.0]),
            bg_dark: Color::from_hex(0x1a1a30),
            bg_light: Color::from_hex(0xe0e0f0),
        },
        EffectEntry {
            name: "Kitchen Sink",
            description: "specular + fresnel + shimmer + cursor light + inset",
            material: Material::new()
                .specular(0.6, 16.0)
                .fresnel(0.5)
                .surface_effect(SurfaceEffect::Shimmer, 0.2)
                .dynamic_lighting(LightingMode::Cursor, 0.6)
                .inset(0.3, 8.0),
            bg_dark: Color::from_hex(0x2a2a4a),
            bg_light: Color::from_hex(0xc8c8e0),
        },
    ]
}

// =============================================================================
// UI Construction
// =============================================================================

fn build_ui(page: usize, total: usize, entry: &EffectEntry, dark_mode: bool) -> View {
    let text_primary = if dark_mode {
        obsidian_palette::TEXT_PRIMARY
    } else {
        frosted_palette::TEXT_PRIMARY
    };
    let text_secondary = if dark_mode {
        obsidian_palette::TEXT_SECONDARY
    } else {
        frosted_palette::TEXT_SECONDARY
    };

    let bg = if dark_mode { entry.bg_dark } else { entry.bg_light };
    let card_text = if dark_mode { Color::WHITE } else { text_primary };

    let card = View::new()
        .style(
            Style::new()
                .width(700.0)
                .height(400.0)
                .corner_radius(20.0)
                .background(bg)
                .center()
                .with_material(entry.material.clone()),
        )
        .text(entry.name)
        .font_size(28.0)
        .text_color(card_text)
        .text_centered();

    let counter = format!("{} / {}", page + 1, total);

    vstack([
        // Title
        label(&format!("Effect: {}", entry.name))
            .font_size(24.0)
            .color(text_primary)
            .build(),
        // Description
        label(entry.description)
            .font_size(14.0)
            .color(text_secondary)
            .build(),
        spacer().min(16.0).into(),
        // The big card
        card,
        spacer().min(16.0).into(),
        // Navigation
        label(&format!("← →  Page {}   |   D: Theme   |   Space: Pause   |   Mouse: Hover card", counter))
            .font_size(12.0)
            .color(text_secondary)
            .build(),
    ])
    .gap(4.0)
    .padding(32.0)
    .build()
}

// =============================================================================
// Application
// =============================================================================

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,
    bg_quads: Vec<Quad>,

    catalog: Vec<EffectEntry>,
    page: usize,

    dark_mode: Signal<bool>,
    paused: Signal<bool>,
    start_time: Instant,
    needs_rebuild: bool,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            bg_quads: Vec::new(),
            catalog: effect_catalog(),
            page: 0,
            dark_mode: Signal::new(true),
            paused: Signal::new(false),
            start_time: Instant::now(),
            needs_rebuild: false,
        }
    }

    fn rebuild_ui(&mut self) {
        if self.renderer.is_none() {
            return;
        }
        let dark_mode = self.dark_mode.get_untracked();
        let total = self.catalog.len();
        let entry = &self.catalog[self.page];
        let view = build_ui(self.page, total, entry, dark_mode);

        if let Some(ref mut tree) = self.view_tree {
            if let Err(e) = tree.set_root(view) {
                eprintln!("Failed to set root: {e}");
                return;
            }
        } else {
            match ViewTree::new(view) {
                Ok(t) => self.view_tree = Some(t),
                Err(e) => {
                    eprintln!("Failed to create ViewTree: {e}");
                    return;
                }
            }
        }

        // Background quad
        let size = self.window.as_ref().map(|w| w.inner_size()).unwrap_or_default();
        let w = size.width as f32;
        let h = size.height as f32;

        let (c1, c2) = if dark_mode {
            (Color::from_hex(0x0a0a1a), Color::from_hex(0x1a1a3e))
        } else {
            (Color::from_hex(0xf0f0ff), Color::from_hex(0xe0e0f8))
        };

        self.bg_quads = vec![
            Quad::new()
                .size(w, h)
                .gradient(c1, c2)
                .gradient_angle_degrees(135.0),
        ];

        self.needs_rebuild = false;
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let (renderer, window) = pollster::block_on(Renderer::create_window(
            Window::default_attributes()
                .with_title("Effects Showcase — Lumina UI")
                .with_inner_size(LogicalSize::new(900, 700))
                .with_min_inner_size(LogicalSize::new(600, 400)),
            event_loop,
        ))
        .expect("Failed to create renderer");

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.start_time = Instant::now();
        self.rebuild_ui();

        let total = self.catalog.len();
        println!("Effects Showcase — {total} effects");
        println!("Left/Right: page  |  D: theme  |  Space: pause  |  Q: quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            renderer.dispatch_event(tree, &event);
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match event.physical_key {
                        PhysicalKey::Code(KeyCode::Escape | KeyCode::KeyQ) => {
                            event_loop.exit();
                        }
                        PhysicalKey::Code(KeyCode::KeyD) => {
                            self.dark_mode.update(|d| *d = !*d);
                            self.needs_rebuild = true;
                        }
                        PhysicalKey::Code(KeyCode::Space) => {
                            self.paused.update(|p| *p = !*p);
                        }
                        PhysicalKey::Code(KeyCode::ArrowRight) => {
                            if self.page + 1 < self.catalog.len() {
                                self.page += 1;
                            } else {
                                self.page = 0;
                            }
                            self.needs_rebuild = true;
                        }
                        PhysicalKey::Code(KeyCode::ArrowLeft) => {
                            if self.page > 0 {
                                self.page -= 1;
                            } else {
                                self.page = self.catalog.len() - 1;
                            }
                            self.needs_rebuild = true;
                        }
                        _ => {}
                    }
                }
            }

            WindowEvent::Resized(_) => {
                self.needs_rebuild = true;
            }

            WindowEvent::RedrawRequested => {
                if self.needs_rebuild {
                    self.rebuild_ui();
                }

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                self.engine.update_timing();
                while self.engine.consume_tick() {
                    self.engine
                        .tick_animations(renderer.interaction_state_mut());
                    tree.update_overlay_animations(self.engine.tick_rate().as_secs_f32());
                }

                let bg = if self.dark_mode.get_untracked() {
                    obsidian_palette::BACKGROUND
                } else {
                    frosted_palette::BACKGROUND
                };

                let clear_color = wgpu::Color {
                    r: bg.r as f64,
                    g: bg.g as f64,
                    b: bg.b as f64,
                    a: 1.0,
                };

                let time = if self.paused.get_untracked() {
                    0.0
                } else {
                    self.start_time.elapsed().as_secs_f32()
                };

                let result = renderer.frame(clear_color, time).map(|frame| {
                    frame
                        .quads(&self.bg_quads)
                        .animated_view_tree(tree)
                        .present()
                });

                match result {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => eprintln!("Render error: {e}"),
                    Err(e) => eprintln!("Frame error: {e}"),
                }

                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn main() {
    env_logger::init();

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}
