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

use lumina::{AlignItems, Color, JustifyContent, Material, Overflow, Radius, Space, Style, View};

use lumina::Role;

use crate::layout::{divider, spacer};
use crate::theme::{
    ButtonOrder, ControlShape, ShadowLevel, StyledText, TextMetrics, Theme, ThemeContext,
};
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
    material: Option<Material>,

    button_order: ButtonOrder,
    control_shape: ControlShape,
    density_scale: f32,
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
            shadow_color: if dialog.shadow > 0.0 {
                theme.shadow_preset(ShadowLevel::Xl).color
            } else {
                Color::TRANSPARENT
            },
            material: dialog.material.clone(),

            button_order: theme.button_order(),
            control_shape: theme.control_shape(),
            density_scale: density.scale,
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

impl CapturedTheme {
    fn from_theme(theme: &dyn Theme) -> Self {
        Self {
            panel: DialogThemeColors::from_theme(theme),
            buttons: ButtonThemeColors::from_theme(theme),
            field: TextInputThemeData::from_theme(theme),
        }
    }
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
        self.theme = Some(CapturedTheme::from_theme(theme));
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
    /// Wrap in a `Modal` for overlay behavior.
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

        let radius = if matches!(tc.control_shape, ControlShape::Sharp) {
            0.0
        } else {
            tc.control_shape
                .container_radius(tc.corner_radius)
                .max(tc.corner_radius)
        };

        let vp_w = crate::viewport().get().width;
        let width = if vp_w > 0.0 {
            (tc.width * density).min((vp_w * 0.94).floor())
        } else {
            tc.width * density
        };
        let mut style = if let Some(mut material) = tc.material.clone() {
            if tc.border_width > 0.0 {
                material = material.border(tc.border_width, tc.border_color);
            }
            if tc.shadow > 0.0 {
                material = material.shadow(tc.shadow, tc.shadow_color, [0.0, tc.shadow / 4.0]);
            }
            Style::new()
                .column()
                .width(width)
                .background(Color::TRANSPARENT)
                .corner_radius(Radius::Px(radius))
                .padding(Space::Px(padding))
                .gap(Space::Px(section_gap))
                .with_material(material)
        } else {
            let mut style = Style::new()
                .column()
                .width(width)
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
            style
        };
        style.max_width = lumina::Dimension::Percent(100.0);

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

/// Structured chrome for custom modal dialogs (Preferences, Export, History, etc.).
///
/// Provides a themed elevated container with:
/// - A non-shrinking header (title, optional subtitle, optional trailing slot)
/// - A 1px top divider (`flex_shrink(0.0)`)
/// - A bounded, overflow-contained body (`flex_grow(1.0).min_width(0.0).min_height(0.0)`)
///   so child [`scroll_view`](crate::widgets::scroll_view)s and [`columns`](crate::layout::columns)
///   fill cleanly without overflowing or collapsing chrome
/// - An optional bottom divider and footer with leading slot (e.g. Reset or toggle)
///   and trailing Cancel / Confirm actions respecting [`ButtonOrder`]
///
/// Dimensions passed to [`width`](Self::width), [`height`](Self::height), or
/// [`size`](Self::size) are scaled by `theme.density().scale`.
pub struct DialogShell {
    title: String,
    subtitle: Option<String>,
    header_trailing: Option<View>,
    body: View,
    body_padding: Space,
    footer_leading: Option<View>,
    cancel_label: Option<String>,
    on_cancel: Option<Arc<dyn Fn()>>,
    confirm_label: Option<String>,
    on_confirm: Option<Arc<dyn Fn()>>,
    confirm_disabled: bool,
    danger: bool,
    width: Option<f32>,
    height: Option<f32>,
    theme: Option<CapturedTheme>,
}

impl DialogShell {
    fn new(title: impl Into<String>, body: impl Into<View>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            header_trailing: None,
            body: body.into(),
            body_padding: Space::Px(0.0),
            footer_leading: None,
            cancel_label: None,
            on_cancel: None,
            confirm_label: None,
            on_confirm: None,
            confirm_disabled: false,
            danger: false,
            width: None,
            height: None,
            theme: None,
        }
    }

    /// Sets an optional muted subtitle below the title in the header.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Places a custom view on the trailing (right) side of the header.
    pub fn header_trailing(mut self, view: impl Into<View>) -> Self {
        self.header_trailing = Some(view.into());
        self
    }

