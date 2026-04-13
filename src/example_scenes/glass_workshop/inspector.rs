//! Inspector pane.
//!
//! This commit ships the pane shell only — a "Select an element" placeholder
//! sized and colored to claim its share of the split layout. Later commits
//! introduce the tab bar and bind every `Material` / `BackdropConfig` /
//! `AdaptiveVibrancyConfig` field to a reactive widget (see the commit
//! sequencing in `docs/GLASS_WORKSHOP_PLAN.md`).

use lumina::{Style, View};

use crate::layout::{label, vstack};
use crate::theme::ThemeContext;

use super::state::WorkshopState;

/// Builds the inspector pane. Takes the state even though it's unused in v1 —
/// the signature is stable across the commit sequence so the scene wiring
/// doesn't churn as tabs land.
pub fn inspector(_state: &WorkshopState) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let spacing = theme.spacing();

    let body = vstack([
        label("Inspector")
            .font_size(16.0)
            .color(colors.text)
            .build(),
        label("Select an element to edit its properties.")
            .font_size(13.0)
            .color(colors.text_secondary)
            .build(),
    ])
    .gap(spacing.sm)
    .padding(spacing.lg)
    .build();

    View::new()
        .style(Style::new().fill().background(colors.surface))
        .child(body)
}
