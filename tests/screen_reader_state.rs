//! Every control publishes the state a screen reader must hear.
//!
//! A role alone says what a control *is*; without its state a screen reader
//! announces a checkbox that is never checked, a slider at no position, and a
//! text field with no text. The engine publishes what the view carries
//! (`AccessibilityAttrs`), so this is the proof that each widget carries it —
//! and it is asserted on a laid-out tree, the same shape the accessibility
//! bridge walks.

use lumina::a11y::Role;
use lumina::{Signal, View, ViewTree};
use lumina_ui::TextFieldState;

/// The attributes of the first view with `role`, in a laid-out tree.
#[track_caller]
fn published(view: View, role: Role) -> lumina::a11y::AccessibilityAttrs {
    let mut tree = ViewTree::new(view).expect("widget builds a tree");
    tree.compute_layout(400.0, 300.0).expect("layout succeeds");
    let mut found = None;
    tree.for_each_view(|v| {
        if found.is_none() && v.a11y().role == role {
            found = Some(v.a11y().clone());
        }
    });
    found.unwrap_or_else(|| panic!("no view with role {role:?}"))
}

#[test]
fn a_checkbox_reports_whether_it_is_checked() {
    for checked in [true, false] {
        let attrs = published(
            lumina_ui::checkbox(checked, "Remember me").build(),
            Role::Checkbox,
        );
        assert_eq!(attrs.checked, Some(checked));
        assert_eq!(attrs.label.as_deref(), Some("Remember me"));
    }
}

#[test]
fn a_toggle_reports_whether_it_is_on() {
    for on in [true, false] {
        let signal = Signal::new(on);
        let attrs = published(
            lumina_ui::toggle(&signal, "Dark mode").build(),
            Role::Switch,
        );
        assert_eq!(attrs.checked, Some(on));
    }
}

/// A radio's state travels as `checked`: platforms read a radio button's
/// selection from the toggled property (AT-SPI `Checked`), as they do a
/// checkbox's.
#[test]
fn a_radio_button_reports_whether_it_is_chosen() {
    for chosen in [true, false] {
        let attrs = published(
            lumina_ui::radio_button("Weekly", chosen).build(),
            Role::RadioButton,
        );
        assert_eq!(attrs.checked, Some(chosen));
    }
}

#[test]
fn a_tab_reports_whether_it_is_the_current_one() {
    let active = Signal::new(1usize);
    let attrs = published(
        lumina_ui::tabs(&["First", "Second"], &active).build(),
        Role::Tab,
    );
    assert_eq!(attrs.selected, Some(false), "the first tab is not current");
}

#[test]
fn a_text_field_reports_its_text_and_that_it_can_be_edited() {
    let field = TextFieldState::new("Ada");
    let attrs = published(
        lumina_ui::widgets::text_input(&field)
            .placeholder("Your name")
            .build(),
        Role::TextField,
    );
    assert_eq!(attrs.value.as_deref(), Some("Ada"), "the text is the value");
    assert_eq!(attrs.placeholder.as_deref(), Some("Your name"));
    assert!(attrs.editable, "an IME handler makes it editable");
    assert!(!attrs.multiline);
}

/// A disabled field takes no text, so it is not editable — and the engine
/// derives that from the handlers the widget does not install.
#[test]
fn a_disabled_text_field_is_not_editable() {
    let field = TextFieldState::new("Set by your administrator");
    let attrs = published(
        lumina_ui::widgets::text_input(&field)
            .disabled(true)
            .build(),
        Role::TextField,
    );
    assert!(!attrs.editable);
    assert!(attrs.disabled);
    assert_eq!(attrs.value.as_deref(), Some("Set by your administrator"));
}

#[test]
fn a_text_area_reports_that_it_takes_line_breaks() {
    let field = TextFieldState::new("First line\nSecond line");
    let attrs = published(
        lumina_ui::widgets::text_area(&field).build(),
        Role::TextField,
    );
    assert!(attrs.multiline, "the widget already tells the IME this");
    assert!(attrs.editable);
    assert_eq!(attrs.value.as_deref(), Some("First line\nSecond line"));
}

