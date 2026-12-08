//! Scene for the `scroll_story` example: styles driven by scroll position
//! and evaluated by the engine after layout — a hero that recedes, sections
//! that rise into view, a card row with its own timeline, and a dot
//! navigation that fills with page progress — with no rebuild while the
//! page scrolls.

use lumina::{
    ColorScheme, Gradient, Position, Radius, ScrollSource, ScrollTimeline, Style, StyleOverride,
    TimelineAxis, View, ViewRange,
};

use crate::layout::{label, vstack};
use crate::theme::{Space, ThemeContext};
use crate::widgets::{ScrollController, scroll_view};

/// Key prefix of the page scroller.
const PAGE_KEY_PREFIX: &str = "story";
/// The page viewport's key, as `scroll_view` derives it from the prefix;
/// the dot navigation lives outside the scroller and targets it by key.
const PAGE_VIEWPORT_KEY: &str = "story-scroll-viewport";

/// Width of the card carousel's viewport, in logical pixels.
pub const CAROUSEL_WIDTH: f32 = 432.0;
const CARD_WIDTH: f32 = 180.0;
const CARD_HEIGHT: f32 = 120.0;
const CARD_COUNT: usize = 6;
const HERO_HEIGHT: f32 = 260.0;
const DOT_COUNT: usize = 4;

const SECTIONS: [(&str, &str); 3] = [
    (
        "Rises as you arrive",
        "Each section fades and lifts over the first 70% of its entry. The engine evaluates the \
         timeline after layout, against the offset it is about to paint — no rebuild, no lag.",
    ),
    (
        "Nearest scroller wins",
        "The card row below carries its own timeline. Cards drift and dim as they cross the \
         carousel, not the page: `ScrollSource::Nearest` resolves to the closest scroll ancestor.",
    ),
    (
        "Progress you can read",
        "The dots on the right each own a quarter of the page and fill as it scrolls past — four \
         sub-ranges of one timeline, addressed by the page viewport's key.",
    ),
];

