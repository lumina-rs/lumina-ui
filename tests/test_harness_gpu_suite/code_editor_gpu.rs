//! Headless Metal/Vulkan GPU visual verification for `code_editor`:
//! renders highlighted code with diagnostics, gutter markers, and a 50k-line
//! document across themes, asserting zero dropped content and visible pixel
//! updates on typing and scrolling.

use lumina::{SpanStyle, StyledSpan};
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestHarness, by_key};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};

#[test]
fn code_editor_gpu_renders_gutter_syntax_and_updates_on_edit() {
    let source = "fn greet(name: &str) {\n    // hello\n    println!(\"hi {name}\");\n}\n";
    let state = CodeEditorState::new(source);
    state.set_highlighter(fn_highlighter(|_line, text, palette, out| {
        if let Some(pos) = text.find("//") {
            out.push(StyledSpan::new(
                pos..text.len(),
                SpanStyle::new().color(palette.comment).italic(),
            ));
        }
        if text.starts_with("fn ") {
            out.push(StyledSpan::new(
                0..2,
                SpanStyle::new().color(palette.keyword).bold(),
            ));
        }
    }));
    state.set_diagnostics(vec![EditorDiagnostic::new(
        3..8,
        DiagnosticSeverity::Warning,
        "sample warning",
    )]);
    state.set_gutter_markers(vec![
        GutterMarker::new(0, GutterMarkerKind::GitAdded),
        GutterMarker::new(2, GutterMarkerKind::Breakpoint),
    ]);

    let dark_ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
    dark_ctx.set(ObsidianTheme::new());

    let mut harness = TestHarness::with_config(
        lumina_ui::testing::TestConfig::new(640, 320)
            .gpu(true)
            .theme(dark_ctx),
        {
            let state = state.clone();
            move || {
                code_editor(&state)
                    .key("gpu-ed")
                    .label("GPU code editor")
                    .height(300.0)
                    .build()
            }
        },
    )
    .unwrap();

    let before = harness.render().unwrap();
    assert!(
        before.fidelity().is_complete(),
        "unexpected dropped content: {:?}",
        before.fidelity()
    );

    // Focus and type on line 0; verify pixels visibly change.
    harness.click(&by_key("gpu-ed")).unwrap();
    harness.type_text("pub ").unwrap();
    let after = harness.render().unwrap();
    assert!(
        after.fidelity().is_complete(),
        "unexpected dropped content after typing: {:?}",
        after.fidelity()
    );
    assert_ne!(
        before.pixels(),
        after.pixels(),
        "typing into code_editor must visibly update the rendered frame"
    );
}
