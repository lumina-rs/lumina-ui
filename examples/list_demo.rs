//! Lumina UI Virtualized List Demo
//!
//! Demonstrates the virtualized list widget with:
//! - 10,000 items with efficient virtualization (only visible items rendered)
//! - Multi-selection (click, Cmd+click, Shift+click)
//! - Momentum scrolling with spring physics
//! - Keyboard navigation (arrows, Page Up/Down, Home/End)
//! - Dark/light theme support
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the list
//! - **Click**: Select item (clears other selections)
//! - **Cmd/Ctrl+Click**: Toggle item in selection
//! - **Shift+Click**: Range selection from anchor
//! - **Arrow Up/Down**: Move selection
//! - **Page Up/Down**: Move selection by page
//! - **Home/End**: Jump to first/last item
//! - **Cmd+A**: Select all
//! - **Escape**: Clear selection
//! - **D**: Toggle dark mode
//! - **T**: Jump to top
//! - **B**: Jump to bottom
//! - **G**: Jump to item 5000
//! - **S**: Toggle animation (smooth/instant)
//! - **Q**: Quit

use lumina::{Color, ColorScheme, Signal, Style, View};
use lumina_ui::layout::{label, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::{list_view, ListItem, ScrollController, SelectionState};
use winit::keyboard::KeyCode;

const ITEM_COUNT: usize = 10_000;
const ITEM_HEIGHT: f32 = 44.0;
const LIST_HEIGHT: f32 = 400.0;

fn main() {
    let items: Vec<ListItem<String>> = (0..ITEM_COUNT)
        .map(|i| ListItem::new(i as u64, format!("Item {} - Lorem ipsum dolor sit amet", i)))
        .collect();

    let content_height = items.len() as f32 * ITEM_HEIGHT;

    let dark_mode = Signal::new(true);
    let selection = Signal::new(SelectionState::new());
    let scroll = ScrollController::new(LIST_HEIGHT, content_height);
    let animated_scroll = Signal::new(true);

    lumina_ui::app("Lumina UI - Virtualized List Demo")
        .size(600, 700)
        .min_size(400, 400)
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut(KeyCode::KeyD, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .shortcut(KeyCode::KeyS, {
            let animated_scroll = animated_scroll.clone();
            move || {
                animated_scroll.update(|a| *a = !*a);
                let mode = if animated_scroll.get() { "smooth" } else { "instant" };
                println!("Scroll animation: {mode}");
            }
        })
        .shortcut(KeyCode::KeyT, {
            let mut scroll = scroll.clone();
            let animated_scroll = animated_scroll.clone();
            move || {
                if animated_scroll.get() {
                    scroll.scroll_to_item_animated(0, ITEM_HEIGHT);
                } else {
                    scroll.scroll_to_item(0, ITEM_HEIGHT);
                }
            }
        })
        .shortcut(KeyCode::KeyB, {
            let mut scroll = scroll.clone();
            let animated_scroll = animated_scroll.clone();
            move || {
                if animated_scroll.get() {
                    scroll.scroll_to_item_animated(ITEM_COUNT - 1, ITEM_HEIGHT);
                } else {
                    scroll.scroll_to_item(ITEM_COUNT - 1, ITEM_HEIGHT);
                }
            }
        })
        .shortcut(KeyCode::KeyG, {
            let mut scroll = scroll.clone();
            let animated_scroll = animated_scroll.clone();
            move || {
                if animated_scroll.get() {
                    scroll.scroll_to_item_animated(5000, ITEM_HEIGHT);
                } else {
                    scroll.scroll_to_item(5000, ITEM_HEIGHT);
                }
            }
        })
        .on_tick({
            let mut scroll = scroll.clone();
            move |dt| scroll.tick(dt)
        })
        .build({
            let dark_mode = dark_mode.clone();
            let selection = selection.clone();
            let scroll = scroll.clone();
            let animated_scroll = animated_scroll.clone();
            let items = items.clone();

            move |_cx| {
                let dark = dark_mode.get();
                let selection_state = selection.get();
                let scroll_offset = scroll.offset();

                ThemeContext::set_current(if dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });

                let theme: Box<dyn Theme> = if dark {
                    Box::new(ObsidianTheme::new())
                } else {
                    Box::new(FrostedTheme::new())
                };
                let colors = theme.colors();
                let text_primary = colors.text;
                let text_secondary = colors.text_secondary;
                let bg_surface = colors.surface;

                let selected_color = if dark {
                    Color::WHITE
                } else {
                    colors.primary
                };
                let unselected_color = text_primary;
                let list = list_view(&items, move |data, selected| {
                    let text_color = if selected {
                        selected_color
                    } else {
                        unselected_color
                    };
                    label(data).font_size(14.0).color(text_color).build()
                })
                .selection(selection.clone())
                .controller(&scroll)
                .theme(&*theme)
                .item_height(ITEM_HEIGHT)
                .build();

                // Stats
                let visible_start = (scroll_offset / ITEM_HEIGHT).floor() as usize;
                let visible_end = ((scroll_offset + LIST_HEIGHT) / ITEM_HEIGHT).ceil() as usize;
                let visible_count = visible_end.saturating_sub(visible_start).min(ITEM_COUNT);

                let title = label("Virtualized List Demo")
                    .font_size(24.0)
                    .color(text_primary)
                    .build();

                let stats = label(&format!(
                    "Items: {:5} | Selected: {:4} | Visible: {:2} | Scroll: {:6.0}px",
                    ITEM_COUNT,
                    selection_state.selected.len(),
                    visible_count,
                    scroll_offset
                ))
                .font_size(13.0)
                .color(text_secondary)
                .build();

                let animated = animated_scroll.get();
                let instructions = vstack([
                    label("Click: Select | Cmd+Click: Toggle | Shift+Click: Range")
                        .font_size(12.0)
                        .color(text_secondary)
                        .build(),
                    label("Arrows: Navigate | Page Up/Down: Page | Home/End: Jump")
                        .font_size(12.0)
                        .color(text_secondary)
                        .build(),
                    label("D: Dark mode | Cmd+A: Select all | Escape: Clear")
                        .font_size(12.0)
                        .color(text_secondary)
                        .build(),
                    label(&format!(
                        "T: Top | B: Bottom | G: Item 5000 | S: Toggle animation [{}]",
                        if animated { "smooth" } else { "instant" }
                    ))
                    .font_size(12.0)
                    .color(text_secondary)
                    .build(),
                ])
                .gap(2.0)
                .build();

                let list_container = View::new()
                    .style(
                        Style::new()
                            .background(bg_surface)
                            .corner_radius(8.0)
                            .padding(1.0),
                    )
                    .child(list);

                let content = vstack([
                    title,
                    stats,
                    spacer().min(8.0).into(),
                    list_container,
                    spacer().min(8.0).into(),
                    instructions,
                ])
                .gap(8.0)
                .padding(32.0)
                .build();

                View::new()
                    .style(Style::new().width_percent(100.0).background(colors.background))
                    .child(content)
            }
        })
        .run();
}
