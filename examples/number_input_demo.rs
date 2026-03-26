//! Number Input Demo
//!
//! Standalone test for the number input widget with keyboard editing.
//!
//! ```bash
//! cargo run --example number_input_demo
//! ```

use std::cell::Cell;
use std::rc::Rc;

use lumina::{AlignItems, ColorScheme, Key, Shortcut, Signal};
use lumina_ui::layout::{hstack, label, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::{number_input, NumberInputState, WidgetIcons};

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());

    let temperature = NumberInputState::new(72.0);
    let quantity = NumberInputState::new(1.0);
    let percentage = NumberInputState::new(50.0);

    let widget_icons: Rc<Cell<Option<WidgetIcons>>> = Rc::new(Cell::new(None));

    lumina_ui::app("Number Input Demo")
        .size(480, 400)
        .min_size(320, 300)
        .on_setup({
            let icons = widget_icons.clone();
            move |cx| {
                #[cfg(feature = "svg")]
                {
                    icons.set(WidgetIcons::load(cx.renderer, 16));
                }
                let _ = cx;
            }
        })
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
        })
        .shortcut(Shortcut::key_only(Key::D), "Toggle Dark Mode", {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .build({
            let dark_mode = dark_mode.clone();
            let temperature = temperature.clone();
            let quantity = quantity.clone();
            let percentage = percentage.clone();
            let widget_icons = widget_icons.clone();

            move |_cx| {
                let is_dark = dark_mode.get();
                let icons = widget_icons.get();
                let theme: Box<dyn Theme> = if is_dark {
                    let mut t = ObsidianTheme::new();
                    if let Some(icons) = icons { t = t.with_widget_icons(icons); }
                    Box::new(t)
                } else {
                    let mut t = FrostedTheme::new();
                    if let Some(icons) = icons { t = t.with_widget_icons(icons); }
                    Box::new(t)
                };
                ThemeContext::set_current(if is_dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });
                let colors = theme.colors();

                let title = label("Number Input")
                    .font_size(20.0)
                    .color(colors.text)
                    .build();

                let hint = label("Click to edit \u{2022} Up/Down to step \u{2022} Enter to commit \u{2022} Esc to cancel")
                    .font_size(11.0)
                    .color(colors.text_tertiary)
                    .build();

                // Temperature
                let temp_label = label("Temperature (\u{00B0}F):")
                    .font_size(13.0)
                    .color(colors.text_secondary)
                    .build();
                let temp_input = number_input(&temperature)
                    .key("temperature")
                    .range(-40.0, 120.0)
                    .step(0.5)
                    .precision(1)
                    .theme(&*theme)
                    .build();
                let temp_row = hstack([temp_label, temp_input])
                    .gap(12.0)
                    .align(AlignItems::Center)
                    .build();

                // Quantity
                let qty_label = label("Quantity:")
                    .font_size(13.0)
                    .color(colors.text_secondary)
                    .build();
                let qty_input = number_input(&quantity)
                    .key("quantity")
                    .range(1.0, 99.0)
                    .step(1.0)
                    .precision(0)
                    .theme(&*theme)
                    .build();
                let qty_row = hstack([qty_label, qty_input])
                    .gap(12.0)
                    .align(AlignItems::Center)
                    .build();

                // Percentage
                let pct_label = label("Percentage:")
                    .font_size(13.0)
                    .color(colors.text_secondary)
                    .build();
                let pct_input = number_input(&percentage)
                    .key("percentage")
                    .range(0.0, 100.0)
                    .step(5.0)
                    .precision(0)
                    .theme(&*theme)
                    .build();
                let pct_row = hstack([pct_label, pct_input])
                    .gap(12.0)
                    .align(AlignItems::Center)
                    .build();

                // Disabled
                let dis_label = label("Disabled:")
                    .font_size(13.0)
                    .color(colors.text_secondary)
                    .build();
                let dis_input = number_input(&NumberInputState::new(42.0))
                    .key("disabled")
                    .disabled(true)
                    .theme(&*theme)
                    .build();
                let dis_row = hstack([dis_label, dis_input])
                    .gap(12.0)
                    .align(AlignItems::Center)
                    .build();

                // Current values readout
                let readout = label(&format!(
                    "temp={:.1}  qty={:.0}  pct={:.0}",
                    temperature.get(),
                    quantity.get(),
                    percentage.get(),
                ))
                .font_size(12.0)
                .color(colors.text_tertiary)
                .build();

                vstack([title, hint, temp_row, qty_row, pct_row, dis_row, readout])
                    .gap(16.0)
                    .padding(32.0)
                    .build()
                    .with_style(|s| s.background(colors.background).width_percent(100.0).height_percent(100.0))
            }
        })
        .run();
}
