//! View-based button widget.
//!
//! Provides a `button()` function that returns a `lumina::View` with proper
//! styling, accessibility, text content, and event handling.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::button;
//! use lumina_ui::{FrostedTheme, ObsidianTheme};
//! use lumina::Signal;
//!
//! let count = Signal::new(0);
//!
//! // Simple button (uses FrostedTheme by default)
//! let btn = button("Click me")
//!     .build()
//!     .on_click({
//!         let count = count.clone();
//!         move || {
//!             count.update(|c| *c += 1);
//!         }
//!     });
//!
//! // Dark theme button
//! let dark = ObsidianTheme::new();
//! let dark_btn = button("Dark Mode")
//!     .theme(&dark)
//!     .build();
//!
//! // Styled button with focus ring
//! let danger_btn = button("Delete")
//!     .variant(ButtonVariant::Danger)
//!     .focused(true)  // Shows focus ring
//!     .build();
//! ```

use lumina::{
    AlignItems, Color, CursorStyle, Filter, FontWeight, JustifyContent, Material, Overflow, Radius,
    Shadow, Shortcut, Space, Style, StyleOverride, TextOverflow, View,
};

use lumina::Role;

use crate::theme::{
    ButtonSurface, ControlShape, ControlSize, ControlSizeSet, FocusIndicatorStyle, HighlightAnchor,
    InteractionFeedback, StyledText, SurfaceHighlight, Theme, ThemeContext, best_ink, brighten,
    current_control_size, scale_srgb, tinted_surface, vertical_gradient,
};
use crate::widgets::icon::{IconSource, icon};

// =============================================================================
// Button Variant
// =============================================================================

/// Visual style variants for buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ButtonVariant {
    /// Primary action button - filled with accent color, high emphasis.
    #[default]
    Primary,
    /// Secondary action button - outlined, medium emphasis.
    Secondary,
    /// Ghost/text button - minimal styling, low emphasis.
    Ghost,
    /// Danger/destructive action - red, warns user of destructive action.
    Danger,
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of theme data extracted for button rendering.
///
/// Captures colors, dimensions, and platform abstractions so widgets don't
/// need to hold a theme reference.
#[derive(Debug, Clone)]
pub(crate) struct ButtonThemeColors {
    // Accent colors
    accent: Color,
    accent_hover: Color,
    accent_pressed: Color,

    // Text colors
    text_primary: Color,
    text_on_accent: Color,
    text_on_error: Color,

    // Per-variant borders (None = legacy behavior)
    primary_border: Option<(f32, Color)>,
    secondary_border: Option<(f32, Color)>,
    danger_border: Option<(f32, Color)>,

    // Secondary variant (None = derived from accent)
    secondary_bg: Option<Color>,
    secondary_text: Option<Color>,
    secondary_hover: Option<Color>,
    secondary_pressed: Option<Color>,

    // Danger variant (defaults precomputed from the fill)
    danger_bg: Color,
    danger_hover: Color,
    danger_pressed: Color,

    // Ghost variant
    ghost_text: Color,
    ghost_hover_bg: Color,
    ghost_border_color: Color,

    // Interactive overlays
    _hover_overlay: Color,
    press_overlay: Color,

    // Disabled
    disabled_bg: Color,
    disabled_text: Color,

    // Backing surface for WCAG-safe active tint derivation
    surface: Color,

    // Whether this is a dark theme (affects some calculations)
    is_dark: bool,

    // Dimensions from ButtonTheme
    height: f32,
    padding_h: f32,
    padding_v: f32,
    border_width: f32,
    sizes: ControlSizeSet,
    gradient_strength: f32,

    // Decorated (gel) surfaces per variant
    primary_surface: Option<ButtonSurface>,
    secondary_surface: Option<ButtonSurface>,
    danger_surface: Option<ButtonSurface>,

    // Platform abstractions
    interaction_feedback: InteractionFeedback,
    density_scale: f32,
    control_shape: ControlShape,

    // Focus
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
    focus_danger_color: Color,
}

impl ButtonThemeColors {
    /// Creates theme data from a Theme implementation.
    pub(crate) fn from_theme(theme: &dyn Theme) -> Self {
        theme.button().debug_validate();
        let colors = theme.colors();
        let button = theme.button();
        let focus = theme.focus_ring();
        let density = theme.density();

        // Determine if dark theme by checking background luminance
        let bg = colors.background;
        let luminance = bg.luminance();
        let is_dark = luminance < 0.5;

        let accent = button.primary_background.unwrap_or(colors.primary);

        // Derive hover/pressed from theme or auto-adjust from accent
        let accent_hover = button
            .primary_hover
            .unwrap_or_else(|| scale_srgb(accent, if is_dark { 1.15 } else { 0.85 }));
        let accent_pressed = button
            .primary_pressed
            .unwrap_or_else(|| scale_srgb(accent, 0.75));

        let danger_bg = button.danger_background.unwrap_or(colors.error);
        let danger_hover = button
            .danger_hover
            .unwrap_or_else(|| scale_srgb(danger_bg, if is_dark { 1.1 } else { 0.9 }));
        let danger_pressed = button
            .danger_pressed
            .unwrap_or_else(|| scale_srgb(danger_bg, 0.8));

        Self {
            accent,
            accent_hover,
            accent_pressed,
            text_primary: colors.text,
            text_on_accent: button.primary_text.unwrap_or_else(|| best_ink(accent)),
            text_on_error: button.danger_text.unwrap_or_else(|| best_ink(danger_bg)),
            primary_border: button.primary_border,
            secondary_border: button.secondary_border,
            danger_border: button.danger_border,
            secondary_bg: button.secondary_background,
            secondary_text: button.secondary_text,
            secondary_hover: button.secondary_hover,
            secondary_pressed: button.secondary_pressed,
            danger_bg,
            danger_hover,
            danger_pressed,
            ghost_text: button.ghost_text_color.unwrap_or(colors.text),
            ghost_hover_bg: button
                .ghost_hover_background
                .unwrap_or(colors.hover_overlay),
            ghost_border_color: button.ghost_border_color.unwrap_or(Color::TRANSPARENT),
            _hover_overlay: colors.hover_overlay,
            press_overlay: colors.press_overlay,
            disabled_bg: button.disabled_background.unwrap_or(colors.disabled),
            disabled_text: button.disabled_text.unwrap_or(colors.text_secondary),
            surface: colors.surface,
            is_dark,

            // Dimensions
            height: button.height,
            padding_h: button.padding_horizontal,
            padding_v: button.padding_vertical,
            border_width: button.border_width,
            sizes: ControlSizeSet::from_theme(theme, button.text),
            gradient_strength: button.gradient_strength,
            primary_surface: button.primary_surface.clone(),
            secondary_surface: button.secondary_surface.clone(),
            danger_surface: button.danger_surface.clone(),

            // Platform abstractions
            interaction_feedback: theme.interaction_feedback(),
            density_scale: density.scale,
            control_shape: theme.control_shape(),

            // Focus
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            focus_danger_color: focus.danger_color,
        }
    }
}

// =============================================================================
// Button Builder
// =============================================================================

/// A button builder that creates a `View` when finalized.
///
/// Use `button("label")` to create a builder, then chain methods to configure
/// the button, and finally use it as a `View` (it implements `Into<View>`).
///
/// # Theme Support
///
/// By default, buttons use the Frosted (light) theme. Use `.theme()` to
/// specify a different theme:
///
/// ```ignore
/// let dark = ObsidianTheme::new();
/// let btn = button("Save").theme(&dark).build();
/// ```
pub struct Button {
    label: String,
    variant: ButtonVariant,
    size: Option<ControlSize>,
    disabled: bool,
    active: bool,
    hovered: bool,
    pressed: bool,
    focused: bool,
    on_click: Option<Box<dyn Fn() + 'static>>,
    colors: Option<ButtonThemeColors>,
    overflow: TextOverflow,
    allow_shrink: bool,
    key: Option<String>,
    icon: Option<IconSource>,
    shortcut: Option<String>,
    font_size_override: Option<f32>,
    font_weight_override: Option<FontWeight>,
}

