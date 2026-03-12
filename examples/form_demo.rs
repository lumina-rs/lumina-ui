//! Form Demo
//!
//! Demonstrates rich text labels and form validation:
//! - Rich text with bold, colored, and sized spans
//! - Text input with declarative validation (Required, MinLength, Email, MaxLength)
//! - Error and warning visual states (border, focus ring, inline message)
//! - Theme switching (Frosted / Obsidian)
//! - Live value preview, submission handling
//!
//! # Running
//!
//! ```bash
//! cargo run --example form_demo
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use lumina::{
    Color, Effect, Engine, EventResult, PointerEvent, RichText, Renderer,
    Signal, SpanStyle, Style, View, ViewTree,
};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme};
use lumina_ui::widgets::validation::{Email, MaxLength, MinLength, Required};
use lumina_ui::widgets::{button, rich_label, text_input, ButtonVariant};
use lumina_ui::{frosted_palette, obsidian_palette, TextFieldState};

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

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,

    // Theme
    dark_mode: Signal<bool>,

    // Text field states
    name_field: TextFieldState,
    email_field: TextFieldState,
    bio_field: TextFieldState,
    disabled_field: TextFieldState,

    // Submission log
    submitted: Signal<String>,

    // Rebuild tracking
    needs_rebuild: Rc<RefCell<bool>>,
    #[allow(dead_code)]
    rebuild_effect: Option<Effect>,

    last_revision: u64,
    last_focused: Option<String>,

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

            #[cfg(feature = "devtools")]
            devtools: None,

            dark_mode,
            name_field: TextFieldState::new(""),
            email_field: TextFieldState::new(""),
            bio_field: TextFieldState::new(""),
            disabled_field: TextFieldState::new("This field is read-only"),
            submitted,
            needs_rebuild,
            rebuild_effect: Some(rebuild_effect),
            last_revision: 0,
            last_focused: None,
            start_time: Instant::now(),
        }
    }

    fn check_field_changes(&mut self) -> bool {
        let rev = self.name_field.revision()
            + self.email_field.revision()
            + self.bio_field.revision()
            + self.disabled_field.revision();
        let rev_changed = rev != self.last_revision;
        if rev_changed {
            self.last_revision = rev;
        }

        let current_focused = self
            .renderer
            .as_ref()
            .and_then(|r| r.interaction_state().focused().map(|s| s.to_string()));
        let focus_changed = current_focused != self.last_focused;
        if focus_changed {
            self.last_focused = current_focused;
        }

        let blink_changed = self.name_field.needs_redraw(530)
            || self.email_field.needs_redraw(530)
            || self.bio_field.needs_redraw(530);

        rev_changed || focus_changed || blink_changed
    }

    fn build_ui(&self) -> View {
        let dark = self.dark_mode.get_untracked();
        let theme: Box<dyn Theme> = if dark {
            Box::new(ObsidianTheme::new())
        } else {
            Box::new(FrostedTheme::new())
        };
        let colors = theme.colors();
        let text_primary = colors.text;
        let text_secondary = colors.text_secondary;


        // =====================================================================
        // Rich Text Header
        // =====================================================================

        let title = rich_label(
            RichText::new()
                .text("Form ")
                .push(lumina::TextSpan::new("Demo").style(
                    SpanStyle::new()
                        .color(colors.primary)
                        .bold(),
                )),
        )
        .font_size(28.0)
        .color(text_primary)
        .theme(&*theme)
        .build();

        let subtitle = rich_label(
            RichText::new()
                .text("Rich text labels and ")
                .bold("declarative validation")
                .text(" for text inputs."),
        )
        .font_size(13.0)
        .color(text_secondary)
        .theme(&*theme)
        .build();

        // =====================================================================
        // Rich Text Showcase
        // =====================================================================

        let rich_section_title = label("Rich Text")
            .font_size(11.0)
            .color(text_secondary)
            .build();

        let rich_example_1 = rich_label(
            RichText::new()
                .text("Status: ")
                .colored("Online", Color::from_hex(0x34C759)),
        )
        .font_size(14.0)
        .color(text_primary)
        .theme(&*theme)
        .build();

        let rich_example_2 = rich_label(
            RichText::new()
                .text("Press ")
                .push(lumina::TextSpan::new("Cmd+S").style(
                    SpanStyle::new()
                        .bold()
                        .color(colors.primary),
                ))
                .text(" to save, ")
                .push(lumina::TextSpan::new("Esc").style(
                    SpanStyle::new()
                        .bold()
                        .color(colors.primary),
                ))
                .text(" to quit."),
        )
        .font_size(13.0)
        .color(text_secondary)
        .theme(&*theme)
        .build();

        let rich_example_3 = rich_label(
            RichText::new()
                .push(lumina::TextSpan::new("Error: ").style(
                    SpanStyle::new().bold().color(colors.error),
                ))
                .colored("Connection timed out after 30s", colors.error),
        )
        .font_size(13.0)
        .color(text_primary)
        .theme(&*theme)
        .build();

        let rich_card = View::new()
            .style(
                Style::new()
                    .background(colors.surface)
                    .corner_radius(12.0)
                    .padding(20.0)
                    .width(500.0),
            )
            .children([vstack([
                rich_section_title,
                rich_example_1,
                rich_example_2,
                rich_example_3,
            ])
            .gap(10.0)
            .build()]);

        // =====================================================================
        // Validated Form
        // =====================================================================

        let form_section_title = label("Form Validation")
            .font_size(11.0)
            .color(text_secondary)
            .build();

        // Name: required, min 2 chars
        let name_input = text_input(&self.name_field)
            .key("name")
            .placeholder("Enter your name")
            .validate(Required)
            .validate(MinLength(2))
            .theme(&*theme)
            .build();

        // Email: required, valid email
        let email_input = {
            let submitted = self.submitted.clone();
            text_input(&self.email_field)
                .key("email")
                .placeholder("user@example.com")
                .validate(Required)
                .validate(Email)
                .on_submit(move |text: &str| {
                    submitted.set(format!("Submitted: {}", text));
                })
                .theme(&*theme)
                .build()
        };

        // Bio: max 80 chars (shows warning when approaching)
        let bio_input = text_input(&self.bio_field)
            .key("bio")
            .placeholder("Tell us about yourself")
            .validate(MaxLength(80))
            .theme(&*theme)
            .build();

        // Disabled field
        let disabled_input = text_input(&self.disabled_field)
            .key("disabled")
            .disabled(true)
            .theme(&*theme)
            .build();

        fn field_row(lbl: &str, input: View, color: Color) -> View {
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
                    .padding(20.0)
                    .width(500.0),
            )
            .children([vstack([
                form_section_title,
                field_row("Name *", name_input, text_secondary),
                field_row("Email * (Enter to submit)", email_input, text_secondary),
                field_row("Bio (max 80 chars)", bio_input, text_secondary),
                field_row("Disabled", disabled_input, text_secondary),
            ])
            .gap(12.0)
            .build()]);

        // =====================================================================
        // Live Preview
        // =====================================================================

        let preview = {
            let name_val = self.name_field.get_untracked();
            let email_val = self.email_field.get_untracked();
            let bio_val = self.bio_field.get_untracked();

            let name_display = if name_val.is_empty() {
                RichText::new().colored("(empty)", text_secondary)
            } else {
                RichText::new().text(&name_val)
            };

            let email_display = if email_val.is_empty() {
                RichText::new().colored("(empty)", text_secondary)
            } else {
                RichText::new().text(&email_val)
            };

            let bio_display = if bio_val.is_empty() {
                RichText::new().colored("(empty)", text_secondary)
            } else {
                let count = bio_val.chars().count();
                RichText::new()
                    .text(&bio_val)
                    .colored(format!(" ({}/80)", count), text_secondary)
            };

            View::new()
                .style(
                    Style::new()
                        .background(colors.surface)
                        .corner_radius(8.0)
                        .padding(16.0)
                        .width(500.0),
                )
                .children([vstack([
                    label("Live Values")
                        .font_size(11.0)
                        .color(text_secondary)
                        .build(),
                    hstack([
                        label("Name: ").font_size(12.0).color(text_secondary).build(),
                        rich_label(name_display)
                            .font_size(12.0)
                            .color(text_primary)
                            .theme(&*theme)
                            .build(),
                    ])
                    .build(),
                    hstack([
                        label("Email: ").font_size(12.0).color(text_secondary).build(),
                        rich_label(email_display)
                            .font_size(12.0)
                            .color(text_primary)
                            .theme(&*theme)
                            .build(),
                    ])
                    .build(),
                    hstack([
                        label("Bio: ").font_size(12.0).color(text_secondary).build(),
                        rich_label(bio_display)
                            .font_size(12.0)
                            .color(text_primary)
                            .theme(&*theme)
                            .build(),
                    ])
                    .build(),
                ])
                .gap(6.0)
                .build()])
        };

        // =====================================================================
        // Submit Status
        // =====================================================================

        let submit_msg = self.submitted.get_untracked();
        let submit_label = if submit_msg.is_empty() {
            rich_label(
                RichText::new()
                    .text("Press ")
                    .bold("Enter")
                    .text(" in the email field to submit"),
            )
            .font_size(12.0)
            .color(text_secondary)
            .theme(&*theme)
            .build()
        } else {
            label(&submit_msg)
                .font_size(13.0)
                .color(colors.primary)
                .build()
        };

        // =====================================================================
        // Theme Toggle
        // =====================================================================

        let dark_mode_signal = self.dark_mode.clone();
        let theme_button = button(if dark { "Light Mode" } else { "Dark Mode" })
            .variant(ButtonVariant::Secondary)
            .theme(&*theme)
            .build()
            .on_click(move |_: &PointerEvent| {
                dark_mode_signal.set(!dark_mode_signal.get());
                EventResult::Consume
            });

        // =====================================================================
        // Instructions
        // =====================================================================

        let instructions = rich_label(
            RichText::new()
                .text("Tab")
                .text(": Next field  |  ")
                .push(lumina::TextSpan::new("D").style(SpanStyle::new().bold()))
                .text(": Dark mode  |  ")
                .push(lumina::TextSpan::new("Esc").style(SpanStyle::new().bold()))
                .text(": Quit"),
        )
        .font_size(11.0)
        .color(text_secondary)
        .theme(&*theme)
        .build();

        // =====================================================================
        // Main Layout
        // =====================================================================

        vstack([
            title,
            subtitle,
            spacer().min(12.0).into(),
            hstack([theme_button]).build(),
            spacer().min(12.0).into(),
            rich_card,
            spacer().min(8.0).into(),
            form_card,
            spacer().min(8.0).into(),
            preview,
            spacer().min(6.0).into(),
            submit_label,
            spacer().into(),
            instructions,
        ])
        .gap(4.0)
        .padding(32.0)
        .build()
    }

    fn rebuild_ui(&mut self) {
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
                .with_title("Form Demo — lumina-ui")
                .with_inner_size(LogicalSize::new(640, 820))
                .with_min_inner_size(LogicalSize::new(400, 600)),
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

        println!("Form Demo");
        println!("=========");
        println!("Rich text labels + form validation.");
        println!("Try typing in the fields — validation runs live.");
        println!("D: Toggle dark mode  |  Esc: Quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            renderer.dispatch_event(tree, &event);
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    let focused = self
                        .renderer
                        .as_ref()
                        .and_then(|r| r.interaction_state().focused().map(|s| s.to_string()));
                    let in_text_field = matches!(
                        focused.as_deref(),
                        Some("name" | "email" | "bio")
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
                if *self.needs_rebuild.borrow() || self.check_field_changes() {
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
