//! Virtualized, rope-backed code editor showcase.
//!
//! Demonstrates `code_editor(&CodeEditorState)` with:
//! - Pure-Rust syntax highlighting via `fn_highlighter(...)` adapting to Light/Dark themes
//! - Instant 100,000-line stress mode (zero UI stall, exact `f64` scrolling)
//! - Soft-wrap toggle, read-only toggle, and Light/Dark theme switch
//! - Live streaming Find bar (`snapshot().find_all(...)`) with Next/Prev match navigation
//! - Inline diagnostics, matching brackets, multi-cursor (`Cmd/Ctrl+D`, `Alt+Click`),
//!   and gutter markers
//!
//! ```bash
//! cargo ex code_editor_demo
//! ```

use lumina::text::LineEnding;
use lumina::{AlignItems, Key, Modifier, Shortcut, Signal, Space, SpanStyle, StyledSpan, clone};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::prelude::*;
use lumina_ui::widgets::{
    ButtonVariant, ControlSize, DiagnosticSeverity, EditorDiagnostic, GutterMarker,
    GutterMarkerKind, ResolvedSyntaxPalette, ScrollAlign, TextFieldState, button, code_editor,
    fn_highlighter, status_bar, text_input, with_control_size,
};

const SAMPLE_RUST: &str = r#"//! Virtualized rope-backed editor demo.
//! Try Cmd/Ctrl+D (multi-cursor), Alt+Click, Undo/Redo, Find, or 100k-line mode.

use std::sync::Arc;

/// Persistent B-tree rope summary monoid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextSummary {
    pub bytes: usize,
    pub chars: usize,
    pub utf16: usize,
    pub lines: usize,
    pub longest_line_bytes: usize,
}

impl TextSummary {
    /// Combines two adjacent subtree summaries in O(1).
    pub fn combine(a: Self, b: Self) -> Self {
        let joined = a.bytes + b.bytes;
        Self {
            bytes: joined,
            chars: a.chars + b.chars,
            utf16: a.utf16 + b.utf16,
            lines: a.lines + b.lines,
            longest_line_bytes: a.longest_line_bytes.max(b.longest_line_bytes),
        }
    }
}

pub fn render_visible_window(lines: &[Arc<str>], first: usize, count: usize) -> usize {
    let mut rendered = 0usize;
    for (idx, line) in lines.iter().skip(first).take(count).enumerate() {
        let line_no = first + idx + 1;
        if line.contains("TODO") {
            eprintln!("note on line {line_no}: {line}");
        }
        rendered += 1;
    }
    rendered
}

fn main() {
    let summary = TextSummary::combine(TextSummary::default(), TextSummary::default());
    println!("Ready: {} lines, {} bytes", summary.lines + 1, summary.bytes);
}
"#;

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "type", "unsafe", "use",
    "where", "while",
];

fn highlight_rust_line(
    _line_idx: usize,
    line: &str,
    palette: &ResolvedSyntaxPalette,
    out: &mut Vec<StyledSpan>,
) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];
        // Line comment `//...`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            out.push(StyledSpan::new(
                i..len,
                SpanStyle::new().color(palette.comment).italic(),
            ));
            break;
        }
        // Attribute `#[...]`
        if b == b'#' && i + 1 < len && bytes[i + 1] == b'[' {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b']' {
                i += 1;
            }
            if i < len {
                i += 1;
            }
            out.push(StyledSpan::color(start..i, palette.attribute));
            continue;
        }
        // String literal `"..."`
        if b == b'"' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push(StyledSpan::color(start..i, palette.string));
            continue;
        }
        // Numbers
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            out.push(StyledSpan::color(start..i, palette.number));
            continue;
        }
        // Identifiers / keywords / types / macros / functions
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &line[start..i];
            if ident == "true" || ident == "false" {
                out.push(StyledSpan::color(start..i, palette.constant));
            } else if RUST_KEYWORDS.contains(&ident) {
                out.push(StyledSpan::new(
                    start..i,
                    SpanStyle::new().color(palette.keyword).bold(),
                ));
            } else if i < len && bytes[i] == b'!' {
                i += 1;
                out.push(StyledSpan::color(start..i, palette.attribute));
            } else if i < len && bytes[i] == b'(' {
                out.push(StyledSpan::color(start..i, palette.function));
            } else if ident.chars().next().is_some_and(char::is_uppercase)
                || matches!(
                    ident,
                    "usize"
                        | "isize"
                        | "u8"
                        | "u16"
                        | "u32"
                        | "u64"
                        | "i32"
                        | "i64"
                        | "f32"
                        | "f64"
                        | "bool"
                        | "str"
                )
            {
                out.push(StyledSpan::color(start..i, palette.type_name));
            }
            continue;
        }
        i += 1;
    }
}

