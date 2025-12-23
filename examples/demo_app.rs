//! Lumina UI Demo Application
//!
//! Demonstrates the View-based widget architecture with:
//! - Button widget rendering with integrated text
//! - Layout helpers (vstack, hstack, spacer, label)
//! - Animated interactive states (hover, focus, pressed)
//! - Keyboard navigation with spring animations
//! - Dark/light theme support
//!
//! # Running
//!
//! ```bash
//! cargo run --example demo_app
//! ```

use std::sync::Arc;
use std::time::Instant;

use lumina::{Engine, Renderer, Signal, Style, StyleOverride, Transition, View, ViewId, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::{frosted_palette, obsidian_palette};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{CursorIcon, Window, WindowId};

// =============================================================================
// Button Creation with Interactive Styles
// =============================================================================

/// Creates a primary button with hover/focus/pressed animations.
fn create_button(text: &str, variant: ButtonVariant, dark_mode: bool) -> View {
    let (bg, hover_bg, pressed_bg, text_color, border_color) = variant.colors(dark_mode);
    let focus_ring = if dark_mode {
        obsidian_palette::FOCUS_RING
    } else {
        frosted_palette::FOCUS_RING
    };

    // Calculate approximate min width based on text length
    // This is a workaround for text wrapping issue - should be fixed in Lumina
    let approx_char_width = 8.0; // ~8px per char at 14px font
    let text_width = text.len() as f32 * approx_char_width;
    let min_width = text_width + 32.0; // + horizontal padding

    let base_style = Style::new()
        .height(36.0)
        .min_width(min_width)
        .padding_edges(8.0, 16.0, 8.0, 16.0)
        .background(bg)
        .corner_radius(8.0)
        .border(variant.border_width(), border_color)
        .flex_shrink(0.0)
        .center();

    View::new()
        .style(base_style)
        .text(text)
        .font_size(14.0)
        .line_height(16.8)
        .text_color(text_color)
        .text_centered()
        // Hover: brighten
        .hover_style(StyleOverride::new().background(hover_bg).translation(0.0, -1.0))
        // Focus: show ring
        .focused_style(StyleOverride::new().outline(3.0, focus_ring))
        // Pressed: darken and push down
        .pressed_style(
            StyleOverride::new()
                .background(pressed_bg)
                .translation(0.0, 1.0)
                .scale(0.98),
        )
        // Smooth spring animations
        .transition(Transition::SMOOTH)
}

#[derive(Debug, Clone, Copy)]
enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

impl ButtonVariant {
    fn colors(self, dark_mode: bool) -> (lumina::Color, lumina::Color, lumina::Color, lumina::Color, lumina::Color) {
        use lumina::Color;

        if dark_mode {
            match self {
                ButtonVariant::Primary => (
                    obsidian_palette::ACCENT,
                    obsidian_palette::ACCENT_HOVER,
                    obsidian_palette::ACCENT_PRESSED,
                    Color::WHITE,
                    Color::TRANSPARENT,
                ),
                ButtonVariant::Secondary => (
                    Color::TRANSPARENT,
                    obsidian_palette::ACCENT.with_alpha(0.12),
                    obsidian_palette::ACCENT.with_alpha(0.2),
                    obsidian_palette::ACCENT,
                    obsidian_palette::ACCENT,
                ),
                ButtonVariant::Ghost => (
                    Color::TRANSPARENT,
                    obsidian_palette::HOVER_OVERLAY,
                    obsidian_palette::PRESS_OVERLAY,
                    obsidian_palette::TEXT_PRIMARY,
                    Color::TRANSPARENT,
                ),
                ButtonVariant::Danger => (
                    obsidian_palette::ERROR,
                    Color::from_rgb(
                        obsidian_palette::ERROR.r * 1.1,
                        obsidian_palette::ERROR.g * 1.1,
                        obsidian_palette::ERROR.b * 1.1,
                    ),
                    Color::from_rgb(
                        obsidian_palette::ERROR.r * 0.8,
                        obsidian_palette::ERROR.g * 0.8,
                        obsidian_palette::ERROR.b * 0.8,
                    ),
                    Color::WHITE,
                    Color::TRANSPARENT,
                ),
            }
        } else {
            match self {
                ButtonVariant::Primary => (
                    frosted_palette::ACCENT,
                    frosted_palette::ACCENT_HOVER,
                    frosted_palette::ACCENT_PRESSED,
                    Color::WHITE,
                    Color::TRANSPARENT,
                ),
                ButtonVariant::Secondary => (
                    Color::TRANSPARENT,
                    frosted_palette::ACCENT.with_alpha(0.08),
                    frosted_palette::ACCENT.with_alpha(0.15),
                    frosted_palette::ACCENT,
                    frosted_palette::ACCENT,
                ),
                ButtonVariant::Ghost => (
                    Color::TRANSPARENT,
                    frosted_palette::HOVER_OVERLAY,
                    frosted_palette::PRESS_OVERLAY,
                    frosted_palette::TEXT_PRIMARY,
                    Color::TRANSPARENT,
                ),
                ButtonVariant::Danger => (
                    frosted_palette::ERROR,
                    Color::from_rgb(
                        frosted_palette::ERROR.r * 0.9,
                        frosted_palette::ERROR.g * 0.9,
                        frosted_palette::ERROR.b * 0.9,
                    ),
                    Color::from_rgb(
                        frosted_palette::ERROR.r * 0.8,
                        frosted_palette::ERROR.g * 0.8,
                        frosted_palette::ERROR.b * 0.8,
                    ),
                    Color::WHITE,
                    Color::TRANSPARENT,
                ),
            }
        }
    }

    fn border_width(self) -> f32 {
        match self {
            ButtonVariant::Secondary => 1.0,
            _ => 0.0,
        }
    }
}

// =============================================================================
// Application
// =============================================================================

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,
    button_ids: Vec<ViewId>,
    focus_index: Option<usize>,
    click_count: Signal<u32>,
    dark_mode: Signal<bool>,
    start_time: Instant,
    mouse_pos: (f32, f32),
    mouse_pressed: bool,
    modifiers: ModifiersState,
    current_cursor: CursorIcon,
    needs_rebuild: bool,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240), // 240Hz physics for smooth animations
            view_tree: None,
            button_ids: Vec::new(),
            focus_index: None,
            click_count: Signal::new(0),
            dark_mode: Signal::new(false),
            start_time: Instant::now(),
            mouse_pos: (0.0, 0.0),
            mouse_pressed: false,
            modifiers: ModifiersState::empty(),
            current_cursor: CursorIcon::Default,
            needs_rebuild: false,
        }
    }

    fn build_ui(&self) -> (View, Vec<ViewId>) {
        let dark_mode = self.dark_mode.get_untracked();
        let click_count = self.click_count.get_untracked();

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

        // Create buttons and capture their IDs
        let btn1 = create_button("Primary", ButtonVariant::Primary, dark_mode);
        let btn2 = create_button("Secondary", ButtonVariant::Secondary, dark_mode);
        let btn3 = create_button("Ghost", ButtonVariant::Ghost, dark_mode);
        let btn4 = create_button("Danger", ButtonVariant::Danger, dark_mode);

        let theme_label = if dark_mode { "Light Mode" } else { "Dark Mode" };
        let btn5 = create_button(theme_label, ButtonVariant::Ghost, dark_mode);

        let button_ids = vec![btn1.id(), btn2.id(), btn3.id(), btn4.id(), btn5.id()];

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
            hstack([btn1, btn2, btn3, btn4]).gap(12.0).build(),
            hstack([btn5]).build(),
            spacer().min(16.0).into(),
            counter,
            spacer().into(),
            instructions,
        ])
        .gap(8.0)
        .padding(32.0)
        .build();

        (view, button_ids)
    }

    fn rebuild_ui(&mut self) {
        let (width, height) = {
            let Some(renderer) = &self.renderer else {
                return;
            };
            renderer.size()
        };

        let (view, button_ids) = self.build_ui();

        let mut tree = match ViewTree::new(view) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("Failed to create ViewTree: {e}");
                return;
            }
        };

        let Some(renderer) = &mut self.renderer else {
            return;
        };

        if let Err(e) = renderer.layout_view_tree(&mut tree, width, height) {
            eprintln!("Layout error: {e}");
            return;
        }

        // Restore focus state
        if let Some(idx) = self.focus_index {
            if idx < button_ids.len() {
                tree.set_focus(Some(button_ids[idx]));
                tree.set_focus_visible(true);
            }
        }

        self.button_ids = button_ids;
        self.view_tree = Some(tree);
        self.needs_rebuild = false;
    }

    fn update_hover(&mut self) {
        let Some(tree) = &mut self.view_tree else {
            return;
        };

        // Find interactive view at mouse position
        let interactive = tree.interactive_view_at(self.mouse_pos.0, self.mouse_pos.1);
        tree.set_hovered(interactive);

        // Update pressed state
        for &id in &self.button_ids {
            let is_pressed = self.mouse_pressed && interactive == Some(id);
            tree.set_pressed(id, is_pressed);
        }

        // Update cursor
        let new_cursor = if interactive.is_some() {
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

    fn cycle_focus(&mut self, forward: bool) {
        let Some(tree) = &mut self.view_tree else {
            return;
        };

        let num_buttons = self.button_ids.len();
        if num_buttons == 0 {
            return;
        }

        let new_index = match self.focus_index {
            Some(current) => {
                if forward {
                    (current + 1) % num_buttons
                } else {
                    (current + num_buttons - 1) % num_buttons
                }
            }
            None => 0,
        };

        self.focus_index = Some(new_index);
        tree.set_focus(Some(self.button_ids[new_index]));
        tree.set_focus_visible(true);
    }

    fn activate_focused(&mut self) {
        let Some(tree) = &mut self.view_tree else {
            return;
        };

        if let Some(idx) = self.focus_index {
            if idx < self.button_ids.len() {
                tree.set_pressed(self.button_ids[idx], true);
            }
        }
    }

    fn release_focused(&mut self) {
        let Some(tree) = &mut self.view_tree else {
            return;
        };

        if let Some(idx) = self.focus_index {
            if idx < self.button_ids.len() {
                tree.set_pressed(self.button_ids[idx], false);
                self.handle_click(idx);
            }
        }
    }

    fn handle_click(&mut self, index: usize) {
        if index == 4 {
            // Theme toggle button
            self.dark_mode.update(|d| *d = !*d);
            self.needs_rebuild = true;
        } else {
            self.click_count.update(|c| *c += 1);
            self.needs_rebuild = true;
        }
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
                        .with_title("Lumina UI Demo")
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

        // Set scale factor
        let scale_factor = window.scale_factor() as f32;
        renderer.set_scale_factor(scale_factor);

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.start_time = Instant::now();

        // Build initial UI
        self.rebuild_ui();

        println!("Lumina UI Demo");
        println!("Controls:");
        println!("  Tab/Shift+Tab: Cycle focus");
        println!("  Space/Enter: Activate button");
        println!("  D: Toggle dark mode");
        println!("  Q/Escape: Quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state.is_pressed();
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape | KeyCode::KeyQ) if pressed => {
                        event_loop.exit();
                    }
                    PhysicalKey::Code(KeyCode::Tab) if pressed => {
                        self.cycle_focus(!self.modifiers.shift_key());
                    }
                    PhysicalKey::Code(KeyCode::ArrowRight | KeyCode::ArrowDown) if pressed => {
                        self.cycle_focus(true);
                    }
                    PhysicalKey::Code(KeyCode::ArrowLeft | KeyCode::ArrowUp) if pressed => {
                        self.cycle_focus(false);
                    }
                    PhysicalKey::Code(KeyCode::Space | KeyCode::Enter) => {
                        if pressed {
                            self.activate_focused();
                        } else {
                            self.release_focused();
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
                    self.update_hover();
                }
            }

            WindowEvent::CursorLeft { .. } => {
                if let Some(tree) = &mut self.view_tree {
                    tree.set_hovered(None);
                }
                if self.current_cursor != CursorIcon::Default {
                    self.current_cursor = CursorIcon::Default;
                    if let Some(window) = &self.window {
                        window.set_cursor(CursorIcon::Default);
                    }
                }
            }

            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left {
                    self.mouse_pressed = state == ElementState::Pressed;
                    self.update_hover();

                    // Click to focus and activate
                    if state == ElementState::Released {
                        if let Some(tree) = &self.view_tree {
                            if let Some(id) =
                                tree.interactive_view_at(self.mouse_pos.0, self.mouse_pos.1)
                            {
                                if let Some(idx) =
                                    self.button_ids.iter().position(|&bid| bid == id)
                                {
                                    self.focus_index = Some(idx);
                                    self.handle_click(idx);
                                }
                            }
                        }
                    }

                    // Set focus on press
                    if state == ElementState::Pressed {
                        if let Some(tree) = &mut self.view_tree {
                            if let Some(id) =
                                tree.interactive_view_at(self.mouse_pos.0, self.mouse_pos.1)
                            {
                                if let Some(idx) =
                                    self.button_ids.iter().position(|&bid| bid == id)
                                {
                                    self.focus_index = Some(idx);
                                    tree.set_focus(Some(id));
                                    tree.set_focus_visible(false); // Mouse focus doesn't show ring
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
                self.rebuild_ui();
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_scale_factor(scale_factor as f32);
                }
            }

            WindowEvent::RedrawRequested => {
                // Rebuild UI if state changed
                if self.needs_rebuild {
                    self.rebuild_ui();
                }

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                // Update timing and run animation ticks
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

                // Render with animated styles
                let result = renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.animated_view_tree(tree).present());

                match result {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => eprintln!("Render error: {e}"),
                    Err(e) => eprintln!("Frame error: {e}"),
                }

                // Request next frame for animations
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
    event_loop.set_control_flow(ControlFlow::Poll); // Continuous rendering for animations

    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}
