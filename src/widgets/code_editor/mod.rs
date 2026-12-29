//! Virtualized, rope-backed code & document editor widget.
//!
//! [`code_editor`] composes a [`CodeEditorState`] (backed by
//! [`DocumentBuffer`](lumina::text::DocumentBuffer) and `f64` window-relative
//! scrolling) into a theme-native editor supporting:
//!
//! - $O(\log n)$ editing and $O(1)$ immutable [`RopeSnapshot`](lumina::text::RopeSnapshot)s
//!   for multi-megabyte files.
//! - Per-visible-line `View::text` mounting (~40–80 lines in the tree regardless
//!   of file size) so typing invalidates only the edited line's glyph cache.
//! - Window-relative `f64` vertical & horizontal scrolling (scaling past 10M+
//!   lines with a horizontally pinned line-number gutter).
//! - Optional soft-wrap with $O(\log n)$ Fenwick-tree line heights, multi-cursor
//!   editing, pluggable [`SyntaxHighlighter`], inline diagnostics, search-match
//!   highlights, bracket matching, IME composition, and responder-chain
//!   [`StandardCommand`](lumina::StandardCommand) routing.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! let editor_state = CodeEditorState::new("fn main() {\n    println!(\"hello\");\n}\n");
//! let view = code_editor(&editor_state).build();
//! ```

mod highlight;
mod input;
mod state;
mod wrap;

pub use highlight::{
    DiagnosticSeverity, EditorDiagnostic, FnHighlighter, GutterMarker, GutterMarkerKind,
    ResolvedSyntaxPalette, SyntaxHighlighter, fn_highlighter,
};
pub use state::{CodeEditorState, ScrollAlign};

use std::rc::Rc;

use lumina::text::EditDelta;
use lumina::{
    AlignItems, CaretInfo, Color, CursorStyle, EventResult, ImeContentKind, ImeContentType,
    ImeEvent, JustifyContent, KeyEvent, Overflow, PointerEvent, PointerType, Position, Radius,
    Role, ScrollEvent, SelectionInfo, Space, SpanStyle, Style, StyleOverride, StyledSpan,
    TextAlign, TextEditInfo, TextOverflow, View,
};
use web_time::Instant;

use crate::component::component;
use crate::theme::{
    CodeEditorTheme, FocusIndicatorStyle, StyledText, TextMetrics, Theme, ThemeContext,
};
use crate::widgets::claim_scoped_key;
use crate::widgets::scrollbar::ScrollbarConfig;
use crate::widgets::text_input::{PointerDragMode, map_spans_for_ime};

use input::{
    EditorInputOptions, find_matching_bracket, handle_ime_event, handle_key_event,
    handle_standard_command, hit_test_document, intersect_selection_with_line,
};
use state::{CodeEditorInner, OVERSCAN_LINES, PendingScrollTarget, ScrollbarInteraction};

/// Double/triple-click timing window in milliseconds.
const MULTI_CLICK_MS: u128 = 450;
/// Maximum pointer travel (logical px) between consecutive multi-clicks.
const MULTI_CLICK_SLOP_PX: f32 = 6.0;
/// Bounded AccessKit value context radius (lines above and below active line).
const A11Y_CONTEXT_LINES: usize = 2;
/// Maximum byte length published in AccessKit `a11y_value`.
const A11Y_VALUE_BYTE_CAP: usize = 4096;

type KeyOverrideFn = Rc<dyn Fn(&KeyEvent, &CodeEditorState) -> EventResult>;
type EditCallback = Rc<dyn Fn(&[EditDelta])>;

#[derive(Clone, Debug)]
struct ResolvedEditorTheme {
    background: Color,
    gutter_background: Color,
    gutter_text: Color,
    gutter_active_text: Color,
    gutter_border: Color,
    active_line_background: Color,
    border_color: Color,
    focus_border_color: Color,
    text_color: Color,
    placeholder_color: Color,
    selection_color: Color,
    secondary_selection_color: Color,
    caret_color: Color,
    caret_width: f32,
    caret_blink_ms: u64,
    matching_bracket_bg: Color,
    search_match_bg: Color,
    active_search_match_bg: Color,
    diagnostic_error: Color,
    diagnostic_warning: Color,
    diagnostic_info: Color,
    diagnostic_hint: Color,
    git_added: Color,
    git_modified: Color,
    git_deleted: Color,
    border_width: f32,
    corner_radius: f32,
    font: TextMetrics,
    line_height: f32,
    monospace_font_family: String,
    gutter_padding_h: f32,
    content_padding_h: f32,
    content_padding_v: f32,
    focus_ring_width: f32,
    focus_ring_color: Color,
    focus_style: FocusIndicatorStyle,
    scrollbar: ScrollbarConfig,
    syntax: ResolvedSyntaxPalette,
}

impl ResolvedEditorTheme {
    fn from_theme(theme: &dyn Theme, override_cfg: Option<&CodeEditorTheme>) -> Self {
        let cfg = override_cfg.cloned().unwrap_or_else(|| theme.code_editor());
        let c = theme.colors();
        let fr = theme.focus_ring();
        let density = theme.density().scale;
        let font = theme.text_style(cfg.text);
        let line_height = (font.size * cfg.line_height_multiplier.unwrap_or(1.45))
            .round()
            .max(12.0);
        let background = cfg.background.unwrap_or(c.background);
        let syntax = ResolvedSyntaxPalette::resolve(&cfg.syntax, theme, background);

        Self {
            background,
            gutter_background: cfg.gutter_background.unwrap_or(c.surface),
            gutter_text: cfg.gutter_text.unwrap_or(c.text_tertiary),
            gutter_active_text: cfg.gutter_active_text.unwrap_or(c.text),
            gutter_border: cfg.gutter_border.unwrap_or(c.divider),
            active_line_background: cfg
                .active_line_background
                .unwrap_or_else(|| c.primary.with_alpha(0.06)),
            border_color: cfg.border_color.unwrap_or(c.border),
            focus_border_color: cfg.focus_border_color.unwrap_or(c.primary),
            text_color: c.text,
            placeholder_color: c.text_tertiary,
            selection_color: cfg.selection_color.unwrap_or(c.selection),
            secondary_selection_color: cfg.secondary_selection_color.unwrap_or_else(|| {
                c.selection
                    .with_alpha((c.selection.alpha() * 0.7).max(0.15))
            }),
            caret_color: cfg.caret_color.unwrap_or(c.primary),
            caret_width: cfg.caret_width,
            caret_blink_ms: cfg.caret_blink_ms,
            matching_bracket_bg: cfg
                .matching_bracket_background
                .unwrap_or_else(|| c.primary.with_alpha(0.16)),
            search_match_bg: cfg
                .search_match_background
                .unwrap_or_else(|| c.warning.with_alpha(0.24)),
            active_search_match_bg: cfg
                .active_search_match_background
                .unwrap_or_else(|| c.warning.with_alpha(0.45)),
            diagnostic_error: cfg.diagnostic_error.unwrap_or(c.error),
            diagnostic_warning: cfg.diagnostic_warning.unwrap_or(c.warning),
            diagnostic_info: cfg.diagnostic_info.unwrap_or(c.primary),
            diagnostic_hint: cfg.diagnostic_hint.unwrap_or(c.text_tertiary),
            git_added: c.success,
            git_modified: c.warning,
            git_deleted: c.error,
            border_width: cfg.border_width,
            corner_radius: cfg.corner_radius.unwrap_or(theme.radii().md),
            font,
            line_height,
            monospace_font_family: theme.monospace_font_family().to_string(),
            gutter_padding_h: cfg.gutter_padding_h * density,
            content_padding_h: cfg.content_padding_h * density,
            content_padding_v: cfg.content_padding_v * density,
            focus_ring_width: fr.width,
            focus_ring_color: fr.color,
            focus_style: fr.style,
            scrollbar: ScrollbarConfig::from_theme(theme),
            syntax,
        }
    }
}

/// Builder for a virtualized, rope-backed code editor widget.
pub struct CodeEditor {
    state: CodeEditorState,
    key: Option<String>,
    label: Option<String>,
    placeholder: Option<String>,
    read_only: bool,
    soft_wrap: bool,
    line_numbers: bool,
    highlight_active_line: bool,
    tab_width: usize,
    insert_spaces: bool,
    fixed_height: Option<f32>,
    theme_data: Option<ResolvedEditorTheme>,
    on_edit: Option<EditCallback>,
    on_key_override: Option<KeyOverrideFn>,
}

/// Creates a virtualized code editor bound to `state`.
pub fn code_editor(state: &CodeEditorState) -> CodeEditor {
    CodeEditor {
        state: state.clone(),
        key: None,
        label: None,
        placeholder: None,
        read_only: false,
        soft_wrap: false,
        line_numbers: true,
        highlight_active_line: true,
        tab_width: 4,
        insert_spaces: true,
        fixed_height: None,
        theme_data: None,
        on_edit: None,
        on_key_override: None,
    }
}

