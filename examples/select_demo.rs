//! Select widget theme playground.
//!
//! Demonstrates a single select dropdown with toggleable theme settings:
//! highlight inset, menu corner radius, item radius, and border width.
//!
//! # Running
//!
//! ```bash
//! cargo run --example select_demo
//! ```

use std::sync::Arc;
use std::time::Instant;

use lumina::{
    ColorScheme, Engine, EventResult, PointerEvent, Renderer, Signal, Style, View, ViewTree,
};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{
    FrostedTheme, ListTheme, ObsidianTheme, SelectTheme, Theme, ThemeAnimation, ThemeColors,
    ThemeRadii, ThemeSpacing,
};
use lumina_ui::widgets::{button, select, slider, ButtonVariant};
use lumina_ui::{frosted_palette, obsidian_palette};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

// =============================================================================
// Theme wrapper that overrides select/list fields from signals
// =============================================================================

struct DemoTheme {
    inner: Box<dyn Theme>,
    select_override: SelectTheme,
    list_override: ListTheme,
}

impl DemoTheme {
    fn new(
        inner: Box<dyn Theme>,
        menu_radius: f32,
        menu_border: f32,
        item_radius: f32,
        highlight_inset: f32,
    ) -> Self {
        let base_select = inner.select().clone();
        let base_list = inner.list().clone();

        Self {
            select_override: SelectTheme {
                menu_corner_radius: menu_radius,
                menu_border_width: menu_border,
                ..base_select
            },
            list_override: ListTheme {
                item_radius,
                highlight_inset,
                ..base_list
            },
            inner,
        }
    }
}

impl Theme for DemoTheme {
    fn colors(&self) -> &ThemeColors { self.inner.colors() }
    fn spacing(&self) -> &ThemeSpacing { self.inner.spacing() }
    fn radii(&self) -> &ThemeRadii { self.inner.radii() }
    fn animation(&self) -> &ThemeAnimation { self.inner.animation() }
    fn focus_ring(&self) -> &lumina_ui::theme::FocusRingTheme { self.inner.focus_ring() }
    fn font_family(&self) -> &str { self.inner.font_family() }
    fn button(&self) -> &lumina_ui::theme::ButtonTheme { self.inner.button() }
    fn text_input(&self) -> &lumina_ui::theme::TextInputTheme { self.inner.text_input() }
    fn checkbox(&self) -> &lumina_ui::theme::CheckboxTheme { self.inner.checkbox() }
    fn slider(&self) -> &lumina_ui::theme::SliderTheme { self.inner.slider() }
    fn label(&self) -> &lumina_ui::theme::LabelTheme { self.inner.label() }
    fn panel(&self) -> &lumina_ui::theme::PanelTheme { self.inner.panel() }
    fn list(&self) -> &ListTheme { &self.list_override }
    fn menu(&self) -> &lumina_ui::theme::MenuTheme { self.inner.menu() }
    fn menu_bar(&self) -> &lumina_ui::theme::MenuBarTheme { self.inner.menu_bar() }
    fn select(&self) -> &SelectTheme { &self.select_override }
    fn scroll_view(&self) -> &lumina_ui::theme::ScrollViewTheme { self.inner.scroll_view() }
    fn tabs(&self) -> &lumina_ui::theme::TabsTheme { self.inner.tabs() }
    fn toast(&self) -> &lumina_ui::theme::ToastTheme { self.inner.toast() }
    fn toggle(&self) -> &lumina_ui::theme::ToggleTheme { self.inner.toggle() }
    fn radio(&self) -> &lumina_ui::theme::RadioTheme { self.inner.radio() }
    fn progress(&self) -> &lumina_ui::theme::ProgressTheme { self.inner.progress() }
    fn split_view(&self) -> &lumina_ui::theme::SplitViewTheme { self.inner.split_view() }
    fn table(&self) -> &lumina_ui::theme::TableTheme { self.inner.table() }
    fn icon_button(&self) -> &lumina_ui::theme::IconButtonMetrics { self.inner.icon_button() }
}

