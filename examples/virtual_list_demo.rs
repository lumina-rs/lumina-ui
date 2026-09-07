//! Virtual List Demo
//!
//! One hundred thousand rows of mixed heights in a `virtual_list`. The stats
//! line shows what the widget promises: the full-rebuild count stays flat
//! while you scroll, and the rows-built counter advances only when the
//! window crosses a block boundary.
//!
//! ```bash
//! cargo run --example virtual_list_demo
//! ```
//!
//! Keys: T top, B bottom, G row 50,000, S toggle animated jumps, Q quit.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use lumina::{Key, Shortcut, Signal};
use lumina_ui::theme::ThemeContext;
use lumina_ui::{ListItem, RowExtent, VirtualListState, component, label, virtual_list, vstack};

const ROWS: u64 = 100_000;
const ROW: f32 = 36.0;
const HEADING_ROW: f32 = 72.0;

fn is_heading(id: u64) -> bool {
    id.is_multiple_of(7)
}

fn main() {
    let items: Rc<[ListItem<String>]> = (0..ROWS)
        .map(|i| {
            let text = if is_heading(i) {
                format!("Section {}", i / 7)
            } else {
                format!("Row {i}")
            };
            ListItem::new(i, text)
        })
        .collect();

    let state = VirtualListState::new();
    let animated = Signal::new(true);
    let rebuilds = Rc::new(Cell::new(0_u32));
    let rows_built = Rc::new(Cell::new(0_u64));
    let stats_tick = Signal::new(0_u32);

    let jump = |state: &VirtualListState, animated: &Signal<bool>, index: usize| {
        state.scroll_to_index(index, animated.get_untracked());
    };

    lumina_ui::app("Virtual List Demo")
        .size(520, 640)
        .min_size(360, 400)
        .scroll(false)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(Shortcut::key_only(Key::T), "Top", {
            let (state, animated) = (state.clone(), animated.clone());
            move || jump(&state, &animated, 0)
        })
        .shortcut(Shortcut::key_only(Key::B), "Bottom", {
            let (state, animated) = (state.clone(), animated.clone());
            move || jump(&state, &animated, ROWS as usize - 1)
        })
        .shortcut(Shortcut::key_only(Key::G), "Row 50,000", {
            let (state, animated) = (state.clone(), animated.clone());
            move || jump(&state, &animated, 50_000)
        })
        .shortcut(Shortcut::key_only(Key::S), "Toggle animated jumps", {
            let animated = animated.clone();
            move || animated.update(|a| *a = !*a)
        })
        .on_tick({
            let mut state = state.clone();
            move |dt| state.tick(dt)
        })
        .after_build({
            let rebuilds = rebuilds.clone();
            move |_tree| rebuilds.set(rebuilds.get() + 1)
        })
        // The stats line refreshes on a timer inside its own component, so
        // watching the counters never disturbs what they count.
        .on_interval(Duration::from_millis(250), {
            let stats_tick = stats_tick.clone();
            move || stats_tick.update(|t| *t += 1)
        })
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            let colors = theme.colors();
            let (xs, sm, md) = {
                let sp = theme.spacing();
                (sp.xs, sp.sm, sp.md)
            };

            let header = label(format!(
                "{ROWS} rows, every seventh {HEADING_ROW:.0}px, the rest {ROW:.0}px — \
                 T/B/G jump, S toggles animation"
            ))
            .caption()
            .build();

            let stats = component("stats", {
                let stats_tick = stats_tick.clone();
                let rebuilds = rebuilds.clone();
                let rows_built = rows_built.clone();
                let state = state.clone();
                let animated = animated.clone();
                move || {
                    let _ = stats_tick.get();
                    label(format!(
                        "full rebuilds: {}   rows built: {}   offset: {:.0}px   jumps: {}",
                        rebuilds.get(),
                        rows_built.get(),
                        state.offset(),
                        if animated.get() {
                            "animated"
                        } else {
                            "instant"
                        }
                    ))
                    .caption()
                    .build()
                }
            });

            let list = virtual_list(&state, items.clone(), {
                let colors = colors.clone();
                let rows_built = rows_built.clone();
                move |_, item| {
                    rows_built.set(rows_built.get() + 1);
                    let heading = is_heading(item.id);
                    let text = if heading {
                        label(&item.data).heading().color(colors.text).build()
                    } else {
                        label(&item.data)
                            .body()
                            .color(colors.text_secondary)
                            .build()
                    };
                    text.with_style(move |s| {
                        let s = s.padding_vh(sm, md);
                        if heading {
                            s.background(colors.surface)
                        } else {
                            s
                        }
                    })
                }
            })
            .key("rows")
            .extent(RowExtent::per_item(|item| {
                if is_heading(item.id) {
                    HEADING_ROW
                } else {
                    ROW
                }
            }))
            .build();

            vstack([
                header.with_style(move |s| s.padding(md)),
                stats.with_style(move |s| s.padding_vh(0.0, md)),
                list,
            ])
            .gap(xs)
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
