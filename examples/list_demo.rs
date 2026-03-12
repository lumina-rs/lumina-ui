//! Lumina UI Virtualized List Demo
//!
//! Demonstrates the virtualized list widget with:
//! - 10,000 items with efficient virtualization (only visible items rendered)
//! - Multi-selection (click, Cmd+click, Shift+click)
//! - Momentum scrolling with spring physics
//! - Keyboard navigation (arrows, Page Up/Down, Home/End)
//! - Dark/light theme support
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the list
//! - **Click**: Select item (clears other selections)
//! - **Cmd/Ctrl+Click**: Toggle item in selection
//! - **Shift+Click**: Range selection from anchor
//! - **Arrow Up/Down**: Move selection
//! - **Page Up/Down**: Move selection by page
//! - **Home/End**: Jump to first/last item
//! - **Cmd+A**: Select all
//! - **Escape**: Clear selection
//! - **D**: Toggle dark mode
//! - **Q**: Quit

use std::sync::Arc;
use std::time::Instant;

use lumina::{Color, Engine, Renderer, Signal, Style, View, ViewTree};
use lumina_ui::layout::{label, spacer, vstack};
use lumina_ui::{
    frosted_palette, list_view, obsidian_palette, FrostedTheme, ListItem, ObsidianTheme,
    ScrollController, SelectionState,
};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const ITEM_COUNT: usize = 10_000;
const ITEM_HEIGHT: f32 = 44.0;
const LIST_HEIGHT: f32 = 400.0;

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,

    // List data
    items: Vec<ListItem<String>>,

    // Reactive state
    selection: Signal<SelectionState>,
    scroll: ScrollController,
    dark_mode: Signal<bool>,

    // Timing
    start_time: Instant,

    // State tracking for rebuild detection
    last_selection_count: usize,
    dark_mode_changed: bool,
    animated_scroll: bool,
}