impl CodeEditor {
    /// Sets an explicit persistent widget key.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the accessible label announced by screen readers.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets placeholder text shown when the document is empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// Makes the editor read-only (selection, copy, and navigation remain active).
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Enables or disables soft line wrapping (default: `false`).
    pub fn soft_wrap(mut self, wrap: bool) -> Self {
        self.soft_wrap = wrap;
        self
    }

    /// Shows or hides the pinned line-number gutter (default: `true`).
    pub fn line_numbers(mut self, show: bool) -> Self {
        self.line_numbers = show;
        self
    }

    /// Highlights the active caret's logical line (default: `true`).
    pub fn highlight_active_line(mut self, highlight: bool) -> Self {
        self.highlight_active_line = highlight;
        self
    }

    /// Sets the number of spaces per Tab indentation level (default: `4`).
    pub fn tab_width(mut self, spaces: usize) -> Self {
        self.tab_width = spaces.max(1);
        self
    }

    /// Controls whether Tab inserts spaces (`true`, default) or a literal `\t` (`false`).
    pub fn insert_spaces(mut self, spaces: bool) -> Self {
        self.insert_spaces = spaces;
        self
    }

    /// Sets a fixed outer height in logical pixels (omit to fill parent flex height).
    pub fn height(mut self, px: f32) -> Self {
        self.fixed_height = Some(px.max(40.0));
        self
    }

    /// Applies an explicit theme override.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(ResolvedEditorTheme::from_theme(theme, None));
        self
    }

    /// Invoked whenever a user edit mutates the document, with the exact [`EditDelta`]s.
    pub fn on_edit<F: Fn(&[EditDelta]) + 'static>(mut self, f: F) -> Self {
        self.on_edit = Some(Rc::new(f));
        self
    }

    /// Installs a key-event interceptor invoked before built-in editor keybindings
    /// (for Vim/Emacs modes, command palettes, or autocomplete navigation).
    pub fn on_key_override<F: Fn(&KeyEvent, &CodeEditorState) -> EventResult + 'static>(
        mut self,
        f: F,
    ) -> Self {
        self.on_key_override = Some(Rc::new(f));
        self
    }

    /// Builds the code editor into a [`View`].
    pub fn build(self) -> View {
        let state = self.state;
        let key = self.key.unwrap_or_else(|| {
            claim_scoped_key(&format!("code-editor-{:?}", state.signal_id()), None)
        });
        let key_for_wrapper = key.clone();
        let label = self.label.unwrap_or_else(|| "Code editor".to_string());
        let placeholder = self.placeholder;
        let read_only = self.read_only;
        let soft_wrap = self.soft_wrap;
        let line_numbers = self.line_numbers;
        let highlight_active_line = self.highlight_active_line;
        let tab_width = self.tab_width;
        let insert_spaces = self.insert_spaces;
        let fixed_height = self.fixed_height;
        let explicit_theme = self.theme_data;
        let on_edit = self.on_edit;
        let on_key_override = self.on_key_override;

        // Wrap the isolated component inside a thin flex container so even if a
        // caller returns `code_editor(&state).build()` directly from an outer
        // `component(...)` (which stamps its own key onto the returned root),
        // the editor's internal component key is never overwritten and partial
        // rebuilds + post-layout viewport measurement always settle on frame 1.
        let inner_comp_key = format!("{key}-body");
        let wrapper_style = if let Some(h) = fixed_height {
            Style::new()
                .width_percent(100.0)
                .min_width(0.0)
                .height(h)
                .flex_shrink(0.0)
        } else {
            Style::new()
                .width_percent(100.0)
                .min_width(0.0)
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_height(0.0)
        };
        let editor_component = component(inner_comp_key, move || {
            let td = explicit_theme.clone().unwrap_or_else(|| {
                ResolvedEditorTheme::from_theme(&*ThemeContext::current_theme(), None)
            });
            build_editor_body(
                &state,
                &key,
                &label,
                placeholder.as_deref(),
                read_only,
                soft_wrap,
                line_numbers,
                highlight_active_line,
                tab_width,
                insert_spaces,
                fixed_height,
                &td,
                on_edit.clone(),
                on_key_override.clone(),
            )
        });
        View::new()
            .key(key_for_wrapper)
            .style(wrapper_style)
            .child(editor_component)
    }
}

