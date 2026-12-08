//! The Feedback and Data sections — what the app says back, and how it shows
//! collections.

use std::time::Duration;

use lumina::{AlignItems, Color, Modifier, Overflow, Radius, Style, View};

use super::chrome::{actions, cell, colors, note, specimen, specimens};
use super::{WidgetsDemoState, sample_tree};
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::{Space, TextTier};
use crate::widgets::{
    BadgeVariant, ButtonVariant, ListItem, SortDirection, TableColumn, ToastVariant, badge, button,
    chip, empty_state, list_view, progress_bar, skeleton, skeleton_circle, skeleton_line, spinner,
    table, toast, tree_view,
};

// =============================================================================
// Feedback
// =============================================================================

/// Toasts, progress, status badges, and the two placeholder states.
pub(super) fn feedback(state: &WidgetsDemoState) -> View {
    specimens([
        toasts(state),
        progress(state),
        badges(state),
        placeholders(state),
    ])
}

/// The four toast variants, with the message each carries.
const TOAST_SAMPLES: [(ToastVariant, &str, &str); 4] = [
    (ToastVariant::Info, "Info", "Syncing your workspace…"),
    (ToastVariant::Success, "Success", "Changes saved"),
    (
        ToastVariant::Warning,
        "Warning",
        "Disk space is running low (2.1 GB left)",
    ),
    (
        ToastVariant::Error,
        "Error",
        "Upload failed — the connection timed out",
    ),
];

fn toasts(state: &WidgetsDemoState) -> View {
    let dismissed = state.dismissed_toasts.get();
    let visible_cards: Vec<View> = TOAST_SAMPLES
        .iter()
        .enumerate()
        .filter(|(i, _)| !dismissed[*i])
        .map(|(i, (variant, _, message))| {
            let dismissed_sig = state.dismissed_toasts.clone();
            toast(*message)
                .variant(*variant)
                .dismissible(true)
                .on_dismiss(move || {
                    let mut next = dismissed_sig.get_untracked();
                    next[i] = true;
                    dismissed_sig.set(next);
                })
                .build()
        })
        .collect();

    let any_dismissed = dismissed.iter().any(|&d| d);
    let mut card_section = Vec::new();
    if visible_cards.is_empty() {
        card_section.push(note("All sample toasts dismissed."));
    } else {
        card_section.push(vstack(visible_cards).gap(Space::Md).build());
    }
    if any_dismissed {
        let reset = button("Reset sample toasts")
            .variant(ButtonVariant::Secondary)
            .build()
            .on_click({
                let dismissed_sig = state.dismissed_toasts.clone();
                move || dismissed_sig.set([false; 4])
            });
        card_section.push(actions([reset]));
    }
    let cards = vstack(card_section).gap(Space::Md).build();

    let triggers = hstack(TOAST_SAMPLES.iter().map(|(variant, name, message)| {
        button(*name)
            .variant(match variant {
                ToastVariant::Error => ButtonVariant::Danger,
                ToastVariant::Success => ButtonVariant::Primary,
                _ => ButtonVariant::Secondary,
            })
            .build()
            .on_click({
                let host = state.toasts.clone();
                let variant = *variant;
                let message = *message;
                move || {
                    host.show(
                        toast(message).variant(variant).dismissible(true),
                        Duration::from_secs(4),
                    );
                }
            })
    }))
    .gap(Space::Md)
    .build();

    specimen(
        "Toast",
        "Transient, non-blocking, self-dismissing. The buttons post into the \
         app's toast host — it stacks them and expires them for you.",
        vstack([cards, cell("Post a real one", triggers)])
            .gap(Space::Lg)
            .build(),
    )
}

fn progress(state: &WidgetsDemoState) -> View {
    let value = state.progress_value.get();

    let step = |text: &'static str, delta: f32| {
        button(text)
            .variant(ButtonVariant::Secondary)
            .build()
            .on_click({
                let progress = state.progress_value.clone();
                move || progress.set((progress.get() + delta).clamp(0.0, 1.0))
            })
    };

    let bars = vstack([
        progress_bar(value).build(),
        hstack([
            cell(
                "Not started",
                progress_bar(0.0).label("Not started").build(),
            )
            .with_style(|s| s.flex_grow(1.0).flex_basis_percent(0.0)),
            cell("Complete", progress_bar(1.0).label("Complete").build())
                .with_style(|s| s.flex_grow(1.0).flex_basis_percent(0.0)),
        ])
        .gap(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0)),
    ])
    .gap(Space::Md)
    .build();

    let controls = hstack([
        spinner().build(),
        label("Indeterminate").caption().build(),
        spacer().build(),
        step("−10%", -0.1),
        step("+10%", 0.1),
    ])
    .align(AlignItems::Center)
    .gap(Space::Md)
    .build();

    specimen(
        "Progress",
        "A bar when the work has a known end, a spinner when it does not. \
         Never both for the same task.",
        vstack([bars, controls]).gap(Space::Lg).build(),
    )
}