// =============================================================================
// Application
// =============================================================================

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,

    dark_mode: Signal<bool>,
    manual_theme_override: Signal<bool>,
    last_system_dark: bool,

    // Select state
    selected: Signal<Option<usize>>,
    open: Signal<bool>,

    // Theme knobs
    menu_radius: Signal<f32>,
    menu_border: Signal<f32>,
    item_radius: Signal<f32>,
    highlight_inset: Signal<f32>,

    start_time: Instant,
    needs_rebuild: bool,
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

            dark_mode: Signal::new(ColorScheme::detect().is_dark()),
            manual_theme_override: Signal::new(false),
            last_system_dark: ColorScheme::detect().is_dark(),

            selected: Signal::new(Some(1)),
            open: Signal::new(false),

            menu_radius: Signal::new(8.0),
            menu_border: Signal::new(0.5),
            item_radius: Signal::new(0.0),
            highlight_inset: Signal::new(0.0),

            start_time: Instant::now(),
            needs_rebuild: false,
        }
    }

    fn base_theme(&self) -> Box<dyn Theme> {
        if self.dark_mode.get_untracked() {
            Box::new(ObsidianTheme::new())
        } else {
            Box::new(FrostedTheme::new())
        }
    }

    fn demo_theme(&self) -> DemoTheme {
        DemoTheme::new(
            self.base_theme(),
            self.menu_radius.get_untracked(),
            self.menu_border.get_untracked(),
            self.item_radius.get_untracked(),
            self.highlight_inset.get_untracked(),
        )
    }

    fn build_ui(&self) -> View {
        let theme = self.demo_theme();
        let tc = theme.colors().clone();
        let base = self.base_theme();

        // Title
        let title = label("Select Theme Playground")
            .font_size(20.0)
            .color(tc.text)
            .build();

        let dark = self.dark_mode.get_untracked();
        let theme_btn_label = if dark { "Light Mode" } else { "Dark Mode" };
        let theme_btn = button(theme_btn_label)
            .variant(ButtonVariant::Ghost)
            .theme(&*base)
            .build()
            .on_click({
                let dark_mode = self.dark_mode.clone();
                let manual = self.manual_theme_override.clone();
                move |_: &PointerEvent| {
                    dark_mode.update(|d| *d = !*d);
                    manual.set(true);
                    EventResult::Consume
                }
            });

        let header = hstack([title, spacer().into(), theme_btn])
            .build();

        // The select widget
        let select_widget = select(
            &["Apple", "Banana", "Cherry", "Date", "Elderberry", "Fig"],
            &self.selected,
        )
        .open_signal(&self.open)
        .placeholder("Pick a fruit...")
        .theme(&theme)
        .build();

        let select_section = vstack([
            label("Dropdown").font_size(14.0).color(tc.text).build(),
            select_widget,
        ])
        .gap(8.0)
        .build();

        // Controls
        let controls_label = label("Theme Settings")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let menu_radius_val = self.menu_radius.get_untracked();
        let menu_radius_slider = self.build_slider_row(
            "Menu Corner Radius",
            &format!("{:.0}px", menu_radius_val),
            &self.menu_radius,
            0.0,
            16.0,
            &*base,
            &tc,
        );

        let menu_border_val = self.menu_border.get_untracked();
        let menu_border_slider = self.build_slider_row(
            "Menu Border Width",
            &format!("{:.1}px", menu_border_val),
            &self.menu_border,
            0.0,
            3.0,
            &*base,
            &tc,
        );

        let item_radius_val = self.item_radius.get_untracked();
        let item_radius_slider = self.build_slider_row(
            "Item Radius",
            &format!("{:.0}px", item_radius_val),
            &self.item_radius,
            0.0,
            12.0,
            &*base,
            &tc,
        );

        let inset_val = self.highlight_inset.get_untracked();
        let inset_slider = self.build_slider_row(
            "Highlight Inset",
            &format!("{:.0}px", inset_val),
            &self.highlight_inset,
            0.0,
            12.0,
            &*base,
            &tc,
        );

        // Preset buttons
        let presets_label = label("Presets")
            .font_size(14.0)
            .color(tc.text_secondary)
            .build();

        let preset_default = self.build_preset_button("Default", 8.0, 0.5, 0.0, 0.0, &*base);
        let preset_sharp = self.build_preset_button("Sharp (XFCE)", 0.0, 1.0, 0.0, 0.0, &*base);
        let preset_pill = self.build_preset_button("Pill Inset", 8.0, 0.5, 6.0, 4.0, &*base);
        let preset_rounded = self.build_preset_button("Rounded Items", 12.0, 0.5, 4.0, 0.0, &*base);

        let presets = hstack([preset_default, preset_sharp, preset_pill, preset_rounded])
            .gap(8.0)
            .build();

        // Current values readout
        let info = label(&format!(
            "menu_corner_radius: {:.1}  menu_border_width: {:.1}  item_radius: {:.1}  highlight_inset: {:.1}",
            menu_radius_val, menu_border_val, item_radius_val, inset_val
        ))
        .font_size(11.0)
        .color(tc.text_secondary)
        .build();

        let controls = vstack([
            controls_label,
            menu_radius_slider,
            menu_border_slider,
            item_radius_slider,
            inset_slider,
            presets_label,
            presets,
            info,
        ])
        .gap(12.0)
        .build();

        // Main layout
        let content = vstack([header, select_section, controls])
            .gap(24.0)
            .build();

        View::new()
            .style(
                Style::new()
                    .column()
                    .padding(32.0)
                    .background(tc.background),
            )
            .children(vec![content])
    }

    fn build_slider_row(
        &self,
        name: &str,
        value_text: &str,
        signal: &Signal<f32>,
        min: f32,
        max: f32,
        theme: &dyn Theme,
        tc: &ThemeColors,
    ) -> View {
        let lbl = label(name)
            .font_size(13.0)
            .color(tc.text)
            .build()
            .with_style(|s| s.width(160.0));

        let s = slider(signal)
            .range(min, max)
            .theme(theme)
            .build()
            .with_style(|s| s.width(200.0));

        let val = label(value_text)
            .font_size(12.0)
            .color(tc.text_secondary)
            .build()
            .with_style(|s| s.width(60.0));

        hstack([lbl, s, val]).gap(12.0).build()
    }

    fn build_preset_button(
        &self,
        name: &str,
        radius: f32,
        border: f32,
        item_r: f32,
        inset: f32,
        theme: &dyn Theme,
    ) -> View {
        let mr = self.menu_radius.clone();
        let mb = self.menu_border.clone();
        let ir = self.item_radius.clone();
        let hi = self.highlight_inset.clone();

        button(name)
            .variant(ButtonVariant::Secondary)
            .theme(theme)
            .build()
            .on_click(move |_: &PointerEvent| {
                mr.set(radius);
                mb.set(border);
                ir.set(item_r);
                hi.set(inset);
                EventResult::Consume
            })
    }

    fn rebuild_ui(&mut self) {
        let view = self.build_ui();

        if let Some(ref mut existing_tree) = self.view_tree {
            if let Err(e) = existing_tree.set_root(view) {
                eprintln!("Failed to set root: {e}");
                return;
            }
        } else {
            let mut new_tree = match ViewTree::new(view) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Failed to create ViewTree: {e}");
                    return;
                }
            };
            new_tree.set_overlay_resolver(Some(Box::new(
                lumina_ui::overlay::StandardResolver::new(),
            )));
            self.view_tree = Some(new_tree);
        }

        self.needs_rebuild = false;
    }

    fn check_state_changes(&mut self) {
        let sel = self.selected.get_untracked();
        let open = self.open.get_untracked();
        let dark = self.dark_mode.get_untracked();
        let mr = (self.menu_radius.get_untracked() * 10.0) as u32;
        let mb = (self.menu_border.get_untracked() * 10.0) as u32;
        let ir = (self.item_radius.get_untracked() * 10.0) as u32;
        let hi = (self.highlight_inset.get_untracked() * 10.0) as u32;

        use std::cell::Cell;
        thread_local! {
            static LAST: Cell<(Option<usize>, bool, bool, u32, u32, u32, u32)> =
                Cell::new((None, false, false, 0, 0, 0, 0));
        }

        LAST.with(|last| {
            let prev = last.get();
            let curr = (sel, open, dark, mr, mb, ir, hi);
            if prev != curr {
                last.set(curr);
                self.needs_rebuild = true;
            }
        });
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let (renderer, window) = pollster::block_on(Renderer::create_window(
            Window::default_attributes()
                .with_title("Select Theme Playground")
                .with_inner_size(LogicalSize::new(700, 500))
                .with_min_inner_size(LogicalSize::new(500, 400)),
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

        println!("Select Theme Playground");
        println!("=======================");
        println!("  D: Toggle dark/light mode");
        println!("  Q/Escape: Quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            renderer.dispatch_event(tree, &event);

            let system_dark = renderer.color_scheme().is_dark();
            if system_dark != self.last_system_dark {
                self.last_system_dark = system_dark;
                self.manual_theme_override.set(false);
                self.dark_mode.set(system_dark);
                self.needs_rebuild = true;
            } else if !self.manual_theme_override.get_untracked()
                && self.dark_mode.get_untracked() != system_dark
            {
                self.dark_mode.set(system_dark);
                self.needs_rebuild = true;
            }
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape | KeyCode::KeyQ) => event_loop.exit(),
                    PhysicalKey::Code(KeyCode::KeyD) => {
                        self.dark_mode.update(|d| *d = !*d);
                        self.manual_theme_override.set(true);
                        self.needs_rebuild = true;
                    }
                    _ => {}
                }
            }

            WindowEvent::Resized(_) => {
                self.rebuild_ui();
            }

            WindowEvent::RedrawRequested => {
                self.check_state_changes();

                if self.needs_rebuild {
                    self.rebuild_ui();
                }

                let Some(renderer) = &mut self.renderer else { return };
                let Some(tree) = &mut self.view_tree else { return };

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
}

fn main() {
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop failed");
}
