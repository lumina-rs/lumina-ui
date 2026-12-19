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

use std::rc::Rc;

use lumina::api::shortcuts::Key;
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, KeyEvent, Material, Position,
    Radius, Space, Style, StyleOverride, View,
};

use lumina::{Live, Role};

use crate::icons::WidgetIcons;
use crate::theme::{
    ControlPlacement, FocusRingTheme, IconButtonMetrics, StyledText, TextMetrics, Theme,
    ThemeContext,
};
use crate::widgets::focus::focus_on_itself;
use crate::widgets::icon::{IconSource, icon};

// =============================================================================
// Toast Variant
// =============================================================================

/// Visual variant for toast notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ToastVariant {
    /// Neutral/informational toast.
    #[default]
    Info,
    /// Success confirmation toast.
    Success,
    /// Warning toast.
    Warning,
    /// Error/failure toast.
    Error,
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
    border_width: f32,
    material: Option<Material>,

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
    font: TextMetrics,
    max_width: f32,

    // Icon button metrics (for dismiss button)
    icon_button: IconButtonMetrics,

    // Dismiss placement
    dismiss_placement: ControlPlacement,
    dismiss_inset: f32,

    // Focus indicator of the action and dismiss buttons
    focus: FocusRingTheme,
}

impl ToastThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.toast().debug_validate();
        let colors = theme.colors();
        let t = theme.toast();

        Self {
            background: t.background.unwrap_or(colors.surface_elevated),
            text: t.text_color.unwrap_or(colors.text),
            shadow: t.shadow,
            shadow_color: t.shadow_color.unwrap_or(Color::srgba(0.0, 0.0, 0.0, 0.15)),
            border: colors.border,
            border_width: t.border_width,
            material: t.material.clone(),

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
            font: theme.text_style(t.text),
            max_width: t.max_width,

            icon_button: theme.icon_button().clone(),

            dismiss_placement: t.dismiss_placement,
            dismiss_inset: t.dismiss_inset,

            focus: theme.focus_ring().clone(),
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
    pub(crate) variant: ToastVariant,
    action_label: Option<String>,
    on_action: Option<Box<dyn Fn() + 'static>>,
    dismissible: bool,
    on_dismiss: Option<Box<dyn Fn() + 'static>>,
    colors: Option<ToastThemeColors>,
    icon: Option<IconSource>,
    widget_icons: Option<WidgetIcons>,
}

/// Everything [`Toast::assemble`] needs to lay out one card, independent of
/// whether the builder was consumed ([`Toast::build`]) or borrowed for a
/// repeatable per-frame build ([`Toast::build_hosted`]).
struct CardSpec {
    colors: ToastThemeColors,
    message: String,
    variant: ToastVariant,
    icon: Option<IconSource>,
    widget_icons: Option<WidgetIcons>,
    action_label: Option<String>,
    on_action: Option<Box<dyn Fn() + 'static>>,
    dismissible: bool,
    /// Runs when the card is dismissed: by its ✕, where `dismissible` shows
    /// one, and by Escape while one of its buttons has keyboard focus.
    on_dismiss: Option<Rc<dyn Fn() + 'static>>,
    /// Stable key prefix for the card's interactive children (`{prefix}-action`,
    /// `{prefix}-dismiss`). Hosted cards set this to the toast's id key so
    /// pointer state survives the resolver's per-frame overlay rebuilds;
    /// standalone cards leave it `None` and rely on auto-keys.
    key_prefix: Option<String>,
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
            colors: None,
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
        self.colors = Some(ToastThemeColors::from_theme(theme));
        self.widget_icons = theme.widget_icons();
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
    pub fn on_action(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_action = Some(Box::new(handler));
        self
    }