fn generate_100k_lines() -> String {
    let mut out = String::with_capacity(5_500_000);
    out.push_str(
        "// 100,000-line stress document — edit anywhere, scroll smoothly, or search.\n\n",
    );
    for i in 0..100_000usize {
        use std::fmt::Write;
        let _ = writeln!(
            out,
            "pub fn compute_metric_{i:06}(x: usize) -> usize {{ x.wrapping_mul({i}) + 1 }} // row {i}"
        );
    }
    out
}

fn seed_sample_annotations(state: &CodeEditorState) {
    let snap = state.snapshot();
    let mut diagnostics = Vec::new();
    if let Some(m) = snap.find_all("TODO", true).into_iter().next() {
        diagnostics.push(EditorDiagnostic::new(
            m,
            DiagnosticSeverity::Warning,
            "Sample warning diagnostic on TODO string",
        ));
    }
    if let Some(m) = snap.find_all("eprintln!", true).into_iter().next() {
        diagnostics.push(EditorDiagnostic::new(
            m,
            DiagnosticSeverity::Info,
            "Diagnostic output to stderr",
        ));
    }
    state.set_diagnostics(diagnostics);
    state.set_gutter_markers(vec![
        GutterMarker::new(16, GutterMarkerKind::GitAdded),
        GutterMarker::new(17, GutterMarkerKind::GitAdded),
        GutterMarker::new(29, GutterMarkerKind::Breakpoint),
        GutterMarker::new(32, GutterMarkerKind::GitModified),
    ]);
}

