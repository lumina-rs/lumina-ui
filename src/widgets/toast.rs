//! View-based toast notification widget.
//!
//! Provides a `toast()` function that creates a notification bar
//! with optional icon indicator and dismiss action.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{toast, ToastVariant};
//!
//! let view = toast("File saved successfully")
//!     .variant(ToastVariant::Success)
//!     .build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, EventResult, JustifyContent, PointerEvent, Position, Style, StyleOverride, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::icons::WidgetIcons;
use crate::theme::{ControlPlacement, IconButtonMetrics, ObsidianTheme, Theme, ThemeContext};
use crate::widgets::icon::{icon, IconSource};

// =============================================================================
// Toast Variant
// =============================================================================

/// Visual variant for toast notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastVariant {
    /// Neutral/informational toast.
    Info,
    /// Success confirmation toast.
    Success,
    /// Warning toast.
    Warning,
    /// Error/failure toast.
    Error,
}

impl Default for ToastVariant {
    fn default() -> Self {
        Self::Info
    }
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct ToastThemeColors {
    background: Color,
    text: Color,
    shadow: f32,
    shadow_color: Color,
    border: Color,

    // Semantic colors for variants
    info_accent: Color,
    success_accent: Color,
    warning_accent: Color,
    error_accent: Color,

    // Per-variant backgrounds (None = use base background)
    info_background: Option<Color>,
    success_background: Option<Color>,
    warning_background: Option<Color>,
    error_background: Option<Color>,

    // Dimensions
    min_height: f32,
    padding_horizontal: f32,
    padding_vertical: f32,
    corner_radius: f32,
    font_size: f32,
    font_family: String,
    max_width: f32,

    // Icon button metrics (for dismiss button)
    icon_button: IconButtonMetrics,

    // Dismiss placement
    dismiss_placement: ControlPlacement,
    dismiss_inset: f32,

    // Platform abstractions
    spring_response: f32,
    spring_damping: f32,
}

impl ToastThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let t = theme.toast();
        let motion = theme.motion_profile();

        Self {
            background: t.background.unwrap_or(colors.surface_elevated),
            text: t.text_color.unwrap_or(colors.text),
            shadow: t.shadow,
            shadow_color: t.shadow_color.unwrap_or(Color::from_linear_rgba(0.0, 0.0, 0.0, 0.15)),
            border: colors.border,

            info_accent: colors.primary,
            success_accent: colors.success,
            warning_accent: colors.warning,
            error_accent: colors.error,

            info_background: t.info_background,
            success_background: t.success_background,
            warning_background: t.warning_background,
            error_background: t.error_background,

            min_height: t.min_height,
            padding_horizontal: t.padding_horizontal,
            padding_vertical: t.padding_vertical,
            corner_radius: t.corner_radius,
            font_size: t.font_size,
            font_family: theme.font_family().to_string(),
            max_width: t.max_width,

            icon_button: theme.icon_button().clone(),

            dismiss_placement: t.dismiss_placement,
            dismiss_inset: t.dismiss_inset,

            spring_response: motion.spring_response,
            spring_damping: motion.spring_damping,
        }
    }
}

// =============================================================================
// Toast Builder
// =============================================================================

/// A toast notification builder that creates a `View` when finalized.
///
/// Use `toast(message)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct Toast {
    message: String,
    variant: ToastVariant,
    action_label: Option<String>,
    on_action: Option<Box<dyn Fn(&PointerEvent) -> EventResult + 'static>>,
    dismissible: bool,
    on_dismiss: Option<Box<dyn Fn(&PointerEvent) -> EventResult + 'static>>,
    colors: ToastThemeColors,
    icon: Option<IconSource>,
    widget_icons: Option<WidgetIcons>,
}

impl Toast {
    fn new(message: impl Into<String>) -> Self {
        let default_theme = ThemeContext::current_theme();
        Self {
            message: message.into(),
            variant: ToastVariant::Info,
            action_label: None,
            on_action: None,
            dismissible: false,
            on_dismiss: None,
            colors: ToastThemeColors::from_theme(&*default_theme),
            icon: None,
            widget_icons: default_theme.widget_icons(),
        }
    }

    /// Sets pre-loaded SVG icons for widget chrome (dismiss button).
    pub fn icons(mut self, icons: WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }

