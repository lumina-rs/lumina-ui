//! Toasts (CPU tree, keyboard, and timing tests): action & dismissible card
//! layout, light/dark layout parity, keyboard traversal, focus toggle, and
//! hover/focus auto-dismiss timers.

use lumina::layout::{Rect, ViewTree};
use lumina::{Color, View, ViewId};
use lumina_ui::overlay::ToastLayerExt;
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::{ToastHost, ToastVariant, toast};

use crate::common::inspect::{
    bounds, children, labelled, page, style, text_color, text_run, text_view, theme,
};
use crate::common::{TreeTestHarness, scenes, tree_harness};

const TOAST_WIDTH: u32 = 500;
const TOAST_HEIGHT: u32 = 300;
const ACTION_HEIGHT: u32 = 200;
const HOST_WIDTH: u32 = 420;
const HOST_HEIGHT: u32 = 320;

/// The dismissible scene's wrapping message.
const LONG: &str = "Connection lost — changes are not being saved";

/// The colour `variant` accents its card with in `theme`.
fn accent(theme: &dyn Theme, variant: ToastVariant) -> Color {
    let colors = theme.colors();
    match variant {
        ToastVariant::Info => colors.primary,
        ToastVariant::Success => colors.success,
        ToastVariant::Warning => colors.warning,
        ToastVariant::Error => colors.error,
        other => unreachable!("unhandled toast variant {other:?}"),
    }
}

/// The fill of a `variant` card in `theme`: the theme's background for the
/// variant, or its card background tinted toward the accent.
fn tint(theme: &dyn Theme, variant: ToastVariant) -> Color {
    let (colors, t) = (theme.colors(), theme.toast());
    let base = t.background.unwrap_or(colors.surface_elevated);
    let (set, amount) = match variant {
        ToastVariant::Info => (t.info_background, 0.08),
        ToastVariant::Success => (t.success_background, 0.08),
        ToastVariant::Warning => (t.warning_background, 0.10),
        ToastVariant::Error => (t.error_background, 0.08),
        other => unreachable!("unhandled toast variant {other:?}"),
    };
    set.unwrap_or_else(|| base.lerp(accent(theme, variant), amount))
}

/// The bottom edge of `r`.
fn bottom(r: Rect) -> f32 {
    r.y + r.height
}

/// The right edge of `r`.
fn right(r: Rect) -> f32 {
    r.x + r.width
}

/// Whether `inner` lies inside `outer`.
fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && right(inner) <= right(outer)
        && bottom(inner) <= bottom(outer)
}

/// The vertical centre of `r`.
fn middle(r: Rect) -> f32 {
    r.y + r.height / 2.0
}

/// The toast card announcing `message`: its accent bar first, its message
/// next.
#[track_caller]
fn toast_card(tree: &ViewTree, message: &str) -> (ViewId, Vec<ViewId>) {
    let card = labelled(tree, message);
    let parts = children(tree, card);
    assert_eq!(
        parts[1],
        text_view(tree, message),
        "the message follows the bar"
    );
    (card, parts)
}

/// The box `message`'s lines fill, and how many lines it was laid out on.
#[track_caller]
fn text_block(tree: &ViewTree, message: &str) -> (Rect, f32) {
    let run = text_run(tree, message);
    let lines = (run.height / run.line_height).round();
    (Rect::new(run.x, run.y, run.width, run.height), lines)
}

/// Asserts `message`'s text block is centred between its card's top and
/// bottom, so a wrapped message sits no lower than a short one.
#[track_caller]
fn assert_centred(tree: &ViewTree, card: ViewId, message: &str) {
    let (c, (t, _)) = (bounds(tree, card), text_block(tree, message));
    let (above, below) = (t.y - c.y, bottom(c) - bottom(t));
    assert!(
        (above - below).abs() <= 0.5,
        "{message} sits {above} below its card's top and {below} above its bottom"
    );
}

