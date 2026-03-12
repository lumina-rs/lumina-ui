//! Self-contained Menu System Demo
//!
//! Isolated menu bar for debugging hover, submenu, and keyboard navigation.
//!
//! ```bash
//! cargo run --example menu_demo --features overlays
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use lumina::{Effect, Engine, Renderer, Signal, Style, View, ViewTree};
use lumina_ui::layout::{label, vstack};
use lumina_ui::overlay::StandardResolver;
use lumina_ui::prelude::*;
use lumina_ui::{FrostedTheme, ObsidianTheme, frosted_palette, obsidian_palette};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,

    dark_mode: Signal<bool>,
    needs_rebuild: Rc<RefCell<bool>>,
    #[allow(dead_code)]
    rebuild_effect: Option<Effect>,
    start_time: Instant,
}

impl App {
    fn new() -> Self {
        let dark_mode = Signal::new(false);
        let needs_rebuild = Rc::new(RefCell::new(false));

        let rebuild_effect = Effect::new({
            let dark_mode = dark_mode.clone();
            let needs_rebuild = needs_rebuild.clone();
            move || {
                let _ = dark_mode.get();
                *needs_rebuild.borrow_mut() = true;
            }
        });

        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,

            #[cfg(feature = "devtools")]
            devtools: None,

            dark_mode,
            needs_rebuild,
            rebuild_effect: Some(rebuild_effect),
            start_time: Instant::now(),
        }
    }

    fn build_ui(&self) -> View {
        let dark_mode = self.dark_mode.get();
        let theme: Box<dyn lumina_ui::theme::Theme> = if dark_mode {
            Box::new(ObsidianTheme::new())
        } else {
            Box::new(FrostedTheme::new())
        };
        let colors = theme.colors();

        let bar = menu_bar(vec![
            menu_bar_item(
                "File",
                vec![
                    menu_item("New").shortcut("⌘N").into(),
                    menu_item("Open…").shortcut("⌘O").into(),
                    menu_item("Open Recent")
                        .submenu(vec![
                            menu_item("project.rs").into(),
                            menu_item("main.rs").shortcut("⌘Z").into(),
                            menu_item("lib.rs").shortcut("⇧⌘Z").into(),
                        ])
                        .into(),
                    menu_separator(),
                    menu_item("Save").shortcut("⌘S").into(),
                    menu_item("Save As…").shortcut("⇧⌘S").into(),
                ],
            ),
            menu_bar_item(
                "Edit",
                vec![
                    menu_item("Undo").shortcut("⌘Z").into(),
                    menu_item("Redo").shortcut("⇧⌘Z").disabled(true).into(),
                    menu_separator(),
                    menu_item("Cut").shortcut("⌘X").into(),
                    menu_item("Copy").shortcut("⌘C").into(),
                    menu_item("Paste").shortcut("⌘V").into(),
                ],
            ),
            menu_bar_item(
                "View",
                vec![
                    menu_item("Sidebar").checked(true).into(),
                    menu_item("Toolbar").checked(true).into(),
                    menu_item("Status Bar").checked(false).into(),
                    menu_separator(),
                    menu_item("Zoom In").shortcut("⌘+").into(),
                    menu_item("Zoom Out").shortcut("⌘-").into(),
                ],
            ),
            menu_bar_item(
                "Help",
                vec![
                    menu_item("Documentation").into(),
                    menu_item("Release Notes").into(),
                    menu_separator(),
                    menu_item("About").into(),
                ],
            ),
        ])
        .theme(&*theme)
        .build();

        let mode_label = if dark_mode { "Dark Mode" } else { "Light Mode" };

        vstack([
            label("Menu Demo")
                .font_size(20.0)
                .color(colors.text)
                .build(),
            label(mode_label)
                .font_size(12.0)
                .color(colors.text_secondary)
                .build(),
            bar,
            View::new().style(Style::new().flex_grow(1.0)),
            label("D: toggle theme  |  Q: quit")
                .font_size(11.0)
                .color(colors.text_secondary)
                .build(),
        ])
        .gap(8.0)
        .padding(24.0)
        .build()
    }

    fn rebuild_ui(&mut self) {
        let view = self.build_ui();

        let tree = if let Some(mut existing) = self.view_tree.take() {
            match existing.set_root(view) {
                Ok(()) => existing,
                Err(_) => {
                    let view = self.build_ui();
                    let mut tree = ViewTree::new(view).expect("ViewTree::new");
                    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
                    tree
                }
            }
        } else {
            let mut tree = ViewTree::new(view).expect("ViewTree::new");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            tree
        };

        self.view_tree = Some(tree);
        *self.needs_rebuild.borrow_mut() = false;
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let (renderer, window) = pollster::block_on(Renderer::create_window(
            Window::default_attributes()
                .with_title("Menu Demo")
                .with_inner_size(LogicalSize::new(700, 500))
                .with_min_inner_size(LogicalSize::new(400, 200)),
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
                        PhysicalKey::Code(KeyCode::KeyQ) => event_loop.exit(),
                        PhysicalKey::Code(KeyCode::KeyD) => {
                            self.dark_mode.set(!self.dark_mode.get());
                        }
                        _ => {}
                    }
                }
            }

            WindowEvent::Resized(_) => {
                *self.needs_rebuild.borrow_mut() = true;
            }

            WindowEvent::RedrawRequested => {
                if *self.needs_rebuild.borrow() {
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

                let bg = if self.dark_mode.get() {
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

                let result = renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.animated_view_tree(tree).present());

                match result {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => eprintln!("Render error: {e}"),
                    Err(e) => eprintln!("Frame error: {e}"),
                }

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
