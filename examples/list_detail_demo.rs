//! List-Detail Demo
//!
//! A selection-bound list and detail. Wide, they sit side by side; narrow (this
//! window starts Compact), selecting an item drills the detail in over the list
//! and the back gesture / Escape returns to it — routed through the central
//! back dispatcher, no per-app wiring.
//!
//! ```bash
//! cargo run --example list_detail_demo
//! ```

use lumina::{Signal, View};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::{label, list_detail, panel, section, vstack};

/// The detail pane for one item.
fn detail_view(theme: &dyn Theme, id: u64) -> View {
    let gap = theme.spacing().md;
    panel()
        .theme(theme)
        .build(vec![
            vstack([
                section(format!("Message {id}")).build(),
                label(format!(
                    "Body of message {id}. On a narrow window this drilled in — \
                     press Escape or use the platform back gesture to return to the list."
                ))
                .wrap(None)
                .build(),
            ])
            .gap(gap)
            .build(),
        ])
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

/// A simple clickable list pane bound to `selection` — each row sets the
/// selection on click, which is all ListDetail needs to drive the drill-down.
fn message_list(theme: &dyn Theme, selection: &Signal<Option<u64>>) -> View {
    let sp = theme.spacing();
    let colors = theme.colors();
    let rows = (0..8u64).map(|id| {
        let selection = selection.clone();
        let selected = selection.get() == Some(id);
        let bg = if selected {
            colors.primary.with_alpha(0.15)
        } else {
            colors.surface
        };
        label(format!("Message {id}"))
            .build()
            .with_style(move |s| {
                s.width_percent(100.0)
                    .padding(sp.md)
                    .background(bg)
                    .corner_radius(6.0)
            })
            .on_click(move || selection.set(Some(id)))
    });
    vstack(rows)
        .gap(sp.sm)
        .padding(sp.md)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

fn main() {
    let selection = Signal::new(None::<u64>);

    lumina_ui::app("List Detail Demo")
        .size(480, 760) // start Compact to exercise the drill-down
        .min_size(360, 400)
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            let list = message_list(&*theme, &selection);

            let detail_theme = theme.clone();
            let placeholder = label("Select a message")
                .caption()
                .build()
                .with_style(|s| s.padding(24.0));

            list_detail(&selection, list, move |id| detail_view(&*detail_theme, id))
                .placeholder(placeholder)
                .build()
        })
        .run()
        .expect("failed to run app");
}