impl App {
    fn new() -> Self {
        let items: Vec<ListItem<String>> = (0..ITEM_COUNT)
            .map(|i| ListItem::new(i as u64, format!("Item {} - Lorem ipsum dolor sit amet", i)))
            .collect();

        let content_height = items.len() as f32 * ITEM_HEIGHT;

        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,

            #[cfg(feature = "devtools")]
            devtools: None,

            items,
            selection: Signal::new(SelectionState::new()),
            scroll: ScrollController::new(LIST_HEIGHT, content_height),
            dark_mode: Signal::new(true),
            start_time: Instant::now(),
            last_selection_count: 0,
            dark_mode_changed: false,
            animated_scroll: true,
        }
    }

    fn build_ui(&mut self) -> View {
        let dark_mode = self.dark_mode.get_untracked();
        let selection_state = self.selection.get_untracked();
        let scroll_offset = self.scroll.offset();

        let theme: Box<dyn lumina_ui::theme::Theme> = if dark_mode {
            Box::new(ObsidianTheme::new())
        } else {
            Box::new(FrostedTheme::new())
        };
        let colors = theme.colors();
        let text_primary = colors.text;
        let text_secondary = colors.text_secondary;
        let bg_surface = colors.surface;

        // Build list view - widget handles all interaction internally
        let selected_color = if dark_mode {
            Color::WHITE
        } else {
            colors.primary
        };
        let unselected_color = text_primary;
        let list = list_view(&self.items, move |data, selected| {
            let text_color = if selected {
                selected_color
            } else {
                unselected_color
            };
            label(data).font_size(14.0).color(text_color).build()
        })
        .selection(self.selection.clone())
        .controller(&self.scroll)
        .theme(&*theme)
        .item_height(ITEM_HEIGHT)
        .build();

        // Stats
        let visible_start = (scroll_offset / ITEM_HEIGHT).floor() as usize;
        let visible_end = ((scroll_offset + LIST_HEIGHT) / ITEM_HEIGHT).ceil() as usize;
        let visible_count = visible_end.saturating_sub(visible_start).min(ITEM_COUNT);

        let title = label("Virtualized List Demo")
            .font_size(24.0)
            .color(text_primary)
            .build();

        let stats = label(&format!(
            "Items: {:5} | Selected: {:4} | Visible: {:2} | Scroll: {:6.0}px",
            ITEM_COUNT,
            selection_state.selected.len(),
            visible_count,
            scroll_offset
        ))
        .font_size(13.0)
        .color(text_secondary)
        .build();

        let instructions = vstack([
            label("Click: Select | Cmd+Click: Toggle | Shift+Click: Range")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
            label("Arrows: Navigate | Page Up/Down: Page | Home/End: Jump")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
            label("D: Dark mode | Cmd+A: Select all | Escape: Clear")
                .font_size(12.0)
                .color(text_secondary)
                .build(),
            label(&format!(
                "T: Top | B: Bottom | G: Item 5000 | S: Toggle animation [{}]",
                if self.animated_scroll { "smooth" } else { "instant" }
            ))
            .font_size(12.0)
            .color(text_secondary)
            .build(),
        ])
        .gap(2.0)
        .build();

        let list_container = View::new()
            .style(
                Style::new()
                    .background(bg_surface)
                    .corner_radius(8.0)
                    .padding(1.0),
            )
            .child(list);

        let content = vstack([
            title,
            stats,
            spacer().min(8.0).into(),
            list_container,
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
        let _tree = if let Some(ref mut existing_tree) = self.view_tree {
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

        // Update tracking
        let selection = self.selection.get_untracked();
        self.last_selection_count = selection.selected.len();
    }

    fn check_state_changes(&mut self) -> bool {
        let selection = self.selection.get_untracked();
        selection.selected.len() != self.last_selection_count
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let (renderer, window) = pollster::block_on(Renderer::create_window(
            Window::default_attributes()
                .with_title("Lumina UI - Virtualized List Demo")
                .with_inner_size(LogicalSize::new(600, 700))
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

        println!("Virtualized List Demo - {} items", ITEM_COUNT);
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
                        PhysicalKey::Code(KeyCode::KeyS) if !event.repeat => {
                            self.animated_scroll = !self.animated_scroll;
                            println!(
                                "Scroll animation: {}",
                                if self.animated_scroll { "smooth" } else { "instant" }
                            );
                            self.rebuild_ui();
                        }
                        PhysicalKey::Code(KeyCode::KeyT) => {
                            if self.animated_scroll {
                                self.scroll.scroll_to_item_animated(0, ITEM_HEIGHT);
                            } else {
                                self.scroll.scroll_to_item(0, ITEM_HEIGHT);
                            }
                        }
                        PhysicalKey::Code(KeyCode::KeyB) => {
                            if self.animated_scroll {
                                self.scroll
                                    .scroll_to_item_animated(ITEM_COUNT - 1, ITEM_HEIGHT);
                            } else {
                                self.scroll.scroll_to_item(ITEM_COUNT - 1, ITEM_HEIGHT);
                            }
                        }
                        PhysicalKey::Code(KeyCode::KeyG) => {
                            if self.animated_scroll {
                                self.scroll.scroll_to_item_animated(5000, ITEM_HEIGHT);
                            } else {
                                self.scroll.scroll_to_item(5000, ITEM_HEIGHT);
                            }
                        }
                        _ => {}
                    }
                }
            }

            WindowEvent::Resized(_) => self.rebuild_ui(),

            WindowEvent::RedrawRequested => {
                // Fixed timestep physics with interpolation
                self.engine.update_timing();

                // Run physics at fixed 240Hz intervals
                let dt = 1.0 / 240.0;
                while self.engine.consume_tick() {
                    self.scroll.tick(dt);
                }

                // Rebuild if scroll state changed, selection changed, or dark mode toggled
                let selection_changed = self.check_state_changes();
                if self.scroll.needs_rebuild() || selection_changed || self.dark_mode_changed {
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