#[test]
fn a_password_field_never_publishes_its_text() {
    use lumina::{ImeContentKind, ImeContentType};

    let field = TextFieldState::new("hunter2");
    let attrs = published(
        lumina_ui::widgets::text_input(&field)
            .content_type(ImeContentType::new(ImeContentKind::Password))
            .build(),
        Role::TextField,
    );
    assert!(attrs.password, "so the published node withholds the text");
    assert!(attrs.editable, "typing into it still works");
}

/// A password field publishes its value as one bullet per character, and no
/// view inside it may publish the text another way: a view built from text
/// alone publishes that text as its name, so every name and value the bridge
/// would publish is checked.
#[test]
fn no_view_in_a_password_field_publishes_its_text() {
    use lumina::{ImeContentKind, ImeContentType};

    let field = TextFieldState::new("hunter2");
    // Revealed, the text view holds the text itself, and only its edit state
    // keeps it from being published as a caption.
    for (focused, revealed) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut tree = ViewTree::new(
            lumina_ui::widgets::text_input(&field)
                .content_type(ImeContentType::new(ImeContentKind::Password))
                .focused(focused)
                .reveal(revealed)
                .build(),
        )
        .expect("widget builds a tree");
        tree.compute_layout(400.0, 300.0).expect("layout succeeds");
        tree.for_each_view(|v| {
            let attrs = lumina::a11y::published_attrs(v);
            let value = attrs.published_value();
            for published in [attrs.label.as_deref(), value.as_deref()]
                .into_iter()
                .flatten()
            {
                assert!(
                    !published.contains("hunter2"),
                    "{:?} publishes {published:?} (focused: {focused}, revealed: {revealed})",
                    attrs.role
                );
            }
            if attrs.password {
                assert_eq!(value.as_deref(), Some("\u{2022}".repeat(7).as_str()));
            }
        });
    }
}

#[test]
fn a_number_input_reports_its_value_and_its_range() {
    let state = lumina_ui::widgets::NumberInputState::new(7.0);
    let attrs = published(
        lumina_ui::widgets::number_input(&state)
            .range(0.0, 10.0)
            .build(),
        Role::TextField,
    );
    assert_eq!(attrs.value.as_deref(), Some("7.00"), "the text it holds");
    assert_eq!(attrs.numeric_value, Some(7.0), "the number that text means");
    assert_eq!((attrs.value_min, attrs.value_max), (Some(0.0), Some(10.0)));
}

#[test]
fn a_slider_reports_its_position_in_its_range() {
    let value = Signal::new(25.0);
    let attrs = published(
        lumina_ui::slider(&value).range(0.0, 50.0).build(),
        Role::Slider,
    );
    assert_eq!(attrs.numeric_value, Some(25.0));
    assert_eq!((attrs.value_min, attrs.value_max), (Some(0.0), Some(50.0)));
}

#[test]
fn a_progress_bar_reports_how_far_along_it_is() {
    let attrs = published(lumina_ui::progress_bar(0.4).build(), Role::ProgressBar);
    let completion = attrs
        .numeric_value
        .expect("a bar with no value reads as indeterminate");
    assert!((completion - 0.4).abs() < 1e-6, "{completion}");
    assert_eq!((attrs.value_min, attrs.value_max), (Some(0.0), Some(1.0)));
}

// =============================================================================
// Setting a value from assistive technology
// =============================================================================
//
// A screen reader replaces a field's text by asking the engine to perform
// SetValue, which arrives at the field as `ImeEvent::ReplaceRange` — the same
// channel a platform text edit (web, Android) uses. A widget that watches only
// for a composition's `Commit` never hears it.

use lumina::a11y::AccessibilityAction;
use lumina::layout::InteractionContext;

