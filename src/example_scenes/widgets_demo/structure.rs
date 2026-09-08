//! The Navigation and Surfaces sections — moving between places, and the
//! structures content sits in.

use lumina::{Key, Modifier, Overflow, Shortcut, Style, View};

use super::WidgetsDemoState;
use super::chrome::{actions, cell, colors, note, radii, spacing, specimen, specimens, tile};
use crate::form;
use crate::layout::{divider, hstack, label, vstack};
use crate::widgets::{
    ButtonVariant, ContextMenu, breadcrumb, button, disclosure_group, disclosure_group_static,
    menu, menu_bar, menu_bar_item, menu_item, menu_section, menu_separator, split_view, tabs,
    text_input,
};

// =============================================================================
// Navigation
// =============================================================================

/// Tabs, breadcrumbs, and the three ways a menu is surfaced.
pub(super) fn navigation(state: &WidgetsDemoState) -> View {
    specimens([
        tabs_specimen(state),
        breadcrumb_specimen(state),
        menu_bar_specimen(),
        menus_specimen(),
    ])
}

/// The tab labels the specimen switches between.
const TAB_LABELS: [&str; 4] = ["General", "Appearance", "Advanced", "About"];

fn tabs_specimen(state: &WidgetsDemoState) -> View {
    let sp = spacing();
    let active = state.demo_tab.get();

    let bar = tabs(&TAB_LABELS, &state.demo_tab).build();

    let body = tile(
        label(format!(
            "{} panel",
            TAB_LABELS.get(active).copied().unwrap_or_default()
        ))
        .body()
        .build(),
    );

    specimen(
        "Tabs",
        "Lateral movement inside one screen — peers, not a hierarchy. The \
         indicator animates between them.",
        vstack([bar, body]).gap(sp.md).build(),
    )
}

/// The deepest path the breadcrumb specimen can show.
const CRUMB_PATH: [&str; 5] = ["Home", "Documents", "Projects", "lumina-ui", "src"];

fn breadcrumb_specimen(state: &WidgetsDemoState) -> View {
    let sp = spacing();
    let depth = state.crumb_depth.get().clamp(1, CRUMB_PATH.len());
    let segments = &CRUMB_PATH[..depth];

    let trail = breadcrumb(segments)
        .on_navigate({
            let crumb = state.crumb_depth.clone();
            move |index| crumb.set(index + 1)
        })
        .build();

    let deeper = button("Go deeper")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let crumb = state.crumb_depth.clone();
            move || crumb.set((crumb.get() + 1).min(CRUMB_PATH.len()))
        });

    specimen(
        "Breadcrumb",
        "Where you are in a hierarchy, and one click back to any ancestor. \
         Click a segment to truncate the trail.",
        vstack([trail, actions([deeper])]).gap(sp.lg).build(),
    )
}