impl Button {
    /// Creates a new button builder with the given label.
    fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            variant: ButtonVariant::Primary,
            size: None,
            disabled: false,
            active: false,
            hovered: false,
            pressed: false,
            focused: false,
            on_click: None,
            colors: None,
            overflow: TextOverflow::Ellipsis,
            allow_shrink: false,
            key: None,
            icon: None,
            shortcut: None,
            font_size_override: None,
            font_weight_override: None,
        }
    }

    /// Sets the theme for this button.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::{button, ObsidianTheme};
    ///
    /// let dark = ObsidianTheme::new();
    /// let btn = button("Save").theme(&dark).build();
    /// ```
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ButtonThemeColors::from_theme(theme));
        self
    }

    /// Takes a theme already captured, as a composite widget passes on the
    /// theme it was given.
    pub(crate) fn theme_colors(mut self, colors: ButtonThemeColors) -> Self {
        self.colors = Some(colors);
        self
    }

    /// Sets an explicit key for this button.
    ///
    /// When omitted, a unique key is claimed in the current component/overlay
    /// scope from the label (e.g. `"save-changes"`, or `"save-changes#1"` if a
    /// sibling shares the same label) so identical-label buttons never alias
    /// hover, press, or focus state. Set an explicit key whenever a button's
    /// label changes dynamically across rebuilds (e.g. `"Show"`/`"Hide"` or
    /// `"Next: <Step>"`), or when it needs stable identity across structural
    /// reorders or lookup by key — otherwise a label change alters the default
    /// key and drops focus and hover state.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the button variant (visual style).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Overrides the ambient [`ControlSize`] for this button.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks this button as active/toggled (e.g. an active filter pill,
    /// selected toolbar mode, or toggled action). Applies active accent
    /// styling and sets `aria-checked` on the accessibility node.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets the click handler for this button.
    ///
    /// Fires on pointer click as well as `Enter` / `Space` keyboard activation
    /// while focused, and is automatically suppressed when [`disabled`](Self::disabled)
    /// is `true`.
    pub fn on_click(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Sets the hover state (for visual styling).
    ///
    /// In reactive UIs, you typically track hover via a Signal and pass
    /// the current value here when rebuilding the view.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Sets the pressed state (for visual styling).
    ///
    /// In reactive UIs, you typically track press via a Signal and pass
    /// the current value here when rebuilding the view.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Sets the focused state (for focus ring visibility).
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets the text overflow behavior for the button label.
    ///
    /// Useful when buttons have a fixed width constraint.
    pub fn overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Allows the button to shrink below its label width in narrow flex rows
    /// and truncates the label with an ellipsis ("...") when it overflows.
    ///
    /// By default, buttons set `flex_shrink(0.0)` so they keep their full label
    /// beside growing siblings such as text inputs. Call `.truncate()` when a
    /// button should yield space in a tight row instead.
    pub fn truncate(mut self) -> Self {
        self.allow_shrink = true;
        self.overflow(TextOverflow::Ellipsis)
    }

    /// Adds a leading icon to the button.
    ///
    /// The icon appears to the left of the label text.
    ///
    /// # Example
    ///
    /// ```ignore
    /// button("Settings")
    ///     .icon(IconSource::glyph('⚙'))
    ///     .build();
    /// ```
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Displays a platform-aware keyboard shortcut hint alongside the button label
    /// (e.g. `"⌘S"` on macOS, `"Ctrl+S"` on Windows/Linux).
    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = Some(shortcut.display());
        self
    }

    /// Optionally displays a platform-aware keyboard shortcut hint.
    pub fn shortcut_opt(mut self, shortcut: Option<Shortcut>) -> Self {
        self.shortcut = shortcut.map(|s| s.display());
        self
    }

    /// Displays a pre-formatted keyboard shortcut hint alongside the button label.
    pub fn shortcut_hint(mut self, hint: impl Into<String>) -> Self {
        let hint = hint.into();
        self.shortcut = (!hint.is_empty()).then_some(hint);
        self
    }

    /// Returns the label text.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Overrides the theme font size.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size_override = Some(size);
        self
    }

    /// Overrides the font weight.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight_override = Some(weight);
        self
    }

    /// Resolves the effective corner radius from control shape and resolved height.
    fn effective_corner_radius(&self, colors: &ButtonThemeColors, height: f32) -> f32 {
        colors.control_shape.control_radius(height, height * 0.5)
    }

    /// Builds the button `View`.
    pub fn build(mut self) -> View {
        // Resolve theme colors (deferred from construction to pick up ambient theme)
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| ButtonThemeColors::from_theme(&*ThemeContext::current_theme()));
        let key = self.key.take().unwrap_or_else(|| {
            let slug = self.label.to_lowercase().replace(' ', "-");
            let base = if slug.is_empty() { "button" } else { &slug };
            super::claim_scoped_key(base, None)
        });
        let (bg, text_color, border_color, border_width) = self.compute_colors(&colors);
        let (hover_bg, pressed_bg) = self.compute_interactive_colors(&colors);
        let has_icon = self.icon.is_some();
        let shortcut_text = self.shortcut.take().filter(|s| !s.is_empty());
        let has_shortcut = shortcut_text.is_some();

        // Theme-driven dimensions with density scaling
        let density = colors.density_scale;
        let size = self.size.unwrap_or_else(current_control_size);
        let resolved = colors.sizes.get(size);
        let base_font = resolved.font;
        let height = resolved
            .metrics
            .resolve_row_height(colors.height, base_font, density);
        let pad_h = resolved
            .metrics
            .resolve_padding(colors.padding_h, 8.0, density);
        let pad_v = resolved
            .metrics
            .resolve_padding(colors.padding_v, 2.0, density);
        let font = self
            .font_size_override
            .map_or(base_font, |size| base_font.with_size(size));
        let font_size = font.size;
        let corner_radius = self.effective_corner_radius(&colors, height);

        // Decorated (gel) surface for this variant, density-scaled. Disabled
        // buttons always take the flat path — greyed-out gel reads as broken
        // gel; flat grey reads as disabled.
        let surface = if self.disabled || (self.active && self.variant == ButtonVariant::Secondary)
        {
            None
        } else {
            match self.variant {
                ButtonVariant::Primary => colors.primary_surface.as_ref(),
                ButtonVariant::Secondary => colors.secondary_surface.as_ref(),
                ButtonVariant::Danger => colors.danger_surface.as_ref(),
                ButtonVariant::Ghost => None,
            }
            .map(|s| s.scaled(density))
        };
        let surface_stacks = surface.as_ref().map(SurfaceStacks::new);

        let mut style = Style::new()
            .height(height)
            .padding_edges(
                Space::Px(pad_v),
                Space::Px(pad_h),
                Space::Px(pad_v),
                Space::Px(pad_h),
            )
            .corner_radius(Radius::Px(corner_radius))
            .center();
        if !self.allow_shrink {
            style = style.flex_shrink(0.0);
        }

        if let (Some(surf), Some(stacks)) = (&surface, &surface_stacks) {
            // Programmatic .hovered(true)/.pressed(true) render statically
            // (visual tests); live interaction animates the same deltas through
            // the overrides below.
            let static_brightness = if self.pressed {
                surf.pressed_brightness
            } else if self.hovered {
                surf.hover_brightness
            } else {
                0.0
            };
            let static_fill = if self.pressed {
                surf.pressed_fill.as_deref()
            } else if self.hovered {
                surf.hover_fill.as_deref()
            } else {
                None
            }
            .unwrap_or(&surf.fill);
            style = style
                .inline_gradient(vertical_gradient(static_fill, static_brightness))
                .box_shadow(
                    stacks
                        .static_stack(
                            self.hovered,
                            self.pressed,
                            self.focused && colors.focus_style == FocusIndicatorStyle::Ring,
                        )
                        .to_vec(),
                );
            if !surf.highlights.is_empty() {
                // Clips the blurred highlights to the button shape —
                // filter first, ancestor clip second.
                style = style.overflow(Overflow::Hidden);
            }
        } else {
            style = style.background(bg).border(border_width, border_color);

            // Squircle support via material corner smoothing; mirror borders onto
            // the explicit Material because `with_material` overrides style-based
            // material synthesis (including `border_widths()` and GPU border paint).
            if matches!(colors.control_shape, ControlShape::Squircle { .. }) {
                let mut mat = Material::new().corner_smoothing(0.6);
                if border_width > 0.0 && border_color.alpha() > 0.0 {
                    mat = mat.border(border_width, border_color);
                }
                style = style.with_material(mat);
            }

            // Vertical gradient (KDE Breeze style)
            if colors.gradient_strength > 0.0 && bg.alpha() > 0.5 {
                // The top is the face lifted by the strength on its sRGB
                // values.
                let s = colors.gradient_strength;
                let [r, g, b, a] = bg.to_srgba();
                let top = Color::srgba((r + s).min(1.0), (g + s).min(1.0), (b + s).min(1.0), a);
                style = style.gradient(top, bg).gradient_angle_degrees(90.0);
            }
        }

        // When an icon or shortcut hint is present, use row layout with gap
        if has_icon || has_shortcut {
            style = style
                .row()
                .align(AlignItems::Center)
                .justify(JustifyContent::Center)
                .gap(Space::Px(6.0 * density));
        }

        if !self.disabled {
            style = style.cursor(CursorStyle::Pointer);
        }

        // Manual focus indicator for programmatic `.focused(true)` without an
        // InteractionContext. A gel focus halo is already baked into the
        // static shadow stack, so nothing is added for it.
        let focus_halo_active = colors.focus_style == FocusIndicatorStyle::Ring
            && surface_stacks.as_ref().is_some_and(|s| s.focused.is_some());
        let manual_focus = self.focused && !self.disabled && !focus_halo_active;

        // Build the base view — when icon or shortcut hint is present, use child views
        let font_weight = self.font_weight_override;
        let mut view = if has_icon || has_shortcut {
            let mut children = Vec::with_capacity(3);
            if let Some(icon_source) = self.icon.take() {
                children.push(
                    icon(icon_source)
                        .size(font_size)
                        .color(text_color)
                        .build()
                        .with_style(|s| s.pointer_events(false)),
                );
            }

            if !self.label.is_empty() {
                let mut label_view = View::new()
                    .text(&self.label)
                    .typography(font)
                    .text_color(text_color)
                    .text_overflow(self.overflow)
                    .with_style(|s| s.pointer_events(false));
                if let Some(w) = font_weight {
                    label_view = label_view.text_weight(w);
                }
                if let Some(ink) = surface.as_ref().and_then(|s| s.label) {
                    label_view = apply_label_ink(label_view, ink);
                }
                children.push(label_view);
            }

            if let Some(sc_text) = shortcut_text {
                let badge_radius = (corner_radius * 0.5).clamp(3.0, 6.0);
                let sc_font = colors
                    .sizes
                    .get(ControlSize::Small)
                    .font
                    .with_size((font_size * 0.85).max(10.0));
                children.push(
                    View::new()
                        .text(sc_text)
                        .typography(sc_font)
                        .text_color(text_color.with_alpha(0.82))
                        .style(
                            Style::new()
                                .padding_vh(Space::Px(1.0 * density), Space::Px(5.0 * density))
                                .background(text_color.with_alpha(0.12))
                                .corner_radius(Radius::Px(badge_radius))
                                .flex_shrink(0.0)
                                .pointer_events(false),
                        ),
                );
            }

            View::new().style(style).children(children)
        } else {
            let mut v = View::new()
                .style(style)
                .text(&self.label)
                .typography(font)
                .text_color(text_color)
                .text_centered()
                .text_overflow(self.overflow);
            if let Some(w) = font_weight {
                v = v.text_weight(w);
            }
            if let Some(ink) = surface.as_ref().and_then(|s| s.label) {
                v = apply_label_ink(v, ink);
            }
            v
        };

        // Blurred highlight layers (gel shine/glow). The shine's z-index
        // lifts it above the label; the glow stays beneath it.
        if let Some(surf) = &surface {
            for highlight in &surf.highlights {
                view = view.child(highlight_view(highlight));
            }
        }

        {
            view = view
                .role(Role::Button)
                .label(&self.label)
                .a11y_disabled(self.disabled);
            if self.active {
                view = view.a11y_checked(true);
            }
        }

        view = view.key(key);

        if !self.disabled {
            if let Some(handler) = self.on_click.take() {
                view = view.on_click(handler);
            }
            let ring_color = self.focus_ring_color(&colors);

            // Interaction feedback: hover/pressed style overrides. Gel
            // surfaces animate brightness on their gradient fill (plus an
            // optional deepened pressed stack); flat buttons swap background.
            let (hover_override, pressed_override) =
                if let (Some(surf), Some(stacks)) = (&surface, &surface_stacks) {
                    let mut hover = StyleOverride::new();
                    if surf.hover_brightness != 0.0 {
                        hover = hover.brightness(surf.hover_brightness);
                    }
                    if let Some(fill) = &surf.hover_fill {
                        hover = hover.inline_gradient(vertical_gradient(fill, 0.0));
                    }
                    if let Some(stack) = &stacks.hovered {
                        hover = hover.box_shadow(stack.clone());
                    }
                    let mut pressed = StyleOverride::new();
                    if surf.pressed_brightness != 0.0 {
                        pressed = pressed.brightness(surf.pressed_brightness);
                    }
                    if let Some(fill) = &surf.pressed_fill {
                        pressed = pressed.inline_gradient(vertical_gradient(fill, 0.0));
                    }
                    if let Some(stack) = &stacks.pressed {
                        pressed = pressed.box_shadow(stack.clone());
                    }
                    (hover, pressed)
                } else {
                    (
                        StyleOverride::new().background(hover_bg),
                        StyleOverride::new().background(pressed_bg),
                    )
                };

            let (v, pressed_override) = colors.interaction_feedback.apply_to(
                view,
                pressed_override,
                colors.text_primary,
                None,
            );

            view = v
                .focusable(true)
                .hover_style(hover_override)
                .pressed_style(pressed_override);

            // Focus indicator style. A gel focus halo is the resting stack
            // with the glow's alpha raised — the stacks share a length, so
            // the halo fades in element-wise instead of popping. Only used for
            // Ring style; Underline always draws the bottom focus bar.
            if colors.focus_style == FocusIndicatorStyle::Ring
                && let Some(stack) = surface_stacks.as_ref().and_then(|s| s.focused.as_ref())
            {
                view = view.focused_style(StyleOverride::new().box_shadow(stack.clone()));
            } else {
                view = super::focus::focus_on_itself_with(
                    view,
                    colors.focus_style,
                    colors.focus_width,
                    ring_color,
                    colors.focus_offset,
                    None,
                    manual_focus,
                );
            }
        }

        view
    }

    /// The focus indicator's colour; the danger variant has its own.
    fn focus_ring_color(&self, colors: &ButtonThemeColors) -> Color {
        match self.variant {
            ButtonVariant::Danger => colors.focus_danger_color,
            _ => colors.focus_color,
        }
    }

    /// Computes the colors based on variant and state. A static hover or
    /// press takes the fill the live override animates to, so a
    /// `.hovered(true)` button draws what a pointer over it does.
    fn compute_colors(&self, colors: &ButtonThemeColors) -> (Color, Color, Color, f32) {
        if self.disabled {
            return (
                colors.disabled_bg,
                colors.disabled_text,
                Color::TRANSPARENT,
                0.0,
            );
        }

        let (hovered_bg, pressed_bg) = self.compute_interactive_colors(colors);
        let in_state = |rest: Color| {
            if self.pressed {
                pressed_bg
            } else if self.hovered {
                hovered_bg
            } else {
                rest
            }
        };
        let rim = |border: Option<(f32, Color)>| {
            border
                .map(|(w, c)| (c, w))
                .unwrap_or((Color::TRANSPARENT, 0.0))
        };
        let active_alpha = if colors.is_dark { 0.18 } else { 0.12 };
        match self.variant {
            ButtonVariant::Primary => {
                let (border_color, border_width) = rim(colors.primary_border);
                let rest = if self.active {
                    colors.accent_pressed
                } else {
                    colors.accent
                };
                let bg = in_state(rest);
                (bg, colors.text_on_accent, border_color, border_width)
            }
            ButtonVariant::Secondary => {
                if self.active {
                    let tint = tinted_surface(colors.accent, colors.surface, active_alpha, 0.0);
                    let bg = in_state(tint.background);
                    (bg, tint.ink, colors.accent, colors.border_width.max(1.0))
                } else {
                    let text = colors.secondary_text.unwrap_or(colors.accent);
                    let bg = in_state(colors.secondary_bg.unwrap_or(Color::TRANSPARENT));
                    let (border_color, border_width) = colors
                        .secondary_border
                        .map(|(w, c)| (c, w))
                        .unwrap_or((colors.accent, colors.border_width));
                    (bg, text, border_color, border_width)
                }
            }
            ButtonVariant::Ghost => {
                if self.active {
                    let tint = tinted_surface(colors.accent, colors.surface, active_alpha, 0.32);
                    let bg = in_state(tint.background);
                    (bg, tint.ink, tint.border, colors.border_width.max(1.0))
                } else {
                    let bw = if colors.ghost_border_color.alpha() > 0.0 {
                        colors.border_width
                    } else {
                        0.0
                    };
                    let bg = in_state(Color::TRANSPARENT);
                    (bg, colors.ghost_text, colors.ghost_border_color, bw)
                }
            }
            ButtonVariant::Danger => {
                let (border_color, border_width) = rim(colors.danger_border);
                let rest = if self.active {
                    colors.danger_pressed
                } else {
                    colors.danger_bg
                };
                let bg = in_state(rest);
                (bg, colors.text_on_error, border_color, border_width)
            }
        }
    }

    /// The hover and pressed fills: what the live overrides animate to and
    /// what a static state draws.
    fn compute_interactive_colors(&self, colors: &ButtonThemeColors) -> (Color, Color) {
        let active_alpha = if colors.is_dark { 0.18 } else { 0.12 };
        match self.variant {
            ButtonVariant::Primary => (colors.accent_hover, colors.accent_pressed),
            ButtonVariant::Secondary => {
                if self.active {
                    return (
                        colors.accent.with_alpha(active_alpha + 0.06),
                        colors.accent.with_alpha(active_alpha + 0.12),
                    );
                }
                let rest_bg = colors.secondary_bg.unwrap_or(Color::TRANSPARENT);
                if rest_bg.alpha() > 0.5 {
                    (
                        colors
                            .secondary_hover
                            .unwrap_or_else(|| brighten(rest_bg, -0.06)),
                        colors
                            .secondary_pressed
                            .unwrap_or_else(|| brighten(rest_bg, -0.12)),
                    )
                } else {
                    let alpha_hovered = if colors.is_dark { 0.12 } else { 0.08 };
                    let alpha_pressed = if colors.is_dark { 0.2 } else { 0.15 };
                    (
                        colors.accent.with_alpha(alpha_hovered),
                        colors.accent.with_alpha(alpha_pressed),
                    )
                }
            }
            ButtonVariant::Ghost => {
                if self.active {
                    (
                        colors.accent.with_alpha(active_alpha + 0.06),
                        colors.accent.with_alpha(active_alpha + 0.12),
                    )
                } else {
                    (colors.ghost_hover_bg, colors.press_overlay)
                }
            }
            ButtonVariant::Danger => (colors.danger_hover, colors.danger_pressed),
        }
    }
}

