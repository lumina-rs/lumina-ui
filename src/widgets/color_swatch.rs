//! Compact color swatch that opens a full color picker in a popover.
//!
//! The inline [`color_picker`](super::color_picker) stacks an SV area, hue
//! bar, and alpha bar — far too tall for a property-inspector row.
//! `color_swatch` renders the current color as a small circular well;
//! activating it (click, or Enter/Space while focused) opens the full
//! picker inside a themed [`Popover`](crate::overlay::Popover) anchored to
//! the swatch. Translucent colors render over a checkerboard, the
//! universal transparency convention.
//!
//! # State
//!
//! The swatch takes a [`ColorSwatchState`] by construction, so there is no
//! inert static mode to fall into (the builder trap documented in
//! `docs/INTERACTIVE_WIDGET_ACTIVATION_PLAN.md`). The state must be
//! **persistent** — stored on app state, not created inside a build
//! closure — because it owns the popover's open signal and the picker's
//! `Signal<Hsv>`, both of which must survive rebuilds. Reseed it via
//! [`ColorSwatchState::seed`] only when the edited subject changes
//! (`Hsv::from_color` is lossy for grays, so reseeding every rebuild
//! would snap the picker's hue mid-drag).
//!
//! # Example
//!
//! ```ignore
//! // On app state:
//! let tint = ColorSwatchState::new(Color::srgba(0.2, 0.4, 0.9, 0.8));
//!
//! // In the build closure:
//! let swatch = color_swatch(&tint)
//!     .label("Tint color")
//!     .on_change(move |c| update_backdrop(&material, move |cfg| cfg.tint = c))
//!     .build();
//! ```

use std::rc::Rc;

use lumina::{
    Color, CursorStyle, EventResult, Key, KeyEvent, Overflow, Position, Shape, Signal, Style,
    View,
};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::overlay::Popover;
use crate::theme::ThemeContext;

use super::color_picker::{build_checkerboard, color_picker, Hsv, CHECKER_SIZE};

/// Default swatch diameter — sized to sit inside a standard inspector row.
const DEFAULT_SIZE: f32 = 22.0;

/// Persistent state for a [`color_swatch`]: the popover's open signal and
/// the picker's color signal.
///
/// Both must survive rebuilds — create this once on app state and pass it
/// to `color_swatch` on every build.
#[derive(Clone)]
pub struct ColorSwatchState {
    /// Whether the picker popover is open.
    pub open: Signal<bool>,
    /// The picker's color, authoritative while the user drags. HSV rather
    /// than RGB so hue survives through zero-saturation grays.
    pub hsv: Signal<Hsv>,
}

impl ColorSwatchState {
    /// Creates state seeded from an initial color, popover closed.
    pub fn new(initial: Color) -> Self {
        Self {
            open: Signal::new(false),
            hsv: Signal::new(Hsv::from_color(initial)),
        }
    }

    /// Reseeds the picker from an external color.
    ///
    /// Call when the edited subject changes (a different element was
    /// selected), **not** on every rebuild — `Hsv::from_color` loses hue
    /// at zero saturation, so a per-rebuild round-trip would snap the
    /// picker indicator while the user drags through gray.
    pub fn seed(&self, color: Color) {
        self.hsv.set(Hsv::from_color(color));
    }

    /// The current color, without subscribing the caller's reactive scope.
    pub fn color(&self) -> Color {
        self.hsv.get_untracked().to_color()
    }
}

/// Creates a color swatch bound to persistent state.
///
/// See the [module docs](self) for the state-ownership contract.
pub fn color_swatch(state: &ColorSwatchState) -> ColorSwatch {
    ColorSwatch::new(state)
}

/// Builder for [`color_swatch`].
pub struct ColorSwatch {
    state: ColorSwatchState,
    size: f32,
    show_alpha: bool,
    show_hex: bool,
    on_change: Option<Rc<dyn Fn(Color)>>,
    disabled: bool,
    label: Option<String>,
    key: Option<String>,
}

impl ColorSwatch {
    fn new(state: &ColorSwatchState) -> Self {
        Self {
            state: state.clone(),
            size: DEFAULT_SIZE,
            show_alpha: true,
            show_hex: true,
            on_change: None,
            disabled: false,
            label: None,
            key: None,
        }
    }

    /// Sets the swatch diameter (default: 22).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// Sets whether the picker exposes an alpha slider and the swatch
    /// shows a checkerboard under translucent colors (default: true).
    pub fn show_alpha(mut self, show: bool) -> Self {
        self.show_alpha = show;
        self
    }

    /// Sets whether the picker shows the hex value label (default: true).
    pub fn show_hex(mut self, show: bool) -> Self {
        self.show_hex = show;
        self
    }

