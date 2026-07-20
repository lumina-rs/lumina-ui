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

use lumina::View;
use lumina_ui::layout::{hstack, label, section, vstack};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::{panel, viewport};

fn sidebar(theme: &dyn Theme) -> View {
    let gap = theme.spacing().sm;
    panel()
        .theme(theme)
        .build(vec![
            vstack([
                section("Navigation").build(),
                label("Overview").build(),
                label("Widgets").build(),
                label("Themes").build(),
            ])
            .gap(gap)
            .build(),
        ])
        .with_style(|s| s.width(220.0))
}

fn content(theme: &dyn Theme, wide: bool) -> View {
    let gap = theme.spacing().sm;
    let body = if wide {
        "Wide layout: the sidebar sits beside this content."
    } else {
        "Narrow layout: the sidebar is hidden. Widen the window past \
         800 logical pixels to bring it back."
    };
    // flex(1) fills whatever width the sidebar leaves, including space a
    // capped sibling frees up — its zero basis is what makes the split
    // exact regardless of content.
    panel()
        .theme(theme)
        .build(vec![
            vstack([section("Content").build(), label(body).wrap(None).build()])
                .gap(gap)
                .build(),
        ])
        .with_style(|s| s.flex(1.0))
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
                .with_style(move |s| s.background(background))
        })
        .run();
}