// =============================================================================
// Gel Surface Helpers
// =============================================================================

/// The shadow stacks a gel surface renders with, precomputed so focus can
/// animate: when a focus glow exists, the resting (and pressed) stacks carry
/// a zero-alpha copy of it. Equal-length stacks let `StyleOverride::box_shadow`
/// interpolate element-wise, so the halo fades in instead of swapping at the
/// transition midpoint.
struct SurfaceStacks {
    resting: Vec<Shadow>,
    hovered: Option<Vec<Shadow>>,
    pressed: Option<Vec<Shadow>>,
    focused: Option<Vec<Shadow>>,
}

impl SurfaceStacks {
    fn new(surface: &ButtonSurface) -> Self {
        let focused = surface.focus_shadow.map(|glow| {
            let mut stack = surface.shadows.clone();
            stack.push(glow);
            stack
        });
        let mut resting = surface.shadows.clone();
        let mut hovered = surface.hover_shadows.clone();
        let mut pressed = surface.pressed_shadows.clone();
        if let Some(glow) = surface.focus_shadow {
            let hidden = Shadow {
                color: glow.color.with_alpha(0.0),
                ..glow
            };
            resting.push(hidden);
            for stack in [hovered.as_mut(), pressed.as_mut()].into_iter().flatten() {
                stack.push(hidden);
            }
        }
        Self {
            resting,
            hovered,
            pressed,
            focused,
        }
    }

