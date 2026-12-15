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
use lumina_ui::layout::{columns, label, section, vstack};
use lumina_ui::theme::{Space, ThemeContext};
use lumina_ui::{SizeClass, adaptive, component, panel, viewport, width_class};

/// Navigation rail — a fixed-width column of destinations.
fn navigation() -> View {
    panel()
        .build(vec![
            vstack([
                section("Navigation").build(),
                label("Overview").build(),
                label("Widgets").build(),
                label("Themes").build(),
            ])
            .gap(Space::Sm)
            .build(),
        ])
        .with_style(|s| s.width(220.0))
}

/// Primary content — flexes to fill the space the fixed panels leave.
fn content(note: &str) -> View {
    // flex(1) fills whatever width the fixed panels leave, including space a
    // capped sibling frees up — its zero basis is what makes the split exact
    // regardless of content.
    panel()
        .build(vec![
            vstack([section("Content").build(), label(note).build()])
                .gap(Space::Sm)
                .build(),
        ])
        .with_style(|s| s.flex(1.0))
}

/// Secondary details — only shown when there is room to spare (Expanded).
fn details() -> View {
    panel()
        .build(vec![
            vstack([
                section("Details").build(),
                label("Modified today").build(),
                label("3 collaborators").build(),
            ])
            .gap(Space::Sm)
            .build(),
        ])
        .with_style(|s| s.width(240.0))
}

fn main() {
    lumina_ui::app("Responsive Demo")
        .size(1000, 640)
        .min_size(360, 400)
        .build(|_cx| {
            // Isolate the per-pixel viewport readout inside a component so the
            // parent build (and `adaptive()` body) only re-runs when a
            // breakpoint is crossed.
            let header = component("viewport-header", || {
                let vp = viewport().get();
                let class_name = match width_class() {
                    SizeClass::Compact => "Compact",
                    SizeClass::Regular => "Regular",
                    SizeClass::Expanded => "Expanded",
                };
                label(format!(
                    "{:.0} × {:.0} logical px — {class_name}",
                    vp.width, vp.height
                ))
                .heading()
                .build()
            });

            let body = adaptive()
                .compact(|| content("Compact: content only. Widen to reveal navigation."))
                .regular(|| {
                    columns([
                        navigation(),
                        content("Regular: navigation rail beside the content."),
                    ])
                    .gap(Space::Md)
                    .build()
                })
                .expanded(|| {
                    columns([
                        navigation(),
                        content("Expanded: navigation, content, and a details aside."),
                        details(),
                    ])
                    .gap(Space::Md)
                    .build()
                })
                .build();

            let background = ThemeContext::current_theme().colors().background;
            vstack([header, body])
                .padding(Space::Lg)
                .build()
                .with_style(move |s| s.background(background))
        })
        .run()
        .expect("failed to run app");
}
