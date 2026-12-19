//! Empty-state content pattern.
//!
//! A centered icon + title + description + optional action, shown when a
//! list, table, detail pane, or page has no content. This is the "no messages
//! yet" / "no results" screen every application needs and no toolkit should
//! make you rebuild by hand.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{empty_state, IconSource};
//!
//! empty_state("No messages")
//!     .description("Messages you receive will show up here.")
//!     .icon(IconSource::glyph('\u{2709}'))
//!     .action("Compose", || compose())
//!     .build()
//! ```
//!
//! # Centering needs a bounded parent
//!
//! [`EmptyState`] fills its parent and centers on both axes. It only appears
//! centered when that parent has a bounded height — `page()`, `SidebarLayout`
//! panes, and `ListDetail` panes all provide one. Inside a plain content-sized
//! `vstack` there is no height to center within, so it collapses to its content
//! and sits at the top. See `docs/reference/LAYOUT_PATTERNS.md`.

use lumina::{AlignItems, Live, Role, View};

use crate::layout::{label, vstack};
use crate::theme::{Space, ThemeContext};
use crate::widgets::{ButtonVariant, IconSource, button, icon};

/// The hero icon size for a centered message state. Shared with
/// [`error_state`](crate::widgets::error_state).
pub(crate) const MESSAGE_ICON_SIZE: f32 = 48.0;

/// The measure the description text wraps at, so a long sentence breaks into a
/// readable column rather than stretching the full pane width.
const MESSAGE_TEXT_MEASURE: f32 = 320.0;

/// An action button attached to a centered message: its label, variant, and
/// click handler. Shared with [`error_state`](crate::widgets::error_state).
pub(crate) struct MessageAction {
    pub(crate) label: String,
    pub(crate) variant: ButtonVariant,
    pub(crate) on_click: Box<dyn Fn() + 'static>,
}

/// Builder for the [`empty_state`] widget.
pub struct EmptyState {
    title: String,
    description: Option<String>,
    icon: Option<IconSource>,
    action: Option<MessageAction>,
}

/// Creates an empty-state placeholder with the given title.
///
/// Add a `description`, an `icon`, and an `action` button as needed, then
/// `build()`. Shown when a view has no content.
///
/// # Example
///
/// ```ignore
/// empty_state("No results")
///     .description("Try a different search.")
///     .build()
/// ```
pub fn empty_state(title: impl Into<String>) -> EmptyState {
    EmptyState {
        title: title.into(),
        description: None,
        icon: None,
        action: None,
    }
}

impl EmptyState {
    /// Sets the secondary description line under the title.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Sets the hero icon shown above the title.
    ///
    /// Any [`IconSource`] works — a loaded texture from an icon set, or a
    /// Unicode glyph for a dependency-free default.
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Adds a primary action button below the description.
    ///
    /// This is the direct next step out of the empty state — "Compose",
    /// "Add item", "Create the first one".
    pub fn action(mut self, label: impl Into<String>, on_click: impl Fn() + 'static) -> Self {
        self.action = Some(MessageAction {
            label: label.into(),
            variant: ButtonVariant::Primary,
            on_click: Box::new(on_click),
        });
        self
    }

    /// Builds the empty state into a [`View`].
    pub fn build(self) -> View {
        let icon_color = ThemeContext::current_theme().colors().text_tertiary;
        let icon = self.icon.map(|source| {
            icon(source)
                .size(MESSAGE_ICON_SIZE)
                .color(icon_color)
                .build()
        });
        centered_message(
            icon,
            &self.title,
            self.description.as_deref(),
            self.action,
            Role::Group,
        )
    }
}

impl From<EmptyState> for View {
    fn from(state: EmptyState) -> Self {
        state.build()
    }
}

/// Assembles the shared centered-message layout used by [`empty_state`] and
/// [`error_state`](crate::widgets::error_state): an optional hero icon, a title,
/// an optional wrapped description, and an optional action, stacked and centered
/// on both axes within a parent-filling container.
///
/// `title` and `description` are tightly grouped (they read as one unit); the
/// icon above and the action below sit at the wider outer rhythm. `role`
/// carries the container's accessibility semantics — [`Role::Group`] for an
/// empty state, [`Role::Alert`] for an error.
pub(crate) fn centered_message(
    icon: Option<View>,
    title: &str,
    description: Option<&str>,
    action: Option<MessageAction>,
    role: Role,
) -> View {
    // Title + description form one unit: a prominent title over a muted line.
    let mut text_group: Vec<View> = vec![label(title).title().centered().build()];
    if let Some(desc) = description {
        text_group.push(
            label(desc)
                .caption()
                .centered()
                .build()
                .with_style(|s| s.max_width(MESSAGE_TEXT_MEASURE)),
        );
    }
    let text_group = vstack(text_group)
        .gap(Space::Md)
        .align(AlignItems::Center)
        .build();

    let mut children: Vec<View> = Vec::with_capacity(3);
    if let Some(icon) = icon {
        children.push(icon);
    }
    children.push(text_group);
    if let Some(action) = action {
        children.push(
            button(&action.label)
                .variant(action.variant)
                .build()
                .on_click(action.on_click),
        );
    }

    let a11y_label = if role == Role::Alert {
        match description {
            Some(desc) if !desc.is_empty() => format!("{title}: {desc}"),
            _ => title.to_owned(),
        }
    } else {
        title.to_owned()
    };

    let mut view = vstack(children)
        .gap(Space::Lg)
        .center()
        .build()
        .with_style(move |s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .padding(Space::Xl)
        })
        .role(role)
        .label(a11y_label);
    if role == Role::Alert {
        view = view.live(Live::Assertive);
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_state_minimal_builds() {
        let view = empty_state("Nothing here").build();
        let _ = view.id();
    }

    #[test]
    fn empty_state_full_builds() {
        let view = empty_state("No messages")
            .description("Messages you receive will show up here.")
            .icon(IconSource::glyph('\u{2709}'))
            .action("Compose", || {})
            .build();
        let _ = view.id();
    }

    #[test]
    fn empty_state_action_fires() {
        use std::cell::Cell;
        use std::rc::Rc;
        let clicked = Rc::new(Cell::new(false));
        let c = clicked.clone();
        let _view = empty_state("Empty")
            .action("Go", move || c.set(true))
            .build();
        // The handler is wired; firing it is exercised in live/interaction tests.
        assert!(!clicked.get());
    }
}
