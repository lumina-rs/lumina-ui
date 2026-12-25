//! Responsive Form Layout Demo
//!
//! Demonstrates [`form`] and [`adaptive`] working together across three width
//! breakpoints (`Compact`, `Regular`, and `Expanded`), with interactive section
//! navigation, generous multi-column spacing, and live viewport reporting.
//!
//! ```bash
//! cargo run --example form_layout_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{AlignItems, Key, Modifier, Radius, Shortcut, Signal, View};
use lumina_ui::WidgetIcons;
use lumina_ui::layout::{columns, hstack, spacer};
use lumina_ui::theme::{Space, ThemeContext};
use lumina_ui::widgets::{ButtonVariant, button, interactive_surface, text_input};
use lumina_ui::{
    SizeClass, TextFieldState, adaptive, component, form, label, page, panel, section, viewport,
    vstack, width_class,
};

const DESTINATIONS: [&str; 3] = ["All Sections", "Contact", "Location & Notes"];

fn navigation_rail(active: &Signal<usize>) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let items: Vec<View> = DESTINATIONS
        .iter()
        .enumerate()
        .map(|(idx, &title)| {
            let is_selected = active.get() == idx;
            let active_write = active.clone();
            interactive_surface(
                label(title)
                    .body()
                    .color(if is_selected {
                        colors.primary
                    } else {
                        colors.text
                    })
                    .build(),
            )
            .label(title)
            .selected(is_selected)
            .padding_vh(Space::Sm, Space::Md)
            .corner_radius(Radius::Md)
            .on_click(move || active_write.set(idx))
            .build()
        })
        .collect();

    panel()
        .build(vec![
            vstack([
                section("Sections").build(),
                vstack(items).gap(Space::Xs).build(),
            ])
            .gap(Space::Sm)
            .build(),
        ])
        .with_style(|s| s.width(200.0))
}

#[derive(Clone)]
struct FormFields {
    first: TextFieldState,
    last: TextFieldState,
    email: TextFieldState,
    phone: TextFieldState,
    city: TextFieldState,
    notes: TextFieldState,
}

impl FormFields {
    fn new() -> Self {
        Self {
            first: TextFieldState::new(""),
            last: TextFieldState::new(""),
            email: TextFieldState::new(""),
            phone: TextFieldState::new(""),
            city: TextFieldState::new(""),
            notes: TextFieldState::new(""),
        }
    }
}

fn details_aside(fields: &FormFields) -> View {
    let name = format!("{} {}", fields.first.get(), fields.last.get())
        .trim()
        .to_string();
    let display_name = if name.is_empty() {
        "Unassigned".to_string()
    } else {
        name
    };
    let city_val = fields.city.get();
    let display_city = if city_val.trim().is_empty() {
        "Not specified".to_string()
    } else {
        city_val
    };

    panel()
        .build(vec![
            vstack([
                section("Summary").build(),
                label(format!("Contact: {display_name}")).caption().build(),
                label(format!("City: {display_city}")).caption().build(),
                label("Breakpoints: 600 px · 1024 px").caption().build(),
            ])
            .gap(Space::Sm)
            .build(),
        ])
        .with_style(|s| s.width(230.0))
}

fn fields_view(active: usize, wide_columns: bool, fields: &FormFields) -> View {
    let contact_left = form()
        .field("First name", text_input(&fields.first).build())
        .field("Email address", text_input(&fields.email).build())
        .build();
    let contact_right = form()
        .field("Last name", text_input(&fields.last).build())
        .field("Phone", text_input(&fields.phone).build())
        .build();
    let location_form = form()
        .field("City", text_input(&fields.city).build())
        .field("Notes", text_input(&fields.notes).build())
        .columns_when_wide(if wide_columns { 2 } else { 1 })
        .build();

    let contact_block = if wide_columns {
        columns([contact_left, contact_right])
            .gap(Space::Xl)
            .build()
    } else {
        form()
            .field("First name", text_input(&fields.first).build())
            .field("Last name", text_input(&fields.last).build())
            .field("Email address", text_input(&fields.email).build())
            .field("Phone", text_input(&fields.phone).build())
            .build()
    };

    match active {
        1 => vstack([section("Contact Details").build(), contact_block])
            .gap(Space::Md)
            .build(),
        2 => vstack([section("Location & Notes").build(), location_form])
            .gap(Space::Md)
            .build(),
        _ => vstack([
            vstack([section("Contact Details").build(), contact_block])
                .gap(Space::Md)
                .build(),
            vstack([section("Location & Notes").build(), location_form])
                .gap(Space::Md)
                .build(),
        ])
        .gap(Space::Xl)
        .build(),
    }
}

