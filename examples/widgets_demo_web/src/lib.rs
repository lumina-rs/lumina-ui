//! Lumina UI Widgets Demo — WASM build
//!
//! Browser-compatible version of the Phase 3.9 widgets demo.
//!
//! # Building
//!
//! ```bash
//! cd examples/widgets_demo_web
//! trunk serve
//! ```

#![cfg(target_arch = "wasm32")]

use std::collections::HashSet;
use std::rc::Rc;
use std::cell::RefCell;
use std::sync::Arc;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use lumina::{Color, ColorScheme, Engine, EventResult, PointerEvent, Renderer, Signal, Style, View, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme};
use lumina_ui::widgets::{
    button, color_picker, select, select_static, tabs, toast, tree_view, ButtonVariant,
    ToastVariant, TreeNode,
};
use lumina_ui::Hsv;
use lumina_ui::{frosted_palette, obsidian_palette};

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
// Render State (created asynchronously after GPU init)
// =============================================================================

struct RenderState {
    renderer: Renderer<'static>,
    engine: Engine,
    view_tree: Option<ViewTree>,
}

// =============================================================================
// Application
// =============================================================================

struct App {
    window: Option<Arc<Window>>,
    render: Rc<RefCell<Option<RenderState>>>,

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
    init_started: bool,
}

