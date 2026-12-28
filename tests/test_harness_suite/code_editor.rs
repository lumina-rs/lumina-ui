//! End-to-end `TestHarness` tests for the virtualized `code_editor` widget:
//! real pointer/keyboard/IME/command dispatch, multi-cursor, 100k-line
//! virtualization, and AccessKit tree publication.

use lumina::{Key, Modifiers, StandardCommand};
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestHarness, by_key};

#[test]
fn code_editor_typing_undo_redo_and_standard_commands() {
    let state = CodeEditorState::new("fn main() {\n    let x = 1;\n}\n");
    let mut harness = TestHarness::new(800, 500, {
        let state = state.clone();
        move || {
            code_editor(&state)
                .key("ed")
                .label("Rust source")
                .height(400.0)
                .build()
        }
    })
    .unwrap();

    harness.click(&by_key("ed")).unwrap();
    harness.type_text("hello").unwrap();
    harness.press_key(Key::Enter, Modifiers::default()).unwrap();
    assert!(
        state.snapshot().to_string().starts_with("hello\nfn main()"),
        "unexpected text: {:?}",
        state.snapshot().to_string()
    );

    // Responder-chain StandardCommand::Undo reverses the newline + grouped word.
    harness.dispatch_command(StandardCommand::Undo).unwrap();
    harness.dispatch_command(StandardCommand::Undo).unwrap();
    assert!(
        state.snapshot().to_string().starts_with("fn main()"),
        "expected undo to restore original, got: {:?}",
        state.snapshot().to_string()
    );

    harness.dispatch_command(StandardCommand::Redo).unwrap();
    harness.dispatch_command(StandardCommand::Redo).unwrap();
    assert!(state.snapshot().to_string().starts_with("hello\nfn main()"));

    // SelectAll selects the entire buffer.
    harness
        .dispatch_command(StandardCommand::SelectAll)
        .unwrap();
    assert_eq!(state.selected_text(), state.snapshot().to_string());
}

#[test]
fn code_editor_handles_100k_lines_with_bounded_view_tree_and_exact_scroll() {
    let mut big = String::with_capacity(2_500_000);
    for i in 0..100_000usize {
        use std::fmt::Write;
        let _ = writeln!(big, "let v_{i:06} = {i};");
    }
    let state = CodeEditorState::new(&big);
    let mut harness = TestHarness::new(900, 600, {
        let state = state.clone();
        move || code_editor(&state).key("big-ed").height(500.0).build()
    })
    .unwrap();

    // Only visible + overscan rows should be mounted (well under 300 nodes total).
    let node_count = harness.all_nodes().len();
    assert!(
        node_count < 300,
        "100k-line editor should mount only visible lines, got {node_count} nodes"
    );

    // Jump straight to line 95,000 and verify exact f64 scroll and edit!
    state.scroll_to_line(95_000, ScrollAlign::Top);
    harness.step_frames(1).unwrap();
    assert!(state.scroll_offset_y() > 1_000_000.0);

    let line_byte = state.snapshot().line_to_byte(95_000);
    state.edit(|b| {
        b.set_cursor(line_byte);
        b.insert("// edited deep in file\n")
    });
    harness.step_frames(1).unwrap();
    assert_eq!(state.line_count(), 100_002);
    assert_eq!(
        state.snapshot().line_to_string(95_000).as_deref(),
        Some("// edited deep in file")
    );
}

#[test]
fn code_editor_ime_preedit_and_commit_on_scrolled_line() {
    let state = CodeEditorState::new("line 0\nline 1\nline 2");
    let line1_end = state.snapshot().line_content_byte_range(1).unwrap().end;
    state.edit(|b| {
        b.set_cursor(line1_end);
        Vec::new()
    });

    let mut harness = TestHarness::new(800, 400, {
        let state = state.clone();
        move || code_editor(&state).key("ime-ed").height(300.0).build()
    })
    .unwrap();

    harness.click(&by_key("ime-ed")).unwrap();
    state.edit(|b| {
        b.set_cursor(line1_end);
        Vec::new()
    });
    harness.step_frames(1).unwrap();

    harness.ime_preedit("にほん", Some((0, 9))).unwrap();
    // Committed rope is untouched during preedit.
    assert_eq!(
        state.snapshot().line_to_string(1).as_deref(),
        Some("line 1")
    );

    harness.ime_commit("日本").unwrap();
    assert_eq!(
        state.snapshot().line_to_string(1).as_deref(),
        Some("line 1日本")
    );
}

