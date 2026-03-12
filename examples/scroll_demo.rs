//! Lumina UI ScrollView Demo
//!
//! Demonstrates the scroll view widget with:
//! - General scrollable container (not just lists)
//! - Momentum scrolling with spring physics
//! - Auto-hiding scrollbar with fade animation
//! - Keyboard navigation (arrows, Page Up/Down, Home/End)
//! - Dark/light theme support
//! - **Overscroll modes**: Bounce (rubber-band), Clamp (hard stop), Glow (edge glow)
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the content
//! - **Arrow Up/Down**: Scroll by line
//! - **Page Up/Down**: Scroll by page
//! - **Home/End**: Jump to top/bottom
//! - **O**: Cycle overscroll mode (Bounce → Clamp → Glow)
//! - **D**: Toggle dark mode
//! - **Q**: Quit

use std::sync::Arc;
use std::time::Instant;

use lumina::{Engine, Renderer, Signal, Style, View, ViewTree};
use lumina_ui::layout::{label, spacer, vstack};
use lumina_ui::{
    apply_scroll_offset, apply_scroll_offset_current, frosted_palette, obsidian_palette,
    scroll_view, FrostedTheme, ObsidianTheme, ScrollController, ScrollOverscroll,
};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const VIEWPORT_HEIGHT: f32 = 400.0;
const CONTENT_HEIGHT: f32 = 1500.0;

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,

    // Scroll controller handles physics, scrollbar animation, and rebuild detection
    scroll: ScrollController,

    // Other reactive state
    dark_mode: Signal<bool>,
    overscroll_mode: ScrollOverscroll,

    // Timing
    start_time: Instant,

    // Demo-specific: track rebuilds and dark mode changes
    rebuild_count: u32,
    dark_mode_changed: bool,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,

            #[cfg(feature = "devtools")]
            devtools: None,

            scroll: ScrollController::new(VIEWPORT_HEIGHT, CONTENT_HEIGHT),
            dark_mode: Signal::new(true),
            overscroll_mode: ScrollOverscroll::Bounce,
            start_time: Instant::now(),
            rebuild_count: 0,
            dark_mode_changed: false,
        }
    }

    fn cycle_overscroll(&mut self) {
        self.overscroll_mode = match self.overscroll_mode {
            ScrollOverscroll::Bounce => ScrollOverscroll::Clamp,
            ScrollOverscroll::Clamp => ScrollOverscroll::Glow,
            ScrollOverscroll::Glow => ScrollOverscroll::Bounce,
        };
        self.scroll.set_overscroll_mode(self.overscroll_mode);
    }

    fn overscroll_label(&self) -> &'static str {
        match self.overscroll_mode {
            ScrollOverscroll::Bounce => "Bounce (macOS/iOS rubber-band)",
            ScrollOverscroll::Clamp => "Clamp (hard stop at edges)",
            ScrollOverscroll::Glow => "Glow (Android-style edge glow)",
        }
    }

    fn build_content(&self, dark_mode: bool) -> View {
        let (text_primary, accent) = if dark_mode {
            (obsidian_palette::TEXT_PRIMARY, obsidian_palette::ACCENT)
        } else {
            (frosted_palette::TEXT_PRIMARY, frosted_palette::ACCENT)
        };

        // Create scrollable content - paragraphs of lorem ipsum
        let paragraphs: Vec<View> = (0..15)
            .map(|i| {
                vstack([
                    label(&format!("Section {}", i + 1))
                        .font_size(18.0)
                        .color(accent)
                        .build(),
                    label("Lorem ipsum dolor sit amet, consectetur adipiscing elit. \
                           Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. \
                           Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris \
                           nisi ut aliquip ex ea commodo consequat.")
                        .font_size(14.0)
                        .color(text_primary)
                        .wrap(None)
                        .build(),
                    spacer().min(16.0).into(),
                ])
                .gap(4.0)
                .build()
            })
            .collect();

        vstack(paragraphs).gap(8.0).padding(16.0).build()
    }

    fn build_ui(&mut self) -> View {
        let dark_mode = self.dark_mode.get_untracked();

        let theme: Box<dyn lumina_ui::theme::Theme> = if dark_mode {
            Box::new(ObsidianTheme::new())
        } else {
            Box::new(FrostedTheme::new())
        };
        let colors = theme.colors();
        let text_primary = colors.text;
        let text_secondary = colors.text_secondary;
        let bg_surface = colors.surface;

        // Build content
        let content = self.build_content(dark_mode);

        // Wrap in scroll view using controller
        let scrollable = scroll_view(content)
            .controller(&self.scroll)
            .theme(&*theme)
            .overscroll(self.overscroll_mode)
            .build();

        // Stats display
        let max_scroll = (CONTENT_HEIGHT - VIEWPORT_HEIGHT).max(0.0);
        let offset = self.scroll.offset();
        let velocity = self.scroll.velocity();
        let scroll_percent = if max_scroll > 0.0 {
            (offset / max_scroll * 100.0).round()
        } else {
            0.0
        };

        let title = label("ScrollView Demo")
            .font_size(24.0)
            .color(text_primary)
            .build();

        let stats = label(&format!(
            "Scroll: {:5.0}px / {:5.0}px ({:3.0}%) | Velocity: {:6.1}",
            offset.max(0.0), max_scroll, scroll_percent, velocity
        ))
        .font_size(13.0)
        .color(text_secondary)
        .build();

        let overscroll_info = label(&format!("Overscroll: {}", self.overscroll_label()))
            .font_size(13.0)
            .color(text_secondary)
            .build();

        let rebuild_info = label(&format!("Rebuilds: {}", self.rebuild_count))
            .font_size(13.0)
            .color(text_secondary)
            .build();

        let instructions = vstack([
            label("Mouse wheel: Scroll | Arrows: Line scroll | Page Up/Down: Page scroll")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
            label("Home/End: Jump to top/bottom | O: Cycle overscroll | D: Dark mode | Q: Quit")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
        ])
        .gap(2.0)
        .build();

        let scroll_container = View::new()
            .style(
                Style::new()
                    .width_percent(100.0)
                    .background(bg_surface)
                    .corner_radius(8.0)
                    .padding(1.0),
            )
            .child(scrollable);

        let content = vstack([
            title,
            stats,
            overscroll_info,
            rebuild_info,
            spacer().min(8.0).into(),
            scroll_container,
            spacer().min(8.0).into(),
            instructions,
        ])
        .gap(8.0)
        .padding(32.0)
        .build();

        View::new()
            .style(Style::new().width_percent(100.0))
            .child(content)
    }

    fn rebuild_ui(&mut self) {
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

        // Re-apply scroll offset to the ViewTree
        let offset = self.scroll.offset();
        apply_scroll_offset(tree, offset, CONTENT_HEIGHT, VIEWPORT_HEIGHT);

        self.rebuild_count += 1;
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let (renderer, window) = pollster::block_on(Renderer::create_window(
            Window::default_attributes()
                .with_title("Lumina UI - ScrollView Demo")
                .with_inner_size(LogicalSize::new(600, 600))
                .with_min_inner_size(LogicalSize::new(400, 400)),
            event_loop,
        ))
        .expect("Failed to create renderer");

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.start_time = Instant::now();

        #[cfg(feature = "devtools")]
        {
            let mut dt = lumina_devtools::DevToolsServer::new(9229);
            match dt.start_with_tracing() {
                Ok(()) => self.devtools = Some(dt),
                Err(e) => eprintln!("Failed to start devtools server: {e}"),
            }
        }

        self.rebuild_ui();

        println!("ScrollView Demo - Press O to cycle overscroll mode, D for dark mode, Q to quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            renderer.dispatch_event(tree, &event);
        }

        // App-level event handling
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match event.physical_key {
                        PhysicalKey::Code(KeyCode::KeyQ) => event_loop.exit(),
                        PhysicalKey::Code(KeyCode::KeyD) => {
                            self.dark_mode.update(|d| *d = !*d);
                            self.dark_mode_changed = true;
                        }
                        PhysicalKey::Code(KeyCode::KeyO) => {
                            self.cycle_overscroll();
                            self.dark_mode_changed = true; // triggers rebuild
                        }
                        _ => {}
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
                        let offset = self.scroll.offset();
                        apply_scroll_offset_current(tree, offset, CONTENT_HEIGHT, VIEWPORT_HEIGHT);
                    }
                }

                // Rebuild if scroll state changed or dark mode toggled
                if self.scroll.needs_rebuild() || self.dark_mode_changed {
                    self.dark_mode_changed = false;
                    self.rebuild_ui();
                }

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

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

                let alpha = self.engine.interpolation_alpha();
                let time = self.start_time.elapsed().as_secs_f32();
                let (w, h) = renderer.size();
                let _ = renderer.layout_view_tree(tree, w as f32, h as f32);
                let _ = renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.animated_clipped_view_tree(tree, alpha).present());

                #[cfg(feature = "devtools")]
                if let (Some(dt), Some(tree)) = (&self.devtools, &self.view_tree) {
                    dt.tick(tree, self.renderer.as_mut());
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
    #[cfg(not(feature = "devtools"))]
    env_logger::init();
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}
