//! Composition Widgets Demo
//!
//! The page-composition layer from `docs/completed/COMPOSITION_WIDGETS_PLAN.md`, shown as
//! one app shell. A [`sidebar_layout`] docks a navigation pane (a filling
//! [`list_view`]) beside the section content and collapses it to a drawer when
//! the window is narrow. Each section exercises one composition:
//!
//! - **Page** — a max-width, centered [`page`] body.
//! - **Form** — a [`form`] that aligns on a shared gutter when wide and stacks
//!   when narrow, in two columns when there's room.
//! - **List & Detail** — a [`list_detail`] that sits side by side when wide and
//!   drills the detail in (back returns to the list) when narrow.
//!
//! Resize the window across ~600 and ~1024 px to watch every section adapt.
//!
//! ```bash
//! cargo run --example composition_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::Cell;

use lumina::{AlignItems, Effect, Key, Modifier, Shortcut, Signal, View};
use lumina_ui::WidgetIcons;
use lumina_ui::theme::{Space, ThemeContext};
use lumina_ui::widgets::{ButtonVariant, SelectionState, TextFieldState, button};
use lumina_ui::{
    ListItem, ListState, SizeClass, form, hstack, icon_button, label, list_detail, list_view, page,
    panel, section, sidebar_layout, spacer, text_input, vstack, width_class,
};

const SECTIONS: [&str; 3] = ["Page", "Form", "List & Detail"];

/// The section names as a filling `list_view` — its single selection is which
/// section shows. Fills the sidebar / drawer height.
fn nav(nav_list: &ListState, sidebar_open: &Signal<bool>) -> View {
    let items: Vec<ListItem<String>> = SECTIONS
        .iter()
        .enumerate()
        .map(|(i, name)| ListItem::new(i as u64, name.to_string()))
        .collect();
    let open = sidebar_open.clone();
    list_view(nav_list, items, move |data: &String, _selected| {
        label(data.clone()).build()
    })
    .on_activate(move |_| {
        if width_class() == SizeClass::Compact {
            open.set(false);
        }
    })
    .build()
}

/// A titled content card.
fn card(title: &str, body: &str) -> View {
    panel()
        .build(vec![
            vstack([section(title).build(), label(body).body().build()])
                .gap(Space::Sm)
                .build(),
        ])
        .with_style(|s| s.width_percent(100.0))
}

/// Page section: a readable-measure body that caps and centers on a wide window.
fn page_section() -> View {
    page(
        vstack([
            label("Page Container").heading().build(),
            label(
                "Caps content to a readable measure and centers it. Widen the window — \
                 the body stays put and the side margins grow instead of the text.",
            )
            .body()
            .build(),
            card(
                "Density-aware padding",
                "Gutters come from the theme spacing scale, not literals.",
            ),
            card(
                "Safe area",
                "Padding clears the notch and on-screen keyboard on mobile.",
            ),
        ])
        .build(),
    )
    .max_width(640.0)
    .build()
}

/// Form section: label/field pairs aligned on a shared gutter, two columns wide.
fn form_section(fields: &FormFields) -> View {
    page(
        form()
            .field("First name", text_input(&fields.first).build())
            .field("Last name", text_input(&fields.last).build())
            .field("Email", text_input(&fields.email).build())
            .section("Notes")
            .field("About", text_input(&fields.about).build())
            .columns_when_wide(2)
            .build(),
    )
    .max_width(720.0)
    .build()
}

/// List & Detail section: a message `list_view` bound to a detail by a selection.
fn list_detail_section(
    ld_list: &ListState,
    ld_sel: &Signal<SelectionState>,
    selection: &Signal<Option<u64>>,
) -> View {
    let items: Vec<ListItem<String>> = (0..12u64)
        .map(|id| ListItem::new(id, format!("Message {id}")))
        .collect();
    let list = list_view(ld_list, items, move |title: &String, _selected| {
        label(title.clone()).build()
    })
    .on_activate({
        let selection = selection.clone();
        move |id| selection.set(Some(id))
    })
    .build()
    .with_style(|s| s.width_percent(100.0).height_percent(100.0));

    let placeholder = label("Select a message")
        .caption()
        .build()
        .with_style(|s| s.padding(Space::Xl));
    let selection_for_detail = selection.clone();
    let ld_sel_for_detail = ld_sel.clone();
    list_detail(selection, list, move |id| {
        detail_view(id, &selection_for_detail, &ld_sel_for_detail)
    })
    .placeholder(placeholder)
    .build()
}

