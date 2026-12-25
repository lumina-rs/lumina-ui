//! Value controls are operable from the keyboard.
//!
//! A control that only answers the pointer is unusable without one (WCAG
//! 2.1.1), and it is also the channel a screen reader's Increment and
//! Decrement ride. Focus is taken the way a keyboard user takes it — Tab
//! through the engine's traversal — and the keys are real key events, so what
//! these assert is what a keyboard does.

use lumina::api::shortcuts::Key;
use lumina::api::{KeyEvent, Modifiers};
use lumina::layout::InteractionContext;
use lumina::{Signal, Style, View, ViewTree};

/// Lays `control` out inside a root, Tabs to it, and returns the tree and
/// interaction state so keys can be sent.
#[track_caller]
fn focused(control: View) -> (ViewTree, InteractionContext) {
    let root = View::new()
        .style(Style::new().width(400.0).height(200.0).column())
        .child(control);
    let mut tree = ViewTree::new(root).expect("builds a tree");
    tree.compute_layout(400.0, 200.0).expect("layout");
    let mut ctx = InteractionContext::new();
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
    (tree, ctx)
}

fn press(tree: &mut ViewTree, ctx: &mut InteractionContext, key: Key) {
    tree.handle_key_event(ctx, KeyEvent::down(key, Modifiers::default()));
}

#[test]
fn tab_reaches_a_slider() {
    let value = Signal::new(50.0);
    let (_tree, ctx) = focused(slider(&value));
    assert!(ctx.focused().is_some(), "a slider takes keyboard focus");
}

fn slider(value: &Signal<f32>) -> View {
    lumina_ui::slider(value)
        .key("volume")
        .range(0.0, 100.0)
        .step(5.0)
        .build()
}

#[test]
fn arrow_keys_move_a_slider_by_its_step() {
    let value = Signal::new(50.0);
    let (mut tree, mut ctx) = focused(slider(&value));

    press(&mut tree, &mut ctx, Key::Right);
    assert_eq!(value.get_untracked(), 55.0);
    press(&mut tree, &mut ctx, Key::Up);
    assert_eq!(value.get_untracked(), 60.0);
    press(&mut tree, &mut ctx, Key::Left);
    assert_eq!(value.get_untracked(), 55.0);
    press(&mut tree, &mut ctx, Key::Down);
    assert_eq!(value.get_untracked(), 50.0);
}

#[test]
fn home_and_end_take_a_slider_to_its_ends() {
    let value = Signal::new(50.0);
    let (mut tree, mut ctx) = focused(slider(&value));

    press(&mut tree, &mut ctx, Key::Home);
    assert_eq!(value.get_untracked(), 0.0);
    press(&mut tree, &mut ctx, Key::End);
    assert_eq!(value.get_untracked(), 100.0);
}

/// The page keys are the coarse adjustment, a tenth of the range, so a long
/// scale does not need twenty presses.
#[test]
fn page_keys_move_a_slider_in_larger_jumps() {
    let value = Signal::new(50.0);
    let (mut tree, mut ctx) = focused(slider(&value));

    press(&mut tree, &mut ctx, Key::PageUp);
    assert_eq!(value.get_untracked(), 60.0);
    press(&mut tree, &mut ctx, Key::PageDown);
    assert_eq!(value.get_untracked(), 50.0);
}

#[test]
fn a_slider_stops_at_its_ends_and_tells_the_app_each_move() {
    let value = Signal::new(95.0);
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let control = lumina_ui::slider(&value)
        .key("volume")
        .range(0.0, 100.0)
        .step(5.0)
        .on_change({
            let heard = heard.clone();
            move |v: f32| heard.borrow_mut().push(v)
        })
        .build();
    let (mut tree, mut ctx) = focused(control);

    press(&mut tree, &mut ctx, Key::Right);
    press(&mut tree, &mut ctx, Key::Right);

    assert_eq!(value.get_untracked(), 100.0, "clamped at the maximum");
    assert_eq!(*heard.borrow(), [100.0], "no change, no notification");
}

/// A continuous slider has no step of its own, so the keys move it by a
/// hundredth of its range — fine enough to land anywhere, coarse enough to
/// cross the scale.
#[test]
fn a_slider_without_a_step_moves_by_a_fraction_of_its_range() {
    let value = Signal::new(0.5);
    let control = lumina_ui::slider(&value).key("mix").range(0.0, 1.0).build();
    let (mut tree, mut ctx) = focused(control);

    press(&mut tree, &mut ctx, Key::Right);
    assert!(
        (value.get_untracked() - 0.51).abs() < 1e-5,
        "{}",
        value.get_untracked()
    );
}

#[test]
fn a_disabled_slider_takes_no_focus() {
    let value = Signal::new(50.0);
    let control = lumina_ui::slider(&value)
        .key("volume")
        .range(0.0, 100.0)
        .disabled(true)
        .build();
    let (_tree, ctx) = focused(control);
    assert_eq!(ctx.focused(), None);
}

// =============================================================================
// Tab order
// =============================================================================