/// The filter chips, and the count each one stands for.
const CHIP_FILTERS: [(&str, usize); 4] = [
    ("All", 42),
    ("Open", 18),
    ("In review", 7),
    ("Archived", 17),
];

fn badges(state: &WidgetsDemoState) -> View {
    let selected = state.chip_selection.get();

    let status = hstack([
        badge("Draft").build(),
        badge("Info").variant(BadgeVariant::Info).build(),
        badge("Passing").variant(BadgeVariant::Success).build(),
        badge("Deprecated").variant(BadgeVariant::Warning).build(),
        badge("Failing").variant(BadgeVariant::Error).build(),
    ])
    .gap(Space::Md)
    .build();

    let filters = hstack(
        CHIP_FILTERS
            .iter()
            .enumerate()
            .map(|(index, (name, count))| {
                chip(format!("{name} ({count})"))
                    .selected(index == selected)
                    .on_click({
                        let selection = state.chip_selection.clone();
                        move || selection.set(index)
                    })
                    .build()
            }),
    )
    .gap(Space::Md)
    .build();

    specimen(
        "Badges & chips",
        "A badge states a fact; a chip is a control. Semantic color is \
         reserved for meaning — most badges stay neutral.",
        vstack([cell("Status", status), cell("Filters", filters)])
            .gap(Space::Lg)
            .build(),
    )
}

fn placeholders(state: &WidgetsDemoState) -> View {
    let loaded = state.content_loaded.get();

    let body = if loaded {
        empty_state("No results")
            .description("Nothing matches this filter. Try widening it, or clear it entirely.")
            .action("Clear filter", {
                let content_loaded = state.content_loaded.clone();
                move || content_loaded.set(false)
            })
            .build()
    } else {
        vstack([
            hstack([skeleton_circle(40.0), skeleton().lines(2).build()])
                .align(AlignItems::Center)
                .gap(Space::Lg)
                .build(),
            skeleton_line().width_percent(90.0).build(),
            skeleton_line().width_percent(60.0).build(),
        ])
        .gap(Space::Md)
        .build()
        .with_style(|s| s.width_percent(100.0))
    };

    let swap = button(if loaded {
        "Show loading"
    } else {
        "Finish loading"
    })
    .variant(ButtonVariant::Secondary)
    .build()
    .on_click({
        let content_loaded = state.content_loaded.clone();
        move || content_loaded.set(!content_loaded.get())
    });

    specimen(
        "Loading & empty",
        "A skeleton holds the shape of content that is coming; an empty state \
         explains content that is not, and offers the way out.",
        vstack([body, actions([swap])]).gap(Space::Lg).build(),
    )
}

// =============================================================================
// Data
// =============================================================================

/// The table, the tree, and the virtualized list.
pub(super) fn data(state: &WidgetsDemoState) -> View {
    specimens([
        table_specimen(state),
        tree_specimen(state),
        list_specimen(state),
    ])
}

/// The table's rows, before sorting.
const PEOPLE: [[&str; 4]; 10] = [
    ["Alice Chen", "Engineer", "Platform", "Active"],
    ["Bob Smith", "Designer", "Product", "Active"],
    ["Carol Lee", "Manager", "Engineering", "Away"],
    ["Dan Park", "Engineer", "Platform", "Active"],
    ["Eve Tanaka", "Designer", "Brand", "Offline"],
    ["Frank Liu", "Engineer", "Data", "Active"],
    ["Grace Kim", "Manager", "Product", "Active"],
    ["Hiro Sato", "Engineer", "Platform", "Away"],
    ["Ivy Wang", "Designer", "Product", "Active"],
    ["Jack Rao", "Engineer", "Data", "Active"],
];

