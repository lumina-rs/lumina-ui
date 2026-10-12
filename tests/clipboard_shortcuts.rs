//! Clipboard keyboard shortcuts must work in a default-features build.
//!
//! Cmd/Ctrl+X/C/V were once gated on the non-default `desktop` feature,
//! which compiled the widget clipboard arms out of every default build —
//! the chords matched a `TextEditAction`, then silently did nothing. Each
//! text widget carries its own copy of those arms, so each is exercised
//! here end-to-end (key event → edit action → widget → system clipboard)
//! under the features `cargo run --example form_demo` uses.

#![cfg(not(target_arch = "wasm32"))]

use std::sync::Mutex;

use lumina::{Key, KeyEvent, Modifiers, View, ViewTree};
use lumina_ui::{NumberInputState, TextFieldState, number_input, text_area, text_input};

/// The system clipboard is process-global; tests in this binary run on
/// parallel threads and must not interleave their cut/paste sequences.
static CLIPBOARD: Mutex<()> = Mutex::new(());

/// Runs `test` with exclusive clipboard access, the user's clipboard text
/// saved and restored (pass or fail), and ⌘-primary conventions forced so
/// the chords are the same on every platform. Skips silently when no
/// system clipboard exists (headless CI has no display server).
fn with_clipboard(test: impl FnOnce()) {
    struct Restore(Option<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            lumina::platform::set_mac_keyboard_conventions(None);
            if let (Some(text), Ok(mut clip)) = (self.0.take(), lumina::Clipboard::new()) {
                let _ = clip.set_text(&text);
            }
        }
    }

    let _lock = CLIPBOARD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Ok(mut clip) = lumina::Clipboard::new() else {
        eprintln!("no system clipboard available; skipping");
        return;
    };
    let _restore = Restore(clip.get_text().ok());
    drop(clip);

    lumina::platform::set_mac_keyboard_conventions(Some(true));
    test();
}

fn clipboard_text() -> Option<String> {
    lumina::Clipboard::new().and_then(|mut c| c.get_text()).ok()
}

const CMD: Modifiers = Modifiers {
    shift: false,
    ctrl: false,
    alt: false,
    meta: true,
};

/// Builds a tree around `view`, focuses it the way a user would (Tab, so
/// `on_focus` handlers run — number_input enters edit mode there), and
/// sends ⌘A ⌘X. Returns the tree for further dispatch.
fn select_all_and_cut(view: View, key: &'static str) -> (ViewTree, lumina::InteractionContext) {
    let mut tree = ViewTree::new(View::new().child(view)).expect("tree");
    let mut ctx = lumina::InteractionContext::new();
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
    assert_eq!(ctx.focused(), Some(key), "Tab must focus the widget");
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::A, CMD));
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::X, CMD));
    (tree, ctx)
}

#[test]
fn text_input_cut_and_paste_round_trip() {
    with_clipboard(|| {
        let state = TextFieldState::new("hello world");
        let field = text_input(&state).key("field").build();

        let (mut tree, mut ctx) = select_all_and_cut(field, "field");
        assert_eq!(state.get_untracked(), "", "cut must remove the selection");
        assert_eq!(
            clipboard_text().as_deref(),
            Some("hello world"),
            "cut must place the selection on the system clipboard"
        );

        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::V, CMD));
        assert_eq!(
            state.get_untracked(),
            "hello world",
            "paste must restore the cut text"
        );
    });
}

/// A password field takes paste like any field, but its text never leaves:
/// ⌘X cuts nothing and ⌘C copies nothing.
#[test]
fn a_password_is_never_cut_or_copied_out() {
    use lumina::{ImeContentKind, ImeContentType};

    with_clipboard(|| {
        if let Ok(mut clip) = lumina::Clipboard::new() {
            let _ = clip.set_text("sentinel");
        }
        let state = TextFieldState::new("hunter2");
        let field = text_input(&state)
            .key("pw")
            .content_type(ImeContentType::new(ImeContentKind::Password))
            .build();

        let (mut tree, mut ctx) = select_all_and_cut(field, "pw");
        assert_eq!(state.get_untracked(), "hunter2", "cut must take nothing");
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::C, CMD));
        assert_eq!(clipboard_text().as_deref(), Some("sentinel"));

        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::V, CMD));
        assert_eq!(state.get_untracked(), "sentinel", "paste still works");
    });
}

#[test]
fn text_area_cut_and_paste_round_trip() {
    with_clipboard(|| {
        let state = TextFieldState::new("line one\nline two");
        let area = text_area(&state).key("area").build();

        let (mut tree, mut ctx) = select_all_and_cut(area, "area");
        assert_eq!(state.get_untracked(), "", "cut must remove the selection");
        assert_eq!(
            clipboard_text().as_deref(),
            Some("line one\nline two"),
            "cut must place the multi-line selection on the system clipboard"
        );

        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::V, CMD));
        assert_eq!(
            state.get_untracked(),
            "line one\nline two",
            "paste must restore the cut text"
        );
    });
}

#[test]
fn number_input_cut_writes_clipboard() {
    with_clipboard(|| {
        let state = NumberInputState::new(42.0);
        let input = number_input(&state).key("num").build();

        // Commit semantics (when a cleared field re-parses) belong to the
        // widget's own tests; what regressed historically was the clipboard
        // write being compiled out entirely.
        select_all_and_cut(input, "num");
        let cut = clipboard_text().unwrap_or_default();
        assert_eq!(
            cut.trim().parse::<f32>().ok(),
            Some(42.0),
            "cut must place the field's value on the system clipboard, got {cut:?}"
        );
    });
}