#[allow(clippy::too_many_arguments)]
fn build_editor_body(
    state: &CodeEditorState,
    key: &str,
    a11y_label: &str,
    placeholder: Option<&str>,
    read_only: bool,
    soft_wrap: bool,
    line_numbers: bool,
    highlight_active_line: bool,
    tab_width: usize,
    insert_spaces: bool,
    fixed_height: Option<f32>,
    td: &ResolvedEditorTheme,
    on_edit: Option<EditCallback>,
    on_key_override: Option<KeyOverrideFn>,
) -> View {
    // Subscribe to reactive signals so only relevant state changes rebuild this component.
    // Measure the inner `{key}-code-clip` child rather than the outer root so wrapping
    // `code_editor(&state)` directly inside a caller's `component(...)` can never
    // overwrite the measured key.
    let (focused, cursor_rev, viewport, bar_state, code_clip_key) = {
        let inner = state.inner.borrow();
        let _ver = inner.version.get();
        let cursor_rev = inner.cursor_revision.get();
        let _scr = inner.scroll_revision.get();
        let _hl = inner.highlight_revision.get();
        let focused = inner.focused.get();
        let bar_state = inner.bar_interaction.get();
        let clip_key = format!("{key}-code-clip");
        crate::register_measured_size(clip_key.clone(), &inner.viewport_size);
        let vp = inner.viewport_size.get();
        (focused, cursor_rev, vp, bar_state, clip_key)
    };

    let cursor_visible = if focused && !read_only {
        if td.caret_blink_ms > 0 {
            crate::widgets::text_edit_common::track_caret_blink();
        }
        state.cursor_visible(td.caret_blink_ms)
    } else {
        false
    };
    let line_h = td.line_height;
    let est_char_w = (td.font.size * 0.6).max(6.0);

    let snap = state.snapshot();
    let line_count = snap.line_count();
    let has_markers = !state.inner.borrow().gutter_markers.is_empty()
        || !state.inner.borrow().diagnostics.is_empty();
    let show_gutter = line_numbers || has_markers;
    let digits = line_count.max(1).ilog10() as usize + 1;
    let number_w = if line_numbers {
        digits.max(2) as f32 * est_char_w
    } else {
        0.0
    };
    let marker_strip_w = if has_markers { 10.0 } else { 0.0 };
    let gutter_w = if show_gutter {
        (number_w + td.gutter_padding_h * 2.0 + marker_strip_w).ceil()
    } else {
        0.0
    };

    let viewport_h = fixed_height
        .map(|h| (h - td.border_width * 2.0).max(line_h))
        .unwrap_or_else(|| viewport.height.max(line_h));
    // `viewport` measures `{key}-code-clip` directly (already excluding the gutter).
    let content_viewport_w = (viewport.width - td.content_padding_h * 2.0).max(40.0);
    let inner_viewport_h = (viewport_h - td.content_padding_v * 2.0).max(line_h);

    // Sync wrap height map, settle pending scroll targets, reconcile caret-follow,
    // and compute the quantized visible window [first_line..last_line].
    let (
        mounted_lines,
        window_origin_y,
        scroll_y,
        scroll_x,
        max_scroll_y,
        max_scroll_x,
        total_h,
        total_w,
        selections,
        primary_pos,
        preedit_info,
    ) = {
        let mut inner = state.inner.borrow_mut();

        // Refine wrap heights from the previous frame's TextHitCache when soft-wrapping.
        if soft_wrap {
            let prev_range = inner.mounted_lines.clone();
            for line_idx in prev_range {
                let line_key = format!("{key}-line-{line_idx}");
                if let Some(rows) = crate::with_text_geometry(&line_key, |c| c.rows.len().max(1)) {
                    let top = inner.heights.line_top(line_idx);
                    let (changed, delta) = inner.heights.update_measured_rows(line_idx, rows);
                    if changed && top < inner.scroll_y {
                        inner.scroll_y = (inner.scroll_y + delta).max(0.0);
                    }
                }
            }
        }

        inner
            .heights
            .sync_config(&snap, line_h, soft_wrap, content_viewport_w, est_char_w);

        let total_h = inner.heights.total_height() + f64::from(td.content_padding_v * 2.0);
        let max_scroll_y = (total_h - f64::from(viewport_h)).max(0.0);

        let longest_px = snap.longest_line_bytes() as f64 * f64::from(est_char_w)
            + f64::from(td.content_padding_h * 2.0)
            + 32.0;
        let total_w = if soft_wrap {
            f64::from(content_viewport_w)
        } else {
            longest_px.max(f64::from(content_viewport_w))
        };
        let max_scroll_x = if soft_wrap {
            0.0
        } else {
            (total_w - f64::from(content_viewport_w)).max(0.0)
        };

        // Honor programmatic scroll_to_line requests first.
        if let Some(PendingScrollTarget { line, align }) = inner.pending_scroll.take() {
            let line_top = inner.heights.line_top(line);
            let line_bot = line_top + f64::from(inner.heights.height(line));
            let vp_h64 = f64::from(inner_viewport_h);
            inner.scroll_y = match align {
                ScrollAlign::Top => line_top,
                ScrollAlign::Center => line_top - (vp_h64 - f64::from(line_h)) * 0.5,
                ScrollAlign::Bottom => line_bot - vp_h64,
                ScrollAlign::Nearest => {
                    if line_top < inner.scroll_y {
                        line_top
                    } else if line_bot > inner.scroll_y + vp_h64 {
                        line_bot - vp_h64
                    } else {
                        inner.scroll_y
                    }
                }
            };
        } else if inner.last_caret_follow_rev != Some(cursor_rev) {
            inner.last_caret_follow_rev = Some(cursor_rev);
            let caret_pos = inner.buffer.cursor_position();
            let line_top = inner.heights.line_top(caret_pos.line);
            let line_bot = line_top + f64::from(inner.heights.height(caret_pos.line));
            let vp_h64 = f64::from(inner_viewport_h);
            if line_top < inner.scroll_y {
                inner.scroll_y = line_top;
            } else if line_bot > inner.scroll_y + vp_h64 {
                inner.scroll_y = line_bot - vp_h64;
            }
            if !soft_wrap {
                let caret_x = caret_pos.col_utf8 as f64 * f64::from(est_char_w);
                let vp_w64 = f64::from(content_viewport_w);
                if caret_x < inner.scroll_x {
                    inner.scroll_x = (caret_x - 24.0).max(0.0);
                } else if caret_x + 24.0 > inner.scroll_x + vp_w64 {
                    inner.scroll_x = caret_x + 24.0 - vp_w64;
                }
            }
        }

        inner.scroll_y = inner.scroll_y.clamp(0.0, max_scroll_y);
        inner.scroll_x = inner.scroll_x.clamp(0.0, max_scroll_x);

        // Compute visible line range quantized to OVERSCAN_LINES blocks.
        let first_vis = inner.heights.line_at_y(inner.scroll_y);
        let last_vis = inner
            .heights
            .line_at_y(inner.scroll_y + f64::from(viewport_h))
            .min(line_count.saturating_sub(1));
        let start_line =
            (first_vis.saturating_sub(OVERSCAN_LINES) / OVERSCAN_LINES) * OVERSCAN_LINES;
        let end_line = (last_vis + 1 + OVERSCAN_LINES).min(line_count);
        let mounted = start_line..end_line.max(start_line + 1).min(line_count);
        let origin_y = inner.heights.line_top(mounted.start);
        inner.mounted_lines = mounted.clone();
        inner.window_origin_y = origin_y;

        let selections = inner.buffer.selections().clone();
        let primary_pos = inner.buffer.cursor_position();
        let preedit = inner.ime.preedit().map(|text| {
            (
                text.to_string(),
                inner.ime.cursor(),
                inner.preedit_style.clone(),
            )
        });

        (
            mounted,
            origin_y,
            inner.scroll_y,
            inner.scroll_x,
            max_scroll_y,
            max_scroll_x,
            total_h,
            total_w,
            selections,
            primary_pos,
            preedit,
        )
    };

    let sub_y = (scroll_y - window_origin_y) as f32;
    let sub_x = scroll_x as f32;
    let primary_sel = selections.primary();
    let matching_brackets = if focused {
        find_matching_bracket(&snap, primary_sel.active)
    } else {
        None
    };

    let (diagnostics, search_matches, active_search_match, gutter_markers) = {
        let inner = state.inner.borrow();
        (
            inner.diagnostics.clone(),
            inner.search_matches.clone(),
            inner.active_search_match,
            inner.gutter_markers.clone(),
        )
    };

    // Build visible gutter rows and visible code rows in lockstep.
    let mut gutter_rows = Vec::with_capacity(if show_gutter { mounted_lines.len() } else { 0 });
    let mut code_rows = Vec::with_capacity(mounted_lines.len());
    let mut line_scratch = String::with_capacity(128);

    for line_idx in mounted_lines.clone() {
        let content_range = snap.line_content_byte_range(line_idx).unwrap_or(0..0);
        let full_range = snap.line_byte_range(line_idx).unwrap_or(0..0);
        snap.line_str_into(line_idx, &mut line_scratch);
        let row_h = state.inner.borrow().heights.height(line_idx);
        let is_active_line = line_idx == primary_pos.line;

        // Collect per-line spans: syntax -> matching brackets -> search matches -> diagnostics.
        let mut line_spans: Vec<StyledSpan> = Vec::new();
        {
            let mut inner = state.inner.borrow_mut();
            let CodeEditorInner {
                highlighter,
                highlight_cache,
                ..
            } = &mut *inner;
            if let Some(hl) = highlighter.as_deref_mut() {
                let cached =
                    highlight_cache.get_or_compute(hl, line_idx, &line_scratch, &td.syntax);
                line_spans.extend_from_slice(cached);
            }
        }

        if let Some((b1, b2)) = matching_brackets {
            for b in [b1, b2] {
                if b >= content_range.start && b < content_range.end {
                    let rel = b - content_range.start;
                    line_spans.push(StyledSpan::background(
                        rel..(rel + 1),
                        td.matching_bracket_bg,
                    ));
                }
            }
        }

        for (match_idx, mr) in search_matches.iter().enumerate() {
            if mr.end <= content_range.start || mr.start >= content_range.end {
                continue;
            }
            let lo = mr.start.saturating_sub(content_range.start);
            let hi = mr
                .end
                .saturating_sub(content_range.start)
                .min(content_range.len());
            if lo < hi {
                let bg = if active_search_match == Some(match_idx) {
                    td.active_search_match_bg
                } else {
                    td.search_match_bg
                };
                line_spans.push(StyledSpan::background(lo..hi, bg));
            }
        }

        let mut line_diag_severity: Option<DiagnosticSeverity> = None;
        for diag in &diagnostics {
            if diag.range.end <= content_range.start || diag.range.start >= content_range.end {
                continue;
            }
            line_diag_severity = Some(match line_diag_severity {
                Some(prev) => prev.min(diag.severity),
                None => diag.severity,
            });
            let lo = diag.range.start.saturating_sub(content_range.start);
            let hi = diag
                .range
                .end
                .saturating_sub(content_range.start)
                .min(content_range.len())
                .max((lo + 1).min(content_range.len()));
            if lo < hi {
                let col = match diag.severity {
                    DiagnosticSeverity::Error => td.diagnostic_error,
                    DiagnosticSeverity::Warning => td.diagnostic_warning,
                    DiagnosticSeverity::Info => td.diagnostic_info,
                    DiagnosticSeverity::Hint => td.diagnostic_hint,
                };
                line_spans.push(StyledSpan::new(
                    lo..hi,
                    SpanStyle::new().underline().underline_color(col),
                ));
            }
        }

        // Intersect primary selection and any secondary cursors/selections with this line.
        let (primary_caret_local, primary_sel_local, primary_covers_nl) =
            intersect_selection_with_line(primary_sel, &content_range, &full_range);

        let mut secondary_carets_local: Vec<usize> = Vec::new();
        let mut secondary_sels_local: Vec<(usize, usize)> = Vec::new();
        let mut any_covers_nl = primary_covers_nl;

        if selections.is_multi() {
            for (idx, &sel) in selections.ranges().iter().enumerate() {
                if idx == selections.primary_index() {
                    continue;
                }
                let (c, s, nl) = intersect_selection_with_line(sel, &content_range, &full_range);
                if let Some(cb) = c {
                    secondary_carets_local.push(cb);
                }
                if let Some(sr) = s {
                    secondary_sels_local.push(sr);
                }
                any_covers_nl |= nl;
            }
        }

        // Splice IME preedit into the primary caret line only.
        let (display_line, effective_caret_local) =
            if let (Some(caret_byte), Some((preedit_text, preedit_cursor, preedit_style))) =
                (primary_caret_local, preedit_info.as_ref())
            {
                let split = caret_byte.min(line_scratch.len());
                let mut spliced = String::with_capacity(line_scratch.len() + preedit_text.len());
                spliced.push_str(&line_scratch[..split]);
                spliced.push_str(preedit_text);
                spliced.push_str(&line_scratch[split..]);
                let preedit_range = Some((split, split + preedit_text.len()));
                line_spans =
                    map_spans_for_ime(&line_spans, preedit_range, *preedit_cursor, preedit_style);
                let caret_off = preedit_cursor.map_or(preedit_text.len(), |(_, e)| e);
                (spliced, Some(split + caret_off))
            } else {
                (line_scratch.clone(), primary_caret_local)
            };

        // Build TextEditInfo: primary caret/selection always takes the native slot;
        // if no primary selection on this line, a secondary selection can use it too.
        let edit_selection = primary_sel_local
            .map(|(lo, hi)| SelectionInfo {
                anchor: lo,
                active: hi,
                color: td.selection_color,
            })
            .or_else(|| {
                secondary_sels_local.first().map(|&(lo, hi)| SelectionInfo {
                    anchor: lo,
                    active: hi,
                    color: td.secondary_selection_color,
                })
            });

        let edit_caret = if let Some(byte_offset) = effective_caret_local {
            (focused && !read_only).then(|| {
                let alpha = if cursor_visible { 1.0 } else { 0.0 };
                CaretInfo {
                    byte_offset,
                    color: td.caret_color.with_alpha(td.caret_color.alpha() * alpha),
                    width: td.caret_width,
                    corner_radius: td.caret_width / 2.0,
                    height_padding: 1.0,
                }
            })
        } else if let Some(&sec_caret) = secondary_carets_local.first() {
            (focused && !read_only).then(|| {
                let alpha = if cursor_visible { 0.85 } else { 0.0 };
                CaretInfo {
                    byte_offset: sec_caret,
                    color: td.caret_color.with_alpha(td.caret_color.alpha() * alpha),
                    width: td.caret_width,
                    corner_radius: td.caret_width / 2.0,
                    height_padding: 1.0,
                }
            })
        } else {
            None
        };

        let line_key = format!("{key}-line-{line_idx}");
        let mut text_style = Style::new().text_color(td.text_color).pointer_events(false);
        if soft_wrap {
            text_style = text_style.width_percent(100.0).min_width(0.0);
        }

        let mut text_view = View::new()
            .key(line_key.clone())
            .text(&display_line)
            .font_family(&td.monospace_font_family)
            .typography(td.font)
            .line_height(line_h)
            .text_overflow(if soft_wrap {
                TextOverflow::Wrap { max_lines: None }
            } else {
                TextOverflow::Clip
            })
            .text_edit_info(Some(TextEditInfo {
                caret: edit_caret,
                selection: edit_selection,
            }))
            .style(text_style);

        if !line_spans.is_empty() {
            text_view = text_view.text_spans(line_spans);
        }

        // Secondary carets on the SAME line as the primary caret (rare multi-cursor
        // case) render cleanly using TextHitCache coordinates without breaking 0.3.x
        // `TextEditInfo`.
        let mut row_children = vec![text_view];
        let extra_carets_start = if effective_caret_local.is_some() {
            0
        } else {
            1
        };
        if focused
            && !read_only
            && cursor_visible
            && secondary_carets_local.len() > extra_carets_start
        {
            let extra_carets: Vec<(f32, f32)> = crate::with_text_geometry(&line_key, |cache| {
                secondary_carets_local[extra_carets_start..]
                    .iter()
                    .filter_map(|&off| {
                        let (row, x) = cache.caret_position(off)?;
                        let y = cache
                            .row_bounds
                            .get(row)
                            .map_or(row as f32 * line_h, |&(t, _)| t);
                        Some((x, y))
                    })
                    .collect()
            })
            .unwrap_or_default();

            for (i, (cx, cy)) in extra_carets.into_iter().enumerate() {
                row_children.push(
                    View::new()
                        .key(format!("{key}-sec-caret-{line_idx}-{i}"))
                        .a11y_hidden(true)
                        .style(
                            Style::new()
                                .position(Position::Absolute)
                                .left(cx - td.caret_width * 0.5)
                                .top(cy)
                                .width(td.caret_width)
                                .height(line_h)
                                .corner_radius(Radius::Full)
                                .background(td.caret_color.with_alpha(0.85))
                                .pointer_events(false),
                        ),
                );
            }
        }

        // Newline tail selection indicator for empty or full-selected lines.
        if any_covers_nl {
            let tail_x = if display_line.is_empty() {
                0.0
            } else {
                crate::with_text_geometry(&line_key, |cache| {
                    cache
                        .rows
                        .last()
                        .and_then(|r| r.last())
                        .map_or(display_line.len() as f32 * est_char_w, |&(x, _)| x)
                })
                .unwrap_or(display_line.len() as f32 * est_char_w)
            };
            row_children.push(
                View::new()
                    .key(format!("{key}-nl-sel-{line_idx}"))
                    .a11y_hidden(true)
                    .style(
                        Style::new()
                            .position(Position::Absolute)
                            .left(tail_x)
                            .top(0.0)
                            .width(est_char_w)
                            .height(line_h)
                            .background(td.selection_color)
                            .pointer_events(false),
                    ),
            );
        }

        let mut row_style = Style::new()
            .row()
            .align(AlignItems::Start)
            .width_percent(100.0)
            .min_height(row_h)
            .padding_inline(Space::Px(td.content_padding_h))
            .pointer_events(false);
        if !soft_wrap {
            row_style = row_style.height(line_h);
        }
        if highlight_active_line && is_active_line {
            row_style = row_style.background(td.active_line_background);
        }

        code_rows.push(
            View::new()
                .key(format!("{key}-row-{line_idx}"))
                .style(row_style)
                .children(row_children),
        );

        if show_gutter {
            let marker = gutter_markers
                .iter()
                .find(|m| m.line == line_idx)
                .map(|m| m.kind)
                .or_else(|| line_diag_severity.map(GutterMarkerKind::Diagnostic));

            let mut gutter_children = Vec::new();
            if has_markers {
                let marker_view = if let Some(kind) = marker {
                    let (col, is_dot) = match kind {
                        GutterMarkerKind::Breakpoint => (td.diagnostic_error, true),
                        GutterMarkerKind::GitAdded => (td.git_added, false),
                        GutterMarkerKind::GitModified => (td.git_modified, false),
                        GutterMarkerKind::GitDeleted => (td.git_deleted, false),
                        GutterMarkerKind::Diagnostic(DiagnosticSeverity::Error) => {
                            (td.diagnostic_error, true)
                        }
                        GutterMarkerKind::Diagnostic(DiagnosticSeverity::Warning) => {
                            (td.diagnostic_warning, true)
                        }
                        GutterMarkerKind::Diagnostic(DiagnosticSeverity::Info) => {
                            (td.diagnostic_info, true)
                        }
                        GutterMarkerKind::Diagnostic(DiagnosticSeverity::Hint) => {
                            (td.diagnostic_hint, true)
                        }
                        GutterMarkerKind::Custom(col) => (col, false),
                    };
                    if is_dot {
                        View::new().style(
                            Style::new()
                                .width(6.0)
                                .height(6.0)
                                .margin_top((line_h - 6.0) * 0.5)
                                .corner_radius(Radius::Full)
                                .background(col),
                        )
                    } else {
                        View::new().style(
                            Style::new()
                                .width(3.0)
                                .height(line_h - 2.0)
                                .margin_top(1.0)
                                .corner_radius(Radius::Full)
                                .background(col),
                        )
                    }
                } else {
                    View::new().style(Style::new().width(6.0).height(1.0))
                };
                gutter_children.push(
                    View::new()
                        .style(
                            Style::new()
                                .width(marker_strip_w)
                                .align(AlignItems::Center)
                                .justify(JustifyContent::Center),
                        )
                        .child(marker_view),
                );
            }

            if line_numbers {
                gutter_children.push(
                    View::new()
                        .text(format!("{}", line_idx + 1))
                        .font_family(&td.monospace_font_family)
                        .typography(td.font)
                        .font_features(lumina::FontFeatures::new().tabular_figures())
                        .line_height(line_h)
                        .text_align(TextAlign::End)
                        .text_overflow(TextOverflow::Clip)
                        .style(Style::new().flex_grow(1.0).min_width(0.0).text_color(
                            if is_active_line {
                                td.gutter_active_text
                            } else {
                                td.gutter_text
                            },
                        )),
                );
            }

            let mut grow_style = Style::new()
                .row()
                .align(AlignItems::Start)
                .width_percent(100.0)
                .height(row_h)
                .padding_inline(Space::Px(td.gutter_padding_h));
            if highlight_active_line && is_active_line {
                grow_style = grow_style.background(td.active_line_background);
            }
            gutter_rows.push(
                View::new()
                    .key(format!("{key}-gutter-{line_idx}"))
                    .a11y_hidden(true)
                    .style(grow_style)
                    .children(gutter_children),
            );
        }
    }

    // Build placeholder overlay when document is empty and no IME composition active.
    let show_placeholder = snap.is_empty() && preedit_info.is_none() && placeholder.is_some();

    let mut content_column = View::new()
        .key(format!("{key}-content-window"))
        .style(
            Style::new()
                .column()
                .gap(Space::Px(0.0))
                .width_percent(100.0)
                .padding_top(Space::Px(td.content_padding_v))
                .translation(-sub_x, -sub_y)
                .pointer_events(false),
        )
        .children(code_rows);

    if !soft_wrap {
        content_column = content_column.style(
            Style::new()
                .column()
                .gap(Space::Px(0.0))
                .min_width((total_w as f32).max(viewport.width))
                .padding_top(Space::Px(td.content_padding_v))
                .translation(-sub_x, -sub_y)
                .pointer_events(false),
        );
    }

    let mut code_viewport_children = vec![content_column];
    if show_placeholder && let Some(ph) = placeholder {
        code_viewport_children.push(
            View::new()
                .key(format!("{key}-placeholder"))
                .a11y_hidden(true)
                .text(ph)
                .font_family(&td.monospace_font_family)
                .typography(td.font)
                .line_height(line_h)
                .style(
                    Style::new()
                        .position(Position::Absolute)
                        .left(td.content_padding_h)
                        .top(td.content_padding_v)
                        .text_color(td.placeholder_color)
                        .pointer_events(false),
                ),
        );
    }

    // Interactive vertical & horizontal scrollbars (f64 ratio, exact even at 10M lines).
    let has_vbar = max_scroll_y > 0.5;
    let has_hbar = !soft_wrap && max_scroll_x > 0.5;
    let sb = &td.scrollbar;
    let sb_outer = sb.width + sb.padding * 2.0;

    if has_vbar {
        let v_container_h = if has_hbar {
            (viewport_h - sb_outer).max(16.0)
        } else {
            viewport_h
        };
        code_viewport_children.push(build_vertical_scrollbar(
            state,
            key,
            sb,
            bar_state,
            v_container_h,
            viewport_h,
            total_h,
            scroll_y,
            max_scroll_y,
        ));
    }

    if has_hbar {
        let clip_w = viewport.width.max(40.0);
        let h_container_w = if has_vbar {
            (clip_w - sb_outer).max(16.0)
        } else {
            clip_w
        };
        code_viewport_children.push(build_horizontal_scrollbar(
            state,
            key,
            sb,
            bar_state,
            h_container_w,
            content_viewport_w,
            total_w,
            scroll_x,
            max_scroll_x,
        ));
    }

    let code_viewport = View::new()
        .key(code_clip_key)
        .style(
            Style::new()
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(0.0)
                .height_percent(100.0)
                .overflow(Overflow::Hidden)
                .pointer_events(false),
        )
        .children(code_viewport_children);

    let mut inner_row_children = Vec::with_capacity(2);
    if show_gutter {
        inner_row_children.push(
            View::new()
                .key(format!("{key}-gutter-clip"))
                .a11y_hidden(true)
                .style(
                    Style::new()
                        .width(gutter_w)
                        .flex_shrink(0.0)
                        .height_percent(100.0)
                        .overflow(Overflow::Hidden)
                        .background(td.gutter_background)
                        .border_right(1.0, td.gutter_border)
                        .pointer_events(false),
                )
                .child(
                    View::new()
                        .key(format!("{key}-gutter-window"))
                        .style(
                            Style::new()
                                .column()
                                .gap(Space::Px(0.0))
                                .width_percent(100.0)
                                .padding_top(Space::Px(td.content_padding_v))
                                .translation(0.0, -sub_y),
                        )
                        .children(gutter_rows),
                ),
        );
    }
    inner_row_children.push(code_viewport);

    // Bounded AccessKit context window around the active line (never dump a
    // multi-megabyte buffer into a single accessibility node).
    let a11y_window = build_a11y_context_window(&snap, primary_pos.line);

    let border_color = if focused {
        td.focus_border_color
    } else {
        td.border_color
    };
    let outer_style = Style::new()
        .row()
        .gap(Space::Px(0.0))
        .align(AlignItems::Stretch)
        .width_percent(100.0)
        .height_percent(100.0)
        .min_width(0.0)
        .min_height(line_h * 2.0 + td.content_padding_v * 2.0)
        .background(td.background)
        .border(td.border_width, border_color)
        .corner_radius(Radius::Px(td.corner_radius))
        .overflow(Overflow::Hidden)
        .cursor(CursorStyle::Text);

    let viewport_rows = (inner_viewport_h / line_h).floor().max(1.0) as usize;
    let input_opts = EditorInputOptions {
        read_only,
        tab_width,
        insert_spaces,
        viewport_rows,
    };

    let mut root = View::new()
        .key(key.to_string())
        .style(outer_style)
        .role(Role::TextField)
        .label(a11y_label)
        .a11y_value(a11y_window)
        .a11y_multiline(true)
        .focusable(true)
        .ime_content(ImeContentType::new(ImeContentKind::Text).multiline())
        .children(inner_row_children);

    root = crate::widgets::focus::focus_on_itself_with(
        root,
        td.focus_style,
        td.focus_ring_width,
        td.focus_ring_color,
        0.0,
        Some(StyleOverride::new().border_color(td.focus_border_color)),
        false,
    );

    // Scroll handler (both axes, exact f64 logical-pixel deltas).
    // `ScrollEvent` deltas are already normalized to logical pixels by `ViewTree`
    // (including discrete wheel `LineDelta` via `line_delta_multiplier`), matching
    // `Scroller::apply_event`.
    root = root.on_scroll({
        let state = state.clone();
        move |event: &ScrollEvent| {
            let dy = f64::from(-event.scroll_up_amount());
            let dx = if soft_wrap {
                0.0
            } else {
                f64::from(-event.delta_x)
            };
            if state.scroll_by(dx, dy, max_scroll_x, max_scroll_y) {
                EventResult::Consume
            } else {
                EventResult::Propagate
            }
        }
    });

    // Keyboard input (override hook runs first so Vim/Emacs/custom bindings win).
    root = root.on_key_down({
        let state = state.clone();
        let on_edit = on_edit.clone();
        let on_key_override = on_key_override.clone();
        move |event: &KeyEvent| {
            if let Some(ref interceptor) = on_key_override
                && interceptor(event, &state) == EventResult::Consume
            {
                return EventResult::Consume;
            }
            let (res, deltas) = handle_key_event(&state, event, input_opts);
            if !deltas.is_empty()
                && let Some(ref cb) = on_edit
            {
                cb(&deltas);
            }
            res
        }
    });

    // Responder-chain StandardCommand (macOS Edit menu, global Undo/Copy/Paste).
    root = root.on_command({
        let state = state.clone();
        let on_edit = on_edit.clone();
        move |cmd| {
            let (res, deltas) = handle_standard_command(&state, cmd, input_opts);
            if !deltas.is_empty()
                && let Some(ref cb) = on_edit
            {
                cb(&deltas);
            }
            res
        }
    });

    // IME events.
    root = root.on_ime({
        let state = state.clone();
        let on_edit = on_edit.clone();
        move |event: &ImeEvent| {
            let (res, deltas) = handle_ime_event(&state, event, read_only);
            if !deltas.is_empty()
                && let Some(ref cb) = on_edit
            {
                cb(&deltas);
            }
            res
        }
    });

    // Focus tracking.
    root = root
        .on_focus({
            let state = state.clone();
            move || {
                state.set_focused(true);
                EventResult::Propagate
            }
        })
        .on_blur({
            let state = state.clone();
            move || {
                state.set_focused(false);
                EventResult::Propagate
            }
        });

    // Pointer click, multi-click (word/line), Alt+click (add cursor), Shift+click, drag.
    let key_down = key.to_string();
    root = root
        .on_pointer_down({
            let state = state.clone();
            move |event: &PointerEvent| {
                if event.pointer_type == PointerType::Mouse && event.button != 0 {
                    return EventResult::Propagate;
                }
                let Some(byte) = hit_test_document(&state, &key_down, event.x, event.y) else {
                    return EventResult::Consume;
                };

                let now = Instant::now();
                let click_count = {
                    let mut inner = state.inner.borrow_mut();
                    let is_rapid = inner
                        .last_click_time
                        .is_some_and(|t| now.duration_since(t).as_millis() <= MULTI_CLICK_MS);
                    let is_close = inner.last_click_pos.is_some_and(|(px, py)| {
                        (px - event.x).abs() <= MULTI_CLICK_SLOP_PX
                            && (py - event.y).abs() <= MULTI_CLICK_SLOP_PX
                    });
                    let count = if is_rapid && is_close {
                        (inner.click_count % 3) + 1
                    } else {
                        1
                    };
                    inner.last_click_time = Some(now);
                    inner.last_click_pos = Some((event.x, event.y));
                    inner.click_count = count;
                    inner.dragging = true;
                    count
                };

                if event.modifiers.alt && !event.modifiers.shift && click_count == 1 {
                    state.set_primary_cursor_preserve_multi(byte, true, false);
                    state.inner.borrow_mut().drag_mode = PointerDragMode::Char;
                } else if click_count == 2 {
                    let snap = state.snapshot();
                    let (lo, hi) = snap.word_boundaries_at(byte);
                    state.edit(|b| {
                        b.set_selection(lo, hi);
                        Vec::new()
                    });
                    state.inner.borrow_mut().drag_mode = PointerDragMode::Word {
                        anchor_word: (lo, hi),
                    };
                } else if click_count == 3 {
                    let snap = state.snapshot();
                    let line = snap.byte_to_line(byte);
                    let r = snap.line_byte_range(line).unwrap_or(byte..byte);
                    state.edit(|b| {
                        b.set_selection(r.start, r.end);
                        Vec::new()
                    });
                    state.inner.borrow_mut().drag_mode = PointerDragMode::Line {
                        anchor_line: (r.start, r.end),
                    };
                } else {
                    state.set_primary_cursor_preserve_multi(byte, false, event.modifiers.shift);
                    state.inner.borrow_mut().drag_mode = PointerDragMode::Char;
                }
                EventResult::Consume
            }
        })
        .on_pointer_move({
            let state = state.clone();
            let key_move = key.to_string();
            move |event: &PointerEvent| {
                let (dragging, mode) = {
                    let inner = state.inner.borrow();
                    (inner.dragging, inner.drag_mode)
                };
                if !dragging {
                    return EventResult::Propagate;
                }
                if let Some(byte) = hit_test_document(&state, &key_move, event.x, event.y) {
                    state.update_drag_active(byte, mode);
                }
                EventResult::Consume
            }
        })
        .on_pointer_up({
            let state = state.clone();
            move |_| {
                let mut inner = state.inner.borrow_mut();
                inner.dragging = false;
                inner.drag_mode = PointerDragMode::None;
                EventResult::Propagate
            }
        });

    root
}

