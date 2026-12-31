//! The scenes the visual tests render: each builds a View as an app would,
//! and the test that renders it checks its tree and frame.

use super::ViewportGuard;
use lumina::{Color, DragData, Key, Modifier, Shortcut, Signal, Style, View};
use lumina_ui::WidgetIcons;
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{Space, Theme, ThemeContext};
use lumina_ui::widgets::{
    BadgeVariant, ButtonVariant, IconSource, ListItem, ListState, MenuBarDirection, RowExtent,
    SelectionState, SortDirection, TableColumn, TextFieldState, ToastVariant, ToolbarItem,
    TreeNode, VirtualListState, alert_dialog, badge, breadcrumb, button, checkbox, chip,
    color_picker_static, confirm_dialog, disclosure_group_static, draggable, drop_zone, icon,
    image_bytes, input_dialog, list_view, menu, menu_bar, menu_bar_item, menu_button, menu_item,
    menu_section, menu_separator, radio_button, segmented_control_static, select_static,
    shortcut_label, shortcut_overlay, split_view, status_bar, table, tabs_static, text_area,
    text_input, toast, toggle, toolbar, tree_view, virtual_list,
};

#[cfg(feature = "inspector")]
use lumina::Rect;
#[cfg(feature = "inspector")]
use lumina::tools::{A11yInspectorData, InspectorData, TextInspectorData, WidgetSnapshot};
use lumina_ui::Radius;
#[cfg(feature = "inspector")]
use lumina_ui::tools::InspectorPanel;

// =============================================================================
// Button Scenes
// =============================================================================

/// All button variants in a row.
pub fn button_variants() -> View {
    center_in_frame(
        hstack([
            button("Primary").variant(ButtonVariant::Primary).build(),
            button("Secondary")
                .variant(ButtonVariant::Secondary)
                .build(),
            button("Ghost").variant(ButtonVariant::Ghost).build(),
            button("Danger").variant(ButtonVariant::Danger).build(),
        ])
        .gap(Space::Md)
        .build(),
    )
}

/// Button states: normal, hovered, pressed.
pub fn button_states() -> View {
    center_in_frame(
        vstack([hstack([
            button("Normal").build(),
            button("Hovered").hovered(true).build(),
            button("Pressed").pressed(true).build(),
        ])
        .gap(Space::Md)
        .build()])
        .gap(Space::Px(12.0))
        .build(),
    )
}

/// Button with focus ring visible.
pub fn button_focused() -> View {
    center_in_frame(button("Focused").focused(true).build())
}

/// Every variant disabled; the primary is focused too, which a disabled
/// button ignores.
pub fn button_disabled() -> View {
    center_in_frame(
        hstack([
            button("Primary")
                .variant(ButtonVariant::Primary)
                .disabled(true)
                .focused(true)
                .build(),
            button("Secondary")
                .variant(ButtonVariant::Secondary)
                .disabled(true)
                .build(),
            button("Ghost")
                .variant(ButtonVariant::Ghost)
                .disabled(true)
                .build(),
            button("Danger")
                .variant(ButtonVariant::Danger)
                .disabled(true)
                .build(),
        ])
        .gap(Space::Md)
        .build(),
    )
}

/// Danger button with focus ring (shows red focus ring).
pub fn button_danger_focused() -> View {
    center_in_frame(
        button("Danger Focused")
            .variant(ButtonVariant::Danger)
            .focused(true)
            .build(),
    )
}

// =============================================================================
// Checkbox Scenes
// =============================================================================

/// All checkbox states in a column.
pub fn checkbox_states() -> View {
    center_in_frame(
        vstack([
            checkbox(true, "Checked").build(),
            checkbox(false, "Unchecked").build(),
            checkbox(true, "Checked Disabled").disabled(true).build(),
            checkbox(false, "Unchecked Disabled").disabled(true).build(),
        ])
        .gap(Space::Md)
        .build(),
    )
}

/// Checkbox with focus ring visible.
pub fn checkbox_focused() -> View {
    center_in_frame(checkbox(true, "Focused").focused(true).build())
}

/// Checkboxes in dark theme.
pub fn checkbox_dark() -> View {
    use lumina_ui::theme::{FrostedTheme, ObsidianTheme};
    let dark = ObsidianTheme::new();
    ThemeContext::set_current(ThemeContext::new(dark.clone(), FrostedTheme::new()));
    let bg = dark.colors().background;
    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(bg)
                .center(),
        )
        .child(
            vstack([
                checkbox(true, "Checked").theme(&dark).build(),
                checkbox(false, "Unchecked").theme(&dark).build(),
                checkbox(true, "Checked Disabled")
                    .theme(&dark)
                    .disabled(true)
                    .build(),
                checkbox(false, "Unchecked Disabled")
                    .theme(&dark)
                    .disabled(true)
                    .build(),
            ])
            .gap(Space::Md)
            .padding(Space::Xxl)
            .build(),
        )
}

/// Radio button with focus ring visible.
pub fn radio_focused() -> View {
    center_in_frame(radio_button("Focused", true).focused(true).build())
}

// =============================================================================
// Slider Scenes
// =============================================================================

/// A slider keyed `slider` at half its range, `focused` drawing its focus
/// ring from the start. The thumb sits on whole pixels.
pub fn slider_at_half(focused: bool) -> View {
    use lumina_ui::widgets::slider;
    center_in_frame(
        slider(&Signal::new(50.0f32))
            .key("slider")
            .focused(focused)
            .build()
            .with_style(|s| s.width(280.0)),
    )
}

// =============================================================================
// Toggle Scenes
// =============================================================================

/// All toggle states in a column.
pub fn toggle_states() -> View {
    let on = Signal::new(true);
    let off = Signal::new(false);
    center_in_frame(
        vstack([
            toggle(&on, "On").build(),
            toggle(&off, "Off").build(),
            toggle(&on, "On Disabled").disabled(true).build(),
            toggle(&off, "Off Disabled").disabled(true).build(),
        ])
        .gap(Space::Md)
        .build(),
    )
}

/// Toggle with focus ring visible.
pub fn toggle_focused() -> View {
    let enabled = Signal::new(true);
    center_in_frame(toggle(&enabled, "Focused").focused(true).build())
}

/// Toggles in dark theme.
pub fn toggle_dark() -> View {
    use lumina_ui::theme::{FrostedTheme, ObsidianTheme};
    let dark = ObsidianTheme::new();
    ThemeContext::set_current(ThemeContext::new(dark.clone(), FrostedTheme::new()));
    let on = Signal::new(true);
    let off = Signal::new(false);
    let bg = dark.colors().background;
    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(bg)
                .center(),
        )
        .child(
            vstack([
                toggle(&on, "On").theme(&dark).build(),
                toggle(&off, "Off").theme(&dark).build(),
                toggle(&on, "On Disabled")
                    .theme(&dark)
                    .disabled(true)
                    .build(),
                toggle(&off, "Off Disabled")
                    .theme(&dark)
                    .disabled(true)
                    .build(),
            ])
            .gap(Space::Md)
            .padding(Space::Xxl)
            .build(),
        )
}

// =============================================================================
// Layout Scenes
// =============================================================================

/// Vertical stack of buttons with spacing.
pub fn layout_vstack() -> View {
    center_in_frame(
        vstack([
            button("Top").build(),
            button("Middle").build(),
            button("Bottom").build(),
        ])
        .gap(Space::Md)
        .build(),
    )
}

/// Horizontal stack with spacer pushing items apart.
pub fn layout_hstack_spacer() -> View {
    vstack([hstack([
        button("Left").build(),
        spacer().into(),
        button("Right").build(),
    ])
    .gap(Space::Px(0.0))
    .padding(Space::Lg)
    .build()])
    .build()
}

/// The same responsive grid in a wide and a narrow pane: the wide pane fits
/// three columns, the narrow one — columns derive from each container's own
/// laid-out width, not the viewport. Card `i` of a pane is keyed
/// `"{pane}-{i}"`, the pane itself `"{pane}"`.
pub fn layout_responsive_grid() -> View {
    fn card(pane: &str, index: usize) -> View {
        let palette = [
            Color::srgb(0.86, 0.34, 0.34),
            Color::srgb(0.92, 0.62, 0.25),
            Color::srgb(0.34, 0.72, 0.42),
            Color::srgb(0.27, 0.55, 0.88),
            Color::srgb(0.58, 0.42, 0.86),
        ];
        let color = palette[index % palette.len()];
        View::new()
            .key(format!("{pane}-{index}"))
            .text(format!("Card {}", index + 1))
            .font_size(14.0)
            .with_style(move |s| {
                s.background(color)
                    .corner_radius(Radius::Px(8.0))
                    .padding(Space::Px(10.0))
                    .height(64.0)
                    .text_color(Color::WHITE)
            })
    }

    fn pane(name: &'static str, width: f32, cards: usize) -> View {
        lumina_ui::layout::responsive_grid((0..cards).map(|i| card(name, i)))
            .min_column_width(200.0)
            .gap(Space::Px(12.0))
            .build()
            .key(name)
            .with_style(move |s| s.width(width))
    }

    vstack([pane("wide", 656.0, 5), pane("narrow", 240.0, 2)])
        .gap(Space::Lg)
        .padding(Space::Lg)
        .build()
}

/// Page container: content caps at a max width narrower than the render
/// surface and centers, so the darker window background shows in the side
/// margins on either side of the lighter capped block (keyed `"block"`).
pub fn layout_page_container() -> View {
    let block = View::new().key("block").with_style(|s| {
        s.background(PLACEHOLDER_BLUE)
            .corner_radius(Radius::Px(8.0))
            .height(180.0)
    });
    lumina_ui::layout::page(block)
        .max_width(400.0)
        .build()
        .with_style(|s| s.background(PLACEHOLDER_PAGE))
}

/// The fill of the layout scenes' content placeholders.
pub const PLACEHOLDER_BLUE: Color = Color::rgb(69, 140, 224);
/// The dark page behind the layout scenes' placeholders.
pub const PLACEHOLDER_PAGE: Color = Color::rgb(26, 26, 31);
/// The fill of the sidebar scenes' navigation pane.
pub const PLACEHOLDER_NAV: Color = Color::rgb(41, 41, 48);

/// A static input placeholder — a bordered box keyed `key` — for the form
/// scenes, so they don't depend on interactive text-input rendering.
fn form_input(key: &'static str) -> View {
    View::new().key(key).with_style(|s| {
        s.height(30.0)
            .border(1.0, Color::rgb(115, 115, 128))
            .corner_radius(Radius::Px(6.0))
    })
}

/// FormLayout, single column: label/field pairs aligned on one `Auto` gutter
/// sized to the widest label ("Phone number"), with a spanning section header.
/// Each field is keyed by its label in lower case.
pub fn layout_form_single_column() -> View {
    lumina_ui::layout::form()
        .field("Name", form_input("name"))
        .field("Email", form_input("email"))
        .field("Phone number", form_input("phone number"))
        .section("Notes")
        .field("Body", form_input("body"))
        .build()
}

/// FormLayout, two columns: `[Auto, Fr, Auto, Fr]` — two pairs per row, the
/// section header spanning all four tracks onto its own row. Each field is
/// keyed by its label in lower case.
pub fn layout_form_two_column() -> View {
    lumina_ui::layout::form()
        .field("First name", form_input("first name"))
        .field("Last name", form_input("last name"))
        .field("Email address", form_input("email address"))
        .field("Phone", form_input("phone"))
        .section("Location")
        .field("City", form_input("city"))
        .field("Notes", form_input("notes"))
        .columns_when_wide(2)
        .build()
}

/// The single-column form at a Compact width, where every label stacks
/// above its field.
pub fn layout_form_compact() -> View {
    let _viewport = ViewportGuard::set(420.0, 640.0);
    layout_form_single_column()
}

/// A static nav-pane placeholder keyed `"nav"` — a stack of bordered rows
/// standing in for navigation items — so the sidebar scenes don't depend on
/// interactive lists.
fn sidebar_nav() -> View {
    let rows = (0..6).map(|_| {
        View::new().with_style(|s| {
            s.height(26.0)
                .border(1.0, Color::rgb(115, 115, 128))
                .corner_radius(Radius::Px(6.0))
        })
    });
    vstack(rows)
        .gap(Space::Md)
        .padding(Space::Px(12.0))
        .build()
        .key("nav")
        .with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .background(PLACEHOLDER_NAV)
        })
}

/// A static main-content placeholder keyed `"main"`, holding a card keyed
/// `"card"`, for the sidebar scenes.
fn sidebar_main() -> View {
    View::new()
        .key("main")
        .child(View::new().key("card").with_style(|s| {
            s.width_percent(100.0)
                .height(120.0)
                .background(PLACEHOLDER_BLUE)
                .corner_radius(Radius::Px(8.0))
        }))
        .with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .padding(Space::Px(16.0))
                .background(PLACEHOLDER_PAGE)
        })
}

/// Builds a sidebar scene at a fixed viewport width; the guard restores the
/// ambient viewport once the tree is built.
fn sidebar_scene(width: f32, height: f32, open: bool) -> View {
    let _viewport = ViewportGuard::set(width, height);
    lumina_ui::sidebar_layout(sidebar_nav, sidebar_main())
        .initial_open(open)
        .build()
}

/// SidebarLayout docked at Regular: a fixed-width sidebar left of the main
/// content, split by the draggable divider.
pub fn layout_sidebar_docked() -> View {
    sidebar_scene(820.0, 420.0, true)
}

/// SidebarLayout at Expanded: the sidebar holds the same fixed pixel width while
/// the main content absorbs the extra room — the fixed-pane property a ratio
/// split would not have.
pub fn layout_sidebar_expanded() -> View {
    sidebar_scene(1200.0, 420.0, true)
}

/// SidebarLayout at Compact: the sidebar leaves the flow, leaving the main
/// content under a slim toggle bar (the drawer starts closed).
pub fn layout_sidebar_compact() -> View {
    sidebar_scene(420.0, 640.0, false)
}

/// Builds a list-detail scene at a fixed viewport width and selection; the
/// guard restores the ambient viewport once the tree is built. The list is
/// [`sidebar_nav`], item `id`'s detail is [`sidebar_main`] keyed
/// `"detail {id}"`, and the placeholder is keyed `"placeholder"`.
fn list_detail_scene(width: f32, height: f32, selected: Option<u64>) -> View {
    let _viewport = ViewportGuard::set(width, height);
    let selection = Signal::new(selected);
    let placeholder = View::new().key("placeholder").with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(PLACEHOLDER_PAGE)
    });
    lumina_ui::list_detail(&selection, sidebar_nav(), |id| {
        sidebar_main().key(format!("detail {id}"))
    })
    .placeholder(placeholder)
    .build()
}

/// ListDetail wide (Regular): the list pane beside the selected item's detail.
pub fn layout_list_detail_wide() -> View {
    list_detail_scene(900.0, 420.0, Some(2))
}

/// ListDetail Compact with nothing selected: the list fills the screen.
pub fn layout_list_detail_compact_list() -> View {
    list_detail_scene(420.0, 640.0, None)
}

/// ListDetail Compact with a selection: the detail has drilled in over the list.
pub fn layout_list_detail_compact_detail() -> View {
    list_detail_scene(420.0, 640.0, Some(2))
}

// =============================================================================
// Content Pattern Scenes (EmptyState, LoadingSkeleton, ErrorState)
// =============================================================================

/// A bounded surface pane standing in for a real list/detail/page region, so a
/// content pattern that fills and centers has a definite height to center in.
fn content_frame(view: View, width: f32, height: f32) -> View {
    let surface = ThemeContext::current_theme().colors().surface;
    View::new()
        .style(
            Style::new()
                .flex_direction(lumina::FlexDirection::Column)
                .size(width, height)
                .background(surface),
        )
        .child(view)
}

/// EmptyState: hero icon, title, wrapped description, and a primary action,
/// centered on both axes within a bounded pane. The icon is the bundled set's,
/// so the scene draws the same on a machine without a system font for a glyph.
pub fn content_empty_state() -> View {
    let icons = ThemeContext::current_theme()
        .widget_icons()
        .expect("Widget icons must be loaded");
    content_frame(
        lumina_ui::empty_state("No documents")
            .description("Documents you save will show up here.")
            .icon(icons.document)
            .action("New document", || {})
            .build(),
        420.0,
        340.0,
    )
}

/// LoadingSkeleton: the three primitives composed into a card placeholder — an
/// avatar circle beside two lines, an image block, and a ragged paragraph.
/// Renders at the pulse's mid-opacity resting point (the harness does not step
/// animation), so it is deterministic. The column of shapes is keyed
/// `"skeleton"`.
pub fn content_skeleton() -> View {
    use lumina_ui::{skeleton, skeleton_block, skeleton_circle, skeleton_line};

    let header = hstack([
        skeleton_circle(48.0),
        vstack([
            skeleton_line().width(160.0).build(),
            skeleton_line().width(100.0).build(),
        ])
        .gap(Space::Px(10.0))
        .build(),
    ])
    .gap(Space::Lg)
    .build();

    content_frame(
        vstack([
            header,
            skeleton_block(340.0, 120.0),
            skeleton().lines(3).build(),
        ])
        .gap(Space::Px(20.0))
        .padding(Space::Xl)
        .build()
        .key("skeleton"),
        392.0,
        360.0,
    )
}

/// ErrorState: the icon set's error icon, a headline, a description, and a
/// retry action, centered in a bounded pane.
pub fn content_error_state() -> View {
    content_frame(
        lumina_ui::error_state("Couldn't load messages")
            .description("Check your connection and try again.")
            .retry("Try again", || {})
            .build(),
        420.0,
        340.0,
    )
}

