//! Responsive Demo
//!
//! Demonstrates the ambient viewport signal: the header shows the live
//! window size, and the layout restructures around 800 logical pixels —
//! a navigation sidebar sits beside the content on wide windows and
//! disappears on narrow ones. Resize the window to watch builds react.
//!
//! ```bash
//! cargo run --example responsive_demo
//! ```

use lumina::{FlexDirection, Style, View};
use lumina_ui::layout::{hstack, label, section, vstack};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::{panel, viewport};

/// Wraps a panel in a column flex container so it stretches to the
/// width the parent row assigns (cross-axis stretch is the default).
fn cell(style: Style, inner: View) -> View {
    View::new()
        .style(style.flex_direction(FlexDirection::Column))
        .children(vec![inner])
}

fn sidebar(theme: &dyn Theme) -> View {
    let gap = theme.spacing().sm;
    cell(
        Style::new().width(220.0),
        panel().theme(theme).build(vec![
            vstack([
                section("Navigation").build(),
                label("Overview").build(),
                label("Widgets").build(),
                label("Themes").build(),
            ])
            .gap(gap)
            .build(),
        ]),
    )
}

fn content(theme: &dyn Theme, wide: bool) -> View {
    let gap = theme.spacing().sm;
    let body = if wide {
        "Wide layout: the sidebar sits beside this content."
    } else {
        "Narrow layout: the sidebar is hidden. Widen the window past \
         800 logical pixels to bring it back."
    };
    // width(0) is the flex basis: the cell's width comes entirely from
    // grow, so it fills whatever the sidebar leaves (taffy does not
    // redistribute free space reliably with an auto basis).
    cell(
        Style::new().width(0.0).flex_grow(1.0),
        panel().theme(theme).build(vec![
            vstack([section("Content").build(), label(body).wrap(None).build()])
                .gap(gap)
                .build(),
        ]),
    )
}

fn main() {
    lumina_ui::app("Responsive Demo")
        .size(1000, 640)
        .min_size(360, 400)
        .build(|_cx| {
            let theme = ThemeContext::current_theme();
            let spacing = theme.spacing();

            // Reactive: reading the signal makes the build re-run on resize.
            let vp = viewport().get();
            let wide = vp.width > 800.0;

            let header = label(format!("{:.0} × {:.0} logical px", vp.width, vp.height))
                .heading()
                .build();

            let body = if wide {
                hstack([sidebar(&*theme), content(&*theme, true)])
                    .gap(spacing.md)
                    .build()
            } else {
                hstack([content(&*theme, false)]).build()
            };

            let background = theme.colors().background;
            vstack([header, body])
                .gap(spacing.md)
                .padding(spacing.lg)
                .build()
                .with_style(move |s| {
                    s.background(background)
                        .width_percent(100.0)
                        .height_percent(100.0)
                })
        })
        .run();
}
