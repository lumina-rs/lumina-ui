//! Disclosure group: a header that shows or hides a section of content.
//!
//! The open/closed state is a constructor argument. [`disclosure_group`]
//! takes a `Signal<bool>` and toggles it on click, Enter, or Space;
//! [`disclosure_group_static`] renders a fixed state for goldens and
//! previews and has nothing to activate.
//!
//! The body is a closure, not a view, so a collapsed group never builds
//! content it will not show. An inspector with a dozen groups stays as
//! cheap as the groups that are open.
//!
//! # Example
//!
//! ```ignore
//! use lumina::Signal;
//! use lumina_ui::widgets::disclosure_group;
//!
//! let advanced_open = Signal::new(false);
//! let view = disclosure_group("Advanced", &advanced_open, || advanced_form())
//!     .build();
//! ```

use lumina::{
    AlignItems, Color, CursorStyle, Position, Role, Signal, Style, StyleOverride, Transition, View,
};

use crate::icons::WidgetIcons;
use crate::theme::{
    FocusIndicatorStyle, InteractionFeedback, StyledText, TextStyle, TextTier, Theme, ThemeContext,
};
use crate::widgets::icon::{IconSource, icon};

// =============================================================================
// Theme Colors
// =============================================================================

/// Theme values resolved once per build.
struct DisclosureThemeColors {
    text: Color,
    text_disabled: Color,
    chevron: Color,
    hover_bg: Color,
    font: TextStyle,
    font_family: String,
    /// Gap between chevron and title.
    gap: f32,
    /// Gap between header and body.
    body_gap: f32,
    header_padding_v: f32,
    header_padding_h: f32,
    header_radius: f32,
    widget_icons: Option<WidgetIcons>,

    interaction_feedback: InteractionFeedback,
    density_scale: f32,
    spring_response: f32,
    spring_damping: f32,

    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl DisclosureThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let spacing = theme.spacing();
        let focus = theme.focus_ring();
        let motion = theme.motion_profile();

        Self {
            text: colors.text,
            text_disabled: colors.text_secondary,
            chevron: colors.text_secondary,
            hover_bg: colors.hover_overlay,
            font: theme.text_style(TextTier::Subheading),
            font_family: theme.font_family().to_string(),
            gap: spacing.xs,
            body_gap: spacing.sm,
            header_padding_v: spacing.xs,
            header_padding_h: spacing.xs,
            header_radius: theme.radii().sm,
            widget_icons: theme.widget_icons(),

            interaction_feedback: theme.interaction_feedback(),
            density_scale: theme.density().scale,
            spring_response: motion.spring_response,
            spring_damping: motion.spring_damping,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
        }
    }
}

// =============================================================================
// Builder
// =============================================================================

/// A disclosure group builder that creates a `View` when finalized.
///
/// Construct with [`disclosure_group`] or [`disclosure_group_static`].
pub struct DisclosureGroup {
    title: String,
    expanded: bool,
    expanded_signal: Option<Signal<bool>>,
    body: Box<dyn FnOnce() -> View>,
    colors: Option<DisclosureThemeColors>,
    disabled: bool,
    focused: bool,
}

impl DisclosureGroup {
    fn new(title: &str, expanded: bool, body: impl FnOnce() -> View + 'static) -> Self {
        Self {
            title: title.to_string(),
            expanded,
            expanded_signal: None,
            body: Box::new(body),
            colors: None,
            disabled: false,
            focused: false,
        }
    }

