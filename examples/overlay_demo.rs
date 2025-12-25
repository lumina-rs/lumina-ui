//! Overlay System Demo
//!
//! Demonstrates the overlay system with:
//! - Modal dialogs with scrim backdrop
//! - Click-outside and Escape dismissal
//! - Animations (fade + scale)
//!
//! # Running
//!
//! ```bash
//! cargo run --example overlay_demo --features overlays
//! ```
//!
//! # Controls
//! - M: Open modal
//! - Escape: Close modal
//! - D: Toggle dark mode
//! - Q: Quit

use std::sync::Arc;
use std::time::Instant;

use lumina::{
    Color, Engine, Quad, Renderer, Signal, Style, StyleOverride, Transition, View, ViewTree,
};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::overlay::OverlayManager;
use lumina_ui::{frosted_palette, obsidian_palette};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Window, WindowId};

// =============================================================================
// UI Building Helpers
// =============================================================================

fn create_button(text: &str, bg: Color, hover_bg: Color, text_color: Color) -> View {
    View::new()
        .style(
            Style::new()
                .height(36.0)
                .padding_edges(8.0, 16.0, 8.0, 16.0)
                .background(bg)
                .corner_radius(8.0)
                .center(),
        )
        .text(text)
        .font_size(14.0)
        .text_color(text_color)
        .text_centered()
        .hover_style(StyleOverride::new().background(hover_bg))
        .pressed_style(StyleOverride::new().background(hover_bg).scale(0.98))
        .transition(Transition::SMOOTH)
}

#[allow(dead_code)]
fn create_primary_button(text: &str, dark_mode: bool) -> View {
    let (bg, hover, text_color) = if dark_mode {
        (
            obsidian_palette::ACCENT,
            obsidian_palette::ACCENT_HOVER,
            Color::WHITE,
        )
    } else {
        (
            frosted_palette::ACCENT,
            frosted_palette::ACCENT_HOVER,
            Color::WHITE,
        )
    };
    create_button(text, bg, hover, text_color)
}

fn create_secondary_button(text: &str, dark_mode: bool) -> View {
    let (bg, hover, text_color) = if dark_mode {
        (
            obsidian_palette::SURFACE,
            obsidian_palette::HOVER_OVERLAY,
            obsidian_palette::TEXT_PRIMARY,
        )
    } else {
        (
            frosted_palette::SURFACE,
            frosted_palette::HOVER_OVERLAY,
            frosted_palette::TEXT_PRIMARY,
        )
    };
    create_button(text, bg, hover, text_color)
}

fn create_danger_button(text: &str, dark_mode: bool) -> View {
    let (bg, hover, text_color) = if dark_mode {
        (
            obsidian_palette::ERROR,
            obsidian_palette::ERROR.with_alpha(0.8),
            Color::WHITE,
        )
    } else {
        (
            frosted_palette::ERROR,
            frosted_palette::ERROR.with_alpha(0.8),
            Color::WHITE,
        )
    };
    create_button(text, bg, hover, text_color)
}

/// Creates a card/panel style
fn card_style(dark_mode: bool) -> Style {
    let bg = if dark_mode {
        obsidian_palette::SURFACE
    } else {
        frosted_palette::SURFACE
    };
    Style::new()
        .background(bg)
        .corner_radius(12.0)
        .padding(24.0)
}

