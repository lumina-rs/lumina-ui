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
use lumina_ui::theme::{Space, Theme, ThemeContext};
use lumina_ui::{
    ButtonVariant, Radius, SizeClass, button, hstack, label, list_detail, panel, section, vstack,
    width_class,
};

/// The detail pane for one item.
fn detail_view(theme: &dyn Theme, id: u64, selection: &Signal<Option<u64>>) -> View {
    let mut children = Vec::new();
    if width_class() == SizeClass::Compact {
        let sel = selection.clone();
        children.push(
            button("\u{2190} Back")
                .variant(ButtonVariant::Ghost)
                .build()
                .on_click(move || sel.set(None)),
        );
    }
    children.push(section(format!("Message {id}")).build());
    children.push(
        label(format!(
            "Body of message {id}. On a narrow window this drilled in — \
             click Back, press Escape, or use the platform back gesture to return to the list."
        ))
        .build(),
    );

    panel()
        .theme(theme)
        .build(vec![vstack(children).gap(Space::Md).build()])
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

/// A simple clickable list pane bound to `selection` — each row sets the
/// selection on click, which is all ListDetail needs to drive the drill-down.
fn message_list(theme: &dyn Theme, selection: &Signal<Option<u64>>) -> View {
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
                    .padding(Space::Md)
                    .background(bg)
                    .corner_radius(Radius::Px(6.0))
            })
            .on_click(move || selection.set(Some(id)))
    });
    vstack(rows)
        .gap(Space::Sm)
        .padding(Space::Md)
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
            let colors = theme.colors();
            let list = message_list(&*theme, &selection);

            let class_label = match width_class() {
                SizeClass::Compact => "Compact (<600 px · drill-down)",
                SizeClass::Regular => "Regular (600–1024 px · split)",
                SizeClass::Expanded => "Expanded (>1024 px · split)",
            };
            let hint_bar = hstack([label(format!(
                "{class_label} · Resize across 600 px / 1024 px breakpoints"
            ))
            .caption()
            .build()])
            .padding(Space::Sm)
            .build()
            .with_style(|s| s.width_percent(100.0).flex_shrink(0.0));

            let detail_theme = theme.clone();
            let detail_sel = selection.clone();
            let placeholder = label("Select a message")
                .caption()
                .build()
                .with_style(|s| s.padding(Space::Px(24.0)));

            let content = list_detail(&selection, list, move |id| {
                detail_view(&*detail_theme, id, &detail_sel)
            })
            .placeholder(placeholder)
            .build()
            .with_style(|s| s.flex_grow(1.0).min_height(0.0).width_percent(100.0));

            vstack([hint_bar, content])
                .gap(Space::Px(0.0))
                .build()
                .with_style(move |s| s.fill().background(colors.background))
        })
        .run()
        .expect("failed to run app");
}
