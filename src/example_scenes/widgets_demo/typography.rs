//! Typography section: the theme's type ramp, tier by tier.

use lumina::{RichText, View};

use super::WidgetsDemoState;
use super::chrome::{colors, note, specimen, specimens};
use crate::layout::{hstack, label, vstack};
use crate::theme::{Space, TextTier, ThemeContext};
use crate::widgets::rich_label;

pub(super) fn typography(_state: &WidgetsDemoState) -> View {
    specimens([ramp_specimen(), presets_specimen(), selectable_specimen()])
}

/// Every tier in the ambient theme's ramp, largest first, with the resolved
/// size, weight, and leading beside a line of sample text.
fn ramp_specimen() -> View {
    let colors = colors();
    let theme = ThemeContext::current_theme();

    let rows = TextTier::ALL.into_iter().map(|tier| {
        let style = theme.text_style(tier);
        let ratio = theme.type_scale().ramp[tier].line_height;
        let spec = format!(
            "{} · {}px / {} / {:.2}",
            tier.name(),
            style.size,
            style.weight.to_value(),
            ratio
        );
        hstack([
            label(spec)
                .caption()
                .color(colors.text_tertiary)
                .build()
                .with_style(|s| s.width(200.0).flex_shrink(0.0)),
            label("The quick brown fox jumps over the lazy dog")
                .tier(tier)
                .truncate()
                .build()
                .with_style(|s| s.flex_grow(1.0)),
        ])
        .build()
    });

    specimen(
        "Type ramp",
        "Ten role tiers, each a unit of size, weight, leading, and tracking. \
         Widgets and Label presets ask for a tier; the theme decides what it \
         looks like.",
        vstack(rows).gap(Space::Sm).build(),
    )
}

/// The Label presets as they read in running copy.
fn presets_specimen() -> View {
    let copy = vstack([
        label("Quarterly review").title().build(),
        label("Revenue by region").heading().build(),
        label("North America").subheading().build(),
        label(
            "Bookings grew in every region this quarter. Enterprise renewals \
             carried the total, while self-serve held flat against a seasonal \
             dip.",
        )
        .body()
        .build(),
        label("Figures are unaudited and exclude deferred revenue.")
            .caption()
            .build(),
    ])
    .gap(Space::Sm)
    .build();

    specimen(
        "Presets in copy",
        "title, heading, subheading, body, and caption are the tiers a page is \
         written in. A bare label is body text.",
        vstack([
            copy,
            note("Density steps heading through caption by a pixel; display, title, subtitle, and footnote hold."),
        ])
        .gap(Space::Lg)
        .build(),
    )
}

/// Selectable & copyable static text (`Label` and `RichLabel`).
fn selectable_specimen() -> View {
    let c = colors();
    let content = vstack([
        label(format!(
            "Drag across this paragraph, double-click a word, or triple-click \
             to select the entire line — then press {} to copy.",
            lumina::Shortcut::copy().display(),
        ))
        .selectable(true)
        .build(),
        rich_label(
            RichText::new()
                .text("Build digest: ")
                .bold("sha256:9f86d081884c7d65")
                .text(" · status ")
                .colored("verified", c.success),
        )
        .selectable(true)
        .build(),
    ])
    .gap(Space::Sm)
    .build();

    specimen(
        "Selectable static text",
        "Opt-in .selectable(true) on Label, RichLabel, and Markdown with zero \
         state plumbing. Keeps Role::StaticText so mobile taps never summon a keyboard.",
        content,
    )
}