// =============================================================================
// Application State
// =============================================================================

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,
    modal_tree: Option<ViewTree>,
    overlays: OverlayManager,

    // State
    dark_mode: Signal<bool>,
    modal_open: bool,
    modal_animation: f32, // 0.0 = closed, 1.0 = open
    start_time: Instant,
    mouse_pos: (f32, f32),
    modifiers: ModifiersState,
    needs_rebuild: bool,
    viewport: (f32, f32),
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            modal_tree: None,
            overlays: OverlayManager::new(800.0, 600.0),
            dark_mode: Signal::new(true),
            modal_open: false,
            modal_animation: 0.0,
            start_time: Instant::now(),
            mouse_pos: (0.0, 0.0),
            modifiers: ModifiersState::empty(),
            needs_rebuild: false,
            viewport: (800.0, 600.0),
        }
    }

    /// Builds the main background UI
    fn build_main_ui(&self) -> View {
        let dark_mode = self.dark_mode.get_untracked();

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

        // Title
        let title = label("Overlay System Demo")
            .font_size(28.0)
            .color(text_primary)
            .build();

        let subtitle = label("Press M to open a modal dialog")
            .font_size(14.0)
            .color(text_secondary)
            .build();

        // Background content to show behind scrim
        let bg_content = vstack([
            label("Background Content")
                .font_size(18.0)
                .color(text_primary)
                .build(),
            label("This content will be dimmed when the modal opens.")
                .font_size(13.0)
                .color(text_secondary)
                .build(),
            label("The scrim provides visual separation and focus.")
                .font_size(13.0)
                .color(text_secondary)
                .build(),
            spacer().min(16.0).into(),
            hstack([
                create_secondary_button("Button A", dark_mode),
                create_secondary_button("Button B", dark_mode),
                create_secondary_button("Button C", dark_mode),
            ])
            .gap(8.0)
            .build(),
        ])
        .gap(8.0)
        .build()
        .style(card_style(dark_mode));

        // More background content
        let more_content = hstack([
            View::new()
                .style(card_style(dark_mode).width(150.0).height(100.0))
                .text("Card 1")
                .font_size(16.0)
                .text_color(text_primary)
                .text_centered(),
            View::new()
                .style(card_style(dark_mode).width(150.0).height(100.0))
                .text("Card 2")
                .font_size(16.0)
                .text_color(text_primary)
                .text_centered(),
            View::new()
                .style(card_style(dark_mode).width(150.0).height(100.0))
                .text("Card 3")
                .font_size(16.0)
                .text_color(text_primary)
                .text_centered(),
        ])
        .gap(16.0)
        .build();

        // Instructions
        let instructions = vstack([
            label("Keyboard Controls:")
                .font_size(14.0)
                .color(text_primary)
                .build(),
            label("  M: Open modal")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
            label("  Escape: Close modal")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
            label("  D: Toggle dark mode")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
            label("  Q: Quit")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
        ])
        .gap(4.0)
        .build();

        // Main layout
        vstack([
            title,
            subtitle,
            spacer().min(24.0).into(),
            bg_content,
            spacer().min(16.0).into(),
            more_content,
            spacer().into(),
            instructions,
        ])
        .gap(8.0)
        .padding(32.0)
        .build()
    }

    /// Builds modal content
    fn build_modal_content(&self) -> View {
        let dark_mode = self.dark_mode.get_untracked();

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

        let title = label("Confirm Action")
            .font_size(20.0)
            .color(text_primary)
            .build();

        let message =
            label("Are you sure you want to proceed?\nThis action cannot be undone.")
                .font_size(14.0)
                .color(text_secondary)
                .build();

        let buttons = hstack([
            create_secondary_button("Cancel", dark_mode),
            create_danger_button("Delete", dark_mode),
        ])
        .gap(12.0)
        .build();

        vstack([
            title,
            spacer().min(12.0).into(),
            message,
            spacer().min(24.0).into(),
            buttons,
        ])
        .gap(4.0)
        .build()
        .style(
            card_style(dark_mode)
                .width(340.0)
                .shadow(16.0, Color::BLACK.with_alpha(0.3), [0.0, 8.0]),
        )
    }

    fn rebuild_ui(&mut self) {
        let (width, height) = {
            let Some(renderer) = &self.renderer else {
                return;
            };
            renderer.size()
        };

        self.viewport = (width, height);

        // Build both views first (before borrowing renderer)
        let view = self.build_main_ui();
        let modal_view = self.build_modal_content();

        // Build main UI
        let mut tree = match ViewTree::new(view) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("Failed to create ViewTree: {e}");
                return;
            }
        };

        // Build modal UI
        let mut modal_tree = match ViewTree::new(modal_view) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("Failed to create modal ViewTree: {e}");
                return;
            }
        };

        // Now borrow renderer for layout
        let Some(renderer) = &mut self.renderer else {
            return;
        };

        if let Err(e) = renderer.layout_view_tree(&mut tree, width, height) {
            eprintln!("Layout error: {e}");
            return;
        }

        if let Err(e) = renderer.layout_view_tree(&mut modal_tree, width, height) {
            eprintln!("Modal layout error: {e}");
            return;
        }

        self.view_tree = Some(tree);
        self.modal_tree = Some(modal_tree);
        self.overlays.set_viewport(width, height);
        self.needs_rebuild = false;
    }

    fn open_modal(&mut self) {
        self.modal_open = true;
        println!("Modal opened");
    }

    fn close_modal(&mut self) {
        self.modal_open = false;
        println!("Modal closed");
    }

    /// Generate quads for the modal overlay
    fn generate_modal_quads(&self) -> Vec<Quad> {
        let mut quads = Vec::new();

        if self.modal_animation <= 0.0 {
            return quads;
        }

        let progress = self.modal_animation;

        // Scrim backdrop
        let scrim_alpha = 0.5 * progress;
        let scrim = Quad::new()
            .at(0.0, 0.0)
            .size(self.viewport.0, self.viewport.1)
            .color(Color::BLACK.with_alpha(scrim_alpha))
            .z_index(1000.0);
        quads.push(scrim);

        // Modal content
        if let Some(modal_tree) = &self.modal_tree {
            let modal_quads = modal_tree.generate_animated_quads();

            // Get modal size from tree
            let modal_bounds = modal_tree.get_bounds(modal_tree.root().id());
            let (modal_w, modal_h) = modal_bounds
                .map(|b| (b.width, b.height))
                .unwrap_or((340.0, 200.0));

            // Center the modal
            let modal_x = (self.viewport.0 - modal_w) / 2.0;
            let modal_y = (self.viewport.1 - modal_h) / 2.0;

            // Apply animation
            let scale = 0.95 + 0.05 * progress;

            for quad in modal_quads {
                // Transform position
                let qx = quad.position[0];
                let qy = quad.position[1];
                let qw = quad.size[0];
                let qh = quad.size[1];

                // Apply scale around modal center
                let center_x = modal_x + modal_w / 2.0;
                let center_y = modal_y + modal_h / 2.0;

                let scaled_w = qw * scale;
                let scaled_h = qh * scale;
                let scaled_x = center_x + (qx + modal_x - center_x + qw / 2.0) * scale - scaled_w / 2.0;
                let scaled_y = center_y + (qy + modal_y - center_y + qh / 2.0) * scale - scaled_h / 2.0;

                // Apply fade - extract background color before consuming style
                let bg_color = quad.style.background;
                let new_alpha = bg_color.a * progress;
                let new_bg = bg_color.with_alpha(new_alpha);

                let animated_quad = Quad {
                    position: [scaled_x, scaled_y, 1001.0],
                    size: [scaled_w, scaled_h],
                    style: quad.style.background(new_bg),
                };
                quads.push(animated_quad);
            }
        }

        quads
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Overlay Demo - Press M for Modal")
                        .with_inner_size(LogicalSize::new(800, 600))
                        .with_min_inner_size(LogicalSize::new(400, 300)),
                )
                .expect("Failed to create window"),
        );

        let size = window.inner_size();
        let mut renderer = pollster::block_on(Renderer::from_arc_window(
            window.clone(),
            size.width,
            size.height,
        ))
        .expect("Failed to create renderer");

        renderer.set_scale_factor(window.scale_factor() as f32);

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.overlays = OverlayManager::new(size.width as f32, size.height as f32);
        self.start_time = Instant::now();

        self.rebuild_ui();

        println!("Overlay Demo");
        println!("Controls:");
        println!("  M: Open modal");
        println!("  Escape: Close modal");
        println!("  D: Toggle dark mode");
        println!("  Q: Quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state.is_pressed();

                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) if pressed => {
                        if self.modal_open {
                            self.close_modal();
                        } else {
                            event_loop.exit();
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyQ) if pressed => {
                        event_loop.exit();
                    }
                    PhysicalKey::Code(KeyCode::KeyM) if pressed => {
                        if !self.modal_open {
                            self.open_modal();
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyD) if pressed => {
                        self.dark_mode.update(|d| *d = !*d);
                        self.needs_rebuild = true;
                    }
                    _ => {}
                }
            }

            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }

            WindowEvent::CursorMoved { position, .. } => {
                if let Some(renderer) = &self.renderer {
                    self.mouse_pos = renderer.to_logical(position.x as f32, position.y as f32);
                }
            }

            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left && state == ElementState::Pressed {
                    // If modal is open and click is outside modal, close it
                    if self.modal_open {
                        if let Some(modal_tree) = &self.modal_tree {
                            let modal_bounds = modal_tree.get_bounds(modal_tree.root().id());
                            if let Some(bounds) = modal_bounds {
                                let modal_x = (self.viewport.0 - bounds.width) / 2.0;
                                let modal_y = (self.viewport.1 - bounds.height) / 2.0;

                                let in_modal = self.mouse_pos.0 >= modal_x
                                    && self.mouse_pos.0 <= modal_x + bounds.width
                                    && self.mouse_pos.1 >= modal_y
                                    && self.mouse_pos.1 <= modal_y + bounds.height;

                                if !in_modal {
                                    // Click outside - close modal
                                    // (For this demo, we don't close on outside click to match ModalOptions default)
                                    // Uncomment to enable:
                                    // self.close_modal();
                                }
                            }
                        }
                    }
                }
            }

            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
                self.overlays
                    .set_viewport(size.width as f32, size.height as f32);
                self.needs_rebuild = true;
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_scale_factor(scale_factor as f32);
                }
            }

            WindowEvent::RedrawRequested => {
                if self.needs_rebuild {
                    self.rebuild_ui();
                }

                // Animate modal (update animation state before generating quads)
                let dt = 1.0 / 60.0; // Approximate frame time
                if self.modal_open {
                    self.modal_animation = (self.modal_animation + dt * 8.0).min(1.0);
                } else {
                    self.modal_animation = (self.modal_animation - dt * 8.0).max(0.0);
                }

                // Generate modal quads first (before borrowing renderer/tree)
                let modal_quads = self.generate_modal_quads();

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                // Update timing and animations
                self.engine.update_timing();
                while self.engine.consume_tick() {
                    self.engine.tick_view_tree_animations(tree);
                    if let Some(modal_tree) = &mut self.modal_tree {
                        self.engine.tick_view_tree_animations(modal_tree);
                    }
                }

                let dark_mode = self.dark_mode.get_untracked();
                let bg = if dark_mode {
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

                let time = self.start_time.elapsed().as_secs_f32();

                // Generate main UI quads
                let mut all_quads = tree.generate_animated_quads();

                // Add modal quads (includes scrim)
                all_quads.extend(modal_quads);

                // Render
                let result = renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.quads(&all_quads).present());

                match result {
                    Ok(Ok(())) => {}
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