/// The detail pane for one message, with a pointer Back button in `Compact` mode.
fn detail_view(id: u64, selection: &Signal<Option<u64>>, ld_sel: &Signal<SelectionState>) -> View {
    let mut children = Vec::new();
    if width_class() == SizeClass::Compact {
        let sel = selection.clone();
        let list_sel = ld_sel.clone();
        children.push(
            button("Back")
                .variant(ButtonVariant::Ghost)
                .icon(WidgetIcons::pick_or(|i| i.arrow_left, '<'))
                .build()
                .on_click(move || {
                    sel.set(None);
                    list_sel.set(SelectionState::default());
                }),
        );
    }
    children.push(section(format!("Message {id}")).build());
    children.push(
        label(format!(
            "Body of message {id}. Side by side with the list on a wide window; \
             drilled in over it on a narrow one — click Back, press Escape, or use \
             the platform back gesture to return to the list.",
        ))
        .body()
        .build(),
    );

    panel()
        .build(vec![vstack(children).gap(Space::Md).build()])
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

/// Persistent per-field editing state for the form section.
struct FormFields {
    first: TextFieldState,
    last: TextFieldState,
    email: TextFieldState,
    about: TextFieldState,
}

fn main() {
    // Persistent across rebuilds: the section selection, the sidebar's
    // width/open state, the form fields, and the list-detail selection.
    let nav_sel = Signal::new(SelectionState::with_selected(0));
    let nav_list = ListState::with_selection(&nav_sel);
    let sidebar_open = Signal::new(width_class() != SizeClass::Compact);
    let sidebar_width = Signal::new(240.0);
    let fields = std::rc::Rc::new(FormFields {
        first: TextFieldState::new(""),
        last: TextFieldState::new(""),
        email: TextFieldState::new(""),
        about: TextFieldState::new(""),
    });
    let ld_sel = Signal::new(SelectionState::default());
    let ld_list = ListState::with_selection(&ld_sel);
    let ld_selection = Signal::new(None::<u64>);
    let _sync_ld = Effect::new({
        let ld_sel = ld_sel.clone();
        let ld_selection = ld_selection.clone();
        move || {
            let first = ld_sel.get().selected.iter().copied().next();
            if ld_selection.get_untracked() != first {
                ld_selection.set(first);
            }
        }
    });
    let _sync_clear = Effect::new({
        let ld_sel = ld_sel.clone();
        let ld_selection = ld_selection.clone();
        move || {
            if ld_selection.get().is_none() && !ld_sel.get_untracked().selected.is_empty() {
                ld_sel.set(SelectionState::default());
            }
        }
    });
    let prev_class = Cell::new(width_class());
    let last_section = Cell::new(0u64);

    lumina_ui::app("Composition Demo")
        .size(1024, 680)
        .min_size(360, 420)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build(move |_cx| {
            let _theme = ThemeContext::current_theme();
            let dark = lumina_ui::preferences().color_scheme.is_dark();
            let current_class = width_class();
            // Auto-reopen the docked sidebar when widening out of Compact mode
            // so closing the Compact drawer never leaves the sidebar unreachable.
            if prev_class.get() == SizeClass::Compact && current_class != SizeClass::Compact {
                sidebar_open.set(true);
            }
            prev_class.set(current_class);

            let section_idx = nav_sel.get().selected.iter().copied().next().unwrap_or(0);
            if section_idx != last_section.get() {
                last_section.set(section_idx);
                if current_class == SizeClass::Compact && sidebar_open.get_untracked() {
                    sidebar_open.set(false);
                }
            }

            let class_label = match current_class {
                SizeClass::Compact => "Compact (<600 px)",
                SizeClass::Regular => "Regular (600–1024 px)",
                SizeClass::Expanded => "Expanded (>1024 px)",
            };
            let theme_hint = Shortcut::new(Modifier::Primary, Key::D).display();
            let hint = label(format!(
                "{class_label} · Resize across 600 px / 1024 px breakpoints · {theme_hint}: Theme"
            ))
            .caption()
            .build();

            let theme_btn = button(if dark { "Light" } else { "Dark" })
                .variant(ButtonVariant::Secondary)
                .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
                .build()
                .on_click(lumina_ui::toggle_color_scheme);

            let header = if current_class == SizeClass::Compact {
                let open_drawer = sidebar_open.clone();
                let menu_btn = icon_button(
                    WidgetIcons::pick_or(|i| i.menu, '\u{2630}'),
                    "Open navigation",
                )
                .build()
                .on_click(move || open_drawer.set(true));
                hstack([menu_btn, hint, spacer().build(), theme_btn])
                    .gap(Space::Sm)
                    .align(AlignItems::Center)
                    .padding(Space::Md)
                    .build()
                    .with_style(|s| s.width_percent(100.0).flex_shrink(0.0))
            } else {
                let is_open = sidebar_open.get();
                let open_toggle = sidebar_open.clone();
                let toggle_btn = button(if is_open {
                    "Hide sidebar"
                } else {
                    "Show sidebar"
                })
                .variant(ButtonVariant::Ghost)
                .icon(WidgetIcons::pick_or(|i| i.sidebar, '|'))
                .build()
                .on_click(move || open_toggle.set(!is_open));
                hstack([toggle_btn, spacer().build(), hint, theme_btn])
                    .gap(Space::Sm)
                    .align(AlignItems::Center)
                    .padding(Space::Md)
                    .build()
                    .with_style(|s| s.width_percent(100.0).flex_shrink(0.0))
            };

            let body = match section_idx {
                1 => form_section(&fields),
                2 => list_detail_section(&ld_list, &ld_sel, &ld_selection),
                _ => page_section(),
            }
            .with_style(|s| s.flex(1.0).min_height(0.0).width_percent(100.0));

            let main = vstack([header, body])
                .gap(Space::None)
                .build()
                .with_style(|s| s.fill());

            let nav_list = nav_list.clone();
            let nav_open = sidebar_open.clone();
            sidebar_layout(move || nav(&nav_list, &nav_open), main)
                .sidebar_width(&sidebar_width)
                .open(&sidebar_open)
                .min_width(180.0)
                .max_width(320.0)
                .build()
        })
        .run()
        .expect("failed to run app");
}