/// Lays `view` out and performs SetValue on its first view with `role`.
/// Returns whether the engine did anything.
#[track_caller]
fn set_value(view: View, role: Role, value: &str) -> bool {
    let mut tree = ViewTree::new(view).expect("widget builds a tree");
    tree.compute_layout(400.0, 300.0).expect("layout succeeds");
    let mut target = None;
    tree.for_each_view(|v| {
        if target.is_none() && v.a11y().role == role {
            target = Some(v.id());
        }
    });
    let target = target.unwrap_or_else(|| panic!("no view with role {role:?}"));
    let mut ctx = InteractionContext::new();
    tree.perform_accessibility_action(
        &mut ctx,
        AccessibilityAction::SetValue {
            view: target,
            value: value.to_string(),
        },
    )
}

#[test]
fn a_screen_reader_can_replace_a_text_fields_text() {
    let field = TextFieldState::new("Ada");
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let view = lumina_ui::widgets::text_input(&field)
        .on_change({
            let heard = heard.clone();
            move |text: &str| heard.borrow_mut().push(text.to_string())
        })
        .build();

    assert!(set_value(view, Role::TextField, "Grace"));

    assert_eq!(field.get_untracked(), "Grace");
    assert_eq!(*heard.borrow(), ["Grace"], "the app hears the new text");
}

#[test]
fn a_screen_reader_can_replace_a_text_areas_text() {
    let field = TextFieldState::new("First");
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let view = lumina_ui::widgets::text_area(&field)
        .on_change({
            let heard = heard.clone();
            move |text: &str| heard.borrow_mut().push(text.to_string())
        })
        .build();

    assert!(set_value(view, Role::TextField, "Second\nThird"));

    assert_eq!(field.get_untracked(), "Second\nThird");
    assert_eq!(*heard.borrow(), ["Second\nThird"]);
}

/// A number set this way is committed: nothing follows a screen reader's
/// SetValue — no Enter, no blur — so the value must land without them.
#[test]
fn a_screen_reader_can_set_a_number() {
    let state = lumina_ui::widgets::NumberInputState::new(7.0);
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let view = lumina_ui::widgets::number_input(&state)
        .range(0.0, 100.0)
        .on_change({
            let heard = heard.clone();
            move |value: f32| heard.borrow_mut().push(value)
        })
        .build();

    assert!(set_value(view, Role::TextField, "42"));

    assert_eq!(*heard.borrow(), [42.0]);
}

/// Lays `view` out and performs SetTextSelection on its first view with `role`.
#[track_caller]
fn set_text_selection(view: View, role: Role, anchor: usize, focus: usize) -> bool {
    let mut tree = ViewTree::new(view).expect("widget builds a tree");
    tree.compute_layout(400.0, 300.0).expect("layout succeeds");
    let mut target = None;
    tree.for_each_view(|v| {
        if target.is_none() && v.a11y().role == role {
            target = Some(v.id());
        }
    });
    let target = target.unwrap_or_else(|| panic!("no view with role {role:?}"));
    let mut ctx = InteractionContext::new();
    tree.perform_accessibility_action(
        &mut ctx,
        AccessibilityAction::SetTextSelection {
            view: target,
            anchor,
            focus,
        },
    )
}

fn edit_selection_of(view: View) -> Option<(usize, usize)> {
    let mut tree = ViewTree::new(view).expect("rebuilt tree");
    tree.compute_layout(400.0, 300.0).expect("layout");
    let mut selection = None;
    tree.for_each_view(|v| {
        if let Some(info) = v.text_content().and_then(|t| t.edit_info.as_ref())
            && let Some(sel) = info.selection.as_ref()
        {
            selection = Some((sel.anchor, sel.active));
        }
    });
    selection
}

#[test]
fn a_screen_reader_can_move_a_text_fields_caret_and_selection() {
    let field = TextFieldState::new("Hello world");
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let view = lumina_ui::widgets::text_input(&field)
        .on_change({
            let heard = heard.clone();
            move |text: &str| heard.borrow_mut().push(text.to_string())
        })
        .build();

    assert!(set_text_selection(view, Role::TextField, 6, 11));

    assert_eq!(field.cursor(), 11);
    assert!(field.has_selection());
    assert_eq!(
        edit_selection_of(lumina_ui::widgets::text_input(&field).focused(true).build()),
        Some((6, 11))
    );
    assert!(
        heard.borrow().is_empty(),
        "moving selection is not a text change"
    );
}