    /// Adds a dismiss (X) button to the toast.
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    /// Sets the callback for when the dismiss button is clicked.
    pub fn on_dismiss(mut self, handler: impl Fn() + 'static) -> Self {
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
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| ToastThemeColors::from_theme(&*ThemeContext::current_theme()));
        Self::assemble(CardSpec {
            colors,
            message: self.message,
            variant: self.variant,
            icon: self.icon,
            widget_icons: self.widget_icons,
            action_label: self.action_label,
            on_action: self.on_action,
            dismissible: self.dismissible,
            on_dismiss: self.on_dismiss.map(Rc::from),
            key_prefix: None,
        })
    }

    /// Builds the card for a [`ToastHost`](crate::widgets::ToastHost), chaining
    /// the host's dismissal into the interactive affordances:
    ///
    /// - the ✕ button dismisses through the host *first*, then fires the
    ///   user's `.on_dismiss`;
    /// - the action button fires the user's `.on_action`, then dismisses (an
    ///   acted-on toast is done).
    ///
    /// Unlike [`build`](Self::build), this borrows the toast so the overlay
    /// resolver can rebuild the card every frame. `force_dismissible` renders
    /// the ✕ even when the builder didn't ask for it (sticky toasts must
    /// always be dismissible).
    #[cfg(feature = "toast")]
    pub(crate) fn build_hosted(
        toast: &Rc<Self>,
        on_leave: Rc<dyn Fn()>,
        force_dismissible: bool,
        key_prefix: &str,
    ) -> View {
        let colors = toast
            .colors
            .clone()
            .unwrap_or_else(|| ToastThemeColors::from_theme(&*ThemeContext::current_theme()));

        let on_action: Option<Box<dyn Fn() + 'static>> = toast.action_label.as_ref().map(|_| {
            let toast = Rc::clone(toast);
            let leave = Rc::clone(&on_leave);
            Box::new(move || {
                if let Some(action) = &toast.on_action {
                    action();
                }
                leave();
            }) as Box<dyn Fn() + 'static>
        });

        let dismissible = toast.dismissible || force_dismissible;
        let on_dismiss: Rc<dyn Fn() + 'static> = {
            let toast = Rc::clone(toast);
            let leave = Rc::clone(&on_leave);
            Rc::new(move || {
                leave();
                if let Some(dismiss) = &toast.on_dismiss {
                    dismiss();
                }
            })
        };

        Self::assemble(CardSpec {
            colors,
            message: toast.message.clone(),
            variant: toast.variant,
            icon: toast.icon,
            widget_icons: toast.widget_icons,
            action_label: toast.action_label.clone(),
            on_action,
            dismissible,
            on_dismiss: Some(on_dismiss),
            key_prefix: Some(key_prefix.to_string()),
        })
    }

    /// The keys of the buttons [`build_hosted`](Self::build_hosted) gives this
    /// toast's card, in the order Tab reaches them.
    #[cfg(feature = "toast")]
    pub(crate) fn hosted_stops(&self, force_dismissible: bool, key_prefix: &str) -> Vec<String> {
        let action = self
            .action_label
            .is_some()
            .then(|| format!("{key_prefix}-action"));
        let dismiss =
            (self.dismissible || force_dismissible).then(|| format!("{key_prefix}-dismiss"));
        action.into_iter().chain(dismiss).collect()
    }

    /// Lays out one toast card from a [`CardSpec`] — the shared back half of
    /// [`build`](Self::build) and [`build_hosted`](Self::build_hosted).
    fn assemble(spec: CardSpec) -> View {
        let tc = &spec.colors;

        let accent = match spec.variant {
            ToastVariant::Info => tc.info_accent,
            ToastVariant::Success => tc.success_accent,
            ToastVariant::Warning => tc.warning_accent,
            ToastVariant::Error => tc.error_accent,
        };

        let background = match spec.variant {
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
                .corner_radius(Radius::Px(1.5))
                .pointer_events(false),
        );

        // Message text (decorative — pass pointer to toast container).
        // It grows into the card's remaining width and wraps there; sized to
        // its one-line width instead, a long message would push the
        // action/dismiss affordances out past the card edge.
        let message_view = View::new()
            .text(&spec.message)
            .typography(tc.font)
            .text_color(tc.text)
            .style(Style::new().flex_grow(1.0).pointer_events(false));

        let mut children = vec![accent_bar];

        // Optional icon (between accent bar and message)
        if let Some(icon_source) = spec.icon {
            let icon_view = icon(icon_source)
                .size(tc.font.size + 2.0)
                .color(accent)
                .build()
                .with_style(|s| s.pointer_events(false));
            children.push(icon_view);
        }

        children.push(message_view);

        // Optional action button
        if let Some(action_label) = &spec.action_label {
            // Derive hover color: slightly transparent version of accent
            let hover_bg = accent.with_alpha(0.12);

            let action_style = Style::new()
                .padding_inline(Space::Px(8.0))
                .padding_top(Space::Px(4.0))
                .padding_bottom(Space::Px(4.0))
                .corner_radius(Radius::Px(4.0))
                .cursor(CursorStyle::Pointer);

            let mut action_view = View::new()
                .text(action_label)
                .truncate()
                .typography(tc.font)
                .text_color(accent)
                .style(action_style)
                .hover_style(StyleOverride::new().background(hover_bg))
                .focusable(true)
                .tab_index(0);
            action_view = focused(action_view, &tc.focus);

            if let Some(prefix) = &spec.key_prefix {
                action_view = action_view.key(format!("{prefix}-action"));
            }

            {
                action_view = action_view.role(Role::Button).label(action_label);
            }

            if let Some(handler) = spec.on_action {
                action_view = action_view.on_click(handler);
            }

            children.push(action_view);
        }

        // Dismiss button (X)
        if spec.dismissible {
            let ib = &tc.icon_button;
            let dismiss_hover = tc.text.with_alpha(ib.hover_opacity);
            let placement = tc.dismiss_placement;
            let inset = tc.dismiss_inset;

            let mut dismiss_style = Style::new()
                .size(ib.visual_size, ib.visual_size)
                .corner_radius(Radius::Px(ib.corner_radius))
                .cursor(CursorStyle::Pointer);

            // Apply absolute positioning for non-inline placements
            if placement != ControlPlacement::Inline {
                dismiss_style = dismiss_style.position(Position::Absolute);
                dismiss_style = match placement {
                    ControlPlacement::Inline => unreachable!(),
                    ControlPlacement::TopStart => {
                        dismiss_style.top(inset).inset_inline_start(inset)
                    }
                    ControlPlacement::TopCenter => dismiss_style.top(inset).left_percent(0.5),
                    ControlPlacement::TopEnd => dismiss_style.top(inset).inset_inline_end(inset),
                    ControlPlacement::BottomStart => {
                        dismiss_style.bottom(inset).inset_inline_start(inset)
                    }
                    ControlPlacement::BottomCenter => dismiss_style.bottom(inset).left_percent(0.5),
                    ControlPlacement::BottomEnd => {
                        dismiss_style.bottom(inset).inset_inline_end(inset)
                    }
                };
            }

            let dismiss_source = WidgetIcons::resolve(spec.widget_icons, |i| i.close, '\u{2715}');
            // Sized to the card's own type scale rather than the generic
            // icon-button glyph size (11px reads lost beside the toast's
            // body text and full-strength action label).
            let dismiss_icon = icon(dismiss_source)
                .size(tc.font.size)
                .color(tc.text.with_alpha(0.55))
                .build()
                .with_style(|s| s.pointer_events(false));

            dismiss_style = dismiss_style
                .justify(JustifyContent::Center)
                .align(AlignItems::Center);

            let mut dismiss_view = View::new()
                .child(dismiss_icon)
                .style(dismiss_style)
                .hover_style(StyleOverride::new().background(dismiss_hover))
                .focusable(true)
                .tab_index(0);
            dismiss_view = focused(dismiss_view, &tc.focus);

            if let Some(prefix) = &spec.key_prefix {
                dismiss_view = dismiss_view.key(format!("{prefix}-dismiss"));
            }

            {
                dismiss_view = dismiss_view.role(Role::Button).label("Dismiss");
            }

            if let Some(dismiss) = spec.on_dismiss.clone() {
                dismiss_view = dismiss_view.on_click(move || dismiss());
            }

            children.push(dismiss_view);
        }

        // Toast container
        let base_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .justify(JustifyContent::Start)
            .gap(Space::Px(12.0))
            .min_height(tc.min_height)
            .width(tc.max_width)
            .padding_inline(Space::Px(tc.padding_horizontal))
            .padding_top(Space::Px(tc.padding_vertical))
            .padding_bottom(Space::Px(tc.padding_vertical))
            .corner_radius(Radius::Px(tc.corner_radius));

        let toast_style = if let Some(mut material) = tc.material.clone() {
            if tc.border_width > 0.0 {
                material = material.border(tc.border_width, tc.border);
            }
            if tc.shadow > 0.0 {
                material = material.shadow(tc.shadow, tc.shadow_color, [0.0, tc.shadow / 3.0]);
            }
            base_style
                .background(Color::TRANSPARENT)
                .with_material(material)
        } else {
            let mut s = base_style.background(background).shadow(
                tc.shadow,
                tc.shadow_color,
                [0.0, tc.shadow / 3.0],
            );
            if tc.border_width > 0.0 {
                s = s.border(tc.border_width, tc.border);
            }
            s
        };

        let mut card = View::new().style(toast_style).children(children);
        if let Some(dismiss) = spec.on_dismiss {
            // Escape reaches the card from whichever of its buttons has
            // keyboard focus. The card hears keys and is no stop itself.
            card = card
                .on_key_down(move |event: &KeyEvent| match event.key() {
                    Some(Key::Escape) if matches!(event, KeyEvent::Down { .. }) => {
                        dismiss();
                        EventResult::Consume
                    }
                    _ => EventResult::Propagate,
                })
                .focusable(false);
        }
        let (role, live) = match spec.variant {
            ToastVariant::Error => (Role::Alert, Live::Assertive),
            _ => (Role::Status, Live::Polite),
        };
        card.role(role)
            .label(&spec.message)
            // Announce arrivals without stealing focus: polite status updates
            // for info/success/warning, assertive alert for errors.
            .live(live)
    }
}