/// Tab reaches a value control where it is laid out. The controls ask for a
/// tab index of zero, the web's "in document order", which must not move
/// them ahead of the buttons around them.
#[test]
fn tab_reaches_value_controls_where_they_are_laid_out() {
    let (volume, x, y) = (Signal::new(50.0), Signal::new(0.5), Signal::new(0.5));
    let root = View::new()
        .style(Style::new().width(400.0).height(600.0).column())
        .children(vec![
            lumina_ui::button("Before").key("before").build(),
            slider(&volume),
            lumina_ui::widgets::xy_pad(&x, &y).key("pad").build(),
            lumina_ui::button("After").key("after").build(),
        ]);
    let mut tree = ViewTree::new(root).expect("builds a tree");
    tree.compute_layout(400.0, 600.0).expect("layout");
    let mut ctx = InteractionContext::new();

    let lap: Vec<String> = (0..5)
        .map(|_| {
            press(&mut tree, &mut ctx, Key::Tab);
            ctx.focused().expect("Tab focuses a control").to_owned()
        })
        .collect();
    assert_eq!(lap, ["before", "volume", "pad", "after", "before"]);
}

// =============================================================================
// number_input
// =============================================================================

#[test]
fn arrow_keys_step_a_number_input() {
    let state = lumina_ui::widgets::NumberInputState::new(7.0);
    let control = lumina_ui::widgets::number_input(&state)
        .key("count")
        .range(0.0, 100.0)
        .step(1.0)
        .build();
    let (mut tree, mut ctx) = focused(control);

    press(&mut tree, &mut ctx, Key::Up);
    assert_eq!(state.get_untracked(), 8.0);
    press(&mut tree, &mut ctx, Key::Down);
    press(&mut tree, &mut ctx, Key::Down);
    assert_eq!(state.get_untracked(), 6.0);
}

/// The page keys are the number input's coarse adjustment. Home and End are
/// not: focusing the field starts an edit, so they stay the caret's, as they
/// are in any text field.
#[test]
fn page_keys_move_a_number_input_in_larger_jumps() {
    let state = lumina_ui::widgets::NumberInputState::new(50.0);
    let control = lumina_ui::widgets::number_input(&state)
        .key("count")
        .range(0.0, 100.0)
        .step(1.0)
        .build();
    let (mut tree, mut ctx) = focused(control);

    press(&mut tree, &mut ctx, Key::PageUp);
    assert_eq!(state.get_untracked(), 60.0, "a tenth of the range");
    press(&mut tree, &mut ctx, Key::PageDown);
    press(&mut tree, &mut ctx, Key::PageDown);
    assert_eq!(state.get_untracked(), 40.0);
}

// =============================================================================
// The same channel, driven by assistive technology
// =============================================================================
//
// A screen reader's Increment and Decrement press the arrow key the control
// already answers, so these need no widget support of their own — which is
// the point of routing them that way.

#[test]
fn a_screen_reader_can_step_a_slider() {
    use lumina::a11y::{AccessibilityAction, Role};

    let value = Signal::new(50.0);
    let (mut tree, mut ctx) = focused(slider(&value));
    let mut target = None;
    tree.for_each_view(|v| {
        if target.is_none() && v.a11y().role == Role::Slider {
            target = Some(v.id());
        }
    });
    let target = target.expect("the slider publishes its role");

    assert!(tree.perform_accessibility_action(&mut ctx, AccessibilityAction::Increment(target)));
    assert_eq!(value.get_untracked(), 55.0);
    assert!(tree.perform_accessibility_action(&mut ctx, AccessibilityAction::Decrement(target)));
    assert_eq!(value.get_untracked(), 50.0);
}

#[test]
fn a_screen_reader_can_step_a_number_input() {
    use lumina::a11y::{AccessibilityAction, Role};

    let state = lumina_ui::widgets::NumberInputState::new(7.0);
    let control = lumina_ui::widgets::number_input(&state)
        .key("count")
        .range(0.0, 10.0)
        .step(1.0)
        .build();
    let (mut tree, mut ctx) = focused(control);
    let mut target = None;
    tree.for_each_view(|v| {
        if target.is_none() && v.a11y().role == Role::TextField {
            target = Some(v.id());
        }
    });
    let target = target.expect("the field publishes its role");

    assert!(tree.perform_accessibility_action(&mut ctx, AccessibilityAction::Increment(target)));
    assert_eq!(state.get_untracked(), 8.0);
}

#[test]
fn text_input_and_number_input_propagate_unhandled_command_chords() {
    use lumina::{InteractionContext, KeyEvent, ViewTree};
    use lumina_ui::widgets::{NumberInputState, TextFieldState, number_input, text_input};

    let text_state = TextFieldState::new("hello");
    let num_state = NumberInputState::new(10.0);
    let root = View::new()
        .style(lumina::Style::new().column().width(320.0).height(160.0))
        .children(vec![
            text_input(&text_state).key("ti").build(),
            number_input(&num_state).key("ni").build(),
        ]);

    let mut tree = ViewTree::new(root).expect("tree");
    let mut ctx = InteractionContext::new();
    tree.compute_layout(320.0, 160.0).expect("layout");

    let primary = if lumina::platform::mac_keyboard_conventions() {
        Modifiers {
            meta: true,
            ..Default::default()
        }
    } else {
        Modifiers {
            ctrl: true,
            ..Default::default()
        }
    };

    for key_name in ["ti", "ni"] {
        ctx.set_focused(Some(std::borrow::Cow::Borrowed(key_name)));
        assert!(
            !tree.handle_key_event(
                &mut ctx,
                KeyEvent::Down {
                    key: Key::D,
                    modifiers: primary,
                },
            ),
            "{key_name} must propagate Primary+D"
        );
        assert!(
            tree.handle_key_event(
                &mut ctx,
                KeyEvent::Down {
                    key: Key::A,
                    modifiers: primary,
                },
            ),
            "{key_name} must consume Primary+A"
        );
    }
}
