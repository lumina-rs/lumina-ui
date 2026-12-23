//! Themed clickable surface container for custom-content buttons, pills,
//! cards, and sidebar rows.
//!
//! Use [`interactive_surface`] whenever a clickable element holds arbitrary
//! custom layout instead of a plain text [`button`](super::button) or
//! [`icon_button`](super::icon_button). It uniformly wires pointer cursor,
//! theme hover/pressed/active/selected feedback, keyboard focus (`Ring` and
//! `Underline`), `Enter`/`Space` keyboard activation, and AccessKit metadata.

use lumina::{Color, CursorStyle, Radius, Role, Space, Style, StyleOverride, View};

use crate::theme::{FocusIndicatorStyle, Theme, ThemeColors, ThemeContext};

#[derive(Debug, Clone)]
struct InteractiveSurfaceTheme {
    colors: ThemeColors,
    default_radius: f32,
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
    is_dark: bool,
}

impl InteractiveSurfaceTheme {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors().clone();
        let focus = theme.focus_ring();
        let is_dark = colors.background.luminance() < 0.5;
        Self {
            colors,
            default_radius: theme.radii().sm,
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            is_dark,
        }
    }
}

/// Builder for a themed clickable container wrapping custom content.
///
/// Created via [`interactive_surface`].
pub struct InteractiveSurface {
    child: View,
    on_click: Option<Box<dyn Fn() + 'static>>,
    role: Role,
    label: Option<String>,
    disabled: bool,
    active: bool,
    selected: bool,
    padding: Option<[Space; 4]>,
    corner_radius: Option<Radius>,
    background: Option<Color>,
    border: Option<(f32, Color)>,
    key: Option<String>,
    theme_data: Option<InteractiveSurfaceTheme>,
}

/// Creates a themed clickable container around `child`.
///
/// Uniformly attaches pointer cursor, hover/pressed feedback, keyboard focus
/// indicator (`Ring` or `Underline`), `Enter`/`Space` activation, and
/// `Role::Button` accessibility metadata (overridable via `.role(...)`).
///
/// # Example
///
/// ```ignore
/// use lumina_ui::prelude::*;
///
/// let row = interactive_surface(
///     hstack([icon(icons.folder).size(14.0).build(), label("Documents").build()]).build(),
/// )
/// .label("Documents")
/// .selected(is_current)
/// .padding(Space::Sm)
/// .on_click(move || open_folder())
/// .build();
/// ```
pub fn interactive_surface(child: View) -> InteractiveSurface {
    InteractiveSurface {
        child,
        on_click: None,
        role: Role::Button,
        label: None,
        disabled: false,
        active: false,
        selected: false,
        padding: None,
        corner_radius: None,
        background: None,
        border: None,
        key: None,
        theme_data: None,
    }
}

impl InteractiveSurface {
    /// Sets the click handler.
    ///
    /// Fires on pointer click as well as `Enter` / `Space` keyboard activation
    /// while focused, and is automatically suppressed when [`disabled`](Self::disabled)
    /// is `true`.
    pub fn on_click(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Overrides the accessibility role (default: [`Role::Button`]).
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Sets the accessibility label announced to screen readers.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets whether this surface is disabled (dimmed, non-focusable, hover/press
    /// and click handler suppressed).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks this surface as active/toggled, applying accent tinting (when no
    /// explicit [`background`](Self::background) is set) and `aria-checked`.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Marks this surface as selected (e.g. an active sidebar row or card),
    /// applying accent selection tinting (when no explicit
    /// [`background`](Self::background) is set) and `aria-selected`.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets uniform padding around the child.
    pub fn padding(mut self, padding: Space) -> Self {
        self.padding = Some([padding; 4]);
        self
    }

    /// Sets vertical and horizontal padding around the child.
    pub fn padding_vh(mut self, vertical: Space, horizontal: Space) -> Self {
        self.padding = Some([vertical, horizontal, vertical, horizontal]);
        self
    }

    /// Sets per-edge padding in CSS order: top, right, bottom, left.
    pub fn padding_edges(mut self, top: Space, right: Space, bottom: Space, left: Space) -> Self {
        self.padding = Some([top, right, bottom, left]);
        self
    }

    /// Sets the corner radius (defaults to `theme.radii().sm`).
    pub fn corner_radius(mut self, radius: Radius) -> Self {
        self.corner_radius = Some(radius);
        self
    }

    /// Sets an explicit resting background color.
    ///
    /// Hover and pressed overlays are still composited monotonically over this
    /// color via [`ThemeColors::hover_on`] / [`ThemeColors::press_on`].
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets an explicit border width and color.
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.border = Some((width, color));
        self
    }

    /// Sets a stable view key for preserving hover/press/focus state across rebuilds.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Uses a specific theme instead of the ambient [`ThemeContext`].
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(InteractiveSurfaceTheme::from_theme(theme));
        self
    }

