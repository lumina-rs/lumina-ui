//! List-View Fill Demo
//!
//! A `list_view` with **no `viewport_height`** sitting under a header. It fills
//! the remaining height, measures itself after layout, and virtualizes to match
//! — the ergonomic default. Scroll to see rows recycle.
//!
//! ```bash
//! cargo run --example list_view_fill_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::rc::Rc;

use lumina_ui::{ListItem, ListState, Space, label, list_view, vstack};

fn main() {
    let items: Rc<[ListItem<String>]> = (0..60)
        .map(|i| ListItem::new(i, format!("Row {i}")))
        .collect();
    let list = ListState::new();

    lumina_ui::app("List View Fill Demo")
        .size(400, 600)
        .build(move |_cx| {
            let header = label("A list_view with no viewport_height — it fills below:")
                .build()
                .with_style(|s| s.padding(Space::Md));

            let rows = list_view(&list, items.clone(), move |data: &String, _selected| {
                label(data.clone()).build()
            })
            .build(); // fill is the default — no viewport_height

            vstack([header, rows]).build()
        })
        .run()
        .expect("failed to run app");
}
