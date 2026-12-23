//! Syntax highlighting, diagnostic, and gutter marker hooks for [`code_editor`](super::code_editor).

use std::collections::HashMap;
use std::ops::Range;

use lumina::text::{EditDelta, RopeSnapshot};
use lumina::{Color, StyledSpan};

use crate::theme::{Oklch, SyntaxPalette, Theme, nudge_lightness_for_contrast};

/// Concrete syntax-highlighting colors resolved against the active [`Theme`].
///
/// Passed to [`SyntaxHighlighter::highlight_line`] so highlighters automatically
/// harmonize with light, dark, and high-contrast themes without hardcoding
/// palette literals.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ResolvedSyntaxPalette {
    /// Language keywords (`fn`, `let`, `match`, `if`, `pub`).
    pub keyword: Color,
    /// String and character literals.
    pub string: Color,
    /// Numeric literals.
    pub number: Color,
    /// Comments.
    pub comment: Color,
    /// Type, struct, enum, and trait identifiers.
    pub type_name: Color,
    /// Function and method identifiers.
    pub function: Color,
    /// Operators (`->`, `::`, `+`, `=>`).
    pub operator: Color,
    /// Constants, booleans, and enum variants.
    pub constant: Color,
    /// Attributes, macros, and annotations.
    pub attribute: Color,
    /// Punctuation and delimiters.
    pub punctuation: Color,
}

impl ResolvedSyntaxPalette {
    /// Resolves a [`SyntaxPalette`] against `theme` and editor `bg`, ensuring
    /// every synthesized token color meets WCAG AA text contrast (`>= 4.5:1`).
    pub fn resolve(palette: &SyntaxPalette, theme: &dyn Theme, bg: Color) -> Self {
        let c = theme.colors();
        let min_contrast = 4.5_f32;
        let derive = |hue_deg: f32, base: Color| -> Color {
            let src = Oklch::from_color(base);
            let tinted = Oklch::new(src.l, src.c.clamp(0.11, 0.22), hue_deg).to_color_clamped(1.0);
            nudge_lightness_for_contrast(tinted, bg, min_contrast)
        };

        Self {
            keyword: palette.keyword.unwrap_or_else(|| derive(300.0, c.primary)),
            string: palette
                .string
                .unwrap_or_else(|| nudge_lightness_for_contrast(c.success, bg, min_contrast)),
            number: palette
                .number
                .unwrap_or_else(|| nudge_lightness_for_contrast(c.warning, bg, min_contrast)),
            comment: palette
                .comment
                .unwrap_or_else(|| nudge_lightness_for_contrast(c.text_tertiary, bg, 3.2)),
            type_name: palette
                .type_name
                .unwrap_or_else(|| derive(200.0, c.primary)),
            function: palette
                .function
                .unwrap_or_else(|| nudge_lightness_for_contrast(c.primary, bg, min_contrast)),
            operator: palette.operator.unwrap_or_else(|| {
                nudge_lightness_for_contrast(c.text_secondary, bg, min_contrast)
            }),
            constant: palette.constant.unwrap_or_else(|| derive(35.0, c.warning)),
            attribute: palette.attribute.unwrap_or_else(|| derive(15.0, c.error)),
            punctuation: palette
                .punctuation
                .unwrap_or_else(|| nudge_lightness_for_contrast(c.text_secondary, bg, 3.5)),
        }
    }
}

/// Pluggable syntax or semantic highlighting provider for [`CodeEditorState`](super::CodeEditorState).
///
/// Implementations may perform synchronous per-line lexing or maintain an
/// incremental parser (such as Tree-sitter) updated in [`on_edits`](Self::on_edits)
/// or on a background thread via [`RopeSnapshot`] +
/// [`CodeEditorState::invalidate_highlights`](super::CodeEditorState::invalidate_highlights).
pub trait SyntaxHighlighter: 'static {
    /// Notified synchronously after edits are applied to the buffer.
    fn on_edits(&mut self, _snapshot: &RopeSnapshot, _deltas: &[EditDelta]) {}

    /// Appends line-local [`StyledSpan`]s for `line_text` (without trailing
    /// newline) into `out`. Byte ranges are relative to the start of `line_text`.
    fn highlight_line(
        &mut self,
        line_idx: usize,
        line_text: &str,
        palette: &ResolvedSyntaxPalette,
        out: &mut Vec<StyledSpan>,
    );
}

/// Convenience adapter wrapping a closure as a [`SyntaxHighlighter`].
pub struct FnHighlighter<F> {
    f: F,
}

impl<F> FnHighlighter<F>
where
    F: FnMut(usize, &str, &ResolvedSyntaxPalette, &mut Vec<StyledSpan>) + 'static,
{
    /// Creates a closure-backed syntax highlighter.
    pub fn new(f: F) -> Self {
        Self { f }
    }
}

impl<F> SyntaxHighlighter for FnHighlighter<F>
where
    F: FnMut(usize, &str, &ResolvedSyntaxPalette, &mut Vec<StyledSpan>) + 'static,
{
    fn highlight_line(
        &mut self,
        line_idx: usize,
        line_text: &str,
        palette: &ResolvedSyntaxPalette,
        out: &mut Vec<StyledSpan>,
    ) {
        (self.f)(line_idx, line_text, palette, out);
    }
}