fn main() {
    let editor_state = CodeEditorState::new(SAMPLE_RUST);
    editor_state.set_highlighter(fn_highlighter(highlight_rust_line));
    seed_sample_annotations(&editor_state);

    let soft_wrap = Signal::new(false);
    let read_only = Signal::new(false);
    let stress_mode = Signal::new(false);
    let find_state = TextFieldState::new("");
    let active_match = Signal::new(0usize);
    let match_count = Signal::new(0usize);
    let focus_find = Signal::new(false);

    let run_find = clone!(
        [editor_state, active_match, match_count],
        move |query: &str| {
            let matches = editor_state.snapshot().find_all(query, false);
            let count = matches.len();
            match_count.set(count);
            if count == 0 {
                active_match.set(0);
                editor_state.set_search_matches(Vec::new(), None);
            } else {
                let idx = active_match.get_untracked().min(count - 1);
                active_match.set(idx);
                let target_line = editor_state.snapshot().byte_to_line(matches[idx].start);
                editor_state.set_search_matches(matches, Some(idx));
                editor_state.scroll_to_line(target_line, ScrollAlign::Center);
            }
        }
    );

    let step_match = |forward: bool| {
        clone!([editor_state, find_state, active_match], move || {
            let matches = editor_state
                .snapshot()
                .find_all(&find_state.get_untracked(), false);
            if !matches.is_empty() {
                let cur = active_match.get_untracked();
                let next = if forward {
                    (cur + 1) % matches.len()
                } else if cur == 0 {
                    matches.len() - 1
                } else {
                    cur - 1
                };
                active_match.set(next);
                let line = editor_state.snapshot().byte_to_line(matches[next].start);
                editor_state.set_search_matches(matches, Some(next));
                editor_state.scroll_to_line(line, ScrollAlign::Center);
            }
        })
    };
    let step_next = step_match(true);
    let step_prev = step_match(false);

    let result = lumina_ui::app("Lumina Code Editor")
        .size(1120, 760)
        .scroll(false)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::F),
            "Find in editor",
            clone!([focus_find], move || focus_find.set(true)),
        )
        .build(move |_ctx| {
            let toolbar_row = component(
                "editor-toolbar",
                clone!(
                    [
                        editor_state,
                        soft_wrap,
                        read_only,
                        stress_mode,
                        find_state,
                        active_match,
                        match_count,
                        focus_find,
                        run_find,
                        step_next,
                        step_prev
                    ],
                    move || {
                        let is_wrap = soft_wrap.get();
                        let is_ro = read_only.get();
                        let is_stress = stress_mode.get();
                        let is_dark = lumina_ui::preferences().color_scheme.is_dark();
                        let count = match_count.get();
                        let cur_m = active_match.get();
                        let should_focus_find = focus_find.get();
                        if should_focus_find {
                            focus_find.set(false);
                        }
                        let find_shortcut = Shortcut::new(Modifier::Primary, Key::F).display();

                        with_control_size(ControlSize::Small, || {
                            let mut find_field = text_input(&find_state)
                                .key("find-input")
                                .placeholder(format!("Find ({find_shortcut})…"))
                                .on_change(clone!([run_find], move |q| run_find(q)))
                                .on_submit(clone!([step_next], move |_| step_next()));
                            if should_focus_find {
                                find_field = find_field.request_focus();
                            }

                            let stress_btn = Tooltip::new("Toggle 100,000-line stress buffer")
                                .trigger(
                                    button(if is_stress {
                                        "100k Lines"
                                    } else {
                                        "Sample File"
                                    })
                                    .variant(ButtonVariant::Secondary)
                                    .active(is_stress)
                                    .build()
                                    .on_click(clone!(
                                        [editor_state, stress_mode, find_state, run_find],
                                        move || {
                                            let next = !stress_mode.get_untracked();
                                            stress_mode.set(next);
                                            if next {
                                                editor_state.set_text(&generate_100k_lines());
                                                editor_state.set_diagnostics(Vec::new());
                                                editor_state.set_gutter_markers(Vec::new());
                                            } else {
                                                editor_state.set_text(SAMPLE_RUST);
                                                seed_sample_annotations(&editor_state);
                                            }
                                            run_find(&find_state.get_untracked());
                                        }
                                    )),
                                )
                                .build();

                            let wrap_btn = Tooltip::new("Toggle soft word wrapping")
                                .trigger(
                                    button("Wrap")
                                        .variant(ButtonVariant::Secondary)
                                        .active(is_wrap)
                                        .build()
                                        .on_click(clone!([soft_wrap], move || {
                                            soft_wrap.set(!soft_wrap.get_untracked())
                                        })),
                                )
                                .build();

                            let ro_btn = Tooltip::new("Toggle read-only editing lock")
                                .trigger(
                                    button("Read-Only")
                                        .variant(ButtonVariant::Secondary)
                                        .active(is_ro)
                                        .build()
                                        .on_click(clone!([read_only], move || {
                                            read_only.set(!read_only.get_untracked())
                                        })),
                                )
                                .build();

                            let theme_btn = Tooltip::new("Switch Light / Dark theme")
                                .trigger(
                                    button(if is_dark { "Light" } else { "Dark" })
                                        .variant(ButtonVariant::Secondary)
                                        .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
                                        .build()
                                        .on_click(lumina_ui::toggle_color_scheme),
                                )
                                .build();

                            let prev_btn = Tooltip::new("Previous match")
                                .trigger(
                                    button("Prev")
                                        .variant(ButtonVariant::Secondary)
                                        .icon(WidgetIcons::pick_or(|i| i.chevron_left, '<'))
                                        .disabled(count == 0)
                                        .build()
                                        .on_click(step_prev.clone()),
                                )
                                .build();

                            let next_btn = Tooltip::new("Next match (Enter)")
                                .trigger(
                                    button("Next")
                                        .variant(ButtonVariant::Secondary)
                                        .icon(WidgetIcons::pick_or(|i| i.chevron_right, '>'))
                                        .disabled(count == 0)
                                        .build()
                                        .on_click(step_next.clone()),
                                )
                                .build();

                            hstack([
                                label("Code Editor").heading().build(),
                                stress_btn,
                                wrap_btn,
                                ro_btn,
                                theme_btn,
                                spacer().into(),
                                find_field.build().with_style(|s| s.width(180.0)),
                                label(if count > 0 {
                                    format!("{}/{count}", cur_m + 1)
                                } else {
                                    "0 matches".to_string()
                                })
                                .caption()
                                .secondary()
                                .build(),
                                prev_btn,
                                next_btn,
                            ])
                            .gap(Space::Sm)
                            .align(AlignItems::Center)
                            .build()
                            .with_style(|s| s.padding_vh(Space::Sm, Space::Md))
                        })
                    }
                ),
            );

            let editor_pane = component(
                "editor-main",
                clone!([editor_state, soft_wrap, read_only], move || {
                    code_editor(&editor_state)
                        .key("main-editor")
                        .label("Source code editor")
                        .soft_wrap(soft_wrap.get())
                        .read_only(read_only.get())
                        .placeholder("Start typing code...")
                        .build()
                }),
            );

            let footer = component(
                "editor-status",
                clone!([editor_state], move || {
                    let pos = editor_state.cursor_position();
                    let lines = editor_state.line_count();
                    let bytes = editor_state.len_bytes();
                    let cursors = editor_state.selections().len();
                    let eol = match editor_state.line_ending() {
                        LineEnding::Lf => "LF",
                        LineEnding::CrLf => "CRLF",
                    };
                    status_bar()
                        .left(vec![
                            label(format!("Ln {}, Col {}", pos.line + 1, pos.col_utf8 + 1))
                                .caption()
                                .build(),
                        ])
                        .right(vec![
                            label(format!(
                                "{cursors} cursor{}  •  {lines} lines  •  {bytes} B  •  {eol}  •  UTF-8",
                                if cursors == 1 { "" } else { "s" }
                            ))
                            .caption()
                            .secondary()
                            .build(),
                        ])
                        .build()
                        .with_style(|s| s.padding_vh(Space::None, Space::Sm))
                }),
            );

            vstack([
                toolbar_row.no_shrink(),
                editor_pane.flex_fill(),
                footer.no_shrink(),
            ])
            .gap(Space::Px(0.0))
            .build()
            .fill_height()
        })
        .run();
    if let Err(err) = result {
        eprintln!("code_editor_demo error: {err}");
    }
}
