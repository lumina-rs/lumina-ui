//! Lumina UI Widgets Demo
//!
//! Demonstrates interactive widgets:
//! - Tabs: horizontal tab bar with active indicator
//! - Select: dropdown trigger with option list
//! - Toast: notification variants with accent bars
//! - Tree View: collapsible hierarchical list
//! - Color Picker: 2D saturation-value area with hue bar
//! - Menu: standalone menus, menu bar with dropdown menus, and context menus
//! - Form Controls: toggle, radio group, progress, text area, number input
//! - Table: multi-column data grid with selection, sorting, and column resize
//!
//! # Running
//!
//! ```bash
//! cargo run --example widgets_demo
//! ```

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use lumina::{AlignItems, Color, ColorScheme, Dimension, Engine, FlexDirection, Renderer, Signal, Style, View, ViewTree};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{DefaultTheme, FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::widgets::{
    button, color_picker, confirm_dialog, alert_dialog, input_dialog,
    menu, menu_bar, menu_bar_item, menu_item, menu_section, menu_separator,
    number_input, progress_bar, radio_group, select, select_static, spinner, split_view, table,
    tabs, text_area, toast, toggle, toggle_knob_key, tree_view, ButtonVariant, SelectionState,
    ScrollState, SortDirection, TableColumn, TextFieldState, ToastVariant, TreeNode,
};
use lumina_ui::{Hsv, Modal, WidgetIcons};
use lumina_ui::ContextMenu;

#[cfg(feature = "inspector")]
use lumina::Inspector;
#[cfg(feature = "inspector")]
use lumina_ui::InspectorPanel;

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

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,

    // Theme (0 = Default, 1 = Frosted, 2 = Obsidian)
    theme_index: Signal<usize>,

    // Widget state
    active_tab: Signal<usize>,
    selected_size: Signal<Option<usize>>,
    selected_color: Signal<Option<usize>>,
    size_open: Signal<bool>,
    color_open: Signal<bool>,
    picker_hsv: Signal<Hsv>,
    picker_color: Signal<Color>,
    tree_expanded: Signal<HashSet<u64>>,
    tree_selected: Signal<Option<u64>>,
    toast_shown: Signal<Option<ToastVariant>>,

    // Form Controls state
    toggle_wifi: Signal<bool>,
    toggle_dark: Signal<bool>,
    toggle_notifications: Signal<bool>,
    radio_selection: Signal<usize>,
    radio_horizontal: Signal<usize>,
    progress_value: Signal<f32>,
    text_area_state: TextFieldState,
    number_value: Signal<f32>,
    number_quantity: Signal<f32>,

    // Table state
    table_selection: Signal<SelectionState>,
    table_scroll: Signal<ScrollState>,
    table_sort_col: Signal<Option<usize>>,
    table_sort_dir: Signal<Option<SortDirection>>,
    table_col_widths: Signal<Vec<f32>>,

    // Split View state
    split_ratio: Signal<f32>,
    split_v_ratio: Signal<f32>,

    // Dialog state
    show_confirm: Signal<bool>,
    show_danger: Signal<bool>,
    show_alert: Signal<bool>,
    show_input: Signal<bool>,
    dialog_input_state: TextFieldState,

    // Icons
    widget_icons: Option<WidgetIcons>,

    // Inspector panel (Tier 2)
    #[cfg(feature = "inspector")]
    inspector: Inspector,
    #[cfg(feature = "inspector")]
    inspector_panel: InspectorPanel,
    #[cfg(feature = "inspector")]
    cursor_pos: (f32, f32),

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

            #[cfg(feature = "devtools")]
            devtools: None,

            theme_index: Signal::new(if ColorScheme::detect().is_dark() { 2 } else { 1 }),

            active_tab: Signal::new(0),
            selected_size: Signal::new(Some(1)),
            selected_color: Signal::new(None),
            size_open: Signal::new(false),
            color_open: Signal::new(false),
            picker_hsv: Signal::new(Hsv::from_color(Color::srgb(0.0, 0.4, 1.0))),
            picker_color: Signal::new(Color::srgb(0.0, 0.4, 1.0)),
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

            toggle_wifi: Signal::new(true),
            toggle_dark: Signal::new(false),
            toggle_notifications: Signal::new(true),
            radio_selection: Signal::new(0),
            radio_horizontal: Signal::new(1),
            progress_value: Signal::new(0.65),
            text_area_state: TextFieldState::new("Hello, world!\nThis is a multi-line text area.\n\nType here to edit."),
            number_value: Signal::new(42.0),
            number_quantity: Signal::new(1.0),

            table_selection: Signal::new(SelectionState::new()),
            table_scroll: Signal::new(ScrollState::new()),
            table_sort_col: Signal::new(None),
            table_sort_dir: Signal::new(None),
            table_col_widths: Signal::new(vec![160.0, 120.0, 130.0, 100.0]),

            split_ratio: Signal::new(0.35),
            split_v_ratio: Signal::new(0.5),

            show_confirm: Signal::new(false),
            show_danger: Signal::new(false),
            show_alert: Signal::new(false),
            show_input: Signal::new(false),
            dialog_input_state: TextFieldState::new("untitled.rs"),

            widget_icons: None,

            #[cfg(feature = "inspector")]
            inspector: Inspector::new(),
            #[cfg(feature = "inspector")]
            inspector_panel: InspectorPanel::new(),
            #[cfg(feature = "inspector")]
            cursor_pos: (0.0, 0.0),

            start_time: Instant::now(),
            needs_rebuild: false,
        }
    }

    const THEME_NAMES: [&str; 3] = ["Default", "Frosted", "Obsidian"];

    fn theme(&self) -> Box<dyn Theme> {
        match (self.theme_index.get_untracked(), self.widget_icons) {
            (0, Some(icons)) => Box::new(DefaultTheme::new().with_widget_icons(icons)),
            (0, None) => Box::new(DefaultTheme::new()),
            (2, Some(icons)) => Box::new(ObsidianTheme::new().with_widget_icons(icons)),
            (2, None) => Box::new(ObsidianTheme::new()),
            (_, Some(icons)) => Box::new(FrostedTheme::new().with_widget_icons(icons)),
            (_, None) => Box::new(FrostedTheme::new()),
        }
    }

    fn build_ui(&self) -> View {
        let theme = self.theme();
        let tc = theme.colors();
        let theme_idx = self.theme_index.get_untracked();

        let active_tab = self.active_tab.get_untracked();

        // Header
        let title = label("Lumina UI Widgets Demo")
            .font_size(22.0)
            .color(tc.text)
            .build();

        let theme_name = Self::THEME_NAMES[theme_idx];
        let theme_btn = button(&format!("Theme: {theme_name}"))
            .variant(ButtonVariant::Ghost)
            .theme(&*theme)
            .build()
            .on_click({
                let idx = self.theme_index.clone();
                move || {
                    idx.update(|i| *i = (*i + 1) % 3);
                }
            });

        let header = hstack([title, spacer().into(), theme_btn])
            .padding(0.0)
            .build();

        // Tab bar — using the actual tabs widget with Signal binding
        let tab_bar = tabs(
            &["Tabs & Select", "Toast", "Tree View", "Color Picker", "Menu", "Form Controls", "Split View", "Table", "Dialog"],
            &self.active_tab,
        )
        .theme(&*theme)
        .build();

        // Tab content
        let content = match active_tab {
            0 => self.build_tabs_select_panel(&*theme),
            1 => self.build_toast_panel(&*theme),
            2 => self.build_tree_panel(&*theme),
            3 => self.build_color_picker_panel(&*theme),
            4 => self.build_menu_panel(&*theme),
            5 => self.build_form_controls_panel(&*theme),
            6 => self.build_split_view_panel(&*theme),
            7 => self.build_table_panel(&*theme),
            8 => self.build_dialog_panel(&*theme),
            _ => View::new(),
        };

        // Wrap tab content in a surface card
        let content_card = View::new()
            .style(
                Style::new()
                    .flex_direction(FlexDirection::Column)
                    .background(tc.surface)
                    .corner_radius(12.0)
                    .border(1.0, tc.border)
                    .padding(20.0)
                    .flex_grow(1.0),
            )
            .children(vec![content]);

        // Inner column capped at 720px
        let inner = View::new()
            .with_style(|s| {
                let mut s = s
                    .flex_direction(FlexDirection::Column)
                    .width_percent(100.0)
                    .flex_grow(1.0)
                    .gap(16.0);
                s.max_width = Dimension::Px(720.0);
                s
            })
            .children(vec![header, tab_bar, content_card]);

        // Outer container: fills window, centers content horizontally
        View::new()
            .style(
                Style::new()
                    .flex_direction(FlexDirection::Column)
                    .align(AlignItems::Center)
                    .width_percent(100.0)
                    .flex_grow(1.0)
                    .padding_vh(24.0, 24.0),
            )
            .children(vec![inner])
    }

    fn build_tabs_select_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        // Tabs widget demonstration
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

        // Select widget demonstration — using Signal binding
        let select_section = {
            let section_label = label("Select Widget")
                .font_size(16.0)
                .color(tc.text)
                .build();

            let size_select = select(
                &["Small", "Medium", "Large", "Extra Large"],
                &self.selected_size,
            )
            .open_signal(&self.size_open)
            .theme(theme)
            .build();

            let color_select = select(
                &["Red", "Green", "Blue", "Yellow"],
                &self.selected_color,
            )
            .open_signal(&self.color_open)
            .placeholder("Pick a color...")
            .theme(theme)
            .build();

            let disabled_select = select_static(&["Can't touch this"], Some(0))
                .theme(theme)
                .disabled(true)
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
                move || {
                    sig.set(Some(ToastVariant::Info));
                }
            });
        let btn_success = button("Success")
            .variant(ButtonVariant::Primary)
            .theme(theme)
            .build()
            .on_click({
                let sig = self.toast_shown.clone();
                move || {
                    sig.set(Some(ToastVariant::Success));
                }
            });
        let btn_warn = button("Warning")
            .variant(ButtonVariant::Secondary)
            .theme(theme)
            .build()
            .on_click({
                let sig = self.toast_shown.clone();
                move || {
                    sig.set(Some(ToastVariant::Warning));
                }
            });
        let btn_err = button("Error")
            .variant(ButtonVariant::Danger)
            .theme(theme)
            .build()
            .on_click({
                let sig = self.toast_shown.clone();
                move || {
                    sig.set(Some(ToastVariant::Error));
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
                    move || {
                        sig.set(None);
                    }
                })
                .dismissible(true)
                .on_dismiss({
                    let sig = self.toast_shown.clone();
                    move || {
                        sig.set(None);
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

        // Preset color buttons
        let presets_label = label("Presets:")
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        let preset_colors = [
            ("Red", Color::srgb(1.0, 0.2, 0.2)),
            ("Orange", Color::srgb(1.0, 0.6, 0.0)),
            ("Green", Color::srgb(0.2, 0.8, 0.4)),
            ("Blue", Color::srgb(0.0, 0.4, 1.0)),
            ("Purple", Color::srgb(0.6, 0.2, 0.8)),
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
                move || {
                    hsv_sig.set(Hsv::from_color(c));
                    color_sig.set(c);
                }
            });
            preset_btns.push(btn);
        }

        let presets = hstack(preset_btns).gap(12.0).build();

        // Show current color info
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

    fn build_menu_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        // --- Menu Bar section ---
        let bar_label = label("Menu Bar")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let bar_desc = label("Click a title to open. While open, hover to switch menus.")
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        let bar = menu_bar(vec![
            menu_bar_item("File", vec![
                menu_item("New").shortcut("⌘N").into(),
                menu_item("Open…").shortcut("⌘O").into(),
                menu_item("Open Recent").submenu(vec![
                    menu_item("project.rs").into(),
                    menu_item("main.rs").into(),
                    menu_item("lib.rs").into(),
                ]).into(),
                menu_separator(),
                menu_item("Save").shortcut("⌘S").into(),
                menu_item("Save As…").shortcut("⇧⌘S").into(),
            ]),
            menu_bar_item("Edit", vec![
                menu_item("Undo").shortcut("⌘Z").into(),
                menu_item("Redo").shortcut("⇧⌘Z").disabled(true).into(),
                menu_separator(),
                menu_item("Cut").shortcut("⌘X").into(),
                menu_item("Copy").shortcut("⌘C").into(),
                menu_item("Paste").shortcut("⌘V").into(),
            ]),
            menu_bar_item("View", vec![
                menu_item("Sidebar").checked(true).into(),
                menu_item("Toolbar").checked(true).into(),
                menu_item("Status Bar").checked(false).into(),
                menu_separator(),
                menu_item("Zoom In").shortcut("⌘+").into(),
                menu_item("Zoom Out").shortcut("⌘-").into(),
            ]),
            menu_bar_item("Help", vec![
                menu_item("Documentation").into(),
                menu_item("Release Notes").into(),
                menu_separator(),
                menu_item("About").into(),
            ]),
        ])
        .theme(theme)
        .build();

        // --- Standalone Menu section ---
        let menu_label = label("Standalone Menu")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let standalone = menu(vec![
            menu_section("Edit"),
            menu_item("Undo").shortcut("⌘Z").into(),
            menu_item("Redo").shortcut("⇧⌘Z").disabled(true).into(),
            menu_separator(),
            menu_section("Format"),
            menu_item("Bold").shortcut("⌘B").checked(true).into(),
            menu_item("Italic").shortcut("⌘I").checked(false).into(),
            menu_item("Underline").shortcut("⌘U").checked(false).into(),
        ])
        .theme(theme)
        .selected(Some(3))
        .build();

        // --- Context Menu section ---
        let ctx_label = label("Context Menu")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let ctx_desc = label("Right-click (or Ctrl+click on macOS) the area below")
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        let surface = tc.surface;
        let ctx_target = ContextMenu::new()
            .theme(theme)
            .trigger(
                View::new()
                    .text("Right-click here")
                    .font_size(14.0)
                    .text_color(tc.text_secondary)
                    .text_centered()
                    .style(
                        Style::new()
                            .width(300.0)
                            .height(80.0)
                            .background(surface)
                            .corner_radius(8.0)
                            .border(1.0, tc.border),
                    ),
            )
            .items(vec![
                menu_item("Cut").shortcut("⌘X").into(),
                menu_item("Copy").shortcut("⌘C").into(),
                menu_item("Paste").shortcut("⌘V").into(),
                menu_separator(),
                menu_item("Select All").shortcut("⌘A").into(),
                menu_separator(),
                menu_section("Format"),
                menu_item("Bold").shortcut("⌘B").into(),
                menu_item("Italic").shortcut("⌘I").into(),
            ])
            .build();

        vstack([
            bar_label,
            bar_desc,
            bar,
            spacer().min(16.0).into(),
            menu_label,
            standalone,
            spacer().min(16.0).into(),
            ctx_label,
            ctx_desc,
            ctx_target,
        ])
        .gap(8.0)
        .build()
    }

    fn build_form_controls_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        // --- Toggle section ---
        let toggle_label = label("Toggle / Switch")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let toggle_wifi = toggle(&self.toggle_wifi, "Wi-Fi")
            .theme(theme)
            .build();

        let toggle_dark = toggle(&self.toggle_dark, "Dark Mode")
            .theme(theme)
            .build();

        let toggle_notif = toggle(&self.toggle_notifications, "Notifications")
            .theme(theme)
            .build();

        let disabled_sig = Signal::new(false);
        let toggle_disabled = toggle(&disabled_sig, "Disabled")
            .theme(theme)
            .disabled(true)
            .build();

        let toggle_section = vstack([
            toggle_label,
            hstack([toggle_wifi, toggle_dark, toggle_notif, toggle_disabled])
                .gap(24.0)
                .build(),
        ])
        .gap(8.0)
        .build();

        // --- Radio Group section ---
        let radio_label = label("Radio Group")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let radio_vertical = radio_group(
            &["Small", "Medium", "Large"],
            &self.radio_selection,
        )
        .theme(theme)
        .build();

        let radio_horizontal = radio_group(
            &["Option A", "Option B", "Option C"],
            &self.radio_horizontal,
        )
        .horizontal()
        .theme(theme)
        .build();

        let radio_section = vstack([
            radio_label,
            hstack([
                vstack([
                    label("Vertical:").font_size(12.0).color(tc.text_secondary).build(),
                    radio_vertical,
                ]).gap(4.0).build(),
                vstack([
                    label("Horizontal:").font_size(12.0).color(tc.text_secondary).build(),
                    radio_horizontal,
                ]).gap(4.0).build(),
            ]).gap(32.0).build(),
        ])
        .gap(8.0)
        .build();

        // --- Progress section ---
        let progress_label = label("Progress Indicators")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let pv = self.progress_value.get_untracked();
        let bar_65 = progress_bar(pv)
            .theme(theme)
            .build();

        let bar_full = progress_bar(1.0)
            .label("Complete")
            .theme(theme)
            .build();

        let bar_empty = progress_bar(0.0)
            .label("Not started")
            .theme(theme)
            .build();

        let loading = spinner()
            .theme(theme)
            .time(self.start_time.elapsed().as_secs_f32())
            .build();

        // Buttons to change progress
        let inc_btn = button("+10%")
            .variant(ButtonVariant::Secondary)
            .theme(theme)
            .build()
            .on_click({
                let pv = self.progress_value.clone();
                move || {
                    pv.update(|v| *v = (*v + 0.1).min(1.0));
                }
            });

        let dec_btn = button("-10%")
            .variant(ButtonVariant::Secondary)
            .theme(theme)
            .build()
            .on_click({
                let pv = self.progress_value.clone();
                move || {
                    pv.update(|v| *v = (*v - 0.1).max(0.0));
                }
            });

        let progress_section = vstack([
            progress_label,
            bar_65,
            hstack([bar_empty, bar_full]).gap(12.0).build(),
            hstack([
                label("Spinner:").font_size(12.0).color(tc.text_secondary).build(),
                loading,
                spacer().into(),
                dec_btn,
                inc_btn,
            ]).gap(8.0).build(),
        ])
        .gap(8.0)
        .build();

        // --- Text Area section ---
        let textarea_label = label("Text Area")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let area = text_area(&self.text_area_state)
            .key("demo-textarea")
            .rows(5)
            .placeholder("Type something...")
            .theme(theme)
            .build();

        let char_count = self.text_area_state.get().len();
        let line_count = self.text_area_state.get().matches('\n').count() + 1;
        let area_info = label(&format!("{} chars, {} lines", char_count, line_count))
            .font_size(12.0)
            .color(tc.text_secondary)
            .build();

        let textarea_section = vstack([textarea_label, area, area_info])
            .gap(8.0)
            .build();

        // --- Number Input section ---
        let number_label = label("Number Input")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let num_temp = number_input(&self.number_value)
            .key("temperature")
            .range(-40.0, 120.0)
            .step(0.5)
            .precision(1)
            .theme(theme)
            .build();

        let num_qty = number_input(&self.number_quantity)
            .key("quantity")
            .range(1.0, 99.0)
            .step(1.0)
            .precision(0)
            .theme(theme)
            .build();

        let num_disabled = number_input(&Signal::new(50.0))
            .key("disabled-num")
            .disabled(true)
            .theme(theme)
            .build();

        let number_section = vstack([
            number_label,
            hstack([
                vstack([
                    label("Temperature (°F):").font_size(12.0).color(tc.text_secondary).build(),
                    num_temp,
                ]).gap(4.0).build(),
                vstack([
                    label("Quantity:").font_size(12.0).color(tc.text_secondary).build(),
                    num_qty,
                ]).gap(4.0).build(),
                vstack([
                    label("Disabled:").font_size(12.0).color(tc.text_secondary).build(),
                    num_disabled,
                ]).gap(4.0).build(),
            ]).gap(16.0).build(),
        ])
        .gap(8.0)
        .build();

        vstack([
            toggle_section,
            radio_section,
            progress_section,
            textarea_section,
            number_section,
        ])
        .gap(24.0)
        .build()
    }

    fn build_table_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        let title = label("Data Table")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let columns = vec![
            TableColumn::new("Name", 160.0).sortable(true).resizable(true),
            TableColumn::new("Role", 120.0).sortable(true).resizable(true),
            TableColumn::new("Department", 130.0).resizable(true),
            TableColumn::new("Status", 100.0).resizable(true),
        ];

        let rows: Vec<Vec<String>> = vec![
            vec!["Alice Chen".into(), "Engineer".into(), "Platform".into(), "Active".into()],
            vec!["Bob Smith".into(), "Designer".into(), "Product".into(), "Active".into()],
            vec!["Carol Lee".into(), "Manager".into(), "Engineering".into(), "Away".into()],
            vec!["Dan Park".into(), "Engineer".into(), "Platform".into(), "Active".into()],
            vec!["Eve Tanaka".into(), "Designer".into(), "Brand".into(), "Offline".into()],
            vec!["Frank Liu".into(), "Engineer".into(), "Data".into(), "Active".into()],
            vec!["Grace Kim".into(), "Manager".into(), "Product".into(), "Active".into()],
            vec!["Hiro Sato".into(), "Engineer".into(), "Platform".into(), "Away".into()],
            vec!["Ivy Wang".into(), "Designer".into(), "Product".into(), "Active".into()],
            vec!["Jack Rao".into(), "Engineer".into(), "Data".into(), "Active".into()],
        ];

        let sort_col = self.table_sort_col.get_untracked();
        let sort_dir = self.table_sort_dir.get_untracked();

        // Sort data based on current sort state
        let mut rows = rows;
        if let (Some(col), Some(dir)) = (sort_col, sort_dir) {
            if col < columns.len() {
                rows.sort_by(|a, b| {
                    let cmp = a[col].cmp(&b[col]);
                    match dir {
                        SortDirection::Ascending => cmp,
                        SortDirection::Descending => cmp.reverse(),
                    }
                });
            }
        }

        let sort_col_sig = self.table_sort_col.clone();
        let sort_dir_sig = self.table_sort_dir.clone();

        let mut tbl = table(&columns, &rows, |row: &Vec<String>, col: usize, selected: bool| {
            let color = if selected { Color::WHITE } else { tc.text };
            View::new()
                .text(&row[col])
                .font_size(13.0)
                .text_color(color)
        })
        .selection(&self.table_selection)
        .scroll(&self.table_scroll)
        .column_widths(&self.table_col_widths)
        .striped(true)
        .viewport_height(340.0)
        .on_sort(move |col, dir| {
            sort_col_sig.set(Some(col));
            sort_dir_sig.set(Some(dir));
        })
        .theme(theme);

        if let (Some(col), Some(dir)) = (sort_col, sort_dir) {
            tbl = tbl.sort(col, dir);
        }

        let table_view = View::new()
            .style(Style::new()
                .corner_radius(8.0)
                .border(1.0, tc.border)
                .overflow(lumina::Overflow::Hidden))
            .child(tbl.build());

        let sel_count = self.table_selection.get_untracked().selected.len();
        let hint_text = if sel_count > 0 {
            format!("{} row{} selected. Click to select, Shift+click for range, Cmd+click to toggle.",
                sel_count, if sel_count == 1 { "" } else { "s" })
        } else {
            "Click rows to select. Sortable columns have clickable headers.".into()
        };

        let hint = label(&hint_text)
            .font_size(12.0)
            .color(tc.text_tertiary)
            .build();

        vstack([title, table_view, hint])
            .gap(12.0)
            .build()
    }

    fn build_split_view_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        // --- Horizontal split ---
        let h_label = label("Horizontal Split")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let h_left = vstack([
            label("Sidebar").font_size(14.0).color(tc.text).build(),
            label("Navigation").font_size(12.0).color(tc.text_secondary).build(),
        ])
        .gap(4.0)
        .padding(12.0)
        .build()
        .style(Style::new()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(tc.surface));

        // --- Vertical split (nested inside right pane) ---
        let v_top = vstack([
            label("Editor").font_size(14.0).color(tc.text).build(),
            label("Main content area").font_size(12.0).color(tc.text_secondary).build(),
        ])
        .gap(4.0)
        .padding(12.0)
        .build()
        .style(Style::new()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(tc.surface_elevated));

        let v_bottom = vstack([
            label("Terminal").font_size(14.0).color(tc.text).build(),
            label("Output panel").font_size(12.0).color(tc.text_secondary).build(),
        ])
        .gap(4.0)
        .padding(12.0)
        .build()
        .style(Style::new()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(tc.surface));

        let h_right = split_view(v_top, v_bottom)
            .vertical()
            .ratio(&self.split_v_ratio)
            .min_size(40.0)
            .theme(theme)
            .build();

        // --- Full-height horizontal split with nested vertical ---
        let nested_split = View::new()
            .style(Style::new()
                .height(400.0)
                .width_percent(100.0)
                .corner_radius(8.0)
                .border(1.0, tc.border)
                .overflow(lumina::Overflow::Hidden))
            .child(
                split_view(h_left, h_right)
                    .ratio(&self.split_ratio)
                    .min_size(80.0)
                    .collapsible(true)
                    .theme(theme)
                    .build(),
            );

        let hint = label("Drag dividers to resize. Nested: vertical split inside right pane.")
            .font_size(12.0)
            .color(tc.text_tertiary)
            .build();

        vstack([h_label, nested_split, hint])
            .gap(12.0)
            .build()
    }

    fn build_dialog_panel(&self, theme: &dyn Theme) -> View {
        let tc = theme.colors();

        let heading = label("Dialog Widgets")
            .font_size(16.0)
            .color(tc.text)
            .build();

        let desc = label("Click each button to open a modal dialog.")
            .font_size(12.0)
            .color(tc.text_tertiary)
            .build();

        // Confirm dialog — triggered by button
        let confirm_modal = Modal::new(&self.show_confirm)
            .trigger(
                button("Confirm Dialog")
                    .variant(ButtonVariant::Secondary)
                    .theme(theme)
                    .build(),
            )
            .content({
                let show = self.show_confirm.clone();
                move || {
                    confirm_dialog("Confirm Action", "Are you sure you want to proceed with this action?")
                        .on_confirm({
                            let show = show.clone();
                            move || show.set(false)
                        })
                        .on_cancel({
                            let show = show.clone();
                            move || show.set(false)
                        })
                        .build()
                }
            })
            .build();

        // Danger dialog — destructive action
        let danger_modal = Modal::new(&self.show_danger)
            .trigger(
                button("Delete Dialog")
                    .variant(ButtonVariant::Danger)
                    .theme(theme)
                    .build(),
            )
            .content({
                let show = self.show_danger.clone();
                move || {
                    confirm_dialog("Delete Item", "This action cannot be undone. All data will be permanently removed.")
                        .danger(true)
                        .confirm_label("Delete")
                        .on_confirm({
                            let show = show.clone();
                            move || show.set(false)
                        })
                        .on_cancel({
                            let show = show.clone();
                            move || show.set(false)
                        })
                        .build()
                }
            })
            .build();

        // Alert dialog — informational
        let alert_modal = Modal::new(&self.show_alert)
            .trigger(
                button("Alert Dialog")
                    .variant(ButtonVariant::Secondary)
                    .theme(theme)
                    .build(),
            )
            .content({
                let show = self.show_alert.clone();
                move || {
                    alert_dialog("Success", "Your changes have been saved successfully.")
                        .on_confirm({
                            let show = show.clone();
                            move || show.set(false)
                        })
                        .build()
                }
            })
            .build();

        // Input dialog — text input with rename
        let input_modal = Modal::new(&self.show_input)
            .trigger(
                button("Input Dialog")
                    .variant(ButtonVariant::Secondary)
                    .theme(theme)
                    .build(),
            )
            .content({
                let show = self.show_input.clone();
                let state = self.dialog_input_state.clone();
                move || {
                    input_dialog("Rename File", "Enter the new filename:", &state)
                        .confirm_label("Rename")
                        .on_confirm({
                            let show = show.clone();
                            move || show.set(false)
                        })
                        .on_cancel({
                            let show = show.clone();
                            move || show.set(false)
                        })
                        .build()
                }
            })
            .build();

        let buttons_row = hstack([confirm_modal, danger_modal, alert_modal, input_modal])
            .gap(8.0)
            .build();

        vstack([heading, desc, buttons_row])
            .gap(12.0)
            .build()
    }

    fn rebuild_ui(&mut self) {
        let active = self.theme();
        ThemeContext::set_current(ThemeContext::from_boxed(active, Box::new(ObsidianTheme::new())));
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
        // Simple dirty-check: hash all signal state and compare
        let tab = self.active_tab.get_untracked();
        let size = self.selected_size.get_untracked();
        let color_sel = self.selected_color.get_untracked();
        let size_open = self.size_open.get_untracked();
        let color_open = self.color_open.get_untracked();
        let theme_idx = self.theme_index.get_untracked();
        let tree_sel = self.tree_selected.get_untracked();
        let tree_exp_len = self.tree_expanded.get_untracked().len();
        let toast_v = self.toast_shown.get_untracked();
        let hsv = self.picker_hsv.get_untracked();

        // Form controls tab needs continuous rebuilds for spinner animation,
        // cursor blink, and text editing visual feedback.
        if tab == 5 {
            self.needs_rebuild = true;
        }

        // Form controls state
        let toggle_w = self.toggle_wifi.get_untracked();
        let toggle_d = self.toggle_dark.get_untracked();
        let toggle_n = self.toggle_notifications.get_untracked();
        let radio_s = self.radio_selection.get_untracked();
        let prog_v = (self.progress_value.get_untracked() * 1000.0) as u32;
        let ta_rev = self.text_area_state.get().len();
        let num_v = (self.number_value.get_untracked() * 100.0) as i64;
        let num_q = (self.number_quantity.get_untracked() * 100.0) as i64;

        // Encode state into comparable bits
        let toast_key = toast_v.is_some();
        let hsl_bits = ((hsv.h * 10.0) as u64) << 20
            | ((hsv.s * 1000.0) as u64) << 10
            | (hsv.v * 1000.0) as u64;

        // Pack form controls state
        let form_bits: u64 = (toggle_w as u64)
            | ((toggle_d as u64) << 1)
            | ((toggle_n as u64) << 2)
            | ((radio_s as u64) << 3)
            | ((prog_v as u64) << 6)
            | ((ta_rev as u64) << 16)
            | ((num_v as u64) << 32)
            | ((num_q as u64) << 48);

        use std::cell::Cell;
        thread_local! {
            static LAST: Cell<(usize, Option<usize>, Option<usize>, bool, bool, usize, Option<u64>, usize, bool, u64, u64)> =
                Cell::new((999, None, None, false, false, 999, None, 999, false, 0, 0));
        }

        // Split view ratios (quantized to avoid float comparison issues)
        let split_h = (self.split_ratio.get_untracked() * 10000.0) as i32;
        let split_v = (self.split_v_ratio.get_untracked() * 10000.0) as i32;

        LAST.with(|last| {
            let prev = last.get();
            let curr = (tab, size, color_sel, size_open, color_open, theme_idx, tree_sel, tree_exp_len, toast_key, hsl_bits, form_bits);
            if prev != curr {
                last.set(curr);
                self.needs_rebuild = true;
            }
        });

        // Separate check for split ratios (avoids making the packed tuple even larger)
        thread_local! {
            static LAST_SPLIT: Cell<(i32, i32)> = Cell::new((0, 0));
        }
        LAST_SPLIT.with(|last| {
            let prev = last.get();
            let curr = (split_h, split_v);
            if prev != curr {
                last.set(curr);
                self.needs_rebuild = true;
            }
        });

        // Table state — track focused item (changes on every click) and sort column
        let table_focused = self.table_selection.get_untracked().focused;
        let table_sel_count = self.table_selection.get_untracked().selected.len();
        let table_sort = self.table_sort_col.get_untracked();
        let table_sort_d = self.table_sort_dir.get_untracked().map(|d| d == SortDirection::Ascending);
        let table_scroll = (self.table_scroll.get_untracked().offset() * 100.0) as i32;
        let table_widths: i32 = self.table_col_widths.get_untracked().iter().map(|w| (*w * 10.0) as i32).sum();
        thread_local! {
            static LAST_TABLE: Cell<(Option<u64>, usize, Option<usize>, Option<bool>, i32, i32)> = Cell::new((None, 0, None, None, 0, 0));
        }
        LAST_TABLE.with(|last| {
            let prev = last.get();
            let curr = (table_focused, table_sel_count, table_sort, table_sort_d, table_scroll, table_widths);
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

        let (mut renderer, window) = pollster::block_on(Renderer::create_window(
            Window::default_attributes()
                .with_title("Lumina UI \u{2014} Widgets Demo")
                .with_inner_size(LogicalSize::new(900, 700))
                .with_min_inner_size(LogicalSize::new(600, 400)),
            event_loop,
        ))
        .expect("Failed to create renderer");

        #[cfg(feature = "svg")]
        {
            self.widget_icons = WidgetIcons::load(&mut renderer, 16);
        }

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

        println!("Lumina UI \u{2014} Widgets Demo");
        println!("=============================");
        println!();
        println!("Controls:");
        println!("  Click tabs/buttons to interact");
        println!("  D: Cycle themes (Default \u{2192} Frosted \u{2192} Obsidian)");
        println!("  1-6: Switch tab panels");
        #[cfg(feature = "inspector")]
        println!("  F12: Toggle inspector panel");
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

                // F12 toggles inspector panel (works even during text editing)
                #[cfg(feature = "inspector")]
                if matches!(event.physical_key, PhysicalKey::Code(KeyCode::F12)) {
                    self.inspector_panel.toggle();
                    if self.inspector_panel.is_visible() {
                        self.inspector.enable();
                        // Disable info/badge panels — the Tier 2 panel handles display
                        self.inspector.config_mut().show_info_panel = false;
                        self.inspector.config_mut().show_badge = false;
                    } else {
                        self.inspector.disable();
                    }
                    self.needs_rebuild = true;
                    return;
                }

                // Skip global shortcuts when a text widget has focus (IME-capable view).
                // This uses ViewTree::focused_view_wants_ime() which checks if the
                // currently focused view has an IME handler — true for text inputs
                // and text areas, false for buttons and other non-text widgets.
                if let (Some(renderer), Some(tree)) = (&self.renderer, &self.view_tree) {
                    if tree.focused_view_wants_ime(renderer.interaction_state()) {
                        return;
                    }
                }

                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape | KeyCode::KeyQ) => {
                        event_loop.exit();
                    }
                    PhysicalKey::Code(KeyCode::KeyD) => {
                        self.theme_index.update(|i| *i = (*i + 1) % 3);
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
                    PhysicalKey::Code(KeyCode::Digit5) => {
                        self.active_tab.set(4);
                    }
                    PhysicalKey::Code(KeyCode::Digit6) => {
                        self.active_tab.set(5);
                    }
                    PhysicalKey::Code(KeyCode::Digit7) => {
                        self.active_tab.set(6);
                    }
                    PhysicalKey::Code(KeyCode::Digit8) => {
                        self.active_tab.set(7);
                    }
                    _ => {}
                }
            }

            // Inspector: track cursor position for hover highlights
            #[cfg(feature = "inspector")]
            WindowEvent::CursorMoved { position, .. } => {
                if self.inspector_panel.is_visible() {
                    if let Some(renderer) = &self.renderer {
                        let (x, y) = renderer.to_logical(position.x as f32, position.y as f32);
                        self.cursor_pos = (x, y);
                        if let Some(tree) = &self.view_tree {
                            self.inspector.update_hover(x, y, tree);
                        }
                    }
                }
            }

            // Inspector: click in app area selects the hovered element
            #[cfg(feature = "inspector")]
            WindowEvent::MouseInput { state, button, .. } => {
                if state.is_pressed()
                    && button == winit::event::MouseButton::Left
                    && self.inspector_panel.is_visible()
                    && self.inspector.hovered().is_some()
                {
                    // Only select if cursor is outside the panel area
                    let panel_x = if let Some(tree) = &self.view_tree {
                        let vw = tree.cached_bounds().map(|b| b.width).unwrap_or(900.0);
                        vw - self.inspector_panel.width()
                    } else {
                        f32::MAX
                    };
                    if self.cursor_pos.0 < panel_x {
                        if let Some(tree) = &self.view_tree {
                            self.inspector.handle_click(tree);
                        }
                    }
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

                // Update inspector panel overlay
                #[cfg(feature = "inspector")]
                if let Some(tree) = &mut self.view_tree {
                    self.inspector_panel.update(tree, &mut self.inspector);
                }

                let bg = self.theme().colors().background;

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                // Sync toggle knob animation state BEFORE ticking so springs
                // process the correct selected targets in this frame's tick.
                {
                    let ctx = renderer.interaction_state_mut();
                    ctx.set_selected(toggle_knob_key("Wi-Fi"), self.toggle_wifi.get_untracked());
                    ctx.set_selected(toggle_knob_key("Dark Mode"), self.toggle_dark.get_untracked());
                    ctx.set_selected(toggle_knob_key("Notifications"), self.toggle_notifications.get_untracked());
                }

                self.engine.update_timing();
                while self.engine.consume_tick() {
                    self.engine
                        .tick_animations(renderer.interaction_state_mut());
                    tree.update_overlay_animations(self.engine.tick_rate().as_secs_f32());
                }

                let clear_color = wgpu::Color {
                    r: bg.r as f64,
                    g: bg.g as f64,
                    b: bg.b as f64,
                    a: 1.0,
                };

                let time = self.start_time.elapsed().as_secs_f32();

                // Render Inspector highlight overlay (bounds/padding/margin quads)
                #[cfg(feature = "inspector")]
                let inspector_quads = if self.inspector.is_enabled() {
                    self.inspector.render(tree)
                } else {
                    Vec::new()
                };

                let result = renderer
                    .frame(clear_color, time)
                    .map(|mut frame| {
                        frame = frame.animated_view_tree(tree);
                        #[cfg(feature = "inspector")]
                        if !inspector_quads.is_empty() {
                            frame = frame.overlay_quads(&inspector_quads);
                        }
                        frame.present()
                    });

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
    // When devtools is enabled, TracingForwarder installs a tracing subscriber
    // in resumed(), so skip env_logger to avoid conflicting global loggers.
    #[cfg(not(feature = "devtools"))]
    env_logger::init();

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}
