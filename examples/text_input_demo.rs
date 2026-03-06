//! Text Input Demo
//!
//! Demonstrates the View-based text input widget with:
//! - Multiple text fields with independent state
//! - Full keyboard editing (arrows, word jump, select, delete, undo/redo)
//! - Clipboard support (Cmd+C/X/V)
//! - Theme switching (Frosted / Obsidian)
//! - Placeholder text, disabled state, focus ring
//! - Live value preview
//!
//! # Running
//!
//! ```bash
//! cargo run --example text_input_demo
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use lumina::{Effect, Engine, InteractionContext, Renderer, Signal, Style, View, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme};
use lumina_ui::widgets::{button, ButtonVariant};
use lumina_ui::{frosted_palette, obsidian_palette, text_input, TextFieldState};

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

    // Theme
    dark_mode: Signal<bool>,

    // Text field states (persistent across rebuilds)
    name_field: TextFieldState,
    email_field: TextFieldState,
    search_field: TextFieldState,
    disabled_field: TextFieldState,

    // Submission log
    submitted: Signal<String>,

    // Rebuild tracking
    needs_rebuild: Rc<RefCell<bool>>,
    #[allow(dead_code)]
    rebuild_effect: Option<Effect>,

    // Snapshot of last-rendered text values for change detection
    last_name: String,
    last_email: String,
    last_search: String,

    start_time: Instant,
}

