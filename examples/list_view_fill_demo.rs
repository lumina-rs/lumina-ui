//! List-View Fill Demo
//!
//! A `list_view` with **no `viewport_height`** sitting under a header. It fills
//! the remaining height, measures itself after layout, and virtualizes to match
//! — the ergonomic default. Scroll to see rows recycle.
//!
//! ```bash
//! cargo run --example list_view_fill_demo
//! ```

use lumina::Signal;
use lumina_ui::theme::ThemeContext;
use lumina_ui::widgets::{ScrollState, SelectionState};
use lumina_ui::{ListItem, label, list_view, vstack};

fn main() {
    let items: Vec<ListItem<String>> = (0..60)
        .map(|i| ListItem::new(i, format!("Row {i}")))
        .collect();
    let selection = Signal::new(SelectionState::new());
    let scroll = Signal::new(ScrollState::default());

    lumina_ui::app("List View Fill Demo")
        .size(400, 600)
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            let colors = theme.colors();

            let header = label("A list_view with no viewport_height — it fills below:")
                .build()
                .with_style(|s| s.padding(12.0));

            let list = list_view(&items, {
                let colors = colors.clone();
                move |data: &String, selected: bool| {
                    let color = if selected {
                        colors.primary
                    } else {
                        colors.text
                    };
                    label(data.clone())
                        .color(color)
                        .build()
                        .with_style(|s| s.padding(10.0))
                }
            })
            .selection(selection.clone())
            .scroll(scroll.clone())
            .build(); // fill is the default — no viewport_height

            vstack([header, list]).build().with_style(move |s| {
                s.width_percent(100.0)
                    .height_percent(100.0)
                    .background(colors.background)
            })
        })
        .run()
        .expect("failed to run app");
}