fn main() {
    let active_section = Signal::new(0usize);
    let fields = FormFields::new();

    lumina_ui::app("Responsive Form Layout")
        .size(1160, 680)
        .min_size(360, 420)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .shortcut(
            Shortcut::quit(),
            "Quit",
            lumina_ui::request_close,
        )
        .build(move |_cx| {
            let dark = lumina_ui::preferences().color_scheme.is_dark();
            let theme_hint = Shortcut::new(Modifier::Primary, Key::D).display();
            let selected_section = active_section.get();

            let header_status = component("viewport-header", move || {
                let vp = viewport().get();
                let layout_mode = match width_class() {
                    SizeClass::Compact => "Compact (<600 px · stacked)",
                    SizeClass::Regular => "Regular (600–1024 px · shared gutter)",
                    SizeClass::Expanded => "Expanded (>1024 px · two columns + summary)",
                };
                label(format!(
                    "{:.0} × {:.0} px — {layout_mode} · Resize across breakpoints or press {theme_hint}",
                    vp.width, vp.height
                ))
                .caption()
                .build()
            });

            let header = hstack([
                vstack([label("Responsive Form Layout").title().build(), header_status])
                    .gap(Space::Xs)
                    .build(),
                spacer().build(),
                button(if dark { "Light theme" } else { "Dark theme" })
                    .variant(ButtonVariant::Secondary)
                    .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
                    .build()
                    .on_click(lumina_ui::toggle_color_scheme),
            ])
            .align(AlignItems::Center)
            .build();

            let body = adaptive()
                .compact({
                    let active_section = active_section.clone();
                    let fields = fields.clone();
                    move || {
                        let compact_nav = hstack(
                            DESTINATIONS
                                .iter()
                                .enumerate()
                                .map(|(idx, &title)| {
                                    let active_write = active_section.clone();
                                    button(title)
                                        .variant(ButtonVariant::Secondary)
                                        .active(selected_section == idx)
                                        .build()
                                        .on_click(move || active_write.set(idx))
                                })
                                .collect::<Vec<_>>(),
                        )
                        .gap(Space::Sm)
                        .build();
                        vstack([
                            compact_nav,
                            fields_view(selected_section, false, &fields),
                        ])
                        .gap(Space::Lg)
                        .build()
                    }
                })
                .regular({
                    let active_section = active_section.clone();
                    let fields = fields.clone();
                    move || {
                        columns([
                            navigation_rail(&active_section),
                            panel()
                                .build(vec![fields_view(selected_section, false, &fields)])
                                .with_style(|s| s.flex(1.0)),
                        ])
                        .gap(Space::Lg)
                        .build()
                    }
                })
                .expanded({
                    let active_section = active_section.clone();
                    let fields = fields.clone();
                    move || {
                        columns([
                            navigation_rail(&active_section),
                            panel()
                                .build(vec![fields_view(selected_section, true, &fields)])
                                .with_style(|s| s.flex(1.0)),
                            details_aside(&fields),
                        ])
                        .gap(Space::Lg)
                        .build()
                    }
                })
                .build();

            let content = vstack([header, body]).gap(Space::Xl).build();

            page(content).max_width(1080.0).build()
        })
        .run()
        .expect("failed to run app");
}
