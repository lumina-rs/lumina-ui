//! Lumina UI Demo Application
//!
//! Demonstrates core widget functionality:
//! - Button variants (Primary, Secondary, Ghost, Danger)
//! - Slider states (interactive, disabled, focused)
//! - Layout helpers (vstack, hstack, spacer, label)
//! - Theme switching (Frosted / Obsidian)
//!
//! # Running
//!
//! ```bash
//! cargo run --example demo_app
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{AlignItems, Key, Modifier, Shortcut, Signal};
use lumina_ui::WidgetIcons;
use lumina_ui::layout::{hstack, label, page, section, spacer, vstack};
use lumina_ui::theme::Space;
use lumina_ui::widgets::{ButtonVariant, button, panel, slider};

fn main() {
    let click_count = Signal::new(0u32);
    let slider_value = Signal::new(50.0f32);
    let slider_disabled_value = Signal::new(30.0f32);

    lumina_ui::app("Lumina UI Demo")
        .size(680, 480)
        .min_size(400, 320)
        .global_shortcut(
            Shortcut::key_only(Key::Escape),
            "Quit",
            lumina_ui::request_close,
        )
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build({
            let click_count = click_count.clone();
            let slider_value = slider_value.clone();
            let slider_disabled_value = slider_disabled_value.clone();

            move |_cx| {
                let is_dark = lumina_ui::preferences().color_scheme.is_dark();

                // Title
                let title = label("Lumina UI Demo").title().build();

                // Button row
                let btn_primary = button("Primary")
                    .variant(ButtonVariant::Primary)
                    .build()
                    .on_click({
                        let count = click_count.clone();
                        move || count.update(|c| *c += 1)
                    });
                let btn_secondary = button("Secondary")
                    .variant(ButtonVariant::Secondary)
                    .build()
                    .on_click({
                        let count = click_count.clone();
                        move || count.update(|c| *c += 1)
                    });
                let btn_ghost = button("Ghost")
                    .variant(ButtonVariant::Ghost)
                    .build()
                    .on_click({
                        let count = click_count.clone();
                        move || count.update(|c| *c += 1)
                    });
                let btn_danger = button("Danger")
                    .variant(ButtonVariant::Danger)
                    .build()
                    .on_click({
                        let count = click_count.clone();
                        move || count.update(|c| *c += 1)
                    });

                // Theme toggle
                let theme_label = if is_dark { "Light" } else { "Dark" };
                let theme_btn = button(theme_label)
                    .variant(ButtonVariant::Secondary)
                    .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
                    .build()
                    .on_click(lumina_ui::toggle_color_scheme);

                let buttons = hstack([
                    btn_primary,
                    btn_secondary,
                    btn_ghost,
                    btn_danger,
                    spacer().into(),
                    theme_btn,
                ])
                .gap(Space::Md)
                .align(AlignItems::Center)
                .build();

                // Sliders section
                let slider_heading = section("Sliders").build();
                let slider_val = slider_value.get();

                let slider_row = hstack([
                    label(format!("Value: {:.0}", slider_val)).caption().build(),
                    slider(&slider_value)
                        .key("slider-main")
                        .range(0.0, 100.0)
                        .build(),
                ])
                .gap(Space::Lg)
                .build();

                let disabled_row = hstack([
                    label("Disabled:").caption().build(),
                    slider(&slider_disabled_value)
                        .key("slider-disabled")
                        .range(0.0, 100.0)
                        .disabled(true)
                        .build(),
                ])
                .gap(Space::Lg)
                .build();

                let sliders_section = vstack([slider_heading, slider_row, disabled_row])
                    .gap(Space::Md)
                    .build();

                let theme_key = Shortcut::new(Modifier::Primary, Key::D).display();
                let counter = label(format!("Clicks: {}", click_count.get()))
                    .heading()
                    .build();
                let instructions = label(format!("{theme_key}: Toggle dark mode  ·  Esc: Quit"))
                    .caption()
                    .build();

                let card = panel().padding(Space::Xl).build(vec![
                    vstack([title, buttons, sliders_section, counter, instructions])
                        .gap(Space::Lg)
                        .build(),
                ]);

                page(card).max_width(640.0).build()
            }
        })
        .run()
        .expect("failed to run app");
}
