//! Scene function for `examples/widgets_demo.rs`.

use std::collections::HashSet;

use lumina::{AlignItems, Color, ColorScheme, Dimension, FlexDirection, Signal, Style, View};

use crate::ContextMenu;
use crate::layout::{hstack, label, section, spacer, vstack};
use crate::theme::{
    AquaTheme, DefaultTheme, EmberTheme, FrostedTheme, GlassTheme, ObsidianTheme, SolsticeTheme,
    Theme, ThemeContext,
};
use crate::widgets::{
    ButtonVariant, NumberInputState, ScrollState, SelectionState, SortDirection, TableColumn,
    TextFieldState, ToastVariant, TreeNode, alert_dialog, button, checkbox, color_picker,
    confirm_dialog, input_dialog, menu, menu_bar, menu_bar_item, menu_item, menu_section,
    menu_separator, number_input, panel, progress_bar, radio_group, select, select_static, spinner,
    split_view, table, tabs, text_area, toast, toggle, tree_view,
};
use crate::{Hsv, Modal, WidgetIcons};

// =============================================================================
// Sample Data
// =============================================================================

/// Creates the sample tree data for the tree view widget.
pub fn sample_tree() -> Vec<TreeNode<String>> {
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
        TreeNode::new(12, "examples".to_string())
            .children(vec![TreeNode::leaf(13, "widgets_demo.rs".to_string())]),
    ]
}

// =============================================================================
// Theme helper
// =============================================================================

/// Theme names for cycling.
pub const THEME_NAMES: [&str; 7] = [
    "Default", "Frosted", "Obsidian", "Ember", "Solstice", "Glass", "Aqua",
];

/// Number of available themes.
pub const THEME_COUNT: usize = THEME_NAMES.len();

/// Index of the Glass theme in [`THEME_NAMES`].
///
/// Used by the demo to know when to paint the gradient wallpaper that makes
/// the backdrop blur visible.
pub const GLASS_THEME_INDEX: usize = 5;

/// Index of the Aqua theme in [`THEME_NAMES`].
///
/// Used by the demo to know when to paint the pinstripe wallpaper the gel
/// buttons were designed against.
pub const AQUA_THEME_INDEX: usize = 6;

/// Creates the appropriate theme for the given index and optional icons.
pub fn make_theme(theme_index: usize, widget_icons: Option<WidgetIcons>) -> Box<dyn Theme> {
    macro_rules! theme {
        ($t:expr) => {
            match widget_icons {
                Some(icons) => Box::new($t.with_widget_icons(icons)),
                None => Box::new($t),
            }
        };
    }
    match theme_index {
        0 => theme!(DefaultTheme::new()),
        1 => theme!(FrostedTheme::new()),
        2 => theme!(ObsidianTheme::new()),
        3 => theme!(EmberTheme::new()),
        4 => theme!(SolsticeTheme::new()),
        5 => theme!(GlassTheme::new()),
        6 => theme!(AquaTheme::new()),
        _ => theme!(FrostedTheme::new()),
    }
}

// =============================================================================
// WidgetsDemoState
// =============================================================================

