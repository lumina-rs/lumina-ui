//! Every interactive widget's root meets the theme's minimum target size.
//!
//! `Density::min_target_size` is an accessibility requirement (WCAG 2.5.8
//! Target Size (Minimum)): a control must be at least that large in both
//! dimensions, or a pointer that is a finger or a shaky hand misses it. The
//! widgets enforce it with a `min_width`/`min_height` floor, which is a
//! guarantee rather than a check. This test is the proof, because the size a
//! floor produces is only knowable after layout.

use lumina::{Signal, ViewTree};
use lumina_ui::theme::ThemeContext;

/// Lays a widget out on its own and returns the root's size.
fn root_size(view: lumina::View) -> (f32, f32) {
    let root = view.key("target");
    let mut tree = ViewTree::new(root).expect("widget builds a tree");
    // Generous bounds: a floor should hold because the widget asks for it,
    // never because the window squeezed it.
    tree.compute_layout(800.0, 600.0).expect("layout succeeds");
    let (_, bounds) = tree.view_by_key("target").expect("root is keyed");
    (bounds.width, bounds.height)
}

#[track_caller]
fn assert_meets_minimum(what: &str, view: lumina::View) {
    let floor = ThemeContext::current_theme().density().min_target_size;
    let (w, h) = root_size(view);
    assert!(
        w >= floor && h >= floor,
        "{what} lays out {w}x{h}, below the {floor}px minimum target size"
    );
}

#[test]
fn unlabelled_controls_meet_the_minimum_target_size() {
    // The unlabelled case is the hard one: nothing else is propping the
    // control up to a comfortable size.
    let on = Signal::new(true);
    assert_meets_minimum("checkbox", lumina_ui::checkbox(true, "").build());
    assert_meets_minimum("radio_button", lumina_ui::radio_button("", true).build());
    assert_meets_minimum("toggle", lumina_ui::toggle(&on, "").build());
    assert_meets_minimum("button", lumina_ui::button("").build());
}

#[test]
fn labelled_controls_meet_the_minimum_target_size() {
    let on = Signal::new(true);
    assert_meets_minimum("checkbox", lumina_ui::checkbox(true, "Remember me").build());
    assert_meets_minimum("toggle", lumina_ui::toggle(&on, "Dark mode").build());
    assert_meets_minimum("button", lumina_ui::button("Save").build());
    assert_meets_minimum(
        "radio_button",
        lumina_ui::radio_button("Weekly", true).build(),
    );
}

#[test]
fn text_entry_meets_the_minimum_target_size() {
    let field = lumina_ui::TextFieldState::new("");
    assert_meets_minimum("text_input", lumina_ui::widgets::text_input(&field).build());
}
