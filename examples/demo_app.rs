//! Lumina UI Demo Application
//!
//! Demonstrates the View-based widget architecture with:
//! - Button widget rendering with integrated text
//! - Layout helpers (vstack, hstack, spacer, label)
//! - Reactive state via Signals
//! - Hover and focus tracking
//! - Keyboard navigation
//! - Text-aware layout via compute_layout_with_text()
//!
//! # Running
//!
//! ```bash
//! cargo run --example demo_app
//! ```

use std::sync::Arc;
use std::time::Instant;

use lumina::{GlyphAtlas, PositionedText, Renderer, Rect, Signal, TextRenderer, View, ViewId, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::widgets::{button, ButtonVariant};
use lumina_ui::frosted_palette as palette;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

// =============================================================================
// Application State
// =============================================================================

/// Reactive state for the demo application.
struct DemoState {
    /// Currently hovered button index (None if no button hovered)
    hovered_button: Signal<Option<usize>>,
    /// Currently focused button index for keyboard navigation
    focused_button: Signal<Option<usize>>,
    /// Whether keyboard navigation is active (shows focus rings)
    keyboard_nav_active: Signal<bool>,
    /// Click counter for demo
    click_count: Signal<u32>,
    /// Current mouse position in logical pixels
    mouse_position: (f32, f32),
}

impl DemoState {
    fn new() -> Self {
        Self {
            hovered_button: Signal::new(None),
            focused_button: Signal::new(Some(0)), // Start with first button focused
            keyboard_nav_active: Signal::new(false),
            click_count: Signal::new(0),
            mouse_position: (0.0, 0.0),
        }
    }
}

/// Frame timing metrics.
struct FrameMetrics {
    frame_times: Vec<f32>,
    last_frame: Instant,
    fps: f32,
    frame_time_ms: f32,
}

impl FrameMetrics {
    fn new() -> Self {
        Self {
            frame_times: Vec::with_capacity(60),
            last_frame: Instant::now(),
            fps: 0.0,
            frame_time_ms: 0.0,
        }
    }

    fn update(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;

        self.frame_times.push(dt);
        if self.frame_times.len() > 60 {
            self.frame_times.remove(0);
        }

        if !self.frame_times.is_empty() {
            let avg_dt: f32 = self.frame_times.iter().sum::<f32>() / self.frame_times.len() as f32;
            self.fps = 1.0 / avg_dt;
            self.frame_time_ms = avg_dt * 1000.0;
        }
    }
}

// =============================================================================
// Layout Data
// =============================================================================

/// Tracks ViewIds for interactive elements (hit testing).
#[derive(Clone, Default)]
struct LayoutIds {
    /// ViewIds for each button (for hit testing)
    buttons: Vec<ViewId>,
}

/// Computed layout bounds for hit testing.
#[derive(Clone, Default)]
struct LayoutBounds {
    /// Button rects [x, y, width, height] in logical pixels
    buttons: Vec<Rect>,
}

// =============================================================================
// Application
// =============================================================================

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    text_renderer: Option<TextRenderer>,
    glyph_atlas: Option<GlyphAtlas>,
    state: DemoState,
    metrics: FrameMetrics,
    scale_factor: f32,
    size: PhysicalSize<u32>,
    start_time: Instant,
    /// Cached layout bounds for hit testing and text positioning
    layout_bounds: LayoutBounds,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            text_renderer: None,
            glyph_atlas: None,
            state: DemoState::new(),
            metrics: FrameMetrics::new(),
            scale_factor: 1.0,
            size: PhysicalSize::new(800, 600),
            start_time: Instant::now(),
            layout_bounds: LayoutBounds::default(),
        }
    }

    /// Builds the UI as a View tree and collects ViewIds for layout tracking.
    fn build_ui(&self) -> (View, LayoutIds) {
        let mut layout_ids = LayoutIds::default();

        let hovered = self.state.hovered_button.get_untracked();
        let focused = self.state.focused_button.get_untracked();
        let keyboard_nav = self.state.keyboard_nav_active.get_untracked();
        let click_count = self.state.click_count.get_untracked();

        // Build button configurations
        let buttons_config = [
            ("Primary", ButtonVariant::Primary, 0),
            ("Secondary", ButtonVariant::Secondary, 1),
            ("Ghost", ButtonVariant::Ghost, 2),
            ("Danger", ButtonVariant::Danger, 3),
        ];

        // Create button views and track their IDs
        // Button text is now embedded via View.text() - no manual positioning needed
        let button_views: Vec<View> = buttons_config
            .iter()
            .map(|(btn_label, variant, idx)| {
                let is_hovered = hovered == Some(*idx);
                let is_focused = keyboard_nav && focused == Some(*idx);

                let btn_view = button(*btn_label)
                    .variant(*variant)
                    .hovered(is_hovered)
                    .focused(is_focused)
                    .build();

                layout_ids.buttons.push(btn_view.id());
                btn_view
            })
            .collect();

        // Create title using label() - text content embedded in View
        let title = label("Lumina UI Demo")
            .font_size(24.0)
            .color(palette::TEXT_PRIMARY)
            .build();

        // Create click counter using label()
        let counter_text = format!("Clicks: {}", click_count);
        let counter = label(&counter_text)
            .font_size(16.0)
            .color(palette::TEXT_PRIMARY)
            .build();

        // Create instructions using vstack of labels
        let instructions = vstack([
            label("Tab / Arrow keys: Navigate buttons")
                .font_size(13.0)
                .color(palette::TEXT_SECONDARY)
                .build(),
            label("Enter / Space: Click focused button")
                .font_size(13.0)
                .color(palette::TEXT_SECONDARY)
                .build(),
            label("Mouse: Hover and click")
                .font_size(13.0)
                .color(palette::TEXT_SECONDARY)
                .build(),
        ])
        .gap(4.0)
        .build();

        // Build the main layout
        let view = vstack([
            title,
            hstack(button_views).gap(12.0).build(),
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

    /// Performs hit testing to find which button (if any) is under the cursor.
    fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        for (i, rect) in self.layout_bounds.buttons.iter().enumerate() {
            if x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height {
                return Some(i);
            }
        }
        None
    }

    /// Handles keyboard navigation.
    fn handle_key(&mut self, key: &Key, state: ElementState) {
        if state != ElementState::Pressed {
            return;
        }

        // Activate keyboard navigation on any key press
        self.state.keyboard_nav_active.set(true);

        let num_buttons = 4;
        let current = self.state.focused_button.get_untracked().unwrap_or(0);

        match key {
            Key::Named(NamedKey::Tab) => {
                let next = (current + 1) % num_buttons;
                self.state.focused_button.set(Some(next));
            }
            Key::Named(NamedKey::ArrowRight) | Key::Named(NamedKey::ArrowDown) => {
                let next = (current + 1) % num_buttons;
                self.state.focused_button.set(Some(next));
            }
            Key::Named(NamedKey::ArrowLeft) | Key::Named(NamedKey::ArrowUp) => {
                let next = if current == 0 { num_buttons - 1 } else { current - 1 };
                self.state.focused_button.set(Some(next));
            }
            Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Space) => {
                self.state.click_count.update(|c| *c += 1);
                println!("Button {} clicked! Total clicks: {}", current, self.state.click_count.get_untracked());
            }
            _ => {}
        }

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Renders the frame.
    fn render(&mut self) {
        self.metrics.update();

        // Build UI and get layout IDs
        let (view, layout_ids) = self.build_ui();

        // Get references to all required resources
        let Some(renderer) = &mut self.renderer else { return };
        let Some(text_renderer) = &mut self.text_renderer else { return };
        let Some(glyph_atlas) = &mut self.glyph_atlas else { return };

        // Compute layout with text measurement (all coordinates in logical pixels)
        let (width, height) = renderer.size();
        let logical_width = width as f32 / self.scale_factor;
        let logical_height = height as f32 / self.scale_factor;

        let mut tree = ViewTree::new(view);

        // Use text-aware layout - TextRenderer implements TextMeasurer
        if tree.compute_layout_with_text(logical_width, logical_height, text_renderer).is_err() {
            return;
        }

        // Generate both quads and positioned text from layout
        let (quads, positioned_text) = tree.generate_render_data();

        // Extract computed bounds from ViewTree for hit testing
        let mut layout_bounds = LayoutBounds::default();
        for button_id in &layout_ids.buttons {
            if let Some(rect) = tree.get_bounds(*button_id) {
                layout_bounds.buttons.push(rect);
            }
        }

        // Store bounds for hit testing
        self.layout_bounds = layout_bounds.clone();

        // Convert PositionedText to TextInstances for rendering
        let text_instances = render_positioned_text(
            &positioned_text,
            text_renderer,
            glyph_atlas,
            renderer.queue(),
        );

        // Clear color (light background)
        let clear_color = wgpu::Color {
            r: palette::BACKGROUND.r as f64,
            g: palette::BACKGROUND.g as f64,
            b: palette::BACKGROUND.b as f64,
            a: 1.0,
        };

        // Get time for animations
        let time = self.start_time.elapsed().as_secs_f32();

        // Render using frame() API - HiDPI scaling handled automatically
        let atlas_view = glyph_atlas.texture_view();
        if let Ok(frame) = renderer.frame(clear_color, time) {
            let _ = frame
                .quads(&quads)
                .text(&text_instances, atlas_view)
                .present();
        }

        // Print metrics occasionally
        if self.metrics.frame_times.len() == 60 && (time * 60.0) as u32 % 60 == 0 {
            println!(
                "FPS: {:.0} | Frame: {:.2}ms | Text items: {} | Window: {}x{}",
                self.metrics.fps,
                self.metrics.frame_time_ms,
                positioned_text.len(),
                logical_width as u32,
                logical_height as u32,
            );

            // Debug: Print button bounds on first log
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                for (i, r) in layout_bounds.buttons.iter().enumerate() {
                    println!("  Button {}: ({:.0}, {:.0}) {}x{}", i, r.x, r.y, r.width as u32, r.height as u32);
                }
            });
        }
    }
}

