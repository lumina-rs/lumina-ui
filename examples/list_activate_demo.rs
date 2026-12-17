//! List activation demo — verifies `list_view().on_activate()`.
//!
//! Single-click selects a row (highlight). Double-click, or Tab-to-focus then
//! Enter, *activates* it — the header reports the last activated id.
//!
//! ```bash
//! cargo run --example list_activate_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::rc::Rc;

use lumina::Signal;
use lumina_ui::{ListItem, ListState, Space, label, list_view, vstack};

fn main() {
    let items: Rc<[ListItem<String>]> = (0..12)
        .map(|i| ListItem::new(i, format!("Row {i}")))
        .collect();
    let list = ListState::new();
    let activated = Signal::new(None::<u64>);

    lumina_ui::app("List Activate Demo")
        .size(400, 560)
        .build(move |_cx| {
            let header = label(match activated.get() {
                Some(id) => format!("Activated: Row {id}  (double-click or Enter)"),
                None => "Activated: none  (double-click a row, or Tab + Enter)".to_string(),
            })
            .build()
            .with_style(|s| s.padding(Space::Md));

            let activated = activated.clone();
            let rows = list_view(&list, items.clone(), move |data: &String, _selected| {
                label(data.clone()).build()
            })
            .on_activate(move |id| activated.set(Some(id)))
            .build();

            vstack([header, rows]).build()
        })
        .run()
        .expect("failed to run app");
}