#[test]
fn a_screen_reader_can_move_a_text_areas_caret_and_selection() {
    let field = TextFieldState::new("First\nSecond");
    let view = lumina_ui::widgets::text_area(&field).build();

    assert!(set_text_selection(view, Role::TextField, 12, 6));

    assert_eq!(field.cursor(), 6);
    assert!(field.has_selection());
    assert_eq!(
        edit_selection_of(lumina_ui::widgets::text_area(&field).focused(true).build()),
        Some((12, 6))
    );
}

#[test]
fn a_screen_reader_can_select_inside_a_number_input() {
    let state = lumina_ui::widgets::NumberInputState::new(12.34);
    let view = lumina_ui::widgets::number_input(&state)
        .range(0.0, 100.0)
        .build();

    assert!(set_text_selection(view, Role::TextField, 0, 2));

    let rebuilt = lumina_ui::widgets::number_input(&state)
        .range(0.0, 100.0)
        .focused(true)
        .build();
    assert_eq!(edit_selection_of(rebuilt), Some((0, 2)));
}

// =============================================================================
// Controls whose state is a choice, a colour, or a position
// =============================================================================

#[test]
fn a_menu_item_reports_its_check_state_and_its_shortcut() {
    use lumina::{Key, Modifier, Shortcut};
    use lumina_ui::widgets::{menu, menu_item};

    use lumina_ui::MenuEntry;

    let view = menu(vec![
        MenuEntry::Item(menu_item("Save").shortcut(Shortcut::new(Modifier::Primary, Key::S))),
        MenuEntry::Item(menu_item("Word wrap").checked(true)),
        MenuEntry::Item(menu_item("Plain command")),
    ])
    .build();
    let mut tree = ViewTree::new(view).expect("menu builds a tree");
    tree.compute_layout(400.0, 300.0).expect("layout succeeds");
    let mut items = Vec::new();
    tree.for_each_view(|v| {
        if v.a11y().role == Role::MenuItem {
            items.push(v.a11y().clone());
        }
    });

    assert_eq!(items.len(), 3, "one node per item");
    assert!(
        items[0].keyboard_shortcut.is_some(),
        "Save announces its shortcut"
    );
    assert_eq!(items[0].checked, None, "a command has no check state");
    assert_eq!(items[1].checked, Some(true), "a checked item says so");
    assert_eq!(items[2].checked, None);
}

#[test]
fn a_select_reports_its_chosen_option_and_whether_it_is_open() {
    let chosen = Signal::new(Some(1usize));
    let open = Signal::new(false);
    let attrs = published(
        lumina_ui::widgets::select(&["Name", "Date"], &chosen, &open).build(),
        Role::ComboBox,
    );
    assert_eq!(attrs.value.as_deref(), Some("Date"));
    assert_eq!(attrs.expanded, Some(false));
}

#[test]
fn a_chip_reports_whether_it_is_chosen() {
    let attrs = published(
        lumina_ui::widgets::chip("Rust").selected(true).build(),
        Role::Button,
    );
    assert_eq!(attrs.checked, Some(true));
}

#[test]
fn a_colour_well_reports_the_colour_it_holds() {
    let state = lumina_ui::widgets::ColorSwatchState::new(lumina::Color::srgb(1.0, 0.4, 0.0));
    let attrs = published(
        lumina_ui::widgets::color_swatch(&state).build(),
        Role::ColorWell,
    );
    let hex = attrs.value.as_deref().expect("the colour is the value");
    assert!(hex.starts_with('#') && hex.len() >= 7, "{hex}");
    assert_eq!(attrs.expanded, Some(false), "its picker is closed");
}

#[test]
fn a_split_view_divider_reports_where_it_sits() {
    let ratio = Signal::new(0.25);
    let attrs = published(
        lumina_ui::widgets::split_view(View::new(), View::new())
            .ratio(&ratio)
            .build(),
        Role::Slider,
    );
    assert_eq!(attrs.numeric_value, Some(0.25));
    assert_eq!((attrs.value_min, attrs.value_max), (Some(0.0), Some(1.0)));
}

