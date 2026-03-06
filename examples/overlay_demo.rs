//! High-Level Overlay Components Demo
//!
//! Demonstrates the new declarative overlay API with:
//! - Modal with trigger button and content builder
//! - Tooltips on hover
//! - Dropdowns for menus
//!
//! **Key Feature:** Zero overlay-specific code in the event loop!
//! Just call `tree.set_overlay_resolver()` once at startup.
//!
//! # Running
//!
//! ```bash
//! cargo run --example overlay_demo --features overlays
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use lumina::{Color, Effect, Engine, Renderer, Signal, Style, View, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::overlay::{Modal, StandardResolver, Tooltip};
use lumina_ui::widgets::{ButtonVariant, button};
use lumina_ui::{Alignment, ModalBackdrop, frosted_palette, obsidian_palette};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

// =============================================================================
// Application State
// =============================================================================

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,

    // UI State - all reactive via Signals
    dark_mode: Signal<bool>,
    show_modal: Signal<bool>,

    // Rebuild flag shared with Effect
    needs_rebuild: Rc<RefCell<bool>>,
    #[allow(dead_code)]
    rebuild_effect: Option<Effect>,

    start_time: Instant,
}

impl App {
    fn new() -> Self {
        let dark_mode = Signal::new(true);
        let show_modal = Signal::new(false);
        let needs_rebuild = Rc::new(RefCell::new(false));

        // Effect automatically tracks signal.get() calls and re-runs when they change
        let rebuild_effect = Effect::new({
            let dark_mode = dark_mode.clone();
            let show_modal = show_modal.clone();
            let needs_rebuild = needs_rebuild.clone();
            move || {
                // Read signals to establish tracking
                let _ = dark_mode.get();
                let _ = show_modal.get();
                // Mark for rebuild
                *needs_rebuild.borrow_mut() = true;
            }
        });

        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            dark_mode,
            show_modal,
            needs_rebuild,
            rebuild_effect: Some(rebuild_effect),
            start_time: Instant::now(),
        }
    }

    fn text_primary(&self) -> Color {
        if self.dark_mode.get() {
            obsidian_palette::TEXT_PRIMARY
        } else {
            frosted_palette::TEXT_PRIMARY
        }
    }

    fn text_secondary(&self) -> Color {
        if self.dark_mode.get() {
            obsidian_palette::TEXT_SECONDARY
        } else {
            frosted_palette::TEXT_SECONDARY
        }
    }

    fn card_bg(&self) -> Color {
        if self.dark_mode.get() {
            obsidian_palette::SURFACE
        } else {
            frosted_palette::SURFACE
        }
    }

    /// Builds the main UI using high-level overlay components
    fn build_ui(&self) -> View {
        let dark_mode = self.dark_mode.get();

        // Modal component - wraps trigger button
        // IMPORTANT: Use explicit key so the modal is tracked across rebuilds
        let modal = Modal::new(&self.show_modal)
            .key("settings-modal")
            .trigger({
                let btn = button("Open Modal").variant(ButtonVariant::Primary);
                if dark_mode {
                    btn.dark().build()
                } else {
                    btn.build()
                }
            })
            .content({
                let dark_mode = self.dark_mode.clone();
                let show_modal = self.show_modal.clone();
                move || Self::build_modal_content(dark_mode.get(), show_modal.clone())
            })
            // .backdrop(ModalBackdrop::Scrim(Color::BLACK.with_alpha(0.5)))
            .backdrop(ModalBackdrop::Blur {
                radius: 16.0,
                tint: Some(Color::BLACK.with_alpha(0.5)),
            })
            .dismiss_on_escape(true)
            .dismiss_on_outside(true)
            .build();

        // Button with tooltip
        let save_button = Tooltip::new("Save document (Cmd+S)")
            .key("save-tooltip")
            .trigger({
                let btn = button("Save").variant(ButtonVariant::Secondary);
                if dark_mode {
                    btn.dark().build()
                } else {
                    btn.build()
                }
            })
            .placement(Alignment::Top)
            .build();

        // Another tooltip
        let help_button = Tooltip::new("Get help with this feature")
            .key("help-tooltip")
            .trigger({
                let btn = button("Help").variant(ButtonVariant::Ghost);
                if dark_mode {
                    btn.dark().build()
                } else {
                    btn.build()
                }
            })
            .placement(Alignment::Bottom)
            .build();

        // Main layout
        vstack([
            // Title
            label("High-Level Overlay Demo")
                .font_size(28.0)
                .color(self.text_primary())
                .build(),
            label("Zero overlay-specific code in the event loop!")
                .font_size(14.0)
                .color(self.text_secondary())
                .build(),
            spacer().min(24.0).into(),
            // Action buttons
            hstack([modal, save_button, help_button]).gap(12.0).build(),
            spacer().min(24.0).into(),
            // Background content
            View::new()
                .style(
                    Style::new()
                        .background(self.card_bg())
                        .corner_radius(12.0)
                        .padding(24.0),
                )
                .children([vstack([
                    label("Background Content")
                        .font_size(18.0)
                        .color(self.text_primary())
                        .build(),
                    label("This content will be dimmed when the modal opens.")
                        .font_size(13.0)
                        .color(self.text_secondary())
                        .build(),
                    label("Hover over buttons to see tooltips.")
                        .font_size(13.0)
                        .color(self.text_secondary())
                        .build(),
                ])
                .build()]),
            spacer().into(),
            // Instructions
            vstack([
                label("Keyboard Controls:")
                    .font_size(14.0)
                    .color(self.text_primary())
                    .build(),
                label("  D: Toggle dark mode")
                    .font_size(12.0)
                    .color(self.text_secondary())
                    .build(),
                label("  Escape: Close modal (or quit)")
                    .font_size(12.0)
                    .color(self.text_secondary())
                    .build(),
                label("  Q: Quit")
                    .font_size(12.0)
                    .color(self.text_secondary())
                    .build(),
            ])
            .gap(4.0)
            .build(),
        ])
        .gap(8.0)
        .padding(32.0)
        .build()
    }

    /// Builds modal content
    fn build_modal_content(dark_mode: bool, show_modal: Signal<bool>) -> View {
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
        let card_bg = if dark_mode {
            obsidian_palette::SURFACE
        } else {
            frosted_palette::SURFACE
        };

        let cancel_btn = {
            let btn = button("Cancel").variant(ButtonVariant::Secondary);
            if dark_mode {
                btn.dark().build().key("modal-cancel-btn")
            } else {
                btn.build().key("modal-cancel-btn")
            }
        };
        let delete_btn = {
            let btn = button("Delete").variant(ButtonVariant::Danger);
            if dark_mode {
                btn.dark().build().key("modal-delete-btn")
            } else {
                btn.build().key("modal-delete-btn")
            }
        };

        let show_modal_cancel = show_modal.clone();
        let show_modal_delete = show_modal;

        vstack([
            label("Confirm Action")
                .font_size(20.0)
                .color(text_primary)
                .build(),
            spacer().min(12.0).into(),
            label("Are you sure you want to proceed?\nThis action cannot be undone.")
                .font_size(14.0)
                .color(text_secondary)
                .build(),
            spacer().min(24.0).into(),
            hstack([
                cancel_btn.on_click(move |_: &lumina::PointerEvent| {
                    show_modal_cancel.set(false);
                    lumina::EventResult::Consume
                }),
                delete_btn.on_click(move |_: &lumina::PointerEvent| {
                    println!("Delete action confirmed!");
                    show_modal_delete.set(false);
                    lumina::EventResult::Consume
                }),
            ])
            .gap(12.0)
            .build(),
        ])
        .gap(4.0)
        .build()
        .with_style(|s| {
            s.background(card_bg)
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

        // Build UI view
        let view = self.build_ui();

        // Build view tree (reuses existing tree if possible)
        let tree = if let Some(mut existing) = self.view_tree.take() {
            // Try to update root, fall back to creating new tree
            match existing.set_root(view) {
                Ok(()) => existing,
                Err(_) => {
                    // Rebuild view since set_root consumed it on error
                    let view = self.build_ui();
                    let mut tree = match ViewTree::new(view) {
                        Ok(t) => t,
                        Err(e) => {
                            eprintln!("Failed to create ViewTree: {e}");
                            return;
                        }
                    };
                    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
                    tree
                }
            }
        } else {
            let mut tree = match ViewTree::new(view) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Failed to create ViewTree: {e}");
                    return;
                }
            };

            // ONE-TIME SETUP: Install the overlay resolver
            // This is the ONLY overlay-specific code needed!
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            tree
        };

        // Layout (automatically discovers and creates overlay layers)
        let Some(renderer) = &mut self.renderer else {
            self.view_tree = Some(tree);
            return;
        };

        let mut tree = tree;
        if let Err(e) = renderer.layout_view_tree(&mut tree, width, height) {
            eprintln!("Layout error: {e}");
            return;
        }

        self.view_tree = Some(tree);
        *self.needs_rebuild.borrow_mut() = false;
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
                        .with_title("High-Level Overlay Demo")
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
        self.start_time = Instant::now();

        self.rebuild_ui();

        println!("High-Level Overlay Demo");
        println!("======================");
        println!();
        println!("This demo shows ZERO overlay-specific code in the event loop!");
        println!("Just call tree.set_overlay_resolver() once at startup.");
        println!();
        println!("Controls:");
        println!("  Click 'Open Modal' to show modal");
        println!("  Hover buttons for tooltips");
        println!("  D: Toggle dark mode");
        println!("  Q: Quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Renderer handles resize, scale factor
        if let Some(renderer) = &mut self.renderer {
            renderer.handle_window_event(&event);
        }

        // ViewTree handles input dispatch (pointer, scroll, keyboard)
        if let (Some(tree), Some(renderer)) = (&mut self.view_tree, &mut self.renderer) {
            let state = renderer.interaction_state_mut();
            if let Some(output) = tree.handle_window_event(state, &event) {
                if let Some(window) = &self.window {
                    if let Some(cursor) = output.cursor {
                        window.set_cursor(cursor.to_winit());
                    }
                }
            }
        }

        // App-specific event handling
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match event.physical_key {
                        PhysicalKey::Code(KeyCode::Escape) => {
                            // If modal is open, the ViewTree already handled Escape
                            // Only exit if modal is closed
                            if !self.show_modal.get() {
                                event_loop.exit();
                            }
                        }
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

                // Update timing
                self.engine.update_timing();

                // Layout first - this triggers the resolver which creates/updates overlays
                let (w, h) = renderer.size();
                let _ = renderer.layout_view_tree(tree, w, h);

                // Tick animations AFTER layout so new overlay trees get their animations updated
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

                // Render - animated_view_tree() renders with hover/press/focus animations
                let result = renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.animated_view_tree(tree).present());

                match result {
                    Ok(Ok(_)) => {}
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