    /// The stack for a statically-rendered state (programmatic
    /// `.pressed(true)` / `.focused(true)`, as visual tests use).
    fn static_stack(&self, hovered: bool, pressed: bool, focused: bool) -> &[Shadow] {
        if pressed {
            self.pressed.as_deref().unwrap_or(&self.resting)
        } else if hovered {
            self.hovered.as_deref().unwrap_or(&self.resting)
        } else if focused {
            self.focused.as_deref().unwrap_or(&self.resting)
        } else {
            &self.resting
        }
    }
}

/// Applies a gel surface's label ink (outline, blurred shadow, tracking).
fn apply_label_ink(view: View, ink: crate::theme::SurfaceLabel) -> View {
    let mut view = view;
    if ink.letter_spacing != 0.0 {
        view = view.letter_spacing(ink.letter_spacing);
    }
    if let Some((color, width)) = ink.outline {
        view = view.text_outline(color, width);
    }
    if let Some((color, offset, blur)) = ink.shadow {
        view = view.text_blur_shadow(color, offset, blur);
    }
    view
}

/// Builds one blurred highlight layer (shine/glow) as an absolutely
/// positioned, non-interactive child. Left+right insets let the band track
/// the button's content-driven width.
fn highlight_view(highlight: &SurfaceHighlight) -> View {
    let mut style = Style::new()
        .absolute()
        .left(highlight.inset_x)
        .right(highlight.inset_x)
        .height(highlight.height)
        .corner_radii(highlight.corner_radii.map(Radius::Px))
        .inline_gradient(vertical_gradient(&highlight.fill, 0.0))
        .pointer_events(false);
    style = match highlight.anchor {
        HighlightAnchor::Top(offset) => style.top(offset),
        HighlightAnchor::Bottom(offset) => style.bottom(offset),
    };
    if highlight.blur > 0.0 {
        style = style.filter(Filter::Blur(highlight.blur));
    }
    if highlight.above_label {
        // Above the label text in z, so the blur washes the glyph tops.
        style = style.z_index(2.0);
    }
    let view = View::new().style(style);

    view.a11y_hidden(true)
}

