//! End-to-end `TestHarness::from_app` tests for `AppBuilder::menu_bar`,
//! `MenuBarStyle`, unified menu shortcuts, collision precedence, and the
//! `StandardCommand` responder chain across text, list, table, selectable text,
//! and application-level fallbacks.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use lumina::{Key, Modifier, Modifiers, Shortcut, Signal, StandardCommand};
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestHarness, by_key, by_text};
use lumina_ui::widgets::{
    ListItem, ListState, NumberInputState, SelectionState, TableColumn, TextFieldState, list_view,
    number_input, table, text_area, text_input,
};

fn primary_mods() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers {
            meta: true,
            ..Modifiers::default()
        }
    } else {
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        }
    }
}

#[test]
fn menu_bar_style_drawn_renders_bar_and_dispatches_shortcuts_once() {
    let saves = Rc::new(Cell::new(0u32));
    let disabled_hits = Rc::new(Cell::new(0u32));
    let s = saves.clone();
    let d = disabled_hits.clone();

    let builder = lumina_ui::app("Drawn Test")
        .size(600, 400)
        .menu_bar_style(MenuBarStyle::Drawn)
        .menu_bar(move |_cx| {
            let s = s.clone();
            let d = d.clone();
            vec![menu_bar_item(
                "File",
                vec![
                    menu_item("Save")
                        .shortcut(Shortcut::save())
                        .action(move || s.set(s.get() + 1))
                        .into(),
                    menu_item("Export")
                        .shortcut(Shortcut::new(Modifier::Primary, Key::E))
                        .disabled(true)
                        .action(move || d.set(d.get() + 1))
                        .into(),
                ],
            )]
        })
        .build(|_cx| label("Body").build());

    let mut harness = TestHarness::from_app(builder).expect("harness");
    assert!(
        harness.find(&by_text("File")).is_ok(),
        "Drawn style must render the in-window menu bar on every platform"
    );

    harness
        .press_key(Key::S, primary_mods())
        .expect("Cmd/Ctrl+S");
    assert_eq!(saves.get(), 1, "menu shortcut must fire exactly once");

    harness
        .press_key(Key::E, primary_mods())
        .expect("Cmd/Ctrl+E");
    assert_eq!(
        disabled_hits.get(),
        0,
        "disabled menu item shortcut must do nothing"
    );
}

#[test]
fn menu_bar_style_platform_omits_drawn_bar_on_macos_and_draws_elsewhere() {
    let saves = Rc::new(Cell::new(0u32));
    let s = saves.clone();

    let builder = lumina_ui::app("Platform Test")
        .size(600, 400)
        .menu_bar_style(MenuBarStyle::Platform)
        .menu_bar(move |_cx| {
            let s = s.clone();
            vec![menu_bar_item(
                "File",
                vec![
                    menu_item("Save")
                        .shortcut(Shortcut::save())
                        .action(move || s.set(s.get() + 1))
                        .into(),
                ],
            )]
        })
        .build(|_cx| label("Body").build());

    let mut harness = TestHarness::from_app(builder).expect("harness");
    if cfg!(target_os = "macos") {
        assert!(
            harness.find(&by_text("File")).is_err(),
            "Platform style on macOS must not render an in-window menu bar"
        );
    } else {
        assert!(
            harness.find(&by_text("File")).is_ok(),
            "Platform style on Windows/Linux must render the drawn menu bar"
        );
    }

    harness
        .press_key(Key::S, primary_mods())
        .expect("Cmd/Ctrl+S");
    assert_eq!(saves.get(), 1);
}

#[test]
fn menu_shortcut_wins_over_colliding_app_shortcut_and_global_shortcut() {
    let menu_hits = Rc::new(Cell::new(0u32));
    let app_hits = Rc::new(Cell::new(0u32));
    let global_hits = Rc::new(Cell::new(0u32));
    let disabled_global_hits = Rc::new(Cell::new(0u32));

    let m = menu_hits.clone();
    let a = app_hits.clone();
    let g = global_hits.clone();
    let dg = disabled_global_hits.clone();

    let builder = lumina_ui::app("Collision Test")
        .size(600, 400)
        .menu_bar_style(MenuBarStyle::Drawn)
        .shortcut(Shortcut::save(), "App Save", move || a.set(a.get() + 1))
        .global_shortcut(Shortcut::open(), "Global Open", move || g.set(g.get() + 1))
        .global_shortcut(
            Shortcut::new(Modifier::Primary, Key::K),
            "Global Disabled Collision",
            move || dg.set(dg.get() + 1),
        )
        .menu_bar(move |_cx| {
            let m1 = m.clone();
            let m2 = m.clone();
            vec![menu_bar_item(
                "File",
                vec![
                    menu_item("Menu Save")
                        .shortcut(Shortcut::save())
                        .action(move || m1.set(m1.get() + 1))
                        .into(),
                    menu_item("Menu Open")
                        .shortcut(Shortcut::open())
                        .action(move || m2.set(m2.get() + 1))
                        .into(),
                    menu_item("Menu Disabled")
                        .shortcut(Shortcut::new(Modifier::Primary, Key::K))
                        .disabled(true)
                        .into(),
                ],
            )]
        })
        .build(|_cx| label("Body").build());

    let mut harness = TestHarness::from_app(builder).expect("harness");
    harness.press_key(Key::S, primary_mods()).expect("Save");
    harness.press_key(Key::O, primary_mods()).expect("Open");
    harness
        .press_key(Key::K, primary_mods())
        .expect("Disabled K");

    assert_eq!(menu_hits.get(), 2, "menu items must win both collisions");
    assert_eq!(
        app_hits.get(),
        0,
        "colliding AppBuilder::shortcut must not run"
    );
    assert_eq!(
        global_hits.get(),
        0,
        "colliding AppBuilder::global_shortcut must not run"
    );
    assert_eq!(
        disabled_global_hits.get(),
        0,
        "disabled menu item must block colliding global_shortcut too"
    );
}

