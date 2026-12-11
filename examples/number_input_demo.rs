//! Number Input Demo
//!
//! Standalone test for the number input widget with keyboard editing and
//! scroll-wheel stepping.
//!
//! # Controls
//!
//! - **Click**: Edit directly (**Enter** to commit, **Esc** to cancel)
//! - **Drag horizontally**: Scrub value (**Shift** ×10, **Alt** ×0.1, **Esc** to revert)
//! - **Up/Down** or **Scroll wheel** (when focused, or on hover for Percentage): Step value
//! - **⌘D**: Toggle dark mode
//! - **Q / ⌘Q**: Quit
//!
//! ```bash
//! cargo run --example number_input_demo
//! ```

use lumina::{Key, Modifier, Shortcut};
use lumina_ui::layout::{hstack, label, vstack};
use lumina_ui::theme::{Space, ThemeContext};
use lumina_ui::{NumberInputState, ScrollToStep, number_input};

fn main() {
    let temperature = NumberInputState::new(72.0);
    let quantity = NumberInputState::new(1.0);
    let percentage = NumberInputState::new(50.0);

    lumina_ui::app("Number Input Demo")
        .size(480, 400)
        .min_size(320, 300)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .global_shortcut(Shortcut::new(Modifier::Primary, Key::Q), "Quit", || {
            std::process::exit(0)
        })
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build({
            let temperature = temperature.clone();
            let quantity = quantity.clone();
            let percentage = percentage.clone();

            move |_cx| {
                let theme = ThemeContext::current_theme();
                let colors = theme.colors();

                let title = label("Number Input").title().build();

                let hint = label(
                    "Drag horizontally to scrub \u{2022} Click to edit \u{2022} Scroll when focused (hover on %) \u{2022} Shift \u{00D7}10 / Alt \u{00D7}0.1",
                )
                .caption()
                .build();

                // Temperature (precision inferred as 1 from step 0.5)
                let temp_label = label("Temperature (\u{00B0}F):").caption().build();
                let temp_input = number_input(&temperature)
                    .key("temperature")
                    .range(-40.0, 120.0)
                    .step(0.5)
                    .theme(&*theme)
                    .build();
                let temp_row = hstack([temp_label, temp_input]).gap(Space::Lg).build();

                // Quantity (precision inferred as 0 from step 1.0)
                let qty_label = label("Quantity:").caption().build();
                let qty_input = number_input(&quantity)
                    .key("quantity")
                    .range(1.0, 99.0)
                    .step(1.0)
                    .theme(&*theme)
                    .build();
                let qty_row = hstack([qty_label, qty_input]).gap(Space::Lg).build();

                // Percentage (precision inferred as 0 from step 5.0)
                let pct_label = label("Percentage:").caption().build();
                let pct_input = number_input(&percentage)
                    .key("percentage")
                    .range(0.0, 100.0)
                    .step(5.0)
                    .scroll_to_step(ScrollToStep::Always)
                    .theme(&*theme)
                    .build();
                let pct_row = hstack([pct_label, pct_input]).gap(Space::Lg).build();

                // Disabled
                let dis_label = label("Disabled:").caption().build();
                let dis_input = number_input(&NumberInputState::new(42.0))
                    .key("disabled")
                    .disabled(true)
                    .theme(&*theme)
                    .build();
                let dis_row = hstack([dis_label, dis_input]).gap(Space::Lg).build();

                // Current values readout
                let readout = label(format!(
                    "temp={:.1}  qty={:.0}  pct={:.0}",
                    temperature.get(),
                    quantity.get(),
                    percentage.get(),
                ))
                .caption()
                .build();

                let footer = label("\u{2318}D: Theme  |  Q / \u{2318}Q: Quit")
                    .caption()
                    .build();

                vstack([
                    title, hint, temp_row, qty_row, pct_row, dis_row, readout, footer,
                ])
                    .gap(Space::Lg)
                    .padding(Space::Xxl)
                    .build()
                    .with_style(|s| s.background(colors.background))
            }
        })
        .run().expect("failed to run app");
}