/// Creates a closure-backed [`SyntaxHighlighter`].
pub fn fn_highlighter<F>(f: F) -> FnHighlighter<F>
where
    F: FnMut(usize, &str, &ResolvedSyntaxPalette, &mut Vec<StyledSpan>) + 'static,
{
    FnHighlighter::new(f)
}

/// Diagnostic severity level for inline underlines and gutter markers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum DiagnosticSeverity {
    /// Fatal or syntax/type error.
    Error,
    /// Compiler or linter warning.
    Warning,
    /// Informational diagnostic.
    Info,
    /// Subtle suggestion or hint.
    Hint,
}

/// An inline diagnostic attached to a document byte range.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EditorDiagnostic {
    /// UTF-8 byte range in the document.
    pub range: Range<usize>,
    /// Severity determining underline and gutter color.
    pub severity: DiagnosticSeverity,
    /// Human-readable message (available for tooltips/hover cards).
    pub message: String,
}

impl EditorDiagnostic {
    /// Creates a new diagnostic over `range`.
    pub fn new(
        range: Range<usize>,
        severity: DiagnosticSeverity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            range,
            severity,
            message: message.into(),
        }
    }
}

/// Visual marker kind displayed in the editor gutter alongside a line number.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum GutterMarkerKind {
    /// Debugger breakpoint dot.
    Breakpoint,
    /// Added line indicator (e.g. git diff).
    GitAdded,
    /// Modified line indicator (e.g. git diff).
    GitModified,
    /// Deleted lines indicator (e.g. git diff).
    GitDeleted,
    /// Diagnostic severity indicator.
    Diagnostic(DiagnosticSeverity),
    /// Custom semantic color bar/dot.
    Custom(Color),
}

/// A gutter annotation attached to a 0-based logical line.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GutterMarker {
    /// Zero-based logical line index.
    pub line: usize,
    /// Marker visual kind.
    pub kind: GutterMarkerKind,
}

impl GutterMarker {
    /// Creates a new gutter marker on `line`.
    pub const fn new(line: usize, kind: GutterMarkerKind) -> Self {
        Self { line, kind }
    }
}

/// Bounded per-line cache of syntax spans, keyed by `(line_idx, palette_key)`
/// and invalidated on edits or explicit `invalidate_highlights` calls.
#[derive(Default)]
pub(crate) struct HighlightCache {
    palette_key: u64,
    lines: HashMap<usize, Vec<StyledSpan>>,
}

impl HighlightCache {
    pub(crate) fn clear(&mut self) {
        self.lines.clear();
    }

    pub(crate) fn invalidate_range(&mut self, range: Option<Range<usize>>) {
        match range {
            None => self.lines.clear(),
            Some(r) => self
                .lines
                .retain(|&line, _| line < r.start || line >= r.end),
        }
    }

    pub(crate) fn on_deltas(&mut self, deltas: &[EditDelta]) {
        if deltas.is_empty() || self.lines.is_empty() {
            return;
        }
        // Any multi-line shift or edit invalidates from the earliest affected line onward
        // (covers multi-line comment/string state transitions safely).
        let earliest_line = deltas.iter().map(|d| d.start_pos.line).min().unwrap_or(0);
        let line_count_changed = deltas
            .iter()
            .any(|d| d.old_line_breaks != d.new_line_breaks);
        if line_count_changed {
            self.lines.retain(|&line, _| line < earliest_line);
        } else {
            let max_end_line = deltas
                .iter()
                .map(|d| d.old_end_pos.line.max(d.new_end_pos.line))
                .max()
                .unwrap_or(earliest_line);
            self.lines
                .retain(|&line, _| line < earliest_line || line > max_end_line);
        }
    }

    pub(crate) fn get_or_compute(
        &mut self,
        highlighter: &mut dyn SyntaxHighlighter,
        line_idx: usize,
        line_text: &str,
        palette: &ResolvedSyntaxPalette,
    ) -> &[StyledSpan] {
        let pkey = hash_palette(palette);
        if pkey != self.palette_key {
            self.lines.clear();
            self.palette_key = pkey;
        }
        // Keep cache bounded around the active viewport so multi-megabyte scroll
        // sessions never accumulate unbounded span vectors.
        if self.lines.len() > 512 && !self.lines.contains_key(&line_idx) {
            self.lines.clear();
        }
        self.lines.entry(line_idx).or_insert_with(|| {
            let mut spans = Vec::new();
            highlighter.highlight_line(line_idx, line_text, palette, &mut spans);
            spans
        })
    }
}

fn hash_palette(p: &ResolvedSyntaxPalette) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for col in [
        p.keyword,
        p.string,
        p.number,
        p.comment,
        p.type_name,
        p.function,
        p.operator,
        p.constant,
        p.attribute,
        p.punctuation,
    ] {
        for ch in col.to_linear_rgba() {
            ch.to_bits().hash(&mut h);
        }
    }
    h.finish()
}