// =============================================================================
// List Scenes
// =============================================================================

fn make_list_items(count: u64) -> Vec<ListItem<String>> {
    (0..count)
        .map(|i| ListItem::new(i, format!("Item {i}")))
        .collect()
}

/// Basic list with 8 items, no selection. Each list scene keys its list
/// `"list"`.
pub fn list_basic() -> View {
    list_view(&ListState::new(), make_list_items(8), |data, _selected| {
        label(data).build()
    })
    .key("list")
    .viewport_height(200.0)
    .item_height(32.0)
    .build()
}

/// List with items 1 and 3 selected.
pub fn list_with_selection() -> View {
    let selection = Signal::new({
        let mut s = SelectionState::new();
        s.select_single(1);
        s.toggle(3);
        s
    });
    list_view(
        &ListState::with_selection(&selection),
        make_list_items(8),
        |data, _selected| label(data).build(),
    )
    .key("list")
    .viewport_height(200.0)
    .item_height(32.0)
    .build()
}

/// List with alternating row stripes.
pub fn list_striped() -> View {
    list_view(&ListState::new(), make_list_items(8), |data, _selected| {
        label(data).build()
    })
    .striped(true)
    .key("list")
    .viewport_height(200.0)
    .item_height(32.0)
    .build()
}

/// A list given the dark theme, on the dark theme's page, its labels taking
/// the colour its rows give them.
pub fn list_dark() -> View {
    let dark = ThemeContext::current_dark();
    View::new()
        .style(Style::new().background(dark.colors().background))
        .child(
            list_view(&ListState::new(), make_list_items(8), |data, _selected| {
                label(data).build()
            })
            .theme(&*dark)
            .key("list")
            .viewport_height(200.0)
            .item_height(32.0)
            .build(),
        )
}

/// A virtual list whose rows declare their own heights: every third row is
/// twice as tall, and the window ends inside the content so the trail spacer
/// carries real extent.
pub fn virtual_list_variable_extents() -> View {
    let state = VirtualListState::new();
    let items: Vec<ListItem<String>> = (0..40)
        .map(|i| ListItem::new(i, format!("Row {i}")))
        .collect();
    // A 20 px line plus this padding is exactly the 24 px extent below; a
    // row's content must fit the extent it declares.
    virtual_list(&state, items, |_, item| {
        label(&item.data)
            .build()
            .with_style(|s| s.padding_vh(Space::Px(2.0), Space::Px(8.0)))
    })
    .extent(RowExtent::per_item(|item| {
        if item.id.is_multiple_of(3) {
            48.0
        } else {
            24.0
        }
    }))
    .viewport_height(200.0)
    .build()
}

// =============================================================================
// Tabs Scenes
// =============================================================================

/// Tab bar with three tabs, first active.
pub fn tabs_basic() -> View {
    center_in_frame(tabs_static(&["General", "Appearance", "Advanced"], 0).build())
}

// =============================================================================
// Disclosure Group Scenes
// =============================================================================

fn disclosure_body() -> View {
    vstack([
        label("Blend mode: Normal").body().build(),
        label("Opacity: 100%").body().build(),
    ])
    .gap(Space::Sm)
    .build()
}

/// A collapsed disclosure group: header only.
pub fn disclosure_collapsed() -> View {
    center_in_frame(disclosure_group_static("Shape Styling", false, disclosure_body).build())
}

/// An expanded disclosure group with its body beneath the header.
pub fn disclosure_expanded() -> View {
    center_in_frame(disclosure_group_static("Shape Styling", true, disclosure_body).build())
}

/// A collapsed group with the focus indicator drawn.
pub fn disclosure_focused() -> View {
    center_in_frame(
        disclosure_group_static("Shape Styling", false, disclosure_body)
            .focused(true)
            .build(),
    )
}

/// Tab bar with middle tab active.
pub fn tabs_active_middle() -> View {
    center_in_frame(tabs_static(&["General", "Appearance", "Advanced"], 1).build())
}

/// Obsidian's tab bar on Obsidian's page.
pub fn tabs_dark() -> View {
    use lumina_ui::theme::{FrostedTheme, ObsidianTheme};
    let dark = ObsidianTheme::new();
    ThemeContext::set_current(ThemeContext::new(dark.clone(), FrostedTheme::new()));
    let bg = dark.colors().background;
    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(bg)
                .center(),
        )
        .child(
            tabs_static(&["General", "Appearance", "Advanced"], 0)
                .theme(&dark)
                .build(),
        )
}

/// Vista's tab bar, whose active tab is a raised body instead of an
/// indicator, on Vista's page.
pub fn tabs_raised() -> View {
    use lumina_ui::theme::VistaTheme;
    let vista = VistaTheme::new();
    ThemeContext::set_current(ThemeContext::new(vista.clone(), VistaTheme::graphite()));
    center_in_frame(
        tabs_static(&["General", "Sharing", "Security"], 0)
            .theme(&vista)
            .build(),
    )
}

// =============================================================================
// Select Scenes
// =============================================================================

/// Select with a chosen option.
pub fn select_basic() -> View {
    center_in_frame(select_static(&["Small", "Medium", "Large"], Some(1)).build())
}

/// Selects with no selection and with one past the options: both show
/// their placeholder.
pub fn select_placeholder() -> View {
    center_in_frame(
        vstack([
            select_static(&["Red", "Green", "Blue"], None)
                .placeholder("Pick a color")
                .build(),
            select_static(&["Small", "Large"], Some(7))
                .placeholder("Pick a size")
                .build(),
        ])
        .gap(Space::Md)
        .build(),
    )
}

/// A select drawn focused.
pub fn select_focused() -> View {
    center_in_frame(
        select_static(&["Small", "Medium", "Large"], Some(1))
            .focused(true)
            .build(),
    )
}

/// Select in open state showing dropdown.
pub fn select_open() -> View {
    center_in_frame(
        select_static(&["Small", "Medium", "Large"], Some(1))
            .open(true)
            .build(),
    )
}

// =============================================================================
// Toast Scenes
// =============================================================================

/// Toast variants stacked vertically.
pub fn toast_variants() -> View {
    vstack([
        toast("Information message").build(),
        toast("File saved successfully")
            .variant(ToastVariant::Success)
            .build(),
        toast("Disk space running low")
            .variant(ToastVariant::Warning)
            .build(),
        toast("Upload failed").variant(ToastVariant::Error).build(),
    ])
    .gap(Space::Md)
    .padding(Space::Lg)
    .build()
}

/// Toast with action button.
pub fn toast_with_action() -> View {
    center_in_frame(
        toast("Item deleted")
            .variant(ToastVariant::Success)
            .action("Undo")
            .build(),
    )
}

/// Dismissible toasts, including a message long enough to wrap; with
/// `dark`, the dark theme's cards on its page.
///
/// Pins the two card behaviors a short single-line scene can't: the message
/// wrapping inside the card's fixed width with the text block vertically
/// centered (equal padding above and below — the wrapped-text measurement
/// bug rendered it half a line low), and the ✕ affordance sitting inside the
/// card at the type scale, centered against the full text block.
pub fn toast_dismissible(dark: bool) -> View {
    let long = "Connection lost — changes are not being saved";
    let build_cards = || {
        vstack([
            toast(long)
                .variant(ToastVariant::Error)
                .dismissible(true)
                .build(),
            toast("Item deleted")
                .action("Undo")
                .dismissible(true)
                .build(),
        ])
        .gap(Space::Px(12.0))
        .padding(Space::Lg)
        .build()
    };
    if dark {
        on_dark_page(lumina_ui::with_dark_theme(build_cards))
    } else {
        build_cards()
    }
}

// =============================================================================
// Tree View Scenes
// =============================================================================

fn sample_tree() -> Vec<TreeNode<String>> {
    vec![
        TreeNode::new(0, "src".to_string()).children(vec![
            TreeNode::new(1, "widgets".to_string()).children(vec![
                TreeNode::leaf(2, "button.rs".to_string()),
                TreeNode::leaf(3, "tabs.rs".to_string()),
                TreeNode::leaf(4, "toast.rs".to_string()),
            ]),
            TreeNode::leaf(5, "lib.rs".to_string()),
        ]),
        TreeNode::new(6, "tests".to_string())
            .children(vec![TreeNode::leaf(7, "golden_tests.rs".to_string())]),
    ]
}

/// Basic tree view with expanded nodes.
pub fn tree_basic() -> View {
    let nodes = sample_tree();
    let mut expanded = std::collections::HashSet::new();
    expanded.insert(0);
    expanded.insert(1);
    expanded.insert(6);

    tree_view(&nodes, |data, _depth, _selected| label(data).build())
        .expanded(expanded)
        .build()
}

/// Tree view with selection.
pub fn tree_with_selection() -> View {
    let nodes = sample_tree();
    let mut expanded = std::collections::HashSet::new();
    expanded.insert(0);
    expanded.insert(1);
    expanded.insert(6);

    tree_view(&nodes, |data, _depth, _selected| label(data).build())
        .expanded(expanded)
        .selected(3)
        .build()
}

/// Tree view with trailing action icons (layers-panel pattern).
pub fn tree_with_actions() -> View {
    let nodes = sample_tree();
    let mut expanded = std::collections::HashSet::new();
    expanded.insert(0);
    expanded.insert(1);
    expanded.insert(6);

    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");
    let selected_text = theme.list().selected_text.unwrap_or(Color::WHITE);
    let icon_color = theme.colors().text_secondary;

    tree_view(&nodes, |data, _depth, _selected| label(data).build())
        .trailing_actions(move |_data, _depth, selected| {
            let color = if selected { selected_text } else { icon_color };
            vec![
                icon(icons.eye).size(14.0).color(color).build(),
                icon(icons.lock).size(14.0).color(color).build(),
            ]
        })
        .expanded(expanded)
        .selected(3)
        .build()
}

// =============================================================================
// Color Picker Scenes
// =============================================================================

/// Each picker's colour sits inside its square, away from the corners, and
/// is given in sRGB bytes so its hex reads exactly.
const PICKER_ORANGE: Color = Color::rgb(0xCC, 0x7A, 0x52);
const PICKER_BLUE: Color = Color::rgb(0x38, 0x84, 0xC7);

/// A picker on Obsidian's page, laid out as the light pickers are.
fn on_obsidian(picker: impl FnOnce(&dyn Theme) -> View) -> View {
    use lumina_ui::theme::{FrostedTheme, ObsidianTheme};
    let dark = ObsidianTheme::new();
    ThemeContext::set_current(ThemeContext::new(dark.clone(), FrostedTheme::new()));
    let bg = dark.colors().background;
    center_in_frame(picker(&dark)).with_style(|s| s.background(bg))
}

/// Color picker with an orange color.
pub fn color_picker_basic() -> View {
    center_in_frame(color_picker_static(PICKER_ORANGE).build())
}

/// Color picker in dark mode.
pub fn color_picker_dark() -> View {
    on_obsidian(|dark| color_picker_static(PICKER_BLUE).theme(dark).build())
}

/// Color picker with alpha channel enabled and a half-transparent color.
pub fn color_picker_alpha() -> View {
    center_in_frame(
        color_picker_static(PICKER_ORANGE.with_alpha(128.0 / 255.0))
            .show_alpha(true)
            .build(),
    )
}

/// Color picker with alpha channel in dark mode.
pub fn color_picker_alpha_dark() -> View {
    on_obsidian(|dark| {
        color_picker_static(PICKER_BLUE.with_alpha(191.0 / 255.0))
            .show_alpha(true)
            .theme(dark)
            .build()
    })
}

// =============================================================================
// Menu Scenes
// =============================================================================

/// Basic menu with items and shortcuts, floating on the page.
pub fn menu_basic() -> View {
    let view = menu(vec![
        menu_item("Cut").shortcut(Shortcut::cut()).into(),
        menu_item("Copy").shortcut(Shortcut::copy()).into(),
        menu_item("Paste").shortcut(Shortcut::paste()).into(),
    ])
    .build();
    center_in_frame(view)
}

/// Menu with sections, separators, checked items, and a disabled item.
pub fn menu_full() -> View {
    let view = menu(vec![
        menu_section("Edit"),
        menu_item("Undo").shortcut(Shortcut::undo()).into(),
        menu_item("Redo")
            .shortcut(Shortcut::redo())
            .disabled(true)
            .into(),
        menu_separator(),
        menu_section("Format"),
        menu_item("Bold")
            .shortcut(Shortcut::new(Modifier::Primary, Key::B))
            .checked(true)
            .into(),
        menu_item("Italic")
            .shortcut(Shortcut::new(Modifier::Primary, Key::I))
            .checked(false)
            .into(),
    ])
    .build();
    center_in_frame(view)
}

/// Menu with submenu items showing chevron indicators.
pub fn menu_with_submenus() -> View {
    let view = menu(vec![
        menu_item("New").shortcut(Shortcut::new_file()).into(),
        menu_item("Open Recent")
            .submenu(vec![
                menu_item("File 1.rs").into(),
                menu_item("File 2.rs").into(),
            ])
            .into(),
        menu_separator(),
        menu_item("Format")
            .submenu(vec![menu_item("Bold").into(), menu_item("Italic").into()])
            .into(),
        menu_item("Save").shortcut(Shortcut::save()).into(),
    ])
    .build();
    center_in_frame(view)
}

/// A dark menu with Save selected, on the dark page.
pub fn menu_dark() -> View {
    on_dark_page(center_in_frame(lumina_ui::with_dark_theme(|| {
        menu(vec![
            menu_item("New File").shortcut(Shortcut::new_file()).into(),
            menu_item("Open...").shortcut(Shortcut::open()).into(),
            menu_separator(),
            menu_item("Save").shortcut(Shortcut::save()).into(),
            menu_item("Save As...")
                .shortcut(Shortcut::with_modifiers(
                    [Modifier::Primary, Modifier::Shift],
                    Key::S,
                ))
                .into(),
        ])
        // Save: the index counts the separator.
        .selected(Some(3))
        .build()
    })))
}

/// The signature Aqua surface: a striped menu over the pinstripe wallpaper.
/// The menu's height comes from its items, so its 4px bands are only possible
/// because the theme's gradient declares its period in pixels — the
/// motivating feature of px-period gradient tiling.
pub fn menu_aqua() -> View {
    use lumina_ui::theme::AquaTheme;
    let aqua = AquaTheme::new();
    ThemeContext::set_current(ThemeContext::new(aqua.clone(), AquaTheme::graphite()));

    // Aqua's page is its window grey.
    center_in_frame(
        menu(vec![
            menu_item("New File").shortcut(Shortcut::new_file()).into(),
            menu_item("Open...").shortcut(Shortcut::open()).into(),
            menu_separator(),
            menu_item("Save").shortcut(Shortcut::save()).into(),
            menu_item("Save As...")
                .shortcut(Shortcut::with_modifiers(
                    [Modifier::Primary, Modifier::Shift],
                    Key::S,
                ))
                .into(),
        ])
        .selected(Some(3))
        .theme(&aqua)
        .build(),
    )
}

// =============================================================================
// Menu Bar Scenes
// =============================================================================

/// Menu bar with File, Edit, View titles.
pub fn menu_bar_basic() -> View {
    vstack([menu_bar(vec![
        menu_bar_item(
            "File",
            vec![
                menu_item("New").shortcut(Shortcut::new_file()).into(),
                menu_item("Open").shortcut(Shortcut::open()).into(),
                menu_separator(),
                menu_item("Save").shortcut(Shortcut::save()).into(),
            ],
        ),
        menu_bar_item(
            "Edit",
            vec![
                menu_item("Undo").shortcut(Shortcut::undo()).into(),
                menu_item("Redo").shortcut(Shortcut::redo()).into(),
            ],
        ),
        menu_bar_item(
            "View",
            vec![
                menu_item("Sidebar").checked(true).into(),
                menu_item("Toolbar").checked(true).into(),
            ],
        ),
    ])
    .build()])
    .build()
}

/// A dark menu bar on the dark page.
pub fn menu_bar_dark() -> View {
    on_dark_page(lumina_ui::with_dark_theme(|| {
        vstack([menu_bar(vec![
            menu_bar_item(
                "File",
                vec![
                    menu_item("New").shortcut(Shortcut::new_file()).into(),
                    menu_item("Open").shortcut(Shortcut::open()).into(),
                ],
            ),
            menu_bar_item(
                "Edit",
                vec![menu_item("Undo").shortcut(Shortcut::undo()).into()],
            ),
            menu_bar_item("Help", vec![menu_item("About").into()]),
        ])
        .build()])
        .build()
    }))
}

/// The pane a sidebar sits beside: the rest of the row, its label centred.
fn content_pane(text: Color) -> View {
    View::new()
        .style(Style::new().flex_grow(1.0).center())
        .child(View::new().text("Content Area").text_color(text))
}

