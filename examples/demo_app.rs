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

use lumina::{
    CursorStyle, Engine, EventResult, PointerEvent, Renderer, Signal, Style, StyleOverride,
    Transition, View, ViewTree,
};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::widgets::slider;
use lumina_ui::{frosted_palette, obsidian_palette, FrostedTheme, ObsidianTheme};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

// =============================================================================
// Button Creation with Interactive Styles
// =============================================================================

/// Creates a button with hover/focus/pressed animations.
fn create_button(text: &str, variant: ButtonVariant, dark_mode: bool) -> View {
    let (bg, hover_bg, pressed_bg, text_color, border_color) = variant.colors(dark_mode);
    let focus_ring = if dark_mode {
        obsidian_palette::FOCUS_RING
    } else {
        frosted_palette::FOCUS_RING
    };

    let base_style = Style::new()
        .height(36.0)
        .padding_edges(8.0, 16.0, 8.0, 16.0)
        .background(bg)
        .corner_radius(8.0)
        .border(variant.border_width(), border_color)
        .cursor(CursorStyle::Pointer)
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
    fn colors(
        self,
        dark_mode: bool,
    ) -> (
        lumina::Color,
        lumina::Color,
        lumina::Color,
        lumina::Color,
        lumina::Color,
    ) {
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
                        frosted_palette::ERROR.r * 1.1,
                        frosted_palette::ERROR.g * 1.1,
                        frosted_palette::ERROR.b * 1.1,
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

/// Interaction state for all sliders, queried from InteractionContext each frame.
struct SliderInteraction {
    main_pressed: bool,
    main_hovered: bool,
    focused_pressed: bool,
    focused_hovered: bool,
    main_press_progress: Option<f32>,
    focused_press_progress: Option<f32>,
}

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,

    // Button keys for Tab focus cycling
    button_keys: Vec<&'static str>,
    focus_index: Option<usize>,

    // Reactive state
    click_count: Signal<u32>,
    dark_mode: Signal<bool>,
    slider_value: Signal<f32>,
    slider_disabled_value: Signal<f32>,
    slider_focused_value: Signal<f32>,

    // Timing
    start_time: Instant,
    needs_rebuild: bool,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            engine: Engine::new(240), // 240Hz physics for smooth animations
            view_tree: None,
            button_keys: Vec::new(),
            focus_index: None,
            click_count: Signal::new(0),
            dark_mode: Signal::new(true), // Default to dark mode
            slider_value: Signal::new(50.0),
            slider_disabled_value: Signal::new(30.0),
            slider_focused_value: Signal::new(60.0),
            start_time: Instant::now(),
            needs_rebuild: false,
        }
    }

    fn build_ui(&self, interaction: &SliderInteraction) -> (View, Vec<&'static str>) {
        let dark_mode = self.dark_mode.get_untracked();
        let click_count_signal = self.click_count.clone();
        let dark_mode_signal = self.dark_mode.clone();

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

        // Create buttons with click handlers and stable keys for focus management
        let btn1 = create_button("Primary", ButtonVariant::Primary, dark_mode)
            .key("btn-primary")
            .on_click({
                let click_count = click_count_signal.clone();
                move |_: &PointerEvent| {
                    click_count.update(|c| *c += 1);
                    EventResult::Consume
                }
            });
        let btn2 = create_button("Secondary", ButtonVariant::Secondary, dark_mode)
            .key("btn-secondary")
            .on_click({
                let click_count = click_count_signal.clone();
                move |_: &PointerEvent| {
                    click_count.update(|c| *c += 1);
                    EventResult::Consume
                }
            });
        let btn3 = create_button("Ghost", ButtonVariant::Ghost, dark_mode)
            .key("btn-ghost")
            .on_click({
                let click_count = click_count_signal.clone();
                move |_: &PointerEvent| {
                    click_count.update(|c| *c += 1);
                    EventResult::Consume
                }
            });
        let btn4 = create_button("Danger", ButtonVariant::Danger, dark_mode)
            .key("btn-danger")
            .on_click({
                let click_count = click_count_signal;
                move |_: &PointerEvent| {
                    click_count.update(|c| *c += 1);
                    EventResult::Consume
                }
            });

        let theme_label = if dark_mode { "Light Mode" } else { "Dark Mode" };
        let btn5 = create_button(theme_label, ButtonVariant::Ghost, dark_mode)
            .key("btn-theme")
            .on_click({
                move |_: &PointerEvent| {
                    dark_mode_signal.update(|d| *d = !*d);
                    EventResult::Consume
                }
            });

        // Button keys for Tab navigation (stable keys instead of ViewIds)
        let button_keys = vec!["btn-primary", "btn-secondary", "btn-ghost", "btn-danger", "btn-theme"];

        let click_count_value = self.click_count.get_untracked();
        let slider_val = self.slider_value.get_untracked();

        let title = label("Lumina UI Demo")
            .font_size(24.0)
            .color(text_primary)
            .build();

        let counter = label(&format!("Clicks: {}", click_count_value))
            .font_size(16.0)
            .color(text_primary)
            .build();

        // Sliders section
        let theme: Box<dyn lumina_ui::theme::Theme> = if dark_mode {
            Box::new(ObsidianTheme::new())
        } else {
            Box::new(FrostedTheme::new())
        };

        let slider_label = label(&format!("Value: {:.0}", slider_val))
            .font_size(13.0)
            .color(text_secondary)
            .build();

        let mut slider_main = slider(&self.slider_value)
            .key("slider-main")
            .range(0.0, 100.0)
            .theme(&*theme)
            .pressed(interaction.main_pressed)
            .hovered(interaction.main_hovered);
        if let Some(p) = interaction.main_press_progress {
            slider_main = slider_main.press_progress(p);
        }
        let slider_interactive = slider_main.build();

        let slider_disabled_demo = slider(&self.slider_disabled_value)
            .key("slider-disabled")
            .range(0.0, 100.0)
            .theme(&*theme)
            .disabled(true)
            .build();

        let mut slider_focus = slider(&self.slider_focused_value)
            .key("slider-focused")
            .range(0.0, 100.0)
            .theme(&*theme)
            .focused(true)
            .pressed(interaction.focused_pressed)
            .hovered(interaction.focused_hovered);
        if let Some(p) = interaction.focused_press_progress {
            slider_focus = slider_focus.press_progress(p);
        }
        let slider_focused_demo = slider_focus.build();

        let sliders_section = vstack([
            label("Sliders")
                .font_size(16.0)
                .color(text_primary)
                .build(),
            hstack([
                slider_label,
                View::new()
                    .style(Style::new().width_fill())
                    .child(slider_interactive),
            ])
            .gap(12.0)
            .build(),
            hstack([
                label("Disabled:")
                    .font_size(13.0)
                    .color(text_secondary)
                    .build(),
                View::new()
                    .style(Style::new().width_fill())
                    .child(slider_disabled_demo),
            ])
            .gap(12.0)
            .build(),
            hstack([
                label("Focused:")
                    .font_size(13.0)
                    .color(text_secondary)
                    .build(),
                View::new()
                    .style(Style::new().width_fill())
                    .child(slider_focused_demo),
            ])
            .gap(12.0)
            .build(),
        ])
        .gap(8.0)
        .build();

        let instructions = vstack([
            label("Tab / Arrow keys: Navigate  |  Enter / Space: Activate")
                .font_size(13.0)
                .color(text_secondary)
                .build(),
            label("D: Toggle dark mode  |  Drag sliders with mouse")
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
            spacer().min(8.0).into(),
            sliders_section,
            spacer().min(8.0).into(),
            counter,
            spacer().into(),
            instructions,
        ])
        .gap(8.0)
        .padding(32.0)
        .build();

        (view, button_keys)
    }

    fn rebuild_ui(&mut self) {
        let (width, height, interaction) = {
            let Some(renderer) = &self.renderer else {
                return;
            };
            let state = renderer.interaction_state();
            let hovered = state.hovered();
            let interaction = SliderInteraction {
                main_pressed: state.is_pressed("slider-main"),
                main_hovered: hovered.is_some_and(|k| k == "slider-main"),
                focused_pressed: state.is_pressed("slider-focused"),
                focused_hovered: hovered.is_some_and(|k| k == "slider-focused"),
                main_press_progress: state.get_animation("slider-main").map(|a| a.pressed.current),
                focused_press_progress: state.get_animation("slider-focused").map(|a| a.pressed.current),
            };
            (renderer.size().0, renderer.size().1, interaction)
        };

        let (view, button_keys) = self.build_ui(&interaction);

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

        // Register slider animations so pressed spring progress is available
        renderer.interaction_state_mut().init_animations_from_tree(tree, Transition::SNAPPY);

        // Restore focus state using InteractionContext (keys instead of ViewIds)
        if let Some(idx) = self.focus_index {
            if idx < button_keys.len() {
                let state = renderer.interaction_state_mut();
                state.set_focused(Some(button_keys[idx]));
                state.set_focus_visible(true);
            }
        }

        self.button_keys = button_keys;
        self.needs_rebuild = false;
    }

    fn cycle_focus(&mut self, forward: bool) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };

        let num_buttons = self.button_keys.len();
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
        let state = renderer.interaction_state_mut();
        state.set_focused(Some(self.button_keys[new_index]));
        state.set_focus_visible(true);
    }

    fn activate_focused(&mut self) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };

        if let Some(idx) = self.focus_index {
            if idx < self.button_keys.len() {
                renderer.interaction_state_mut().set_pressed(self.button_keys[idx], true);
            }
        }
    }

    fn release_focused(&mut self) {
        let (Some(tree), Some(renderer)) = (&mut self.view_tree, &mut self.renderer) else {
            return;
        };

        if let Some(idx) = self.focus_index {
            if idx < self.button_keys.len() {
                let key = self.button_keys[idx];
                renderer.interaction_state_mut().set_pressed(key, false);
                // Dispatch click to the focused button (need to resolve key to id)
                if let Some(id) = tree.find_view_by_key(key) {
                    tree.dispatch_click(id);
                }
            }
        }
    }

    fn check_state_changes(&mut self) {
        // Check if signals or interaction state changed
        let current_count = self.click_count.get_untracked();
        let current_dark = self.dark_mode.get_untracked();
        let current_slider = self.slider_value.get_untracked();
        let current_disabled_slider = self.slider_disabled_value.get_untracked();
        let current_focused_slider = self.slider_focused_value.get_untracked();

        // Also check interaction state for slider visual changes
        let (current_any_pressed, current_hovered_key) =
            if let Some(renderer) = &self.renderer {
                let state = renderer.interaction_state();
                let any_pressed = state.is_pressed("slider-main")
                    || state.is_pressed("slider-focused");
                let hovered = state.hovered().map(|k| k.to_owned());
                (any_pressed, hovered)
            } else {
                (false, None)
            };

        // Store last values to detect changes
        static mut LAST_COUNT: u32 = 0;
        static mut LAST_DARK: bool = true;
        static mut LAST_SLIDER: f32 = 50.0;
        static mut LAST_DISABLED_SLIDER: f32 = 30.0;
        static mut LAST_FOCUSED_SLIDER: f32 = 60.0;
        static mut LAST_ANY_PRESSED: bool = false;
        static mut LAST_HOVERED: Option<String> = None;

        unsafe {
            if current_count != LAST_COUNT
                || current_dark != LAST_DARK
                || current_slider != LAST_SLIDER
                || current_disabled_slider != LAST_DISABLED_SLIDER
                || current_focused_slider != LAST_FOCUSED_SLIDER
                || current_any_pressed != LAST_ANY_PRESSED
                || current_hovered_key != LAST_HOVERED
            {
                LAST_COUNT = current_count;
                LAST_DARK = current_dark;
                LAST_SLIDER = current_slider;
                LAST_DISABLED_SLIDER = current_disabled_slider;
                LAST_FOCUSED_SLIDER = current_focused_slider;
                LAST_ANY_PRESSED = current_any_pressed;
                LAST_HOVERED = current_hovered_key;
                self.needs_rebuild = true;
            }
        }

        // Force rebuild while slider press animations are settling
        if !self.needs_rebuild {
            if let Some(renderer) = &self.renderer {
                let state = renderer.interaction_state();
                let settling = ["slider-main", "slider-focused"].iter().any(|key| {
                    state.get_animation(key).is_some_and(|a| {
                        (a.pressed.current - a.pressed.target).abs() > 0.001
                            || a.pressed.velocity.abs() > 0.001
                    })
                });
                if settling {
                    self.needs_rebuild = true;
                }
            }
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

        renderer.set_scale_factor(window.scale_factor() as f32);

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.start_time = Instant::now();
        self.rebuild_ui();

        println!("Lumina UI Demo");
        println!("==============");
        println!();
        println!("Controls:");
        println!("  Tab/Shift+Tab: Navigate buttons");
        println!("  Enter/Space: Activate focused button");
        println!("  D: Toggle dark mode");
        println!("  Left/Right: Adjust slider value (when no button focused)");
        println!("  Q/Escape: Quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Renderer handles resize, scale factor
        if let Some(renderer) = &mut self.renderer {
            renderer.handle_window_event(&event);
        }

        // ViewTree handles input dispatch (pointer, scroll, keyboard)
        if let (Some(tree), Some(renderer)) = (&mut self.view_tree, &mut self.renderer) {
            if let Some(output) = tree.handle_window_event(renderer.interaction_state_mut(), &event) {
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
                let pressed = event.state == ElementState::Pressed;

                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape | KeyCode::KeyQ) if pressed => {
                        event_loop.exit();
                    }
                    PhysicalKey::Code(KeyCode::Tab) if pressed => {
                        // TODO: Check shift modifier for backwards cycling
                        self.cycle_focus(true);
                    }
                    PhysicalKey::Code(KeyCode::ArrowRight | KeyCode::ArrowDown) if pressed => {
                        if self.focus_index.is_some() {
                            self.cycle_focus(true);
                        } else {
                            // Adjust slider when no button is focused
                            self.slider_value.update(|v| *v = (*v + 2.0).min(100.0));
                            self.needs_rebuild = true;
                        }
                    }
                    PhysicalKey::Code(KeyCode::ArrowLeft | KeyCode::ArrowUp) if pressed => {
                        if self.focus_index.is_some() {
                            self.cycle_focus(false);
                        } else {
                            self.slider_value.update(|v| *v = (*v - 2.0).max(0.0));
                            self.needs_rebuild = true;
                        }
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

            WindowEvent::Resized(_) => {
                self.rebuild_ui();
            }

            WindowEvent::RedrawRequested => {
                // Check for state changes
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

                // Update timing and animations
                self.engine.update_timing();
                while self.engine.consume_tick() {
                    self.engine.tick_animations(renderer.interaction_state_mut());
                    tree.update_overlay_animations(self.engine.tick_rate().as_secs_f32());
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

                let result = renderer.frame(clear_color, time).map(|frame| {
                    frame.animated_view_tree(tree).present()
                });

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