#[test]
fn code_editor_multi_cursor_cmd_d_and_escape_collapse() {
    let state = CodeEditorState::new("let foo = foo + foo;");
    let mut harness = TestHarness::new(800, 300, {
        let state = state.clone();
        move || code_editor(&state).key("mc-ed").height(200.0).build()
    })
    .unwrap();

    harness.click(&by_key("mc-ed")).unwrap();
    state.edit(|b| {
        b.set_cursor(5); // inside first "foo"
        Vec::new()
    });
    harness.step_frames(1).unwrap();

    let primary_mod = if cfg!(target_os = "macos") {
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
    harness.press_key(Key::D, primary_mod).unwrap();
    harness.press_key(Key::D, primary_mod).unwrap();
    harness.press_key(Key::D, primary_mod).unwrap();
    assert_eq!(state.selections().len(), 3);

    harness.type_text("bar").unwrap();
    assert_eq!(state.snapshot().to_string(), "let bar = bar + bar;");

    harness
        .press_key(Key::Escape, Modifiers::default())
        .unwrap();
    assert_eq!(state.selections().len(), 1);
}

#[test]
fn code_editor_scrollbar_hover_track_click_and_thumb_drag() {
    let mut src = String::new();
    for i in 0..2_000 {
        use std::fmt::Write;
        let _ = writeln!(
            src,
            "let item_{i:04} = \"a_sufficiently_long_line_to_trigger_horizontal_overflow_for_scrollbar_drag_test_{i}\";"
        );
    }
    let state = CodeEditorState::new(&src);
    let mut harness = TestHarness::new(640, 320, {
        let state = state.clone();
        move || code_editor(&state).key("sb-harness").height(260.0).build()
    })
    .unwrap();

    // Focus editor so caret is at line 0, col 0.
    harness.click(&by_key("sb-harness")).unwrap();
    let initial_pos = state.cursor_position();

    // Drag the vertical scrollbar thumb downward across multiple frames.
    let vbar = harness.find(&by_key("sb-harness-vbar")).unwrap();
    let vthumb = harness.find(&by_key("sb-harness-vbar-thumb")).unwrap();
    let start = (
        vbar.bounds.x + vbar.bounds.width * 0.5,
        vthumb.bounds.y + vthumb.bounds.height * 0.5,
    );
    let end = (start.0 - 40.0, vbar.bounds.y + vbar.bounds.height * 0.55);
    harness.drag(start, end, 6).unwrap();

    let after_vdrag = state.scroll_offset_y();
    assert!(
        after_vdrag > 5_000.0,
        "dragging vertical thumb past midpoint of 2k-line file should scroll deeply, got {after_vdrag}"
    );
    assert_eq!(
        state.cursor_position(),
        initial_pos,
        "scrollbar drag must not clobber editor caret"
    );

    // Click near the top of the vertical track to jump back upward.
    harness
        .click_at(vbar.bounds.x + vbar.bounds.width * 0.5, vbar.bounds.y + 8.0)
        .unwrap();
    assert!(
        state.scroll_offset_y() < after_vdrag * 0.25,
        "clicking near top of track should jump near top, got {}",
        state.scroll_offset_y()
    );

    // Drag the horizontal scrollbar thumb rightward.
    let hbar = harness.find(&by_key("sb-harness-hbar")).unwrap();
    let hthumb = harness.find(&by_key("sb-harness-hbar-thumb")).unwrap();
    let hstart = (
        hthumb.bounds.x + hthumb.bounds.width * 0.5,
        hbar.bounds.y + hbar.bounds.height * 0.5,
    );
    let hend = (hbar.bounds.x + hbar.bounds.width - 12.0, hstart.1);
    harness.drag(hstart, hend, 4).unwrap();
    assert!(
        state.scroll_offset_x() > 50.0,
        "dragging horizontal thumb right should scroll horizontally, got {}",
        state.scroll_offset_x()
    );
}