/// Vertical menu bar with SVG icon titles (sidebar style).
pub fn menu_bar_vertical_icons() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    hstack([
        menu_bar(vec![
            menu_bar_item(
                "Explorer",
                vec![
                    menu_item("Open File").shortcut(Shortcut::open()).into(),
                    menu_item("Open Folder").into(),
                    menu_separator(),
                    menu_item("Recent Files").into(),
                ],
            )
            .icon(icons.folder_open),
            menu_bar_item(
                "Search",
                vec![
                    menu_item("Find in Files")
                        .shortcut(Shortcut::with_modifiers(
                            [Modifier::Primary, Modifier::Shift],
                            Key::F,
                        ))
                        .into(),
                    menu_item("Replace in Files")
                        .shortcut(Shortcut::with_modifiers(
                            [Modifier::Primary, Modifier::Shift],
                            Key::H,
                        ))
                        .into(),
                ],
            )
            .icon(icons.search),
            menu_bar_item(
                "Settings",
                vec![
                    menu_item("Preferences").into(),
                    menu_item("Keyboard Shortcuts").into(),
                ],
            )
            .icon(icons.settings),
            menu_bar_item(
                "Extensions",
                vec![menu_item("Install").into(), menu_item("Manage").into()],
            )
            .icon(icons.grid_view),
        ])
        .direction(MenuBarDirection::Vertical)
        .build(),
        content_pane(ThemeContext::current_theme().colors().text_secondary),
    ])
    // Zero gap: an activity bar is flush against the pane it sits beside.
    .gap(Space::Px(0.0))
    .build()
}

/// A dark vertical menu bar on the dark page.
pub fn menu_bar_vertical_icons_dark() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    on_dark_page(lumina_ui::with_dark_theme(|| {
        hstack([
            menu_bar(vec![
                menu_bar_item(
                    "Explorer",
                    vec![menu_item("Open File").into(), menu_item("Save").into()],
                )
                .icon(icons.folder_open),
                menu_bar_item("Search", vec![menu_item("Find in Files").into()]).icon(icons.search),
                menu_bar_item("Settings", vec![menu_item("Preferences").into()])
                    .icon(icons.settings),
            ])
            .direction(MenuBarDirection::Vertical)
            .build(),
            content_pane(ThemeContext::current_dark().colors().text_secondary),
        ])
        // Zero gap: an activity bar is flush against the pane it sits beside.
        .gap(Space::Px(0.0))
        .build()
    }))
}

// =============================================================================
// Split View Scenes
// =============================================================================

/// Basic horizontal split view with two colored panes.
pub fn split_basic() -> View {
    let left = View::new()
        .text("Left Pane")
        .text_color(Color::hex(0x1E293B))
        .font_size(14.0)
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0xBFDBFE)) // Blue-200
                .padding(Space::Px(20.0)),
        );
    let right = View::new()
        .text("Right Pane")
        .text_color(Color::hex(0x1E293B))
        .font_size(14.0)
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0xFDE68A)) // Amber-200
                .padding(Space::Px(20.0)),
        );

    split_view(left, right).initial_ratio(0.4).build()
}

/// Vertical split view with two colored panes.
pub fn split_vertical() -> View {
    let top = View::new()
        .text("Top Pane")
        .text_color(Color::hex(0x1E293B))
        .font_size(14.0)
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0xA7F3D0)) // Emerald-200
                .padding(Space::Px(20.0)),
        );
    let bottom = View::new()
        .text("Bottom Pane")
        .text_color(Color::hex(0x1E293B))
        .font_size(14.0)
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0xFBCFE8)) // Pink-200
                .padding(Space::Px(20.0)),
        );

    split_view(top, bottom)
        .vertical()
        .initial_ratio(0.5)
        .build()
}

/// Dark theme horizontal split view.
pub fn split_dark() -> View {
    let left = View::new()
        .text("Sidebar")
        .text_color(Color::hex(0xF1F5F9))
        .font_size(14.0)
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0x1E293B)) // Slate-800
                .padding(Space::Px(20.0)),
        );
    let right = View::new()
        .text("Content")
        .text_color(Color::hex(0xF1F5F9))
        .font_size(14.0)
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0x0F172A)) // Slate-900
                .padding(Space::Px(20.0)),
        );

    lumina_ui::with_dark_theme(|| split_view(left, right).initial_ratio(0.3).build())
}

/// Horizontal split view with rounded panes, inset divider, and transparent
/// container background over a contrasting backdrop.
pub fn split_inset_rounded() -> View {
    let left = View::new()
        .text("Sidebar")
        .text_color(Color::hex(0xF1F5F9))
        .font_size(14.0)
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0x1E293B))
                .corner_radius(Radius::Px(16.0))
                .padding(Space::Px(20.0)),
        );
    let right = View::new()
        .text("Content")
        .text_color(Color::hex(0xF1F5F9))
        .font_size(14.0)
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0x334155))
                .corner_radius(Radius::Px(16.0))
                .padding(Space::Px(20.0)),
        );

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0x0F172A)),
        )
        .child(
            split_view(left, right)
                .initial_ratio(0.4)
                .divider_inset(20.0)
                .background(Color::TRANSPARENT)
                .build(),
        )
}

/// Split view with a crisp 1px visual divider and decoupled 8px hit-slop zone.
pub fn split_single_pixel() -> View {
    let left = View::new().text("Left").style(
        Style::new()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(Color::hex(0xF8FAFC))
            .padding(Space::Px(20.0)),
    );
    let right = View::new().text("Right").style(
        Style::new()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(Color::hex(0xF1F5F9))
            .padding(Space::Px(20.0)),
    );

    split_view(left, right)
        .initial_ratio(0.4)
        .divider_width(1.0)
        .build()
}

// =============================================================================
// Table Scenes
// =============================================================================

/// Sample table data for tests.
fn sample_table_data() -> (Vec<TableColumn>, Vec<Vec<String>>) {
    let columns = vec![
        TableColumn::new("Name", 140.0),
        TableColumn::new("Role", 120.0),
        TableColumn::new("Status", 100.0),
    ];
    let rows = vec![
        vec!["Alice Chen".into(), "Engineer".into(), "Active".into()],
        vec!["Bob Smith".into(), "Designer".into(), "Active".into()],
        vec!["Carol Lee".into(), "Manager".into(), "Away".into()],
        vec!["Dan Park".into(), "Engineer".into(), "Active".into()],
        vec!["Eve Tanaka".into(), "Designer".into(), "Offline".into()],
    ];
    (columns, rows)
}

// `&Vec` (not `&[_]`) because `table()` binds this as `Fn(&T, ..)` with
// `T = Vec<String>`, so the parameter type must be exactly `&Vec<String>`.
#[allow(clippy::ptr_arg)]
fn table_render_cell(row: &Vec<String>, col: usize, _selected: bool) -> View {
    View::new().text(&row[col]).font_size(13.0)
}

/// Basic table with 3 columns and 5 rows.
pub fn table_basic() -> View {
    let (columns, rows) = sample_table_data();
    table(&columns, &rows, table_render_cell)
        .viewport_height(220.0)
        .build()
}

/// Table with row selection and striped rows.
pub fn table_with_selection() -> View {
    let (columns, rows) = sample_table_data();
    let sel = Signal::new(SelectionState::with_selected(1));
    table(&columns, &rows, table_render_cell)
        .selection(&sel)
        .striped(true)
        .viewport_height(220.0)
        .build()
}

/// A table sorted by age, ascending: `.sort` marks the column, and the rows
/// come in that order, since a table shows its rows as given.
pub fn table_sorted() -> View {
    let columns = vec![
        TableColumn::new("Name", 140.0).sortable(true),
        TableColumn::new("Age", 80.0).sortable(true),
        TableColumn::new("City", 140.0),
    ];
    let rows = vec![
        vec!["Bob".into(), "25".into(), "Portland".into()],
        vec!["Dan".into(), "28".into(), "Austin".into()],
        vec!["Alice".into(), "30".into(), "Seattle".into()],
        vec!["Carol".into(), "35".into(), "Denver".into()],
    ];
    table(&columns, &rows, table_render_cell)
        .sort(1, SortDirection::Ascending)
        .viewport_height(200.0)
        .build()
}

/// A striped table given the dark theme, on the dark theme's page, its cells
/// taking the colour its rows give them.
pub fn table_dark() -> View {
    let (columns, rows) = sample_table_data();
    let tbl = lumina_ui::with_dark_theme(|| {
        table(&columns, &rows, table_render_cell)
            .striped(true)
            .viewport_height(220.0)
            .build()
    });

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(ThemeContext::current_dark().colors().background)
                .padding(Space::Px(20.0)),
        )
        .child(tbl)
}

// =============================================================================
// Dialog Scenes
// =============================================================================

/// Confirm dialog with default settings.
pub fn dialog_confirm() -> View {
    center_in_frame(
        confirm_dialog(
            "Confirm Action",
            "Are you sure you want to proceed with this action?",
        )
        .build(),
    )
}

/// Confirm dialog with danger styling.
pub fn dialog_confirm_danger() -> View {
    center_in_frame(
        confirm_dialog(
            "Delete Item",
            "This action cannot be undone. All data will be permanently removed.",
        )
        .danger(true)
        .confirm_label("Delete")
        .build(),
    )
}

/// Alert dialog with single OK button.
pub fn dialog_alert() -> View {
    center_in_frame(alert_dialog("Success", "Your changes have been saved successfully.").build())
}

/// Input dialog with text field.
pub fn dialog_input() -> View {
    let state = TextFieldState::new("untitled.rs");
    center_in_frame(
        input_dialog("Rename File", "Enter the new filename:", &state)
            .confirm_label("Rename")
            .build(),
    )
}

/// A dialog given the dark theme in a light app, on the dark page: the
/// whole dialog, buttons included, wears the theme it was given.
pub fn dialog_dark() -> View {
    on_dark_page(center_in_frame(
        confirm_dialog("Dark Dialog", "This dialog uses the Obsidian (dark) theme.")
            .theme(&lumina_ui::theme::ObsidianTheme::new())
            .confirm_label("Accept")
            .build(),
    ))
}

// =============================================================================
// Inspector Scenes
// =============================================================================

#[cfg(feature = "inspector")]
fn mock_inspector_snapshot() -> WidgetSnapshot {
    let mut button = WidgetSnapshot::default();
    button.id = 1;
    button.type_name = "Button".into();
    button.display_label = "Submit".into();
    button.bounds = [10.0, 10.0, 100.0, 40.0];
    button.padding = [8.0; 4];
    button.role = Some("Button".into());
    button.label = Some("Submit".into());
    button.text = Some("Submit".into());

    let mut container = WidgetSnapshot::default();
    container.id = 2;
    container.type_name = "View".into();
    container.display_label = "Container".into();
    container.bounds = [10.0, 60.0, 200.0, 120.0];
    container.padding = [4.0; 4];

    let mut search = WidgetSnapshot::default();
    search.id = 3;
    search.type_name = "TextField".into();
    search.display_label = "Search".into();
    search.bounds = [10.0, 200.0, 180.0, 36.0];
    search.padding = [4.0, 8.0, 4.0, 8.0];
    search.role = Some("TextField".into());
    search.label = Some("Search".into());
    search.text = Some("Hello world".into());

    let mut root = WidgetSnapshot::default();
    root.id = 0;
    root.type_name = "View".into();
    root.display_label = "Root".into();
    root.bounds = [0.0, 0.0, 800.0, 600.0];
    root.children = vec![button, container, search];
    root
}

#[cfg(feature = "inspector")]
fn mock_inspector_data() -> InspectorData {
    let mut text_info = TextInspectorData::default();
    text_info.content = "Submit".into();
    text_info.font_size = 14.0;
    text_info.color = Color::WHITE;
    text_info.font_family = Some("Inter".into());
    text_info.font_weight = Some("600".into());

    let mut a11y = A11yInspectorData::default();
    a11y.role = "Button".into();
    a11y.label = Some("Submit".into());

    let mut data = InspectorData::default();
    data.view_id = lumina::ViewId(1);
    data.display_label = "Submit".into();
    data.bounds = Rect {
        x: 10.0,
        y: 10.0,
        width: 100.0,
        height: 40.0,
    };
    data.padding = [8.0; 4];
    data.children_count = 1;
    data.path = Some("Root > Button".into());
    data.background = Some(Color::hex(0x0066FF));
    data.corner_radii = Some([8.0; 4]);
    data.shape_name = "RoundedRect".into();
    data.display = lumina::Display::Flex;
    data.flex_direction = lumina::FlexDirection::Row;
    data.justify_content = lumina::JustifyContent::Center;
    data.align_items = lumina::AlignItems::Center;
    data.align_content = lumina::AlignContent::Stretch;
    data.gap = Some(8.0);
    data.overflow = lumina::Overflow::Visible;
    data.grid_auto_flow = lumina::GridAutoFlow::Row;
    data.grid_column = lumina::GridPlacement::Auto;
    data.grid_row = lumina::GridPlacement::Auto;
    data.text_info = Some(text_info);
    data.a11y = Some(a11y);
    data.parent_id = Some(lumina::ViewId(0));
    data.parent_bounds = Some(Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    });
    data
}

/// Inspector panel with tree + selected properties (dark mode).
#[cfg(feature = "inspector")]
pub fn inspector_panel() -> View {
    let mut panel = InspectorPanel::new();
    panel.set_mock_snapshot(mock_inspector_snapshot());
    panel.set_mock_selected_data(mock_inspector_data());
    panel.select(1);
    panel.build_test_view().unwrap()
}

/// Inspector panel in light mode.
#[cfg(feature = "inspector")]
pub fn inspector_panel_light() -> View {
    let mut panel = InspectorPanel::new();
    panel.set_dark_mode(false);
    panel.set_mock_snapshot(mock_inspector_snapshot());
    panel.set_mock_selected_data(mock_inspector_data());
    panel.select(1);
    panel.build_test_view().unwrap()
}

/// Inspector panel with no selection (empty state).
#[cfg(feature = "inspector")]
pub fn inspector_empty() -> View {
    let mut panel = InspectorPanel::new();
    panel.set_mock_snapshot(mock_inspector_snapshot());
    panel.build_test_view().unwrap()
}

/// Inspector panel showing Style tab.
#[cfg(feature = "inspector")]
pub fn inspector_style_tab() -> View {
    let mut panel = InspectorPanel::new();
    panel.set_mock_snapshot(mock_inspector_snapshot());
    panel.set_mock_selected_data(mock_inspector_data());
    panel.select(1);
    panel.set_active_tab(1);
    panel.build_test_view().unwrap()
}

/// Inspector panel showing State tab (a11y + text).
#[cfg(feature = "inspector")]
pub fn inspector_state_tab() -> View {
    let mut panel = InspectorPanel::new();
    panel.set_mock_snapshot(mock_inspector_snapshot());
    panel.set_mock_selected_data(mock_inspector_data());
    panel.select(1);
    panel.set_active_tab(2);
    panel.build_test_view().unwrap()
}

/// Inspector panel with `query` typed into its element search.
#[cfg(feature = "inspector")]
pub fn inspector_search(query: &str) -> View {
    let mut panel = InspectorPanel::new();
    panel.set_mock_snapshot(mock_inspector_snapshot());
    panel.set_search_query(query);
    panel.build_test_view().unwrap()
}

// =============================================================================
// Icon Catalog Scenes
// =============================================================================

/// One icon above its name: the icon 28 px in `color`, the name in `color`
/// at 0.6 of its alpha, in a 100 × 56 cell.
fn icon_cell(source: IconSource, name: &str, color: Color) -> View {
    vstack([
        icon(source).size(28.0).color(color).build(),
        View::new()
            .text(name)
            .font_size(11.0)
            .text_color(color.with_alpha(0.6))
            .text_centered(),
    ])
    .center()
    .gap(Space::Px(6.0))
    .build()
    .with_style(|s| s.width(100.0).height(56.0))
}

/// A section's title over its cells.
fn section_header(title: &str, color: Color) -> View {
    View::new()
        .text(title)
        .font_size(13.0)
        .text_color(color.with_alpha(0.5))
        .with_style(|s| {
            s.padding_left(Space::Px(8.0))
                .padding_top(Space::Px(10.0))
                .padding_bottom(Space::Px(4.0))
        })
}

/// Cells in rows of `cols`.
fn icon_grid(cells: Vec<View>, cols: usize) -> View {
    let mut rows: Vec<View> = Vec::new();
    let mut current_row: Vec<View> = Vec::new();
    for cell in cells {
        current_row.push(cell);
        if current_row.len() == cols {
            rows.push(
                hstack(std::mem::take(&mut current_row))
                    .gap(Space::Md)
                    .build(),
            );
        }
    }
    if !current_row.is_empty() {
        rows.push(hstack(current_row).gap(Space::Md).build());
    }
    vstack(rows).gap(Space::Md).build()
}

