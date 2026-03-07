//! Phase 3.9 Widgets Demo
//!
//! Demonstrates all new builder-critical widgets:
//! - Tabs: horizontal tab bar with active indicator
//! - Select: dropdown trigger with option list
//! - Toast: notification variants with accent bars
//! - Tree View: collapsible hierarchical list
//! - Color Picker: 2D saturation-value area with hue bar
//!
//! # Running
//!
//! ```bash
//! cargo run --example widgets_demo
//! ```

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use lumina::{Color, Engine, EventResult, PointerEvent, Renderer, Signal, Style, View, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme};
use lumina_ui::widgets::{
    button, color_picker, select, tabs, toast, tree_view, ButtonVariant, ToastVariant, TreeNode,
};
use lumina_ui::Hsv;
use lumina_ui::{frosted_palette, obsidian_palette};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

// =============================================================================
// Sample Data
// =============================================================================

fn sample_tree() -> Vec<TreeNode<String>> {
    vec![
        TreeNode::new(0, "src".to_string()).children(vec![
            TreeNode::new(1, "widgets".to_string()).children(vec![
                TreeNode::leaf(2, "button.rs".to_string()),
                TreeNode::leaf(3, "tabs.rs".to_string()),
                TreeNode::leaf(4, "select.rs".to_string()),
                TreeNode::leaf(5, "toast.rs".to_string()),
                TreeNode::leaf(6, "tree_view.rs".to_string()),
                TreeNode::leaf(7, "color_picker.rs".to_string()),
            ]),
            TreeNode::new(8, "theme".to_string()).children(vec![
                TreeNode::leaf(9, "frosted.rs".to_string()),
                TreeNode::leaf(10, "obsidian.rs".to_string()),
            ]),
            TreeNode::leaf(11, "lib.rs".to_string()),
        ]),
        TreeNode::new(12, "examples".to_string()).children(vec![
            TreeNode::leaf(13, "widgets_demo.rs".to_string()),
        ]),
    ]
}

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

    // Widget state
    active_tab: Signal<usize>,
    selected_size: Signal<Option<usize>>,
    selected_color: Signal<Option<usize>>,
    picker_hsv: Signal<Hsv>,
    picker_color: Signal<Color>,
    tree_expanded: Signal<HashSet<u64>>,
    tree_selected: Signal<Option<u64>>,
    toast_shown: Signal<Option<ToastVariant>>,

    // Rebuild tracking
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

            dark_mode: Signal::new(false),

            active_tab: Signal::new(0),
            selected_size: Signal::new(Some(1)),
            selected_color: Signal::new(None),
            picker_hsv: Signal::new(Hsv::from_color(Color::from_rgb(0.0, 0.4, 1.0))),
            picker_color: Signal::new(Color::from_rgb(0.0, 0.4, 1.0)),
            tree_expanded: Signal::new({
                let mut set = HashSet::new();
                set.insert(0);
                set.insert(1);
                set.insert(8);
                set.insert(12);
                set
            }),
            tree_selected: Signal::new(None),
            toast_shown: Signal::new(None),

            start_time: Instant::now(),
            needs_rebuild: false,
        }
    }

    fn theme(&self) -> Box<dyn Theme> {
        if self.dark_mode.get_untracked() {
            Box::new(ObsidianTheme::new())
        } else {
            Box::new(FrostedTheme::new())
        }
    }

    fn build_ui(&self) -> View {
        let dark = self.dark_mode.get_untracked();
        let theme = self.theme();
        let tc = theme.colors();

        let active_tab = self.active_tab.get_untracked();

        // Header
        let title = label("Phase 3.9: Builder-Critical Widgets")
            .font_size(22.0)
            .color(tc.text)
            .build();

        let theme_btn_label = if dark { "Light Mode" } else { "Dark Mode" };
        let theme_btn = button(theme_btn_label)
            .variant(ButtonVariant::Ghost)
            .theme(&*theme)
            .build()
            .on_click({
                let dark_mode = self.dark_mode.clone();
                move |_: &PointerEvent| {
                    dark_mode.update(|d| *d = !*d);
                    EventResult::Consume
                }
            });

        let header = hstack([title, spacer().into(), theme_btn])
            .padding(0.0)
            .build();

        // Tabs
        let tab_labels = ["Tabs & Select", "Toast", "Tree View", "Color Picker"];
        // Tab navigation using button bar (tabs widget is shown in the panel)
        let tab_bar = self.build_tab_bar_with_clicks(&tab_labels, active_tab, &*theme);

        // Tab content
        let content = match active_tab {
            0 => self.build_tabs_select_panel(&*theme),
            1 => self.build_toast_panel(&*theme),
            2 => self.build_tree_panel(&*theme),
            3 => self.build_color_picker_panel(&*theme),
            _ => View::new(),
        };

        vstack([header, tab_bar, content])
            .gap(16.0)
            .padding(24.0)
            .build()
    }

    fn build_tab_bar_with_clicks(&self, labels: &[&str], active: usize, theme: &dyn Theme) -> View {
        let mut tab_views: Vec<View> = Vec::new();

        for (i, &lbl) in labels.iter().enumerate() {
            let tab_btn = button(lbl)
                .variant(if i == active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                })
                .theme(theme)
                .build()
                .on_click({
                    let active_tab = self.active_tab.clone();
                    move |_: &PointerEvent| {
                        active_tab.set(i);
                        EventResult::Consume
                    }
                });
            tab_views.push(tab_btn);
        }

        hstack(tab_views).gap(4.0).build()
    }

    fn build_tabs_select_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        // Tabs widget demonstration
        let tabs_section = {
            let section_label = label("Tabs Widget")
                .font_size(16.0)
                .color(tc.text)
                .build();

            let tabs_demo = tabs(&["General", "Appearance", "Advanced", "About"], 1)
                .theme(theme)
                .build();

            let tabs_focused = tabs(&["Files", "Edit", "View"], 0)
                .theme(theme)
                .focused_tab(0)
                .build();

            vstack([
                section_label,
                tabs_demo,
                label("With focus ring:")
                    .font_size(12.0)
                    .color(tc.text_secondary)
                    .build(),
                tabs_focused,
            ])
            .gap(8.0)
            .build()
        };

        // Select widget demonstration
        let select_section = {
            let section_label = label("Select Widget")
                .font_size(16.0)
                .color(tc.text)
                .build();

            let selected_size = self.selected_size.get_untracked();
            let selected_color = self.selected_color.get_untracked();

            let size_select = select(&["Small", "Medium", "Large", "Extra Large"], selected_size)
                .theme(theme)
                .build()
                .on_click({
                    let sig = self.selected_size.clone();
                    move |_: &PointerEvent| {
                        // Cycle through options for demo purposes
                        let current = sig.get_untracked().unwrap_or(0);
                        let next = (current + 1) % 4;
                        sig.set(Some(next));
                        EventResult::Consume
                    }
                });

            let color_select = select(&["Red", "Green", "Blue", "Yellow"], selected_color)
                .placeholder("Pick a color...")
                .theme(theme)
                .build()
                .on_click({
                    let sig = self.selected_color.clone();
                    move |_: &PointerEvent| {
                        let current = sig.get_untracked().map(|v| v + 1).unwrap_or(0);
                        sig.set(Some(current % 4));
                        EventResult::Consume
                    }
                });

            let disabled_select = select(&["Can't touch this"], Some(0))
                .theme(theme)
                .disabled(true)
                .build();

            let open_select = select(&["Alpha", "Beta", "Gamma"], Some(1))
                .theme(theme)
                .open(true)
                .build();

            vstack([
                section_label,
                hstack([
                    vstack([
                        label("Size:").font_size(12.0).color(tc.text_secondary).build(),
                        size_select,
                    ]).gap(4.0).build(),
                    vstack([
                        label("Color:").font_size(12.0).color(tc.text_secondary).build(),
                        color_select,
                    ]).gap(4.0).build(),
                    vstack([
                        label("Disabled:").font_size(12.0).color(tc.text_secondary).build(),
                        disabled_select,
                    ]).gap(4.0).build(),
                ]).gap(16.0).build(),
                label("Open state:").font_size(12.0).color(tc.text_secondary).build(),
                open_select,
            ])
            .gap(8.0)
            .build()
        };

        vstack([tabs_section, select_section])
            .gap(24.0)
            .build()
    }

    fn build_toast_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        let section_label = label("Toast Variants")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let info = toast("Processing your request...")
            .variant(ToastVariant::Info)
            .theme(theme)
            .build();

        let success = toast("File saved successfully")
            .variant(ToastVariant::Success)
            .theme(theme)
            .action("Undo")
            .build();

        let warning = toast("Disk space running low (2.1 GB remaining)")
            .variant(ToastVariant::Warning)
            .theme(theme)
            .build();

        let error = toast("Upload failed: connection timed out")
            .variant(ToastVariant::Error)
            .theme(theme)
            .action("Retry")
            .build();

        // Toast trigger buttons
        let trigger_label = label("Click to show toast:")
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        let btn_info = button("Info")
            .variant(ButtonVariant::Secondary)
            .theme(theme)
            .build()
            .on_click({
                let sig = self.toast_shown.clone();
                move |_: &PointerEvent| {
                    sig.set(Some(ToastVariant::Info));
                    EventResult::Consume
                }
            });
        let btn_success = button("Success")
            .variant(ButtonVariant::Primary)
            .theme(theme)
            .build()
            .on_click({
                let sig = self.toast_shown.clone();
                move |_: &PointerEvent| {
                    sig.set(Some(ToastVariant::Success));
                    EventResult::Consume
                }
            });
        let btn_warn = button("Warning")
            .variant(ButtonVariant::Secondary)
            .theme(theme)
            .build()
            .on_click({
                let sig = self.toast_shown.clone();
                move |_: &PointerEvent| {
                    sig.set(Some(ToastVariant::Warning));
                    EventResult::Consume
                }
            });
        let btn_err = button("Error")
            .variant(ButtonVariant::Danger)
            .theme(theme)
            .build()
            .on_click({
                let sig = self.toast_shown.clone();
                move |_: &PointerEvent| {
                    sig.set(Some(ToastVariant::Error));
                    EventResult::Consume
                }
            });

        let buttons = hstack([btn_info, btn_success, btn_warn, btn_err])
            .gap(8.0)
            .build();

        // Show the active toast if set
        let mut children: Vec<View> = vec![
            section_label,
            info,
            success,
            warning,
            error,
            spacer().min(8.0).into(),
            trigger_label,
            buttons,
        ];

        if let Some(variant) = self.toast_shown.get_untracked() {
            let msg = match variant {
                ToastVariant::Info => "This is an info notification",
                ToastVariant::Success => "Operation completed!",
                ToastVariant::Warning => "Please check your settings",
                ToastVariant::Error => "Something went wrong",
            };
            let active_toast = toast(msg)
                .variant(variant)
                .theme(theme)
                .action("Dismiss")
                .on_action({
                    let sig = self.toast_shown.clone();
                    move |_: &PointerEvent| {
                        sig.set(None);
                        EventResult::Consume
                    }
                })
                .build();
            children.push(
                label("Active:").font_size(12.0).color(tc.text_secondary).build(),
            );
            children.push(active_toast);
        }

        vstack(children).gap(8.0).build()
    }

    fn build_tree_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        let section_label = label("Tree View")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let description = label("Click rows to expand/collapse and select nodes")
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        let nodes = sample_tree();
        let selected = self.tree_selected.get_untracked();

        let mut tree_builder = tree_view(&nodes, {
            let text_color = tc.text;
            move |data: &String, _depth| {
                let is_file = data.ends_with(".rs");
                let icon = if is_file { "\u{1F4C4} " } else { "\u{1F4C1} " };
                View::new()
                    .text(&format!("{}{}", icon, data))
                    .font_size(13.0)
                    .text_color(text_color)
            }
        })
        .expanded_signal(self.tree_expanded.clone())
        .on_select({
            let sig = self.tree_selected.clone();
            move |id| { sig.set(Some(id)); }
        })
        .theme(theme);

        if let Some(id) = selected {
            tree_builder = tree_builder.selected(id);
        }

        let tree = tree_builder.build();

        let selection_label = if let Some(id) = selected {
            format!("Selected node: {}", id)
        } else {
            "Click a row to select".to_string()
        };
        let sel_display = label(&selection_label)
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        vstack([section_label, description, tree, sel_display])
            .gap(8.0)
            .build()
    }

    fn build_color_picker_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        let section_label = label("Color Picker")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let description = label("Drag on the area and hue bar to pick a color")
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        let hsv = self.picker_hsv.get_untracked();
        let current_color = hsv.to_color();

        let picker = color_picker(current_color)
            .theme(theme)
            .swatch_size(32.0)
            .signal(self.picker_hsv.clone())
            .on_change({
                let sig = self.picker_color.clone();
                move |c| { sig.set(c); }
            })
            .build();

        // Preset color buttons
        let presets_label = label("Presets:")
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        let preset_colors = [
            ("Red", Color::from_rgb(1.0, 0.2, 0.2)),
            ("Orange", Color::from_rgb(1.0, 0.6, 0.0)),
            ("Green", Color::from_rgb(0.2, 0.8, 0.4)),
            ("Blue", Color::from_rgb(0.0, 0.4, 1.0)),
            ("Purple", Color::from_rgb(0.6, 0.2, 0.8)),
        ];

        let mut preset_btns: Vec<View> = Vec::new();
        for (name, color) in &preset_colors {
            let swatch = View::new().style(
                Style::new()
                    .size(24.0, 24.0)
                    .background(*color)
                    .corner_radius(4.0),
            );

            let btn = hstack([
                swatch,
                label(*name).font_size(12.0).color(tc.text).build(),
            ])
            .gap(6.0)
            .build()
            .on_click({
                let hsv_sig = self.picker_hsv.clone();
                let color_sig = self.picker_color.clone();
                let c = *color;
                move |_: &PointerEvent| {
                    hsv_sig.set(Hsv::from_color(c));
                    color_sig.set(c);
                    EventResult::Consume
                }
            });
            preset_btns.push(btn);
        }

        let presets = hstack(preset_btns).gap(12.0).build();

        // Show current color info
        let hex = hsv.to_hex_string();
        let info = label(&format!(
            "Current: {}  |  H: {:.0}°  S: {:.0}%  V: {:.0}%",
            hex,
            hsv.h,
            hsv.s * 100.0,
            hsv.v * 100.0,
        ))
        .font_size(12.0)
        .color(tc.text_secondary)
        .build();

        vstack([
            section_label,
            description,
            picker,
            presets_label,
            presets,
            info,
        ])
        .gap(12.0)
        .build()
    }

    fn rebuild_ui(&mut self) {
        let view = self.build_ui();

        if let Some(ref mut existing_tree) = self.view_tree {
            if let Err(e) = existing_tree.set_root(view) {
                eprintln!("Failed to set root: {e}");
                return;
            }
        } else {
            let new_tree = match ViewTree::new(view) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Failed to create ViewTree: {e}");
                    return;
                }
            };
            self.view_tree = Some(new_tree);
        }

        self.needs_rebuild = false;
    }

    fn check_state_changes(&mut self) {
        // Simple dirty-check: hash all signal state and compare
        let tab = self.active_tab.get_untracked();
        let size = self.selected_size.get_untracked();
        let color_sel = self.selected_color.get_untracked();
        let dark = self.dark_mode.get_untracked();
        let tree_sel = self.tree_selected.get_untracked();
        let tree_exp_len = self.tree_expanded.get_untracked().len();
        let toast_v = self.toast_shown.get_untracked();
        let hsv = self.picker_hsv.get_untracked();

        // Encode state into comparable bits
        let toast_key = toast_v.is_some();
        let hsl_bits = ((hsv.h * 10.0) as u64) << 20
            | ((hsv.s * 1000.0) as u64) << 10
            | (hsv.v * 1000.0) as u64;

        use std::cell::Cell;
        thread_local! {
            static LAST: Cell<(usize, Option<usize>, Option<usize>, bool, Option<u64>, usize, bool, u64)> =
                Cell::new((999, None, None, false, None, 999, false, 0));
        }

        LAST.with(|last| {
            let prev = last.get();
            let curr = (tab, size, color_sel, dark, tree_sel, tree_exp_len, toast_key, hsl_bits);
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

        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Lumina UI — Phase 3.9 Widgets Demo")
                        .with_inner_size(LogicalSize::new(900, 700))
                        .with_min_inner_size(LogicalSize::new(600, 400)),
                )
                .expect("Failed to create window"),
        );

        let size = window.inner_size();
        let mut renderer = pollster::block_on(Renderer::from_arc_window(
            window.clone(),
            size.width,
            size.height,
            event_loop,
        ))
        .expect("Failed to create renderer");

        renderer.set_scale_factor(window.scale_factor() as f32);

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.start_time = Instant::now();
        self.rebuild_ui();

        println!("Lumina UI — Phase 3.9 Widgets Demo");
        println!("===================================");
        println!();
        println!("Controls:");
        println!("  Click tabs/buttons to interact");
        println!("  D: Toggle dark/light mode");
        println!("  1-4: Switch tab panels");
        println!("  Q/Escape: Quit");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            renderer.dispatch_event(tree, &event);
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if !pressed {
                    return;
                }

                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape | KeyCode::KeyQ) => {
                        event_loop.exit();
                    }
                    PhysicalKey::Code(KeyCode::KeyD) => {
                        self.dark_mode.update(|d| *d = !*d);
                        self.needs_rebuild = true;
                    }
                    PhysicalKey::Code(KeyCode::Digit1) => {
                        self.active_tab.set(0);
                    }
                    PhysicalKey::Code(KeyCode::Digit2) => {
                        self.active_tab.set(1);
                    }
                    PhysicalKey::Code(KeyCode::Digit3) => {
                        self.active_tab.set(2);
                    }
                    PhysicalKey::Code(KeyCode::Digit4) => {
                        self.active_tab.set(3);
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