/// Converts the button builder into a View.
impl From<Button> for View {
    fn from(button: Button) -> Self {
        button.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a button with the given label.
///
/// Returns a `Button` builder that can be further configured and then
/// converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::button;
/// use lumina::Signal;
///
/// let count = Signal::new(0);
///
/// // Basic button
/// let view = button("Click me").build();
///
/// // Danger button with click handler
/// let view = button("Delete")
///     .variant(ButtonVariant::Danger)
///     .build()
///     .on_click(|| {
///         println!("Deleted!");
///     });
///
/// // Button with focus ring
/// let view = button("Tab to me")
///     .focused(true)
///     .build();
/// ```
pub fn button(label: impl Into<String>) -> Button {
    Button::new(label)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_creates_view() {
        let view = button("Test").build();
        let _ = view.id();
    }

    #[test]
    fn button_variants() {
        let _ = button("Primary").variant(ButtonVariant::Primary).build();
        let _ = button("Secondary")
            .variant(ButtonVariant::Secondary)
            .build();
        let _ = button("Ghost").variant(ButtonVariant::Ghost).build();
        let _ = button("Danger").variant(ButtonVariant::Danger).build();
    }

    #[test]
    fn button_states() {
        let _ = button("Disabled").disabled(true).build();
        let _ = button("Hovered").hovered(true).build();
        let _ = button("Pressed").pressed(true).build();
        let _ = button("Focused").focused(true).build();
    }

    /// Widgets don't restate the theme's motion; the renderer's ambient
    /// default reaches their springs through the engine's init path.
    #[test]
    fn button_animates_with_the_ambient_theme_motion() {
        use crate::theme::{EmberTheme, Theme};
        use lumina::{InteractionContext, ViewTree};

        let theme = EmberTheme::new();
        let view = button("Save").theme(&theme).key("save").build();
        assert!(
            view.interactive_styles()
                .expect("buttons have interactive styles")
                .transition
                .is_none(),
            "the button must not carry a transition of its own"
        );

        let tree = ViewTree::new(view).expect("tree");
        let mut ctx = InteractionContext::new();
        ctx.init_animations_from_tree(&tree, theme.motion_profile().transition());

        let expected = theme.motion_profile().transition();
        let anim = ctx.get_animation("save").expect("animation");
        assert_eq!(anim.hover().transition, expected);
        assert_eq!(anim.pressed().transition, expected);
    }

    #[test]
    fn duplicate_label_buttons_get_distinct_auto_keys_and_independent_hover() {
        use std::cell::Cell;
        use std::rc::Rc;

        use lumina::{InteractionContext, PointerEvent, PointerEventKind, ViewTree};

        crate::widgets::reset_widget_keys();

        let first_clicks = Rc::new(Cell::new(0u32));
        let second_clicks = Rc::new(Cell::new(0u32));
        let f1 = first_clicks.clone();
        let f2 = second_clicks.clone();

        let root = crate::layout::vstack([
            button("\u{00D7}").build().on_click(move || {
                f1.set(f1.get() + 1);
            }),
            button("\u{00D7}").build().on_click(move || {
                f2.set(f2.get() + 1);
            }),
        ])
        .gap(Space::Md)
        .build();

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(200.0, 200.0).expect("layout");

        let mut button_ids = Vec::new();
        tree.for_each_view(|v| {
            if v.a11y().role == Role::Button {
                button_ids.push((v.id(), v.get_key().expect("auto-keyed").to_string()));
            }
        });
        assert_eq!(button_ids.len(), 2);
        assert_ne!(
            button_ids[0].1, button_ids[1].1,
            "two buttons with identical labels must not share a key"
        );

        let b0 = tree.get_bounds(button_ids[0].0).expect("first bounds");
        let b1 = tree.get_bounds(button_ids[1].0).expect("second bounds");
        assert!(b1.y > b0.y, "buttons should be laid out separately");

        let mut ctx = InteractionContext::new();
        let cx = b0.x + b0.width * 0.5;
        let cy = b0.y + b0.height * 0.5;
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Move);

        assert!(
            ctx.is_hovered(&button_ids[0].1),
            "first button should be hovered"
        );
        assert!(
            !ctx.is_hovered(&button_ids[1].1),
            "second same-label button must not steal hover state"
        );

        tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Up);
        assert_eq!(first_clicks.get(), 1);
        assert_eq!(second_clicks.get(), 0);
    }

    #[test]
    fn button_converts_to_view() {
        let btn = button("Convert");
        let _view: View = btn.into();
    }