    /// Sets a callback fired as the user changes the color in the picker.
    pub fn on_change(mut self, f: impl Fn(Color) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Disables the swatch: dimmed, not focusable, popover never opens.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the accessibility label (default: "Color"). No visible change.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets a stable key for the popover registration.
    ///
    /// Auto-generated keys are deterministic per build order, so an
    /// explicit key is only needed when swatches are built in an order
    /// that changes between frames.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Builds the swatch view (trigger + popover registration).
    pub fn build(self) -> View {
        let theme = ThemeContext::current_theme();
        let colors = theme.colors();
        let focus = theme.focus_ring();

        // `.get()` subscribes the enclosing build scope, so the well
        // repaints live while the user drags inside the picker.
        let hsv = self.state.hsv.get();
        let current = hsv.to_color();
        let size = self.size;
        let radius = size / 2.0;

        // A hairline in the theme's border color keeps near-surface-colored
        // swatches from disappearing into the panel behind them.
        let mut well_style = Style::new()
            .size(size, size)
            .position(Position::Relative)
            .corner_radius(radius)
            .clip_shape(Shape::RoundedRect)
            .overflow(Overflow::Hidden)
            .border(1.0, colors.border);

        if self.disabled {
            well_style = well_style.opacity(0.5);
        } else {
            well_style = well_style.cursor(CursorStyle::Pointer);
        }

        let translucent = self.show_alpha && current.a < 1.0 - 0.002;
        let mut well = View::new().style(well_style);
        if translucent {
            well = well.children(vec![
                build_checkerboard(size, size, CHECKER_SIZE),
                View::new().style(
                    Style::new()
                        .position(Position::Absolute)
                        .inset(0.0, 0.0, 0.0, 0.0)
                        .background(current)
                        .pointer_events(false),
                ),
            ]);
        } else {
            well = well.with_style(|s| s.background(current));
        }

        #[cfg(feature = "a11y")]
        {
            well = well
                .role(Role::ColorWell)
                .label(self.label.as_deref().unwrap_or("Color"))
                .a11y_disabled(self.disabled);
        }
        #[cfg(not(feature = "a11y"))]
        let _ = &self.label;

        if self.disabled {
            return well;
        }

        let open_for_key = self.state.open.clone();
        well = well
            .focusable(true)
            .tab_index(0)
            .focused_style(
                lumina::StyleOverride::new()
                    .outline(focus.width, focus.color)
                    .outline_offset(focus.offset),
            )
            .on_key_down(move |e: &KeyEvent| match e.key() {
                Some(Key::Enter) | Some(Key::Space) | Some(Key::Down) => {
                    open_for_key.set(!open_for_key.get());
                    EventResult::Consume
                }
                _ => EventResult::Propagate,
            });

        let hsv_signal = self.state.hsv.clone();
        let on_change = self.on_change;
        let show_alpha = self.show_alpha;
        let show_hex = self.show_hex;

        let mut popover = Popover::new(&self.state.open)
            .trigger(well)
            .content(move || {
                let mut picker = color_picker(hsv_signal.get_untracked().to_color())
                    .signal(hsv_signal.clone())
                    .show_alpha(show_alpha)
                    .show_hex(show_hex);
                if let Some(ref cb) = on_change {
                    let cb = cb.clone();
                    picker = picker.on_change(move |c| cb(c));
                }
                picker.build()
            });
        if let Some(key) = self.key {
            popover = popover.key(key);
        }
        popover.build()
    }
}

impl From<ColorSwatch> for View {
    fn from(swatch: ColorSwatch) -> Self {
        swatch.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_seeds_from_color_and_round_trips() {
        let state = ColorSwatchState::new(Color::srgba(0.2, 0.4, 0.9, 0.8));
        let back = state.color();
        assert!((back.a - 0.8).abs() < 1e-3, "alpha survives: {}", back.a);
        assert!(!state.open.get(), "popover starts closed");
    }

    #[test]
    fn seed_replaces_picker_color() {
        let state = ColorSwatchState::new(Color::srgba(1.0, 0.0, 0.0, 1.0));
        state.seed(Color::srgba(0.0, 0.0, 1.0, 0.5));
        let c = state.color();
        assert!(c.b > 0.9 && c.r < 0.1, "seed replaced red with blue");
        assert!((c.a - 0.5).abs() < 1e-3);
    }

    #[test]
    fn builder_defaults() {
        let state = ColorSwatchState::new(Color::WHITE);
        let swatch = color_swatch(&state);
        assert_eq!(swatch.size, DEFAULT_SIZE);
        assert!(swatch.show_alpha);
        assert!(swatch.show_hex);
        assert!(!swatch.disabled);
        assert!(swatch.label.is_none());
    }

    #[test]
    fn disabled_swatch_builds_without_popover() {
        // A disabled swatch must not register an overlay or take focus —
        // it is a plain color well.
        let state = ColorSwatchState::new(Color::WHITE);
        let view = color_swatch(&state).disabled(true).build();
        let tree = lumina::ViewTree::new(view).expect("tree");
        let registrations = tree
            .query_user_data::<crate::overlay::OverlayRegistration>()
            .count();
        assert_eq!(registrations, 0, "disabled swatch has no popover");
    }

    #[test]
    fn interactive_swatch_registers_a_popover() {
        let state = ColorSwatchState::new(Color::WHITE);
        let view = color_swatch(&state).build();
        let tree = lumina::ViewTree::new(view).expect("tree");
        let popovers = tree
            .query_user_data::<crate::overlay::OverlayRegistration>()
            .filter(|(_, _, reg, _)| {
                matches!(reg, crate::overlay::OverlayRegistration::Popover(_))
            })
            .count();
        assert_eq!(popovers, 1, "swatch registers exactly one popover");
    }
}
