//! List activation demo — verifies `list_view().on_activate()`.
//!
//! Single-click selects a row (highlight). Double-click, or Tab-to-focus then
//! Enter, *activates* it — the header reports the last activated id.
//!
//! ```bash
//! cargo run --example list_activate_demo
//! ```

use lumina::Signal;
use lumina_ui::theme::ThemeContext;
use lumina_ui::widgets::{ScrollState, SelectionState};
use lumina_ui::{ListItem, label, list_view, vstack};

fn main() {
    let items: Vec<ListItem<String>> = (0..12)
        .map(|i| ListItem::new(i, format!("Row {i}")))
        .collect();
    let selection = Signal::new(SelectionState::new());
    let scroll = Signal::new(ScrollState::default());
    let activated = Signal::new(None::<u64>);

    lumina_ui::app("List Activate Demo")
        .size(400, 560)
        .build(move |_cx| {
            let text = ThemeContext::current_theme().colors().text;
            let header = label(match activated.get() {
                Some(id) => format!("Activated: Row {id}  (double-click or Enter)"),
                None => "Activated: none  (double-click a row, or Tab + Enter)".to_string(),
            })
            .build()
            .with_style(|s| s.padding(12.0));

            let activated = activated.clone();
            let list = list_view(&items, move |data: &String, _selected| {
                label(data.clone())
                    .color(text)
                    .build()
                    .with_style(|s| s.padding(10.0))
            })
            .selection(selection.clone())
            .scroll(scroll.clone())
            .on_activate(move |id| activated.set(Some(id)))
            .build();

            vstack([header, list])
                .build()
                .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        })
        .run()
        .expect("failed to run app");
}
