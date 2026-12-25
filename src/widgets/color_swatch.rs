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
//! `docs/completed/INTERACTIVE_WIDGET_ACTIVATION_PLAN.md`). The state must be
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
    Color, CursorStyle, EventResult, Key, KeyEvent, Overflow, Position, Radius, Shape, Signal,
    Style, View,
};

use lumina::Role;

use crate::overlay::Popover;
use crate::theme::{ControlSize, ThemeContext, current_control_size};

use super::color_picker::{CHECKER_SIZE, Hsv, build_checkerboard, color_picker};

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
    /// Safe to call during reactive rebuilds: if the picker's current RGB/alpha
    /// already matches `color` (to 8-bit channel precision), this is a no-op so
    /// the picker's hue is preserved while dragging through zero-saturation
    /// grays or black/white.
    pub fn seed(&self, color: Color) {
        if srgba8_eq(self.hsv.get_untracked().to_color(), color) {
            return;
        }
        self.hsv.set(Hsv::from_color(color));
    }

    /// The current color, without subscribing the caller's reactive scope.
    pub fn color(&self) -> Color {
        self.hsv.get_untracked().to_color()
    }
}

/// Returns `true` when two colors match to 8-bit sRGBA channel precision.
fn srgba8_eq(a: Color, b: Color) -> bool {
    let qa = a
        .to_srgba()
        .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    let qb = b
        .to_srgba()
        .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    qa == qb
}

/// Creates a color swatch bound to persistent state.
///
/// See [`ColorSwatchState`] for the state-ownership contract.
pub fn color_swatch(state: &ColorSwatchState) -> ColorSwatch {
    ColorSwatch::new(state)
}

/// Builder for [`color_swatch`].
pub struct ColorSwatch {
    state: ColorSwatchState,
    size: Option<f32>,
    control_size: Option<ControlSize>,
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
            size: None,
            control_size: None,
            show_alpha: true,
            show_hex: true,
            on_change: None,
            disabled: false,
            label: None,
            key: None,
        }
    }

    /// Sets an explicit swatch diameter in logical pixels, overriding
    /// [`ControlSize`].
    pub fn size(mut self, px: f32) -> Self {
        self.size = Some(px);
        self
    }

    /// Overrides the ambient [`ControlSize`] for this swatch when no explicit
    /// pixel [`size`](Self::size) is set.
    pub fn control_size(mut self, size: ControlSize) -> Self {
        self.control_size = Some(size);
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
        let size = self.size.unwrap_or_else(|| {
            let cs = self.control_size.unwrap_or_else(current_control_size);
            theme
                .control_size_metrics(cs)
                .resolve_dimension(DEFAULT_SIZE, 1.0)
        });
        let radius = size / 2.0;

        // A hairline in the theme's border color keeps near-surface-colored
        // swatches from disappearing into the panel behind them.
        let mut well_style = Style::new()
            .size(size, size)
            .flex_shrink(0.0)
            .position(Position::Relative)
            .corner_radius(Radius::Px(radius))
            .clip_shape(Shape::RoundedRect)
            .overflow(Overflow::Hidden)
            .border(1.0, colors.border);

        if self.disabled {
            well_style = well_style.opacity(0.5);
        } else {
            well_style = well_style.cursor(CursorStyle::Pointer);
        }

        let translucent = self.show_alpha && current.alpha() < 1.0 - 0.002;
        let mut well = View::new().style(well_style);
        if translucent {
            let inner_size = (size - 2.0).max(0.0);
            well = well.children(vec![
                build_checkerboard(inner_size, inner_size, CHECKER_SIZE),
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

        {
            well = well
                .role(Role::ColorWell)
                .label(self.label.as_deref().unwrap_or("Color"))
                // The colour itself, as the hex a reader can repeat back.
                .a11y_value(hsv.to_hex_string())
                .a11y_expanded(self.state.open.get())
                .a11y_disabled(self.disabled);
        }

        if self.disabled {
            return well;
        }

        let open_for_key = self.state.open.clone();
        well = super::focus::focus_on_itself(
            well.focusable(true).tab_index(0),
            focus.style,
            focus.width,
            focus.color,
            focus.offset,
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
                let mut picker = color_picker(&hsv_signal)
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
        assert!(
            (back.alpha() - 0.8).abs() < 1e-3,
            "alpha survives: {}",
            back.alpha()
        );
        assert!(!state.open.get(), "popover starts closed");
    }

    #[test]
    fn seed_replaces_picker_color() {
        let state = ColorSwatchState::new(Color::srgba(1.0, 0.0, 0.0, 1.0));
        state.seed(Color::srgba(0.0, 0.0, 1.0, 0.5));
        let c = state.color();
        assert!(
            c.linear_b() > 0.9 && c.linear_r() < 0.1,
            "seed replaced red with blue"
        );
        assert!((c.alpha() - 0.5).abs() < 1e-3);
    }

    #[test]
    fn seed_preserves_hue_when_gray_matches() {
        let state = ColorSwatchState::new(Color::WHITE);
        state.hsv.set(Hsv {
            h: 210.0,
            s: 0.0,
            v: 0.5,
            a: 1.0,
        });
        let gray = state.color();
        state.seed(gray);
        assert!(
            (state.hsv.get_untracked().h - 210.0).abs() < 1e-3,
            "re-seeding the same gray must not snap hue to 0"
        );
    }

    #[test]
    fn builder_defaults() {
        let state = ColorSwatchState::new(Color::WHITE);
        let swatch = color_swatch(&state);
        assert!(swatch.size.is_none());
        assert!(swatch.control_size.is_none());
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
            .filter(|(_, _, reg, _)| matches!(reg, crate::overlay::OverlayRegistration::Popover(_)))
            .count();
        assert_eq!(popovers, 1, "swatch registers exactly one popover");
    }
}
