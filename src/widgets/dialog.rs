//! Dialog widgets for modal confirmations, alerts, and input prompts.
//!
//! Dialogs provide standardized layouts with title, body, and action buttons.
//! They can be used as standalone content panels or wrapped in a [`Modal`]
//! for overlay behavior.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::dialog::{confirm_dialog, alert_dialog, input_dialog};
//!
//! // Confirm dialog
//! let view = confirm_dialog("Delete Item", "Are you sure? This cannot be undone.")
//!     .danger(true)
//!     .confirm_label("Delete")
//!     .on_confirm(|| println!("Confirmed!"))
//!     .on_cancel(|| println!("Cancelled"))
//!     .build();
//!
//! // Alert dialog
//! let view = alert_dialog("Success", "Your changes have been saved.")
//!     .build();
//!
//! // Input dialog
//! let input = TextFieldState::new("");
//! let view = input_dialog("Rename", "Enter a new name:", &input)
//!     .on_confirm(|| println!("Confirmed"))
//!     .build();
//! ```

use std::sync::Arc;

use lumina::{AlignItems, Color, JustifyContent, Radius, Space, Style, View};

use lumina::Role;

use crate::theme::{ButtonOrder, ControlShape, StyledText, TextMetrics, Theme, ThemeContext};
use crate::widgets::button::{Button, ButtonThemeColors, ButtonVariant, button};
use crate::widgets::icon::{IconSource, icon};
use crate::widgets::text_input::{TextFieldState, TextInputThemeData, text_input};

// =============================================================================
// Dialog Kind
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialogKind {
    Confirm,
    Alert,
    Input,
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of the theme data the dialog's panel and text draw with.
#[derive(Debug, Clone)]
struct DialogThemeColors {
    width: f32,
    padding: f32,
    title_font: TextMetrics,
    body_font: TextMetrics,
    corner_radius: f32,
    button_gap: f32,
    section_gap: f32,
    shadow: f32,
    border_width: f32,

    background: Color,
    title_color: Color,
    body_color: Color,
    border_color: Color,
    shadow_color: Color,

    button_order: ButtonOrder,
    control_shape: ControlShape,
    density_scale: f32,
    font_family: String,
}

impl DialogThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.dialog().debug_validate();
        let colors = theme.colors();
        let dialog = theme.dialog();
        let density = theme.density();

        Self {
            width: dialog.width,
            padding: dialog.padding,
            title_font: theme.text_style(dialog.title_text),
            body_font: theme.text_style(dialog.body_text),
            corner_radius: dialog.corner_radius,
            button_gap: dialog.button_gap,
            section_gap: dialog.section_gap,
            shadow: dialog.shadow,
            border_width: dialog.border_width,

            background: dialog.background.unwrap_or(colors.surface_elevated),
            title_color: dialog.title_color.unwrap_or(colors.text),
            body_color: dialog.body_color.unwrap_or(colors.text_secondary),
            border_color: dialog.border_color.unwrap_or(colors.border),
            shadow_color: Color::BLACK.with_alpha(0.15),

            button_order: theme.button_order(),
            control_shape: theme.control_shape(),
            density_scale: density.scale,
            font_family: theme.font_family().to_string(),
        }
    }
}

/// A theme given with [`Dialog::theme`], captured for every part of the
/// dialog: its panel, its buttons and its field.
#[derive(Debug, Clone)]
struct CapturedTheme {
    panel: DialogThemeColors,
    buttons: ButtonThemeColors,
    field: TextInputThemeData,
}

// =============================================================================
// Dialog Builder
// =============================================================================

/// A dialog builder that creates a content panel `View` when finalized.
///
/// Use [`confirm_dialog()`], [`alert_dialog()`], or [`input_dialog()`] to create
/// a builder, then chain methods to configure it and call `.build()`.
///
/// The dialog draws in the ambient [`ThemeContext`]'s theme, or, all of it
/// (panel, buttons and field), in the theme given to [`theme`](Self::theme).
pub struct Dialog {
    kind: DialogKind,
    title: String,
    message: String,
    confirm_label: String,
    cancel_label: String,
    ok_label: String,
    danger: bool,
    icon: Option<IconSource>,
    on_confirm: Option<Arc<dyn Fn()>>,
    on_cancel: Option<Arc<dyn Fn()>>,
    input_state: Option<TextFieldState>,
    theme: Option<CapturedTheme>,
}