fn menu_bar_specimen() -> View {
    let bar = menu_bar(vec![
        menu_bar_item(
            "File",
            vec![
                menu_item("New").shortcut(Shortcut::new_file()).into(),
                menu_item("Open…").shortcut(Shortcut::open()).into(),
                menu_item("Open Recent")
                    .submenu(vec![
                        menu_item("project.rs").into(),
                        menu_item("main.rs").into(),
                        menu_item("lib.rs").into(),
                    ])
                    .into(),
                menu_separator(),
                menu_item("Save").shortcut(Shortcut::save()).into(),
                menu_item("Save As…")
                    .shortcut(Shortcut::with_modifiers(
                        [Modifier::Primary, Modifier::Shift],
                        Key::S,
                    ))
                    .into(),
            ],
        ),
        menu_bar_item(
            "Edit",
            vec![
                menu_item("Undo").shortcut(Shortcut::undo()).into(),
                menu_item("Redo")
                    .shortcut(Shortcut::redo())
                    .disabled(true)
                    .into(),
                menu_separator(),
                menu_item("Cut").shortcut(Shortcut::cut()).into(),
                menu_item("Copy").shortcut(Shortcut::copy()).into(),
                menu_item("Paste").shortcut(Shortcut::paste()).into(),
            ],
        ),
        menu_bar_item(
            "View",
            vec![
                menu_item("Sidebar").checked(true).into(),
                menu_item("Toolbar").checked(true).into(),
                menu_item("Status Bar").checked(false).into(),
                menu_separator(),
                menu_item("Zoom In")
                    .shortcut(Shortcut::new(Modifier::Primary, Key::Plus))
                    .into(),
                menu_item("Zoom Out")
                    .shortcut(Shortcut::new(Modifier::Primary, Key::Minus))
                    .into(),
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
    .build();

    specimen(
        "Menu bar",
        "Click a title to open; while one is open, hovering another switches \
         to it. Submenus open on hover after a short delay.",
        bar,
    )
}

fn menus_specimen() -> View {
    let colors = colors();
    let sp = spacing();

    let standalone = menu(vec![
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
        menu_item("Underline")
            .shortcut(Shortcut::new(Modifier::Primary, Key::U))
            .checked(false)
            .into(),
    ])
    .selected(Some(3))
    .build();

    let target = ContextMenu::new()
        .trigger(
            View::new()
                .text("Right-click here")
                .font_size(13.0)
                .text_color(colors.text_secondary)
                .text_centered()
                .style(
                    Style::new()
                        .width_percent(100.0)
                        .height(96.0)
                        .align(lumina::AlignItems::Center)
                        .justify(lumina::JustifyContent::Center)
                        .background(colors.background)
                        .corner_radius(radii().md)
                        .border(1.0, colors.border),
                ),
        )
        .items(vec![
            menu_item("Cut").shortcut(Shortcut::cut()).into(),
            menu_item("Copy").shortcut(Shortcut::copy()).into(),
            menu_item("Paste").shortcut(Shortcut::paste()).into(),
            menu_separator(),
            menu_item("Select All")
                .shortcut(Shortcut::select_all())
                .into(),
            menu_separator(),
            menu_section("Format"),
            menu_item("Bold")
                .shortcut(Shortcut::new(Modifier::Primary, Key::B))
                .into(),
            menu_item("Italic")
                .shortcut(Shortcut::new(Modifier::Primary, Key::I))
                .into(),
        ])
        .build();

    let row = hstack([
        cell("Standalone", standalone),
        cell(
            "Context menu",
            vstack([target, note("Ctrl-click counts as a right-click on macOS.")])
                .gap(sp.sm)
                .build(),
        ),
    ])
    .gap(sp.xl)
    .build();

    specimen(
        "Menus",
        "The same item model rendered three ways — a panel you place yourself, \
         a bar, or a menu summoned at the pointer.",
        row,
    )
}

// =============================================================================
// Surfaces
// =============================================================================

/// Surface tiers, resizable splits, and the form composition.
pub(super) fn surfaces(state: &WidgetsDemoState) -> View {
    specimens([
        tiers_specimen(),
        split_specimen(state),
        disclosure_specimen(state),
        form_specimen(state),
    ])
}

fn tiers_specimen() -> View {
    let colors = colors();
    let sp = spacing();

    let tier = |title: &str, caption: &str, background: lumina::Color| {
        vstack([
            label(title).subheading().build(),
            label(caption).caption().wrap(None).build(),
        ])
        .gap(sp.xs)
        .build()
        .with_style(move |s| {
            s.flex_grow(1.0)
                .flex_basis_percent(0.0)
                .padding(sp.lg)
                .background(background)
                .corner_radius(radii().md)
                .border(1.0, colors.border)
        })
    };

    let row = hstack([
        tier("background", "The window itself", colors.background),
        tier("surface", "Cards, sidebars, bars", colors.surface),
        tier(
            "surface_elevated",
            "Popovers, menus, modals",
            colors.surface_elevated,
        ),
    ])
    .gap(sp.md)
    .build()
    .with_style(|s| s.width_percent(100.0));

    specimen(
        "Surface tiers",
        "Depth comes from three background tokens, not from stacking borders \
         and shadows. Themes that express elevation as blur substitute it here.",
        vstack([
            row,
            divider().build(),
            note("divider() draws the theme's hairline — the separator above is one."),
        ])
        .gap(sp.lg)
        .build(),
    )
}

fn split_specimen(state: &WidgetsDemoState) -> View {
    let colors = colors();
    let sp = spacing();

    let pane = |title: &str, caption: &str, background: lumina::Color| {
        vstack([
            label(title).subheading().build(),
            label(caption).caption().build(),
        ])
        .gap(sp.xs)
        .padding(sp.lg)
        .build()
        .with_style(move |s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .background(background)
        })
    };

    let inner = split_view(
        pane("Editor", "Main content", colors.surface_elevated),
        pane("Terminal", "Output", colors.surface),
    )
    .vertical()
    .ratio(&state.split_v_ratio)
    .min_size(40.0)
    .build();

    let nested = View::new()
        .style(
            Style::new()
                .height(320.0)
                .width_percent(100.0)
                .corner_radius(radii().lg)
                .border(1.0, colors.border)
                .overflow(Overflow::Hidden),
        )
        .child(
            split_view(pane("Sidebar", "Navigation", colors.surface), inner)
                .ratio(&state.split_ratio)
                .min_size(80.0)
                .collapsible(true)
                .build(),
        );

    specimen(
        "Split view",
        "Drag either divider to resize; the ratios live in signals, so a real \
         app can persist them. Drag the outer one to the edge to collapse it.",
        nested,
    )
}

fn form_specimen(state: &WidgetsDemoState) -> View {
    let sp = spacing();

    let fields = form()
        .field(
            "First name",
            text_input(&state.form_first)
                .key("gallery-form-first")
                .build(),
        )
        .field(
            "Last name",
            text_input(&state.form_last)
                .key("gallery-form-last")
                .build(),
        )
        .section("Contact")
        .field(
            "Email",
            text_input(&state.form_email)
                .key("gallery-form-email")
                .placeholder("you@example.com")
                .build(),
        )
        .columns_when_wide(2)
        .build();

    specimen(
        "Form layout",
        "Labels align on a shared gutter when there is room and stack above \
         their fields when there is not. Narrow the window to watch it fold.",
        vstack([
            fields,
            note("page() wraps every screen in this gallery — it is what keeps this text a readable measure."),
        ])
        .gap(sp.lg)
        .build(),
    )
}

fn disclosure_specimen(state: &WidgetsDemoState) -> View {
    let sp = spacing();

    let details = disclosure_group("Details", &state.disclosure_details, move || {
        vstack([
            label("Created: 2 hours ago").body().build(),
            label("Modified: just now").body().build(),
            label("Size: 4.2 MB").body().build(),
        ])
        .gap(sp.xs)
        .build()
    })
    .build();

    let advanced = disclosure_group("Advanced", &state.disclosure_advanced, move || {
        vstack([
            label("Rendering intent: Perceptual").body().build(),
            label("Color profile: Display P3").body().build(),
        ])
        .gap(sp.xs)
        .build()
    })
    .build();

    let locked = disclosure_group_static("Locked", false, View::new)
        .disabled(true)
        .build();

    specimen(
        "Disclosure groups",
        "A header that shows or hides a section. Click it, or press Enter or \
         Space with it focused. Each group binds to its own Signal<bool>, so \
         the state survives rebuilds and an inspector can open with only its \
         common groups expanded.",
        vstack([
            details,
            advanced,
            locked,
            note(
                "A collapsed group never builds its body, so a long inspector \
                  costs only what is open.",
            ),
        ])
        .gap(sp.md)
        .build(),
    )
}
