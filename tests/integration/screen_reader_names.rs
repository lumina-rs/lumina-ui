//! A control is named by the caption beside it.
//!
//! A field's caption is a separate view, so nothing connects the two unless
//! the composer says so: a slider under "Temperature" announces its position
//! and not what it sets. `field` and `form().field` write the relation, and
//! these are the proof they write it onto the view that carries the control's
//! role — not the container around it, where a name reaches no one.

use lumina::a11y::Role;
use lumina::{Signal, View, ViewTree};
use lumina_ui::{TextFieldState, Viewport, field, form, slider, text_input, viewport};

/// The key a laid-out tree's first view with `role` is named by, and the text
/// of the view that key belongs to — what a screen reader ends up announcing.
#[track_caller]
fn name_of(view: View, role: Role) -> (String, String) {
    let mut tree = ViewTree::new(view).expect("builds a tree");
    tree.compute_layout(400.0, 300.0).expect("layout succeeds");

    let mut caption_key = None;
    tree.for_each_view(|v| {
        if caption_key.is_none() && v.a11y().role == role {
            caption_key = v.a11y().labelled_by.clone();
        }
    });
    let caption_key = caption_key.unwrap_or_else(|| panic!("no view with role {role:?} is named"));

    let mut text = None;
    tree.for_each_view(|v| {
        if v.get_key() == Some(caption_key.as_str()) {
            text = v.text_content().map(|content| content.text.clone());
        }
    });
    let text = text.unwrap_or_else(|| panic!("no view keyed {caption_key} holds text"));
    (caption_key, text)
}

#[test]
fn a_field_names_the_control_under_its_caption() {
    let value = Signal::new(20.0);
    let (_, text) = name_of(field("Temperature", slider(&value)), Role::Slider);
    assert_eq!(text, "Temperature");
}

/// A form lays its fields out in one column when the viewport is compact and
/// in label/field grid tracks when it is wide. Both build the pair, so both
/// have to name it.
#[test]
fn a_form_field_names_its_control_at_every_width() {
    for width in [400.0, 1200.0] {
        let email = TextFieldState::new("");
        viewport().set(Viewport {
            width,
            height: 800.0,
        });
        let form = form().field("Email", text_input(&email)).build();
        viewport().set(Viewport::FALLBACK);

        let (_, text) = name_of(form, Role::TextField);
        assert_eq!(text, "Email", "at {width}px");
    }
}

/// Two fields in one tree name two captions: a key shared between them would
/// be two nodes with one id, which is an accessibility update AccessKit
/// rejects.
#[test]
fn every_field_names_its_own_caption() {
    let first = TextFieldState::new("");
    let second = TextFieldState::new("");
    let view = form()
        .field("Given name", text_input(&first))
        .field("Family name", text_input(&second))
        .build();

    let mut tree = ViewTree::new(view).expect("builds a tree");
    tree.compute_layout(400.0, 300.0).expect("layout succeeds");

    let mut names = Vec::new();
    tree.for_each_view(|v| {
        if v.a11y().role == Role::TextField {
            names.push(v.a11y().labelled_by.clone());
        }
    });
    assert_eq!(names.len(), 2, "both fields published");
    assert!(names.iter().all(Option::is_some), "both fields are named");
    assert_ne!(names[0], names[1], "each names its own caption");
}