/// Bundles all signals for the widgets demo.
pub struct WidgetsDemoState {
    /// Current theme index (0=Default, 1=Frosted, 2=Obsidian).
    pub theme_index: Signal<usize>,
    /// Active top-level tab.
    pub active_tab: Signal<usize>,
    /// Selected size in select widget.
    pub selected_size: Signal<Option<usize>>,
    /// Selected color in select widget.
    pub selected_color: Signal<Option<usize>>,
    /// Size select open state.
    pub size_open: Signal<bool>,
    /// Color select open state.
    pub color_open: Signal<bool>,
    /// Color picker HSV.
    pub picker_hsv: Signal<Hsv>,
    /// Color picker resolved color.
    pub picker_color: Signal<Color>,
    /// Tree view expanded nodes.
    pub tree_expanded: Signal<HashSet<u64>>,
    /// Tree view selected node.
    pub tree_selected: Signal<Option<u64>>,
    /// Active toast variant (if any).
    pub toast_shown: Signal<Option<ToastVariant>>,
    /// Wi-Fi toggle.
    pub toggle_wifi: Signal<bool>,
    /// Dark mode toggle (in form controls panel).
    pub toggle_dark: Signal<bool>,
    /// Notifications toggle.
    pub toggle_notifications: Signal<bool>,
    /// Checkbox: agree to terms.
    pub check_agree: Signal<bool>,
    /// Checkbox: newsletter.
    pub check_newsletter: Signal<bool>,
    /// Checkbox: remember me.
    pub check_remember: Signal<bool>,
    /// Radio group selection (vertical).
    pub radio_selection: Signal<usize>,
    /// Radio group selection (horizontal).
    pub radio_horizontal: Signal<usize>,
    /// Progress bar value.
    pub progress_value: Signal<f32>,
    /// Text area state.
    pub text_area_state: TextFieldState,
    /// Number input temperature.
    pub number_value: NumberInputState,
    /// Number input quantity.
    pub number_quantity: NumberInputState,
    /// Table selection.
    pub table_selection: Signal<SelectionState>,
    /// Table scroll.
    pub table_scroll: Signal<ScrollState>,
    /// Table sort column.
    pub table_sort_col: Signal<Option<usize>>,
    /// Table sort direction.
    pub table_sort_dir: Signal<Option<SortDirection>>,
    /// Table column widths.
    pub table_col_widths: Signal<Vec<f32>>,
    /// Split view horizontal ratio.
    pub split_ratio: Signal<f32>,
    /// Split view vertical ratio.
    pub split_v_ratio: Signal<f32>,
    /// Confirm dialog visibility.
    pub show_confirm: Signal<bool>,
    /// Danger dialog visibility.
    pub show_danger: Signal<bool>,
    /// Alert dialog visibility.
    pub show_alert: Signal<bool>,
    /// Input dialog visibility.
    pub show_input: Signal<bool>,
    /// Input dialog text state.
    pub dialog_input_state: TextFieldState,
}

impl Default for WidgetsDemoState {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetsDemoState {
    /// Creates a new state with the same defaults as the example's `main()`.
    pub fn new() -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(0);
        expanded.insert(1);
        expanded.insert(8);
        expanded.insert(12);

        Self {
            theme_index: Signal::new(if ColorScheme::detect().is_dark() {
                2usize
            } else {
                1
            }),
            active_tab: Signal::new(0usize),
            selected_size: Signal::new(Some(1usize)),
            selected_color: Signal::new(None),
            size_open: Signal::new(false),
            color_open: Signal::new(false),
            picker_hsv: Signal::new(Hsv::from_color(Color::srgb(0.0, 0.4, 1.0))),
            picker_color: Signal::new(Color::srgb(0.0, 0.4, 1.0)),
            tree_expanded: Signal::new(expanded),
            tree_selected: Signal::new(None),
            toast_shown: Signal::new(None),
            toggle_wifi: Signal::new(true),
            toggle_dark: Signal::new(false),
            toggle_notifications: Signal::new(true),
            check_agree: Signal::new(false),
            check_newsletter: Signal::new(true),
            check_remember: Signal::new(true),
            radio_selection: Signal::new(0usize),
            radio_horizontal: Signal::new(1usize),
            progress_value: Signal::new(0.65f32),
            text_area_state: TextFieldState::new(
                "Hello, world!\nThis is a multi-line text area.\n\nType here to edit.",
            ),
            number_value: NumberInputState::new(42.0),
            number_quantity: NumberInputState::new(1.0),
            table_selection: Signal::new(SelectionState::new()),
            table_scroll: Signal::new(ScrollState::new()),
            table_sort_col: Signal::new(None),
            table_sort_dir: Signal::new(None),
            table_col_widths: Signal::new(vec![160.0, 120.0, 130.0, 100.0]),
            split_ratio: Signal::new(0.35f32),
            split_v_ratio: Signal::new(0.5f32),
            show_confirm: Signal::new(false),
            show_danger: Signal::new(false),
            show_alert: Signal::new(false),
            show_input: Signal::new(false),
            dialog_input_state: TextFieldState::new("untitled.rs"),
        }
    }
}

// =============================================================================
// Panel builders
// =============================================================================