/// Gives a toast's button the theme's focus indicator while it has keyboard
/// focus.
fn focused(button: View, focus: &FocusRingTheme) -> View {
    focus_on_itself(button, focus.style, focus.width, focus.color, focus.offset)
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
    fn toast_with_dark_theme_scope() {
        let view = crate::theme::with_dark_theme(|| toast("Dark toast").build());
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

        let light_lum = light.background.luminance();
        let dark_lum = dark.background.luminance();
        assert!(light_lum > dark_lum, "Light bg should be brighter");
    }

    #[test]
    fn toast_dismissible() {
        let view = toast("Dismissible").dismissible(true).build();
        let _ = view.id();
    }

    #[test]
    fn toast_with_dismiss_handler() {
        let view = toast("With handler").on_dismiss(|| {}).build();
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

    // =========================================================================
    // build_hosted: the host's dismiss chained around the user's callbacks
    // =========================================================================

    mod hosted {
        use super::*;
        use lumina::layout::TextMeasurer;
        use lumina::{InteractionContext, PointerEvent, PointerEventKind, ViewTree};
        use std::cell::RefCell;

        struct MockMeasurer;
        impl TextMeasurer for MockMeasurer {
            fn measure_text(
                &mut self,
                text: &str,
                font_size: f32,
                line_height: f32,
                _max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                (text.len() as f32 * font_size * 0.6, line_height)
            }
        }

        /// Shared call-order log the wrapped callbacks append to.
        type CallLog = Rc<RefCell<Vec<&'static str>>>;

        fn log_entry(log: &CallLog, entry: &'static str) -> impl Fn() + 'static {
            let log = Rc::clone(log);
            move || log.borrow_mut().push(entry)
        }

        /// Lays out a hosted card and clicks the center of the child keyed
        /// `key` through real event dispatch (Down + Up).
        fn click_key(card: lumina::View, key: &str) {
            let mut tree = ViewTree::new(card).expect("tree");
            let mut measurer = MockMeasurer;
            tree.compute_layout_with_text(600.0, 200.0, &mut measurer)
                .expect("layout");
            let id = tree
                .find_view_by_key(key)
                .unwrap_or_else(|| panic!("no view keyed {key:?}"));
            let bounds = tree.get_bounds(id).expect("bounds");
            let (cx, cy) = (
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            );
            let mut state = InteractionContext::new();
            tree.handle_pointer_event(
                &mut state,
                PointerEvent::new(cx, cy),
                PointerEventKind::Down,
            );
            tree.handle_pointer_event(&mut state, PointerEvent::new(cx, cy), PointerEventKind::Up);
        }

        #[test]
        fn action_fires_user_callback_then_dismisses() {
            let log: CallLog = Rc::new(RefCell::new(Vec::new()));
            let t = Rc::new(
                toast("Deleted")
                    .action("Undo")
                    .on_action(log_entry(&log, "user-action")),
            );
            let card =
                Toast::build_hosted(&t, Rc::new(log_entry(&log, "host-dismiss")), false, "t");

            click_key(card, "t-action");

            assert_eq!(
                *log.borrow(),
                vec!["user-action", "host-dismiss"],
                "action fires the user's callback, then dismisses through the host"
            );
        }

        #[test]
        fn dismiss_button_leaves_through_the_host_before_the_user_callback() {
            let log: CallLog = Rc::new(RefCell::new(Vec::new()));
            let t = Rc::new(toast("Saved").on_dismiss(log_entry(&log, "user-dismiss")));
            let card =
                Toast::build_hosted(&t, Rc::new(log_entry(&log, "host-dismiss")), false, "t");

            click_key(card, "t-dismiss");

            assert_eq!(
                *log.borrow(),
                vec!["host-dismiss", "user-dismiss"],
                "✕ dismisses through the host first, then fires the user's on_dismiss"
            );
        }

        #[test]
        fn force_dismissible_renders_the_dismiss_button() {
            // A sticky toast whose builder never asked for ✕ still gets one,
            // and it dismisses through the host (no user callback to fire).
            let log: CallLog = Rc::new(RefCell::new(Vec::new()));
            let t = Rc::new(toast("Pinned"));
            let card = Toast::build_hosted(&t, Rc::new(log_entry(&log, "host-dismiss")), true, "t");

            click_key(card, "t-dismiss");

            assert_eq!(*log.borrow(), vec!["host-dismiss"]);
        }

        #[test]
        fn hosted_card_builds_repeatedly_from_the_same_toast() {
            // The resolver rebuilds the card every frame from the shared Rc.
            let t = Rc::new(toast("Frame").action("Undo").on_action(|| {}));
            let leave: Rc<dyn Fn()> = Rc::new(|| {});
            let first = Toast::build_hosted(&t, Rc::clone(&leave), false, "t");
            let second = Toast::build_hosted(&t, leave, false, "t");
            assert_eq!(first.child_views().len(), second.child_views().len());
        }

        #[test]
        fn action_without_user_callback_still_dismisses() {
            let log: CallLog = Rc::new(RefCell::new(Vec::new()));
            let t = Rc::new(toast("Done").action("OK"));
            let card =
                Toast::build_hosted(&t, Rc::new(log_entry(&log, "host-dismiss")), false, "t");

            click_key(card, "t-action");

            assert_eq!(*log.borrow(), vec!["host-dismiss"]);
        }
    }
}
