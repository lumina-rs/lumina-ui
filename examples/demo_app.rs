//! Lumina UI Demo Application
//!
//! Demonstrates the View-based widget architecture with:
//! - Button widget rendering with integrated text
//! - Layout helpers (vstack, hstack, spacer, label)
//! - Keyboard navigation
//! - Dark theme support
//!
//! # Running
//!
//! ```bash
//! cargo run --example demo_app
//! ```

use std::sync::Arc;
use std::time::Instant;

use lumina::{Rect, Renderer, Signal, View, ViewId, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::widgets::{button, ButtonVariant};
use lumina_ui::{frosted_palette, obsidian_palette};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{CursorIcon, Window, WindowId};

const NUM_BUTTONS: usize = 5;

// =============================================================================
// Application State
// =============================================================================

struct AppState {
    hovered_button: Signal<Option<usize>>,
    focused_button: Signal<Option<usize>>,
    keyboard_nav_active: Signal<bool>,
    click_count: Signal<u32>,
    dark_mode: Signal<bool>,
    mouse_position: (f32, f32),
}

impl AppState {
    fn new() -> Self {
        Self {
            hovered_button: Signal::new(None),
            focused_button: Signal::new(Some(0)),
            keyboard_nav_active: Signal::new(false),
            click_count: Signal::new(0),
            dark_mode: Signal::new(false),
            mouse_position: (0.0, 0.0),
        }
    }
}

// =============================================================================
// Layout Tracking
// =============================================================================

#[derive(Clone, Default)]
struct LayoutIds {
    buttons: Vec<ViewId>,
}

#[derive(Clone, Default)]
struct LayoutBounds {
    buttons: Vec<Rect>,
}

// =============================================================================
// Application
// =============================================================================

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    state: AppState,
    scale_factor: f32,
    size: PhysicalSize<u32>,
    start_time: Instant,
    layout_bounds: LayoutBounds,
    current_cursor: CursorIcon,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            state: AppState::new(),
            scale_factor: 1.0,
            size: PhysicalSize::new(800, 600),
            start_time: Instant::now(),
            layout_bounds: LayoutBounds::default(),
            current_cursor: CursorIcon::Default,
        }
    }

    fn update_cursor(&mut self) {
        let new_cursor = if self.state.hovered_button.get_untracked().is_some() {
            CursorIcon::Pointer
        } else {
            CursorIcon::Default
        };

        if new_cursor != self.current_cursor {
            self.current_cursor = new_cursor;
            if let Some(window) = &self.window {
                window.set_cursor(new_cursor);
            }
        }
    }

    fn build_ui(&self) -> (View, LayoutIds) {
        let mut layout_ids = LayoutIds::default();

        let hovered = self.state.hovered_button.get_untracked();
        let focused = self.state.focused_button.get_untracked();
        let keyboard_nav = self.state.keyboard_nav_active.get_untracked();
        let click_count = self.state.click_count.get_untracked();
        let dark_mode = self.state.dark_mode.get_untracked();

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

        let buttons_config = [
            ("Primary", ButtonVariant::Primary, 0),
            ("Secondary", ButtonVariant::Secondary, 1),
            ("Ghost", ButtonVariant::Ghost, 2),
            ("Danger", ButtonVariant::Danger, 3),
        ];

        let button_views: Vec<View> = buttons_config
            .iter()
            .map(|(btn_label, variant, idx)| {
                let is_hovered = hovered == Some(*idx);
                let is_focused = keyboard_nav && focused == Some(*idx);

                let mut btn = button(*btn_label)
                    .variant(*variant)
                    .hovered(is_hovered)
                    .focused(is_focused);

                if dark_mode {
                    btn = btn.dark();
                }

                let btn_view = btn.build();
                layout_ids.buttons.push(btn_view.id());
                btn_view
            })
            .collect();

        // Theme toggle button
        let theme_label = if dark_mode { "Light Mode" } else { "Dark Mode" };
        let theme_btn = {
            let is_hovered = hovered == Some(4);
            let is_focused = keyboard_nav && focused == Some(4);

            let mut btn = button(theme_label)
                .variant(ButtonVariant::Ghost)
                .hovered(is_hovered)
                .focused(is_focused);

            if dark_mode {
                btn = btn.dark();
            }

            let view = btn.build();
            layout_ids.buttons.push(view.id());
            view
        };

        let title = label("Lumina UI Demo")
            .font_size(24.0)
            .color(text_primary)
            .build();

        let counter = label(&format!("Clicks: {}", click_count))
            .font_size(16.0)
            .color(text_primary)
            .build();

        let instructions = vstack([
            label("Tab / Arrow keys: Navigate")
                .font_size(13.0)
                .color(text_secondary)
                .build(),
            label("Enter / Space: Activate")
                .font_size(13.0)
                .color(text_secondary)
                .build(),
            label("D: Toggle dark mode")
                .font_size(13.0)
                .color(text_secondary)
                .build(),
        ])
        .gap(4.0)
        .build();

        let view = vstack([
            title,
            hstack(button_views).gap(12.0).build(),
            hstack([theme_btn]).build(),
            spacer().min(16.0).into(),
            counter,
            spacer().into(),
            instructions,
        ])
        .gap(8.0)
        .padding(32.0)
        .build();

        (view, layout_ids)
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        for (i, rect) in self.layout_bounds.buttons.iter().enumerate() {
            if x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height {
                return Some(i);
            }
        }
        None
    }

    fn handle_click(&mut self, index: usize) {
        if index == 4 {
            self.state.dark_mode.update(|d| *d = !*d);
        } else {
            self.state.click_count.update(|c| *c += 1);
        }
    }

    fn handle_key(&mut self, key: &Key, state: ElementState) {
        if state != ElementState::Pressed {
            return;
        }

        self.state.keyboard_nav_active.set(true);
        let current = self.state.focused_button.get_untracked().unwrap_or(0);

        match key {
            Key::Named(NamedKey::Tab)
            | Key::Named(NamedKey::ArrowRight)
            | Key::Named(NamedKey::ArrowDown) => {
                self.state.focused_button.set(Some((current + 1) % NUM_BUTTONS));
            }
            Key::Named(NamedKey::ArrowLeft) | Key::Named(NamedKey::ArrowUp) => {
                self.state.focused_button.set(Some(if current == 0 {
                    NUM_BUTTONS - 1
                } else {
                    current - 1
                }));
            }
            Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Space) => {
                self.handle_click(current);
            }
            Key::Character(c) if c == "d" || c == "D" => {
                self.state.dark_mode.update(|d| *d = !*d);
            }
            _ => {}
        }

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn render(&mut self) {
        let (view, layout_ids) = self.build_ui();

        let Some(renderer) = &mut self.renderer else { return };

        let (width, height) = renderer.size();
        let logical_width = width as f32 / self.scale_factor;
        let logical_height = height as f32 / self.scale_factor;

        let mut tree = match ViewTree::new(view) {
            Ok(t) => t,
            Err(_) => return,
        };

        if renderer
            .layout_view_tree(&mut tree, logical_width, logical_height)
            .is_err()
        {
            return;
        }

        // Extract bounds for hit testing
        let mut layout_bounds = LayoutBounds::default();
        for button_id in &layout_ids.buttons {
            if let Some(rect) = tree.get_bounds(*button_id) {
                layout_bounds.buttons.push(rect);
            }
        }
        self.layout_bounds = layout_bounds;

        let dark_mode = self.state.dark_mode.get_untracked();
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

        if let Ok(frame) = renderer.frame(clear_color, time) {
            let _ = frame.view_tree(&tree).present();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window_attrs = Window::default_attributes()
            .with_title("Lumina UI Demo")
            .with_inner_size(LogicalSize::new(800, 600))
            .with_min_inner_size(LogicalSize::new(400, 300));

        let window = Arc::new(event_loop.create_window(window_attrs).unwrap());
        self.scale_factor = window.scale_factor() as f32;
        self.size = window.inner_size();

        let mut renderer = pollster::block_on(Renderer::from_arc_window(
            window.clone(),
            self.size.width,
            self.size.height,
        ))
        .expect("Failed to create renderer");

        renderer.set_scale_factor(self.scale_factor);

        self.window = Some(window);
        self.renderer = Some(renderer);

        println!("Lumina UI Demo - Press D for dark mode");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::Resized(size) => {
                self.size = size;
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.scale_factor = scale_factor as f32;
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_scale_factor(self.scale_factor);
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                let x = position.x as f32 / self.scale_factor;
                let y = position.y as f32 / self.scale_factor;
                self.state.mouse_position = (x, y);

                let hovered = self.hit_test(x, y);
                if hovered != self.state.hovered_button.get_untracked() {
                    self.state.hovered_button.set(hovered);
                    self.state.keyboard_nav_active.set(false);
                    self.update_cursor();
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }

            WindowEvent::CursorLeft { .. } => {
                self.state.hovered_button.set(None);
                self.update_cursor();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left && state == ElementState::Pressed {
                    let (x, y) = self.state.mouse_position;
                    if let Some(idx) = self.hit_test(x, y) {
                        self.handle_click(idx);
                        if let Some(window) = &self.window {
                            window.request_redraw();
                        }
                    }
                }
            }

            WindowEvent::KeyboardInput {
                event: KeyEvent { logical_key, state, .. },
                ..
            } => {
                self.handle_key(&logical_key, state);
            }

            WindowEvent::RedrawRequested => {
                self.render();
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // Event-driven redraws only
    }
}

fn main() {
    env_logger::init();

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Wait); // Event-driven, not polling

    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}