impl Dialog {
    fn new(kind: DialogKind, title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind,
            title: title.into(),
            message: message.into(),
            confirm_label: "Confirm".to_string(),
            cancel_label: "Cancel".to_string(),
            ok_label: "OK".to_string(),
            danger: false,
            icon: None,
            on_confirm: None,
            on_cancel: None,
            input_state: None,
            theme: None,
        }
    }

    /// Draws the whole dialog in `theme`: its panel, its buttons and its
    /// field, whatever the ambient theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme = Some(CapturedTheme {
            panel: DialogThemeColors::from_theme(theme),
            buttons: ButtonThemeColors::from_theme(theme),
            field: TextInputThemeData::from_theme(theme),
        });
        self
    }

    /// Sets the confirm button label (default: "Confirm").
    pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
        self.confirm_label = label.into();
        self
    }

    /// Sets the cancel button label (default: "Cancel").
    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = label.into();
        self
    }

    /// Sets the OK button label for alert dialogs (default: "OK").
    pub fn ok_label(mut self, label: impl Into<String>) -> Self {
        self.ok_label = label.into();
        self
    }

    /// Makes the confirm button use the Danger variant (red).
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Sets a decorative icon displayed beside the title.
    ///
    /// The icon renders to the left of the title text, tinted to match
    /// the title color. It is purely decorative (no click handler).
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Sets a callback invoked when the confirm/OK button is clicked.
    pub fn on_confirm<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_confirm = Some(Arc::new(f));
        self
    }

    /// Sets a callback invoked when the cancel button is clicked.
    pub fn on_cancel<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_cancel = Some(Arc::new(f));
        self
    }

    /// Builds the dialog content as a `View`.
    ///
    /// Returns a panel with title, body (message or input), and action buttons.
    /// Wrap in a [`Modal`] for overlay behavior.
    pub fn build(self) -> View {
        let colors = self.theme.as_ref().map_or_else(
            || DialogThemeColors::from_theme(&*ThemeContext::current_theme()),
            |theme| theme.panel.clone(),
        );
        let tc = &colors;
        let density = tc.density_scale;
        let padding = tc.padding * density;
        let section_gap = tc.section_gap * density;

        let title_text = View::new()
            .text(&self.title)
            .truncate()
            .typography(tc.title_font)
            .font_family(&tc.font_family)
            .text_color(tc.title_color)
            .with_style(|s| s.pointer_events(false));

        let title_view = if let Some(ref source) = self.icon {
            let icon_size = tc.title_font.size * 1.5;
            let icon_view = icon(*source)
                .size(icon_size)
                .color(tc.title_color)
                .build()
                .with_style(|s| s.pointer_events(false));

            View::new()
                .style(
                    Style::new()
                        .row()
                        .align(AlignItems::Center)
                        .gap(Space::Px(10.0 * density)),
                )
                .children(vec![icon_view, title_text])
                .with_style(|s| s.pointer_events(false))
        } else {
            title_text
        };

        let body_views = self.build_body(tc);
        let actions = self.build_actions(tc, density);

        let radius = match tc.control_shape {
            ControlShape::Rounded { radius } => radius.max(tc.corner_radius),
            ControlShape::Pill => tc.corner_radius,
            ControlShape::Sharp => 0.0,
            ControlShape::Squircle { radius } => radius.max(tc.corner_radius),
        };

        let mut style = Style::new()
            .column()
            .width(tc.width * density)
            .background(tc.background)
            .corner_radius(Radius::Px(radius))
            .padding(Space::Px(padding))
            .gap(Space::Px(section_gap));

        if tc.border_width > 0.0 {
            style = style.border(tc.border_width, tc.border_color);
        }

        if tc.shadow > 0.0 {
            style = style.shadow(tc.shadow, tc.shadow_color, [0.0, tc.shadow / 4.0]);
        }

        let mut children = vec![title_view];
        children.extend(body_views);
        children.push(actions);

        let mut view = View::new().style(style).children(children);

        {
            view = view.role(Role::Dialog).label(&self.title);
        }

        view
    }

    fn build_body(&self, tc: &DialogThemeColors) -> Vec<View> {
        let message_view = View::new()
            .text(&self.message)
            .typography(tc.body_font)
            .font_family(&tc.font_family)
            .text_color(tc.body_color)
            .wrap()
            .with_style(|s| s.pointer_events(false));

        match self.kind {
            DialogKind::Confirm | DialogKind::Alert => vec![message_view],
            DialogKind::Input => {
                let input_view = if let Some(ref state) = self.input_state {
                    let field = text_input(state);
                    match &self.theme {
                        Some(theme) => field.theme_data(theme.field.clone()),
                        None => field,
                    }
                    .build()
                } else {
                    View::new()
                };
                vec![message_view, input_view]
            }
        }
    }

    /// A button labelled `label` in the dialog's theme.
    fn button(&self, label: &str) -> Button {
        let button = button(label);
        match &self.theme {
            Some(theme) => button.theme_colors(theme.buttons.clone()),
            None => button,
        }
    }

    fn build_actions(&self, tc: &DialogThemeColors, density: f32) -> View {
        let button_gap = tc.button_gap * density;

        match self.kind {
            DialogKind::Alert => {
                let ok_btn = self.button(&self.ok_label).build().on_click({
                    let cb = self.on_confirm.clone();
                    move || {
                        if let Some(ref f) = cb {
                            f();
                        }
                    }
                });

                View::new()
                    .style(
                        Style::new()
                            .row()
                            .justify(JustifyContent::End)
                            .gap(Space::Px(button_gap)),
                    )
                    .children(vec![ok_btn])
            }
            DialogKind::Confirm | DialogKind::Input => {
                let confirm_variant = if self.danger {
                    ButtonVariant::Danger
                } else {
                    ButtonVariant::Primary
                };

                let cancel_btn = self
                    .button(&self.cancel_label)
                    .variant(ButtonVariant::Ghost)
                    .build()
                    .on_click({
                        let cb = self.on_cancel.clone();
                        move || {
                            if let Some(ref f) = cb {
                                f();
                            }
                        }
                    });

                let confirm_btn = self
                    .button(&self.confirm_label)
                    .variant(confirm_variant)
                    .build()
                    .on_click({
                        let cb = self.on_confirm.clone();
                        move || {
                            if let Some(ref f) = cb {
                                f();
                            }
                        }
                    });

                let (justify, children) = match tc.button_order {
                    ButtonOrder::ConfirmTrailing => {
                        (JustifyContent::End, vec![cancel_btn, confirm_btn])
                    }
                    ButtonOrder::ConfirmLeading => {
                        (JustifyContent::Start, vec![confirm_btn, cancel_btn])
                    }
                    ButtonOrder::Stacked => {
                        return View::new()
                            .style(
                                Style::new()
                                    .column()
                                    .gap(Space::Px(button_gap))
                                    .align(AlignItems::Stretch),
                            )
                            .children(vec![confirm_btn, cancel_btn]);
                    }
                };

                View::new()
                    .style(
                        Style::new()
                            .row()
                            .justify(justify)
                            .gap(Space::Px(button_gap)),
                    )
                    .children(children)
            }
        }
    }
}