/// An action takes the variant's accent and ends the card at its padding,
/// after a left-aligned message; with no `.dismissible`, no close button
/// follows it.
#[test]
fn toast_with_action() {
    let mut harness = tree_harness(TOAST_WIDTH, ACTION_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::toast_with_action())
        .expect("layout");
    let tree = &tree;
    let theme = theme();
    let (card, parts) = toast_card(tree, "Item deleted");
    let action = text_view(tree, "Undo");
    assert_eq!(
        parts,
        [parts[0], text_view(tree, "Item deleted"), action],
        "bar, message and action, and no close button"
    );
    assert_eq!(
        text_color(tree, "Undo"),
        accent(&*theme, ToastVariant::Success),
        "the action's colour"
    );
    let border_right = tree.get_computed_border(card).unwrap_or([0.0; 4])[1];
    assert_eq!(
        right(bounds(tree, action)),
        right(bounds(tree, card)) - border_right - theme.toast().padding_horizontal,
        "the action ends at the card's border and padding"
    );
    assert_eq!(
        bounds(tree, parts[1]).x,
        right(bounds(tree, parts[0])) + 12.0,
        "the message starts a gap after the bar"
    );
    assert_centred(tree, card, "Item deleted");
}

/// Asserts the dismissible scene's cards: the long message wraps onto two
/// lines inside its card and the short one keeps one, each centred, with
/// the close button inside the card and centred on the message.
#[track_caller]
fn assert_dismissible(tree: &ViewTree) {
    for (message, lines) in [(LONG, 2.0), ("Item deleted", 1.0)] {
        let (card, parts) = toast_card(tree, message);
        let c = bounds(tree, card);
        let (block, laid) = text_block(tree, message);
        assert_eq!(laid, lines, "{message}'s lines");
        assert!(inside(block, c), "{message} lies inside its card");
        assert_centred(tree, card, message);
        let close = *parts.last().expect("a card has parts");
        assert!(
            inside(bounds(tree, close), c),
            "{message}'s close button lies inside its card"
        );
        // Both boxes are laid out on whole pixels, so centring the close
        // button in the message's height can round it half a pixel low.
        let (glyph, words) = (
            bounds(tree, children(tree, close)[0]),
            bounds(tree, parts[1]),
        );
        assert!(
            (middle(glyph) - middle(words)).abs() <= 0.5,
            "{message}'s close glyph {glyph:?} is centred on its message {words:?}"
        );
    }
}

/// `.dark()` cards on the dark page: laid out exactly as the light ones,
/// in the dark theme's fills and text.
#[test]
fn toast_dismissible_dark() {
    let mut harness = tree_harness(TOAST_WIDTH, TOAST_HEIGHT);
    let tree = harness
        .view_to_tree(scenes::toast_dismissible(true))
        .expect("layout");
    let tree = &tree;
    assert_dismissible(tree);
    let light = harness
        .view_to_tree(scenes::toast_dismissible(false))
        .expect("light scene");

    let dark = ThemeContext::current_dark();
    let t = dark.toast();
    let text = t.text_color.unwrap_or(dark.colors().text);
    for (message, variant) in [
        (LONG, ToastVariant::Error),
        ("Item deleted", ToastVariant::Info),
    ] {
        let (card, parts) = toast_card(tree, message);
        let (light_card, light_parts) = toast_card(&light, message);
        assert_eq!(
            bounds(tree, card),
            bounds(&light, light_card),
            "{message}'s card"
        );
        for (part, light_part) in parts.iter().zip(&light_parts) {
            assert_eq!(
                bounds(tree, *part),
                bounds(&light, *light_part),
                "{message}'s parts"
            );
        }
        assert_eq!(
            style(tree, card).background,
            tint(&*dark, variant),
            "{message}'s fill"
        );
        assert_eq!(text_color(tree, message), text, "{message}'s text");
    }
    assert_eq!(
        text_color(tree, "Undo"),
        accent(&*dark, ToastVariant::Info),
        "the action's colour"
    );
    assert!(page().luminance() > 0.5, "the app is light");
}

// =============================================================================
// Keyboard
// =============================================================================

/// A page of two buttons, keyed `before` and `after`, under a `ToastHost`,
/// driven from the keyboard as the runner drives it.
struct Keyboard {
    harness: TreeTestHarness,
    tree: ViewTree,
    host: ToastHost,
}

impl Keyboard {
    /// The page under a host with no timer: every toast stays.
    fn new() -> Self {
        Self::under(|_| ToastHost::new())
    }

    /// The page under a host that dismisses its toasts on the harness's
    /// timers, which [`advance`](Self::advance) runs.
    fn timed() -> Self {
        Self::under(|harness| {
            let state = harness.interaction_state_mut();
            ToastHost::with_timer(state.timer_handle())
        })
    }