    #[test]
    fn button_focus_ring_added_when_focused() {
        let view = button("Focused").focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn disabled_button_no_focus_ring() {
        let view = button("Disabled").disabled(true).focused(true).build();
        let _ = view.id();
    }

    #[test]
    fn button_label_accessor() {
        let btn = button("My Label");
        assert_eq!(btn.label(), "My Label");
    }

    #[test]
    fn button_dark_theme() {
        use crate::theme::ObsidianTheme;

        let dark = ObsidianTheme::new();
        let view = button("Dark").theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn button_with_dark_and_light_theme_scopes() {
        let view = crate::theme::with_dark_theme(|| button("Dark").build());
        let _ = view.id();
        let view = crate::theme::with_light_theme(|| button("Light").build());
        let _ = view.id();
    }

    #[test]
    fn button_theme_affects_colors() {
        use lumina::ViewTree;

        // Test that ghost buttons use text_primary color which differs by theme
        let light_view = button("Ghost").variant(ButtonVariant::Ghost).build();
        let mut light_tree = ViewTree::new(light_view).expect("light tree");
        light_tree
            .compute_layout(200.0, 100.0)
            .expect("light layout");
        let light_color = Color::from_linear_array(
            light_tree
                .generate_positioned_text(None)
                .into_iter()
                .find(|t| t.text == "Ghost")
                .expect("light ghost text")
                .color,
        );

        let dark_view =
            crate::theme::with_dark_theme(|| button("Ghost").variant(ButtonVariant::Ghost).build());
        let mut dark_tree = ViewTree::new(dark_view).expect("dark tree");
        dark_tree.compute_layout(200.0, 100.0).expect("dark layout");
        let dark_color = Color::from_linear_array(
            dark_tree
                .generate_positioned_text(None)
                .into_iter()
                .find(|t| t.text == "Ghost")
                .expect("dark ghost text")
                .color,
        );

        // Light theme text should be dark (low luminance)
        let light_lum = 0.2126 * light_color.linear_r()
            + 0.7152 * light_color.linear_g()
            + 0.0722 * light_color.linear_b();

        // Dark theme text should be light (high luminance)
        let dark_lum = 0.2126 * dark_color.linear_r()
            + 0.7152 * dark_color.linear_g()
            + 0.0722 * dark_color.linear_b();

        assert!(light_lum < 0.5, "Light theme ghost text should be dark");
        assert!(dark_lum > 0.5, "Dark theme ghost text should be light");
    }

    #[test]
    fn button_truncate() {
        let view = button("Very Long Button Label").truncate().build();
        let _ = view.id();
    }

    #[test]
    fn button_overflow() {
        use lumina::TextOverflow;
        let view = button("Overflow").overflow(TextOverflow::Ellipsis).build();
        let _ = view.id();
    }

    #[test]
    fn button_theme_sets_font_family() {
        let frosted = crate::theme::FrostedTheme::new();
        let view = button("Test").theme(&frosted).build();
        let _ = view.id();

        let obsidian = crate::theme::ObsidianTheme::new();
        let view = button("Test").theme(&obsidian).build();
        let _ = view.id();
    }

    #[test]
    fn button_with_glyph_icon() {
        let view = button("Settings").icon(IconSource::glyph('⚙')).build();
        // Should have two children (icon + label)
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn button_with_texture_icon() {
        let view = button("Open")
            .icon(IconSource::Texture(lumina::TextureId(1)))
            .build();
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn button_without_icon_has_no_children() {
        let view = button("Plain").build();
        // No icon means text is directly on the view, not as a child
        // (may have focus ring child if focused)
        assert!(view.child_views().is_empty());
    }

    // === Gel surface tests ===

    /// A minimal two-highlight gel surface for tests.
    fn gel_surface() -> ButtonSurface {
        let shadow = |y: f32, inset: bool| Shadow {
            offset: [0.0, y],
            blur: 4.0,
            spread: 1.0,
            color: Color::srgba(0.0, 0.2, 0.6, 0.5),
            inset,
        };
        ButtonSurface {
            fill: vec![
                (Color::srgba(0.0, 0.25, 0.7, 0.6), 0.0),
                (Color::srgba(0.15, 0.6, 0.75, 0.6), 1.0),
            ],
            shadows: vec![shadow(2.0, false), shadow(1.5, true)],
            highlights: vec![
                SurfaceHighlight {
                    inset_x: 8.0,
                    height: 10.0,
                    anchor: HighlightAnchor::Top(1.5),
                    corner_radii: [36.0, 36.0, 9.0, 9.0],
                    fill: vec![
                        (Color::WHITE.with_alpha(0.9), 0.0),
                        (Color::WHITE.with_alpha(0.3), 1.0),
                    ],
                    blur: 0.5,
                    above_label: true,
                },
                SurfaceHighlight {
                    inset_x: 11.0,
                    height: 10.0,
                    anchor: HighlightAnchor::Bottom(3.0),
                    corner_radii: [14.0; 4],
                    fill: vec![
                        (Color::WHITE.with_alpha(0.2), 0.0),
                        (Color::WHITE.with_alpha(0.5), 1.0),
                    ],
                    blur: 1.0,
                    above_label: false,
                },
            ],
            focus_shadow: Some(Shadow {
                offset: [0.0, 0.0],
                blur: 9.0,
                spread: 0.0,
                color: Color::srgba(0.2, 0.4, 0.9, 0.5),
                inset: false,
            }),
            hover_fill: None,
            pressed_fill: None,
            hover_shadows: None,
            hover_brightness: 0.06,
            pressed_brightness: -0.08,
            pressed_shadows: Some(vec![shadow(2.5, false), shadow(2.5, true)]),
            label: Some(crate::theme::SurfaceLabel {
                outline: Some((Color::BLACK, 0.3)),
                shadow: Some((Color::srgba(0.1, 0.3, 0.6, 0.5), [0.0, 3.0], 2.5)),
                letter_spacing: 0.5,
            }),
        }
    }

    /// A DefaultTheme with the gel surface on the Primary variant.
    fn gel_theme() -> crate::theme::DefaultTheme {
        let mut theme = crate::theme::DefaultTheme::new();
        theme.button.primary_surface = Some(gel_surface());
        theme
    }

    #[test]
    fn surface_stacks_pad_focus_glow_to_matching_length() {
        let stacks = SurfaceStacks::new(&gel_surface());
        // Resting and pressed stacks carry a hidden copy of the glow, so all
        // three stacks share a length and focus animates element-wise.
        assert_eq!(stacks.resting.len(), 3);
        assert_eq!(stacks.pressed.as_ref().unwrap().len(), 3);
        assert_eq!(stacks.focused.as_ref().unwrap().len(), 3);
        assert_eq!(stacks.resting[2].color.alpha(), 0.0);
        assert_eq!(stacks.pressed.as_ref().unwrap()[2].color.alpha(), 0.0);
        assert!(stacks.focused.as_ref().unwrap()[2].color.alpha() > 0.0);
    }

    #[test]
    fn surface_stacks_without_focus_shadow_stay_unpadded() {
        let mut surface = gel_surface();
        surface.focus_shadow = None;
        let stacks = SurfaceStacks::new(&surface);
        assert_eq!(stacks.resting.len(), 2);
        assert!(stacks.focused.is_none());
    }

    #[test]
    fn surface_static_stack_prefers_pressed_over_focused() {
        let stacks = SurfaceStacks::new(&gel_surface());
        let pressed = stacks.static_stack(false, true, true);
        assert_eq!(pressed[0].offset[1], 2.5);
        let focused = stacks.static_stack(false, false, true);
        assert!(focused[2].color.alpha() > 0.0);
        let resting = stacks.static_stack(false, false, false);
        assert_eq!(resting[2].color.alpha(), 0.0);
    }

    #[test]
    fn brighten_preserves_alpha_and_direction() {
        let base = Color::srgba(0.5, 0.5, 0.5, 0.6);
        let lighter = brighten(base, 0.5);
        let darker = brighten(base, -0.5);
        assert!(lighter.linear_r() > base.linear_r() && lighter.linear_g() > base.linear_g());
        assert!(darker.linear_r() < base.linear_r() && darker.linear_g() < base.linear_g());
        assert_eq!(lighter.alpha(), base.alpha());
        assert_eq!(darker.alpha(), base.alpha());
        assert_eq!(brighten(base, 0.0), base);
    }

    #[test]
    fn surface_scaled_multiplies_geometry_not_colors() {
        let surface = gel_surface();
        let scaled = surface.scaled(2.0);
        assert_eq!(scaled.shadows[0].offset[1], 4.0);
        assert_eq!(scaled.shadows[0].blur, 8.0);
        assert_eq!(scaled.shadows[0].spread, 2.0);
        assert_eq!(scaled.shadows[0].color, surface.shadows[0].color);
        let highlight = &scaled.highlights[0];
        assert_eq!(highlight.inset_x, 16.0);
        assert_eq!(highlight.height, 20.0);
        assert_eq!(highlight.anchor, HighlightAnchor::Top(3.0));
        assert_eq!(highlight.corner_radii[0], 72.0);
        assert_eq!(highlight.blur, 1.0);
        assert_eq!(highlight.fill, surface.highlights[0].fill);
        let ink = scaled.label.unwrap();
        assert_eq!(ink.letter_spacing, 1.0);
        assert_eq!(ink.outline.unwrap().1, 0.6);
        assert_eq!(scaled.focus_shadow.unwrap().blur, 18.0);
        // Identity scale is a plain clone.
        assert_eq!(surface.scaled(1.0), surface);
    }

    #[test]
    fn surfaced_button_gains_highlight_children() {
        let theme = gel_theme();
        let view = button("Gel").theme(&theme).build();
        // Two highlights (shine + glow); label is text content, not a child.
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn surface_only_applies_to_its_variant() {
        let theme = gel_theme();
        let secondary = button("Flat")
            .variant(ButtonVariant::Secondary)
            .theme(&theme)
            .build();
        assert!(secondary.child_views().is_empty());
    }

    #[test]
    fn disabled_surfaced_button_takes_flat_path() {
        let theme = gel_theme();
        let view = button("Off").theme(&theme).disabled(true).build();
        assert!(view.child_views().is_empty());
    }

    #[test]
    fn focused_surfaced_button_uses_halo_not_ring_child() {
        let theme = gel_theme();
        // The halo lives in the shadow stack; no focus-ring child appears.
        let view = button("Gel").theme(&theme).focused(true).build();
        assert_eq!(view.child_views().len(), 2);

        // Without a focus shadow, the ring is the button's own outline:
        // still no child, one more quad than the unfocused button.
        let mut ringless = gel_theme();
        ringless
            .button
            .primary_surface
            .as_mut()
            .unwrap()
            .focus_shadow = None;
        let quads_of = |focused: bool| {
            let view = button("Gel").theme(&ringless).focused(focused).build();
            assert_eq!(view.child_views().len(), 2);
            let mut tree = lumina::layout::ViewTree::new(view).expect("tree");
            tree.compute_layout(400.0, 300.0).expect("layout");
            tree.generate_quads().len()
        };
        assert_eq!(quads_of(true), quads_of(false) + 1);
    }

    #[test]
    fn surfaced_button_states_build() {
        let theme = gel_theme();
        for (hovered, pressed, focused) in [
            (true, false, false),
            (false, true, false),
            (false, true, true),
        ] {
            let view = button("Gel")
                .theme(&theme)
                .hovered(hovered)
                .pressed(pressed)
                .focused(focused)
                .build();
            let _ = view.id();
        }
    }

    /// A theme that rims its variants (Breeze's default-button idiom) gets
    /// its borders and faces through to the render layer; a theme that leaves
    /// the fields unset keeps the legacy look, unchanged.
    #[test]
    fn per_variant_borders_flow_into_render_colors() {
        use crate::theme::{BreezeTheme, FrostedTheme, Theme};

        let breeze = BreezeTheme::new();
        let snapshot = ButtonThemeColors::from_theme(&breeze);
        let (pw, pc) = snapshot.primary_border.expect("breeze rims its primary");
        let (sw, sc) = snapshot
            .secondary_border
            .expect("breeze rims its secondary");
        let (dw, dc) = snapshot.danger_border.expect("breeze rims its danger");
        assert_ne!(
            snapshot.danger_bg,
            breeze.colors().error,
            "breeze's danger face is the plain button face, not the fill"
        );

        for variant in [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Danger,
        ] {
            let widget = button("Save").variant(variant);
            let (_, _, border, width) = widget.compute_colors(&snapshot);
            let expected = match variant {
                ButtonVariant::Primary => (pc, pw),
                ButtonVariant::Secondary => (sc, sw),
                _ => (dc, dw),
            };
            assert_eq!((border, width), expected, "{variant:?}");
        }

        let frosted = FrostedTheme::new();
        let legacy = ButtonThemeColors::from_theme(&frosted);
        assert!(legacy.primary_border.is_none());
        assert!(legacy.secondary_border.is_none());
        assert!(legacy.danger_border.is_none());
        assert_eq!(
            legacy.danger_bg,
            frosted.colors().error,
            "unset danger face stays the solid error fill"
        );
        for variant in [ButtonVariant::Primary, ButtonVariant::Danger] {
            let widget = button("Save").variant(variant);
            let (_, _, border, width) = widget.compute_colors(&legacy);
            assert_eq!((border, width), (Color::TRANSPARENT, 0.0), "{variant:?}");
        }
        let widget = button("Save").variant(ButtonVariant::Secondary);
        let (_, _, border, width) = widget.compute_colors(&legacy);
        assert_eq!(
            width, legacy.border_width,
            "unset secondary keeps the accent border"
        );
        assert_eq!(border, legacy.accent);
    }

    // === Labels on buttons with children ===

    struct Measurer;

    impl lumina::TextMeasurer for Measurer {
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

    /// Lays `button` out after a fixed 100 px sibling in a row `row_width`
    /// wide, and returns the button's width.
    fn width_in_row(button: View, row_width: f32) -> f32 {
        let id = button.id();
        let row = View::new()
            .style(
                Style::new()
                    .row()
                    .gap(Space::Px(0.0))
                    .width(row_width)
                    .height(60.0),
            )
            .child(View::new().style(Style::new().width(100.0).flex_shrink(0.0)))
            .child(button);
        let mut tree = lumina::ViewTree::new(row).expect("tree");
        tree.compute_layout_with_text(row_width, 60.0, &mut Measurer)
            .expect("layout");
        tree.get_bounds(id).expect("bounds").width
    }

    /// A gel button's label is its own text, beside its highlight children,
    /// yet it truncates like any other: hugging with room, shrinking without.
    #[test]
    fn a_truncating_gel_button_shrinks_in_a_narrow_row() {
        let theme = gel_theme();
        let gel = || button("Save changes").theme(&theme).truncate().build();
        assert!(
            !gel().child_views().is_empty(),
            "gel highlights are children"
        );
        let without_highlights = {
            let mut theme = gel_theme();
            if let Some(surface) = theme.button.primary_surface.as_mut() {
                surface.highlights.clear();
            }
            let view = button("Save changes").theme(&theme).truncate().build();
            assert!(view.child_views().is_empty());
            width_in_row(view, 400.0)
        };
        assert_eq!(
            width_in_row(gel(), 400.0),
            without_highlights,
            "hugs its label"
        );
        assert_eq!(width_in_row(gel(), 160.0), 60.0, "shrinks below it");
    }

    #[test]
    fn default_button_keeps_intrinsic_width_in_a_narrow_row() {
        let theme = gel_theme();
        let wide = width_in_row(button("Browse...").theme(&theme).build(), 400.0);
        let narrow = width_in_row(button("Browse...").theme(&theme).build(), 160.0);
        assert_eq!(
            narrow, wide,
            "default buttons refuse to shrink unless .truncate() is opted into"
        );
    }

    #[test]
    fn an_underline_focus_indicator_leaves_the_button_width_alone() {
        let mut theme = crate::theme::DefaultTheme::new();
        theme.focus_ring.style = crate::theme::FocusIndicatorStyle::Underline;
        let save = |focused| {
            button("Save changes")
                .theme(&theme)
                .truncate()
                .focused(focused)
                .build()
        };
        assert_eq!(
            save(true).child_views().len(),
            1,
            "the underline is a child"
        );
        for row_width in [160.0, 400.0] {
            assert_eq!(
                width_in_row(save(true), row_width),
                width_in_row(save(false), row_width),
                "in a {row_width} px row"
            );
        }
    }

    #[test]
    fn small_button_is_shorter_and_tighter_than_regular() {
        use lumina::layout::ViewTree;

        let theme = crate::theme::FrostedTheme::new();
        let regular = button("Rect").theme(&theme).build();
        let small = button("Rect")
            .theme(&theme)
            .size(ControlSize::Small)
            .build();
        let reg_id = regular.id();
        let sml_id = small.id();
        let reg_tree = ViewTree::new(regular).expect("reg");
        let sml_tree = ViewTree::new(small).expect("sml");
        let reg_style = reg_tree.get_style(reg_id).expect("reg style");
        let sml_style = sml_tree.get_style(sml_id).expect("sml style");

        let (lumina::Dimension::Px(reg_h), lumina::Dimension::Px(sml_h)) =
            (reg_style.height, sml_style.height)
        else {
            panic!("expected pixel heights");
        };
        assert!(
            sml_h < reg_h,
            "small height ({sml_h}) must be less than regular ({reg_h})"
        );
        let reg_w = width_in_row(button("Rect").theme(&theme).build(), 300.0);
        let sml_w = width_in_row(
            button("Rect")
                .theme(&theme)
                .size(ControlSize::Small)
                .build(),
            300.0,
        );
        assert!(
            sml_w < reg_w,
            "small button width ({sml_w}) must be tighter than regular ({reg_w})"
        );
    }

    #[test]
    fn button_shortcut_renders_platform_hint_and_expands_width() {
        use lumina::{Key, Modifier, Shortcut, ViewTree};

        let theme = crate::theme::FrostedTheme::new();
        let sc = Shortcut::new(Modifier::Primary, Key::S);
        let expected_hint = sc.display();

        let plain_w = width_in_row(button("Save").theme(&theme).build(), 300.0);
        let with_sc_view = button("Save").theme(&theme).shortcut(sc).build();
        let tree = ViewTree::new(with_sc_view).expect("tree");

        let mut texts = Vec::new();
        tree.for_each_view(|v| {
            if let Some(t) = v.text_content() {
                texts.push(t.text.clone());
            }
        });
        assert!(
            texts.iter().any(|t| t == "Save"),
            "label present: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == &expected_hint),
            "shortcut hint {expected_hint:?} present: {texts:?}"
        );

        let sc_w = width_in_row(
            button("Save")
                .theme(&theme)
                .shortcut(Shortcut::new(Modifier::Primary, Key::S))
                .build(),
            300.0,
        );
        assert!(
            sc_w > plain_w,
            "button with shortcut hint ({sc_w}) should be wider than plain ({plain_w})"
        );

        // Empty hint string should fall back to plain single-view button.
        let empty_hint = button("Save").theme(&theme).shortcut_hint("").build();
        assert_eq!(
            empty_hint.text_content().map(|t| t.text.as_str()),
            Some("Save")
        );
    }

    #[test]
    fn button_on_click_fires_on_pointer_and_keyboard_and_skips_when_disabled() {
        use std::cell::Cell;
        use std::rc::Rc;

        use lumina::{
            InteractionContext, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind, ViewTree,
        };

        crate::widgets::reset_widget_keys();

        let enabled_hits = Rc::new(Cell::new(0u32));
        let disabled_hits = Rc::new(Cell::new(0u32));

        let root = crate::layout::vstack([
            button("Run")
                .key("btn-run")
                .on_click({
                    let hits = enabled_hits.clone();
                    move || hits.set(hits.get() + 1)
                })
                .build(),
            button("Blocked")
                .key("btn-blocked")
                .disabled(true)
                .on_click({
                    let hits = disabled_hits.clone();
                    move || hits.set(hits.get() + 1)
                })
                .build(),
        ])
        .gap(Space::Md)
        .build();

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(200.0, 200.0).expect("layout");

        let (_, run_b) = tree.view_by_key("btn-run").expect("run bounds");
        let (_, blk_b) = tree.view_by_key("btn-blocked").expect("blocked bounds");
        let mut ctx = InteractionContext::new();

        // Pointer click on enabled button fires handler.
        let cx = run_b.x + run_b.width * 0.5;
        let cy = run_b.y + run_b.height * 0.5;
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Up);
        assert_eq!(enabled_hits.get(), 1);

        // Pointer click on disabled button does NOT fire handler.
        let bx = blk_b.x + blk_b.width * 0.5;
        let by = blk_b.y + blk_b.height * 0.5;
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(bx, by), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(bx, by), PointerEventKind::Up);
        assert_eq!(disabled_hits.get(), 0);

        // Tab focuses enabled button, then Enter and Space both activate on_click.
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert_eq!(ctx.focused(), Some("btn-run"));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Enter, Modifiers::default()));
        assert_eq!(enabled_hits.get(), 2);
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Space, Modifiers::default()));
        assert_eq!(enabled_hits.get(), 3);
    }