impl From<Dialog> for View {
    fn from(dialog: Dialog) -> Self {
        dialog.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a confirm dialog with Cancel and Confirm buttons.
///
/// # Example
///
/// ```ignore
/// let view = confirm_dialog("Delete Item?", "This action cannot be undone.")
///     .danger(true)
///     .confirm_label("Delete")
///     .build();
/// ```
pub fn confirm_dialog(title: impl Into<String>, message: impl Into<String>) -> Dialog {
    Dialog::new(DialogKind::Confirm, title, message)
}

/// Creates an alert dialog with a single OK button.
///
/// # Example
///
/// ```ignore
/// let view = alert_dialog("Saved", "Your changes have been saved successfully.")
///     .build();
/// ```
pub fn alert_dialog(title: impl Into<String>, message: impl Into<String>) -> Dialog {
    Dialog::new(DialogKind::Alert, title, message)
}

/// Creates an input dialog with a text field, Cancel, and Confirm buttons.
///
/// Read `state.text()` after confirmation to get the user's input.
///
/// # Example
///
/// ```ignore
/// let input = TextFieldState::new("");
/// let view = input_dialog("Rename File", "Enter the new filename:", &input)
///     .confirm_label("Rename")
///     .build();
/// ```
pub fn input_dialog(
    title: impl Into<String>,
    prompt: impl Into<String>,
    state: &TextFieldState,
) -> Dialog {
    let mut d = Dialog::new(DialogKind::Input, title, prompt);
    d.input_state = Some(state.clone());
    d
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_dialog_creates_view() {
        let view = confirm_dialog("Title", "Message").build();
        let _ = view.id();
    }

    #[test]
    fn alert_dialog_creates_view() {
        let view = alert_dialog("Alert", "Something happened.").build();
        let _ = view.id();
    }

    #[test]
    fn input_dialog_creates_view() {
        let state = TextFieldState::new("");
        let view = input_dialog("Input", "Enter value:", &state).build();
        let _ = view.id();
    }

    #[test]
    fn confirm_dialog_danger() {
        let view = confirm_dialog("Delete?", "This is permanent.")
            .danger(true)
            .confirm_label("Delete")
            .build();
        let _ = view.id();
    }

    #[test]
    fn alert_dialog_custom_ok() {
        let view = alert_dialog("Done", "Completed.")
            .ok_label("Got it")
            .build();
        let _ = view.id();
    }

    #[test]
    fn confirm_dialog_with_callbacks() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let confirmed = Arc::new(AtomicBool::new(false));
        let cancelled = Arc::new(AtomicBool::new(false));

        let _view = confirm_dialog("Test", "Test message")
            .on_confirm({
                let confirmed = confirmed.clone();
                move || {
                    confirmed.store(true, Ordering::SeqCst);
                }
            })
            .on_cancel({
                let cancelled = cancelled.clone();
                move || {
                    cancelled.store(true, Ordering::SeqCst);
                }
            })
            .build();
    }

    #[test]
    fn dialog_custom_theme() {
        use crate::theme::ObsidianTheme;
        let theme = ObsidianTheme::new();
        let view = confirm_dialog("Custom", "Message").theme(&theme).build();
        let _ = view.id();
    }

    #[test]
    fn dialog_cancel_label() {
        let dialog = confirm_dialog("Test", "Message").cancel_label("Nope");
        assert_eq!(dialog.cancel_label, "Nope");
    }

    #[test]
    fn dialog_confirm_label() {
        let dialog = confirm_dialog("Test", "Message").confirm_label("Yes");
        assert_eq!(dialog.confirm_label, "Yes");
    }

    #[test]
    fn input_dialog_with_initial_text() {
        let state = TextFieldState::new("initial value");
        let view = input_dialog("Rename", "New name:", &state).build();
        let _ = view.id();
    }

    #[test]
    fn confirm_dialog_stacked_button_order() {
        use crate::theme::DefaultTheme;
        let mut theme = DefaultTheme::new();
        theme.button_order = ButtonOrder::Stacked;
        let view = confirm_dialog("Test", "Stacked buttons")
            .theme(&theme)
            .build();
        let _ = view.id();
    }

    #[test]
    fn confirm_dialog_leading_button_order() {
        use crate::theme::DefaultTheme;
        let mut theme = DefaultTheme::new();
        theme.button_order = ButtonOrder::ConfirmLeading;
        let view = confirm_dialog("Test", "Leading confirm")
            .theme(&theme)
            .build();
        let _ = view.id();
    }

    #[test]
    fn confirm_dialog_with_icon() {
        let view = confirm_dialog("Delete Item?", "This action cannot be undone.")
            .icon(IconSource::glyph('\u{26A0}'))
            .danger(true)
            .confirm_label("Delete")
            .build();
        let _ = view.id();
    }

    #[test]
    fn alert_dialog_with_icon() {
        let view = alert_dialog("Success", "Your changes have been saved.")
            .icon(IconSource::glyph('\u{2714}'))
            .build();
        let _ = view.id();
    }
}
