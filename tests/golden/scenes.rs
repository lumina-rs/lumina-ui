//! Test scene definitions for golden image testing.
//!
//! Each scene creates a View that can be rendered and compared against
//! a golden reference image.

use lumina::{Signal, Style, View};
use lumina_ui::layout::{hstack, vstack, spacer, label};
use lumina_ui::widgets::{
    button, list_view, ButtonVariant, ListItem, ScrollState, SelectionState,
};

// =============================================================================
// Button Scenes
// =============================================================================

/// A single primary button, centered.
pub fn button_primary() -> View {
    center_in_frame(
        button("Primary")
            .variant(ButtonVariant::Primary)
            .build()
    )
}

/// A single secondary button, centered.
pub fn button_secondary() -> View {
    center_in_frame(
        button("Secondary")
            .variant(ButtonVariant::Secondary)
            .build()
    )
}

/// A single ghost button, centered.
pub fn button_ghost() -> View {
    center_in_frame(
        button("Ghost")
            .variant(ButtonVariant::Ghost)
            .build()
    )
}

/// A single danger button, centered.
pub fn button_danger() -> View {
    center_in_frame(
        button("Danger")
            .variant(ButtonVariant::Danger)
            .build()
    )
}

/// All button variants in a row.
pub fn button_variants() -> View {
    center_in_frame(
        hstack([
            button("Primary").variant(ButtonVariant::Primary).build(),
            button("Secondary").variant(ButtonVariant::Secondary).build(),
            button("Ghost").variant(ButtonVariant::Ghost).build(),
            button("Danger").variant(ButtonVariant::Danger).build(),
        ])
        .gap(8.0)
        .build()
    )
}

/// Button states: normal, hovered, pressed.
pub fn button_states() -> View {
    center_in_frame(
        vstack([
            hstack([
                button("Normal").build(),
                button("Hovered").hovered(true).build(),
                button("Pressed").pressed(true).build(),
            ])
            .gap(8.0)
            .build(),
        ])
        .gap(12.0)
        .build()
    )
}

/// Button with focus ring visible.
pub fn button_focused() -> View {
    center_in_frame(
        button("Focused")
            .focused(true)
            .build()
    )
}

/// Disabled buttons in various variants.
pub fn button_disabled() -> View {
    center_in_frame(
        hstack([
            button("Disabled Primary")
                .variant(ButtonVariant::Primary)
                .disabled(true)
                .build(),
            button("Disabled Secondary")
                .variant(ButtonVariant::Secondary)
                .disabled(true)
                .build(),
        ])
        .gap(8.0)
        .build()
    )
}

/// Danger button with focus ring (shows red focus ring).
pub fn button_danger_focused() -> View {
    center_in_frame(
        button("Danger Focused")
            .variant(ButtonVariant::Danger)
            .focused(true)
            .build()
    )
}

// =============================================================================
// Layout Scenes
// =============================================================================

/// Vertical stack of buttons with spacing.
pub fn layout_vstack() -> View {
    center_in_frame(
        vstack([
            button("Top").build(),
            button("Middle").build(),
            button("Bottom").build(),
        ])
        .gap(8.0)
        .build()
    )
}

/// Horizontal stack with spacer pushing items apart.
pub fn layout_hstack_spacer() -> View {
    vstack([
        hstack([
            button("Left").build(),
            spacer().into(),
            button("Right").build(),
        ])
        .gap(0.0)
        .padding(16.0)
        .build(),
    ])
    .build()
}

/// Combined layout: form-like structure.
pub fn layout_form() -> View {
    vstack([
        // Header row
        hstack([
            button("Cancel").variant(ButtonVariant::Ghost).build(),
            spacer().into(),
            button("Save").variant(ButtonVariant::Primary).build(),
        ])
        .padding(0.0)
        .build(),
    ])
    .padding(16.0)
    .gap(16.0)
    .build()
}

// =============================================================================
// List Scenes
// =============================================================================

fn make_list_items(count: usize) -> Vec<ListItem<String>> {
    (0..count)
        .map(|i| ListItem::new(i as u64, format!("Item {}", i)))
        .collect()
}

/// Basic list with 8 items, no selection.
pub fn list_basic() -> View {
    let items = make_list_items(8);
    list_view(&items, |data, _selected| {
        label(data).build()
    })
    .viewport_height(200.0)
    .item_height(32.0)
    .build()
}

/// List with items 1 and 3 selected.
pub fn list_with_selection() -> View {
    let items = make_list_items(8);
    let selection = Signal::new({
        let mut s = SelectionState::new();
        s.select_single(1);
        s.toggle(3);
        s
    });
    list_view(&items, |data, selected| {
        label(data)
            .color(if selected {
                lumina::Color::WHITE
            } else {
                lumina::Color::BLACK
            })
            .build()
    })
    .selection(selection)
    .viewport_height(200.0)
    .item_height(32.0)
    .build()
}

/// List with alternating row stripes.
pub fn list_striped() -> View {
    let items = make_list_items(8);
    list_view(&items, |data, _selected| {
        label(data).build()
    })
    .striped(true)
    .viewport_height(200.0)
    .item_height(32.0)
    .build()
}

/// List in dark theme.
pub fn list_dark() -> View {
    let items = make_list_items(8);
    // Wrap in a dark background
    View::new()
        .style(Style::new().background(lumina::Color::new(0.1, 0.1, 0.12, 1.0)))
        .child(
            list_view(&items, |data, _selected| {
                label(data)
                    .color(lumina::Color::new(0.9, 0.9, 0.9, 1.0))
                    .build()
            })
            .dark()
            .viewport_height(200.0)
            .item_height(32.0)
            .build(),
        )
}

// =============================================================================
// Helpers
// =============================================================================

/// Centers a view in a frame with some padding.
///
/// This provides consistent positioning for single-widget tests.
fn center_in_frame(view: View) -> View {
    vstack([view])
        .center()
        .padding(32.0)
        .build()
}
