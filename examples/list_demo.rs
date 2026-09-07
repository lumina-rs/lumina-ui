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

use std::rc::Rc;

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::{ListItem, ListState};

const ITEM_COUNT: u64 = 10_000;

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
    let items: Rc<[ListItem<String>]> = (0..ITEM_COUNT)
        .map(|i| {
            ListItem::new(
                i,
                format!("{:>5}  {}", i, subjects[i as usize % subjects.len()]),
            )
        })
        .collect();

    let dark_mode = Signal::new(true);
    let list = ListState::new();
    let animated_scroll = Signal::new(true);
    let jump = |list: &ListState, animated: &Signal<bool>, index: usize| {
        list.rows.scroll_to_index(index, animated.get_untracked());
    };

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
            let (list, animated) = (list.clone(), animated_scroll.clone());
            move || jump(&list, &animated, 0)
        })
        .shortcut(Shortcut::key_only(Key::B), "Jump to Bottom", {
            let (list, animated) = (list.clone(), animated_scroll.clone());
            move || jump(&list, &animated, ITEM_COUNT as usize - 1)
        })
        .shortcut(Shortcut::key_only(Key::G), "Jump to Item 5000", {
            let (list, animated) = (list.clone(), animated_scroll.clone());
            move || jump(&list, &animated, 5000)
        })
        .on_tick({
            let mut list = list.clone();
            move |dt| list.tick(dt)
        })
        .build({
            let dark_mode = dark_mode.clone();
            let list = list.clone();
            let animated_scroll = animated_scroll.clone();
            let items = items.clone();

            move |_cx| {
                lumina_ui::example_scenes::list_demo::scene(
                    dark_mode.get(),
                    items.clone(),
                    &list,
                    animated_scroll.get(),
                )
            }
        })
        .run()
        .expect("failed to run app");
}