impl App {
    fn new(render: Rc<RefCell<Option<RenderState>>>) -> Self {
        Self {
            window: None,
            render,
            dark_mode: Signal::new(ColorScheme::detect().is_dark()),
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
            init_started: false,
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

        let tab_bar = tabs(
            &["Tabs & Select", "Toast", "Tree View", "Color Picker"],
            &self.active_tab,
        )
        .theme(&*theme)
        .build();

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

    fn build_tabs_select_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        let tabs_section = {
            let section_label = label("Tabs Widget")
                .font_size(16.0)
                .color(tc.text)
                .build();

            let demo_tab = Signal::new(1usize);
            let tabs_demo = tabs(&["General", "Appearance", "Advanced", "About"], &demo_tab)
                .theme(theme)
                .build();

            let focused_tab = Signal::new(0usize);
            let tabs_focused = tabs(&["Files", "Edit", "View"], &focused_tab)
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

        let select_section = {
            let section_label = label("Select Widget")
                .font_size(16.0)
                .color(tc.text)
                .build();

            let size_select = select(
                &["Small", "Medium", "Large", "Extra Large"],
                &self.selected_size,
            )
            .theme(theme)
            .build();

            let color_select = select(
                &["Red", "Green", "Blue", "Yellow"],
                &self.selected_color,
            )
            .placeholder("Pick a color...")
            .theme(theme)
            .build();

            let disabled_select = select_static(&["Can't touch this"], Some(0))
                .theme(theme)
                .disabled(true)
                .build();

            let open_select = select_static(&["Alpha", "Beta", "Gamma"], Some(1))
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
            .dismissible(true)
            .build();

        let success = toast("File saved successfully")
            .variant(ToastVariant::Success)
            .theme(theme)
            .action("Undo")
            .build();

        let warning = toast("Disk space running low (2.1 GB remaining)")
            .variant(ToastVariant::Warning)
            .theme(theme)
            .dismissible(true)
            .build();

        let error = toast("Upload failed: connection timed out")
            .variant(ToastVariant::Error)
            .theme(theme)
            .action("Retry")
            .dismissible(true)
            .build();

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
                .dismissible(true)
                .on_dismiss({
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
        .a11y_label(|data: &String| data.clone())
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

        let hex = hsv.to_hex_string();
        let info = label(&format!(
            "Current: {}  |  H: {:.0}\u{00B0}  S: {:.0}%  V: {:.0}%",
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
        let mut render = self.render.borrow_mut();
        let Some(rs) = render.as_mut() else { return };

        if let Some(ref mut existing_tree) = rs.view_tree {
            if let Err(e) = existing_tree.set_root(view) {
                web_sys::console::error_1(&format!("Failed to set root: {e}").into());
                return;
            }
        } else {
            match ViewTree::new(view) {
                Ok(t) => rs.view_tree = Some(t),
                Err(e) => {
                    web_sys::console::error_1(&format!("Failed to create ViewTree: {e}").into());
                    return;
                }
            }
        }

        self.needs_rebuild = false;
    }

    fn check_state_changes(&mut self) {
        let tab = self.active_tab.get_untracked();
        let size = self.selected_size.get_untracked();
        let color_sel = self.selected_color.get_untracked();
        let dark = self.dark_mode.get_untracked();
        let tree_sel = self.tree_selected.get_untracked();
        let tree_exp_len = self.tree_expanded.get_untracked().len();
        let toast_v = self.toast_shown.get_untracked();
        let hsv = self.picker_hsv.get_untracked();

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
        if self.init_started {
            return;
        }
        self.init_started = true;

        use winit::platform::web::WindowAttributesExtWebSys;
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Lumina UI \u{2014} Widgets Demo")
                        .with_inner_size(LogicalSize::new(900, 700))
                        .with_min_inner_size(LogicalSize::new(600, 400))
                        .with_append(true),
                )
                .expect("Failed to create window"),
        );

        self.window = Some(window.clone());

        // Spawn async GPU initialization
        let render_ref = self.render.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let scale = window.scale_factor() as f32;

            // On WASM, winit's inner_size() returns 0x0 before layout.
            // Query the browser viewport directly for the real size.
            let (w, h) = {
                let size = window.inner_size();
                if size.width > 0 && size.height > 0 {
                    (size.width, size.height)
                } else if let Some(win) = web_sys::window() {
                    let dpr = win.device_pixel_ratio();
                    let vw = win.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(900.0);
                    let vh = win.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(700.0);
                    ((vw * dpr) as u32, (vh * dpr) as u32)
                } else {
                    (900, 700)
                }
            };

            match Renderer::new(window.clone(), w, h).await {
                Ok(mut renderer) => {
                    renderer.set_scale_factor(scale);
                    renderer.set_window(window.clone());
                    *render_ref.borrow_mut() = Some(RenderState {
                        renderer,
                        engine: Engine::new(240),
                        view_tree: None,
                    });
                    // Size canvas to fill viewport and hide loading overlay
                    if let Some(win) = web_sys::window() {
                        if let Some(doc) = win.document() {
                            if let Some(el) = doc.get_element_by_id("loading") {
                                let _ = el.remove();
                            }
                            // Set canvas CSS size to fill the viewport (logical pixels)
                            if let Some(canvas) = doc.query_selector("canvas").ok().flatten() {
                                let style = canvas.unchecked_ref::<web_sys::HtmlElement>().style();
                                let _ = style.set_property("width", "100vw");
                                let _ = style.set_property("height", "100vh");
                            }
                        }
                    }
                    window.request_redraw();
                }
                Err(e) => {
                    web_sys::console::error_1(
                        &format!("Failed to create renderer: {e:?}").into(),
                    );
                }
            }
        });

        self.start_time = Instant::now();
        self.needs_rebuild = true;

    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        {
            let mut render = self.render.borrow_mut();
            if let Some(rs) = render.as_mut() {
                // Always let the renderer handle window events (resize, scale factor)
                rs.renderer.handle_window_event(&event);

                if let Some(tree) = rs.view_tree.as_mut() {
                    rs.renderer.dispatch_event(tree, &event);
                }

                // Sync theme with OS
                let system_dark = rs.renderer.color_scheme().is_dark();
                if self.dark_mode.get_untracked() != system_dark {
                    self.dark_mode.set(system_dark);
                    self.needs_rebuild = true;
                }
            }
        }

        match event {
            WindowEvent::CloseRequested => {} // No-op on WASM (browser manages lifecycle)

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyD) => {
                        self.dark_mode.update(|d| *d = !*d);
                        self.needs_rebuild = true;
                    }
                    PhysicalKey::Code(KeyCode::Digit1) => self.active_tab.set(0),
                    PhysicalKey::Code(KeyCode::Digit2) => self.active_tab.set(1),
                    PhysicalKey::Code(KeyCode::Digit3) => self.active_tab.set(2),
                    PhysicalKey::Code(KeyCode::Digit4) => self.active_tab.set(3),
                    _ => {}
                }
            }

            WindowEvent::Resized(_) => {
                self.needs_rebuild = true;
            }

            WindowEvent::RedrawRequested => {
                self.check_state_changes();

                if self.needs_rebuild {
                    self.rebuild_ui();
                }

                let mut render = self.render.borrow_mut();
                let Some(rs) = render.as_mut() else { return };
                let Some(tree) = rs.view_tree.as_mut() else { return };

                rs.engine.update_timing();
                while rs.engine.consume_tick() {
                    rs.engine.tick_animations(rs.renderer.interaction_state_mut());
                    tree.update_overlay_animations(rs.engine.tick_rate().as_secs_f32());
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

                let result = rs.renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.animated_view_tree(tree).present());

                match result {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => web_sys::console::error_1(&format!("Render error: {e}").into()),
                    Err(e) => web_sys::console::error_1(&format!("Frame error: {e}").into()),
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

#[wasm_bindgen(start)]
pub fn main() {
    console_error_panic_hook::set_once();

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let render = Rc::new(RefCell::new(None));
    let app = App::new(render);

    use winit::platform::web::EventLoopExtWebSys;
    event_loop.spawn_app(app);
}