    /// Sets the theme for this group.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(DisclosureThemeColors::from_theme(theme));
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = Some(DisclosureThemeColors::from_theme(
            &*ThemeContext::current_dark(),
        ));
        self
    }

    /// Disables the header: it keeps its current state and stops responding
    /// to pointer and keyboard input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the focus indicator regardless of real focus, for golden tests
    /// and previews.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Builds the view: a header row, and the body beneath it when open.
    pub fn build(mut self) -> View {
        let tc = self
            .colors
            .take()
            .unwrap_or_else(|| DisclosureThemeColors::from_theme(&*ThemeContext::current_theme()));
        let density = tc.density_scale;
        let is_open = self.expanded;

        let chevron_source = match (tc.widget_icons, is_open) {
            (Some(icons), true) => icons.disclosure_down,
            (Some(icons), false) => icons.disclosure_right,
            (None, true) => IconSource::glyph('\u{25BE}'),
            (None, false) => IconSource::glyph('\u{25B8}'),
        };
        let chevron_color = if self.disabled {
            tc.text_disabled
        } else {
            tc.chevron
        };
        // A fixed slot keeps titles aligned when sibling groups mix glyph
        // and SVG chevrons.
        let slot = tc.font.size;
        let chevron = icon(chevron_source)
            .size(tc.font.size)
            .color(chevron_color)
            .build()
            .with_style(move |s| s.width(slot).pointer_events(false));

        let title_color = if self.disabled {
            tc.text_disabled
        } else {
            tc.text
        };
        let title = View::new()
            .text(&self.title)
            .typography(tc.font)
            .font_family(&tc.font_family)
            .text_color(title_color)
            .with_style(|s| s.pointer_events(false));

        let mut header_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .gap(tc.gap * density)
            .padding_vh(tc.header_padding_v * density, tc.header_padding_h * density)
            .corner_radius(tc.header_radius);
        if !self.disabled {
            header_style = header_style.cursor(CursorStyle::Pointer);
        }

        let mut header = View::new()
            .style(header_style)
            .children(vec![chevron, title])
            .role(Role::DisclosureTriangle)
            .label(&self.title)
            .a11y_expanded(is_open)
            .a11y_disabled(self.disabled);

        if !self.disabled {
            let mut pressed_override = StyleOverride::new()
                .background(tc.hover_bg)
                .brightness(-0.06);
            match tc.interaction_feedback {
                InteractionFeedback::Scale { factor } => {
                    pressed_override = pressed_override.scale(factor);
                }
                InteractionFeedback::Ripple => {
                    header = header.ripple(tc.text.with_alpha(0.12));
                }
                InteractionFeedback::Reveal => {
                    header = header.reveal_highlight(tc.text.with_alpha(0.08));
                }
                InteractionFeedback::Tint | InteractionFeedback::None => {}
            }

            // Underline focus has no override form; it is drawn as a child
            // for the static `.focused(true)` case only, as button does.
            let focused_override = match tc.focus_style {
                FocusIndicatorStyle::Ring => StyleOverride::new()
                    .outline(tc.focus_width, tc.focus_color)
                    .outline_offset(tc.focus_offset),
                FocusIndicatorStyle::Underline => StyleOverride::new(),
            };

            header = header
                .focusable(true)
                .hover_style(StyleOverride::new().background(tc.hover_bg))
                .pressed_style(pressed_override)
                .focused_style(focused_override)
                .transition(Transition::response(tc.spring_response, tc.spring_damping));

            if let Some(signal) = self.expanded_signal.take() {
                header = header.on_click(move || signal.set(!signal.get_untracked()));
            }
        }

        if self.focused && !self.disabled {
            header = header.child(focus_indicator(&tc));
        }

        if !is_open {
            return header;
        }

        // The body shares the chevron's left edge: the header's horizontal
        // padding exists for its hover and focus shapes, not for layout.
        let body = (self.body)().with_style(move |s| s.padding_left(tc.header_padding_h * density));
        View::new()
            .style(Style::new().column().gap(tc.body_gap * density))
            .children(vec![header, body])
    }
}

/// The focus indicator for the static `.focused(true)` case, as an
/// absolutely positioned child covering the header.
fn focus_indicator(tc: &DisclosureThemeColors) -> View {
    let style = match tc.focus_style {
        FocusIndicatorStyle::Ring => {
            let offset = tc.focus_offset;
            Style::new()
                .position(Position::Absolute)
                .top(-offset)
                .left(-offset)
                .right(-offset)
                .bottom(-offset)
                .corner_radius(tc.header_radius + offset)
                .border(tc.focus_width, tc.focus_color)
                .background(Color::TRANSPARENT)
        }
        FocusIndicatorStyle::Underline => Style::new()
            .position(Position::Absolute)
            .left(0.0)
            .right(0.0)
            .bottom(0.0)
            .height(tc.focus_width)
            .background(tc.focus_color),
    };
    View::new()
        .style(style.pointer_events(false))
        .a11y_hidden(true)
}

