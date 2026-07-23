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

use lumina::{Signal, View};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::widgets::{SelectionState, TextFieldState};
use lumina_ui::{
    ListItem, SizeClass, form, label, list_detail, list_view, page, panel, section, sidebar_layout,
    text_input, vstack, width_class,
};

const SECTIONS: [&str; 3] = ["Page", "Form", "List & Detail"];

/// The section names as a filling `list_view`, bound to `nav_sel` — its single
/// selection is which section shows. Fills the sidebar / drawer height.
fn nav(nav_sel: &Signal<SelectionState>) -> View {
    let items: Vec<ListItem<String>> = SECTIONS
        .iter()
        .enumerate()
        .map(|(i, name)| ListItem::new(i as u64, name.to_string()))
        .collect();
    let text = ThemeContext::current_theme().colors().text;
    list_view(&items, move |data: &String, _selected| {
        label(data.clone())
            .color(text)
            .build()
            .with_style(|s| s.padding(6.0))
    })
    .selection(nav_sel.clone())
    .build()
}

/// A titled content card.
fn card(theme: &dyn Theme, title: &str, body: &str) -> View {
    let sp = theme.spacing();
    panel()
        .theme(theme)
        .build(vec![
            vstack([
                section(title).build(),
                label(body).body().wrap(None).build(),
            ])
            .gap(sp.sm)
            .build(),
        ])
        .with_style(|s| s.width_percent(100.0))
}

/// Page section: a readable-measure body that caps and centers on a wide window.
fn page_section(theme: &dyn Theme) -> View {
    let sp = theme.spacing();
    page(
        vstack([
            label("Page Container").heading().build(),
            label(
                "Caps content to a readable measure and centers it. Widen the window — \
                 the body stays put and the side margins grow instead of the text.",
            )
            .body()
            .wrap(None)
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
        .gap(sp.md)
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
    let detail_md = theme.spacing().md;
    let placeholder = label("Select a message")
        .caption()
        .build()
        .with_style(|s| s.padding(24.0));
    list_detail(selection, list, move |id| detail_view(detail_md, id))
        .placeholder(placeholder)
        .build()
}

/// The list pane: clickable rows that set the selection (which drives the
/// detail, and — at Compact — the drill-down).
fn message_list(theme: &dyn Theme, selection: &Signal<Option<u64>>) -> View {
    let sp = theme.spacing();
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
                    .padding(sp.sm)
                    .background(bg)
                    .corner_radius(6.0)
            })
            .on_click(move || selection.set(Some(id)))
    });
    vstack(rows)
        .gap(sp.xs)
        .padding(sp.sm)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

/// The detail pane for one message.
fn detail_view(gap: f32, id: u64) -> View {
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
                .wrap(None)
                .build(),
            ])
            .gap(gap)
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
    let sidebar_open = Signal::new(width_class() != SizeClass::Compact);
    let sidebar_width = Signal::new(240.0);
    let fields = std::rc::Rc::new(FormFields {
        first: TextFieldState::new(""),
        last: TextFieldState::new(""),
        email: TextFieldState::new(""),
        about: TextFieldState::new(""),
    });
    let ld_selection = Signal::new(None::<u64>);

    lumina_ui::app("Composition Demo")
        .size(1024, 680)
        .min_size(360, 420)
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            let section_idx = nav_sel.get().selected.iter().copied().next().unwrap_or(0);

            let main = match section_idx {
                1 => form_section(&fields),
                2 => list_detail_section(&*theme, &ld_selection),
                _ => page_section(&*theme),
            };

            let nav_sel_for_pane = nav_sel.clone();
            sidebar_layout(move || nav(&nav_sel_for_pane), main)
                .sidebar_width(&sidebar_width)
                .open(&sidebar_open)
                .min_width(180.0)
                .max_width(320.0)
                .build()
        })
        .run()
        .expect("failed to run app");
}