fn build_a11y_context_window(snap: &lumina::text::RopeSnapshot, active_line: usize) -> String {
    let start_line = active_line.saturating_sub(A11Y_CONTEXT_LINES);
    let end_line = (active_line + A11Y_CONTEXT_LINES + 1).min(snap.line_count());
    let start_byte = snap.line_to_byte(start_line);
    let end_byte = if end_line < snap.line_count() {
        snap.line_to_byte(end_line)
    } else {
        snap.len_bytes()
    };
    let capped_end = snap.floor_char_boundary(end_byte.min(start_byte + A11Y_VALUE_BYTE_CAP));
    snap.slice_to_string(start_byte..capped_end)
}

#[allow(clippy::too_many_arguments)]
fn build_vertical_scrollbar(
    state: &CodeEditorState,
    key: &str,
    sb: &ScrollbarConfig,
    bar_state: ScrollbarInteraction,
    container_h: f32,
    viewport_h: f32,
    total_h: f64,
    scroll_y: f64,
    max_scroll_y: f64,
) -> View {
    let padding = sb.padding;
    let track_h = (container_h - padding * 2.0).max(16.0);
    let ratio_vis = (f64::from(viewport_h) / total_h.max(1.0)).clamp(0.02, 1.0);
    let min_thumb = sb.min_thumb_height.min(track_h);
    let thumb_h = ((ratio_vis * f64::from(track_h)) as f32).clamp(min_thumb, track_h);
    let travel = (track_h - thumb_h).max(0.0);
    let frac = (scroll_y / max_scroll_y).clamp(0.0, 1.0);
    let thumb_top = padding + (frac * f64::from(travel)) as f32;
    let hit_w = (sb.width + padding * 2.0).max(12.0);
    let active_thumb = bar_state.v_hovered || bar_state.v_dragging;

    let track_base = Style::new()
        .position(Position::Absolute)
        .inset_inline_end(padding)
        .top(padding)
        .width(sb.width)
        .height(track_h)
        .corner_radius(Radius::Px(sb.radius))
        .pointer_events_none();
    let track_visual = View::new()
        .key(format!("{key}-vbar-track"))
        .a11y_hidden(true)
        .style(match &sb.track_gloss {
            Some(gloss) => gloss.apply_horizontal(track_base),
            None => track_base.background(sb.track_color),
        });

    let thumb_base = Style::new()
        .position(Position::Absolute)
        .inset_inline_end(padding)
        .top(thumb_top)
        .width(sb.width)
        .height(thumb_h)
        .corner_radius(Radius::Px(sb.radius))
        .pointer_events_none();
    let thumb_gloss = if active_thumb {
        sb.thumb_hover_gloss.as_ref()
    } else {
        sb.thumb_gloss.as_ref()
    };
    let thumb_color = if active_thumb {
        sb.thumb_hover_color
    } else {
        sb.thumb_color
    };
    let thumb_visual = View::new()
        .key(format!("{key}-vbar-thumb"))
        .a11y_hidden(true)
        .style(match thumb_gloss {
            Some(gloss) => gloss.apply_horizontal(thumb_base),
            None => thumb_base.background(thumb_color),
        });

    let cursor = if bar_state.v_dragging {
        CursorStyle::Grabbing
    } else if bar_state.v_hovered {
        CursorStyle::Grab
    } else {
        CursorStyle::Pointer
    };

    let thumb_contains_y = move |state: &CodeEditorState, local_y: f32| -> bool {
        let cur_y = state.scroll_offset_y_untracked();
        let cur_frac = (cur_y / max_scroll_y).clamp(0.0, 1.0);
        let cur_top = padding + (cur_frac * f64::from(travel)) as f32;
        local_y >= cur_top && local_y <= cur_top + thumb_h
    };

    View::new()
        .key(format!("{key}-vbar"))
        .role(Role::ScrollBar)
        .label("Vertical scrollbar")
        .a11y_number(scroll_y, 0.0..=max_scroll_y)
        .style(
            Style::new()
                .position(Position::Absolute)
                .inset_inline_end(0.0)
                .top(0.0)
                .width(hit_w)
                .height(container_h)
                .z_index(10.0)
                .cursor(cursor)
                .pointer_events(true),
        )
        .children([track_visual, thumb_visual])
        .on_pointer_down({
            let state = state.clone();
            move |event: &PointerEvent| {
                if event.pointer_type == PointerType::Mouse && event.button != 0 {
                    return EventResult::Propagate;
                }
                if thumb_contains_y(&state, event.local_y) {
                    let start_y = state.scroll_offset_y_untracked();
                    state.start_vbar_drag(event.local_y, start_y);
                    EventResult::ConsumeAndCapture
                } else {
                    let desired_top = (event.local_y - padding - thumb_h * 0.5).clamp(0.0, travel);
                    let new_frac = if travel > 0.0 {
                        f64::from(desired_top) / f64::from(travel)
                    } else {
                        0.0
                    };
                    state.scroll_to_y_clamped(new_frac * max_scroll_y, max_scroll_y);
                    state.set_vbar_hovered(true);
                    EventResult::Consume
                }
            }
        })
        .on_pointer_move({
            let state = state.clone();
            move |event: &PointerEvent| {
                if state.update_vbar_drag(event.local_y, travel, max_scroll_y) {
                    return EventResult::Consume;
                }
                state.set_vbar_hovered(thumb_contains_y(&state, event.local_y));
                EventResult::Propagate
            }
        })
        .on_pointer_up({
            let state = state.clone();
            move |event: &PointerEvent| {
                let inside = event.local_x >= 0.0
                    && event.local_x <= hit_w
                    && event.local_y >= 0.0
                    && event.local_y <= container_h;
                let still_on_thumb = inside && thumb_contains_y(&state, event.local_y);
                if state.end_vbar_drag(still_on_thumb) {
                    EventResult::Release
                } else {
                    EventResult::Propagate
                }
            }
        })
        .on_mouse_enter({
            let state = state.clone();
            move |event: &PointerEvent| {
                state.set_vbar_hovered(thumb_contains_y(&state, event.local_y));
                EventResult::Propagate
            }
        })
        .on_mouse_leave({
            let state = state.clone();
            move |_| {
                if !state
                    .inner
                    .borrow()
                    .bar_interaction
                    .get_untracked()
                    .v_dragging
                {
                    state.set_vbar_hovered(false);
                }
                EventResult::Propagate
            }
        })
}