#[test]
fn menu_shortcut_fires_while_text_input_focused_and_edit_menu_does_not_double_handle() {
    let field = TextFieldState::new("hello world");
    let saves = Rc::new(Cell::new(0u32));
    let doc_cmds: Rc<RefCell<Vec<StandardCommand>>> = Rc::new(RefCell::new(Vec::new()));

    let s = saves.clone();
    let f = field.clone();
    let dc = doc_cmds.clone();

    let builder = lumina_ui::app("Text + Edit Menu")
        .size(600, 400)
        .menu_bar_style(MenuBarStyle::Drawn)
        .menu_bar(move |_cx| {
            let s = s.clone();
            vec![
                menu_bar_item(
                    "File",
                    vec![
                        menu_item("Save")
                            .shortcut(Shortcut::save())
                            .action(move || s.set(s.get() + 1))
                            .into(),
                    ],
                ),
                edit_menu(),
            ]
        })
        .on_command(move |cmd| {
            dc.borrow_mut().push(cmd);
            true
        })
        .build(move |_cx| {
            vstack([
                text_input(&f).key("editor").build(),
                button("Other").key("other-btn").build(),
            ])
            .build()
        });

    let mut harness = TestHarness::from_app(builder).expect("harness");
    harness.click(&by_key("editor")).expect("focus editor");

    // Cmd/Ctrl+S is not consumed by TextInput, so menu Save fires while typing.
    harness
        .press_key(Key::S, primary_mods())
        .expect("Save while typing");
    assert_eq!(
        saves.get(),
        1,
        "Save menu shortcut must fire while text input is focused"
    );

    // Cmd/Ctrl+A is consumed by TextInput directly; Edit > Select All must NOT also reach on_command.
    harness
        .press_key(Key::A, primary_mods())
        .expect("Select All");
    assert!(field.has_selection(), "TextInput must select all");
    assert!(
        doc_cmds.borrow().is_empty(),
        "Edit menu must not double-dispatch when TextInput consumed the chord"
    );

    // Direct StandardCommand::Undo while focused goes to TextInput first.
    harness.type_text("!").expect("type !");
    assert_eq!(field.get_untracked(), "!");
    assert!(
        harness
            .dispatch_command(StandardCommand::Undo)
            .expect("undo")
    );
    assert_eq!(field.get_untracked(), "hello world");
    assert!(
        doc_cmds.borrow().is_empty(),
        "focused TextInput must consume Undo before AppBuilder::on_command"
    );

    // Moving focus to a button that does not handle Undo lets Undo reach AppBuilder::on_command.
    harness.click(&by_key("other-btn")).expect("focus button");
    assert!(
        harness
            .dispatch_command(StandardCommand::Undo)
            .expect("doc undo")
    );
    assert_eq!(doc_cmds.borrow().as_slice(), &[StandardCommand::Undo]);
}

