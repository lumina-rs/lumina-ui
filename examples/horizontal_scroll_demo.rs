//! Lumina UI Horizontal Scroll Demo
//!
//! Demonstrates the scroll view widget with horizontal scrolling:
//! - Horizontal scrollable container
//! - Momentum scrolling with spring physics
//! - Auto-hiding horizontal scrollbar with fade animation
//! - Keyboard navigation (Left/Right, Home/End)
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll horizontally
//! - **Arrow Left/Right**: Scroll by step
//! - **Home/End**: Jump to start/end
//! - **Q**: Quit

use std::sync::Arc;
use std::time::Instant;

use lumina::{Color, Engine, FlexDirection, Renderer, Style, View, ViewTree};
use lumina_ui::{
    apply_scroll_offset_2d, apply_scroll_offset_2d_current, obsidian_palette, scroll_view,
    ScrollController,
};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const VIEWPORT_WIDTH: f32 = 500.0;
const VIEWPORT_HEIGHT: f32 = 200.0;
const CONTENT_WIDTH: f32 = 2000.0;
const ITEM_WIDTH: f32 = 120.0;
const ITEM_GAP: f32 = 12.0;

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,

    // Scroll controller for horizontal scrolling
    scroll: ScrollController,

    // Timing
    start_time: Instant,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            scroll: ScrollController::horizontal(VIEWPORT_WIDTH, CONTENT_WIDTH),
            start_time: Instant::now(),
        }
    }

    fn build_content(&self) -> View {
        // Create colored cards arranged horizontally
        let item_count = (CONTENT_WIDTH / (ITEM_WIDTH + ITEM_GAP)) as usize;

        // Predefined colors for variety
        let colors = [
            Color::from_rgb(0.9, 0.3, 0.3), // Red
            Color::from_rgb(0.3, 0.7, 0.9), // Blue
            Color::from_rgb(0.3, 0.8, 0.4), // Green
            Color::from_rgb(0.9, 0.7, 0.2), // Yellow
            Color::from_rgb(0.7, 0.4, 0.9), // Purple
            Color::from_rgb(0.9, 0.5, 0.2), // Orange
        ];

        let items: Vec<View> = (0..item_count)
            .map(|i| {
                let color = colors[i % colors.len()];

                View::new().style(
                    Style::new()
                        .width(ITEM_WIDTH)
                        .height(VIEWPORT_HEIGHT - 40.0)
                        .background(color)
                        .corner_radius(12.0),
                )
            })
            .collect();

        // Horizontal stack of items
        View::new()
            .style(
                Style::new()
                    .height_percent(100.0)
                    .flex_direction(FlexDirection::Row)
                    .gap(ITEM_GAP)
                    .padding(16.0),
            )
            .children(items)
    }

    fn build_ui(&mut self) -> View {
        let content = self.build_content();

        let scrollable = scroll_view(content)
            .controller(&self.scroll)
            .dark()
            .build();

        let scroll_container = View::new()
            .style(
                Style::new()
                    .width(VIEWPORT_WIDTH)
                    .height(VIEWPORT_HEIGHT)
                    .background(obsidian_palette::SURFACE)
                    .corner_radius(8.0)
                    .padding(1.0),
            )
            .child(scrollable);

        View::new()
            .style(
                Style::new()
                    .width_percent(100.0)
                    .flex_direction(FlexDirection::Column)
                    .padding(32.0)
                    .gap(16.0),
            )
            .child(scroll_container)
    }

    fn rebuild_ui(&mut self) {
        let (width, height) = {
            let Some(renderer) = &self.renderer else {
                return;
            };
            renderer.size()
        };

        let view = self.build_ui();

        // Use set_root on existing tree to preserve state (like captured_view for drags)
        // Only create a new tree if none exists
        let tree = if let Some(ref mut existing_tree) = self.view_tree {
            if let Err(e) = existing_tree.set_root(view) {
                eprintln!("Failed to set root: {e}");
                return;
            }
            existing_tree
        } else {
            let new_tree = match ViewTree::new(view) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Failed to create ViewTree: {e}");
                    return;
                }
            };
            self.view_tree = Some(new_tree);
            self.view_tree.as_mut().unwrap()
        };

        let Some(renderer) = &mut self.renderer else {
            return;
        };

        if let Err(e) = renderer.layout_view_tree(tree, width, height) {
            eprintln!("Layout error: {e}");
            return;
        }

        // Apply scroll offset (horizontal)
        let offset_x = self.scroll.offset_x();
        apply_scroll_offset_2d(tree, offset_x, 0.0);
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
                        .with_title("Horizontal Scroll Demo")
                        .with_inner_size(LogicalSize::new(600, 350))
                        .with_min_inner_size(LogicalSize::new(400, 300)),
                )
                .expect("Failed to create window"),
        );

        let size = window.inner_size();
        let renderer = pollster::block_on(Renderer::from_arc_window(
            window.clone(),
            size.width,
            size.height,
        ))
        .expect("Failed to create renderer");

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.start_time = Instant::now();
        self.rebuild_ui();

        println!("Horizontal Scroll Demo - Use mouse wheel or Left/Right arrows, Q to quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(renderer) = &mut self.renderer {
            renderer.handle_window_event(&event);
        }

        if let (Some(tree), Some(renderer)) = (&mut self.view_tree, &mut self.renderer) {
            if let Some(output) = tree.handle_window_event(renderer.interaction_state_mut(), &event) {
                if let Some(window) = &self.window {
                    if let Some(cursor) = output.cursor {
                        window.set_cursor(cursor.to_winit());
                    }
                }
            }
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    if let PhysicalKey::Code(KeyCode::KeyQ) = event.physical_key {
                        event_loop.exit();
                    }
                }
            }

            WindowEvent::Resized(_) => self.rebuild_ui(),

            WindowEvent::RedrawRequested => {
                // Fixed timestep physics with interpolation
                self.engine.update_timing();

                // Advance prev=current ONCE at frame start
                if let Some(tree) = &mut self.view_tree {
                    tree.tick_scroll_offsets();
                }

                // Run physics at fixed 240Hz intervals
                let dt = 1.0 / 240.0;
                while self.engine.consume_tick() {
                    self.scroll.tick(dt);

                    // Update scroll offset for interpolation
                    if let Some(tree) = &mut self.view_tree {
                        let offset_x = self.scroll.offset_x();
                        apply_scroll_offset_2d_current(tree, offset_x, 0.0);
                    }
                }

                // Rebuild if scroll state changed
                if self.scroll.needs_rebuild() {
                    self.rebuild_ui();
                }

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                let bg = obsidian_palette::BACKGROUND;
                let clear_color = wgpu::Color {
                    r: bg.r as f64,
                    g: bg.g as f64,
                    b: bg.b as f64,
                    a: 1.0,
                };

                let alpha = self.engine.interpolation_alpha();
                let time = self.start_time.elapsed().as_secs_f32();
                let _ = renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.animated_clipped_view_tree(tree, alpha).present());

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