impl App {
    fn new() -> Self {
        let dark_mode = Signal::new(true);
        let submitted = Signal::new(String::new());
        let needs_rebuild = Rc::new(RefCell::new(false));

        let rebuild_effect = Effect::new({
            let dark_mode = dark_mode.clone();
            let submitted = submitted.clone();
            let needs_rebuild = needs_rebuild.clone();
            move || {
                let _ = dark_mode.get();
                let _ = submitted.get();
                *needs_rebuild.borrow_mut() = true;
            }
        });

        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            dark_mode,
            name_field: TextFieldState::new(""),
            email_field: TextFieldState::new(""),
            search_field: TextFieldState::new("lumina"),
            disabled_field: TextFieldState::new("This field is read-only"),
            submitted,
            needs_rebuild,
            rebuild_effect: Some(rebuild_effect),
            last_name: String::new(),
            last_email: String::new(),
            last_search: "lumina".into(),
            start_time: Instant::now(),
        }
    }

    /// Detects if any text field value changed since last render.
    fn check_text_changes(&mut self) -> bool {
        let name = self.name_field.get_untracked();
        let email = self.email_field.get_untracked();
        let search = self.search_field.get_untracked();

        let changed =
            name != self.last_name || email != self.last_email || search != self.last_search;

        if changed {
            self.last_name = name;
            self.last_email = email;
            self.last_search = search;
        }
        changed
    }

    fn build_ui(&self) -> View {
        let dark_mode = self.dark_mode.get_untracked();
        let theme: Box<dyn Theme> = if dark_mode {
            Box::new(ObsidianTheme::new())
        } else {
            Box::new(FrostedTheme::new())
        };
        let colors = theme.colors();
        let text_primary = colors.text;
        let text_secondary = colors.text_secondary;

        let ctx = self
            .renderer
            .as_ref()
            .map(|r| r.interaction_state().clone())
            .unwrap_or_else(InteractionContext::new);

        // --- Title ---
        let title = label("Text Input Demo")
            .font_size(28.0)
            .color(text_primary)
            .build();
        let subtitle =
            label("Click a field to focus, then type. Tab to move between fields.")
                .font_size(13.0)
                .color(text_secondary)
                .build();

        // --- Form fields (focus is derived automatically from ctx) ---
        let name_input = text_input(&self.name_field)
            .key("name")
            .placeholder("Enter your name")
            .theme(&*theme)
            .build(&ctx);

        let email_input = {
            let submitted = self.submitted.clone();
            text_input(&self.email_field)
                .key("email")
                .placeholder("user@example.com")
                .on_submit(move |text: &str| {
                    submitted.set(format!("Submitted: {}", text));
                })
                .theme(&*theme)
                .build(&ctx)
        };

        let search_input = text_input(&self.search_field)
            .key("search")
            .placeholder("Search...")
            .theme(&*theme)
            .build(&ctx);

        let disabled_input = text_input(&self.disabled_field)
            .key("disabled")
            .disabled(true)
            .theme(&*theme)
            .build(&ctx);

        // Helper to build a labeled field row
        fn field_row(lbl: &str, input: View, color: lumina::Color) -> View {
            vstack([
                label(lbl).font_size(12.0).color(color).build(),
                input,
            ])
            .gap(4.0)
            .build()
        }

        let form_card = View::new()
            .style(
                Style::new()
                    .background(colors.surface)
                    .corner_radius(12.0)
                    .padding(24.0)
                    .width(480.0),
            )
            .children([vstack([
                field_row("Name", name_input, text_secondary),
                field_row("Email (Enter to submit)", email_input, text_secondary),
                field_row("Search (pre-filled)", search_input, text_secondary),
                field_row("Disabled", disabled_input, text_secondary),
            ])
            .gap(16.0)
            .build()]);

        // --- Live preview ---
        let preview_card = View::new()
            .style(
                Style::new()
                    .background(colors.surface)
                    .corner_radius(8.0)
                    .padding(16.0)
                    .width(480.0),
            )
            .children([vstack([
                label("Live Values")
                    .font_size(13.0)
                    .color(text_primary)
                    .build(),
                label(&format!(
                    "Name: {}\nEmail: {}\nSearch: {}",
                    if self.last_name.is_empty() {
                        "(empty)"
                    } else {
                        &self.last_name
                    },
                    if self.last_email.is_empty() {
                        "(empty)"
                    } else {
                        &self.last_email
                    },
                    if self.last_search.is_empty() {
                        "(empty)"
                    } else {
                        &self.last_search
                    },
                ))
                .font_size(12.0)
                .color(text_secondary)
                .build(),
            ])
            .gap(8.0)
            .build()]);

        // --- Submit status ---
        let submit_msg = self.submitted.get_untracked();
        let submit_label = if submit_msg.is_empty() {
            label("Press Enter in the email field to submit")
                .font_size(12.0)
                .color(text_secondary)
                .build()
        } else {
            label(&submit_msg)
                .font_size(13.0)
                .color(colors.primary)
                .build()
        };

        // --- Theme toggle ---
        let dark_mode_signal = self.dark_mode.clone();
        let theme_button = button(if dark_mode { "Light Mode" } else { "Dark Mode" })
            .key("theme-toggle")
            .variant(ButtonVariant::Secondary)
            .theme(&*theme)
            .build()
            .on_click(move |_: &lumina::PointerEvent| {
                dark_mode_signal.set(!dark_mode_signal.get());
                lumina::EventResult::Consume
            });

        // --- Instructions ---
        let instructions = vstack([
            label("Tab: Next field  |  Shift+Tab: Previous")
                .font_size(11.0)
                .color(text_secondary)
                .build(),
            label("Cmd+A: Select all  |  Cmd+Z / Shift+Cmd+Z: Undo/Redo")
                .font_size(11.0)
                .color(text_secondary)
                .build(),
            label("Cmd+C/X/V: Copy/Cut/Paste  |  D: Dark mode  |  Esc: Quit")
                .font_size(11.0)
                .color(text_secondary)
                .build(),
        ])
        .gap(2.0)
        .build();

        // --- Main layout ---
        vstack([
            title,
            subtitle,
            spacer().min(16.0).into(),
            hstack([theme_button]).build(),
            spacer().min(16.0).into(),
            form_card,
            spacer().min(12.0).into(),
            preview_card,
            spacer().min(8.0).into(),
            submit_label,
            spacer().into(),
            instructions,
        ])
        .gap(4.0)
        .padding(32.0)
        .build()
    }

    fn rebuild_ui(&mut self) {
        let (width, height) = {
            let Some(renderer) = &self.renderer else {
                return;
            };
            renderer.size()
        };

        let view = self.build_ui();

        let tree = if let Some(mut existing) = self.view_tree.take() {
            match existing.set_root(view) {
                Ok(()) => existing,
                Err(_) => {
                    let view = self.build_ui();
                    match ViewTree::new(view) {
                        Ok(t) => t,
                        Err(e) => {
                            eprintln!("Failed to create ViewTree: {e}");
                            return;
                        }
                    }
                }
            }
        } else {
            match ViewTree::new(view) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Failed to create ViewTree: {e}");
                    return;
                }
            }
        };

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
                        .with_title("Text Input Demo — lumina-ui")
                        .with_inner_size(LogicalSize::new(640, 700))
                        .with_min_inner_size(LogicalSize::new(400, 500)),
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

        println!("Text Input Demo");
        println!("===============");
        println!("Click a text field to focus, then type.");
        println!("Tab/Shift+Tab to navigate fields.");
        println!("D: Toggle dark mode  |  Esc: Quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Renderer + ViewTree handle all input dispatch and platform output (cursor, IME)
        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            renderer.dispatch_event(tree, &event);
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    // App-level shortcuts — only when not typing in a text field
                    let focused = self
                        .renderer
                        .as_ref()
                        .and_then(|r| r.interaction_state().focused().map(|s| s.to_string()));
                    let in_text_field = matches!(
                        focused.as_deref(),
                        Some("name" | "email" | "search")
                    );

                    match event.physical_key {
                        PhysicalKey::Code(KeyCode::Escape) => event_loop.exit(),
                        PhysicalKey::Code(KeyCode::KeyD) if !in_text_field => {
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
                // Rebuild when state changed, or when a text field is focused
                // (cursor/selection position changes aren't tracked by signals)
                let text_changed = self.check_text_changes();
                let text_field_focused = self
                    .renderer
                    .as_ref()
                    .and_then(|r| r.interaction_state().focused())
                    .is_some_and(|k| matches!(k, "name" | "email" | "search" | "disabled"));
                if *self.needs_rebuild.borrow() || text_changed || text_field_focused {
                    self.rebuild_ui();
                }

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                self.engine.update_timing();

                let (w, h) = renderer.size();
                let _ = renderer.layout_view_tree(tree, w, h);

                while self.engine.consume_tick() {
                    self.engine
                        .tick_animations(renderer.interaction_state_mut());
                }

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

                let time = self.start_time.elapsed().as_secs_f32();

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
