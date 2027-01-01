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

/// Every form control without an inline caption accepts `.label(...)` directly
/// on its builder — and attaches that name to the semantic control node even
/// when validation wraps it with an error drawer. Captionless toggles,
/// checkboxes, and radio buttons accept `.a11y_label(...)`.
#[test]
fn widget_builders_publish_explicit_screen_reader_names() {
    use lumina_ui::ValidationResult;
    use lumina_ui::widgets::{
        NumberInputState, SelectState, ToolbarItem, checkbox, number_input, radio_button,
        radio_group, select_with_state, tabs, text_area, toggle, toolbar,
    };

    fn explicit_label_of(view: View, role: Role) -> Option<String> {
        let mut tree = ViewTree::new(view).expect("builds a tree");
        tree.compute_layout(600.0, 400.0).expect("layout succeeds");
        let mut found = None;
        tree.for_each_view(|v| {
            if found.is_none() && v.a11y().role == role {
                found = v.a11y().label.clone();
            }
        });
        found
    }

    let sel_state = SelectState::new(Some(0));
    assert_eq!(
        explicit_label_of(
            select_with_state(&["Dark", "Light"], &sel_state)
                .label("Theme")
                .validation(ValidationResult::Error("Required".into()))
                .build(),
            Role::ComboBox,
        )
        .as_deref(),
        Some("Theme"),
    );

    let tb_sel = Signal::new(Some(0usize));
    assert_eq!(
        explicit_label_of(
            toolbar(vec![ToolbarItem::select("Preset", ["A", "B"], &tb_sel)]).build(),
            Role::ComboBox,
        )
        .as_deref(),
        Some("Preset"),
    );

    let slide = Signal::new(0.5_f32);
    assert_eq!(
        explicit_label_of(slider(&slide).label("Cutaway X").build(), Role::Slider).as_deref(),
        Some("Cutaway X"),
    );

    let num = NumberInputState::new(16.0);
    assert_eq!(
        explicit_label_of(
            number_input(&num)
                .label("Outer radius")
                .validation(ValidationResult::Warning("Tight".into()))
                .build(),
            Role::TextField,
        )
        .as_deref(),
        Some("Outer radius"),
    );

    let txt = TextFieldState::new("");
    assert_eq!(
        explicit_label_of(
            text_input(&txt)
                .label("Filter shortcuts")
                .validation(ValidationResult::Error("Empty".into()))
                .build(),
            Role::TextField,
        )
        .as_deref(),
        Some("Filter shortcuts"),
    );

    let area = TextFieldState::new("");
    assert_eq!(
        explicit_label_of(
            text_area(&area)
                .label("Notes")
                .validation(ValidationResult::Error("Too short".into()))
                .build(),
            Role::TextField,
        )
        .as_deref(),
        Some("Notes"),
    );

    let on = Signal::new(true);
    assert_eq!(
        explicit_label_of(
            toggle(&on, "").a11y_label("Dark appearance").build(),
            Role::Switch,
        )
        .as_deref(),
        Some("Dark appearance"),
    );

    assert_eq!(
        explicit_label_of(
            checkbox(false, "").a11y_label("Select row").build(),
            Role::Checkbox,
        )
        .as_deref(),
        Some("Select row"),
    );

    assert_eq!(
        explicit_label_of(
            radio_button("", true).a11y_label("Nanometers").build(),
            Role::RadioButton,
        )
        .as_deref(),
        Some("Nanometers"),
    );

    let rg = Signal::new(0usize);
    assert_eq!(
        explicit_label_of(
            radio_group(&["nm", "Å"], &rg)
                .label("Display units")
                .build(),
            Role::Group,
        )
        .as_deref(),
        Some("Display units"),
    );

    let tab = Signal::new(0usize);
    assert_eq!(
        explicit_label_of(
            tabs(&["DRC", "PMF"], &tab).label("Analysis drawer").build(),
            Role::TabList,
        )
        .as_deref(),
        Some("Analysis drawer"),
    );
}