/// Tabs & Select panel.
pub fn build_tabs_select_panel(
    selected_size: &Signal<Option<usize>>,
    selected_color: &Signal<Option<usize>>,
    size_open: &Signal<bool>,
    color_open: &Signal<bool>,
    theme: &dyn Theme,
) -> View {
    let tabs_section = {
        let section_label = section("Tabs Widget").build();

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
            label("With focus ring:").caption().build(),
            tabs_focused,
        ])
        .gap(8.0)
        .build()
    };

    let select_section = {
        let section_label = section("Select Widget").build();

        let size_select = select(&["Small", "Medium", "Large", "Extra Large"], selected_size)
            .open_signal(size_open)
            .theme(theme)
            .build();

        let color_select = select(&["Red", "Green", "Blue", "Yellow"], selected_color)
            .open_signal(color_open)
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
                vstack([label("Size:").caption().build(), size_select])
                    .gap(4.0)
                    .build(),
                vstack([label("Color:").caption().build(), color_select])
                    .gap(4.0)
                    .build(),
                vstack([label("Disabled:").caption().build(), disabled_select])
                    .gap(4.0)
                    .build(),
            ])
            .gap(16.0)
            .build(),
        ])
        .gap(8.0)
        .build()
    };

    vstack([tabs_section, select_section]).gap(24.0).build()
}

/// Toast panel.
pub fn build_toast_panel(toast_shown: &Signal<Option<ToastVariant>>, theme: &dyn Theme) -> View {
    let section_label = section("Toast Variants").build();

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

    let trigger_label = label("Click to show toast:").caption().build();

    let btn_info = button("Info")
        .variant(ButtonVariant::Secondary)
        .theme(theme)
        .build()
        .on_click({
            let sig = toast_shown.clone();
            move || sig.set(Some(ToastVariant::Info))
        });
    let btn_success = button("Success")
        .variant(ButtonVariant::Primary)
        .theme(theme)
        .build()
        .on_click({
            let sig = toast_shown.clone();
            move || sig.set(Some(ToastVariant::Success))
        });
    let btn_warn = button("Warning")
        .variant(ButtonVariant::Secondary)
        .theme(theme)
        .build()
        .on_click({
            let sig = toast_shown.clone();
            move || sig.set(Some(ToastVariant::Warning))
        });
    let btn_err = button("Error")
        .variant(ButtonVariant::Danger)
        .theme(theme)
        .build()
        .on_click({
            let sig = toast_shown.clone();
            move || sig.set(Some(ToastVariant::Error))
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

    if let Some(variant) = toast_shown.get() {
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
                let sig = toast_shown.clone();
                move || sig.set(None)
            })
            .dismissible(true)
            .on_dismiss({
                let sig = toast_shown.clone();
                move || sig.set(None)
            })
            .build();
        children.push(label("Active:").caption().build());
        children.push(active_toast);
    }

    vstack(children).gap(8.0).build()
}