#[allow(clippy::too_many_arguments)]
fn build_horizontal_scrollbar(
    state: &CodeEditorState,
    key: &str,
    sb: &ScrollbarConfig,
    bar_state: ScrollbarInteraction,
    container_w: f32,
    content_viewport_w: f32,
    total_w: f64,
    scroll_x: f64,
    max_scroll_x: f64,
) -> View {
    let padding = sb.padding;
    let track_w = (container_w - padding * 2.0).max(16.0);
    let ratio_vis = (f64::from(content_viewport_w) / total_w.max(1.0)).clamp(0.05, 1.0);
    let min_thumb = sb.min_thumb_height.min(track_w);
    let thumb_w = ((ratio_vis * f64::from(track_w)) as f32).clamp(min_thumb, track_w);
    let travel = (track_w - thumb_w).max(0.0);
    let frac = (scroll_x / max_scroll_x).clamp(0.0, 1.0);
    let thumb_left = padding + (frac * f64::from(travel)) as f32;
    let hit_h = (sb.width + padding * 2.0).max(12.0);
    let active_thumb = bar_state.h_hovered || bar_state.h_dragging;

    let track_base = Style::new()
        .position(Position::Absolute)
        .left(padding)
        .bottom(padding)
        .width(track_w)
        .height(sb.width)
        .corner_radius(Radius::Px(sb.radius))
        .pointer_events_none();
    let track_visual = View::new()
        .key(format!("{key}-hbar-track"))
        .a11y_hidden(true)
        .style(match &sb.track_gloss {
            Some(gloss) => gloss.apply(track_base),
            None => track_base.background(sb.track_color),
        });

    let thumb_base = Style::new()
        .position(Position::Absolute)
        .left(thumb_left)
        .bottom(padding)
        .width(thumb_w)
        .height(sb.width)
        .corner_radius(Radius::Px(sb.radius))
        .pointer_events_none();
    let thumb_gloss = if active_thumb {
        sb.thumb_hover_gloss.as_ref()
    } else {
        sb.thumb_gloss.as_ref()
    };
    let thumb_color = if active_thumb {
        sb.thumb_hover_color
    } else {
        sb.thumb_color
    };
    let thumb_visual = View::new()
        .key(format!("{key}-hbar-thumb"))
        .a11y_hidden(true)
        .style(match thumb_gloss {
            Some(gloss) => gloss.apply(thumb_base),
            None => thumb_base.background(thumb_color),
        });

    let cursor = if bar_state.h_dragging {
        CursorStyle::Grabbing
    } else if bar_state.h_hovered {
        CursorStyle::Grab
    } else {
        CursorStyle::Pointer
    };

    let thumb_contains_x = move |state: &CodeEditorState, local_x: f32| -> bool {
        let cur_x = state.scroll_offset_x_untracked();
        let cur_frac = (cur_x / max_scroll_x).clamp(0.0, 1.0);
        let cur_left = padding + (cur_frac * f64::from(travel)) as f32;
        local_x >= cur_left && local_x <= cur_left + thumb_w
    };

    View::new()
        .key(format!("{key}-hbar"))
        .role(Role::ScrollBar)
        .label("Horizontal scrollbar")
        .a11y_number(scroll_x, 0.0..=max_scroll_x)
        .style(
            Style::new()
                .position(Position::Absolute)
                .left(0.0)
                .bottom(0.0)
                .width(container_w)
                .height(hit_h)
                .z_index(10.0)
                .cursor(cursor)
                .pointer_events(true),
        )
        .children([track_visual, thumb_visual])
        .on_pointer_down({
            let state = state.clone();
            move |event: &PointerEvent| {
                if event.pointer_type == PointerType::Mouse && event.button != 0 {
                    return EventResult::Propagate;
                }
                if thumb_contains_x(&state, event.local_x) {
                    let start_x = state.scroll_offset_x_untracked();
                    state.start_hbar_drag(event.local_x, start_x);
                    EventResult::ConsumeAndCapture
                } else {
                    let desired_left = (event.local_x - padding - thumb_w * 0.5).clamp(0.0, travel);
                    let new_frac = if travel > 0.0 {
                        f64::from(desired_left) / f64::from(travel)
                    } else {
                        0.0
                    };
                    state.scroll_to_x_clamped(new_frac * max_scroll_x, max_scroll_x);
                    state.set_hbar_hovered(true);
                    EventResult::Consume
                }
            }
        })
        .on_pointer_move({
            let state = state.clone();
            move |event: &PointerEvent| {
                if state.update_hbar_drag(event.local_x, travel, max_scroll_x) {
                    return EventResult::Consume;
                }
                state.set_hbar_hovered(thumb_contains_x(&state, event.local_x));
                EventResult::Propagate
            }
        })
        .on_pointer_up({
            let state = state.clone();
            move |event: &PointerEvent| {
                let inside = event.local_x >= 0.0
                    && event.local_x <= container_w
                    && event.local_y >= 0.0
                    && event.local_y <= hit_h;
                let still_on_thumb = inside && thumb_contains_x(&state, event.local_x);
                if state.end_hbar_drag(still_on_thumb) {
                    EventResult::Release
                } else {
                    EventResult::Propagate
                }
            }
        })
        .on_mouse_enter({
            let state = state.clone();
            move |event: &PointerEvent| {
                state.set_hbar_hovered(thumb_contains_x(&state, event.local_x));
                EventResult::Propagate
            }
        })
        .on_mouse_leave({
            let state = state.clone();
            move |_| {
                if !state
                    .inner
                    .borrow()
                    .bar_interaction
                    .get_untracked()
                    .h_dragging
                {
                    state.set_hbar_hovered(false);
                }
                EventResult::Propagate
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{Key, Modifiers};

    #[test]
    fn builds_virtualized_tree_for_one_million_lines() {
        let mut src = String::new();
        for i in 0..10_000 {
            src.push_str(&format!("let line_{i} = {i};\n"));
        }
        let state = CodeEditorState::new(&src);
        let view = code_editor(&state).key("bench-ed").build();
        assert!(view.child_views().len() <= 2);
        let mounted = state.inner.borrow().mounted_lines.len();
        assert!(
            mounted < 64,
            "expected only visible + overscan lines mounted, got {mounted}"
        );
    }

    #[test]
    fn key_override_intercepts_before_builtin_edit() {
        let state = CodeEditorState::new("hello");
        let opts = EditorInputOptions {
            read_only: false,
            tab_width: 4,
            insert_spaces: true,
            viewport_rows: 20,
        };
        let ev = KeyEvent::Char {
            ch: 'x',
            modifiers: Modifiers::default(),
        };
        let (res, deltas) = handle_key_event(&state, &ev, opts);
        assert_eq!(res, EventResult::Consume);
        assert_eq!(deltas.len(), 1);
        assert_eq!(state.snapshot().to_string(), "xhello");
    }

    #[test]
    fn bracket_matching_finds_nested_pairs() {
        let state = CodeEditorState::new("fn f(a: (i32, i32)) {}");
        let snap = state.snapshot();
        assert_eq!(find_matching_bracket(&snap, 5), Some((4, 18)));
        assert_eq!(find_matching_bracket(&snap, 19), Some((4, 18)));
        assert_eq!(find_matching_bracket(&snap, 9), Some((8, 17)));
    }

    #[test]
    fn highlighter_caches_and_invalidates_on_edit() {
        let state = CodeEditorState::new("let a = 1;\nlet b = 2;");
        let calls = Rc::new(std::cell::Cell::new(0usize));
        let calls_ref = calls.clone();
        state.set_highlighter(fn_highlighter(move |_line, text, palette, out| {
            calls_ref.set(calls_ref.get() + 1);
            if text.starts_with("let") {
                out.push(StyledSpan::color(0..3, palette.keyword));
            }
        }));
        let _ = code_editor(&state).key("hl-ed").build();
        let first_calls = calls.get();
        assert!(first_calls >= 2);
        // Second build with no edit hits cache.
        let _ = code_editor(&state).key("hl-ed").build();
        assert_eq!(calls.get(), first_calls);
        // Editing invalidates affected line.
        state.edit(|b| b.insert("// "));
        let _ = code_editor(&state).key("hl-ed").build();
        assert!(calls.get() > first_calls);
    }

    #[test]
    fn read_only_blocks_mutation_but_allows_navigation() {
        let state = CodeEditorState::new("hello world");
        let opts = EditorInputOptions {
            read_only: true,
            tab_width: 4,
            insert_spaces: true,
            viewport_rows: 10,
        };
        let (_, deltas) = handle_key_event(
            &state,
            &KeyEvent::Char {
                ch: '!',
                modifiers: Modifiers::default(),
            },
            opts,
        );
        assert!(deltas.is_empty());
        assert_eq!(state.snapshot().to_string(), "hello world");

        let (res, _) = handle_key_event(
            &state,
            &KeyEvent::Down {
                key: Key::Right,
                modifiers: Modifiers::default(),
            },
            opts,
        );
        assert_eq!(res, EventResult::Consume);
        assert_eq!(state.cursor_position().col_utf8, 1);
    }

    #[test]
    fn markers_only_gutter_collapses_line_number_width() {
        let mut src = String::new();
        for i in 0..10_000 {
            use std::fmt::Write;
            let _ = writeln!(src, "line {i}");
        }
        let state = CodeEditorState::new(&src);
        state.set_gutter_markers(vec![GutterMarker::new(0, GutterMarkerKind::Breakpoint)]);

        let mut with_nums = lumina::ViewTree::new(
            code_editor(&state)
                .key("ed-nums")
                .line_numbers(true)
                .height(200.0)
                .build(),
        )
        .expect("tree with numbers");
        with_nums.compute_layout(600.0, 200.0).expect("layout");
        let (_, nums_gutter) = with_nums
            .view_by_key("ed-nums-gutter-clip")
            .expect("gutter with numbers");

        let mut markers_only = lumina::ViewTree::new(
            code_editor(&state)
                .key("ed-markers")
                .line_numbers(false)
                .height(200.0)
                .build(),
        )
        .expect("tree markers only");
        markers_only.compute_layout(600.0, 200.0).expect("layout");
        let (_, compact_gutter) = markers_only
            .view_by_key("ed-markers-gutter-clip")
            .expect("markers-only gutter");

        assert!(
            compact_gutter.width > 0.0 && compact_gutter.width + 20.0 < nums_gutter.width,
            "markers-only gutter ({}) should be compact compared to numbered gutter ({})",
            compact_gutter.width,
            nums_gutter.width
        );
    }

    #[test]
    fn wheel_scroll_uses_normalized_logical_pixels_without_double_scaling() {
        let mut src = String::new();
        for i in 0..400 {
            use std::fmt::Write;
            let _ = writeln!(
                src,
                "let line_{i:04} = \"a_long_unwrapped_code_line_to_enable_horizontal_scrolling_{i}\";"
            );
        }
        let state = CodeEditorState::new(&src);
        let mut tree =
            lumina::ViewTree::new(code_editor(&state).key("wheel-ed").height(200.0).build())
                .expect("tree");
        tree.compute_layout(320.0, 200.0).expect("layout");
        let mut ctx = lumina::InteractionContext::new();
        let (_, bounds) = tree.view_by_key("wheel-ed").expect("editor");
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;

        // Scroll up at top edge propagates without moving.
        assert!(
            !tree.handle_scroll_event(&mut ctx, ScrollEvent::new(cx, cy, 0.0, 48.0)),
            "scrolling up at top edge must propagate"
        );
        assert_eq!(state.scroll_offset_y(), 0.0);

        // Discrete mouse wheel tick (`precise == false`, already scaled by
        // `ViewTree::line_delta_multiplier` = 48px on Linux) must move by 48px,
        // NOT `48 * line_h * 3` (~2700px / ~144 lines).
        let wheel_down = ScrollEvent::new(cx, cy, 0.0, -48.0);
        assert!(!wheel_down.precise);
        assert!(
            tree.handle_scroll_event(&mut ctx, wheel_down),
            "discrete wheel down must be consumed"
        );
        assert!(
            (state.scroll_offset_y() - 48.0).abs() < 0.5,
            "discrete wheel (-48px) should scroll 48px, got {}",
            state.scroll_offset_y()
        );

        // Continuous trackpad delta (`precise == true`) moves by exact logical pixels.
        let trackpad_down = ScrollEvent::new(cx, cy, 0.0, -18.5).with_precise(true);
        assert!(tree.handle_scroll_event(&mut ctx, trackpad_down));
        assert!(
            (state.scroll_offset_y() - 66.5).abs() < 0.5,
            "expected 66.5px after trackpad delta, got {}",
            state.scroll_offset_y()
        );

        // Discrete horizontal wheel tick (`precise == false`, -48px) scrolls 48px right.
        let wheel_right = ScrollEvent::new(cx, cy, -48.0, 0.0);
        assert!(!wheel_right.precise);
        assert!(tree.handle_scroll_event(&mut ctx, wheel_right));
        assert!(
            (state.scroll_offset_x() - 48.0).abs() < 0.5,
            "discrete horizontal wheel (-48px) should scroll 48px, got {}",
            state.scroll_offset_x()
        );
    }

    #[test]
    fn vertical_and_horizontal_scrollbars_respond_to_hover_click_and_drag() {
        let mut src = String::new();
        for i in 0..300 {
            use std::fmt::Write;
            let _ = writeln!(
                src,
                "let row_{i:03} = \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\";"
            );
        }
        let state = CodeEditorState::new(&src);
        let build = || code_editor(&state).key("sb-ed").height(220.0).build();

        let mut tree = lumina::ViewTree::new(build()).expect("tree");
        tree.compute_layout(300.0, 220.0).expect("layout");
        // Seed measured code-clip width so horizontal overflow uses real layout width.
        let (_, clip_bounds) = tree.view_by_key("sb-ed-code-clip").expect("code-clip");
        let vp_sig = state.inner.borrow().viewport_size.clone();
        vp_sig.set(crate::layout::Viewport {
            width: clip_bounds.width,
            height: clip_bounds.height,
        });
        tree.set_root(build()).expect("rebuild");
        tree.compute_layout(300.0, 220.0).expect("layout");

        let mut ctx = lumina::InteractionContext::new();
        let (vbar_id, vbar_bounds) = tree.view_by_key("sb-ed-vbar").expect("vbar");
        let vbar_view = tree.view_at(vbar_id).expect("vbar view");
        assert!(
            vbar_view.get_style().pointer_events,
            "vbar must accept pointer events"
        );
        assert_eq!(vbar_view.get_style().cursor, CursorStyle::Pointer);

        let (_, vthumb_bounds) = tree.view_by_key("sb-ed-vbar-thumb").expect("vbar thumb");
        let thumb_cx = vbar_bounds.x + vbar_bounds.width * 0.5;
        let thumb_cy = vthumb_bounds.y + vthumb_bounds.height * 0.5;

        // Hovering the vertical thumb sets hover state and switches cursor to Grab.
        let hover_ev = PointerEvent::new(thumb_cx, thumb_cy);
        tree.handle_pointer_event(&mut ctx, hover_ev, lumina::PointerEventKind::Move);
        assert!(
            state
                .inner
                .borrow()
                .bar_interaction
                .get_untracked()
                .v_hovered,
            "hovering vbar thumb must mark v_hovered"
        );

        tree.set_root(build()).expect("rebuild after hover");
        tree.compute_layout(300.0, 220.0).expect("layout");
        let (vbar_hovered_id, _) = tree.view_by_key("sb-ed-vbar").expect("vbar");
        let vbar_hovered_view = tree.view_at(vbar_hovered_id).expect("vbar view");
        assert_eq!(vbar_hovered_view.get_style().cursor, CursorStyle::Grab);

        // Pressing on the thumb captures pointer and leaves editor caret untouched.
        let initial_cursor = state.cursor_position();
        let down_ev = PointerEvent::new(thumb_cx, thumb_cy).with_button(0);
        assert!(tree.handle_pointer_event(&mut ctx, down_ev, lumina::PointerEventKind::Down));
        assert!(
            tree.captured().is_some(),
            "thumb press must capture pointer"
        );
        assert!(
            state
                .inner
                .borrow()
                .bar_interaction
                .get_untracked()
                .v_dragging
        );
        assert_eq!(state.cursor_position(), initial_cursor);

        // Rebuild mid-drag (as reactive scroll_revision triggers) and drag downward
        // even with the pointer pulled horizontally outside the scrollbar.
        tree.set_root(build()).expect("rebuild during drag");
        tree.compute_layout(300.0, 220.0).expect("layout");
        let (vbar_drag_id, _) = tree.view_by_key("sb-ed-vbar").expect("vbar");
        let vbar_drag_view = tree.view_at(vbar_drag_id).expect("vbar view");
        assert_eq!(vbar_drag_view.get_style().cursor, CursorStyle::Grabbing);

        let drag_ev = PointerEvent::new(thumb_cx - 80.0, thumb_cy + 70.0).with_button(0);
        assert!(tree.handle_pointer_event(&mut ctx, drag_ev, lumina::PointerEventKind::Move));
        let scrolled_y = state.scroll_offset_y();
        assert!(
            scrolled_y > 500.0,
            "dragging vbar thumb down 70px should scroll far down, got {scrolled_y}"
        );
        assert_eq!(state.cursor_position(), initial_cursor);

        // Release ends drag and releases capture.
        let up_ev = PointerEvent::new(thumb_cx - 80.0, thumb_cy + 70.0).with_button(0);
        tree.handle_pointer_event(&mut ctx, up_ev, lumina::PointerEventKind::Up);
        assert!(tree.captured().is_none(), "pointer up must release capture");
        assert!(
            !state
                .inner
                .borrow()
                .bar_interaction
                .get_untracked()
                .v_dragging
        );

        // Clicking near the bottom of the vertical track jumps further down.
        tree.set_root(build()).expect("rebuild after drag");
        tree.compute_layout(300.0, 220.0).expect("layout");
        let (_, vbar_b) = tree.view_by_key("sb-ed-vbar").expect("vbar");
        let track_click = PointerEvent::new(
            vbar_b.x + vbar_b.width * 0.5,
            vbar_b.y + vbar_b.height - 6.0,
        )
        .with_button(0);
        assert!(tree.handle_pointer_event(&mut ctx, track_click, lumina::PointerEventKind::Down));
        assert!(
            state.scroll_offset_y() > scrolled_y,
            "clicking near bottom of track should advance scroll_y past {scrolled_y}, got {}",
            state.scroll_offset_y()
        );

        // Horizontal scrollbar: clicking right half of track advances scroll_x.
        let (hbar_id, hbar_b) = tree.view_by_key("sb-ed-hbar").expect("hbar");
        let hbar_view = tree.view_at(hbar_id).expect("hbar view");
        assert!(
            hbar_view.get_style().pointer_events,
            "hbar must accept pointer events"
        );
        let h_track_click = PointerEvent::new(
            hbar_b.x + hbar_b.width - 10.0,
            hbar_b.y + hbar_b.height * 0.5,
        )
        .with_button(0);
        assert!(tree.handle_pointer_event(&mut ctx, h_track_click, lumina::PointerEventKind::Down));
        assert!(
            state.scroll_offset_x() > 50.0,
            "clicking right end of hbar track should scroll right, got {}",
            state.scroll_offset_x()
        );
    }
}