/// Converts PositionedText from ViewTree into TextInstances for GPU rendering.
fn render_positioned_text(
    positioned_text: &[PositionedText],
    text_renderer: &mut TextRenderer,
    glyph_atlas: &mut GlyphAtlas,
    queue: &wgpu::Queue,
) -> Vec<lumina::TextInstance> {
    let mut instances = Vec::new();

    for pt in positioned_text {
        let buffer = text_renderer.create_buffer(
            &pt.text,
            pt.font_size,
            pt.line_height,
        );

        instances.extend(text_renderer.prepare_buffer(
            &buffer,
            glyph_atlas,
            queue,
            [pt.x, pt.y],
            pt.color, // Already [f32; 4]
        ));
    }

    instances
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window_attrs = Window::default_attributes()
            .with_title("Lumina UI Demo - Press Tab for keyboard nav, click buttons")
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

        // Set scale factor for automatic HiDPI handling
        renderer.set_scale_factor(self.scale_factor);

        // Initialize text rendering
        let mut text_renderer = TextRenderer::new();
        text_renderer.set_scale_factor(self.scale_factor);
        let glyph_atlas = GlyphAtlas::new(renderer.device(), GlyphAtlas::DEFAULT_SIZE);

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.text_renderer = Some(text_renderer);
        self.glyph_atlas = Some(glyph_atlas);

        println!("Lumina UI Demo started!");
        println!("- Hover over buttons to see hover state");
        println!("- Press Tab or arrow keys for keyboard navigation");
        println!("- Press Enter/Space to click focused button");
        println!("- Click buttons with mouse");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }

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
                if let Some(text_renderer) = &mut self.text_renderer {
                    text_renderer.set_scale_factor(self.scale_factor);
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                let x = position.x as f32 / self.scale_factor;
                let y = position.y as f32 / self.scale_factor;
                self.state.mouse_position = (x, y);

                let hovered = self.hit_test(x, y);
                let current = self.state.hovered_button.get_untracked();
                if hovered != current {
                    self.state.hovered_button.set(hovered);
                    self.state.keyboard_nav_active.set(false);
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }

            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left && state == ElementState::Pressed {
                    let (x, y) = self.state.mouse_position;
                    if let Some(idx) = self.hit_test(x, y) {
                        self.state.click_count.update(|c| *c += 1);
                        println!("Button {} clicked! Total clicks: {}", idx, self.state.click_count.get_untracked());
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
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

// =============================================================================
// Main
// =============================================================================

fn main() {
    env_logger::init();

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}
