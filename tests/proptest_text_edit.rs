//! Stateful property tests for `lumina-ui` text editing, IME, and Unicode.
//!
//! Drives randomized sequences of arbitrary Unicode inserts (ASCII, multi-byte
//! UTF-8, CJK, RTL Arabic/Hebrew, combining diacritics, ZWJ emoji sequences,
//! `\r\n`, `\0`, control chars), IME preedit/commit/cancel, caret/word/line
//! navigation, Shift+selection, Ctrl/Cmd+A, Backspace/Delete, Undo/Redo,
//! viewport width resizes (wrap recalculation), and password `.reveal(bool)`
//! across `TextInput`, `TextArea`, `NumberInput`, and password/masked fields.

#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use lumina::text::{InsertText, TextField, UndoManager};
use lumina::{ImeContentKind, ImeContentType, Key, Modifiers, Signal, Space, Style};
use lumina_ui::testing::{TestHarness, by_key};
use lumina_ui::vstack;
use lumina_ui::widgets::{NumberInputState, TextFieldState, number_input, text_area, text_input};
use proptest::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

fn proptest_config(default_cases: u32) -> ProptestConfig {
    let cases = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(default_cases);
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// Curated + arbitrary Unicode alphabet exercising every boundary hazard:
/// multi-byte UTF-8, CJK, RTL Arabic/Hebrew, combining marks, ZWJ emoji,
/// `\r\n`, `\0`, tabs, and control chars.
fn tricky_text_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("abc".to_owned()),
        Just("hello world".to_owned()),
        Just("caf\u{0065}\u{0301}".to_owned()), // e + combining acute
        Just("日本語テスト".to_owned()),
        Just("مرحبا بالعالم".to_owned()),
        Just("שלום עולם".to_owned()),
        Just("👨‍👩‍👧‍👦".to_owned()),   // ZWJ family emoji
        Just("🇺🇸👍🏽".to_owned()), // flag + skin-tone modifier
        Just("line1\r\nline2\nline3".to_owned()),
        Just("\t\0\x07!".to_owned()),
        "[a-zA-Z0-9 \n]{0,12}",
    ]
}

#[derive(Debug, Clone)]
enum EditOp {
    Type(String),
    ImePreedit {
        text: String,
        cursor_frac: Option<(u8, u8)>,
    },
    ImeCommit(String),
    ImeCancel,
    Left {
        shift: bool,
        word: bool,
    },
    Right {
        shift: bool,
        word: bool,
    },
    Up {
        shift: bool,
    },
    Down {
        shift: bool,
    },
    Home {
        shift: bool,
    },
    End {
        shift: bool,
    },
    SelectAll,
    Backspace {
        word: bool,
    },
    Delete {
        word: bool,
    },
    Enter,
    Undo,
    Redo,
    ResizeWidth(u32),
    ToggleReveal,
}

fn edit_op_strategy() -> impl Strategy<Value = EditOp> {
    prop_oneof![
        5 => tricky_text_strategy().prop_map(EditOp::Type),
        3 => (tricky_text_strategy(), prop::option::of((0u8..16, 0u8..16)))
            .prop_map(|(text, cursor_frac)| EditOp::ImePreedit { text, cursor_frac }),
        2 => tricky_text_strategy().prop_map(EditOp::ImeCommit),
        2 => Just(EditOp::ImeCancel),
        3 => (any::<bool>(), any::<bool>()).prop_map(|(shift, word)| EditOp::Left { shift, word }),
        3 => (any::<bool>(), any::<bool>()).prop_map(|(shift, word)| EditOp::Right { shift, word }),
        2 => any::<bool>().prop_map(|shift| EditOp::Up { shift }),
        2 => any::<bool>().prop_map(|shift| EditOp::Down { shift }),
        2 => any::<bool>().prop_map(|shift| EditOp::Home { shift }),
        2 => any::<bool>().prop_map(|shift| EditOp::End { shift }),
        2 => Just(EditOp::SelectAll),
        3 => any::<bool>().prop_map(|word| EditOp::Backspace { word }),
        3 => any::<bool>().prop_map(|word| EditOp::Delete { word }),
        2 => Just(EditOp::Enter),
        3 => Just(EditOp::Undo),
        3 => Just(EditOp::Redo),
        2 => (140u32..680).prop_map(EditOp::ResizeWidth),
        2 => Just(EditOp::ToggleReveal),
    ]
}