impl From<DisclosureGroup> for View {
    fn from(group: DisclosureGroup) -> Self {
        group.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a disclosure group bound to an open/closed signal.
///
/// Clicking the header, or pressing Enter or Space while it has focus,
/// flips the signal. `body` runs only while the group is open.
///
/// # Example
///
/// ```ignore
/// use lumina::Signal;
/// use lumina_ui::widgets::disclosure_group;
///
/// let open = Signal::new(true);
/// let view = disclosure_group("Shape Styling", &open, || styling_fields())
///     .build();
/// ```
pub fn disclosure_group(
    title: &str,
    expanded: &Signal<bool>,
    body: impl FnOnce() -> View + 'static,
) -> DisclosureGroup {
    // A tracked read: the reactive scope building this group must rebuild
    // when the header toggles the signal.
    let mut group = DisclosureGroup::new(title, expanded.get(), body);
    group.expanded_signal = Some(expanded.clone());
    group
}

/// Creates a disclosure group with a fixed state and no interaction.
///
/// Use for golden tests and previews.
pub fn disclosure_group_static(
    title: &str,
    expanded: bool,
    body: impl FnOnce() -> View + 'static,
) -> DisclosureGroup {
    DisclosureGroup::new(title, expanded, body)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{FrostedTheme, ObsidianTheme};
    use std::cell::Cell;
    use std::rc::Rc;

    fn body() -> View {
        View::new().text("Body")
    }

    #[test]
    fn collapsed_group_is_only_the_header() {
        let view = disclosure_group_static("Advanced", false, body).build();
        assert_eq!(view.a11y().role, Role::DisclosureTriangle);
        assert_eq!(view.a11y().label.as_deref(), Some("Advanced"));
        assert_eq!(view.a11y().expanded, Some(false));
    }

    #[test]
    fn expanded_group_wraps_header_and_body() {
        let view = disclosure_group_static("Advanced", true, body).build();
        let children = view.child_views();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].a11y().role, Role::DisclosureTriangle);
        assert_eq!(children[0].a11y().expanded, Some(true));
    }

    #[test]
    fn collapsed_group_never_builds_its_body() {
        let built = Rc::new(Cell::new(false));
        let flag = built.clone();
        let _ = disclosure_group_static("Advanced", false, move || {
            flag.set(true);
            body()
        })
        .build();
        assert!(!built.get(), "collapsed body closure must not run");

        let flag = built.clone();
        let _ = disclosure_group_static("Advanced", true, move || {
            flag.set(true);
            body()
        })
        .build();
        assert!(built.get(), "open body closure must run");
    }

    #[test]
    fn interactive_group_reads_its_signal() {
        let open = Signal::new(true);
        let view = disclosure_group("Advanced", &open, body).build();
        assert_eq!(view.child_views().len(), 2);

        open.set(false);
        let view = disclosure_group("Advanced", &open, body).build();
        assert_eq!(view.a11y().expanded, Some(false));
    }

    #[test]
    fn disabled_header_reports_disabled() {
        let open = Signal::new(false);
        let view = disclosure_group("Advanced", &open, body)
            .disabled(true)
            .build();
        assert!(view.a11y().disabled);
    }

    #[test]
    fn focused_adds_an_indicator_child() {
        let plain = disclosure_group_static("Advanced", false, body).build();
        let focused = disclosure_group_static("Advanced", false, body)
            .focused(true)
            .build();
        assert_eq!(focused.child_views().len(), plain.child_views().len() + 1);
    }

    #[test]
    fn disabled_suppresses_focus_indicator() {
        let view = disclosure_group_static("Advanced", false, body)
            .disabled(true)
            .focused(true)
            .build();
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn tab_focuses_the_header_and_space_or_enter_toggles_it() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, ViewTree};

        let open = Signal::new(false);
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(disclosure_group("Advanced", &open, body).build());
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let mut state = InteractionContext::new();

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert!(state.focused().is_some(), "Tab must reach the header");

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Space, Modifiers::default()));
        assert!(open.get_untracked(), "Space opens the group");

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Enter, Modifiers::default()));
        assert!(!open.get_untracked(), "Enter closes it again");
    }

    #[test]
    fn disabled_header_is_not_focusable() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, ViewTree};

        let open = Signal::new(false);
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(
                disclosure_group("Advanced", &open, body)
                    .disabled(true)
                    .build(),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let mut state = InteractionContext::new();

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Tab, Modifiers::default()));
        tree.handle_key_event(&mut state, KeyEvent::down(Key::Space, Modifiers::default()));
        assert!(!open.get_untracked());
    }

    #[test]
    fn theme_colors_differ_between_light_and_dark() {
        let light = DisclosureThemeColors::from_theme(&FrostedTheme::new());
        let dark = DisclosureThemeColors::from_theme(&ObsidianTheme::new());
        assert!(light.text.luminance() < dark.text.luminance());
    }

    #[test]
    fn converts_to_view() {
        let _view: View = disclosure_group_static("Advanced", true, body).into();
    }
}