    #[test]
    fn button_active_sets_a11y_checked_and_tinted_fill() {
        use lumina::ViewTree;

        let theme = crate::theme::FrostedTheme::new();
        let inactive = button("Filter")
            .variant(ButtonVariant::Ghost)
            .theme(&theme)
            .build();
        assert_eq!(inactive.a11y().checked, None);

        let active = button("Filter")
            .variant(ButtonVariant::Ghost)
            .active(true)
            .theme(&theme)
            .build();
        assert_eq!(active.a11y().checked, Some(true));
        let active_id = active.id();
        let tree = ViewTree::new(active).expect("tree");
        let bg = tree.get_style(active_id).expect("style").background;
        assert!(
            bg.alpha() > 0.05 && bg.alpha() < 0.35,
            "active ghost should have accent tint, got {bg:?}"
        );
    }

    #[test]
    fn button_fallback_ink_uses_best_ink_for_mid_luminance_fills() {
        use lumina::ViewTree;

        // #FF8080 has relative luminance ~0.37 (< 0.5) where a luminance > 0.5
        // check picks 2.4:1 white, while best_ink picks dark ink (~8.7:1).
        let coral = Color::hex(0xFF8080);
        let mut theme = crate::theme::DefaultTheme::new();
        theme.button.primary_background = Some(coral);
        theme.button.primary_text = None;
        theme.button.danger_background = Some(coral);
        theme.button.danger_text = None;

        for (label, variant) in [
            ("Coral Primary", ButtonVariant::Primary),
            ("Coral Danger", ButtonVariant::Danger),
        ] {
            let view = button(label).variant(variant).theme(&theme).build();
            let mut tree = ViewTree::new(view).expect("tree");
            tree.compute_layout(200.0, 60.0).expect("layout");
            let rendered = Color::from_linear_array(
                tree.generate_positioned_text(None)
                    .into_iter()
                    .find(|t| t.text == label)
                    .expect("button text")
                    .color,
            );
            let expected = best_ink(coral);
            assert!(
                (rendered.linear_r() - expected.linear_r()).abs() < 0.002
                    && (rendered.linear_g() - expected.linear_g()).abs() < 0.002
                    && (rendered.linear_b() - expected.linear_b()).abs() < 0.002,
                "{label}: expected best_ink({coral:?}) = {expected:?}, got {rendered:?}"
            );
            let ratio = crate::theme::contrast_ratio(rendered, coral);
            assert!(
                ratio >= 4.5,
                "{label}: contrast ratio {ratio:.2} on #FF8080 must clear 4.5:1"
            );
        }

        // Saturated blue (#0A84FF) still picks white ink via best_ink.
        let blue = Color::hex(0x0A84FF);
        theme.button.primary_background = Some(blue);
        theme.button.primary_text = None;
        let view = button("Blue Primary")
            .variant(ButtonVariant::Primary)
            .theme(&theme)
            .build();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(200.0, 60.0).expect("layout");
        let rendered = Color::from_linear_array(
            tree.generate_positioned_text(None)
                .into_iter()
                .find(|t| t.text == "Blue Primary")
                .expect("blue primary text")
                .color,
        );
        assert!(
            (rendered.linear_r() - Color::WHITE.linear_r()).abs() < 0.002
                && (rendered.linear_g() - Color::WHITE.linear_g()).abs() < 0.002
                && (rendered.linear_b() - Color::WHITE.linear_b()).abs() < 0.002,
            "Blue Primary: expected white ink, got {rendered:?}"
        );
    }

    #[test]
    fn icon_only_button_centers_icon_horizontally() {
        use lumina::ViewTree;

        let btn = button("")
            .key("icon-only-btn")
            .icon(IconSource::glyph('\u{2713}'))
            .variant(ButtonVariant::Secondary)
            .build();
        assert_eq!(
            btn.child_views().len(),
            1,
            "icon-only button must not mount an empty trailing label view"
        );
        let icon_id = btn.child_views()[0].id();
        let root = View::new()
            .style(Style::new().row().align(AlignItems::Start))
            .child(btn);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(200.0, 60.0).expect("layout");

        let (_, btn_bounds) = tree.view_by_key("icon-only-btn").expect("btn");
        let icon_bounds = tree.get_bounds(icon_id).expect("icon bounds");
        let btn_cx = btn_bounds.x + btn_bounds.width * 0.5;
        let icon_cx = icon_bounds.x + icon_bounds.width * 0.5;
        assert!(
            (btn_cx - icon_cx).abs() <= 0.5,
            "icon center ({icon_cx}) must align with button center ({btn_cx}); btn={btn_bounds:?}, icon={icon_bounds:?}"
        );
    }
}
