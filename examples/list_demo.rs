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
    frosted_palette, list_view, obsidian_palette, ListItem, ScrollState, SelectionState,
    DEFAULT_FRICTION,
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

    // List data
    items: Vec<ListItem<String>>,

    // Reactive state - widget binds to these Signals
    selection: Signal<SelectionState>,
    scroll: Signal<ScrollState>,
    dark_mode: Signal<bool>,

    // Timing
    start_time: Instant,
    needs_rebuild: bool,

    // State tracking for rebuild detection
    last_selection_count: usize,
    last_scroll_offset: f32,
}

impl App {
    fn new() -> Self {
        let items: Vec<ListItem<String>> = (0..ITEM_COUNT)
            .map(|i| ListItem::new(i as u64, format!("Item {} - Lorem ipsum dolor sit amet", i)))
            .collect();

        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            items,
            selection: Signal::new(SelectionState::new()),
            scroll: Signal::new(ScrollState::new()),
            dark_mode: Signal::new(true),
            start_time: Instant::now(),
            needs_rebuild: false,
            last_selection_count: 0,
            last_scroll_offset: 0.0,
        }
    }

    fn build_ui(&mut self) -> View {
        let dark_mode = self.dark_mode.get_untracked();
        let selection_state = self.selection.get_untracked();
        let scroll_state = self.scroll.get_untracked();

        let (text_primary, text_secondary, bg_surface) = if dark_mode {
            (
                obsidian_palette::TEXT_PRIMARY,
                obsidian_palette::TEXT_SECONDARY,
                obsidian_palette::SURFACE,
            )
        } else {
            (
                frosted_palette::TEXT_PRIMARY,
                frosted_palette::TEXT_SECONDARY,
                frosted_palette::SURFACE,
            )
        };

        // Build list view - widget handles all interaction internally
        let list = if dark_mode {
            list_view(&self.items, |data, selected| {
                let text_color = if selected {
                    Color::WHITE
                } else {
                    obsidian_palette::TEXT_PRIMARY
                };
                label(data).font_size(14.0).color(text_color).build()
            })
            .selection(self.selection.clone())
            .scroll(self.scroll.clone())
            .dark()
            .item_height(ITEM_HEIGHT)
            .viewport_height(LIST_HEIGHT)
            .build()
        } else {
            list_view(&self.items, |data, selected| {
                let text_color = if selected {
                    frosted_palette::ACCENT
                } else {
                    frosted_palette::TEXT_PRIMARY
                };
                label(data).font_size(14.0).color(text_color).build()
            })
            .selection(self.selection.clone())
            .scroll(self.scroll.clone())
            .light()
            .item_height(ITEM_HEIGHT)
            .viewport_height(LIST_HEIGHT)
            .build()
        };

        // Stats
        let visible_start = (scroll_state.offset() / ITEM_HEIGHT).floor() as usize;
        let visible_end = ((scroll_state.offset() + LIST_HEIGHT) / ITEM_HEIGHT).ceil() as usize;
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
            scroll_state.offset()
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

        self.needs_rebuild = false;

        // Update tracking
        let selection = self.selection.get_untracked();
        let scroll = self.scroll.get_untracked();
        self.last_selection_count = selection.selected.len();
        self.last_scroll_offset = scroll.offset();
    }

    fn tick_scroll(&mut self) {
        let content_height = self.items.len() as f32 * ITEM_HEIGHT;
        let dt = 1.0 / 240.0;

        let mut scroll = self.scroll.get_untracked();
        scroll.tick(dt, content_height, LIST_HEIGHT, DEFAULT_FRICTION);

        if scroll.velocity().abs() > 0.01 || scroll.offset() != self.last_scroll_offset {
            self.scroll.set(scroll);
        }
    }

    fn check_state_changes(&mut self) {
        let selection = self.selection.get_untracked();
        let scroll = self.scroll.get_untracked();

        if selection.selected.len() != self.last_selection_count
            || (scroll.offset() - self.last_scroll_offset).abs() > 0.5
        {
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
                        .with_title("Lumina UI - Virtualized List Demo")
                        .with_inner_size(LogicalSize::new(600, 700))
                        .with_min_inner_size(LogicalSize::new(400, 400)),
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

        println!("Virtualized List Demo - {} items", ITEM_COUNT);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Renderer handles resize, scale factor, cursor position
        if let Some(renderer) = &mut self.renderer {
            renderer.handle_window_event(&event);
        }

        // ViewTree handles input dispatch
        if let Some(tree) = &mut self.view_tree {
            if let Some(output) = tree.handle_window_event(&event) {
                if let Some(window) = &self.window {
                    if let Some(cursor) = output.cursor {
                        window.set_cursor(cursor.to_winit());
                    }
                }
            }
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
                            self.needs_rebuild = true;
                        }
                        _ => {}
                    }
                }
            }

            WindowEvent::Resized(_) => self.rebuild_ui(),

            WindowEvent::RedrawRequested => {
                self.engine.update_timing();
                while self.engine.consume_tick() {
                    self.tick_scroll();
                }

                self.check_state_changes();
                if self.needs_rebuild {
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
