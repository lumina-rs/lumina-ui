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

use lumina::{ColorScheme, Key, Modifier, Shortcut, Signal};
use lumina_ui::layout::{hstack, label, section, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::widgets::{ButtonVariant, button, slider};

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let click_count = Signal::new(0u32);
    let slider_value = Signal::new(50.0f32);
    let slider_disabled_value = Signal::new(30.0f32);
    let slider_focused_value = Signal::new(60.0f32);

    lumina_ui::app("Lumina UI Demo")
        .size(800, 600)
        .min_size(400, 300)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
        })
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
        )
        .build({
            let dark_mode = dark_mode.clone();
            let click_count = click_count.clone();
            let slider_value = slider_value.clone();
            let slider_disabled_value = slider_disabled_value.clone();
            let slider_focused_value = slider_focused_value.clone();

            move |_cx| {
                let is_dark = dark_mode.get();
                let theme: Box<dyn Theme> = if is_dark {
                    Box::new(ObsidianTheme::new())
                } else {
                    Box::new(FrostedTheme::new())
                };
                ThemeContext::set_current(if is_dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });
                let colors = theme.colors();

                // Title
                let title = label("Lumina UI Demo").title().build();

                // Button row
                let btn_primary = button("Primary")
                    .variant(ButtonVariant::Primary)
                    .theme(&*theme)
                    .build()
                    .on_click({
                        let count = click_count.clone();
                        move || count.update(|c| *c += 1)
                    });
                let btn_secondary = button("Secondary")
                    .variant(ButtonVariant::Secondary)
                    .theme(&*theme)
                    .build()
                    .on_click({
                        let count = click_count.clone();
                        move || count.update(|c| *c += 1)
                    });
                let btn_ghost = button("Ghost")
                    .variant(ButtonVariant::Ghost)
                    .theme(&*theme)
                    .build()
                    .on_click({
                        let count = click_count.clone();
                        move || count.update(|c| *c += 1)
                    });
                let btn_danger = button("Danger")
                    .variant(ButtonVariant::Danger)
                    .theme(&*theme)
                    .build()
                    .on_click({
                        let count = click_count.clone();
                        move || count.update(|c| *c += 1)
                    });

                // Theme toggle
                let theme_label = if is_dark { "Light Mode" } else { "Dark Mode" };
                let theme_btn = button(theme_label)
                    .variant(ButtonVariant::Ghost)
                    .theme(&*theme)
                    .build()
                    .on_click({
                        let dark_mode = dark_mode.clone();
                        move || dark_mode.update(|d| *d = !*d)
                    });

                let buttons = hstack([
                    btn_primary,
                    btn_secondary,
                    btn_ghost,
                    btn_danger,
                    spacer().into(),
                    theme_btn,
                ])
                .gap(12.0)
                .build();

                // Sliders section
                let slider_heading = section("Sliders").build();
                let slider_val = slider_value.get();

                let slider_row = hstack([
                    label(&format!("Value: {:.0}", slider_val))
                        .caption()
                        .build(),
                    slider(&slider_value)
                        .key("slider-main")
                        .range(0.0, 100.0)
                        .theme(&*theme)
                        .build(),
                ])
                .gap(12.0)
                .build();

                let disabled_row = hstack([
                    label("Disabled:").caption().build(),
                    slider(&slider_disabled_value)
                        .key("slider-disabled")
                        .range(0.0, 100.0)
                        .theme(&*theme)
                        .disabled(true)
                        .build(),
                ])
                .gap(12.0)
                .build();

                let focused_row = hstack([
                    label("Focused:").caption().build(),
                    slider(&slider_focused_value)
                        .key("slider-focused")
                        .range(0.0, 100.0)
                        .theme(&*theme)
                        .focused(true)
                        .build(),
                ])
                .gap(12.0)
                .build();

                let sliders_section =
                    vstack([slider_heading, slider_row, disabled_row, focused_row])
                        .gap(8.0)
                        .build();

                // Click counter
                let counter = label(&format!("Clicks: {}", click_count.get()))
                    .heading()
                    .build();

                // Instructions
                let instructions = label("\u{2318}D: Toggle dark mode  \u{2022}  Esc: Quit")
                    .caption()
                    .build();

                vstack([
                    title,
                    buttons,
                    spacer().min(8.0).into(),
                    sliders_section,
                    spacer().min(8.0).into(),
                    counter,
                    spacer().into(),
                    instructions,
                ])
                .gap(8.0)
                .padding(32.0)
                .build()
                .with_style(|s| {
                    s.background(colors.background)
                        .width_percent(100.0)
                        .height_percent(100.0)
                })
            }
        })
        .run();
}
