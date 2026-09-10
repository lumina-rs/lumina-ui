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

use lumina::{Color, Signal, View};
use lumina_ui::theme::{Space, Theme, ThemeContext};
use lumina_ui::{button, label, shared_transition, transition_group, vstack};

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
fn gallery(theme: &dyn Theme, selected: &Signal<Option<usize>>) -> View {
    let sp = theme.spacing();
    let cards = ENTRIES.iter().enumerate().map(|(index, entry)| {
        let selected = selected.clone();
        let accent = entry.accent();
        View::new()
            .transition_id(entry.id)
            .with_style(move |s| {
                s.width(260.0)
                    .background(accent)
                    .corner_radius(14.0)
                    .padding(sp.md)
                    .column()
                    .gap(sp.xs)
            })
            .child(label(entry.title).heading().color(Color::WHITE).build())
            .child(
                label(entry.blurb)
                    .caption()
                    .color(Color::WHITE.with_alpha(0.85))
                    .build(),
            )
            .on_click(move || {
                transition_group(shared_transition().duration(0.45), || {
                    selected.set(Some(index));
                });
            })
    });

    vstack([label("Gallery").title().build()].into_iter().chain(cards))
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
}

/// The detail route: the selected entry's header carries the card's
/// `transition_id`, so the card morphs into it.
fn detail(theme: &dyn Theme, selected: &Signal<Option<usize>>, index: usize) -> View {
    let sp = theme.spacing();
    let entry = &ENTRIES[index];
    let selected = selected.clone();

    let accent = entry.accent();
    let header = View::new()
        .transition_id(entry.id)
        .with_style(move |s| {
            s.width_percent(100.0)
                .height(180.0)
                .background(accent)
                .padding(sp.lg)
                .column()
                .justify(lumina::JustifyContent::End)
        })
        .child(label(entry.title).title().color(Color::WHITE).build());

    let body = vstack([
        label(entry.blurb).build(),
        label(
            "The card you clicked and this header are the same shared element: \
             one geometry morphing between two laid-out endpoints while the \
             contents cross-fade.",
        )
        .caption()
        .build(),
        button("Back").build().on_click(move || {
            let selected = selected.clone();
            transition_group(shared_transition().duration(0.45), move || {
                selected.set(None);
            });
        }),
    ])
    .gap(Space::Md)
    .padding(Space::Lg)
    .build();

    vstack([header, body]).build().with_style(|s| s.gap(0.0))
}

fn main() {
    let selected = Signal::new(None::<usize>);

    lumina_ui::app("Shared Transition Demo")
        .size(560, 640)
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            match selected.get() {
                Some(index) => detail(&*theme, &selected, index),
                None => gallery(&*theme, &selected),
            }
        })
        .run()
        .expect("failed to run app");
}