    /// Sets the dialog width and height in base logical pixels (scaled by theme density).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    /// Sets the dialog width in base logical pixels (scaled by theme density).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the dialog height in base logical pixels (scaled by theme density).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets padding inside the body container (default: `Space::Px(0.0)` so
    /// multi-column bodies and full-bleed scroll views sit flush to dividers).
    pub fn body_padding(mut self, padding: Space) -> Self {
        self.body_padding = padding;
        self
    }

    /// Places a view on the leading (left) side of the footer (e.g. a Reset
    /// button, status message, or startup toggle).
    pub fn footer_leading(mut self, view: impl Into<View>) -> Self {
        self.footer_leading = Some(view.into());
        self
    }

    /// Adds a Cancel/Close ghost button in the footer with the given label.
    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = Some(label.into());
        self
    }

    /// Sets the callback invoked when the Cancel/Close button is clicked.
    ///
    /// Wire the same handler to [`Modal::on_cancel`](crate::Modal::on_cancel)
    /// so Escape and clicking outside match clicking Cancel.
    pub fn on_cancel<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_cancel = Some(Arc::new(f));
        self
    }

    /// Adds a primary confirm action button in the footer with the given label.
    pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
        self.confirm_label = Some(label.into());
        self
    }

    /// Sets the callback invoked when the primary confirm button is clicked.
    pub fn on_confirm<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_confirm = Some(Arc::new(f));
        self
    }

    /// Disables the primary confirm button when `true`.
    pub fn confirm_disabled(mut self, disabled: bool) -> Self {
        self.confirm_disabled = disabled;
        self
    }

    /// Styles the primary confirm button as a destructive danger action.
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Sets the theme for this dialog shell.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme = Some(CapturedTheme::from_theme(theme));
        self
    }

    /// Builds the structured dialog shell `View`.
    pub fn build(self) -> View {
        let colors = self.theme.as_ref().map_or_else(
            || DialogThemeColors::from_theme(&*ThemeContext::current_theme()),
            |theme| theme.panel.clone(),
        );
        let button_theme = self.theme.as_ref().map(|t| t.buttons.clone());
        let make_button = |lbl: &str| {
            let btn = button(lbl);
            match &button_theme {
                Some(tc) => btn.theme_colors(tc.clone()),
                None => btn,
            }
        };
        let tc = &colors;
        let density = tc.density_scale;
        let pad_x = tc.padding * density;
        let pad_y = (tc.padding * 0.65).round() * density;

        let title_view = View::new()
            .text(&self.title)
            .truncate()
            .typography(tc.title_font)
            .text_color(tc.title_color)
            .with_style(|s| s.pointer_events(false));

        let title_block = if let Some(ref sub) = self.subtitle {
            let sub_view = View::new()
                .text(sub)
                .truncate()
                .typography(tc.body_font)
                .text_color(tc.body_color)
                .with_style(|s| s.pointer_events(false));
            View::new()
                .style(
                    Style::new()
                        .column()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .gap(Space::Px(2.0 * density)),
                )
                .children(vec![title_view, sub_view])
        } else {
            title_view.with_style(|s| s.flex_grow(1.0).min_width(0.0))
        };

        let mut header_children = vec![title_block];
        if let Some(trailing) = self.header_trailing {
            // Wrap in a non-shrinking container so `patch_subtree` on a bare
            // `component(...)` trailing view cannot strip `flex_shrink(0.0)`.
            header_children.push(
                View::new()
                    .style(Style::new().flex_shrink(0.0))
                    .child(trailing),
            );
        }
        let header = View::new()
            .key("dialog-shell-header")
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .width_percent(100.0)
                    .flex_shrink(0.0)
                    .padding_edges(
                        Space::Px(pad_y),
                        Space::Px(pad_x),
                        Space::Px(pad_y),
                        Space::Px(pad_x),
                    )
                    .gap(Space::Px(tc.button_gap * density)),
            )
            .children(header_children);

        let top_sep = divider()
            .color(tc.border_color)
            .build()
            .key("dialog-shell-top-sep");

        let cancel_btn = self.cancel_label.as_deref().map(|lbl| {
            let cb = self.on_cancel.clone();
            make_button(lbl)
                .variant(ButtonVariant::Ghost)
                .build()
                .on_click(move || {
                    if let Some(ref f) = cb {
                        f();
                    }
                })
        });

        let confirm_btn = self.confirm_label.as_deref().map(|lbl| {
            let cb = self.on_confirm.clone();
            let variant = if self.danger {
                ButtonVariant::Danger
            } else {
                ButtonVariant::Primary
            };
            make_button(lbl)
                .variant(variant)
                .disabled(self.confirm_disabled)
                .build()
                .on_click(move || {
                    if let Some(ref f) = cb {
                        f();
                    }
                })
        });

        let body_wrap = View::new()
            .key("dialog-shell-body")
            .style(
                Style::new()
                    .column()
                    .align(AlignItems::Stretch)
                    .width_percent(100.0)
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .min_height(0.0)
                    .overflow(Overflow::Hidden)
                    .padding(self.body_padding),
            )
            .child(self.body);

        let has_footer =
            self.footer_leading.is_some() || cancel_btn.is_some() || confirm_btn.is_some();

        let mut children = vec![header, top_sep, body_wrap];

        if has_footer {
            let bottom_sep = divider()
                .color(tc.border_color)
                .build()
                .key("dialog-shell-bottom-sep");

            let trailing_buttons: Vec<View> = match (cancel_btn, confirm_btn) {
                (Some(c), Some(ok)) => match tc.button_order {
                    ButtonOrder::ConfirmLeading => vec![ok, c],
                    ButtonOrder::ConfirmTrailing | ButtonOrder::Stacked => vec![c, ok],
                },
                (Some(c), None) => vec![c],
                (None, Some(ok)) => vec![ok],
                (None, None) => vec![],
            };

            let mut footer_children = Vec::new();
            if let Some(leading) = self.footer_leading {
                footer_children.push(leading);
            }
            footer_children.push(spacer().build());
            footer_children.extend(trailing_buttons);

            let footer = View::new()
                .key("dialog-shell-footer")
                .style(
                    Style::new()
                        .row()
                        .align(AlignItems::Center)
                        .width_percent(100.0)
                        .flex_shrink(0.0)
                        .padding_edges(
                            Space::Px(pad_y),
                            Space::Px(pad_x),
                            Space::Px(pad_y),
                            Space::Px(pad_x),
                        )
                        .gap(Space::Px(tc.button_gap * density)),
                )
                .children(footer_children);

            children.push(bottom_sep);
            children.push(footer);
        }

        let radius = if matches!(tc.control_shape, ControlShape::Sharp) {
            0.0
        } else {
            tc.control_shape
                .container_radius(tc.corner_radius)
                .max(tc.corner_radius)
        };

        let requested_width = (self.width.unwrap_or(tc.width) * density).round();
        let vp_w = crate::viewport().get().width;
        let width = if vp_w > 0.0 {
            requested_width.min((vp_w * 0.94).floor())
        } else {
            requested_width
        };
        let mut style = if let Some(mut material) = tc.material.clone() {
            if tc.border_width > 0.0 {
                material = material.border(tc.border_width, tc.border_color);
            }
            if tc.shadow > 0.0 {
                material = material.shadow(tc.shadow, tc.shadow_color, [0.0, tc.shadow / 4.0]);
            }
            Style::new()
                .column()
                .align(AlignItems::Stretch)
                .width(width)
                .background(Color::TRANSPARENT)
                .corner_radius(Radius::Px(radius))
                .overflow(Overflow::Hidden)
                .with_material(material)
        } else {
            let mut style = Style::new()
                .column()
                .align(AlignItems::Stretch)
                .width(width)
                .background(tc.background)
                .corner_radius(Radius::Px(radius))
                .overflow(Overflow::Hidden);

            if tc.border_width > 0.0 {
                style = style.border(tc.border_width, tc.border_color);
            }
            if tc.shadow > 0.0 {
                style = style.shadow(tc.shadow, tc.shadow_color, [0.0, tc.shadow / 4.0]);
            }
            style
        };
        style.max_width = lumina::Dimension::Percent(100.0);

        if let Some(h) = self.height {
            style = style.height((h * density).round());
        }

        View::new()
            .style(style)
            .children(children)
            .role(Role::Dialog)
            .label(&self.title)
    }
}