// =============================================================================
// What a control opens, and what a bar is
// =============================================================================

/// A trigger that opens a menu says so, or a screen reader announces it as a
/// plain button and the reader cannot tell a command from a list of choices.
#[test]
fn a_select_trigger_says_it_opens_a_menu() {
    let chosen = Signal::new(Some(0usize));
    let open = Signal::new(false);
    let attrs = published(
        lumina_ui::widgets::select(&["Name", "Date"], &chosen, &open).build(),
        Role::ComboBox,
    );
    assert_eq!(attrs.has_popup, Some(lumina::a11y::HasPopup::Menu));
}

#[test]
fn a_toolbar_is_a_toolbar() {
    let bar =
        lumina_ui::widgets::toolbar(vec![lumina_ui::widgets::ToolbarItem::text("Save", || {})])
            .build();
    let attrs = published(bar, Role::Toolbar);
    assert_eq!(attrs.label.as_deref(), Some("Toolbar"));
}

/// The platform text input mirrors the focused field's text around its
/// caret. An empty field shows its placeholder in the caret's place, and a
/// screen reader's cursor-to-end lands on the mirror — so the mirror must
/// hold the field's text, which is nothing, and never the placeholder.
fn ime_window_of(view: View, key: &'static str) -> lumina::ImeSurroundingText {
    let tree = ViewTree::new(view).expect("widget builds a tree");
    let mut ctx = InteractionContext::new();
    ctx.set_focused(Some(key));
    let output = tree.platform_output(&ctx);
    assert!(output.ime_allowed, "the focused field takes text input");
    output
        .ime_surrounding_text
        .expect("a focused field offers the platform its text")
}

#[test]
fn a_focused_empty_text_field_offers_the_platform_no_text() {
    let field = TextFieldState::new("");
    let view = lumina_ui::widgets::text_input(&field)
        .key("name")
        .placeholder("Enter your name")
        .focused(true)
        .build();

    let window = ime_window_of(view, "name");
    assert_eq!(window.text, "");
    assert_eq!(window.selection, (0, 0));
}

#[test]
fn a_focused_empty_text_area_offers_the_platform_no_text() {
    let field = TextFieldState::new("");
    let view = lumina_ui::widgets::text_area(&field)
        .key("bio")
        .placeholder("Tell us about yourself")
        .focused(true)
        .build();

    let window = ime_window_of(view, "bio");
    assert_eq!(window.text, "");
    assert_eq!(window.selection, (0, 0));
}

/// The views showing `placeholder` in a laid-out tree, and whether each is
/// hidden from assistive technology.
fn placeholder_views(view: View, placeholder: &str) -> Vec<bool> {
    let mut tree = ViewTree::new(view).expect("widget builds a tree");
    tree.compute_layout(400.0, 300.0).expect("layout succeeds");
    let mut hidden = Vec::new();
    tree.for_each_view(|v| {
        if v.text_content()
            .is_some_and(|content| content.text == placeholder)
        {
            hidden.push(v.a11y().hidden);
        }
    });
    hidden
}

/// A placeholder is announced from `aria-placeholder`/AccessKit's
/// placeholder, never as text inside the field: a text field whose subtree
/// held it would read as a field already filled in.
#[test]
fn a_placeholder_is_not_the_fields_content() {
    for focused in [false, true] {
        let field = TextFieldState::new("");
        let input = lumina_ui::widgets::text_input(&field)
            .placeholder("Enter your name")
            .focused(focused)
            .build();
        assert_eq!(
            placeholder_views(input, "Enter your name"),
            [true],
            "text input, focused: {focused}"
        );

        let field = TextFieldState::new("");
        let area = lumina_ui::widgets::text_area(&field)
            .placeholder("Tell us about yourself")
            .focused(focused)
            .build();
        assert_eq!(
            placeholder_views(area, "Tell us about yourself"),
            [true],
            "text area, focused: {focused}"
        );
    }
}
