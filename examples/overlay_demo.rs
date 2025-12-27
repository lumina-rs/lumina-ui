//! Overlay System Demo
//!
//! Demonstrates the overlay system with:
//! - Modal dialogs with scrim backdrop
//! - Click-outside and Escape dismissal
//! - Animations (fade + scale)
//! - Proper use of OverlayManager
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

use lumina::{Color, Engine, Renderer, Signal, Style, StyleOverride, Transition, View, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::overlay::{ModalBackdrop, ModalOptions, OverlayId, OverlayManager};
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

/// Returns the card background color for the current theme
fn card_bg(dark_mode: bool) -> Color {
    if dark_mode {
        obsidian_palette::SURFACE
    } else {
        frosted_palette::SURFACE
    }
}

/// Creates a card/panel style (use only for leaf views, not containers)
fn card_style(dark_mode: bool) -> Style {
    Style::new()
        .background(card_bg(dark_mode))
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
    overlays: OverlayManager,

    // State
    dark_mode: Signal<bool>,
    modal_id: Option<OverlayId>,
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
            overlays: OverlayManager::new(800.0, 600.0),
            dark_mode: Signal::new(true),
            modal_id: None,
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
        .with_style(|s| s.background(card_bg(dark_mode)).corner_radius(12.0).padding(24.0));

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
        .with_style(|s| {
            s.background(card_bg(dark_mode))
                .corner_radius(12.0)
                .padding(24.0)
                .width(340.0)
                .shadow(16.0, Color::BLACK.with_alpha(0.3), [0.0, 8.0])
        })
    }

    fn rebuild_ui(&mut self) {
        let (width, height) = {
            let Some(renderer) = &self.renderer else {
                return;
            };
            renderer.size()
        };

        self.viewport = (width, height);

        // Build main UI view
        let view = self.build_main_ui();

        // Build main UI tree
        let mut tree = match ViewTree::new(view) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("Failed to create ViewTree: {e}");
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

        // Compute layout for overlays using the renderer's text measurer
        if let Some(text_measurer) = renderer.compositor_mut().text_renderer_mut() {
            if let Err(e) = self.overlays.compute_layout(&tree, text_measurer) {
                eprintln!("Overlay layout error: {e}");
            }
        }

        self.view_tree = Some(tree);
        self.overlays.set_viewport(width, height);
        self.needs_rebuild = false;
    }

    fn open_modal(&mut self) {
        if self.modal_id.is_some() {
            return; // Already open
        }

        let modal_content = self.build_modal_content();
        let options = ModalOptions::default()
            .backdrop(ModalBackdrop::Scrim(Color::BLACK.with_alpha(0.5)));

        match self.overlays.modal(modal_content, options) {
            Ok(id) => {
                self.modal_id = Some(id);
                self.needs_rebuild = true;
            }
            Err(e) => {
                eprintln!("Failed to open modal: {e}");
            }
        }
    }

    fn is_modal_open(&self) -> bool {
        self.modal_id.is_some() && !self.overlays.is_empty()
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

                // Let overlay manager handle key events first
                if pressed {
                    if let PhysicalKey::Code(KeyCode::Escape) = event.physical_key {
                        // Try overlay first
                        let key_event = lumina::KeyEvent::Down {
                            key: lumina::Key::Escape,
                            modifiers: lumina::Modifiers::default(),
                        };
                        if self.overlays.handle_key_event(key_event) {
                            self.modal_id = None; // Clear our tracking
                            return;
                        }
                    }
                }

                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) if pressed => {
                        event_loop.exit();
                    }
                    PhysicalKey::Code(KeyCode::KeyQ) if pressed => {
                        event_loop.exit();
                    }
                    PhysicalKey::Code(KeyCode::KeyM) if pressed => {
                        if !self.is_modal_open() {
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
                if button == MouseButton::Left {
                    let kind = if state == ElementState::Pressed {
                        lumina::PointerEventKind::Down
                    } else {
                        lumina::PointerEventKind::Up
                    };

                    let pointer_event = lumina::PointerEvent {
                        x: self.mouse_pos.0,
                        y: self.mouse_pos.1,
                        button: 0, // Left button
                        click_count: 1,
                        modifiers: lumina::Modifiers::default(),
                        pointer_type: lumina::PointerType::Mouse,
                    };

                    // Let overlay manager handle pointer events first
                    if self.overlays.handle_pointer_event(pointer_event, kind) {
                        // Event consumed by overlay
                        return;
                    }

                    // Otherwise, pass to main view tree
                    if let Some(tree) = &mut self.view_tree {
                        tree.handle_pointer_event(pointer_event, kind);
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

                // Advance overlay animations
                let dt = 1.0 / 60.0; // Approximate frame time
                self.overlays.tick(dt);

                // Check if modal was closed by overlay manager
                if self.modal_id.is_some() && self.overlays.is_empty() {
                    self.modal_id = None;
                }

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

                // Update overlay transforms for positioning and animation
                self.overlays.update_transforms();

                // Render: main tree, then backdrop quads, then overlay trees
                let result = renderer.frame(clear_color, time).map(|frame| {
                    let mut f = frame.add_animated_view_tree(tree);

                    // Add backdrop quads (scrim) between main UI and overlays
                    let backdrop_quads = self.overlays.generate_backdrop_quads();
                    f = f.quads(&backdrop_quads);

                    // Add overlay trees
                    for overlay_tree in self.overlays.trees() {
                        f = f.add_animated_view_tree(overlay_tree);
                    }

                    f.present()
                });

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
