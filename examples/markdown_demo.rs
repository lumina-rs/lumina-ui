//! Interactive Markdown renderer showcase.
//!
//! Demonstrates headings mapped to `TypeRamp`/`TextTier`, `RichText` inline
//! formatting with clickable `on_link` callbacks, ordered/unordered/nested and
//! interactive task lists, blockquotes and GFM alert callouts, fenced code
//! blocks with copy buttons, horizontal rules, and GFM tables.
//!
//! ```bash
//! cargo run --features markdown --example markdown_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{AlignItems, ColorScheme, JustifyContent, Signal, Space, Style, View};
use lumina_ui::layout::{divider, hstack, label, spacer, vstack};
use lumina_ui::theme::ThemeContext;
use lumina_ui::toggle_color_scheme;
use lumina_ui::widgets::{ButtonVariant, ScrollController, button, markdown, panel, scroll_view};

const SAMPLE_DOC: &str = r##"# Lumina Markdown Renderer

Pure-Rust CommonMark and GFM rendering built on **`pulldown-cmark`**, composed directly into `lumina::View` trees and styled through `MarkdownTheme`.

## Inline Formatting & Links

Paragraphs support **bold**, *italic*, ***bold italic***, ~~strikethrough~~, `inline_code()`, and clickable links like [lumina-rs.org](https://lumina-rs.org) or [**API Docs**](https://docs.rs/lumina-ui) rendered in a single wrapped `RichText` run.

### Lists & Task Checklists

- Unordered items wrap cleanly across multiple lines while keeping their marker aligned to the first line
  - Nested lists indent automatically via `MarkdownTheme::list_indent`
    - Deeper levels step bullet glyphs cleanly
- Ordered lists preserve start numbers and align with tabular figures:
  1. Parse events with `pulldown-cmark`
  2. Resolve tokens from `Theme::markdown()`
  3. Render into native `lumina::View` nodes

#### Interactive GFM Tasks

- [x] Headings mapped to `TypeRamp` / `TextTier`
- [x] `RichText` inline spans + `on_link` hit-testing
- [ ] Click a checkbox to toggle its task state

> Classic blockquotes inherit secondary text ink and draw an inline-start accent bar that automatically flips in RTL layouts.

> [!TIP]
> GFM alert callouts (`> [!NOTE]`, `> [!TIP]`, `> [!WARNING]`, `> [!CAUTION]`) pick up semantic theme colors automatically.

---

## Fenced Code Blocks

```rust
use lumina_ui::prelude::*;

let doc = markdown("# Hello **Lumina**\n\nVisit [lumina-rs.org](https://lumina-rs.org).")
    .on_link(|url| println!("Opened {url}"))
    .build();
```

## GFM Tables

| Feature | Alignment | Status |
| :--- | :---: | ---: |
| Headings & Paragraphs | Left / Center / Right | **Ready** |
| Inline `RichText` Links | Multi-line hit-test | [Docs](https://lumina-rs.org) |
| Fenced Code Copy | Clipboard + callback | `100%` |

##### Level 5 Heading
###### Level 6 Heading
"##;

fn toggle_task_in_markdown(src: &str, target_index: usize, new_checked: bool) -> String {
    let mut task_idx = 0usize;
    let mut out = String::with_capacity(src.len());
    for line in src.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let is_task = trimmed.starts_with("- [ ] ")
            || trimmed.starts_with("- [x] ")
            || trimmed.starts_with("- [X] ");
        if is_task {
            if task_idx == target_index {
                let replacement = if new_checked { "- [x] " } else { "- [ ] " };
                let leading_ws = line.len() - trimmed.len();
                out.push_str(&line[..leading_ws]);
                out.push_str(replacement);
                out.push_str(&trimmed[6..]);
            } else {
                out.push_str(line);
            }
            task_idx += 1;
        } else {
            out.push_str(line);
        }
    }
    out
}

fn main() {
    let source = Signal::new(SAMPLE_DOC.to_string());
    let status = Signal::new("Click any link, copy button, or task checkbox.".to_string());
    let dark_mode = Signal::new(lumina_ui::preferences().color_scheme == ColorScheme::Dark);
    let scroll_ctrl = ScrollController::new(640.0, 1200.0).key_prefix("md-demo-scroll");

    lumina_ui::app("Lumina Markdown Demo")
        .size(880, 740)
        .min_size(420, 420)
        .build(move |_cx| {
            let is_dark = dark_mode.get();
            let current_source = source.get();
            let current_status = status.get();
            let colors = ThemeContext::current_theme().colors().clone();

            let theme_btn = button(if is_dark { "Light Theme" } else { "Dark Theme" })
                .variant(ButtonVariant::Secondary)
                .on_click({
                    let dark_mode = dark_mode.clone();
                    move || {
                        let next = !dark_mode.get_untracked();
                        dark_mode.set(next);
                        toggle_color_scheme();
                    }
                })
                .build();

            let top_bar = hstack([
                label("Markdown Demo").heading().build(),
                spacer().into(),
                label(current_status).caption().truncate().build(),
                theme_btn,
            ])
            .gap(Space::Md)
            .build()
            .with_style(|s| {
                s.width_percent(100.0)
                    .flex_shrink(0.0)
                    .align(AlignItems::Center)
                    .padding_edges(Space::Md, Space::Lg, Space::Md, Space::Lg)
                    .background(colors.surface)
            });

            let md_view = markdown(current_source)
                .key("showcase-md")
                .selectable(true)
                .on_link({
                    let status = status.clone();
                    move |url| status.set(format!("Link clicked: {url}"))
                })
                .on_selection_change({
                    let status = status.clone();
                    move |sel| {
                        if let Some(text) = sel {
                            let chars = text.chars().count();
                            status.set(format!("Selected {chars} chars — Cmd/Ctrl+C to copy"));
                        }
                    }
                })
                .on_copy({
                    let status = status.clone();
                    move |code| {
                        let lines = code.lines().count();
                        status.set(format!("Copied {lines} lines of code to clipboard"));
                    }
                })
                .on_task_toggle({
                    let source = source.clone();
                    let status = status.clone();
                    move |idx, checked| {
                        let updated =
                            toggle_task_in_markdown(&source.get_untracked(), idx, checked);
                        source.set(updated);
                        status.set(format!(
                            "Task #{idx} {}",
                            if checked { "completed" } else { "reopened" }
                        ));
                    }
                })
                .build();

            let card = panel()
                .padding(Space::Xl)
                .build(vec![md_view])
                .with_style(|s| s.width_percent(100.0).max_width(760.0));

            let centered = View::new()
                .style(
                    Style::new()
                        .row()
                        .width_percent(100.0)
                        .justify(JustifyContent::Center)
                        .padding(Space::Xl),
                )
                .child(card);

            let scroller = scroll_view(centered)
                .controller(&scroll_ctrl)
                .fill()
                .build();

            vstack([top_bar, divider().build(), scroller])
                .gap(Space::None)
                .build()
                .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        })
        .run()
        .expect("failed to run markdown demo");
}