/// Tree View panel.
pub fn build_tree_panel(
    tree_expanded: &Signal<HashSet<u64>>,
    tree_selected: &Signal<Option<u64>>,
    theme: &dyn Theme,
) -> View {
    let tc = theme.colors();

    let section_label = section("Tree View").build();

    let description = label("Click rows to expand/collapse and select nodes")
        .caption()
        .build();

    let nodes = sample_tree();
    let selected = tree_selected.get();

    let mut tree_builder = tree_view(&nodes, {
        let text_color = tc.text;
        move |data: &String, _depth, _selected| {
            let is_file = data.ends_with(".rs");
            let icon = if is_file { "\u{1F4C4} " } else { "\u{1F4C1} " };
            View::new()
                .text(format!("{}{}", icon, data))
                .font_size(13.0)
                .text_color(text_color)
        }
    })
    .expanded_signal(tree_expanded.clone())
    .on_select({
        let sig = tree_selected.clone();
        move |id| sig.set(Some(id))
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
    let sel_display = label(&selection_label).caption().build();

    vstack([section_label, description, tree, sel_display])
        .gap(8.0)
        .build()
}

/// Color Picker panel.
pub fn build_color_picker_panel(
    picker_hsv: &Signal<Hsv>,
    picker_color: &Signal<Color>,
    theme: &dyn Theme,
) -> View {
    let section_label = section("Color Picker").build();

    let description = label("Drag on the area and hue bar to pick a color")
        .caption()
        .build();

    let hsv = picker_hsv.get();
    let current_color = hsv.to_color();

    let picker = color_picker(current_color)
        .theme(theme)
        .swatch_size(32.0)
        .signal(picker_hsv.clone())
        .on_change({
            let sig = picker_color.clone();
            move |c| sig.set(c)
        })
        .build();

    let presets_label = label("Presets:").caption().build();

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
                .corner_radius(theme.radii().sm),
        );

        let btn = hstack([swatch, label(*name).caption().build()])
            .gap(6.0)
            .build()
            .on_click({
                let hsv_sig = picker_hsv.clone();
                let color_sig = picker_color.clone();
                let c = *color;
                move || {
                    hsv_sig.set(Hsv::from_color(c));
                    color_sig.set(c);
                }
            });
        preset_btns.push(btn);
    }

    let presets = hstack(preset_btns).gap(12.0).build();

    let hex = hsv.to_hex_string();
    let info = label(format!(
        "Current: {}  |  H: {:.0}\u{00B0}  S: {:.0}%  V: {:.0}%",
        hex,
        hsv.h,
        hsv.s * 100.0,
        hsv.v * 100.0,
    ))
    .caption()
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

/// Menu panel.
pub fn build_menu_panel(theme: &dyn Theme) -> View {
    let tc = theme.colors();

    let bar_label = section("Menu Bar").build();

    let bar_desc = label("Click a title to open. While open, hover to switch menus.")
        .caption()
        .build();

    let bar = menu_bar(vec![
        menu_bar_item(
            "File",
            vec![
                menu_item("New").shortcut("⌘N").into(),
                menu_item("Open…").shortcut("⌘O").into(),
                menu_item("Open Recent")
                    .submenu(vec![
                        menu_item("project.rs").into(),
                        menu_item("main.rs").into(),
                        menu_item("lib.rs").into(),
                    ])
                    .into(),
                menu_separator(),
                menu_item("Save").shortcut("⌘S").into(),
                menu_item("Save As…").shortcut("⇧⌘S").into(),
            ],
        ),
        menu_bar_item(
            "Edit",
            vec![
                menu_item("Undo").shortcut("⌘Z").into(),
                menu_item("Redo").shortcut("⇧⌘Z").disabled(true).into(),
                menu_separator(),
                menu_item("Cut").shortcut("⌘X").into(),
                menu_item("Copy").shortcut("⌘C").into(),
                menu_item("Paste").shortcut("⌘V").into(),
            ],
        ),
        menu_bar_item(
            "View",
            vec![
                menu_item("Sidebar").checked(true).into(),
                menu_item("Toolbar").checked(true).into(),
                menu_item("Status Bar").checked(false).into(),
                menu_separator(),
                menu_item("Zoom In").shortcut("⌘+").into(),
                menu_item("Zoom Out").shortcut("⌘-").into(),
            ],
        ),
        menu_bar_item(
            "Help",
            vec![
                menu_item("Documentation").into(),
                menu_item("Release Notes").into(),
                menu_separator(),
                menu_item("About").into(),
            ],
        ),
    ])
    .theme(theme)
    .build();

    let menu_label = section("Standalone Menu").build();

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

    let ctx_label = section("Context Menu").build();

    let ctx_desc = label("Right-click (or Ctrl+click on macOS) the area below")
        .caption()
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
                        .corner_radius(theme.radii().lg)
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

/// Form Controls panel.
#[allow(clippy::too_many_arguments)]
pub fn build_form_controls_panel(
    toggle_wifi: &Signal<bool>,
    toggle_dark: &Signal<bool>,
    toggle_notifications: &Signal<bool>,
    check_agree: &Signal<bool>,
    check_newsletter: &Signal<bool>,
    check_remember: &Signal<bool>,
    radio_selection: &Signal<usize>,
    radio_horizontal: &Signal<usize>,
    progress_value: &Signal<f32>,
    text_area_state: &TextFieldState,
    number_value: &NumberInputState,
    number_quantity: &NumberInputState,
    theme: &dyn Theme,
) -> View {
    // Toggle section
    let toggle_label = section("Toggle / Switch").build();

    let toggle_wifi_view = toggle(toggle_wifi, "Wi-Fi").theme(theme).build();
    let toggle_dark_view = toggle(toggle_dark, "Dark Mode").theme(theme).build();
    let toggle_notif = toggle(toggle_notifications, "Notifications")
        .theme(theme)
        .build();
    let disabled_sig = Signal::new(false);
    let toggle_disabled = toggle(&disabled_sig, "Disabled")
        .theme(theme)
        .disabled(true)
        .build();

    let toggle_section = vstack([
        toggle_label,
        hstack([
            toggle_wifi_view,
            toggle_dark_view,
            toggle_notif,
            toggle_disabled,
        ])
        .gap(24.0)
        .build(),
    ])
    .gap(8.0)
    .build();

    // Checkbox section
    let checkbox_label = section("Checkbox").build();

    let cb_agree = checkbox(check_agree.get(), "I agree to the terms")
        .theme(theme)
        .build()
        .on_click({
            let s = check_agree.clone();
            move || s.update(|v| *v = !*v)
        });

    let cb_newsletter = checkbox(check_newsletter.get(), "Subscribe to newsletter")
        .theme(theme)
        .build()
        .on_click({
            let s = check_newsletter.clone();
            move || s.update(|v| *v = !*v)
        });

    let cb_remember = checkbox(check_remember.get(), "Remember me")
        .theme(theme)
        .build()
        .on_click({
            let s = check_remember.clone();
            move || s.update(|v| *v = !*v)
        });

    let cb_disabled = checkbox(false, "Disabled option")
        .theme(theme)
        .disabled(true)
        .build();

    let checkbox_section = vstack([
        checkbox_label,
        cb_agree,
        cb_newsletter,
        cb_remember,
        cb_disabled,
    ])
    .gap(8.0)
    .build();

    // Radio section
    let radio_label = section("Radio Group").build();

    let radio_vertical = radio_group(&["Small", "Medium", "Large"], radio_selection)
        .theme(theme)
        .build();

    let radio_horiz = radio_group(&["Option A", "Option B", "Option C"], radio_horizontal)
        .horizontal()
        .theme(theme)
        .build();

    let radio_section = vstack([
        radio_label,
        hstack([
            vstack([label("Vertical:").caption().build(), radio_vertical])
                .gap(4.0)
                .build(),
            vstack([label("Horizontal:").caption().build(), radio_horiz])
                .gap(4.0)
                .build(),
        ])
        .gap(32.0)
        .build(),
    ])
    .gap(8.0)
    .build();

    // Progress section
    let progress_label = section("Progress Indicators").build();

    let pv = progress_value.get();
    let bar_65 = progress_bar(pv).signal(progress_value).theme(theme).build();
    let bar_full = progress_bar(1.0).label("Complete").theme(theme).build();
    let bar_empty = progress_bar(0.0).label("Not started").theme(theme).build();
    let loading = spinner().theme(theme).build();

    let inc_btn = button("+10%")
        .variant(ButtonVariant::Secondary)
        .theme(theme)
        .build()
        .on_click({
            let pv = progress_value.clone();
            move || pv.update(|v| *v = (*v + 0.1).min(1.0))
        });

    let dec_btn = button("-10%")
        .variant(ButtonVariant::Secondary)
        .theme(theme)
        .build()
        .on_click({
            let pv = progress_value.clone();
            move || pv.update(|v| *v = (*v - 0.1).max(0.0))
        });

    let progress_section = vstack([
        progress_label,
        bar_65,
        hstack([bar_empty, bar_full]).gap(12.0).build(),
        hstack([
            label("Spinner:").caption().build(),
            loading,
            spacer().into(),
            dec_btn,
            inc_btn,
        ])
        .gap(8.0)
        .build(),
    ])
    .gap(8.0)
    .build();

    // Text Area section
    let textarea_label = section("Text Area").build();

    let area = text_area(text_area_state)
        .key("demo-textarea")
        .rows(5)
        .placeholder("Type something...")
        .theme(theme)
        .build();

    let char_count = text_area_state.get().len();
    let line_count = text_area_state.get().matches('\n').count() + 1;
    let area_info = label(format!("{} chars, {} lines", char_count, line_count))
        .caption()
        .build();

    let textarea_section = vstack([textarea_label, area, area_info]).gap(8.0).build();

    // Number Input section
    let number_label = section("Number Input").build();

    let num_temp = number_input(number_value)
        .key("temperature")
        .range(-40.0, 120.0)
        .step(0.5)
        .precision(1)
        .theme(theme)
        .build();

    let num_qty = number_input(number_quantity)
        .key("quantity")
        .range(1.0, 99.0)
        .step(1.0)
        .precision(0)
        .theme(theme)
        .build();

    let num_disabled = number_input(&NumberInputState::new(50.0))
        .key("disabled-num")
        .disabled(true)
        .theme(theme)
        .build();

    let number_section = vstack([
        number_label,
        hstack([
            vstack([
                label("Temperature (\u{00B0}F):").caption().build(),
                num_temp,
            ])
            .gap(4.0)
            .build(),
            vstack([label("Quantity:").caption().build(), num_qty])
                .gap(4.0)
                .build(),
            vstack([label("Disabled:").caption().build(), num_disabled])
                .gap(4.0)
                .build(),
        ])
        .gap(16.0)
        .build(),
    ])
    .gap(8.0)
    .build();

    vstack([
        toggle_section,
        checkbox_section,
        radio_section,
        progress_section,
        textarea_section,
        number_section,
    ])
    .gap(24.0)
    .build()
}

/// Table panel.
pub fn build_table_panel(
    table_selection: &Signal<SelectionState>,
    table_scroll: &Signal<ScrollState>,
    table_sort_col: &Signal<Option<usize>>,
    table_sort_dir: &Signal<Option<SortDirection>>,
    table_col_widths: &Signal<Vec<f32>>,
    theme: &dyn Theme,
) -> View {
    let tc = theme.colors();

    let title = section("Data Table").build();

    let columns = vec![
        TableColumn::new("Name", 160.0)
            .sortable(true)
            .resizable(true),
        TableColumn::new("Role", 120.0)
            .sortable(true)
            .resizable(true),
        TableColumn::new("Department", 130.0).resizable(true),
        TableColumn::new("Status", 100.0).resizable(true),
    ];

    let mut rows: Vec<Vec<String>> = vec![
        vec![
            "Alice Chen".into(),
            "Engineer".into(),
            "Platform".into(),
            "Active".into(),
        ],
        vec![
            "Bob Smith".into(),
            "Designer".into(),
            "Product".into(),
            "Active".into(),
        ],
        vec![
            "Carol Lee".into(),
            "Manager".into(),
            "Engineering".into(),
            "Away".into(),
        ],
        vec![
            "Dan Park".into(),
            "Engineer".into(),
            "Platform".into(),
            "Active".into(),
        ],
        vec![
            "Eve Tanaka".into(),
            "Designer".into(),
            "Brand".into(),
            "Offline".into(),
        ],
        vec![
            "Frank Liu".into(),
            "Engineer".into(),
            "Data".into(),
            "Active".into(),
        ],
        vec![
            "Grace Kim".into(),
            "Manager".into(),
            "Product".into(),
            "Active".into(),
        ],
        vec![
            "Hiro Sato".into(),
            "Engineer".into(),
            "Platform".into(),
            "Away".into(),
        ],
        vec![
            "Ivy Wang".into(),
            "Designer".into(),
            "Product".into(),
            "Active".into(),
        ],
        vec![
            "Jack Rao".into(),
            "Engineer".into(),
            "Data".into(),
            "Active".into(),
        ],
    ];

    let sort_col = table_sort_col.get();
    let sort_dir = table_sort_dir.get();

    if let (Some(col), Some(dir)) = (sort_col, sort_dir)
        && col < columns.len()
    {
        rows.sort_by(|a, b| {
            let cmp = a[col].cmp(&b[col]);
            match dir {
                SortDirection::Ascending => cmp,
                SortDirection::Descending => cmp.reverse(),
            }
        });
    }

    let sort_col_sig = table_sort_col.clone();
    let sort_dir_sig = table_sort_dir.clone();

    let mut tbl = table(
        &columns,
        &rows,
        |row: &Vec<String>, col: usize, selected: bool| {
            let color = if selected { Color::WHITE } else { tc.text };
            View::new()
                .text(&row[col])
                .font_size(13.0)
                .text_color(color)
        },
    )
    .selection(table_selection)
    .scroll(table_scroll)
    .column_widths(table_col_widths)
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
        .style(
            Style::new()
                .corner_radius(theme.radii().lg)
                .border(1.0, tc.border)
                .overflow(lumina::Overflow::Hidden),
        )
        .child(tbl.build());

    let sel_count = table_selection.get().selected.len();
    let hint_text = if sel_count > 0 {
        format!(
            "{} row{} selected. Click to select, Shift+click for range, Cmd+click to toggle.",
            sel_count,
            if sel_count == 1 { "" } else { "s" }
        )
    } else {
        "Click rows to select. Sortable columns have clickable headers.".into()
    };

    let hint = label(&hint_text).caption().build();

    vstack([title, table_view, hint]).gap(12.0).build()
}

/// Split View panel.
pub fn build_split_view_panel(
    split_ratio: &Signal<f32>,
    split_v_ratio: &Signal<f32>,
    theme: &dyn Theme,
) -> View {
    let tc = theme.colors();

    let h_label = section("Horizontal Split").build();

    let h_left = vstack([
        label("Sidebar").subheading().build(),
        label("Navigation").caption().build(),
    ])
    .gap(4.0)
    .padding(12.0)
    .build()
    .style(
        Style::new()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(tc.surface),
    );

    let v_top = vstack([
        label("Editor").subheading().build(),
        label("Main content area").caption().build(),
    ])
    .gap(4.0)
    .padding(12.0)
    .build()
    .style(
        Style::new()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(tc.surface_elevated),
    );

    let v_bottom = vstack([
        label("Terminal").subheading().build(),
        label("Output panel").caption().build(),
    ])
    .gap(4.0)
    .padding(12.0)
    .build()
    .style(
        Style::new()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(tc.surface),
    );

    let h_right = split_view(v_top, v_bottom)
        .vertical()
        .ratio(split_v_ratio)
        .min_size(40.0)
        .theme(theme)
        .build();

    let nested_split = View::new()
        .style(
            Style::new()
                .height(400.0)
                .width_percent(100.0)
                .corner_radius(theme.radii().lg)
                .border(1.0, tc.border)
                .overflow(lumina::Overflow::Hidden),
        )
        .child(
            split_view(h_left, h_right)
                .ratio(split_ratio)
                .min_size(80.0)
                .collapsible(true)
                .theme(theme)
                .build(),
        );

    let hint = label("Drag dividers to resize. Nested: vertical split inside right pane.")
        .caption()
        .build();

    vstack([h_label, nested_split, hint]).gap(12.0).build()
}

/// Dialog panel.
pub fn build_dialog_panel(
    show_confirm: &Signal<bool>,
    show_danger: &Signal<bool>,
    show_alert: &Signal<bool>,
    show_input: &Signal<bool>,
    dialog_input_state: &TextFieldState,
    theme: &dyn Theme,
) -> View {
    let heading = section("Dialog Widgets").build();

    let desc = label("Click each button to open a modal dialog.")
        .caption()
        .build();

    let confirm_modal = Modal::new(show_confirm)
        .trigger(
            button("Confirm Dialog")
                .variant(ButtonVariant::Secondary)
                .theme(theme)
                .build(),
        )
        .content({
            let show = show_confirm.clone();
            move || {
                confirm_dialog(
                    "Confirm Action",
                    "Are you sure you want to proceed with this action?",
                )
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

    let danger_modal = Modal::new(show_danger)
        .trigger(
            button("Delete Dialog")
                .variant(ButtonVariant::Danger)
                .theme(theme)
                .build(),
        )
        .content({
            let show = show_danger.clone();
            move || {
                confirm_dialog(
                    "Delete Item",
                    "This action cannot be undone. All data will be permanently removed.",
                )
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

    let alert_modal = Modal::new(show_alert)
        .trigger(
            button("Alert Dialog")
                .variant(ButtonVariant::Secondary)
                .theme(theme)
                .build(),
        )
        .content({
            let show = show_alert.clone();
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

    let input_modal = Modal::new(show_input)
        .trigger(
            button("Input Dialog")
                .variant(ButtonVariant::Secondary)
                .theme(theme)
                .build(),
        )
        .content({
            let show = show_input.clone();
            let state = dialog_input_state.clone();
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

    vstack([heading, desc, buttons_row]).gap(12.0).build()
}

// =============================================================================
// Main scene
// =============================================================================

/// Builds the widgets demo view.
pub fn scene(
    state: &WidgetsDemoState,
    theme_index: usize,
    widget_icons: Option<WidgetIcons>,
) -> View {
    let theme = make_theme(theme_index, widget_icons);

    ThemeContext::set_current(ThemeContext::from_boxed(
        make_theme(theme_index, widget_icons),
        make_theme(theme_index, widget_icons),
    ));

    let tc = theme.colors();
    let tab = state.active_tab.get();

    // Header
    let title = label("Lumina UI Widgets Demo").title().build();

    let theme_name = THEME_NAMES[theme_index];
    let theme_btn = button(format!("Theme: {theme_name}"))
        .variant(ButtonVariant::Ghost)
        .theme(&*theme)
        .build()
        .on_click({
            let idx = state.theme_index.clone();
            move || idx.update(|i| *i = (*i + 1) % THEME_COUNT)
        });

    let header = hstack([title, spacer().into(), theme_btn])
        .padding(0.0)
        .build();

    // Tab bar
    let tab_bar = tabs(
        &[
            "Tabs & Select",
            "Toast",
            "Tree View",
            "Color Picker",
            "Menu",
            "Form Controls",
            "Split View",
            "Table",
            "Dialog",
        ],
        &state.active_tab,
    )
    .theme(&*theme)
    .build();

    // Tab content
    let content = match tab {
        0 => build_tabs_select_panel(
            &state.selected_size,
            &state.selected_color,
            &state.size_open,
            &state.color_open,
            &*theme,
        ),
        1 => build_toast_panel(&state.toast_shown, &*theme),
        2 => build_tree_panel(&state.tree_expanded, &state.tree_selected, &*theme),
        3 => build_color_picker_panel(&state.picker_hsv, &state.picker_color, &*theme),
        4 => build_menu_panel(&*theme),
        5 => build_form_controls_panel(
            &state.toggle_wifi,
            &state.toggle_dark,
            &state.toggle_notifications,
            &state.check_agree,
            &state.check_newsletter,
            &state.check_remember,
            &state.radio_selection,
            &state.radio_horizontal,
            &state.progress_value,
            &state.text_area_state,
            &state.number_value,
            &state.number_quantity,
            &*theme,
        ),
        6 => build_split_view_panel(&state.split_ratio, &state.split_v_ratio, &*theme),
        7 => build_table_panel(
            &state.table_selection,
            &state.table_scroll,
            &state.table_sort_col,
            &state.table_sort_dir,
            &state.table_col_widths,
            &*theme,
        ),
        8 => build_dialog_panel(
            &state.show_confirm,
            &state.show_danger,
            &state.show_alert,
            &state.show_input,
            &state.dialog_input_state,
            &*theme,
        ),
        _ => View::new(),
    };

    // Wrap in a surface card. We use the `panel()` builder so that themes
    // expressing elevation as backdrop blur (e.g. GlassTheme) get real
    // glassmorphism on the card without the demo having to special-case it.
    let content_card = panel()
        .theme(&*theme)
        .corner_radius(theme.radii().xl)
        .border(1.0, tc.border)
        .padding(24.0)
        .build(vec![content]);
    let content_card = content_card.with_style(|s| s.flex_grow(1.0));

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

    // The Glass theme needs something colorful behind it for the backdrop
    // blur to be visible — a flat background blurs to itself. Paint a
    // diagonal gradient wallpaper as the bottom layer. (Aqua's window body
    // stays the theme's flat gray; its pinstripes live on striped surfaces
    // like menus, not the wallpaper.)
    let mut outer_children: Vec<View> = Vec::with_capacity(2);
    if theme_index == GLASS_THEME_INDEX {
        outer_children.push(glass_wallpaper());
    }
    outer_children.push(inner);

    // Outer container
    View::new()
        .style(
            Style::new()
                .flex_direction(FlexDirection::Column)
                .align(AlignItems::Center)
                .width_percent(100.0)
                .flex_grow(1.0)
                .padding_vh(24.0, 24.0),
        )
        .children(outer_children)
}

/// Builds the gradient wallpaper that sits behind the demo when the Glass
/// theme is active. Without something vibrant to sample, backdrop blur on
/// glass surfaces collapses into a flat tint and the effect is invisible.
///
/// The wallpaper is positioned absolute and `pointer_events(false)` so it
/// never interferes with widget interaction.
fn glass_wallpaper() -> View {
    // A saturated indigo → magenta → orange diagonal sweep. Tuned dim enough
    // that the foreground glass and white text still read clearly, but
    // colorful enough that the blur shows real movement.
    let start = Color::hex(0x1E1B4B); // indigo-950
    let end = Color::hex(0xC2410C); // orange-700
    View::new().style(
        Style::new()
            .absolute()
            .top(0.0)
            .left(0.0)
            .fill()
            .gradient(start, end)
            .gradient_angle_degrees(135.0)
            .pointer_events(false),
    )
}
