//! Height-animated collapsible container for accordions and expandable panels.
//!
//! [`collapsible`] wraps any `View` so toggling `open` springs the container's
//! laid-out height between `0` and its natural content height via the engine's
//! axis-scoped layout spring ([`View::height_transition`]). Siblings below
//! reflow in lockstep on every frame without rebuilding the view tree, width
//! tracks container resizes (e.g. a split-view divider drag) immediately, and
//! reduced motion lands at once.
//!
//! While collapsed, the body remains clipped at `0px` and marked
//! [`Style::set_inert`](lumina::Style::set_inert) +
//! [`View::a11y_hidden`](lumina::View::a11y_hidden), so closing smoothly clips
//! the live content away rather than collapsing an empty box, while keeping
//! hidden controls unreachable by pointer, Tab focus, and screen readers.
//!
//! # Example
//!
//! ```ignore
//! use lumina::Signal;
//! use lumina_ui::widgets::collapsible;
//!
//! let expanded = Signal::new(false);
//! let panel = collapsible(expanded.get(), details_view())
//!     .key("details-drawer")
//!     .build();
//! ```

use lumina::{Overflow, Space, Style, Transition, View};

use crate::theme::ThemeContext;

/// Builder for a height-animated collapsible container.
///
/// Created via [`collapsible`]. Configure with optional `.key(...)` and
/// `.transition(...)`, then call `.build()` (or convert directly into a
/// [`View`]).
pub struct Collapsible {
    open: bool,
    body: View,
    key: Option<String>,
    transition: Option<Transition>,
}

impl Collapsible {
    fn new(open: bool, body: View) -> Self {
        Self {
            open,
            body,
            key: None,
            transition: None,
        }
    }

    /// Sets an explicit stable key for the collapsible container.
    ///
    /// The engine tracks the height spring by this key across rebuilds. The
    /// default key is scoped per component, so callers only need an explicit
    /// key when the collapsible may reorder among siblings or when tests query
    /// it by key.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Overrides the spring transition used for height expansion and collapse.
    ///
    /// By default, `collapsible` uses the ambient theme's motion duration with
    /// zero bounce (critically damped) so opening never flashes blank space
    /// below the last row and closing settles cleanly at `0px`.
    pub fn transition(mut self, transition: Transition) -> Self {
        self.transition = Some(transition);
        self
    }

    /// Builds the height-animated collapsible [`View`].
    pub fn build(self) -> View {
        let transition = self.transition.unwrap_or_else(|| {
            let duration = ThemeContext::current_theme()
                .motion_profile()
                .transition()
                .duration();
            Transition::spring(duration, 0.0)
        });

        let mut outer_style = Style::new()
            .width_percent(100.0)
            .column()
            .gap(Space::Px(0.0))
            .overflow(Overflow::Hidden)
            .flex_shrink(0.0)
            .set_inert(!self.open);

        if !self.open {
            outer_style = outer_style.height(0.0);
        }

        // Keep the body inside a non-shrinking column so Taffy always lays it
        // out at its full natural height while the outer clip box springs
        // between `0px` and the natural height.
        let inner = View::new()
            .style(
                Style::new()
                    .width_percent(100.0)
                    .column()
                    .gap(Space::Px(0.0))
                    .flex_shrink(0.0),
            )
            .child(self.body);

        let key = self
            .key
            .unwrap_or_else(|| super::generate_widget_key("collapsible"));

        View::new()
            .key(key)
            .style(outer_style)
            .height_transition(transition)
            .a11y_hidden(!self.open)
            .child(inner)
    }
}

impl From<Collapsible> for View {
    fn from(c: Collapsible) -> Self {
        c.build()
    }
}