fn table_specimen(state: &WidgetsDemoState) -> View {
    let colors = colors();

    let columns = vec![
        TableColumn::new("Name", 160.0)
            .sortable(true)
            .resizable(true),
        TableColumn::new("Role", 120.0)
            .sortable(true)
            .resizable(true),
        TableColumn::new("Department", 130.0).resizable(true),
        TableColumn::new("Status", 100.0).resizable(true),
    ];

    let mut rows: Vec<Vec<String>> = PEOPLE
        .iter()
        .map(|row| row.iter().map(|cell| (*cell).to_string()).collect())
        .collect();

    let sort_col = state.table_sort_col.get();
    let sort_dir = state.table_sort_dir.get();
    if let (Some(col), Some(dir)) = (sort_col, sort_dir)
        && col < columns.len()
    {
        rows.sort_by(|a, b| {
            let ordering = a[col].cmp(&b[col]);
            match dir {
                SortDirection::Ascending => ordering,
                SortDirection::Descending => ordering.reverse(),
            }
        });
    }

    let text = colors.text;
    let mut builder = table(&columns, &rows, move |row: &Vec<String>, col, selected| {
        View::new()
            .text(&row[col])
            .text_tier(TextTier::Body)
            .text_color(if selected { Color::WHITE } else { text })
    })
    .selection(&state.table_selection)
    .scroll(&state.table_scroll)
    .column_widths(&state.table_col_widths)
    .striped(true)
    .viewport_height(300.0)
    .on_sort({
        let column = state.table_sort_col.clone();
        let direction = state.table_sort_dir.clone();
        move |col, dir| {
            column.set(Some(col));
            direction.set(Some(dir));
        }
    });

    if let (Some(col), Some(dir)) = (sort_col, sort_dir) {
        builder = builder.sort(col, dir);
    }

    let framed = View::new()
        .style(
            Style::new()
                .corner_radius(Radius::Lg)
                .border(1.0, colors.border)
                .overflow(Overflow::Hidden),
        )
        .child(builder.build());

    let count = state.table_selection.get().selected.len();
    let hint = if count > 0 {
        format!(
            "{count} row{} selected — Shift-click extends, {}-click toggles.",
            if count == 1 { "" } else { "s" },
            Modifier::Primary.display()
        )
    } else {
        "Click a row to select. Sortable headers sort; drag a header edge to resize.".to_string()
    };

    specimen(
        "Table",
        "Sorting, multi-select, resizable columns, and striped rows — all \
         driven by signals the app owns.",
        vstack([framed, note(hint)]).gap(Space::Md).build(),
    )
}

fn tree_specimen(state: &WidgetsDemoState) -> View {
    let colors = colors();

    let nodes = sample_tree();
    let selected = state.tree_selected.get();

    let mut builder = tree_view(&nodes, {
        let text = colors.text;
        move |data: &String, _depth, _selected| {
            let glyph = if data.ends_with(".rs") {
                '\u{1F4C4}'
            } else {
                '\u{1F4C1}'
            };
            View::new()
                .text(format!("{glyph} {data}"))
                .truncate()
                .text_tier(TextTier::Body)
                .text_color(text)
        }
    })
    .expanded_signal(state.tree_expanded.clone())
    .on_select({
        let selection = state.tree_selected.clone();
        move |id| selection.set(Some(id))
    })
    .a11y_label(|data: &String| data.clone());

    if let Some(id) = selected {
        builder = builder.selected(id);
    }

    let hint = match selected {
        Some(id) => format!("Selected node {id}."),
        None => "Click a row to select it; click a disclosure arrow to expand.".to_string(),
    };

    specimen(
        "Tree view",
        "Hierarchy with independent expansion and selection — the expanded set \
         is a signal, so an app can restore it.",
        vstack([builder.build(), note(hint)]).gap(Space::Md).build(),
    )
}

/// The subject lines the list specimen cycles through.
const SUBJECTS: [&str; 6] = [
    "Q1 planning notes",
    "Invoice #4521 — Acme Corp",
    "Build failed — pipeline #8842",
    "Flight confirmed — SFO → JFK",
    "Weekly digest — engineering",
    "Review requested — auth refactor",
];

fn list_specimen(state: &WidgetsDemoState) -> View {
    let colors = colors();

    let items: Vec<ListItem<String>> = (0..2_000u64)
        .map(|index| {
            ListItem::new(
                index,
                format!(
                    "{:>4}   {}",
                    index,
                    SUBJECTS[index as usize % SUBJECTS.len()]
                ),
            )
        })
        .collect();

    let list = list_view(&state.list, items, move |data: &String, _selected| {
        label(data.clone()).body().color(colors.text).build()
    })
    .build();

    let framed = View::new()
        .style(
            Style::new()
                .height(280.0)
                .width_percent(100.0)
                .corner_radius(Radius::Lg)
                .border(1.0, colors.border)
                .overflow(Overflow::Hidden),
        )
        .child(list);

    specimen(
        "List view",
        "Two thousand rows, only the visible window built. Scrolling stays \
         flat no matter how long the collection gets.",
        framed,
    )
}