    /// Sets the theme for this toast.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = ToastThemeColors::from_theme(theme);
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = ToastThemeColors::from_theme(&ObsidianTheme::new());
        self
    }

    /// Sets the toast variant (Info, Success, Warning, Error).
    pub fn variant(mut self, variant: ToastVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Adds an action button label (e.g., "Undo", "Dismiss").
    pub fn action(mut self, label: impl Into<String>) -> Self {
        self.action_label = Some(label.into());
        self
    }

    /// Sets the callback for when the action button is clicked.
    pub fn on_action(mut self, handler: impl Fn(&PointerEvent) -> EventResult + 'static) -> Self {
        self.on_action = Some(Box::new(handler));
        self
    }

    /// Adds a dismiss (X) button to the toast.
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    /// Sets the callback for when the dismiss button is clicked.
    pub fn on_dismiss(mut self, handler: impl Fn(&PointerEvent) -> EventResult + 'static) -> Self {
        self.dismissible = true;
        self.on_dismiss = Some(Box::new(handler));
        self
    }

    /// Adds a leading icon to the toast, displayed after the accent bar.
    ///
    /// # Example
    ///
    /// ```ignore
    /// toast("Saved!")
    ///     .variant(ToastVariant::Success)
    ///     .icon(IconSource::glyph('✓'))
    ///     .build();
    /// ```
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Builds the toast `View`.
    pub fn build(self) -> View {
        let tc = &self.colors;

        let accent = match self.variant {
            ToastVariant::Info => tc.info_accent,
            ToastVariant::Success => tc.success_accent,
            ToastVariant::Warning => tc.warning_accent,
            ToastVariant::Error => tc.error_accent,
        };

        let background = match self.variant {
            ToastVariant::Info => tc
                .info_background
                .unwrap_or_else(|| tc.background.lerp(tc.info_accent, 0.08)),
            ToastVariant::Success => tc
                .success_background
                .unwrap_or_else(|| tc.background.lerp(tc.success_accent, 0.08)),
            ToastVariant::Warning => tc
                .warning_background
                .unwrap_or_else(|| tc.background.lerp(tc.warning_accent, 0.10)),
            ToastVariant::Error => tc
                .error_background
                .unwrap_or_else(|| tc.background.lerp(tc.error_accent, 0.08)),
        };

        // Left accent bar (decorative — pass pointer to toast container)
        let accent_bar = View::new().style(
            Style::new()
                .width(3.0)
                .height(tc.min_height - tc.padding_vertical * 2.0)
                .background(accent)
                .corner_radius(1.5)
                .pointer_events(false),
        );

        // Message text (decorative — pass pointer to toast container)
        let message_view = View::new()
            .text(&self.message)
            .font_size(tc.font_size)
            .line_height(tc.font_size * 1.5)
            .font_family(&tc.font_family)
            .text_color(tc.text)
            .style(Style::new().flex_grow(1.0).pointer_events(false));

        let mut children = vec![accent_bar];

        // Optional icon (between accent bar and message)
        if let Some(icon_source) = self.icon {
            let icon_view = icon(icon_source)
                .size(tc.font_size + 2.0)
                .color(accent)
                .build()
                .with_style(|s| s.pointer_events(false));
            children.push(icon_view);
        }

        children.push(message_view);

        // Optional action button
        if self.action_label.is_some() {
            let action_label = self.action_label.as_ref().unwrap();

            // Derive hover color: slightly transparent version of accent
            let hover_bg = Color::from_linear_rgba(accent.r, accent.g, accent.b, 0.12);

            let action_style = Style::new()
                .padding_left(8.0)
                .padding_right(8.0)
                .padding_top(4.0)
                .padding_bottom(4.0)
                .corner_radius(4.0)
                .cursor(CursorStyle::Pointer);

            let mut action_view = View::new()
                .text(action_label)
                .font_size(tc.font_size)
                .font_family(&tc.font_family)
                .text_color(accent)
                .style(action_style)
                .hover_style(StyleOverride::new().background(hover_bg))
                .transition(Transition::response(tc.spring_response, tc.spring_damping))
                .focusable(true)
                .tab_index(0);

            #[cfg(feature = "a11y")]
            {
                action_view = action_view
                    .role(Role::Button)
                    .label(action_label);
            }

            if let Some(handler) = self.on_action {
                action_view = action_view.on_click(handler);
            }

            children.push(action_view);
        }

        // Dismiss button (X)
        if self.dismissible {
            let ib = &tc.icon_button;
            let dismiss_hover = Color::from_linear_rgba(tc.text.r, tc.text.g, tc.text.b, ib.hover_opacity);
            let placement = tc.dismiss_placement;
            let inset = tc.dismiss_inset;

            let mut dismiss_style = Style::new()
                .size(ib.visual_size, ib.visual_size)
                .corner_radius(ib.corner_radius)
                .cursor(CursorStyle::Pointer);

            // Apply absolute positioning for non-inline placements
            if placement != ControlPlacement::Inline {
                dismiss_style = dismiss_style.position(Position::Absolute);
                dismiss_style = match placement {
                    ControlPlacement::Inline => unreachable!(),
                    ControlPlacement::TopStart => dismiss_style.top(inset).left(inset),
                    ControlPlacement::TopCenter => dismiss_style.top(inset).left_percent(0.5),
                    ControlPlacement::TopEnd => dismiss_style.top(inset).right(inset),
                    ControlPlacement::BottomStart => dismiss_style.bottom(inset).left(inset),
                    ControlPlacement::BottomCenter => dismiss_style.bottom(inset).left_percent(0.5),
                    ControlPlacement::BottomEnd => dismiss_style.bottom(inset).right(inset),
                };
            }

            let dismiss_source = if let Some(icons) = self.widget_icons {
                IconSource::Texture(icons.close)
            } else {
                IconSource::glyph('\u{2715}') // ✕ fallback
            };
            let dismiss_icon = icon(dismiss_source)
                .size(ib.glyph_size)
                .color(tc.text.with_alpha(0.4))
                .build()
                .with_style(|s| s.pointer_events(false));

            dismiss_style = dismiss_style
                .justify(JustifyContent::Center)
                .align(AlignItems::Center);

            let mut dismiss_view = View::new()
                .child(dismiss_icon)
                .style(dismiss_style)
                .hover_style(StyleOverride::new().background(dismiss_hover))
                .transition(Transition::response(tc.spring_response, tc.spring_damping))
                .focusable(true)
                .tab_index(0);

            #[cfg(feature = "a11y")]
            {
                dismiss_view = dismiss_view
                    .role(Role::Button)
                    .label("Dismiss");
            }

            if let Some(handler) = self.on_dismiss {
                dismiss_view = dismiss_view.on_click(handler);
            }

            children.push(dismiss_view);
        }

        // Toast container
        let toast_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .justify(JustifyContent::Start)
            .gap(12.0)
            .min_height(tc.min_height)
            .width(tc.max_width)
            .padding_left(tc.padding_horizontal)
            .padding_right(tc.padding_horizontal)
            .padding_top(tc.padding_vertical)
            .padding_bottom(tc.padding_vertical)
            .background(background)
            .border(1.0, tc.border)
            .corner_radius(tc.corner_radius)
            .shadow(tc.shadow, tc.shadow_color, [0.0, 4.0]);

        #[cfg(feature = "a11y")]
        let container = View::new()
            .style(toast_style)
            .children(children)
            .role(Role::Alert)
            .label(&self.message);

        #[cfg(not(feature = "a11y"))]
        let container = View::new()
            .style(toast_style)
            .children(children);

        container
    }
}