    fn under(host: impl FnOnce(&mut TreeTestHarness) -> ToastHost) -> Self {
        use lumina_ui::widgets::button;
        let mut harness = tree_harness(HOST_WIDTH, HOST_HEIGHT);
        let host = host(&mut harness);
        let page = View::new()
            .child(button("Before").key("before").build())
            .child(button("After").key("after").build())
            .toasts(&host);
        let tree = harness.view_to_tree(page).expect("tree");
        Self {
            harness,
            tree,
            host,
        }
    }

    /// Shows a toast that stays, offering `action`, and returns how often
    /// the action has run.
    fn show(&mut self, message: &str, action: &str) -> std::rc::Rc<std::cell::Cell<u32>> {
        let runs = std::rc::Rc::new(std::cell::Cell::new(0));
        let card = toast(message).action(action).on_action({
            let runs = runs.clone();
            move || runs.set(runs.get() + 1)
        });
        self.host.show(card, std::time::Duration::ZERO);
        self.frame();
        runs
    }

    /// Shows a toast offering `action` that dismisses itself after `seconds`.
    fn show_for(&mut self, message: &str, action: &str, seconds: u64) {
        self.host.show(
            toast(message).action(action),
            std::time::Duration::from_secs(seconds),
        );
        self.frame();
    }

    /// Lets `seconds` pass on the timers, then runs a frame.
    fn advance(&mut self, seconds: f32) {
        let state = self.harness.interaction_state_mut();
        state.tick_timers(seconds);
        self.frame();
    }

    /// Moves the pointer to (`x`, `y`) in the window, then runs a frame.
    fn point_at(&mut self, x: f32, y: f32) {
        self.harness.pointer(
            &mut self.tree,
            lumina::PointerEventKind::Move,
            lumina::PointerEvent::new(x, y),
        );
        self.frame();
    }

    /// The middle of the card announcing `message`.
    fn middle_of(&self, message: &str) -> (f32, f32) {
        let stack = self
            .tree
            .overlays()
            .map(|o| &o.tree)
            .find(|t| t.find_view_by_key("toast-stack").is_some())
            .expect("the stack is an overlay");
        let card = bounds(stack, labelled(stack, message));
        (card.x + card.width / 2.0, card.y + card.height / 2.0)
    }

    /// One frame of the runner's loop as far as focus goes: the layout, where
    /// the resolver rebuilds the stack, then the callbacks that build
    /// registered.
    fn frame(&mut self) {
        self.harness.layout(&mut self.tree).expect("layout");
        lumina_ui::run_post_build(self.harness.interaction_state_mut());
    }

    fn press(&mut self, key: lumina::Key) {
        let state = self.harness.interaction_state_mut();
        self.tree.handle_key_event(
            state,
            lumina::KeyEvent::down(key, lumina::Modifiers::default()),
        );
        self.frame();
    }

    fn focused(&mut self) -> Option<String> {
        let state = self.harness.interaction_state_mut();
        state.focused().map(str::to_owned)
    }

    /// Presses Tab `presses` times and returns what each landed on.
    fn tab(&mut self, presses: usize) -> Vec<String> {
        (0..presses)
            .map(|_| {
                self.press(lumina::Key::Tab);
                self.focused().expect("Tab focuses a view")
            })
            .collect()
    }
}

/// Tab reaches a toast's buttons after the page's own controls, and goes on
/// round to the first of those.
#[test]
fn tab_reaches_a_toasts_buttons_after_the_pages_controls() {
    let mut keyboard = Keyboard::new();
    keyboard.show("Item deleted", "Undo");

    assert_eq!(
        keyboard.tab(5),
        [
            "before",
            "after",
            "toast-0-action",
            "toast-0-dismiss",
            "before"
        ]
    );
}

/// Space on a toast's action runs it and the toast goes. Focus does not stay
/// on a button that is gone: the next Tab starts from the page's first
/// control.
#[test]
fn space_on_a_toasts_action_runs_it() {
    let mut keyboard = Keyboard::new();
    let undone = keyboard.show("Item deleted", "Undo");
    assert_eq!(keyboard.tab(3)[2], "toast-0-action");

    keyboard.press(lumina::Key::Space);

    assert_eq!(undone.get(), 1);
    assert_eq!(keyboard.host.visible_count(), 0);
    assert_eq!(keyboard.focused(), None);
    assert_eq!(keyboard.tab(1), ["before"]);
}

