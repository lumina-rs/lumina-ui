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
//! - **⌘D**: Toggle dark mode
//! - **T**: Jump to top
//! - **B**: Jump to bottom
//! - **G**: Jump to item 5000
//! - **S**: Toggle animation (smooth/instant)
//! - **Q**: Quit

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::{ListItem, ScrollController, SelectionState};

const ITEM_COUNT: usize = 10_000;
const ITEM_HEIGHT: f32 = 44.0;
const LIST_HEIGHT: f32 = 400.0;

fn main() {
    let subjects = [
        "Meeting notes - Q1 planning session",
        "Invoice #4521 - Acme Corp",
        "Build failed - CI pipeline #8842",
        "Reservation confirmed - Flight SFO\u{2192}JFK",
        "Weekly digest - Engineering updates",
        "PR review requested - Auth refactor",
        "Subscription renewal - Cloud Pro plan",
        "Incident report - API latency spike",
        "Design feedback - Dashboard mockups v3",
        "Onboarding checklist - New hire setup",
        "Expense report - March travel receipts",
        "Release notes - v2.14.0 changelog",
    ];
    let items: Vec<ListItem<String>> = (0..ITEM_COUNT)
        .map(|i| {
            ListItem::new(
                i as u64,
                format!("{:>5}  {}", i, subjects[i % subjects.len()]),
            )
        })
        .collect();

    let content_height = items.len() as f32 * ITEM_HEIGHT;

    let dark_mode = Signal::new(true);
    let selection = Signal::new(SelectionState::new());
    let scroll = ScrollController::new(LIST_HEIGHT, content_height);
    let animated_scroll = Signal::new(true);

    lumina_ui::app("Lumina UI - Virtualized List Demo")
        .size(600, 700)
        .min_size(400, 400)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
        )
        .shortcut(Shortcut::key_only(Key::S), "Toggle Scroll Animation", {
            let animated_scroll = animated_scroll.clone();
            move || {
                animated_scroll.update(|a| *a = !*a);
                let mode = if animated_scroll.get() {
                    "smooth"
                } else {
                    "instant"
                };
                println!("Scroll animation: {mode}");
            }
        })
        .shortcut(Shortcut::key_only(Key::T), "Jump to Top", {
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
        .shortcut(Shortcut::key_only(Key::B), "Jump to Bottom", {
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
        .shortcut(Shortcut::key_only(Key::G), "Jump to Item 5000", {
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
                lumina_ui::example_scenes::list_demo::scene(
                    dark_mode.get(),
                    &items,
                    &selection,
                    &scroll,
                    animated_scroll.get(),
                )
            }
        })
        .run()
        .expect("failed to run app");
}