    /// Builds the interactive surface [`View`].
    pub fn build(mut self) -> View {
        let tc = self.theme_data.take().unwrap_or_else(|| {
            InteractiveSurfaceTheme::from_theme(&*ThemeContext::current_theme())
        });

        let key = self.key.take().or_else(|| {
            let lbl = self.label.as_ref()?;
            let slug = lbl.to_lowercase().replace(' ', "-");
            if slug.is_empty() {
                None
            } else {
                Some(super::claim_scoped_key(&format!("surface-{slug}"), None))
            }
        });

        let is_tinted = (self.active || self.selected) && !self.disabled;
        let base_bg = if let Some(bg) = self.background {
            bg
        } else if is_tinted {
            if tc.colors.selection.alpha() > 0.01 {
                tc.colors.selection
            } else {
                tc.colors
                    .primary
                    .with_alpha(if tc.is_dark { 0.18 } else { 0.12 })
            }
        } else {
            Color::TRANSPARENT
        };

        let radius = self.corner_radius.unwrap_or(Radius::Px(tc.default_radius));

        let mut style = Style::new().background(base_bg).corner_radius(radius);

        if let Some([top, right, bottom, left]) = self.padding {
            style = style.padding_edges(top, right, bottom, left);
        }
        if let Some((width, color)) = self.border {
            style = style.border(width, color);
        }
        if self.disabled {
            style = style.opacity(0.5);
        } else {
            style = style.cursor(CursorStyle::Pointer);
        }

        let mut view = View::new().style(style).child(self.child);
        if let Some(key) = key {
            view = view.key(key);
        }

        if !self.disabled {
            let hover_bg = tc.colors.hover_on(base_bg);
            let pressed_bg = tc.colors.press_on(base_bg);
            view = view
                .hover_style(StyleOverride::new().background(hover_bg))
                .pressed_style(StyleOverride::new().background(pressed_bg))
                .focusable(true);
            view = super::focus::focus_on_itself(
                view,
                tc.focus_style,
                tc.focus_width,
                tc.focus_color,
                tc.focus_offset,
            );
            if let Some(handler) = self.on_click.take() {
                view = view.on_click(handler);
            }
        }

        view = view.role(self.role).a11y_disabled(self.disabled);
        if let Some(ref lbl) = self.label {
            view = view.label(lbl);
        }
        if self.active {
            view = view.a11y_checked(true);
        }
        if self.selected {
            view = view.a11y_selected(true);
        }

        view
    }
}

impl From<InteractiveSurface> for View {
    fn from(surface: InteractiveSurface) -> Self {
        surface.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DefaultTheme, FrostedTheme, ObsidianTheme};
    use lumina::{
        InteractionContext, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind, ViewTree,
    };
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn interactive_surface_pointer_and_keyboard_activation_and_disabled_gate() {
        crate::widgets::reset_widget_keys();

        let hits = Rc::new(Cell::new(0u32));
        let disabled_hits = Rc::new(Cell::new(0u32));

        let enabled =
            interactive_surface(View::new().style(Style::new().width(100.0).height(32.0)))
                .key("surf-enabled")
                .label("Open card")
                .padding(Space::Sm)
                .on_click({
                    let hits = hits.clone();
                    move || hits.set(hits.get() + 1)
                })
                .build();

        let disabled =
            interactive_surface(View::new().style(Style::new().width(100.0).height(32.0)))
                .key("surf-disabled")
                .label("Locked card")
                .disabled(true)
                .on_click({
                    let disabled_hits = disabled_hits.clone();
                    move || disabled_hits.set(disabled_hits.get() + 1)
                })
                .build();

        assert_eq!(enabled.a11y().role, Role::Button);
        assert_eq!(enabled.a11y().label.as_deref(), Some("Open card"));
        assert!(!enabled.a11y().disabled);
        assert!(disabled.a11y().disabled);

        let root = crate::layout::vstack([enabled, disabled])
            .gap(Space::Md)
            .build();
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(200.0, 200.0).expect("layout");

        let (en_id, en_b) = tree.view_by_key("surf-enabled").expect("enabled");
        let (dis_id, dis_b) = tree.view_by_key("surf-disabled").expect("disabled");
        assert_eq!(
            tree.get_style(en_id).expect("style").cursor,
            CursorStyle::Pointer
        );
        assert_ne!(
            tree.get_style(dis_id).expect("style").cursor,
            CursorStyle::Pointer
        );

        let mut ctx = InteractionContext::new();
        // Pointer click on enabled surface fires.
        let cx = en_b.x + en_b.width * 0.5;
        let cy = en_b.y + en_b.height * 0.5;
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Up);
        assert_eq!(hits.get(), 1);

