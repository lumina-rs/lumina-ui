//! Shared Element Transition Demo
//!
//! A gallery of cards; clicking one morphs it into the header of a detail
//! view — the classic hero animation. The card and the header carry the same
//! `transition_id`, and the state change that swaps the routes is wrapped in
//! `transition_group`, so the engine interpolates position, size, corner
//! radius, and background while the contents cross-fade. The Back button
//! runs the same morph in reverse.
//!
//! ```bash
//! cargo run --example shared_transition_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use lumina::{AlignItems, Color, Key, Modifier, Shortcut, Signal, View};
use lumina_ui::WidgetIcons;
use lumina_ui::layout::{hstack, spacer};
use lumina_ui::theme::Space;
use lumina_ui::widgets::{ButtonVariant, interactive_surface};
use lumina_ui::{Radius, button, label, page, shared_transition, transition_group, vstack};

/// One gallery entry: a stable hero id plus the card's face.
struct Entry {
    id: &'static str,
    title: &'static str,
    blurb: &'static str,
    accent: [f32; 3],
}

impl Entry {
    fn accent(&self) -> Color {
        Color::srgb(self.accent[0], self.accent[1], self.accent[2])
    }
}

const ENTRIES: [Entry; 3] = [
    Entry {
        id: "hero-aurora",
        title: "Aurora",
        blurb: "Charged particles over polar skies",
        accent: [0.16, 0.42, 0.60],
    },
    Entry {
        id: "hero-ember",
        title: "Ember",
        blurb: "The slow glow of a settling fire",
        accent: [0.72, 0.30, 0.18],
    },
    Entry {
        id: "hero-moss",
        title: "Moss",
        blurb: "Old stone, patient green",
        accent: [0.24, 0.48, 0.28],
    },
];

/// The gallery route: one tagged card per entry.
fn gallery(selected: &Signal<Option<usize>>) -> View {
    let dark = lumina_ui::preferences().color_scheme.is_dark();
    let theme_hint = Shortcut::new(Modifier::Primary, Key::D).display();
    let header = hstack([
        vstack([
            label("Gallery").title().build(),
            label(format!("Select a card to inspect · {theme_hint}: Theme"))
                .caption()
                .build(),
        ])
        .gap(Space::Xs)
        .build(),
        spacer().build(),
        button(if dark { "Light" } else { "Dark" })
            .variant(ButtonVariant::Secondary)
            .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
            .build()
            .on_click(lumina_ui::toggle_color_scheme),
    ])
    .align(AlignItems::Center)
    .build();

    let cards = ENTRIES.iter().enumerate().map(|(index, entry)| {
        let selected = selected.clone();
        let accent = entry.accent();
        let card_content = vstack([
            label(entry.title).heading().color(Color::WHITE).build(),
            label(entry.blurb)
                .caption()
                .color(Color::WHITE.with_alpha(0.85))
                .build(),
        ])
        .gap(Space::Xs)
        .build();

        interactive_surface(card_content)
            .label(entry.title)
            .padding(Space::Md)
            .corner_radius(Radius::Lg)
            .background(accent)
            .on_click(move || {
                transition_group(
                    shared_transition().duration(Duration::from_millis(150)),
                    || {
                        selected.set(Some(index));
                    },
                );
            })
            .build()
            .transition_id(entry.id)
            .with_style(|s| s.width_percent(100.0).max_width(340.0))
    });

    let body = vstack([header].into_iter().chain(cards))
        .gap(Space::Md)
        .build();
    page(body).max_width(520.0).build()
}

/// The detail route: the selected entry's header carries the card's
/// `transition_id`, so the card morphs into it.
fn detail(selected: &Signal<Option<usize>>, index: usize) -> View {
    let entry = &ENTRIES[index];
    let selected = selected.clone();

    let accent = entry.accent();
    let header = View::new()
        .transition_id(entry.id)
        .with_style(move |s| {
            s.width_percent(100.0)
                .height(180.0)
                .background(accent)
                .corner_radius(Radius::Lg)
                .padding(Space::Lg)
                .column()
                .justify(lumina::JustifyContent::End)
        })
        .child(label(entry.title).title().color(Color::WHITE).build());

    let body = vstack([
        label(entry.blurb).build(),
        label(
            "The card you clicked and this header are the same shared element: \
             one geometry morphing between two laid-out endpoints while the \
             contents cross-fade. Press Esc or Back to return.",
        )
        .caption()
        .build(),
        button("Back")
            .variant(ButtonVariant::Secondary)
            .icon(WidgetIcons::pick_or(|i| i.arrow_left, '<'))
            .build()
            .on_click(move || {
                let selected = selected.clone();
                transition_group(
                    shared_transition().duration(Duration::from_millis(150)),
                    move || {
                        selected.set(None);
                    },
                );
            }),
    ])
    .gap(Space::Md)
    .build();

    page(vstack([header, body]).gap(Space::Lg).build())
        .max_width(520.0)
        .build()
}

fn main() {
    let selected = Signal::new(None::<usize>);

    lumina_ui::app("Shared Transition Demo")
        .size(520, 540)
        .min_size(360, 400)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .shortcut(Shortcut::key_only(Key::Escape), "Back", {
            let selected = selected.clone();
            move || {
                if selected.get_untracked().is_some() {
                    transition_group(
                        shared_transition().duration(Duration::from_millis(150)),
                        || {
                            selected.set(None);
                        },
                    );
                } else {
                    lumina_ui::request_close();
                }
            }
        })
        .build(move |_cx| match selected.get() {
            Some(index) => detail(&selected, index),
            None => gallery(&selected),
        })
        .run()
        .expect("failed to run app");
}
