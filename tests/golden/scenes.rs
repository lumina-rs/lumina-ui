//! Test scene definitions for golden image testing.
//!
//! Each scene creates a View that can be rendered and compared against
//! a golden reference image.

use lumina::View;
use lumina_ui::layout::{hstack, vstack, spacer};
use lumina_ui::widgets::{button, ButtonVariant};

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