#[test]
fn standard_commands_work_in_text_area_number_input_selectable_text_list_and_table() {
    let area = TextFieldState::new("line 1\nline 2");
    let num = NumberInputState::new(42.0);
    let list_items: Rc<[ListItem<String>]> = Rc::from([
        ListItem::new(1, "Alpha".to_string()),
        ListItem::new(2, "Beta".to_string()),
    ]);
    let list_state = ListState::new();
    let table_rows: Vec<(u64, String)> = vec![(10, "Row A".into()), (20, "Row B".into())];
    let table_sel = Signal::new(SelectionState::new());
    let doc_cmds: Rc<RefCell<Vec<StandardCommand>>> = Rc::new(RefCell::new(Vec::new()));

    let area_b = area.clone();
    let num_b = num.clone();
    let list_state_b = list_state.clone();
    let table_sel_b = table_sel.clone();
    let dc = doc_cmds.clone();

    let builder = lumina_ui::app("Widgets Commands")
        .size(600, 600)
        .on_command(move |cmd| {
            dc.borrow_mut().push(cmd);
            true
        })
        .build(move |_cx| {
            let list_v = list_view(&list_state_b, Rc::clone(&list_items), |item, _| {
                label(item).build()
            })
            .key("cmd-list")
            .viewport_height(80.0)
            .build();
            let columns = [TableColumn::new("Name", 200.0)];
            let table_v = table(&columns, &table_rows, |r, _, _| label(&r.1).build())
                .key("cmd-table")
                .selection(&table_sel_b)
                .viewport_height(100.0)
                .build();
            vstack([
                text_area(&area_b).key("cmd-area").build(),
                number_input(&num_b).key("cmd-num").build(),
                label("Selectable caption")
                    .selectable(true)
                    .key("cmd-sel-text")
                    .build(),
                list_v,
                table_v,
            ])
            .build()
        });

    let mut harness = TestHarness::from_app(builder).expect("harness");

    // TextArea: SelectAll works via StandardCommand.
    harness.click(&by_key("cmd-area")).expect("focus area");
    assert!(
        harness
            .dispatch_command(StandardCommand::SelectAll)
            .expect("area select all")
    );
    assert!(
        area.has_selection(),
        "TextArea must select all on StandardCommand::SelectAll"
    );

    // NumberInput: when focused (not yet editing), Undo propagates to document on_command,
    // while SelectAll starts editing and selects the formatted value.
    harness.click(&by_key("cmd-num")).expect("focus num");
    // Ensure non-editing focus via Escape if click entered edit mode.
    if num.is_editing_untracked() {
        harness
            .press_key(Key::Escape, Modifiers::default())
            .expect("exit edit mode");
    }
    assert!(
        harness
            .dispatch_command(StandardCommand::Undo)
            .expect("num non-edit undo")
    );
    assert_eq!(doc_cmds.borrow().as_slice(), &[StandardCommand::Undo]);
    doc_cmds.borrow_mut().clear();

    assert!(
        harness
            .dispatch_command(StandardCommand::SelectAll)
            .expect("num select all")
    );
    assert!(
        num.is_editing_untracked(),
        "SelectAll enters edit mode on NumberInput"
    );

    // SelectableText: Undo propagates to document on_command, SelectAll is consumed.
    harness
        .click(&by_key("cmd-sel-text"))
        .expect("focus selectable text");
    assert!(
        harness
            .dispatch_command(StandardCommand::SelectAll)
            .expect("sel text select all")
    );
    assert!(doc_cmds.borrow().is_empty());
    assert!(
        harness
            .dispatch_command(StandardCommand::Undo)
            .expect("sel text undo")
    );
    assert_eq!(doc_cmds.borrow().as_slice(), &[StandardCommand::Undo]);
    doc_cmds.borrow_mut().clear();

    // List: SelectAll selects every item.
    harness.click(&by_key("cmd-list")).expect("focus list");
    assert!(
        harness
            .dispatch_command(StandardCommand::SelectAll)
            .expect("list select all")
    );
    assert_eq!(list_state.selection.get().selected.len(), 2);

    // Table: SelectAll selects every row.
    harness
        .click(&by_key("cmd-table-outer"))
        .expect("focus table");
    assert!(
        harness
            .dispatch_command(StandardCommand::SelectAll)
            .expect("table select all")
    );
    assert_eq!(table_sel.get().selected.len(), 2);
}

#[test]
fn reactive_menu_bar_signal_update_does_not_rebuild_app_root() {
    let root_builds = Rc::new(Cell::new(0u32));
    let show_grid = Signal::new(false);

    let rb = root_builds.clone();
    let sg = show_grid.clone();
    let builder = lumina_ui::app("Reactive Menu")
        .size(500, 300)
        .menu_bar_style(MenuBarStyle::Drawn)
        .menu_bar(move |_cx| {
            let on = sg.get();
            vec![menu_bar_item(
                if on { "View*" } else { "View" },
                vec![menu_item("Show Grid").checked(on).into()],
            )]
        })
        .build(move |_cx| {
            rb.set(rb.get() + 1);
            label("Static body").build()
        });

    let mut harness = TestHarness::from_app(builder).expect("harness");
    assert_eq!(root_builds.get(), 1);
    assert!(harness.find(&by_text("View")).is_ok());

    show_grid.set(true);
    harness.step_frames(1).expect("step");

    assert_eq!(
        root_builds.get(),
        1,
        "updating a signal read only by .menu_bar must NOT rebuild the root build closure"
    );
    assert!(harness.find(&by_text("View*")).is_ok());
}