impl From<DialogShell> for View {
    fn from(shell: DialogShell) -> Self {
        shell.build()
    }
}

/// Creates a structured custom dialog shell with non-shrinking header, dividers,
/// bounded body, and themed footer actions.
///
/// # Example
///
/// ```ignore
/// let content = dialog_shell("Preferences", body)
///     .size(640.0, 480.0)
///     .cancel_label("Cancel")
///     .on_cancel(cancel)
///     .confirm_label("Save")
///     .on_confirm(save)
///     .build();
/// ```
pub fn dialog_shell(title: impl Into<String>, body: impl Into<View>) -> DialogShell {
    DialogShell::new(title, body)
}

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

    #[test]
    fn dialog_shell_preserves_chrome_around_tall_scroll_body() {
        use crate::widgets::scroll_view;
        use lumina::ViewTree;

        let tall_content = View::new().style(Style::new().height(3000.0).width_percent(100.0));
        // Deliberately omit `.fill()` to confirm fill-by-default works inside DialogShell.
        let scroller = scroll_view(tall_content).key_prefix("shell-test").build();
        let view = dialog_shell("Export", scroller)
            .size(640.0, 480.0)
            .cancel_label("Cancel")
            .confirm_label("Export")
            .build();

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");

        let (_, header) = tree.view_by_key("dialog-shell-header").expect("header");
        let (_, top_sep) = tree.view_by_key("dialog-shell-top-sep").expect("top sep");
        let (_, body) = tree.view_by_key("dialog-shell-body").expect("body");
        let (_, scroller_b) = tree
            .view_by_key("shell-test-scroll-viewport")
            .expect("scroller");
        let (_, bottom_sep) = tree
            .view_by_key("dialog-shell-bottom-sep")
            .expect("bottom sep");
        let (_, footer) = tree.view_by_key("dialog-shell-footer").expect("footer");

        assert!(
            top_sep.height >= 1.0,
            "top divider collapsed: {}",
            top_sep.height
        );
        assert!(
            bottom_sep.height >= 1.0,
            "bottom divider collapsed: {}",
            bottom_sep.height
        );
        assert!(header.y + header.height <= top_sep.y + 0.5);
        assert!(top_sep.y + top_sep.height <= body.y + 0.5);
        assert!(body.y + body.height <= bottom_sep.y + 0.5);
        assert!(bottom_sep.y + bottom_sep.height <= footer.y + 0.5);
        assert!(
            (scroller_b.height - body.height).abs() <= 1.0,
            "scroller ({}) should fill body ({})",
            scroller_b.height,
            body.height
        );
        assert!(
            footer.y + footer.height <= 480.5,
            "footer overflowed 480px dialog: bottom={}",
            footer.y + footer.height
        );
    }

    #[test]
    fn dialog_shell_header_trailing_does_not_shrink_against_long_title() {
        use lumina::ViewTree;

        let trailing = View::new()
            .key("header-seg")
            .style(Style::new().width(140.0).height(26.0));
        let view = dialog_shell(
            "Accessibility Audit Report with an Extraordinarily Long Title That Would Otherwise Crowding",
            View::new().style(Style::new().height(120.0)),
        )
        .size(420.0, 260.0)
        .header_trailing(trailing)
        .build();

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");

        let (_, seg_bounds) = tree.view_by_key("header-seg").expect("trailing");
        let (_, header_bounds) = tree.view_by_key("dialog-shell-header").expect("header");
        assert!(
            (seg_bounds.width - 140.0).abs() <= 0.5,
            "header_trailing must preserve its width, got {}",
            seg_bounds.width
        );
        assert!(
            seg_bounds.x + seg_bounds.width <= header_bounds.x + header_bounds.width + 0.5,
            "header_trailing must stay inside header right edge"
        );
    }

    #[test]
    fn dialog_shell_component_header_trailing_keeps_width_after_patch_subtree() {
        use lumina::{Signal, ViewTree};

        let rev = Signal::new(0_u32);
        let rev_for_comp = rev.clone();
        let view = dialog_shell(
            "Accessibility Audit Report with an Extraordinarily Long Title That Would Otherwise Crowd",
            View::new().style(Style::new().height(120.0)),
        )
        .size(420.0, 260.0)
        .header_trailing(crate::component("dlg-comp-trailing", move || {
            let n = rev_for_comp.get();
            View::new()
                .style(Style::new().width(140.0).height(26.0))
                .text(format!("Mode {n}"))
        }))
        .build();

        let mut tree = ViewTree::new(view).expect("tree");
        crate::component::sync_components(&tree);
        tree.compute_layout(800.0, 600.0).expect("initial layout");

        let (_, initial) = tree
            .view_by_key("dlg-comp-trailing")
            .expect("header trailing component");
        assert!(
            (initial.width - 140.0).abs() <= 0.5,
            "header_trailing component must preserve its 140px width, got {}",
            initial.width
        );

        rev.set(1);
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(patched, 1);
        tree.compute_layout(800.0, 600.0)
            .expect("post-patch layout");
        let (_, after_patch) = tree
            .view_by_key("dlg-comp-trailing")
            .expect("header trailing component after patch");
        assert_eq!(
            after_patch, initial,
            "patch_subtree must not allow DialogShell header_trailing component to shrink"
        );
    }
}