/// Escape dismisses the toast one of whose buttons has keyboard focus,
/// without running its action.
#[test]
fn escape_dismisses_the_focused_toast() {
    let mut keyboard = Keyboard::new();
    let undone = keyboard.show("Item deleted", "Undo");
    assert_eq!(keyboard.tab(3)[2], "toast-0-action");

    keyboard.press(lumina::Key::Escape);

    assert_eq!(keyboard.host.visible_count(), 0);
    assert_eq!(undone.get(), 0);
}

/// The focus shortcut's action moves focus onto the newest toast's first
/// button, and asked again moves it back to the view it came from.
#[test]
fn toggling_focus_goes_to_the_newest_toast_and_back() {
    let mut keyboard = Keyboard::new();
    keyboard.show("Item deleted", "Undo");
    keyboard.show("Upload failed", "Retry");
    assert_eq!(keyboard.tab(2)[1], "after");

    assert!(keyboard.host.toggle_focus());
    keyboard.frame();
    assert_eq!(keyboard.focused().as_deref(), Some("toast-1-action"));

    assert!(keyboard.host.toggle_focus());
    keyboard.frame();
    assert_eq!(keyboard.focused().as_deref(), Some("after"));
}

/// A toast dismissed from the keyboard gives focus back to the view the
/// shortcut took it from.
#[test]
fn a_dismissed_toast_returns_focus_to_where_it_was_taken_from() {
    let mut keyboard = Keyboard::new();
    keyboard.show("Item deleted", "Undo");
    assert_eq!(keyboard.tab(2)[1], "after");
    assert!(keyboard.host.toggle_focus());
    keyboard.frame();
    assert_eq!(keyboard.focused().as_deref(), Some("toast-0-action"));

    keyboard.press(lumina::Key::Escape);

    assert_eq!(keyboard.host.visible_count(), 0);
    assert_eq!(keyboard.focused().as_deref(), Some("after"));
}

/// With no toast to focus, asking for focus does nothing and says so.
#[test]
fn toggling_focus_without_a_toast_does_nothing() {
    let mut keyboard = Keyboard::new();
    assert_eq!(keyboard.tab(1), ["before"]);

    assert!(!keyboard.host.toggle_focus());
    keyboard.frame();

    assert_eq!(keyboard.focused().as_deref(), Some("before"));
}

// =============================================================================
// Timing
// =============================================================================

/// A toast with keyboard focus does not expire however long focus stays, and
/// once focus leaves it runs out the time it had left.
#[test]
fn a_focused_toast_waits_and_then_runs_out_its_time() {
    let mut keyboard = Keyboard::timed();
    keyboard.show_for("Item deleted", "Undo", 4);
    keyboard.advance(1.0);
    assert_eq!(keyboard.tab(3)[2], "toast-0-action");

    keyboard.advance(60.0);
    assert_eq!(keyboard.host.visible_count(), 1, "held while focused");

    // A timed toast has no dismiss button, so its action is the last stop
    // and Tab goes on round to the page.
    assert_eq!(keyboard.tab(1), ["before"]);
    keyboard.advance(2.9);
    assert_eq!(keyboard.host.visible_count(), 1, "3 s were left");
    keyboard.advance(0.2);
    assert_eq!(keyboard.host.visible_count(), 0);
}

/// The pointer over one toast holds every toast's timer, so none leaves and
/// reflows the stack under it. When the pointer goes they all run on.
#[test]
fn the_pointer_over_a_toast_holds_the_whole_stack() {
    let mut keyboard = Keyboard::timed();
    keyboard.show_for("Item deleted", "Undo", 4);
    keyboard.show_for("Upload failed", "Retry", 4);

    let (x, y) = keyboard.middle_of("Upload failed");
    keyboard.point_at(x, y);
    keyboard.advance(60.0);
    assert_eq!(keyboard.host.visible_count(), 2, "held while hovered");

    keyboard.point_at(4.0, 4.0);
    keyboard.advance(3.9);
    assert_eq!(keyboard.host.visible_count(), 2, "4 s were left");
    keyboard.advance(0.2);
    assert_eq!(keyboard.host.visible_count(), 0);
}

/// A toast that arrives while the stack is held waits with the rest.
#[test]
fn a_toast_shown_while_the_stack_is_held_waits_too() {
    let mut keyboard = Keyboard::timed();
    keyboard.show_for("Item deleted", "Undo", 4);
    let (x, y) = keyboard.middle_of("Item deleted");
    keyboard.point_at(x, y);

    keyboard.show_for("Upload failed", "Retry", 4);
    keyboard.advance(60.0);

    assert_eq!(keyboard.host.visible_count(), 2);
}