/// Every bundled icon, by section, each named by its file in `src/icons`.
pub fn icon_sections(icons: &WidgetIcons) -> Vec<(&'static str, Vec<(IconSource, &'static str)>)> {
    let i = icons;
    vec![
        (
            "Widget Chrome",
            vec![
                (i.chevron_down, "chevron_down"),
                (i.chevron_up, "chevron_up"),
                (i.chevron_right, "chevron_right"),
                (i.chevron_left, "chevron_left"),
                (i.close, "close"),
                (i.checkmark, "checkmark"),
                (i.disclosure_right, "disclosure_right"),
                (i.disclosure_down, "disclosure_down"),
                (i.sort_asc, "sort_asc"),
                (i.sort_desc, "sort_desc"),
            ],
        ),
        (
            "Actions",
            vec![
                (i.search, "search"),
                (i.plus, "plus"),
                (i.minus, "minus"),
                (i.undo, "undo"),
                (i.redo, "redo"),
                (i.copy, "copy"),
                (i.cut, "cut"),
                (i.paste, "paste"),
                (i.trash, "trash"),
                (i.refresh, "refresh"),
                (i.settings, "settings"),
            ],
        ),
        (
            "Navigation",
            vec![
                (i.arrow_left, "arrow_left"),
                (i.arrow_right, "arrow_right"),
                (i.arrow_up, "arrow_up"),
                (i.arrow_down, "arrow_down"),
                (i.home, "home"),
                (i.fullscreen, "fullscreen"),
                (i.fullscreen_exit, "fullscreen_exit"),
                (i.zoom_in, "zoom_in"),
                (i.zoom_out, "zoom_out"),
            ],
        ),
        (
            "Status",
            vec![(i.info, "info"), (i.warning, "warning"), (i.error, "error")],
        ),
        (
            "View",
            vec![
                (i.eye, "eye"),
                (i.eye_off, "eye_off"),
                (i.more_horizontal, "more_horizontal"),
                (i.menu, "menu"),
                (i.grid_view, "grid_view"),
                (i.list_view, "list_view"),
                (i.sidebar, "sidebar"),
                (i.filter, "filter"),
                (i.palette, "palette"),
            ],
        ),
        (
            "File",
            vec![
                (i.document, "document"),
                (i.document_new, "document_new"),
                (i.folder, "folder"),
                (i.folder_open, "folder_open"),
                (i.save, "save"),
                (i.download, "download"),
                (i.upload, "upload"),
            ],
        ),
        (
            "Media",
            vec![
                (i.play, "play"),
                (i.pause, "pause"),
                (i.stop, "stop"),
                (i.skip_forward, "skip_forward"),
                (i.skip_back, "skip_back"),
            ],
        ),
        (
            "Text Formatting",
            vec![
                (i.bold, "bold"),
                (i.italic, "italic"),
                (i.underline, "underline"),
                (i.align_left, "align_left"),
                (i.align_center, "align_center"),
                (i.align_right, "align_right"),
            ],
        ),
        (
            "Miscellaneous",
            vec![
                (i.star, "star"),
                (i.star_filled, "star_filled"),
                (i.link, "link"),
                (i.external_link, "external_link"),
                (i.drag_handle, "drag_handle"),
                (i.user, "user"),
                (i.lock, "lock"),
                (i.unlock, "unlock"),
                (i.calendar, "calendar"),
                (i.clock, "clock"),
                (i.pin, "pin"),
            ],
        ),
    ]
}

/// The catalog pages, by scene name, each with the sections it shows and the
/// height that holds them.
pub const ICON_PAGES: [(&str, &[&str], u32); 4] = [
    (
        "icons_chrome_and_actions",
        &["Widget Chrome", "Actions"],
        420,
    ),
    (
        "icons_nav_status_view",
        &["Navigation", "Status", "View"],
        460,
    ),
    (
        "icons_file_media_text",
        &["File", "Media", "Text Formatting"],
        420,
    ),
    ("icons_misc", &["Miscellaneous"], 220),
];

/// A catalog page: the named sections' icons in rows of six, in the theme's
/// text colour.
pub fn icon_page(sections: &[&str]) -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme
        .widget_icons()
        .expect("Widget icons must be loaded for the icon catalog");
    let color = theme.colors().text;
    let children = icon_sections(&icons)
        .into_iter()
        .filter(|(title, _)| sections.contains(title))
        .flat_map(|(title, cells)| {
            let cells = cells
                .into_iter()
                .map(|(source, name)| icon_cell(source, name, color))
                .collect();
            [section_header(title, color), icon_grid(cells, 6)]
        });
    vstack(children)
        .gap(Space::Xs)
        .padding(Space::Px(20.0))
        .build()
}

/// The icons Obsidian draws most, in its text colour on its surface: the
/// catalog's check of a second tint, light on dark.
pub fn icons_dark() -> View {
    let dark = ThemeContext::current_dark();
    let (bg, color) = (dark.colors().surface, dark.colors().text);
    let theme = ThemeContext::current_theme();
    let icons = theme
        .widget_icons()
        .expect("Widget icons must be loaded for the icon catalog");
    let cells = icons_dark_sample(&icons)
        .into_iter()
        .map(|(source, name)| icon_cell(source, name, color))
        .collect();
    vstack([section_header("Icons (Dark)", color), icon_grid(cells, 6)])
        .gap(Space::Xs)
        .padding(Space::Px(20.0))
        .build()
        .with_style(move |s| s.background(bg))
}

/// The icons [`icons_dark`] shows, each named by its file.
pub fn icons_dark_sample(icons: &WidgetIcons) -> Vec<(IconSource, &'static str)> {
    let i = icons;
    vec![
        (i.search, "search"),
        (i.plus, "plus"),
        (i.close, "close"),
        (i.undo, "undo"),
        (i.redo, "redo"),
        (i.copy, "copy"),
        (i.trash, "trash"),
        (i.settings, "settings"),
        (i.arrow_left, "arrow_left"),
        (i.arrow_right, "arrow_right"),
        (i.home, "home"),
        (i.info, "info"),
        (i.warning, "warning"),
        (i.error, "error"),
        (i.eye, "eye"),
        (i.save, "save"),
        (i.play, "play"),
        (i.bold, "bold"),
        (i.star, "star"),
        (i.lock, "lock"),
        (i.download, "download"),
        (i.filter, "filter"),
        (i.calendar, "calendar"),
        (i.pin, "pin"),
    ]
}

// =============================================================================
// Icon Slot Scenes
// =============================================================================

/// Text inputs with leading and trailing icons.
pub fn text_input_with_icons() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    let search_state = TextFieldState::new("lumina widgets");
    let password_state = TextFieldState::new("secret123");
    let empty_state = TextFieldState::new("");

    vstack([
        // Search field with leading magnifying glass
        label("Search field").font_size(11.0).build(),
        text_input(&search_state)
            .key("search")
            .leading_icon(icons.search)
            .placeholder("Search...")
            .build(),
        // Password field with trailing eye icon
        label("Password field").font_size(11.0).build(),
        text_input(&password_state)
            .key("password")
            .trailing_icon(icons.eye)
            .build(),
        // Both icons — search with clear button
        label("Search with clear").font_size(11.0).build(),
        text_input(&empty_state)
            .key("search-clear")
            .leading_icon(icons.search)
            .trailing_icon(icons.close)
            .placeholder("Type to search...")
            .build(),
    ])
    .gap(Space::Px(6.0))
    .padding(Space::Px(20.0))
    .build()
    .with_style(|s| s.width(350.0))
}

/// Empty fields with focus: the caret at the start, the placeholder dimmed
/// beside it. The caret rides an empty edit node, so the placeholder must
/// still sit exactly where typed text will.
pub fn text_fields_focused_empty() -> View {
    let name = TextFieldState::new("");
    let bio = TextFieldState::new("");
    vstack([
        text_input(&name)
            .key("name")
            .placeholder("Enter your name")
            .focused(true)
            .build(),
        text_area(&bio)
            .key("bio")
            .placeholder("Tell us about yourself")
            .rows(3)
            .focused(true)
            .build(),
    ])
    .gap(Space::Px(12.0))
    .padding(Space::Px(20.0))
    .build()
    .with_style(|s| s.width(350.0))
}

/// Text areas: fixed rows, resizable at rest (grip in the corner), resizable
/// after a drag (height comes from the signal, not the rows), and disabled
/// (no grip).
pub fn text_area_resizable() -> View {
    let fixed = TextFieldState::new("Fixed at three rows.\nNo grip.");
    let at_rest = TextFieldState::new("Resizable, still at its resting height.");
    let dragged =
        TextFieldState::new("Dragged taller than its rows.\nThe grip follows the bottom edge.");
    let disabled = TextFieldState::new("Disabled fields hide the grip.");

    vstack([
        label("rows(3)").font_size(11.0).build(),
        text_area(&fixed).key("fixed").rows(3).build(),
        label("resizable, at rest").font_size(11.0).build(),
        text_area(&at_rest)
            .key("at-rest")
            .rows(2)
            .resizable(&Signal::new(None))
            .build(),
        label("resizable, dragged to 110px").font_size(11.0).build(),
        text_area(&dragged)
            .key("dragged")
            .rows(2)
            .resizable(&Signal::new(Some(110.0)))
            .build(),
        label("resizable, disabled").font_size(11.0).build(),
        text_area(&disabled)
            .key("disabled")
            .rows(2)
            .disabled(true)
            .resizable(&Signal::new(None))
            .build(),
    ])
    .gap(Space::Px(6.0))
    .padding(Space::Px(20.0))
    .build()
    .with_style(|s| s.width(350.0))
}

/// Dialogs with type indicator icons.
pub fn dialog_with_icons() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    vstack([
        confirm_dialog(
            "Delete Project?",
            "This action cannot be undone. All files will be permanently removed.",
        )
        .icon(icons.warning)
        .danger(true)
        .confirm_label("Delete")
        .build(),
        alert_dialog(
            "Settings Saved",
            "Your preferences have been updated successfully.",
        )
        .icon(icons.info)
        .build(),
    ])
    .gap(Space::Lg)
    .padding(Space::Px(20.0))
    .build()
}

/// Tabs with per-tab leading icons.
pub fn tabs_with_icons() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    center_in_frame(
        tabs_static(&["Home", "Settings", "User"], 0)
            .icons(vec![
                Some(icons.home),
                Some(icons.settings),
                Some(icons.user),
            ])
            .build(),
    )
}

/// Segmented control with leading icons alongside labels.
pub fn segmented_control_with_icons() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    center_in_frame(
        segmented_control_static(&["List", "Grid", "Split"], Some(0))
            .key("seg-icons")
            .icons([icons.list_view, icons.grid_view, icons.sidebar])
            .build(),
    )
}

/// Icon-only segmented control with automatic hover tooltips.
pub fn segmented_control_icon_only() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    center_in_frame(
        segmented_control_static(&["List view", "Grid view", "Split view"], Some(1))
            .key("seg-icon-only")
            .icons([icons.list_view, icons.grid_view, icons.sidebar])
            .icon_only(true)
            .build(),
    )
}

/// Select trigger with a leading icon.
pub fn select_with_icon() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    vstack([
        select_static(&["Last 7 days", "Last 30 days", "Last year"], Some(0))
            .icon(icons.calendar)
            .build(),
        select_static(&["All files", "Documents", "Images"], None)
            .icon(icons.filter)
            .placeholder("Filter by type")
            .build(),
    ])
    .gap(Space::Px(12.0))
    .center()
    .padding(Space::Px(20.0))
    .build()
}

// =============================================================================
// Drag and Drop Scenes
// =============================================================================

/// Three cards, each made a drag source by `draggable`.
pub fn drag_sources() -> View {
    drag_source_cards(true)
}

/// The cards of [`drag_sources`], keyed by their name in lower case, made
/// drag sources or left as they are.
pub fn drag_source_cards(draggable_cards: bool) -> View {
    let cards: Vec<View> = [
        ("Red", "red", Color::hex(0xEF4444)),
        ("Green", "green", Color::hex(0x22C55E)),
        ("Blue", "blue", Color::hex(0x3B82F6)),
    ]
    .into_iter()
    .map(|(name, key, color)| {
        let card = View::new()
            .key(key)
            .text(name)
            .font_size(14.0)
            .text_color(Color::WHITE)
            .text_centered()
            .style(
                Style::new()
                    .width(120.0)
                    .height(60.0)
                    .background(color)
                    .corner_radius(Radius::Px(8.0))
                    .shadow(4.0, Color::BLACK.with_alpha(0.2), [0.0, 2.0]),
            );
        if draggable_cards {
            draggable(card, DragData::new(name.to_string())).build()
        } else {
            card
        }
    })
    .collect();

    hstack(cards)
        .gap(Space::Px(12.0))
        .center()
        .padding(Space::Xl)
        .build()
}

/// The fill of a drop slot at rest.
pub const SLOT_FILL: Color = Color::hex(0xF1F5F9);

/// A card to drag, keyed `"source"`, over three drop slots keyed `"slot-1"`
/// to `"slot-3"`, each taking the theme's highlight while a drag is over it.
pub fn drop_zones() -> View {
    let source = draggable(
        View::new()
            .key("source")
            .text("Card")
            .font_size(14.0)
            .text_color(Color::WHITE)
            .text_centered()
            .style(
                Style::new()
                    .width(120.0)
                    .height(60.0)
                    .background(Color::hex(0x6366F1))
                    .corner_radius(Radius::Px(8.0)),
            ),
        DragData::new("card".to_string()),
    )
    .build();
    let slots: Vec<View> = (1..=3)
        .map(|i| {
            let slot = View::new()
                .key(format!("slot-{i}"))
                .text(format!("Slot {i}"))
                .font_size(13.0)
                .text_color(Color::hex(0x94A3B8))
                .text_centered()
                .style(
                    Style::new()
                        .width(120.0)
                        .height(60.0)
                        .background(SLOT_FILL)
                        .corner_radius(Radius::Px(8.0))
                        .border(1.0, Color::hex(0xE2E8F0)),
                );
            drop_zone(slot).accepts::<String>().build()
        })
        .collect();

    vstack([source, hstack(slots).gap(Space::Px(12.0)).build()])
        .gap(Space::Md)
        .center()
        .padding(Space::Lg)
        .build()
}

/// The dark page [`drag_dark`] lays its source and slot on.
pub const DRAG_DARK_PAGE: Color = Color::hex(0x0F172A);
/// The fill of [`drag_dark`]'s source card.
pub const DRAG_DARK_CARD: Color = Color::hex(0x6366F1);

/// A drag source keyed `"source"` and a drop slot keyed `"zone"`, both given
/// the dark theme, on a dark page.
pub fn drag_dark() -> View {
    let card = View::new()
        .key("source")
        .text("Drag me")
        .font_size(14.0)
        .text_color(Color::hex(0xF1F5F9))
        .text_centered()
        .style(
            Style::new()
                .width(120.0)
                .height(60.0)
                .background(DRAG_DARK_CARD)
                .corner_radius(Radius::Px(8.0))
                .shadow(4.0, Color::BLACK.with_alpha(0.4), [0.0, 2.0]),
        );
    let (source, target) = lumina_ui::with_dark_theme(|| {
        let source = draggable(card, DragData::new("item")).build();

        let slot = View::new()
            .key("zone")
            .text("Drop here")
            .font_size(13.0)
            .text_color(Color::hex(0x94A3B8))
            .text_centered()
            .style(
                Style::new()
                    .width(120.0)
                    .height(60.0)
                    .background(Color::hex(0x1E293B))
                    .corner_radius(Radius::Px(8.0))
                    .border(1.0, Color::hex(0x334155)),
            );
        let target = drop_zone(slot).accepts::<&str>().build();
        (source, target)
    });

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(DRAG_DARK_PAGE)
                .center(),
        )
        .child(
            hstack([source, target])
                .gap(Space::Xl)
                .center()
                .padding(Space::Xxl)
                .build(),
        )
}

// =============================================================================
// Shortcut Label Scenes
// =============================================================================

/// Row of shortcut labels.
pub fn shortcut_labels() -> View {
    use lumina::{Key, Modifier, Shortcut};
    center_in_frame(
        hstack([
            shortcut_label(&Shortcut::save()).build(),
            shortcut_label(&Shortcut::redo()).build(),
            shortcut_label(&Shortcut::with_modifiers(
                [Modifier::Primary, Modifier::Alt],
                Key::T,
            ))
            .build(),
            shortcut_label(&Shortcut::key_only(Key::F5)).build(),
        ])
        .gap(Space::Lg)
        .build(),
    )
}

/// Shortcut overlay panel with several entries.
pub fn shortcut_overlay_panel() -> View {
    use lumina::{Shortcut, ShortcutRegistry};
    let mut registry = ShortcutRegistry::<String>::new();
    registry.register(Shortcut::save(), "Save".into());
    registry.register(Shortcut::open(), "Open".into());
    registry.register(Shortcut::copy(), "Copy".into());
    registry.register(Shortcut::paste(), "Paste".into());
    registry.register(Shortcut::undo(), "Undo".into());
    registry.register(Shortcut::redo(), "Redo".into());
    registry.register(Shortcut::find(), "Find".into());

    center_in_frame(shortcut_overlay(&registry).build())
}

// =============================================================================
// Tooltip Scenes
// =============================================================================

/// The key of the button a tooltip scene's tooltip hangs from.
pub const TOOLTIP_TRIGGER: &str = "tooltip-trigger";

/// A Save button whose top-left is at `at`, carrying a tooltip of `text`
/// placed by `placement` with no delay, on the page: what a tooltip test
/// hovers.
fn tooltip_scene(at: (f32, f32), text: &str, placement: lumina_ui::overlay::Alignment) -> View {
    let trigger = lumina_ui::overlay::Tooltip::new(text)
        .key(TOOLTIP_TRIGGER)
        .placement(placement)
        .delay(std::time::Duration::ZERO)
        .trigger(button("Save").build())
        .build();
    View::new().child(
        View::new()
            .style(Style::new().absolute().left(at.0).top(at.1))
            .child(trigger),
    )
}

/// Frosted's tooltip over its trigger.
pub fn tooltip_themed() -> View {
    tooltip_scene(
        (120.0, 64.0),
        "Save document (\u{2318}S)",
        lumina_ui::overlay::Alignment::Top,
    )
}

/// Obsidian's tooltip, in an app whose theme is Obsidian.
pub fn tooltip_dark() -> View {
    use lumina_ui::theme::{FrostedTheme, ObsidianTheme};
    ThemeContext::set_current(ThemeContext::new(ObsidianTheme::new(), FrostedTheme::new()));
    tooltip_scene(
        (120.0, 64.0),
        "Delete permanently",
        lumina_ui::overlay::Alignment::Top,
    )
}