fn primary_mods(shift: bool) -> Modifiers {
    let mut m = if cfg!(target_os = "macos") {
        Modifiers::meta()
    } else {
        Modifiers::ctrl()
    };
    if shift {
        m.shift = true;
    }
    m
}

fn word_mods(shift: bool) -> Modifiers {
    let mut m = if cfg!(target_os = "macos") {
        Modifiers::alt()
    } else {
        Modifiers::ctrl()
    };
    if shift {
        m.shift = true;
    }
    m
}

fn is_grapheme_boundary(text: &str, offset: usize) -> bool {
    if offset == 0 || offset == text.len() {
        return true;
    }
    if !text.is_char_boundary(offset) {
        return false;
    }
    text.grapheme_indices(true).any(|(idx, _)| idx == offset)
}

fn assert_field_invariants(state: &TextFieldState) {
    let text = state.get_untracked();
    let cursor = state.cursor();
    let (sel_anchor, sel_active) = state.selection();

    assert!(
        cursor <= text.len(),
        "cursor {cursor} out of bounds for len {} ({text:?})",
        text.len()
    );
    assert!(
        text.is_char_boundary(cursor),
        "cursor {cursor} is not a UTF-8 char boundary in {text:?}"
    );
    assert!(
        is_grapheme_boundary(&text, cursor),
        "cursor {cursor} split a grapheme cluster in {text:?}"
    );

    assert!(
        sel_anchor <= text.len() && sel_active <= text.len(),
        "invalid selection ({sel_anchor}..{sel_active}) for len {}",
        text.len()
    );
    assert!(
        text.is_char_boundary(sel_anchor) && text.is_char_boundary(sel_active),
        "selection ({sel_anchor}..{sel_active}) broke UTF-8 char boundary in {text:?}"
    );
    assert!(
        is_grapheme_boundary(&text, sel_anchor) && is_grapheme_boundary(&text, sel_active),
        "selection ({sel_anchor}..{sel_active}) split a grapheme cluster in {text:?}"
    );
}

fn apply_op(
    harness: &mut TestHarness,
    op: &EditOp,
    reveal: Option<&Signal<bool>>,
) -> Result<(), lumina_ui::testing::TestError> {
    match op {
        EditOp::Type(s) => harness.type_text(s),
        EditOp::ImePreedit { text, cursor_frac } => {
            let cursor = cursor_frac.map(|(a, b)| {
                let len = text.len();
                let mut o1 = usize::from(a).min(len);
                let mut o2 = usize::from(b).min(len);
                while o1 > 0 && !text.is_char_boundary(o1) {
                    o1 -= 1;
                }
                while o2 > 0 && !text.is_char_boundary(o2) {
                    o2 -= 1;
                }
                (o1, o2)
            });
            harness.ime_preedit(text, cursor)
        }
        EditOp::ImeCommit(s) => harness.ime_commit(s),
        EditOp::ImeCancel => harness.ime_preedit("", None),
        EditOp::Left { shift, word } => {
            let mods = if *word {
                word_mods(*shift)
            } else if *shift {
                Modifiers::shift()
            } else {
                Modifiers::none()
            };
            harness.press_key(Key::Left, mods)
        }
        EditOp::Right { shift, word } => {
            let mods = if *word {
                word_mods(*shift)
            } else if *shift {
                Modifiers::shift()
            } else {
                Modifiers::none()
            };
            harness.press_key(Key::Right, mods)
        }
        EditOp::Up { shift } => harness.press_key(
            Key::Up,
            if *shift {
                Modifiers::shift()
            } else {
                Modifiers::none()
            },
        ),
        EditOp::Down { shift } => harness.press_key(
            Key::Down,
            if *shift {
                Modifiers::shift()
            } else {
                Modifiers::none()
            },
        ),
        EditOp::Home { shift } => harness.press_key(
            Key::Home,
            if *shift {
                Modifiers::shift()
            } else {
                Modifiers::none()
            },
        ),
        EditOp::End { shift } => harness.press_key(
            Key::End,
            if *shift {
                Modifiers::shift()
            } else {
                Modifiers::none()
            },
        ),
        EditOp::SelectAll => harness.press_key(Key::A, primary_mods(false)),
        EditOp::Backspace { word } => harness.press_key(
            Key::Backspace,
            if *word {
                word_mods(false)
            } else {
                Modifiers::none()
            },
        ),
        EditOp::Delete { word } => harness.press_key(
            Key::Delete,
            if *word {
                word_mods(false)
            } else {
                Modifiers::none()
            },
        ),
        EditOp::Enter => harness.press_key(Key::Enter, Modifiers::none()),
        EditOp::Undo => harness.press_key(Key::Z, primary_mods(false)),
        EditOp::Redo => harness.press_key(Key::Z, primary_mods(true)),
        EditOp::ResizeWidth(w) => harness.resize(*w, 320),
        EditOp::ToggleReveal => {
            if let Some(sig) = reveal {
                sig.set(!sig.get());
                harness.step_frames(1)?;
            }
            Ok(())
        }
    }
}

