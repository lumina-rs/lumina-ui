//! List-View Fill Demo
//!
//! A `list_view` with **no `viewport_height`** sitting under a header. It fills
//! the remaining height, measures itself after layout, and virtualizes to match
//! — the ergonomic default. Scroll to see rows recycle.
//!
//! ```bash
//! cargo run --example list_view_fill_demo
//! ```

use std::rc::Rc;

use lumina_ui::theme::ThemeContext;
use lumina_ui::{ListItem, ListState, label, list_view, vstack};

fn main() {
    let items: Rc<[ListItem<String>]> = (0..60)
        .map(|i| ListItem::new(i, format!("Row {i}")))
        .collect();
    let list = ListState::new();

    lumina_ui::app("List View Fill Demo")
        .size(400, 600)
        .on_tick({
            let mut list = list.clone();
            move |dt| list.tick(dt)
        })
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            let colors = theme.colors();

            let header = label("A list_view with no viewport_height — it fills below:")
                .build()
                .with_style(|s| s.padding(12.0));

            let rows = list_view(&list, items.clone(), {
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
            .build(); // fill is the default — no viewport_height

            vstack([header, rows]).build().with_style(move |s| {
                s.width_percent(100.0)
                    .height_percent(100.0)
                    .background(colors.background)
            })
        })
        .run()
        .expect("failed to run app");
}