/// The glass theme's tooltip, its measured label surface over a navy page
/// with an orange strip under its left half, so its blur reads.
pub fn tooltip_glass() -> View {
    use lumina_ui::theme::GlassTheme;
    let glass = GlassTheme::dark();
    ThemeContext::set_current(ThemeContext::new(glass.clone(), glass));
    let strip = View::new().style(
        Style::new()
            .absolute()
            .left(0.0)
            .top(0.0)
            .width(150.0)
            .height_percent(100.0)
            .background(TOOLTIP_GLASS_STRIP),
    );
    View::new()
        .style(Style::new().background(TOOLTIP_GLASS_PAGE))
        .child(strip)
        .child(tooltip_scene(
            (120.0, 64.0),
            "Delete permanently",
            lumina_ui::overlay::Alignment::Top,
        ))
}

/// The glass tooltip scene's page, in sRGB bytes so it reads exactly.
pub const TOOLTIP_GLASS_PAGE: Color = Color::rgb(0x1E, 0x3A, 0x8A);
/// The strip under the glass tooltip's left half.
pub const TOOLTIP_GLASS_STRIP: Color = Color::rgb(0xE0, 0x74, 0x2A);

/// A tooltip placed above its trigger, its pointer on its bottom edge.
pub fn tooltip_with_arrow_down() -> View {
    tooltip_scene(
        (120.0, 64.0),
        "Tooltip with arrow",
        lumina_ui::overlay::Alignment::Top,
    )
}

/// A tooltip placed below its trigger, its pointer on its top edge.
pub fn tooltip_with_arrow_up() -> View {
    tooltip_scene(
        (120.0, 8.0),
        "Below the trigger",
        lumina_ui::overlay::Alignment::Bottom,
    )
}

/// A tooltip wider than the room left of its trigger, which sits by the
/// frame's left edge: the tooltip is held inside the frame, and its pointer
/// moves along its edge to stay over the trigger.
pub fn tooltip_arrow_offset() -> View {
    tooltip_scene(
        (4.0, 64.0),
        "Arrow shifted left",
        lumina_ui::overlay::Alignment::Top,
    )
}

/// The page of the scenes that float a white surface, in sRGB bytes so it
/// reads exactly.
pub const GRAY_PAGE: Color = Color::rgb(0xD0, 0xD0, 0xD4);

/// Centres a white surface on a gray page so its edges read.
fn tooltip_on_gray(tooltip: View) -> View {
    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(GRAY_PAGE)
                .center()
                .padding(Space::Px(24.0)),
        )
        .child(tooltip)
}

// =============================================================================
// Popover Scenes
// =============================================================================

/// The themed popover panel around representative content — locks the
/// shared chrome (background, border, radius, shadow, padding) every
/// popover gets. Renders through `popover_panel`, the exact surface the
/// resolver applies, so chrome drift shows up here.
pub fn popover_panel_themed() -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let content = vstack([
        label("Popover").font_size(13.0).color(colors.text).build(),
        View::new().style(
            Style::new()
                .width(140.0)
                .height(64.0)
                .corner_radius(Radius::Px(4.0))
                .background(colors.primary.with_alpha(0.25)),
        ),
    ])
    .gap(Space::Md)
    .build();

    tooltip_on_gray(lumina_ui::popover_panel(content))
}

/// The swatch colours, in sRGB bytes so a well reads exactly.
const SWATCH_RED: Color = Color::rgb(0xDB, 0x47, 0x38);
const SWATCH_BLUE: Color = Color::rgba(0x33, 0x73, 0xE6, 0x73);
const SWATCH_GREEN: Color = Color::rgb(0x4D, 0xB3, 0x66);

/// Closed swatches: opaque, translucent over a checkerboard, and disabled.
pub fn color_swatch_row() -> View {
    use lumina_ui::widgets::{ColorSwatchState, color_swatch};

    let opaque = ColorSwatchState::new(SWATCH_RED);
    let translucent = ColorSwatchState::new(SWATCH_BLUE);
    let disabled = ColorSwatchState::new(SWATCH_GREEN);

    tooltip_on_gray(
        hstack([
            color_swatch(&opaque).label("Opaque").build(),
            color_swatch(&translucent).label("Translucent").build(),
            color_swatch(&disabled)
                .label("Disabled")
                .disabled(true)
                .build(),
        ])
        .gap(Space::Px(12.0))
        .build(),
    )
}

/// The translucent swatch open: its picker in the popover the overlay host
/// opens from it, with room below the swatch for it. Render with the
/// harness's overlays on.
pub fn color_swatch_open() -> View {
    use lumina_ui::widgets::{ColorSwatchState, color_swatch};

    let state = ColorSwatchState::new(SWATCH_BLUE);
    state.open.set(true);
    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(Color::hex(0xD0D0D4))
                .padding(Space::Px(24.0)),
        )
        .child(color_swatch(&state).label("Translucent").build())
}

/// Three xy pads with the dot at min, center, and max — locks the pad
/// chrome (background, border, center guides) and the dot's inset-track
/// positioning at the extremes.
pub fn xy_pad_positions() -> View {
    use lumina_ui::widgets::xy_pad;

    let make = |x: f32, y: f32, key: &str| {
        let sx = Signal::new(x);
        let sy = Signal::new(y);
        xy_pad(&sx, &sy).key(key).build()
    };

    tooltip_on_gray(
        hstack([
            make(0.0, 0.0, "pad-min"),
            make(0.5, 0.5, "pad-center"),
            make(1.0, 1.0, "pad-max"),
        ])
        .gap(Space::Lg)
        .build(),
    )
}

// =============================================================================
// Toolbar Scenes
// =============================================================================

/// A text toolbar with everything the image viewer's library bar holds:
/// text buttons, an axis label before a select dressed for the bar, a
/// readout at the quiet end, and an engaged toggle. One rhythm — every item
/// the same height on the same line, the select as wide as its value.
pub fn toolbar_text_and_select() -> View {
    let selected = Signal::new(Some(0));
    toolbar(vec![
        ToolbarItem::text("Open…", || {}),
        ToolbarItem::text("Folder…", || {}),
        ToolbarItem::Separator,
        ToolbarItem::select("Sort", ["Name", "Pixels"], &selected),
        ToolbarItem::Spacer,
        ToolbarItem::label("13 photographs"),
        ToolbarItem::text("Info", || {}).toggled(true),
    ])
    .content_inset(Space::Px(24.0))
    .build()
}

/// A toolbar whose picker is one icon wide: the palette menu item between
/// plain icon items. Locks the menu button's toolbar dress — the same square,
/// radius and icon size as the items beside it, so a choice does not announce
/// itself as a different kind of control.
pub fn toolbar_menu_item() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    toolbar(vec![
        ToolbarItem::icon(icons.undo, "Undo", || {}),
        ToolbarItem::icon(icons.redo, "Redo", || {}),
        ToolbarItem::Separator,
        ToolbarItem::menu(
            icons.palette,
            "Theme",
            vec![
                menu_item("Frosted").checked(true).into(),
                menu_item("Obsidian").checked(false).into(),
                menu_item("Ember").checked(false).into(),
            ],
        ),
        ToolbarItem::Spacer,
        ToolbarItem::text("Info", || {}),
    ])
    .content_inset(Space::Px(24.0))
    .build()
}

/// A menu button outside a bar, in its standalone dress: an icon button's
/// square and padding, since that is what it stands beside there.
pub fn menu_button_standalone() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    tooltip_on_gray(
        menu_button(icons.palette, "Theme")
            .entries(vec![
                menu_item("Frosted").checked(true).into(),
                menu_item("Obsidian").checked(false).into(),
            ])
            .build(),
    )
}

/// Icon items, a separator, a disabled item, and a spacer sending Settings
/// to the trailing end.
pub fn toolbar_basic() -> View {
    let theme = ThemeContext::current_theme();
    let icons = theme.widget_icons().expect("Widget icons must be loaded");

    toolbar(vec![
        ToolbarItem::icon(icons.undo, "Undo", || {}),
        ToolbarItem::icon(icons.redo, "Redo", || {}),
        ToolbarItem::Separator,
        ToolbarItem::icon(icons.cut, "Cut", || {}),
        ToolbarItem::icon(icons.copy, "Copy", || {}),
        ToolbarItem::icon_disabled(icons.paste, "Paste"),
        ToolbarItem::Spacer,
        ToolbarItem::icon(icons.settings, "Settings", || {}),
    ])
    .build()
}

// =============================================================================
// Breadcrumb Scenes
// =============================================================================

/// Breadcrumb with several path segments.
pub fn breadcrumb_basic() -> View {
    center_in_frame(breadcrumb(&["Home", "Documents", "Projects", "lumina-ui"]).build())
}

/// Breadcrumb with truncation (long path collapsed to first + … + tail).
pub fn breadcrumb_truncated() -> View {
    center_in_frame(
        breadcrumb(&[
            "Root", "Category", "Section", "Group", "Item A", "Item B", "Detail",
        ])
        .truncate(4)
        .build(),
    )
}

// =============================================================================
// Status Bar Scenes
// =============================================================================

/// Status bar with left, center, and right sections.
pub fn status_bar_basic() -> View {
    status_bar()
        .left(vec![View::new().text("Ready")])
        .center(vec![View::new().text("Ln 42, Col 8")])
        .right(vec![
            View::new().text("UTF-8"),
            View::new().text("LF"),
            View::new().text("Spaces: 4"),
        ])
        .build()
}

// =============================================================================
// Badge & Chip Scenes
// =============================================================================

/// Badge variants.
pub fn badge_variants() -> View {
    center_in_frame(
        hstack([
            badge("Default").build(),
            badge("3").variant(BadgeVariant::Info).build(),
            badge("NEW").variant(BadgeVariant::Success).build(),
            badge("!").variant(BadgeVariant::Warning).build(),
            badge("Error").variant(BadgeVariant::Error).build(),
        ])
        .gap(Space::Md)
        .build(),
    )
}

/// Chip states.
pub fn chip_states() -> View {
    center_in_frame(
        hstack([
            chip("Rust").build(),
            chip("Go").selected(true).build(),
            chip("Python").removable(|| {}).build(),
        ])
        .gap(Space::Md)
        .build(),
    )
}

// =============================================================================
// High Contrast Theme Scenes
// =============================================================================

use lumina_ui::theme::HighContrastTheme;

/// Button variants in high contrast, light or dark as `hc` is.
pub fn hc_buttons(hc: &HighContrastTheme) -> View {
    ThemeContext::set_current(ThemeContext::new(hc.clone(), hc.clone()));
    center_in_frame(
        vstack([
            hstack([
                button("Primary")
                    .variant(ButtonVariant::Primary)
                    .theme(hc)
                    .build(),
                button("Secondary")
                    .variant(ButtonVariant::Secondary)
                    .theme(hc)
                    .build(),
                button("Ghost")
                    .variant(ButtonVariant::Ghost)
                    .theme(hc)
                    .build(),
                button("Danger")
                    .variant(ButtonVariant::Danger)
                    .theme(hc)
                    .build(),
            ])
            .gap(Space::Md)
            .build(),
            hstack([button("Disabled")
                .variant(ButtonVariant::Primary)
                .disabled(true)
                .theme(hc)
                .build()])
            .gap(Space::Md)
            .build(),
        ])
        .gap(Space::Px(12.0))
        .build(),
    )
}

/// Form controls in high contrast theme: checkbox, toggle, radio.
pub fn hc_form_controls(hc: &HighContrastTheme) -> View {
    use lumina_ui::widgets::{checkbox, radio_group, toggle};
    ThemeContext::set_current(ThemeContext::new(hc.clone(), hc.clone()));
    let on = Signal::new(true);
    let off = Signal::new(false);
    let selected = Signal::new(1usize);
    center_in_frame(
        vstack([
            hstack([
                checkbox(true, "Checked").theme(hc).build(),
                checkbox(false, "Unchecked").theme(hc).build(),
            ])
            .gap(Space::Lg)
            .build(),
            hstack([
                toggle(&on, "On").theme(hc).build(),
                toggle(&off, "Off").theme(hc).build(),
            ])
            .gap(Space::Lg)
            .build(),
            radio_group(&["Option A", "Option B", "Option C"], &selected)
                .theme(hc)
                .horizontal()
                .build(),
        ])
        .gap(Space::Lg)
        .build(),
    )
}

/// Text input and slider in high contrast theme.
pub fn hc_inputs(hc: &HighContrastTheme) -> View {
    use lumina_ui::widgets::slider;
    ThemeContext::set_current(ThemeContext::new(hc.clone(), hc.clone()));
    let text_state = TextFieldState::new("Hello, world!");
    let slider_val = Signal::new(60.0f32);
    center_in_frame(
        vstack([
            text_input(&text_state)
                .theme(hc)
                .placeholder("Type here...")
                .key("field")
                .build(),
            slider(&slider_val).theme(hc).key("slider").build(),
        ])
        .gap(Space::Lg)
        .build()
        .with_style(|s| s.width(280.0)),
    )
}

/// Tabs and progress in high contrast theme.
pub fn hc_tabs_progress(hc: &HighContrastTheme) -> View {
    use lumina_ui::widgets::{progress_bar, spinner};
    ThemeContext::set_current(ThemeContext::new(hc.clone(), hc.clone()));
    center_in_frame(
        vstack([
            tabs_static(&["General", "Appearance", "Advanced"], 0)
                .theme(hc)
                .build(),
            progress_bar(0.65).theme(hc).build(),
            spinner().theme(hc).build(),
        ])
        .gap(Space::Lg)
        .build(),
    )
}

/// Panel with content in high contrast theme.
pub fn hc_panel(hc: &HighContrastTheme) -> View {
    use lumina_ui::widgets::panel;
    ThemeContext::set_current(ThemeContext::new(hc.clone(), hc.clone()));
    center_in_frame(panel().theme(hc).build(vec![
        label("High Contrast Panel").build(),
        label("2px borders, no shadows, no blur.").build(),
    ]))
}

/// Menu in high contrast theme.
pub fn hc_menu(hc: &HighContrastTheme) -> View {
    ThemeContext::set_current(ThemeContext::new(hc.clone(), hc.clone()));
    center_in_frame(
        menu(vec![
            menu_item("New File").shortcut(Shortcut::new_file()).into(),
            menu_item("Open...").shortcut(Shortcut::open()).into(),
            menu_separator(),
            menu_section("Recent"),
            menu_item("Document.txt").into(),
            menu_item("Notes.md").into(),
        ])
        .theme(hc)
        .build(),
    )
}

/// Dialog in high contrast theme.
pub fn hc_dialog(hc: &HighContrastTheme) -> View {
    ThemeContext::set_current(ThemeContext::new(hc.clone(), hc.clone()));
    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(hc.colors().background)
                .center()
                .padding(Space::Px(32.0)),
        )
        .child(
            confirm_dialog("Delete File?", "This action cannot be undone.")
                .theme(hc)
                .danger(true)
                .confirm_label("Delete")
                .build(),
        )
}

// =============================================================================
// Profiler Panel Scenes
// =============================================================================

#[cfg(feature = "profiler")]
use lumina::compositor::{CpuSpan, ProfileSummary, RollingStat};
#[cfg(feature = "profiler")]
use lumina_ui::tools::ProfilerPanel;
#[cfg(feature = "profiler")]
use lumina_ui::{FrameDetail, ProfileSnapshot, TimelineBar};

/// The frame index [`profiler_panel_selected`] selects: the over-budget spike.
#[cfg(feature = "profiler")]
pub const PROFILER_SPIKE: usize = 42;

/// The wall times, in µs, of the 60 frames the profiler scenes chart: about
/// 8 ms with some variation, well within a 60 fps budget, one frame near the
/// budget and one spike over it, so the chart shows every band.
#[cfg(feature = "profiler")]
pub fn profiler_frame_times() -> Vec<f64> {
    (0..60)
        .map(|i| match i {
            PROFILER_SPIKE => 22000.0,
            17 => 14000.0,
            _ => 8000.0 + (i as f64 * 37.0).sin() * 2000.0,
        })
        .collect()
}

#[cfg(feature = "profiler")]
fn mock_profiler_timeline() -> Vec<TimelineBar> {
    profiler_frame_times()
        .into_iter()
        .map(TimelineBar::new)
        .collect()
}

#[cfg(feature = "profiler")]
fn mock_rolling_stat(min: f64, max: f64, avg: f64, p95: f64) -> RollingStat {
    let mut s = RollingStat::default();
    s.min = min;
    s.max = max;
    s.avg = avg;
    s.p95 = p95;
    s
}

#[cfg(feature = "profiler")]
fn mock_cpu_span(label: &'static str, duration_us: f64) -> CpuSpan {
    let mut s = CpuSpan::default();
    s.label = label;
    s.duration_us = duration_us;
    s
}

/// Builds a mock ProfileSummary with realistic values.
#[cfg(feature = "profiler")]
fn mock_profiler_summary() -> ProfileSummary {
    let mut summary = ProfileSummary::default();
    summary.frame_time = mock_rolling_stat(6200.0, 22000.0, 8400.0, 11000.0);
    summary.gpu_time = mock_rolling_stat(900.0, 1800.0, 1150.0, 1500.0);
    summary.fps = 58.5;
    summary.cpu_phases = vec![
        ("prepare", mock_rolling_stat(800.0, 2200.0, 1200.0, 1800.0)),
        ("render", mock_rolling_stat(1500.0, 4000.0, 2400.0, 3200.0)),
        ("submit", mock_rolling_stat(200.0, 800.0, 400.0, 600.0)),
    ];
    summary.frame_count = 60;
    summary
}

