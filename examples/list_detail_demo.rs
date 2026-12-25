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

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{AlignItems, Effect, Key, Modifier, Shortcut, Signal, View};
use lumina_ui::WidgetIcons;
use lumina_ui::layout::spacer;
use lumina_ui::theme::Space;
use lumina_ui::widgets::SelectionState;
use lumina_ui::{
    ButtonVariant, ListItem, ListState, SizeClass, button, hstack, label, list_detail, list_view,
    panel, section, vstack, width_class,
};

/// The detail pane for one item.
fn detail_view(
    id: u64,
    selection: &Signal<Option<u64>>,
    list_sel: &Signal<SelectionState>,
) -> View {
    let mut children = Vec::new();
    if width_class() == SizeClass::Compact {
        let sel = selection.clone();
        let list_sel = list_sel.clone();
        children.push(
            button("Back")
                .variant(ButtonVariant::Ghost)
                .icon(WidgetIcons::pick_or(|i| i.arrow_left, '<'))
                .build()
                .on_click(move || {
                    sel.set(None);
                    list_sel.set(SelectionState::default());
                }),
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
        .build(vec![vstack(children).gap(Space::Md).build()])
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

fn main() {
    let list_sel = Signal::new(SelectionState::default());
    let list_state = ListState::with_selection(&list_sel);
    let selection = Signal::new(None::<u64>);

    let _sync_to_detail = Effect::new({
        let list_sel = list_sel.clone();
        let selection = selection.clone();
        move || {
            let first = list_sel.get().selected.iter().copied().next();
            if selection.get_untracked() != first {
                selection.set(first);
            }
        }
    });
    let _sync_from_detail = Effect::new({
        let list_sel = list_sel.clone();
        let selection = selection.clone();
        move || {
            if selection.get().is_none() && !list_sel.get_untracked().selected.is_empty() {
                list_sel.set(SelectionState::default());
            }
        }
    });

    lumina_ui::app("List Detail Demo")
        .size(480, 760) // start Compact to exercise the drill-down
        .min_size(360, 400)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build(move |_cx| {
            let dark = lumina_ui::preferences().color_scheme.is_dark();
            let items: Vec<ListItem<String>> = (0..12u64)
                .map(|id| ListItem::new(id, format!("Message {id}")))
                .collect();
            let list = list_view(&list_state, items, move |title: &String, _selected| {
                label(title.clone()).build()
            })
            .on_activate({
                let selection = selection.clone();
                move |id| selection.set(Some(id))
            })
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0));

            let class_label = match width_class() {
                SizeClass::Compact => "Compact (<600 px · drill-down)",
                SizeClass::Regular => "Regular (600–1024 px · split)",
                SizeClass::Expanded => "Expanded (>1024 px · split)",
            };
            let theme_hint = Shortcut::new(Modifier::Primary, Key::D).display();
            let hint_bar = hstack([
                label(format!("{class_label} · {theme_hint}: Theme"))
                    .caption()
                    .build(),
                spacer().build(),
                button(if dark { "Light" } else { "Dark" })
                    .variant(ButtonVariant::Secondary)
                    .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
                    .build()
                    .on_click(lumina_ui::toggle_color_scheme),
            ])
            .gap(Space::Sm)
            .align(AlignItems::Center)
            .padding(Space::Md)
            .build()
            .with_style(|s| s.width_percent(100.0).flex_shrink(0.0));

            let detail_sel = selection.clone();
            let list_sel_for_detail = list_sel.clone();
            let placeholder = label("Select a message")
                .caption()
                .build()
                .with_style(|s| s.padding(Space::Xl));

            let content = list_detail(&selection, list, move |id| {
                detail_view(id, &detail_sel, &list_sel_for_detail)
            })
            .placeholder(placeholder)
            .build()
            .with_style(|s| s.flex(1.0).min_height(0.0).width_percent(100.0));

            vstack([hint_bar, content]).gap(Space::None).build()
        })
        .run()
        .expect("failed to run app");
}