        // Pointer click on disabled surface does NOT fire.
        let dx = dis_b.x + dis_b.width * 0.5;
        let dy = dis_b.y + dis_b.height * 0.5;
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(dx, dy), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(dx, dy), PointerEventKind::Up);
        assert_eq!(disabled_hits.get(), 0);

        // Tab focuses enabled surface; Enter and Space both activate it.
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert_eq!(ctx.focused(), Some("surf-enabled"));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Enter, Modifiers::default()));
        assert_eq!(hits.get(), 2);
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Space, Modifiers::default()));
        assert_eq!(hits.get(), 3);
    }

    #[test]
    fn interactive_surface_active_selected_role_and_focus_styles() {
        let dark = ObsidianTheme::new();
        let view = interactive_surface(View::new().style(Style::new().size(80.0, 28.0)))
            .role(Role::ListItem)
            .label("Row 1")
            .selected(true)
            .active(true)
            .corner_radius(Radius::Md)
            .border(1.0, dark.colors().border)
            .theme(&dark)
            .build();

        assert_eq!(view.a11y().role, Role::ListItem);
        assert_eq!(view.a11y().selected, Some(true));
        assert_eq!(view.a11y().checked, Some(true));
        let id = view.id();
        let tree = ViewTree::new(view).expect("tree");
        let style = tree.get_style(id).expect("style");
        assert!(
            style.background.alpha() > 0.05,
            "selected surface should be tinted"
        );

        // Verify both Ring and Underline focus indicator styles work cleanly.
        let light = FrostedTheme::new();
        let ring_view = interactive_surface(View::new().style(Style::new().size(80.0, 28.0)))
            .key("ring-surf")
            .theme(&light)
            .build();
        let mut ring_tree = ViewTree::new(ring_view).expect("ring tree");
        ring_tree.compute_layout(200.0, 100.0).expect("layout");
        let mut ring_ctx = InteractionContext::new();
        ring_tree.handle_key_event(
            &mut ring_ctx,
            KeyEvent::down(Key::Tab, Modifiers::default()),
        );
        ring_ctx.init_animations_from_tree(&ring_tree, lumina::Transition::default());
        ring_ctx.settle_animations();
        let rings = ring_tree
            .generate_animated_quads(&ring_ctx)
            .into_iter()
            .filter(|q| q.style.is_outline_only())
            .count();
        assert_eq!(rings, 1, "Ring focus style must paint one outline quad");

        let mut underline_theme = DefaultTheme::new();
        underline_theme.focus_ring.style = FocusIndicatorStyle::Underline;
        let underline_h = underline_theme.focus_ring.width;
        let ul_view = interactive_surface(View::new().style(Style::new().size(80.0, 28.0)))
            .key("ul-surf")
            .theme(&underline_theme)
            .build();
        let mut ul_tree = ViewTree::new(ul_view).expect("ul tree");
        ul_tree.compute_layout(200.0, 100.0).expect("layout");
        let mut ul_ctx = InteractionContext::new();
        ul_tree.handle_key_event(&mut ul_ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        ul_ctx.init_animations_from_tree(&ul_tree, lumina::Transition::default());
        ul_ctx.settle_animations();
        let underlines = ul_tree
            .generate_animated_quads(&ul_ctx)
            .into_iter()
            .filter(|q| (q.size[1] - underline_h).abs() < 0.01 && q.style.background.alpha() > 0.1)
            .count();
        assert_eq!(
            underlines, 1,
            "Underline focus style must reveal bottom bar"
        );
    }
}