/// Builds mock FrameDetail for a normal frame.
#[cfg(feature = "profiler")]
fn mock_profiler_detail() -> FrameDetail {
    FrameDetail::mock(
        1042,
        8400.0,
        vec![
            mock_cpu_span("prepare", 1200.0),
            mock_cpu_span("render", 2400.0),
            mock_cpu_span("submit", 400.0),
            mock_cpu_span("convert_quads", 600.0),
        ],
    )
}

/// Profiler panel with timeline + frame details (dark mode).
#[cfg(feature = "profiler")]
pub fn profiler_panel() -> View {
    let mut panel = ProfilerPanel::new();
    panel.set_mock_snapshot(ProfileSnapshot::new(
        mock_profiler_summary(),
        mock_profiler_timeline(),
        Some(mock_profiler_detail()),
    ));
    panel.build_test_view().unwrap()
}

/// Profiler panel with a spike frame selected.
#[cfg(feature = "profiler")]
pub fn profiler_panel_selected() -> View {
    let mut panel = ProfilerPanel::new();
    let timeline = mock_profiler_timeline();
    let spike_detail = FrameDetail::mock(
        1084,
        22000.0,
        vec![
            mock_cpu_span("prepare", 3800.0),
            mock_cpu_span("render", 12000.0),
            mock_cpu_span("submit", 1200.0),
        ],
    );
    panel.set_mock_snapshot(ProfileSnapshot::new(
        mock_profiler_summary(),
        timeline,
        Some(spike_detail),
    ));
    panel.set_selected_frame(Some(PROFILER_SPIKE));
    panel.build_test_view().unwrap()
}

// =============================================================================
// Navigation Scenes
// =============================================================================

/// A `NavigationStack` rendering a pushed detail screen (header with a back
/// affordance + title, over body content). Light theme.
pub fn navigation_screen() -> View {
    use lumina::ColorScheme;
    use lumina_ui::theme::ThemeContext;
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    navigation_scene()
}

/// The same navigation screen in the dark theme.
pub fn navigation_screen_dark() -> View {
    use lumina::ColorScheme;
    use lumina_ui::theme::ThemeContext;
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    navigation_scene()
}

/// Builds a two-deep navigation stack and renders its top (detail) screen.
/// Self-contained so the test does not depend on the example crate.
fn navigation_scene() -> View {
    use lumina_ui::{NavPath, NavigationStack};

    let nav = NavPath::new(0u32);
    nav.push(1u32);

    NavigationStack::new(&nav)
        .destination(|route, _scope| {
            let theme = ThemeContext::current_theme();
            let colors = theme.colors();

            let header = hstack([
                button("‹ Back").variant(ButtonVariant::Ghost).build(),
                label(format!("Item {route}")).title().build(),
            ])
            .gap(Space::Sm)
            .build();

            let body = vstack([
                label("Detail content for this screen.").build(),
                button("Filters").variant(ButtonVariant::Secondary).build(),
            ])
            .gap(Space::Md)
            .build();

            // The screen fills its frame the way the runner fills an app
            // root: without a width the divider's 100% has nothing to
            // resolve against, and without a height the frame below the
            // content is the harness's clear rather than the theme's page.
            vstack([header, lumina_ui::divider().build(), body])
                .gap(Space::Md)
                .padding(Space::Lg)
                .build()
                .with_style(move |s| {
                    s.background(colors.background)
                        .width_percent(100.0)
                        .height_percent(100.0)
                })
        })
        .screen_label(|route| format!("Item {route}"))
        .build()
}

/// Centers a view in a frame with some padding.
///
/// This provides consistent positioning for single-widget tests.
/// An uncompressed 24-bit BMP with a deterministic pattern: a diagonal
/// gradient crossed by darker bands, so a downscale and a corner radius both
/// have something to show.
///
/// Hand-built rather than encoded, which keeps a fixture for one scene from
/// costing the test suite an image-encoding dependency.
fn gradient_bmp(width: u32, height: u32) -> Vec<u8> {
    // Each row is padded to a 4-byte boundary, bottom-up, and BGR-ordered.
    let row_stride = (width as usize * 3).div_ceil(4) * 4;
    let pixel_bytes = row_stride * height as usize;
    let header_bytes = 14 + 40;

    let mut bmp = Vec::with_capacity(header_bytes + pixel_bytes);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&((header_bytes + pixel_bytes) as u32).to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes()); // reserved
    bmp.extend_from_slice(&(header_bytes as u32).to_le_bytes()); // pixel offset
    bmp.extend_from_slice(&40u32.to_le_bytes()); // DIB header size
    bmp.extend_from_slice(&(width as i32).to_le_bytes());
    bmp.extend_from_slice(&(height as i32).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes()); // planes
    bmp.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel
    bmp.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB, no compression
    bmp.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    bmp.extend_from_slice(&[0u8; 16]); // resolution, palette counts

    for row in 0..height {
        let y = height - 1 - row; // bottom-up
        for x in 0..width {
            let [r, g, b] = gradient_texel(x, y, width, height);
            bmp.extend_from_slice(&[b, g, r]);
        }
        bmp.resize(bmp.len() + (row_stride - width as usize * 3), 0);
    }
    bmp
}

/// The size of the image the image scenes decode: no larger than lumina's
/// smallest decode step (256 on the longest edge), so its texels reach the
/// texture as encoded, unresampled, and a test can predict the frame from
/// them.
pub const GRADIENT_SIZE: (u32, u32) = (240, 120);

/// Texel `(x, y)` of a `width × height` gradient, top row first, as sRGB
/// bytes: a ramp in each channel with every fifth diagonal 8 px block dimmed.
pub fn gradient_texel(x: u32, y: u32, width: u32, height: u32) -> [u8; 3] {
    let u = x as f32 / width as f32;
    let v = y as f32 / height as f32;
    let banded = (x / 8 + y / 8).is_multiple_of(5);
    let shade = if banded { 0.45 } else { 1.0 };
    let r = (40.0 + 200.0 * u) * shade;
    let g = (60.0 + 150.0 * v) * shade;
    let b = (200.0 - 120.0 * (u + v) * 0.5) * shade;
    [r as u8, g as u8, b as u8]
}

/// A gallery card: a photograph decoded by the engine, cropped to fill a
/// rounded tile of a different aspect. The tile is keyed `"image"`.
pub fn image_bytes_card() -> View {
    let (width, height) = GRADIENT_SIZE;
    center_in_frame(
        image_bytes(gradient_bmp(width, height))
            .alt("A gradient test pattern")
            .fit(lumina::ImageFit::Cover)
            .width(160.0)
            .height(120.0)
            .corner_radius(Radius::Px(12.0))
            .build()
            .key("image"),
    )
}

/// The same wide source letterboxed instead of cropped, which is the other
/// half of what `fit` decides. The box is keyed `"image"`.
pub fn image_bytes_contain() -> View {
    let (width, height) = GRADIENT_SIZE;
    center_in_frame(
        image_bytes(gradient_bmp(width, height))
            .alt("A gradient test pattern, letterboxed")
            .fit(lumina::ImageFit::Contain)
            .width(160.0)
            .height(120.0)
            .build()
            .key("image"),
    )
}

/// A static state a button can be built in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Rest,
    Hovered,
    Pressed,
    Focused,
}

/// A `variant` button labelled "Save", alone in its frame under `theme`, in
/// the static `face`: what a live pointer or keyboard is compared with.
pub fn lone_button<T: Theme + Clone + 'static>(
    theme: &T,
    variant: ButtonVariant,
    face: Face,
) -> View {
    ThemeContext::set_current(ThemeContext::new(theme.clone(), theme.clone()));
    center_in_frame(
        button("Save")
            .variant(variant)
            .hovered(face == Face::Hovered)
            .pressed(face == Face::Pressed)
            .focused(face == Face::Focused)
            .build(),
    )
}

pub fn center_in_frame(view: View) -> View {
    vstack([view]).center().padding(Space::Xxl).build()
}

/// `view` filling a page of `color`; as a scene's root, the runner fills
/// the frame with it.
pub fn on_page(color: Color, view: View) -> View {
    View::new()
        .style(Style::new().column().background(color))
        .child(view.with_style(|s| s.flex_grow(1.0)))
}

/// `view` on the dark theme's page in a light app: what a widget's
/// `.dark()` is for.
pub fn on_dark_page(view: View) -> View {
    on_page(ThemeContext::current_dark().colors().background, view)
}

// =============================================================================
// Aqua Theme Scenes
// =============================================================================

/// Aqua gel buttons: primary (blue gel) and secondary (silver gel) across
/// rest / hovered / pressed / focused, over the theme's window gray — the
/// translucent gel body composites against it like the reference.
pub fn aqua_buttons() -> View {
    use lumina_ui::theme::{AquaTheme, aqua_palette};
    let aqua = AquaTheme::new();
    ThemeContext::set_current(ThemeContext::new(aqua.clone(), AquaTheme::graphite()));

    let row = |variant: ButtonVariant| {
        hstack([
            button("Save").variant(variant).theme(&aqua).build(),
            button("Save")
                .variant(variant)
                .hovered(true)
                .theme(&aqua)
                .build(),
            button("Save")
                .variant(variant)
                .pressed(true)
                .theme(&aqua)
                .build(),
            button("Save")
                .variant(variant)
                .focused(true)
                .theme(&aqua)
                .build(),
        ])
        .gap(Space::Lg)
        .build()
    };

    center_in_frame(
        vstack([
            row(ButtonVariant::Primary),
            row(ButtonVariant::Secondary),
            hstack([
                button("Off")
                    .variant(ButtonVariant::Primary)
                    .disabled(true)
                    .theme(&aqua)
                    .build(),
                button("Ghost")
                    .variant(ButtonVariant::Ghost)
                    .theme(&aqua)
                    .build(),
                button("Delete")
                    .variant(ButtonVariant::Danger)
                    .theme(&aqua)
                    .build(),
            ])
            .gap(Space::Lg)
            .build(),
        ])
        .gap(Space::Px(20.0))
        .build(),
    )
    .with_style(|s| s.background(aqua_palette::BACKGROUND))
}

/// The widget sweep over pinstripes: gel buttons alongside every glossy Aqua
/// control (tabs, recessed field, pop-up select, checkboxes, radios, toggle,
/// slider, rippled progress bar, chasing-dots spinner, and always-visible
/// Aqua scrollbar). The pinstripe declares its 8px period in pixels, so it
/// renders 4px bands at any canvas size.
pub fn aqua_widgets() -> View {
    aqua_widgets_with(
        lumina_ui::theme::AquaTheme::new(),
        lumina_ui::theme::AquaTheme::graphite(),
        0,
    )
}

/// The same Aqua widget sweep in the Graphite appearance.
pub fn aqua_graphite_widgets() -> View {
    aqua_widgets_with(
        lumina_ui::theme::AquaTheme::graphite(),
        lumina_ui::theme::AquaTheme::new(),
        1,
    )
}

fn aqua_widgets_with(
    aqua: lumina_ui::theme::AquaTheme,
    alt: lumina_ui::theme::AquaTheme,
    appearance_idx: usize,
) -> View {
    use lumina_ui::label;
    use lumina_ui::theme::aqua_palette;
    use lumina_ui::widgets::{
        NumberInputState, number_input, progress_bar, radio_group, scroll_view,
        segmented_control_static, select_static, slider, spinner, toggle,
    };
    ThemeContext::set_current(ThemeContext::new(aqua.clone(), alt));

    let text_state = TextFieldState::new("Aqua");
    let num_state = NumberInputState::new(42.0);
    let slider_val = Signal::new(60.0f32);
    let on = Signal::new(true);
    let choice = Signal::new(1usize);

    let scroll_items = vstack((1..=12).map(|i| label(format!("Document {i}")).build()))
        .gap(Space::Xs)
        .build()
        .with_style(|s| s.padding(Space::Sm));
    let scroller = scroll_view(scroll_items)
        .viewport_height(100.0)
        .content_height(280.0)
        .theme(&aqua)
        .build()
        .with_style(|s| {
            s.width_percent(100.0)
                .background(Color::WHITE)
                .border(1.0, aqua_palette::BORDER)
                .corner_radius(Radius::Px(3.0))
        });

    center_in_frame(
        vstack([
            hstack([
                button("Save").theme(&aqua).build(),
                button("Cancel")
                    .variant(ButtonVariant::Secondary)
                    .theme(&aqua)
                    .build(),
            ])
            .gap(Space::Lg)
            .build(),
            tabs_static(&["General", "Appearance", "Advanced"], 0)
                .theme(&aqua)
                .build(),
            segmented_control_static(&["Day", "Week", "Month"], Some(0))
                .key("aqua-seg")
                .theme(&aqua)
                .build(),
            hstack([
                text_input(&text_state)
                    .theme(&aqua)
                    .placeholder("Type here...")
                    .key("field")
                    .build()
                    .with_style(|s| s.flex_grow(1.0).min_width(90.0)),
                number_input(&num_state)
                    .key("qty")
                    .width(84.0)
                    .theme(&aqua)
                    .build()
                    .with_style(|s| s.flex_shrink(0.0)),
                select_static(&["Blue", "Graphite"], Some(appearance_idx))
                    .theme(&aqua)
                    .build()
                    .with_style(|s| s.min_width(130.0)),
            ])
            .gap(Space::Md)
            .build(),
            hstack([
                checkbox(true, "Checked").theme(&aqua).build(),
                checkbox(false, "Unchecked").theme(&aqua).build(),
                toggle(&on, "On").theme(&aqua).build(),
            ])
            .gap(Space::Md)
            .build(),
            radio_group(&["Small", "Medium", "Large"], &choice)
                .horizontal()
                .theme(&aqua)
                .build(),
            slider(&slider_val).theme(&aqua).key("slider").build(),
            hstack([
                progress_bar(0.65)
                    .theme(&aqua)
                    .build()
                    .with_style(|s| s.flex_grow(1.0)),
                spinner().theme(&aqua).build(),
            ])
            .gap(Space::Md)
            .build(),
            scroller,
        ])
        .gap(Space::Px(12.0))
        .build(),
    )
    .with_style(move |s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .inline_gradient(
                lumina::Gradient::linear(90.0)
                    .stop(aqua_palette::BACKGROUND, 0.0)
                    .stop(aqua_palette::BACKGROUND, 0.5)
                    .stop(Color::WHITE, 0.5)
                    .stop(Color::WHITE, 1.0)
                    .repeating()
                    .period_px(8.0)
                    .build(),
            )
    })
}

/// The Graphite appearance's primary gel, for the accent-family contrast.
pub fn aqua_graphite_buttons() -> View {
    use lumina_ui::theme::{AquaTheme, aqua_palette};
    let graphite = AquaTheme::graphite();
    ThemeContext::set_current(ThemeContext::new(graphite.clone(), AquaTheme::new()));

    center_in_frame(
        hstack([
            button("Save").theme(&graphite).build(),
            button("Save").pressed(true).theme(&graphite).build(),
            button("Save").focused(true).theme(&graphite).build(),
        ])
        .gap(Space::Lg)
        .build(),
    )
    .with_style(|s| s.background(aqua_palette::BACKGROUND))
}

/// A truncating gel button beside a fixed one: with room it hugs its label;
/// in the narrow row it shrinks, its label ellipsized and its highlights
/// tracking the narrower capsule. The label is the button's own text and
/// the highlights its children, so this is text on a view with children.
pub fn aqua_button_truncated() -> View {
    use lumina_ui::theme::{AquaTheme, aqua_palette};
    let aqua = AquaTheme::new();
    ThemeContext::set_current(ThemeContext::new(aqua.clone(), AquaTheme::graphite()));

    let row = |width: f32| {
        hstack([
            button("Cancel")
                .variant(ButtonVariant::Secondary)
                .theme(&aqua)
                .build()
                .with_style(|s| s.flex_shrink(0.0)),
            button("Save changes").theme(&aqua).truncate().build(),
        ])
        .gap(Space::Lg)
        .build()
        .with_style(|s| s.width(width))
    };

    center_in_frame(
        vstack([row(320.0), row(236.0)])
            .gap(Space::Px(20.0))
            .build(),
    )
    .with_style(|s| s.background(aqua_palette::BACKGROUND))
}

// =============================================================================
// Vista Theme Scenes
// =============================================================================

/// Aero command buttons across rest / hovered / pressed / focused. The hovered
/// column is the load-bearing one: Aero's pointer state *recolors* the face
/// blue rather than lightening it, which is what `ButtonSurface::hover_fill`
/// exists for.
pub fn vista_buttons() -> View {
    use lumina_ui::theme::{VistaTheme, vista_palette};
    let vista = VistaTheme::new();
    ThemeContext::set_current(ThemeContext::new(vista.clone(), VistaTheme::graphite()));

    let row = |variant: ButtonVariant| {
        hstack([
            button("Save").variant(variant).theme(&vista).build(),
            button("Save")
                .variant(variant)
                .hovered(true)
                .theme(&vista)
                .build(),
            button("Save")
                .variant(variant)
                .pressed(true)
                .theme(&vista)
                .build(),
            button("Save")
                .variant(variant)
                .focused(true)
                .theme(&vista)
                .build(),
        ])
        .gap(Space::Px(14.0))
        .build()
    };

    center_in_frame(
        vstack([
            row(ButtonVariant::Primary),
            row(ButtonVariant::Secondary),
            hstack([
                button("Off")
                    .variant(ButtonVariant::Primary)
                    .disabled(true)
                    .theme(&vista)
                    .build(),
                button("Ghost")
                    .variant(ButtonVariant::Ghost)
                    .theme(&vista)
                    .build(),
                button("Delete")
                    .variant(ButtonVariant::Danger)
                    .theme(&vista)
                    .build(),
                button("Delete")
                    .variant(ButtonVariant::Danger)
                    .hovered(true)
                    .theme(&vista)
                    .build(),
            ])
            .gap(Space::Px(14.0))
            .build(),
        ])
        .gap(Space::Lg)
        .build(),
    )
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(vista_palette::BACKGROUND)
    })
}

