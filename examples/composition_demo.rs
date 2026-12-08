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

use std::cell::Cell;

use lumina::{Signal, View};
use lumina_ui::theme::{Space, Theme, ThemeContext};
use lumina_ui::widgets::{ButtonVariant, SelectionState, TextFieldState, button};
use lumina_ui::{
    ListItem, ListState, Radius, SizeClass, form, hstack, label, list_detail, list_view, page,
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
    let text = ThemeContext::current_theme().colors().text;
    let open = sidebar_open.clone();
    list_view(nav_list, items, move |data: &String, _selected| {
        label(data.clone()).color(text).build()
    })
    .on_activate(move |_| {
        if width_class() == SizeClass::Compact {
            open.set(false);
        }
    })
    .build()
}

/// A titled content card.
fn card(theme: &dyn Theme, title: &str, body: &str) -> View {
    panel()
        .theme(theme)
        .build(vec![
            vstack([section(title).build(), label(body).body().build()])
                .gap(Space::Sm)
                .build(),
        ])
        .with_style(|s| s.width_percent(100.0))
}

/// Page section: a readable-measure body that caps and centers on a wide window.
fn page_section(theme: &dyn Theme) -> View {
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
                theme,
                "Density-aware padding",
                "Gutters come from the theme spacing scale, not literals.",
            ),
            card(
                theme,
                "Safe area",
                "Padding clears the notch and on-screen keyboard on mobile.",
            ),
        ])
        .gap(Space::Md)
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

/// List & Detail section: a message list bound to a detail by a selection.
fn list_detail_section(theme: &dyn Theme, selection: &Signal<Option<u64>>) -> View {
    let list = message_list(theme, selection);
    let placeholder = label("Select a message")
        .caption()
        .build()
        .with_style(|s| s.padding(Space::Px(24.0)));
    list_detail(selection, list, detail_view)
        .placeholder(placeholder)
        .build()
}

/// The list pane: clickable rows that set the selection (which drives the
/// detail, and — at Compact — the drill-down).
fn message_list(theme: &dyn Theme, selection: &Signal<Option<u64>>) -> View {
    let colors = theme.colors();
    let rows = (0..12u64).map(|id| {
        let selection = selection.clone();
        let selected = selection.get() == Some(id);
        let bg = if selected {
            colors.primary.with_alpha(0.15)
        } else {
            colors.surface
        };
        label(format!("Message {id}"))
            .build()
            .with_style(move |s| {
                s.width_percent(100.0)
                    .padding(Space::Sm)
                    .background(bg)
                    .corner_radius(Radius::Px(6.0))
            })
            .on_click(move || selection.set(Some(id)))
    });
    vstack(rows)
        .gap(Space::Xs)
        .padding(Space::Sm)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

/// The detail pane for one message.
fn detail_view(id: u64) -> View {
    let theme = ThemeContext::current_theme();
    panel()
        .theme(&*theme)
        .build(vec![
            vstack([
                section(format!("Message {id}")).build(),
                label(format!(
                    "Body of message {id}. Side by side with the list on a wide window; \
                     drilled in over it on a narrow one — Escape or the platform back \
                     gesture returns to the list.",
                ))
                .body()
                .build(),
            ])
            .build(),
        ])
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
    let ld_selection = Signal::new(None::<u64>);
    let prev_class = Cell::new(width_class());
    let last_section = Cell::new(0u64);

    lumina_ui::app("Composition Demo")
        .size(1024, 680)
        .min_size(360, 420)
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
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
            let hint = label(format!(
                "{class_label} · Resize across 600 px / 1024 px breakpoints"
            ))
            .caption()
            .build();

            let header = if current_class == SizeClass::Compact {
                hstack([hint])
                    .padding(Space::Sm)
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
                .build()
                .on_click(move || open_toggle.set(!is_open));
                hstack([toggle_btn, spacer().build(), hint])
                    .padding(Space::Sm)
                    .build()
                    .with_style(|s| s.width_percent(100.0).flex_shrink(0.0))
            };

            let body = match section_idx {
                1 => form_section(&fields),
                2 => list_detail_section(&*theme, &ld_selection),
                _ => page_section(&*theme),
            }
            .with_style(|s| s.flex_grow(1.0).min_height(0.0).width_percent(100.0));

            let main = vstack([header, body])
                .gap(Space::Px(0.0))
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
