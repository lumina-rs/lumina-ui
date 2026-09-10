//! Number Input Demo
//!
//! Standalone test for the number input widget with keyboard editing.
//!
//! ```bash
//! cargo run --example number_input_demo
//! ```

use lumina::{AlignItems, ColorScheme, Key, Modifier, Shortcut, Signal};
use lumina_ui::layout::{hstack, label, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Space, Theme, ThemeContext};
use lumina_ui::{NumberInputState, WidgetIcons, number_input};

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());

    let temperature = NumberInputState::new(72.0);
    let quantity = NumberInputState::new(1.0);
    let percentage = NumberInputState::new(50.0);

    lumina_ui::app("Number Input Demo")
        .size(480, 400)
        .min_size(320, 300)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
        })
        .shortcut(Shortcut::new(Modifier::Primary, Key::D), "Toggle Dark Mode", {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .build({
            let dark_mode = dark_mode.clone();
            let temperature = temperature.clone();
            let quantity = quantity.clone();
            let percentage = percentage.clone();

            move |_cx| {
                let is_dark = dark_mode.get();
                let icons = WidgetIcons::current();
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

                let title = label("Number Input").title().build();

                let hint = label("Click to edit \u{2022} Up/Down to step \u{2022} Enter to commit \u{2022} Esc to cancel")
                    .caption()
                    .build();

                // Temperature
                let temp_label = label("Temperature (\u{00B0}F):").caption().build();
                let temp_input = number_input(&temperature)
                    .key("temperature")
                    .range(-40.0, 120.0)
                    .step(0.5)
                    .precision(1)
                    .scroll_to_step(true)
                    .theme(&*theme)
                    .build();
                let temp_row = hstack([temp_label, temp_input])
                    .gap(Space::Lg)
                    .align(AlignItems::Center)
                    .build();

                // Quantity
                let qty_label = label("Quantity:").caption().build();
                let qty_input = number_input(&quantity)
                    .key("quantity")
                    .range(1.0, 99.0)
                    .step(1.0)
                    .precision(0)
                    .scroll_to_step(true)
                    .theme(&*theme)
                    .build();
                let qty_row = hstack([qty_label, qty_input])
                    .gap(Space::Lg)
                    .align(AlignItems::Center)
                    .build();

                // Percentage
                let pct_label = label("Percentage:").caption().build();
                let pct_input = number_input(&percentage)
                    .key("percentage")
                    .range(0.0, 100.0)
                    .step(5.0)
                    .precision(0)
                    .scroll_to_step(true)
                    .theme(&*theme)
                    .build();
                let pct_row = hstack([pct_label, pct_input])
                    .gap(Space::Lg)
                    .align(AlignItems::Center)
                    .build();

                // Disabled
                let dis_label = label("Disabled:").caption().build();
                let dis_input = number_input(&NumberInputState::new(42.0))
                    .key("disabled")
                    .disabled(true)
                    .theme(&*theme)
                    .build();
                let dis_row = hstack([dis_label, dis_input])
                    .gap(Space::Lg)
                    .align(AlignItems::Center)
                    .build();

                // Current values readout
                let readout = label(format!(
                    "temp={:.1}  qty={:.0}  pct={:.0}",
                    temperature.get(),
                    quantity.get(),
                    percentage.get(),
                ))
                .caption()
                .build();

                vstack([title, hint, temp_row, qty_row, pct_row, dis_row, readout])
                    .gap(Space::Lg)
                    .padding(Space::Xxl)
                    .build()
                    .with_style(|s| s.background(colors.background))
            }
        })
        .run().expect("failed to run app");
}