/// Builds the scroll story: `page` drives the vertical scroller, `cards` the
/// horizontal card row. `builds` is shown so a viewer can confirm the count
/// does not move while scrolling.
pub fn scene(page: &ScrollController, cards: &ScrollController, builds: u32) -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let spacing = theme.spacing();

    // The hero recedes over the first quarter of the page: shrinks and fades.
    let hero = View::new()
        .key("hero")
        .style(
            Style::new()
                .width_percent(100.0)
                .height(HERO_HEIGHT)
                .flex_shrink(0.0)
                .corner_radius(Radius::Lg)
                .inline_gradient(
                    Gradient::linear(160.0)
                        .stop(colors.primary, 0.0)
                        .stop(colors.surface_elevated, 1.0)
                        .build(),
                ),
        )
        .scroll_timeline(
            ScrollTimeline::scroll()
                .source(ScrollSource::Root)
                .range(0.0, 0.25),
        )
        .scroll_style(StyleOverride::new().scale(0.85).subtree_opacity(0.0));

    let title = label("Two screens. One motion.")
        .title()
        .color(colors.text)
        .build()
        .key("title")
        .scroll_timeline(
            ScrollTimeline::scroll()
                .source(ScrollSource::Root)
                .range(0.0, 0.15),
        )
        .scroll_style(
            StyleOverride::new()
                .subtree_opacity(0.0)
                .translation(0.0, -24.0),
        );

    let section = |i: usize| {
        let (heading, body) = SECTIONS[i];
        View::new()
            .key(format!("section-{i}"))
            .style(
                Style::new()
                    .column()
                    .gap(Space::Sm)
                    .padding(Space::Lg)
                    .flex_shrink(0.0)
                    .background(colors.surface)
                    .corner_radius(Radius::Lg),
            )
            .children([
                label(heading).heading().color(colors.text).build(),
                label(body).body().color(colors.text_secondary).build(),
            ])
            .scroll_timeline(ScrollTimeline::view(ViewRange::Entry).range(0.0, 0.7))
            .scroll_keyframes([
                (
                    0.0,
                    StyleOverride::new()
                        .subtree_opacity(0.0)
                        .translation(0.0, 32.0),
                ),
                (1.0, StyleOverride::new()),
            ])
    };
    let [arrive, nearest, progress] = std::array::from_fn(section);

    let card_views: Vec<View> = (0..CARD_COUNT)
        .map(|i| {
            View::new()
                .key(format!("card-{i}"))
                .style(
                    Style::new()
                        .width(CARD_WIDTH)
                        .height(CARD_HEIGHT)
                        .flex_shrink(0.0)
                        .padding(Space::Md)
                        .background(colors.surface_elevated)
                        .corner_radius(Radius::Md),
                )
                .child(
                    label(format!("Card {}", i + 1))
                        .body()
                        .color(colors.text)
                        .build(),
                )
                .scroll_timeline(
                    ScrollTimeline::view(ViewRange::Cover).axis(TimelineAxis::Horizontal),
                )
                .scroll_keyframes([
                    (
                        0.0,
                        StyleOverride::new()
                            .translation(-28.0, 0.0)
                            .subtree_opacity(0.5),
                    ),
                    (0.5, StyleOverride::new()),
                    (
                        1.0,
                        StyleOverride::new()
                            .translation(28.0, 0.0)
                            .subtree_opacity(0.5),
                    ),
                ])
        })
        .collect();
    let card_row = View::new()
        .style(
            Style::new()
                .row()
                .gap(Space::Md)
                .padding(Space::Lg)
                .flex_shrink(0.0),
        )
        .children(card_views);
    let carousel = View::new()
        .style(
            Style::new()
                .width(CAROUSEL_WIDTH)
                .height(CARD_HEIGHT + 2.0 * spacing.lg)
                .flex_shrink(0.0)
                .corner_radius(Radius::Lg)
                .background(colors.surface),
        )
        .child(
            scroll_view(card_row)
                .controller(cards)
                .key_prefix("cards")
                .theme(&*theme)
                .show_scrollbar(false)
                .build(),
        );

    // Room below the last section so it can enter fully.
    let tail = View::new().style(Style::new().height(HERO_HEIGHT).flex_shrink(0.0));

    let content = vstack([hero, title, arrive, nearest, carousel, progress, tail])
        .gap(Space::Xxl)
        .padding(Space::Lg)
        .build();

    // The dot navigation is the page's progress indicator. Scrollbars are off
    // because their fade runs through a signal and would rebuild the tree
    // while scrolling, hiding the zero-rebuild story in the build counter.
    let page = scroll_view(content)
        .controller(page)
        .key_prefix(PAGE_KEY_PREFIX)
        .theme(&*theme)
        .show_scrollbar(false)
        .fill()
        .build();

    // Each dot owns a quarter of the page: a sub-range of one timeline.
    let dots: Vec<View> = (0..DOT_COUNT)
        .map(|i| {
            let start = i as f32 / DOT_COUNT as f32;
            View::new()
                .key(format!("dot-{i}"))
                .style(
                    Style::new()
                        .width(10.0)
                        .height(10.0)
                        .corner_radius(Radius::Px(5.0))
                        .background(colors.border),
                )
                .scroll_timeline(
                    ScrollTimeline::scroll()
                        .source(ScrollSource::Key(PAGE_VIEWPORT_KEY.into()))
                        .range(start, start + 1.0 / DOT_COUNT as f32),
                )
                .scroll_style(StyleOverride::new().background(colors.primary).scale(1.4))
        })
        .collect();
    // Chrome sits above the page: absolute siblings share the page's depth
    // unless lifted, and the page's cached content would paint over them.
    let dot_nav = vstack(dots).gap(Space::Sm).build().with_style(|s| {
        s.position(Position::Absolute)
            .right(spacing.lg)
            .top(spacing.xxl)
            .z_index(1.0)
    });

    let stats = label(format!("Builds: {builds}"))
        .caption()
        .color(colors.text_tertiary)
        .build()
        .with_style(|s| {
            s.position(Position::Absolute)
                .left(spacing.lg)
                .top(spacing.sm)
                .z_index(1.0)
        });

    let hint = label("Wheel: scroll page  ·  Shift+wheel / trackpad: scroll cards  ·  Q: quit")
        .caption()
        .color(colors.text_tertiary)
        .build()
        .with_style(|s| {
            s.position(Position::Absolute)
                .left(spacing.lg)
                .bottom(spacing.sm)
                .z_index(1.0)
        });

    View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .position(Position::Relative)
                .background(colors.background),
        )
        .children([page, dot_nav, stats, hint])
}