impl From<Toast> for View {
    fn from(toast: Toast) -> Self {
        toast.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a toast notification with the given message.
///
/// Returns a `Toast` builder that can be configured and converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::{toast, ToastVariant};
///
/// // Simple info toast
/// let view = toast("Processing complete").build();
///
/// // Success toast with action
/// let view = toast("File saved")
///     .variant(ToastVariant::Success)
///     .action("Undo")
///     .build();
///
/// // Dismissible error toast
/// let view = toast("Upload failed")
///     .variant(ToastVariant::Error)
///     .dismissible(true)
///     .build();
/// ```
pub fn toast(message: impl Into<String>) -> Toast {
    Toast::new(message)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{FrostedTheme, ObsidianTheme};

    #[test]
    fn toast_creates_view() {
        let view = toast("Hello").build();
        let _ = view.id();
    }

    #[test]
    fn toast_variants() {
        let _ = toast("Info").variant(ToastVariant::Info).build();
        let _ = toast("Success").variant(ToastVariant::Success).build();
        let _ = toast("Warning").variant(ToastVariant::Warning).build();
        let _ = toast("Error").variant(ToastVariant::Error).build();
    }

    #[test]
    fn toast_with_action() {
        let view = toast("Deleted")
            .variant(ToastVariant::Success)
            .action("Undo")
            .build();
        let _ = view.id();
    }

    #[test]
    fn toast_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = toast("Dark toast").theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn toast_dark_convenience() {
        let view = toast("Dark toast").dark().build();
        let _ = view.id();
    }

    #[test]
    fn toast_converts_to_view() {
        let _view: View = toast("Convert").into();
    }

    #[test]
    fn toast_default_variant() {
        assert_eq!(ToastVariant::default(), ToastVariant::Info);
    }

    #[test]
    fn toast_theme_colors_differ() {
        let frosted = FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = ToastThemeColors::from_theme(&frosted);
        let dark = ToastThemeColors::from_theme(&obsidian);

        let light_lum = 0.2126 * light.background.r + 0.7152 * light.background.g + 0.0722 * light.background.b;
        let dark_lum = 0.2126 * dark.background.r + 0.7152 * dark.background.g + 0.0722 * dark.background.b;
        assert!(light_lum > dark_lum, "Light bg should be brighter");
    }

    #[test]
    fn toast_dismissible() {
        let view = toast("Dismissible")
            .dismissible(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn toast_with_dismiss_handler() {
        let view = toast("With handler")
            .on_dismiss(|_| EventResult::Consume)
            .build();
        let _ = view.id();
    }

    #[test]
    fn toast_with_icon() {
        let view = toast("Saved!")
            .variant(ToastVariant::Success)
            .icon(IconSource::glyph('✓'))
            .build();
        // Should have 3 children: accent_bar, icon, message
        assert_eq!(view.child_views().len(), 3);
    }

    #[test]
    fn toast_without_icon() {
        let view = toast("Info").build();
        // Should have 2 children: accent_bar, message
        assert_eq!(view.child_views().len(), 2);
    }
}
