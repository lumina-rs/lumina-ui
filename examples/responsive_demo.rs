//! Responsive Demo
//!
//! Progressive disclosure driven by size classes. The same content is
//! restructured across three breakpoints with [`adaptive`]:
//!
//! - **Compact** (< 600 px): content only.
//! - **Regular** (600–1024 px): navigation rail beside the content.
//! - **Expanded** (≥ 1024 px): navigation, content, and a details aside.
//!
//! The header names the live viewport size and its size class. Resize the
//! window — the layout re-runs only when a breakpoint is crossed, not on
//! every pixel.
//!
//! ```bash
//! cargo run --example responsive_demo
//! ```

use lumina::View;
use lumina_ui::layout::{hstack, label, section, vstack};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::{SizeClass, adaptive, panel, viewport, width_class};

/// Navigation rail — a fixed-width column of destinations.
fn navigation(theme: &dyn Theme) -> View {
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

/// Primary content — flexes to fill the space the fixed panels leave.
fn content(theme: &dyn Theme, note: &str) -> View {
    let gap = theme.spacing().sm;
    // flex(1) fills whatever width the fixed panels leave, including space a
    // capped sibling frees up — its zero basis is what makes the split exact
    // regardless of content.
    panel()
        .theme(theme)
        .build(vec![
            vstack([section("Content").build(), label(note).wrap(None).build()])
                .gap(gap)
                .build(),
        ])
        .with_style(|s| s.flex(1.0))
}

/// Secondary details — only shown when there is room to spare (Expanded).
fn details(theme: &dyn Theme) -> View {
    let gap = theme.spacing().sm;
    panel()
        .theme(theme)
        .build(vec![
            vstack([
                section("Details").build(),
                label("Modified today").build(),
                label("3 collaborators").build(),
            ])
            .gap(gap)
            .build(),
        ])
        .with_style(|s| s.width(240.0))
}

fn main() {
    lumina_ui::app("Responsive Demo")
        .size(1000, 640)
        .min_size(360, 400)
        .build(|_cx| {
            let theme = ThemeContext::current_theme();
            let spacing = theme.spacing();

            // Reading the viewport and the size class both subscribe this
            // build: the header updates every resize, the body only when a
            // breakpoint is crossed. The glitch-free core keeps them
            // consistent and coalesces to one rebuild.
            let vp = viewport().get();
            let class_name = match width_class() {
                SizeClass::Compact => "Compact",
                SizeClass::Regular => "Regular",
                SizeClass::Expanded => "Expanded",
            };
            let header = label(format!(
                "{:.0} × {:.0} logical px — {class_name}",
                vp.width, vp.height
            ))
            .heading()
            .build();

            // Each arm captures its own theme clone — only the winning arm
            // runs, so the other clones are never made. The helpers already
            // return `View`, so no `.into()` is needed.
            let md = spacing.md;
            let body = adaptive()
                .compact({
                    let theme = theme.clone();
                    move || {
                        content(
                            &*theme,
                            "Compact: content only. Widen to reveal navigation.",
                        )
                    }
                })
                .regular({
                    let theme = theme.clone();
                    move || {
                        hstack([
                            navigation(&*theme),
                            content(&*theme, "Regular: navigation rail beside the content."),
                        ])
                        .gap(md)
                        .build()
                    }
                })
                .expanded({
                    let theme = theme.clone();
                    move || {
                        hstack([
                            navigation(&*theme),
                            content(
                                &*theme,
                                "Expanded: navigation, content, and a details aside.",
                            ),
                            details(&*theme),
                        ])
                        .gap(md)
                        .build()
                    }
                })
                .build();

            let background = theme.colors().background;
            vstack([header, body])
                .gap(spacing.md)
                .padding(spacing.lg)
                .build()
                .with_style(move |s| s.background(background))
        })
        .run()
        .expect("failed to run app");
}