/// The widget sweep: every control that wears a Vista Aero `Gloss` in one
/// image — buttons, raised active + recessed inactive tabs, sunken field,
/// number input with glossy steppers, bordered glossy select, dished
/// checkboxes and radios, sunken-track toggle, glossy slider, green progress
/// bar in its creased trough, and an always-visible vertical Aero scrollbar.
pub fn vista_widgets() -> View {
    use lumina_ui::theme::VistaTheme;
    vista_widgets_with(VistaTheme::new(), VistaTheme::graphite(), 0)
}

/// The same Vista widget sweep rendered with the Graphite appearance so every
/// accent-tinted control (buttons, selected tabs/fills, toggle, scrollbar)
/// stays slate-neutral.
pub fn vista_graphite_widgets() -> View {
    use lumina_ui::theme::VistaTheme;
    vista_widgets_with(VistaTheme::graphite(), VistaTheme::new(), 1)
}

fn vista_widgets_with(
    vista: lumina_ui::theme::VistaTheme,
    alt: lumina_ui::theme::VistaTheme,
    appearance_idx: usize,
) -> View {
    use lumina_ui::label;
    use lumina_ui::theme::vista_palette;
    use lumina_ui::widgets::{
        NumberInputState, number_input, progress_bar, radio_group, scroll_view, select_static,
        slider, toggle,
    };
    ThemeContext::set_current(ThemeContext::new(vista.clone(), alt));

    let text_state = TextFieldState::new("Documents");
    let num_state = NumberInputState::new(42.0);
    let slider_val = Signal::new(60.0f32);
    let on = Signal::new(true);
    let choice = Signal::new(1usize);

    let scroll_items = vstack((1..=12).map(|i| label(format!("Document {i}")).build()))
        .gap(Space::Xs)
        .build()
        .with_style(|s| s.padding(Space::Sm));
    let scroller = scroll_view(scroll_items)
        .viewport_height(100.0)
        .content_height(280.0)
        .theme(&vista)
        .build()
        .with_style(|s| {
            s.width_percent(100.0)
                .background(Color::WHITE)
                .border(1.0, vista_palette::FIELD_RIM)
                .corner_radius(Radius::Px(2.0))
        });

    center_in_frame(
        vstack([
            hstack([
                button("OK").theme(&vista).build(),
                button("Cancel")
                    .variant(ButtonVariant::Secondary)
                    .theme(&vista)
                    .build(),
            ])
            .gap(Space::Md)
            .build(),
            tabs_static(&["General", "Sharing", "Security"], 0)
                .theme(&vista)
                .build(),
            hstack([
                text_input(&text_state)
                    .theme(&vista)
                    .placeholder("Search")
                    .key("field")
                    .build()
                    .with_style(|s| s.flex_grow(1.0).min_width(110.0)),
                number_input(&num_state)
                    .key("qty")
                    .width(84.0)
                    .theme(&vista)
                    .build()
                    .with_style(|s| s.flex_shrink(0.0)),
                select_static(&["Aero Blue", "Graphite"], Some(appearance_idx))
                    .theme(&vista)
                    .build()
                    .with_style(|s| s.min_width(130.0)),
            ])
            .gap(Space::Md)
            .build(),
            hstack([
                checkbox(true, "Read-only").theme(&vista).build(),
                checkbox(false, "Hidden").theme(&vista).build(),
                toggle(&on, "Sync").theme(&vista).build(),
            ])
            .gap(Space::Px(14.0))
            .build(),
            radio_group(&["Small", "Medium", "Large"], &choice)
                .horizontal()
                .theme(&vista)
                .build(),
            slider(&slider_val).theme(&vista).key("slider").build(),
            progress_bar(0.65).theme(&vista).build(),
            scroller,
        ])
        .gap(Space::Px(12.0))
        .build(),
    )
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(vista_palette::BACKGROUND)
    })
}

/// Aero glass over the desktop it needs. The panel's material is the whole
/// point — a blurred, tinted, faintly noisy pane with a bright inner edge —
/// and it only reads as glass when there is something vibrant underneath.
/// The pane is keyed `"pane"`.
pub fn vista_glass() -> View {
    vista_window(true)
}

/// [`vista_glass`]'s desktop without the pane over it.
pub fn vista_glass_desktop() -> View {
    vista_window(false)
}

fn vista_window(with_pane: bool) -> View {
    use lumina_ui::theme::{VistaTheme, vista_palette};
    let vista = VistaTheme::new();
    ThemeContext::set_current(ThemeContext::new(vista.clone(), VistaTheme::graphite()));

    let field = View::new().style(
        Style::new()
            .absolute()
            .top(0.0)
            .left(0.0)
            .width_percent(100.0)
            .height_percent(100.0)
            .inline_gradient(
                lumina::Gradient::linear(160.0)
                    .stop(Color::hex(0x061A38), 0.0)
                    .stop(Color::hex(0x1E7FA8), 0.45)
                    .stop(Color::hex(0x061428), 1.0)
                    .build(),
            ),
    );

    // Hard-edged shapes under the pane, so the blur has an edge to soften.
    // A smooth gradient blurs to itself and would prove nothing.
    let icon = |x: f32, y: f32, color: Color| {
        View::new().style(
            Style::new()
                .absolute()
                .left(x)
                .top(y)
                .size(34.0, 34.0)
                .corner_radius(Radius::Px(5.0))
                .background(color),
        )
    };
    let desktop = View::new()
        .style(
            Style::new()
                .absolute()
                .top(0.0)
                .left(0.0)
                .width_percent(100.0)
                .height_percent(100.0),
        )
        .children(vec![
            field,
            icon(70.0, 96.0, Color::hex(0xFFD166)),
            icon(150.0, 130.0, Color::hex(0xEF476F)),
            icon(240.0, 92.0, Color::hex(0x06D6A0)),
            icon(320.0, 140.0, Color::hex(0xFFFFFF)),
        ]);

    // Window chrome, not a content panel: the glass is the frame, and the
    // body inside it is Vista's ordinary opaque window.
    let pane = View::new()
        .style(
            Style::new()
                .column()
                .width(300.0)
                .corner_radii([
                    Radius::Px(6.0),
                    Radius::Px(6.0),
                    Radius::Px(3.0),
                    Radius::Px(3.0),
                ])
                .padding(Space::Px(10.0))
                .gap(Space::Px(10.0))
                .with_material(vista.glass_material()),
        )
        .key("pane")
        .children(vec![
            label("Documents").subheading().build(),
            View::new()
                .style(
                    Style::new()
                        .column()
                        .padding(Space::Px(12.0))
                        .gap(Space::Px(8.0))
                        .corner_radius(Radius::Px(3.0))
                        .background(vista_palette::BACKGROUND),
                )
                .child(
                    hstack([
                        button("Open").theme(&vista).build(),
                        button("Cancel")
                            .variant(ButtonVariant::Secondary)
                            .theme(&vista)
                            .build(),
                    ])
                    .gap(Space::Md)
                    .build(),
                ),
        ]);

    View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(vista_palette::BACKGROUND),
        )
        .children(if with_pane {
            vec![
                desktop,
                center_in_frame(pane).with_style(|s| s.flex_grow(1.0)),
            ]
        } else {
            vec![desktop]
        })
}

/// Explorer's row selection: a pale blue gloss inside a slate rim, which is
/// the one place a list row stops being a flat color.
pub fn vista_list_selection() -> View {
    use lumina_ui::theme::VistaTheme;
    let vista = VistaTheme::new();
    ThemeContext::set_current(ThemeContext::new(vista.clone(), VistaTheme::graphite()));
    folder_list()
}

// =============================================================================
// Windows 11 (Fluent 2 / WinUI 3) Theme Scenes
// =============================================================================

/// Windows 11 Light widget sweep inside an 8px-rounded Fluent 2 Layer card
/// over the `#F3F3F3` Mica base.
pub fn win11_widgets() -> View {
    use lumina_ui::theme::Win11Theme;
    win11_widgets_with(Win11Theme::new(), Win11Theme::dark(), 0)
}

/// Windows 11 Dark widget sweep showing the flipped `#60CDFF` accent with
/// black ink over the `#202020` / `#2B2B2B` dark layer palette.
pub fn win11_dark_widgets() -> View {
    use lumina_ui::theme::Win11Theme;
    win11_widgets_with(Win11Theme::dark(), Win11Theme::new(), 1)
}

fn win11_widgets_with(
    win11: lumina_ui::theme::Win11Theme,
    alt: lumina_ui::theme::Win11Theme,
    mode_idx: usize,
) -> View {
    use lumina_ui::label;
    use lumina_ui::widgets::{
        NumberInputState, number_input, progress_bar, radio_group, scroll_view, select_static,
        slider, toggle,
    };
    ThemeContext::set_current(ThemeContext::new(win11.clone(), alt));

    let text_state = TextFieldState::new("Fluent 2");
    let num_state = NumberInputState::new(11.0);
    let slider_val = Signal::new(60.0f32);
    let on = Signal::new(true);
    let off = Signal::new(false);
    let choice = Signal::new(1usize);

    let bg = win11.colors().background;
    let surface = win11.colors().surface;
    let divider = win11.colors().divider;

    let scroll_items = vstack((1..=12).map(|i| label(format!("Item {i}")).build()))
        .gap(Space::Xs)
        .build()
        .with_style(|s| s.padding(Space::Sm));
    let scroller = scroll_view(scroll_items)
        .viewport_height(92.0)
        .content_height(260.0)
        .theme(&win11)
        .build()
        .with_style(move |s| {
            s.width_percent(100.0)
                .background(surface)
                .border(1.0, divider)
                .corner_radius(Radius::Px(4.0))
        });

    let card = vstack([
        hstack([
            button("Save").theme(&win11).build(),
            button("Cancel")
                .variant(ButtonVariant::Secondary)
                .theme(&win11)
                .build(),
            button("Delete")
                .variant(ButtonVariant::Danger)
                .theme(&win11)
                .build(),
            button("More")
                .variant(ButtonVariant::Ghost)
                .theme(&win11)
                .build(),
        ])
        .gap(Space::Sm)
        .build(),
        tabs_static(&["System", "Bluetooth", "Personalization"], 0)
            .theme(&win11)
            .build(),
        hstack([
            text_input(&text_state)
                .theme(&win11)
                .placeholder("Search settings")
                .key("field")
                .build()
                .with_style(|s| s.flex_grow(1.0).min_width(110.0)),
            number_input(&num_state)
                .key("qty")
                .width(88.0)
                .theme(&win11)
                .build()
                .with_style(|s| s.flex_shrink(0.0)),
            select_static(&["Light", "Dark"], Some(mode_idx))
                .theme(&win11)
                .build()
                .with_style(|s| s.min_width(120.0)),
        ])
        .gap(Space::Sm)
        .build(),
        hstack([
            checkbox(true, "Snap").theme(&win11).build(),
            checkbox(false, "Auto-hide").theme(&win11).build(),
            toggle(&on, "Mica").theme(&win11).build(),
            toggle(&off, "Muted").theme(&win11).build(),
        ])
        .gap(Space::Px(14.0))
        .build(),
        radio_group(&["Compact", "Default", "Comfortable"], &choice)
            .horizontal()
            .theme(&win11)
            .build(),
        slider(&slider_val).theme(&win11).key("slider").build(),
        progress_bar(0.65).theme(&win11).build(),
        scroller,
    ])
    .gap(Space::Px(12.0))
    .build()
    .with_style(move |s| {
        s.padding(Space::Px(16.0))
            .background(surface)
            .border(1.0, divider)
            .corner_radius(Radius::Px(8.0))
    });

    center_in_frame(card)
        .with_style(move |s| s.width_percent(100.0).height_percent(100.0).background(bg))
}

/// Fluent 2 Acrylic flyout over a vibrant Windows 11 Bloom-inspired backdrop.
pub fn win11_acrylic() -> View {
    use lumina_ui::label;
    use lumina_ui::theme::Win11Theme;
    let win11 = Win11Theme::dark();
    ThemeContext::set_current(ThemeContext::new(win11.clone(), Win11Theme::new()));

    let wallpaper = View::new().style(
        Style::new()
            .absolute()
            .top(0.0)
            .left(0.0)
            .width_percent(100.0)
            .height_percent(100.0)
            .inline_gradient(
                lumina::Gradient::linear(135.0)
                    .stop(Color::hex(0x0B192C), 0.0)
                    .stop(Color::hex(0x005FB8), 0.50)
                    .stop(Color::hex(0x60CDFF), 1.0)
                    .build(),
            ),
    );

    let orb = |x: f32, y: f32, size: f32, color: Color| {
        View::new().style(
            Style::new()
                .absolute()
                .left(x)
                .top(y)
                .size(size, size)
                .corner_radius(Radius::Px(size / 2.0))
                .background(color),
        )
    };

    let flyout = View::new()
        .key("acrylic_pane")
        .style(
            Style::new()
                .column()
                .width(280.0)
                .corner_radius(Radius::Px(8.0))
                .padding(Space::Px(16.0))
                .gap(Space::Px(12.0))
                .with_material(win11.acrylic_material()),
        )
        .children(vec![
            label("Quick Settings").subheading().build(),
            hstack([
                button("Connect").theme(&win11).build(),
                button("Dismiss")
                    .variant(ButtonVariant::Secondary)
                    .theme(&win11)
                    .build(),
            ])
            .gap(Space::Sm)
            .build(),
        ]);

    View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0),
        )
        .children(vec![
            wallpaper,
            orb(80.0, 40.0, 96.0, Color::hex(0x3B82F6)),
            orb(240.0, 90.0, 110.0, Color::hex(0xA855F7)),
            center_in_frame(flyout).with_style(|s| s.flex_grow(1.0)),
        ])
}

/// Three folders in a `list_view` keyed `"list"`, "Users" selected, on the
/// ambient theme's list surface.
fn folder_list() -> View {
    let theme = ThemeContext::current_theme();
    let selection = Signal::new({
        let mut s = SelectionState::new();
        s.select_single(1);
        s
    });
    let items: Vec<ListItem<String>> = ["Program Files", "Users", "Windows"]
        .into_iter()
        .zip(0..)
        .map(|(name, id)| ListItem::new(id, name.to_string()))
        .collect();
    on_page(
        theme.colors().surface,
        center_in_frame(
            list_view(
                &ListState::with_selection(&selection),
                items,
                |name, _selected| label(name).build(),
            )
            .key("list")
            .item_height(24.0)
            .viewport_height(72.0)
            .build()
            .with_style(|s| s.width(240.0)),
        ),
    )
}

/// The Graphite appearance beside the same controls, for the accent contrast —
/// Vista retinted its glass and hot states, never the window body.
pub fn vista_graphite_buttons() -> View {
    use lumina_ui::theme::{VistaTheme, vista_palette};
    let graphite = VistaTheme::graphite();
    ThemeContext::set_current(ThemeContext::new(graphite.clone(), VistaTheme::new()));

    center_in_frame(
        hstack([
            button("Save").theme(&graphite).build(),
            button("Save").hovered(true).theme(&graphite).build(),
            button("Save").pressed(true).theme(&graphite).build(),
        ])
        .gap(Space::Px(14.0))
        .build(),
    )
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(vista_palette::BACKGROUND)
    })
}

// =============================================================================
// Breeze Theme Scenes
// =============================================================================

/// Breeze command buttons across rest / hovered / pressed / focused. The
/// load-bearing column is the hover one: Breeze's pointer state is a
/// *different solid color* — the scheme's "alternate background" row — not a
/// brightened face, so the light blue has to read as a different fill.
pub fn breeze_buttons() -> View {
    use lumina_ui::theme::{BreezeTheme, breeze_palette};
    let breeze = BreezeTheme::new();
    ThemeContext::set_current(ThemeContext::new(breeze.clone(), BreezeTheme::dark()));

    let row = |variant: ButtonVariant| {
        hstack([
            button("Save").variant(variant).theme(&breeze).build(),
            button("Save")
                .variant(variant)
                .hovered(true)
                .theme(&breeze)
                .build(),
            button("Save")
                .variant(variant)
                .pressed(true)
                .theme(&breeze)
                .build(),
            button("Save")
                .variant(variant)
                .focused(true)
                .theme(&breeze)
                .build(),
        ])
        .gap(Space::Px(14.0))
        .build()
    };

    center_in_frame(
        vstack([
            row(ButtonVariant::Primary),
            row(ButtonVariant::Secondary),
            hstack([
                button("Off")
                    .variant(ButtonVariant::Primary)
                    .disabled(true)
                    .theme(&breeze)
                    .build(),
                button("Ghost")
                    .variant(ButtonVariant::Ghost)
                    .theme(&breeze)
                    .build(),
                button("Delete")
                    .variant(ButtonVariant::Danger)
                    .theme(&breeze)
                    .build(),
                button("Delete")
                    .variant(ButtonVariant::Danger)
                    .hovered(true)
                    .theme(&breeze)
                    .build(),
            ])
            .gap(Space::Px(14.0))
            .build(),
        ])
        .gap(Space::Lg)
        .build(),
    )
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(breeze_palette::LIGHT_BACKGROUND)
    })
}