proptest! {
    #![proptest_config(proptest_config(32))]

    /// 1. Single-line `TextInput`: Unicode, IME, navigation, selection, and
    ///    undo/redo symmetry invariants hold after every operation.
    #[test]
    fn text_input_state_machine_invariants(ops in prop::collection::vec(edit_op_strategy(), 1..30)) {
        let state = TextFieldState::new("");
        let state_view = state.clone();
        let mut harness = TestHarness::new(420, 200, move || {
            vstack([
                text_input(&state_view)
                    .key("prop-input")
                    .placeholder("Type here")
                    .build(),
            ])
            .padding(Space::Md)
            .build()
        })
        .expect("harness");

        harness.click(&by_key("prop-input")).expect("focus input");
        assert_field_invariants(&state);

        for op in &ops {
            apply_op(&mut harness, op, None).expect("apply op");
            assert_field_invariants(&state);
        }

        // Undo → Redo symmetry check after settling non-composing state.
        harness.ime_preedit("", None).expect("clear preedit");
        harness.type_text("xyz").expect("type marker");
        let after_edit = state.get_untracked();
        assert_field_invariants(&state);

        harness.press_key(Key::Z, primary_mods(false)).expect("undo");
        assert_field_invariants(&state);
        harness.press_key(Key::Z, primary_mods(true)).expect("redo");
        assert_field_invariants(&state);
        prop_assert_eq!(state.get_untracked(), after_edit);
    }

    /// 2. Multi-line `TextArea`: wrapping across viewport width changes,
    ///    newline inserts, IME, and caret invariants.
    #[test]
    fn text_area_wrap_and_ime_invariants(ops in prop::collection::vec(edit_op_strategy(), 1..25)) {
        let state = TextFieldState::new("Initial\nSecond line");
        let state_view = state.clone();
        let mut harness = TestHarness::new(360, 320, move || {
            vstack([
                text_area(&state_view)
                    .key("prop-area")
                    .rows(5)
                    .build()
                    .with_style(|s| s.width_percent(100.0)),
            ])
            .padding(Space::Md)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        })
        .expect("harness");

        harness.click(&by_key("prop-area")).expect("focus area");
        assert_field_invariants(&state);

        for op in &ops {
            apply_op(&mut harness, op, None).expect("apply op");
            assert_field_invariants(&state);
        }
    }

    /// 3. Password / `MaskedText` mode: toggling `.reveal(bool)` and editing
    ///    arbitrary Unicode never leaks plaintext in AccessKit `published_value`
    ///    while hidden, and never splits graphemes.
    #[test]
    fn password_field_never_leaks_plaintext_when_masked(
        ops in prop::collection::vec(edit_op_strategy(), 1..24)
    ) {
        let state = TextFieldState::new("");
        let reveal = Signal::new(false);
        let state_view = state.clone();
        let reveal_view = reveal.clone();

        let mut harness = TestHarness::new(420, 200, move || {
            vstack([
                text_input(&state_view)
                    .key("prop-secret")
                    .content_type(ImeContentType::new(ImeContentKind::Password))
                    .reveal(reveal_view.get())
                    .build(),
            ])
            .padding(Space::Md)
            .build()
        })
        .expect("harness");

        harness.click(&by_key("prop-secret")).expect("focus secret");
        for op in &ops {
            apply_op(&mut harness, op, Some(&reveal)).expect("apply op");
            assert_field_invariants(&state);

            let raw = state.get_untracked();
            // A password field must NEVER expose plaintext in AccessKit
            // `published_value`, regardless of `.reveal(bool)`.
            if !raw.is_empty() && raw.chars().any(|c| c.is_ascii_alphanumeric()) {
                harness.step(Duration::from_millis(200)).expect("step");
                let snap = harness.find(&by_key("prop-secret")).expect("find secret");
                if let Some(published) = snap.value.as_deref()
                    && raw.len() >= 3
                    && !state.is_composing()
                {
                    prop_assert!(
                        !published.contains(&raw),
                        "password field leaked plaintext {raw:?} in published value {published:?}"
                    );
                }
            }
        }

        // Password fields must swallow Copy and Cut (both masked and revealed):
        // SelectAll + Cut must leave the stored password completely intact.
        harness.ime_preedit("", None).expect("clear preedit");
        harness.type_text("secret123").expect("type secret");
        let before_cut = state.get_untracked();
        prop_assert!(!before_cut.is_empty());
        harness.press_key(Key::A, primary_mods(false)).expect("select all");
        harness.press_key(Key::C, primary_mods(false)).expect("copy swallowed");
        harness.press_key(Key::X, primary_mods(false)).expect("cut swallowed");
        prop_assert_eq!(
            state.get_untracked(),
            before_cut,
            "Cut must be swallowed on password fields without deleting text"
        );
    }

    /// 4. `NumberInput`: arbitrary keyboard/text sequences always produce a
    ///    finite value clamped to the configured range on commit.
    #[test]
    fn number_input_stays_finite_and_clamped(
        inputs in prop::collection::vec(
            prop_oneof![
                Just("42.5".to_owned()),
                Just("-999999".to_owned()),
                Just("999999".to_owned()),
                Just("abc!@#".to_owned()),
                Just("1e30".to_owned()),
                Just("NaN".to_owned()),
                Just("".to_owned()),
                "-?[0-9]{0,5}(\\.[0-9]{0,3})?",
            ],
            1..12
        )
    ) {
        let state = NumberInputState::new(10.0);
        let state_view = state.clone();
        let mut harness = TestHarness::new(360, 180, move || {
            vstack([
                number_input(&state_view)
                    .key("prop-num")
                    .range(-100.0, 100.0)
                    .step(0.5)
                    .build()
                    .with_style(|s| Style::width(s, 180.0)),
            ])
            .padding(Space::Md)
            .build()
        })
        .expect("harness");

        harness.click(&by_key("prop-num")).expect("focus number input");
        for text in inputs {
            harness.press_key(Key::A, primary_mods(false)).expect("select all");
            harness.press_key(Key::Backspace, Modifiers::none()).expect("clear");
            harness.type_text(&text).expect("type");
            harness.press_key(Key::Enter, Modifiers::none()).expect("commit");
            let val = state.get_untracked();
            prop_assert!(val.is_finite(), "NumberInput produced non-finite value {val}");
            prop_assert!(
                (-100.0..=100.0).contains(&val),
                "NumberInput value {val} escaped [-100, 100]"
            );
        }
    }

    /// 5. Undo stack memory stays strictly within its configured `max_history`
    ///    limit across arbitrary insert / break / undo / redo sequences.
    #[test]
    fn undo_stack_respects_documented_limit(
        max_history in 0usize..=16,
        steps in prop::collection::vec(0u8..5, 1..120),
    ) {
        let mut undo = UndoManager::new(max_history);
        let mut text = String::new();
        let mut cursor = 0usize;
        let mut field = TextField::new("").with_undo(max_history);

        for (i, step) in steps.into_iter().enumerate() {
            match step {
                0 => {
                    let s = format!("w{i}");
                    undo.execute(InsertText::new(cursor, &s), &mut text, &mut cursor);
                    field.insert_text(&s);
                }
                1 => {
                    undo.break_group();
                    field.break_undo_group();
                }
                2 => {
                    let _ = undo.undo(&mut text, &mut cursor);
                    let _ = field.undo();
                }
                3 => {
                    let _ = undo.redo(&mut text, &mut cursor);
                    let _ = field.redo();
                }
                _ => {
                    undo.execute(InsertText::new(cursor, " "), &mut text, &mut cursor);
                    field.insert_text(" ");
                }
            }

            prop_assert!(
                undo.undo_count() <= max_history,
                "undo_count {} exceeded max_history {max_history}",
                undo.undo_count()
            );
            prop_assert!(
                undo.undo_count() + undo.redo_count() <= max_history,
                "total undo+redo {} exceeded max_history {max_history}",
                undo.undo_count() + undo.redo_count()
            );
            prop_assert!(cursor <= text.len() && text.is_char_boundary(cursor));
            prop_assert!(field.cursor() <= field.text().len() && field.text().is_char_boundary(field.cursor()));
        }

        // Draining undo on TextField must never perform more than `max_history` steps.
        let mut drained = 0usize;
        while field.undo() {
            drained += 1;
            prop_assert!(
                drained <= max_history,
                "TextField undid {drained} steps with max_history={max_history}"
            );
        }
    }
}
