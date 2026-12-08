//! Content Patterns Demo
//!
//! The three quality-floor content patterns — [`empty_state`], the
//! [`skeleton`] loading placeholders, and [`error_state`] — shown as the four
//! states a real content region moves through: loading, loaded, empty, and
//! failed. A segmented control at the top switches between them; each state's
//! own action button also transitions (Reload and Retry move to Loading; a
//! loaded result can be cleared back to Empty).
//!
//! Every pattern fills and centers within the bounded content region below the
//! toolbar — the height-bounded parent they need to center in.
//!
//! ```bash
//! cargo run --example content_patterns_demo
//! ```

use lumina::{Signal, View};
use lumina_ui::theme::{Space, Theme, ThemeContext};
use lumina_ui::{
    ButtonVariant, IconSource, Radius, WidgetIcons, button, empty_state, error_state, hstack,
    label, skeleton_circle, skeleton_line, vstack,
};

/// The state a content region can be in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Loading,
    Loaded,
    Empty,
    Error,
}

const STATES: [(State, &str); 4] = [
    (State::Loading, "Loading"),
    (State::Loaded, "Loaded"),
    (State::Empty, "Empty"),
    (State::Error, "Error"),
];

/// The search icon for the empty state, falling back to a glyph without icons.
fn search_icon() -> IconSource {
    match WidgetIcons::current() {
        Some(icons) => icons.search,
        None => IconSource::glyph('\u{1F50D}'),
    }
}

/// One skeleton result row: an avatar circle beside a title and subtitle line.
fn skeleton_row() -> View {
    hstack([
        skeleton_circle(40.0),
        vstack([
            skeleton_line().width(220.0).build(),
            skeleton_line().width(140.0).build(),
        ])
        .gap(Space::Md)
        .build(),
    ])
    .gap(Space::Lg)
    .build()
}

/// One loaded result row: an avatar dot beside a title and subtitle.
fn result_row(theme: &dyn Theme, title: &str, subtitle: &str) -> View {
    let colors = theme.colors();
    let dot = View::new().with_style(move |s| {
        s.size(40.0, 40.0)
            .corner_radius(Radius::Px(20.0))
            .background(colors.primary.with_alpha(0.18))
    });
    hstack([
        dot,
        vstack([
            label(title).body().build(),
            label(subtitle).caption().build(),
        ])
        .gap(Space::Sm)
        .build(),
    ])
    .gap(Space::Lg)
    .build()
}

/// The content region for a given state, filling the bounded area below.
fn content(theme: &dyn Theme, state: &Signal<State>) -> View {
    match state.get() {
        State::Loading => vstack([skeleton_row(), skeleton_row(), skeleton_row()])
            .gap(Space::Lg)
            .padding(Space::Xl)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0)),
        State::Loaded => {
            let clear = button("Clear")
                .variant(ButtonVariant::Secondary)
                .build()
                .on_click({
                    let state = state.clone();
                    move || state.set(State::Empty)
                });
            vstack([
                result_row(theme, "Design review notes", "Updated 2 hours ago"),
                result_row(theme, "Q3 roadmap draft", "Updated yesterday"),
                result_row(theme, "Onboarding checklist", "Updated last week"),
                clear,
            ])
            .gap(Space::Lg)
            .padding(Space::Xl)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        }
        State::Empty => {
            let state = state.clone();
            empty_state("No results")
                .description("No documents match your search. Try a different term.")
                .icon(search_icon())
                .action("Reload", move || state.set(State::Loading))
                .build()
        }
        State::Error => {
            let state = state.clone();
            error_state("Search failed")
                .description("We couldn't reach the server. Check your connection.")
                .retry("Retry", move || state.set(State::Loading))
                .build()
        }
    }
}

/// The segmented control: one button per state, the active one primary.
fn state_bar(state: &Signal<State>) -> View {
    let current = state.get();
    let buttons = STATES.into_iter().map(|(s, name)| {
        let variant = if s == current {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        let state = state.clone();
        button(name)
            .variant(variant)
            .build()
            .on_click(move || state.set(s))
    });
    hstack(buttons).gap(Space::Md).build()
}

fn main() {
    let state = Signal::new(State::Loading);

    lumina_ui::app("Content Patterns Demo")
        .size(720, 560)
        .min_size(360, 420)
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            let colors = theme.colors();

            let region = View::new()
                .style(
                    lumina::Style::new()
                        .flex_direction(lumina::FlexDirection::Column)
                        .flex_grow(1.0)
                        .min_height(0.0)
                        .width_percent(100.0)
                        .background(colors.surface)
                        .corner_radius(Radius::Lg),
                )
                .child(content(&*theme, &state));

            vstack([state_bar(&state), region])
                .gap(Space::Lg)
                .padding(Space::Xl)
                .build()
                .with_style(move |s| {
                    s.width_percent(100.0)
                        .height_percent(100.0)
                        .background(colors.background)
                })
        })
        .run()
        .expect("failed to run app");
}