/// The widget sweep: every control Breeze keeps flat — no gloss slot is set
/// anywhere — and the signature contrast with its neighbors, that every
/// pointer state is a solid fill: the light-blue hover, the solid-accent
/// selection, and the pill progress bar in its gray trough, none of them a
/// gradient or a shadow.
pub fn breeze_widgets() -> View {
    use lumina_ui::theme::{BreezeTheme, breeze_palette};
    use lumina_ui::widgets::{progress_bar, radio_group, slider, toggle};
    let breeze = BreezeTheme::new();
    ThemeContext::set_current(ThemeContext::new(breeze.clone(), BreezeTheme::dark()));

    let text_state = TextFieldState::new("Documents");
    let slider_val = Signal::new(60.0f32);
    let on = Signal::new(true);
    let choice = Signal::new(1usize);

    center_in_frame(
        vstack([
            hstack([
                button("OK").theme(&breeze).build(),
                button("Cancel")
                    .variant(ButtonVariant::Secondary)
                    .theme(&breeze)
                    .build(),
            ])
            .gap(Space::Md)
            .build(),
            tabs_static(&["General", "Sharing", "Security"], 0)
                .theme(&breeze)
                .build(),
            text_input(&text_state)
                .theme(&breeze)
                .placeholder("Search")
                .key("field")
                .build(),
            hstack([
                checkbox(true, "Read-only").theme(&breeze).build(),
                checkbox(false, "Hidden").theme(&breeze).build(),
                toggle(&on, "Sync").theme(&breeze).build(),
            ])
            .gap(Space::Px(14.0))
            .build(),
            radio_group(&["Small", "Medium", "Large"], &choice)
                .horizontal()
                .theme(&breeze)
                .build(),
            slider(&slider_val).theme(&breeze).key("slider").build(),
            progress_bar(0.65).theme(&breeze).build(),
        ])
        .gap(Space::Px(12.0))
        .build(),
    )
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(breeze_palette::LIGHT_BACKGROUND)
    })
}

/// The same widget sweep in Breeze Dark. Dark is a first-class mode of this
/// theme, not an accent re-tint, so it gets its own scene: the dark
/// scheme's palette rows — window #202326, view #141618, hover #1E5774 —
/// beside the light sweep above.
pub fn breeze_dark_widgets() -> View {
    use lumina_ui::theme::{BreezeTheme, breeze_palette};
    use lumina_ui::widgets::{progress_bar, radio_group, slider, toggle};
    let dark = BreezeTheme::dark();
    ThemeContext::set_current(ThemeContext::new(dark.clone(), BreezeTheme::new()));

    let text_state = TextFieldState::new("Documents");
    let slider_val = Signal::new(60.0f32);
    let on = Signal::new(true);
    let choice = Signal::new(1usize);

    center_in_frame(
        vstack([
            hstack([
                button("OK").theme(&dark).build(),
                button("Cancel")
                    .variant(ButtonVariant::Secondary)
                    .theme(&dark)
                    .build(),
            ])
            .gap(Space::Md)
            .build(),
            tabs_static(&["General", "Sharing", "Security"], 0)
                .theme(&dark)
                .build(),
            text_input(&text_state)
                .theme(&dark)
                .placeholder("Search")
                .key("field")
                .build(),
            hstack([
                checkbox(true, "Read-only").theme(&dark).build(),
                checkbox(false, "Hidden").theme(&dark).build(),
                toggle(&on, "Sync").theme(&dark).build(),
            ])
            .gap(Space::Px(14.0))
            .build(),
            radio_group(&["Small", "Medium", "Large"], &choice)
                .horizontal()
                .theme(&dark)
                .build(),
            slider(&slider_val).theme(&dark).key("slider").build(),
            progress_bar(0.65).theme(&dark).build(),
        ])
        .gap(Space::Px(12.0))
        .build(),
    )
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(breeze_palette::DARK_BACKGROUND)
    })
}

/// Breeze's list selection: full-bleed solid accent, no rim, no gloss — the
/// one place a row stops being a flat color, and the one place it does not
/// look like its Vista neighbor's pale-blue-in-a-rim row.
pub fn breeze_list_selection() -> View {
    use lumina_ui::theme::BreezeTheme;
    let breeze = BreezeTheme::new();
    ThemeContext::set_current(ThemeContext::new(breeze.clone(), BreezeTheme::dark()));
    folder_list()
}

// =============================================================================
// Adwaita (GNOME / libadwaita) Scenes
// =============================================================================

/// Adwaita Light widget sweep inside a 12px-rounded libadwaita card over the
/// `#FAFAFB` cool-neutral window background.
pub fn adwaita_widgets() -> View {
    use lumina_ui::theme::AdwaitaTheme;
    adwaita_widgets_with(AdwaitaTheme::new(), AdwaitaTheme::dark(), 0)
}

/// Adwaita Dark widget sweep inside a 12px-rounded `#303035` card over the
/// `#222226` cool-neutral dark window background.
pub fn adwaita_dark_widgets() -> View {
    use lumina_ui::theme::AdwaitaTheme;
    adwaita_widgets_with(AdwaitaTheme::dark(), AdwaitaTheme::new(), 1)
}

fn adwaita_widgets_with(
    adwaita: lumina_ui::theme::AdwaitaTheme,
    alt: lumina_ui::theme::AdwaitaTheme,
    mode_idx: usize,
) -> View {
    use lumina_ui::label;
    use lumina_ui::widgets::{
        progress_bar, radio_group, scroll_view, select_static, slider, toggle,
    };
    ThemeContext::set_current(ThemeContext::new(adwaita.clone(), alt));

    let text_state = TextFieldState::new("Adwaita");
    let slider_val = Signal::new(65.0f32);
    let on = Signal::new(true);
    let off = Signal::new(false);
    let choice = Signal::new(1usize);

    let bg = adwaita.colors().background;
    let surface = adwaita.colors().surface;
    let divider = adwaita.colors().divider;

    let scroll_items = vstack((1..=12).map(|i| label(format!("Row {i}")).build()))
        .gap(Space::Xs)
        .build()
        .with_style(|s| s.padding(Space::Sm));
    let scroller = scroll_view(scroll_items)
        .viewport_height(84.0)
        .content_height(240.0)
        .theme(&adwaita)
        .build()
        .with_style(move |s| {
            s.width_percent(100.0)
                .background(surface)
                .border(1.0, divider)
                .corner_radius(Radius::Px(6.0))
        });

    let card = vstack([
        hstack([
            button("Cancel")
                .variant(ButtonVariant::Secondary)
                .theme(&adwaita)
                .build(),
            button("Apply").theme(&adwaita).build(),
            button("Delete")
                .variant(ButtonVariant::Danger)
                .theme(&adwaita)
                .build(),
            button("Flat")
                .variant(ButtonVariant::Ghost)
                .theme(&adwaita)
                .build(),
        ])
        .gap(Space::Sm)
        .build(),
        tabs_static(&["Appearance", "Multitasking", "Sound"], 0)
            .theme(&adwaita)
            .build(),
        hstack([
            text_input(&text_state)
                .theme(&adwaita)
                .placeholder("Search settings")
                .key("field")
                .build()
                .with_style(|s| s.flex_grow(1.0).min_width(140.0)),
            select_static(&["Light", "Dark"], Some(mode_idx))
                .theme(&adwaita)
                .build()
                .with_style(|s| s.min_width(120.0)),
        ])
        .gap(Space::Sm)
        .build(),
        hstack([
            checkbox(true, "Night Light").theme(&adwaita).build(),
            checkbox(false, "Dim Screen").theme(&adwaita).build(),
            toggle(&on, "Wi-Fi").theme(&adwaita).build(),
            toggle(&off, "Airplane").theme(&adwaita).build(),
        ])
        .gap(Space::Px(14.0))
        .build(),
        radio_group(&["Default", "Dark", "High Contrast"], &choice)
            .horizontal()
            .theme(&adwaita)
            .build(),
        slider(&slider_val).theme(&adwaita).key("slider").build(),
        progress_bar(0.65).theme(&adwaita).build(),
        scroller,
    ])
    .gap(Space::Px(12.0))
    .build()
    .with_style(move |s| {
        s.padding(Space::Px(16.0))
            .background(surface)
            .border(1.0, divider)
            .corner_radius(Radius::Px(12.0))
    });

    center_in_frame(card)
        .with_style(move |s| s.width_percent(100.0).height_percent(100.0).background(bg))
}

// =============================================================================
// Glass Workshop Scenes
// =============================================================================

/// The workshop's default scene frame — a parameter-for-parameter replica
/// of lumina's nested two-panel backdrop scene, rendered through the
/// workshop's own state + view pipeline: the canary the workshop was built
/// around for a preset drifting, the material composite changing, or
/// per-quad rotation no longer threading through the ViewTree path.
pub fn glass_workshop_default() -> View {
    use lumina_ui::example_scenes::glass_workshop;
    glass_workshop::scene_frame(&glass_workshop::WorkshopState::default_scene())
}

/// Default scene with the top lens selected: the focus ring is a band on the
/// lens's own SDF, so it follows the 25° rotation and the material's corner
/// smoothing and the lens keeps its own thin glass border underneath.
pub fn glass_workshop_selected() -> View {
    use lumina_ui::example_scenes::glass_workshop;
    let state = glass_workshop::WorkshopState::default_scene();
    let top = workshop_top_lens(&state);
    state.selected.set(Some(top.id));
    glass_workshop::scene_frame(&state)
}

/// The selected scene with the inspector minified, which hides the ring.
pub fn glass_workshop_selected_minified() -> View {
    use lumina_ui::example_scenes::glass_workshop;
    let state = glass_workshop::WorkshopState::default_scene();
    let top = workshop_top_lens(&state);
    state.selected.set(Some(top.id));
    state.inspector_minified.set(true);
    glass_workshop::scene_frame(&state)
}

/// Default scene with the top lens rotated to 45° (from the default 25°),
/// locking the full gesture-reachable rotation range: SDF mask, refraction
/// gradients, and displacement must all counter-rotate together.
pub fn glass_workshop_rotated() -> View {
    use lumina_ui::example_scenes::glass_workshop;
    let state = glass_workshop::WorkshopState::default_scene();
    workshop_top_lens(&state)
        .transform
        .angle
        .set(45.0_f32.to_radians());
    glass_workshop::scene_frame(&state)
}

/// Default scene with `material` applied to the top (rotated) lens —
/// exactly what the inspector's preset buttons do. Each shipped preset's
/// scene goes to review, so a change lumina makes to a preset is seen
/// where the workshop shows it.
pub fn glass_workshop_preset(material: lumina::backend::materials::Material) -> View {
    use lumina_ui::example_scenes::glass_workshop;
    let state = glass_workshop::WorkshopState::default_scene();
    // `Material` has no `PartialEq`, so `set` can't dedupe; `set_unchecked`
    // is the same write path the preset buttons use.
    workshop_top_lens(&state).material.set_unchecked(material);
    glass_workshop::scene_frame(&state)
}

/// Default scene over a user image: the 240×150 synthetic fixture (a
/// gradient with a white disc, a red block, and a dark band) cover-fit to
/// the 4:3 frame, so `Cover` visibly crops and the glass panels sample
/// natural-looking edges. Set through the same `BackdropImage` constructor
/// the file loader uses, so the scene takes the render path the app takes,
/// on lumina's explicit decoder list alone.
pub fn glass_workshop_backdrop_image() -> View {
    use lumina_ui::example_scenes::glass_workshop::{self, BackdropImage, BackdropPattern};
    let state = glass_workshop::WorkshopState::default_scene();
    state
        .backdrop
        .set(BackdropPattern::Image(BackdropImage::new(
            WORKSHOP_BACKDROP,
        )));
    glass_workshop::scene_frame(&state)
}

/// The 240×150 PNG [`glass_workshop_backdrop_image`] sets.
pub const WORKSHOP_BACKDROP: &[u8] = include_bytes!("fixtures/backdrop.png");

/// The default scene's top lens (id 3, the 25°-rotated glass panel).
/// The returned `LensSpec` is a clone, but clones share signals — writes
/// through it edit the scene, which is the point.
fn workshop_top_lens(
    state: &lumina_ui::example_scenes::glass_workshop::WorkshopState,
) -> lumina_ui::example_scenes::glass_workshop::LensSpec {
    use lumina_ui::example_scenes::glass_workshop::{Element, ElementId};
    state
        .elements
        .get_untracked()
        .iter()
        .find_map(|e| match e {
            Element::Lens(l) if l.id == ElementId(3) => Some(l.clone()),
            _ => None,
        })
        .expect("default scene has a top lens with id 3")
}

// =============================================================================
// Typography Scenes
// =============================================================================

/// Every tier of the ambient theme's ramp, largest first, with its resolved
/// size, weight, and leading ratio beside a line of sample text, on the
/// theme's page. The samples take the theme's text colour, so on the
/// harness's light clear a dark theme's text would all but vanish.
pub fn typography_ramp() -> View {
    use lumina_ui::theme::TextTier;
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let page = colors.background;
    let rows = TextTier::ALL.into_iter().map(|tier| {
        let style = theme.text_style(tier);
        let spec = format!(
            "{} {}/{}/{:.2}",
            tier.name(),
            style.size,
            style.weight.to_value(),
            theme.type_scale().ramp[tier].line_height
        );
        hstack([
            label(spec)
                .caption()
                .color(colors.text_tertiary)
                .build()
                .with_style(|s| s.width(170.0).flex_shrink(0.0)),
            label("Sphinx of black quartz, judge my vow")
                .tier(tier)
                .build(),
        ])
        .gap(Space::Px(12.0))
        .build()
    });
    vstack(rows)
        .gap(Space::Px(6.0))
        .padding(Space::Xl)
        .build()
        .with_style(move |s| {
            s.background(page)
                .width_percent(100.0)
                .height_percent(100.0)
        })
}

/// The neutral ramp at compact text density: heading through caption step
/// down a pixel, the tiers at either end hold.
pub fn typography_compact() -> View {
    use lumina_ui::theme::{DefaultTheme, TextDensity};
    let mut theme = DefaultTheme::new();
    theme.density.text = TextDensity::Compact;
    ThemeContext::set_current(ThemeContext::new(theme.clone(), theme));
    typography_ramp()
}

/// The ramp under a theme with its own metrics.
pub fn typography_in(theme: impl Theme + Clone + 'static) -> View {
    ThemeContext::set_current(ThemeContext::new(theme.clone(), theme));
    typography_ramp()
}

/// Full GlassTheme surface hierarchy over a split high-contrast backdrop:
/// Clear toolbar, Chrome (`Regular`) card with a flat `Content` nested panel
/// inside it, Clear floating panel, Elevated (`Menu`) panel, and a themed
/// popover + toast.
pub fn glass_hierarchy(scheme: lumina::ColorScheme) -> View {
    use lumina_ui::overlay::popover_panel;
    use lumina_ui::theme::GlassTheme;
    use lumina_ui::widgets::{PanelVariant, ToolbarItem, panel, toast, toolbar};

    let theme = match scheme {
        lumina::ColorScheme::Dark => GlassTheme::dark(),
        lumina::ColorScheme::Light => GlassTheme::light(),
    };
    ThemeContext::set_current(ThemeContext::new(theme.clone(), theme.clone()));

    let left_half = View::new().style(
        Style::new()
            .absolute()
            .left(0.0)
            .top(0.0)
            .width_percent(50.0)
            .height_percent(100.0)
            .background(Color::hex(0xEA580C)),
    );
    let right_half = View::new().style(
        Style::new()
            .absolute()
            .left_percent(50.0)
            .top(0.0)
            .width_percent(50.0)
            .height_percent(100.0)
            .background(Color::hex(0x1E3A8A)),
    );

    let bar = toolbar(vec![
        ToolbarItem::text("Files", || {}),
        ToolbarItem::text("Inspector", || {}),
    ])
    .build()
    .key("glass-toolbar");

    let nested_content = panel()
        .variant(PanelVariant::Content)
        .padding(Space::Sm)
        .build(vec![label("Nested Content").caption().build()])
        .key("glass-content");

    let chrome_card = panel()
        .variant(PanelVariant::Chrome)
        .padding(Space::Md)
        .gap(Space::Sm)
        .build(vec![
            label("Chrome (Regular)").subheading().build(),
            nested_content,
        ])
        .with_style(|s| s.width(260.0))
        .key("glass-chrome");

    let clear_card = panel()
        .variant(PanelVariant::Clear)
        .padding(Space::Md)
        .build(vec![label("Clear Glass").subheading().build()])
        .with_style(|s| s.width(260.0))
        .key("glass-clear");

    let elevated_card = panel()
        .variant(PanelVariant::Elevated)
        .padding(Space::Md)
        .build(vec![label("Elevated (Menu)").subheading().build()])
        .with_style(|s| s.width(260.0))
        .key("glass-elevated");

    let pop = popover_panel(label("Glass Popover").build())
        .with_style(|s| s.width(260.0))
        .key("glass-popover");

    let banner = toast("Glass Toast").build().key("glass-toast");

    let content = vstack([bar, chrome_card, clear_card, elevated_card, pop, banner])
        .gap(Space::Sm)
        .padding(Space::Md)
        .align(lumina::AlignItems::Center)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0));

    View::new()
        .style(Style::new().width_percent(100.0).height_percent(100.0))
        .children(vec![left_half, right_half, content])
}