/// Creates a height-animated collapsible container for `body`.
///
/// When `open` flips between `false` and `true`, the container springs its
/// height between `0` and `body`'s natural height while clipping overflow and
/// pushing siblings below smoothly.
pub fn collapsible(open: bool, body: View) -> Collapsible {
    Collapsible::new(open, body)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{InteractionContext, Key, KeyEvent, Modifiers, Rect, Role, ViewTree};

    struct NoText;

    impl lumina::TextMeasurer for NoText {
        fn measure_text(
            &mut self,
            _text: &str,
            _font_size: f32,
            _line_height: f32,
            _max_width: Option<f32>,
            _font_weight: Option<u16>,
            _font_family: Option<&str>,
        ) -> (f32, f32) {
            (0.0, 0.0)
        }
    }

    const DT: f32 = 1.0 / 60.0;
    const W: f32 = 320.0;
    const H: f32 = 600.0;

    fn frame(ctx: &mut InteractionContext, tree: &mut ViewTree, width: f32) {
        ctx.layout_frame(tree, width, H, DT, &mut NoText)
            .expect("layout frame");
    }

    fn settle(ctx: &mut InteractionContext, tree: &mut ViewTree, width: f32) -> usize {
        for n in 1..=600 {
            frame(ctx, tree, width);
            if !tree.has_animating_sizes() {
                return n;
            }
        }
        panic!("collapsible height spring never settled");
    }

    fn bounds(tree: &ViewTree, key: &str) -> Rect {
        tree.view_by_key(key).expect(key).1
    }

    fn accordion_scene(open: bool, pane_width: f32) -> View {
        let body = View::new()
            .key("body-inner")
            .style(Style::new().width_percent(100.0).height(120.0))
            .child(
                View::new()
                    .key("hidden-btn")
                    .style(Style::new().size(60.0, 24.0))
                    .role(Role::Button)
                    .focusable(true)
                    .on_click(|| {}),
            );
        View::new()
            .style(
                Style::new()
                    .column()
                    .gap(Space::Px(0.0))
                    .width(pane_width)
                    .height(H),
            )
            .children(vec![
                View::new()
                    .key("header")
                    .style(Style::new().width_percent(100.0).height(30.0))
                    .role(Role::Button)
                    .focusable(true)
                    .on_click(|| {}),
                collapsible(open, body).key("drawer").build(),
                View::new()
                    .key("below")
                    .style(Style::new().width_percent(100.0).height(40.0)),
            ])
    }

    #[test]
    fn opens_and_closes_smoothly_and_moves_siblings_in_lockstep() {
        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(accordion_scene(false, W)).expect("tree");

        // Starts settled closed at 0px; sibling sits right under the 30px header.
        frame(&mut ctx, &mut tree, W);
        assert!(!tree.has_animating_sizes());
        assert_eq!(bounds(&tree, "drawer").height, 0.0);
        assert_eq!(bounds(&tree, "below").y, 30.0);

        // Open: height springs from 0 toward 120 while `below` moves in lockstep.
        tree.set_root(accordion_scene(true, W)).expect("open");
        frame(&mut ctx, &mut tree, W);
        assert!(tree.has_animating_sizes());
        let open_mid = bounds(&tree, "drawer").height;
        assert!(
            open_mid > 0.0 && open_mid < 120.0,
            "opening height should be mid-flight, got {open_mid}"
        );
        assert!(
            (bounds(&tree, "below").y - (30.0 + open_mid)).abs() < 0.01,
            "sibling must sit flush beneath animating drawer"
        );

        // While open, width changes (e.g. split-view drag) track immediately.
        settle(&mut ctx, &mut tree, W);
        assert_eq!(bounds(&tree, "drawer").height, 120.0);
        assert_eq!(bounds(&tree, "below").y, 150.0);

        tree.set_root(accordion_scene(true, 260.0)).expect("resize");
        frame(&mut ctx, &mut tree, W);
        assert!(!tree.has_animating_sizes());
        assert_eq!(bounds(&tree, "drawer").width, 260.0);

        // Close: height springs back down from 120 toward 0 with content still mounted.
        tree.set_root(accordion_scene(false, 260.0)).expect("close");
        frame(&mut ctx, &mut tree, W);
        assert!(tree.has_animating_sizes());
        let close_mid = bounds(&tree, "drawer").height;
        assert!(
            close_mid > 0.0 && close_mid < 120.0,
            "closing height should be mid-flight, got {close_mid}"
        );
        assert_eq!(
            bounds(&tree, "body-inner").height,
            120.0,
            "inner content keeps natural height so it clips cleanly instead of squishing"
        );

        settle(&mut ctx, &mut tree, W);
        assert_eq!(bounds(&tree, "drawer").height, 0.0);
        assert_eq!(bounds(&tree, "below").y, 30.0);
    }

    #[test]
    fn collapsed_body_is_inert_and_skipped_by_tab_focus() {
        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(accordion_scene(false, W)).expect("tree");
        frame(&mut ctx, &mut tree, W);

        // Tabbing twice stays on `header` and never enters the collapsed `hidden-btn`.
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert_eq!(ctx.focused(), Some("header"));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert_eq!(ctx.focused(), Some("header"));

        // Once expanded, Tab reaches `hidden-btn`.
        tree.set_root(accordion_scene(true, W)).expect("open");
        settle(&mut ctx, &mut tree, W);
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert_eq!(ctx.focused(), Some("hidden-btn"));
    }

    #[test]
    fn mid_flight_interrupt_reverses_from_current_height() {
        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(accordion_scene(false, W)).expect("tree");
        frame(&mut ctx, &mut tree, W);

        tree.set_root(accordion_scene(true, W)).expect("open");
        for _ in 0..4 {
            frame(&mut ctx, &mut tree, W);
        }
        let peak = bounds(&tree, "drawer").height;
        assert!(peak > 5.0 && peak < 115.0, "peak={peak}");

        // Interrupt back to closed: stays continuous and settles at 0.
        tree.set_root(accordion_scene(false, W)).expect("close");
        frame(&mut ctx, &mut tree, W);
        assert!(tree.has_animating_sizes());
        let after = bounds(&tree, "drawer").height;
        assert!(
            after > 0.0 && after < 120.0,
            "reversal continues smoothly from current height, got {after}"
        );
        settle(&mut ctx, &mut tree, W);
        assert_eq!(bounds(&tree, "drawer").height, 0.0);
    }
}
