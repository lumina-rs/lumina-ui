# Editor-Scale Text Buffer & Code Editor Foundation Plan

**Status: IMPLEMENTED (2026-12-23).** Landed as strictly `0.3.x` SemVer-additive across `lumina`, `lumina-ui`, and `lumina-builder`, with alignment points preserved for `0.4.0` (`parley` shaping and `#[non_exhaustive]` `TextEditInfo`).

---

## 1. Problem & First-Principles Ceilings

Lumina's current text editing stack is designed for form inputs and short notes, not IDE-scale documents:

- **`EditableText`** (`lumina/src/text/clipboard.rs:149`) stores a flat `String` — every mid-file insert or delete is $O(n)$ memory movement.
- **`TextField`** (`lumina/src/text/field.rs:125`) caches a full-document `display_cache: Option<String>` and runs `UndoManager` over full-string byte offsets.
- **`TextFieldState`** (`lumina-ui/src/widgets/text_input.rs:85`) mirrors the entire text into `Signal<String>`, cloning the full string on edits and builds.
- **`text_area()`** (`lumina-ui/src/widgets/text_area.rs:404`) submits the entire document as one `View::text(&display_text)`, shaping and laying out every line regardless of viewport height.
- Real downstream apps already hit this wall: `lumina-builder/src/export_dialog.rs:48` had to hand-roll a read-only code preview by splitting generated Rust source into `Rc<[ListItem<String>]>` over `virtual_list` — duplicating every line as a `String`, with no cross-line selection, no syntax highlighting, and no editing.

### Hardware & Algorithmic Ceilings

An IDE-grade buffer + editor on Lumina's GPU compositor should track the physical floor, not the form-field baseline:

| Operation | Flat `String` + `TextArea` | Target Ceiling (10 MB / 250k lines, 100 MB / 2M lines) |
|---|---|---|
| Single-char insert / delete | $O(n)$ shift + full `String` clone + full reshape | $O(\log n)$ (~1–5 µs), 0 full-doc copies, 1 line reshaped |
| Immutable snapshot for background thread (Tree-sitter / LSP / search / save) | $O(n)$ full clone blocking UI thread | **$O(1)$** `Arc` root clone (~20 ns), lock-free |
| Byte ↔ `(line, col_utf8, col_utf16)` lookup | $O(n)$ linear scan | **$O(\log n)$** via tree summaries |
| Longest-line width (horizontal scroll extent) | $O(n)$ full-file scan | **$O(1)$** root summary read |
| Frame layout & shaping on scroll | $O(\text{all lines})$ | **$O(\text{visible lines})$** (~40–80 lines); **0 rebuilds** between overscan block crossings |
| Frame CPU p50 while typing / scrolling | > 16 ms above ~5k lines | **< 1.0 ms** CPU p50, localized single-line damage on typing |
| Max document line count (scroll precision) | Degrades past ~100k–400k lines in `f32` spacers | **10M+ lines** with exact sub-pixel `f64` viewport-relative scrolling |

---

## 2. Outside-In User-Workflow Design Gate

1. **Every consumer tier:**
   - **Plain `lumina` (`lumina-engine`) apps / custom shells / headless tools:** Pure-Rust `TextRope`, `RopeSnapshot`, `EditDelta`, `SelectionSet`, and `DocumentBuffer` live in `lumina::text` (zero new crate dependencies, `unsafe_code = "forbid"`, works on desktop, WASM, mobile, and `--no-default-features` / headless builds).
   - **`lumina-ui` apps:** `CodeEditorState` + `code_editor(&state)` widget + `CodeEditorTheme` + `SyntaxHighlighter` / `Diagnostic` / `GutterMarker` hooks.
   - **`lumina-builder`:** Dogfoods `code_editor(&state).read_only(true)` in `export_dialog.rs` (replacing the `Rc<[ListItem<String>]>` workaround) with Rust/TOML highlighting and real cross-line copy.
   - **WASM & Mobile:** Zero `unsafe`, `web_time::Instant` everywhere, `ImeContentType` multiline metadata, clipboard feature-gated (`clipboard`), touch-selection handles on the active viewport.
   - **Headless CI & MCP:** Full `TestHarness` support (pointer, drag, key, IME, `StandardCommand`, AccessKit tree), `alloc_budgets` regression guard, and MCP `batch(capture_frames: true)` profiling on a 100k-line demo scene.
2. **Coexistence with a real app's existing stack:**
   - **Keybindings / Modal editing (Vim, Emacs, custom `ActionRegistry`):** `code_editor` exposes `.on_key_override(...)` / `.event_filter(...)` that runs *before* built-in edit actions so apps intercept chords, modes, or autocomplete navigation cleanly without fighting the widget.
   - **Syntax engines & LSPs:** Never bundle C `tree-sitter` or a hardcoded highlighter. Instead expose a thin `SyntaxHighlighter` trait + `EditDelta` stream + O(1) `RopeSnapshot` so apps plug in `tree-sitter`, `syntect`, regex lexers, or background LSP semantic tokens with zero core dependency bloat.
   - **Command routing / Native menus:** Handles `View::on_command` (`StandardCommand::{Undo, Redo, Cut, Copy, Paste, SelectAll}`) automatically, so macOS native Edit menus and app-level shortcuts route cleanly when focused.
   - **Persistence & CRDTs:** `DocumentBuffer` owns no file handles and enforces no I/O; apps stream chunks out via `snapshot().chunks()` or feed remote ops through `apply_edits(&[TextEdit])`.
3. **Zero-config aesthetic default + domain extensibility:**
   - The 1-line lazy call:
     ```rust
     let editor_state = CodeEditorState::new(source);
     code_editor(&editor_state).build()
     ```
     produces a considered editor out of the box across every built-in theme (light, dark, high-contrast, Aqua, Vista, Breeze, Obsidian, Frosted): monospace font from `theme.monospace_font_family()`, `TextTier::Body` line metrics, themed surface/border/focus ring, subtle gutter background and right-aligned tabular line numbers, active-line highlight, themed selection and blinking caret, and smooth dual-axis scrollbars — zero hex literals or magic numbers.
   - Domain extensibility layers cleanly on top: `.highlighter(...)`, `.diagnostics(...)`, `.decorations(...)`, `.gutter_markers(...)`, `.soft_wrap(true)`, `.read_only(true)`, `.tab_width(4)`, `.insert_spaces(true)`.
4. **Operational loops beyond the happy-path demo:**
   - Deterministic `proptest` fuzzing of `TextRope` + `DocumentBuffer` + `SelectionSet` against a flat `String` oracle across arbitrary UTF-8, emojis, CRLF/LF mixes, multi-cursor edits, and undo/redo sequences.
   - Criterion benchmarks (load, mid-file insert, UTF-16 lookup, line iteration) at 100 KB, 10 MB, and 100 MB.
   - `alloc_budgets` CI gate asserting bounded allocations per keystroke and per scroll frame on a 100k-line document.
   - MCP release+profiler smoke check verifying < 1 ms CPU p50 and single-line damage on typing.
5. **First-person live feel:**
   - Before declaring complete, exercise `examples/code_editor_demo.rs` live via MCP and interactively: smooth trackpad + discrete wheel scrolling on both axes, horizontally-pinned gutter while scrolling wide lines, live window resize with soft-wrap enabled, drag-selecting past viewport top/bottom edges, CJK IME composition at arbitrary scrolled lines, multi-cursor editing, and light/dark + narrow-viewport layouts.

---

## 3. Architectural Decisions & Tradeoffs

### 3.1 Buffer Data Structure: Persistent Chunked B-Tree Rope vs. Piece Table vs. `ropey`

| Criterion | Flat `String` (current) | Tree-Indexed Piece Table (VS Code style) | Persistent Chunked B-Tree Rope (`Arc<Node>`, Zed/Xi style) | External `ropey` crate |
|---|---|---|---|---|
| Mid-file edit | $O(n)$ | $O(\log p)$ | **$O(\log n)$** | $O(\log n)$ |
| O(1) thread-safe snapshot | No ($O(n)$ clone) | Needs `Arc` CoW append buffer | **Native ($O(1)$ `Arc` root clone)** | Native (`Rope::clone`) |
| Long-session fragmentation | None | Append buffer grows forever without compaction/GC | **Self-rebalancing** (`MIN=256 B`, `MAX=1024 B` leaves) | Self-rebalancing |
| UTF-16 + UTF-8 + Line index | $O(n)$ | Custom summary | **Built into `TextSummary` monoid** | Built-in |
| **O(1) longest-line tracking** (horizontal scroll) | $O(n)$ scan | Custom summary | **Built into `TextSummary` monoid** | **Not tracked** (requires external index!) |
| Zero `unsafe` | Yes | Yes | **Yes (`unsafe_code = "forbid"`)** | No (`ropey` uses internal `unsafe` SIMD/chunk code) |
| Estimated complexity | 0 LOC | ~950 LOC + compaction pass | **~750 LOC** (rope + cursor + iterators) | +1 dep + separate longest-line & edit-delta layer |

**Recommendation: Custom Persistent Chunked B-Tree Rope (`lumina::text::rope`).**

Why it wins decisively over both Piece Table and `ropey`:
1. **O(1) `longest_line_bytes` in `TextSummary`:** Horizontal scroll extent stays exact after every edit in $O(1)$ without maintaining a second sidecar data structure or scanning the file.
2. **O(1) lock-free `RopeSnapshot`:** Background threads (Tree-sitter parsing, async regex search, LSP sync, autosave) clone an `Arc<Node>` root and iterate `&str` chunks while the UI thread edits at 120/240 Hz.
3. **Bounded memory without GC pauses:** Leaf chunks stay in `[256, 1024]` UTF-8 bytes (split on char boundaries, never inside a `\r\n` pair so CRLF stays atomic across chunk boundaries). Bulk load (`TextRope::from_str`) builds the tree bottom-up in $O(n)$ (~35–50 ms for 50 MB) with zero rebalancing churn.
4. **Zero external deps, zero `unsafe`, full LSP/Tree-sitter fidelity:** `TextSummary` tracks `bytes`, `chars`, `utf16`, `lines`, `first_line_bytes`, `last_line_bytes`, and `longest_line_bytes` in one 64-byte `Copy` struct.

#### Core Rope Pseudocode

```rust
const MIN_CHUNK_BYTES: usize = 256;
const MAX_CHUNK_BYTES: usize = 1024;
const TREE_ORDER: usize = 16; // max children per internal node (min = 8)

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextSummary {
    pub bytes: usize,
    pub chars: usize,
    pub utf16: usize,
    pub lines: usize,             // count of '\n'
    pub first_line_bytes: usize,  // bytes before first '\n' (or all bytes if lines == 0)
    pub last_line_bytes: usize,   // bytes after last '\n' (or all bytes if lines == 0)
    pub longest_line_bytes: usize,
    pub longest_line_rel: usize,  // 0-based line offset within this subtree
}

impl TextSummary {
    /// Associative monoid combine: `a + b`.
    /// Note: when combining `a` and `b`, the joined middle line has length
    /// `a.last_line_bytes + b.first_line_bytes` at line index `a.lines`.
    pub fn combine(a: Self, b: Self) -> Self { /* exact O(1) monoid math */ }
}

enum Node {
    Leaf(String), // 0..=MAX_CHUNK_BYTES, never splits a UTF-8 char or CRLF pair
    Internal {
        height: u8,
        summary: TextSummary,
        children: Vec<Arc<Node>>,
        child_summaries: Vec<TextSummary>, // parallel array for cache-friendly scan
    },
}
```

Every mutation goes through `DocumentBuffer::edit(...)` which:
1. Sorts and deduplicates ranges in `SelectionSet` (processing high-to-low so earlier byte offsets stay valid).
2. Mutates the rope via copy-on-write path cloning (`Arc::make_mut` avoids allocating when no background snapshot holds a reference — **in-place fast path when unshared!**).
3. Records an `EditDelta`:
   ```rust
   #[derive(Clone, Debug, PartialEq, Eq)]
   #[non_exhaustive]
   pub struct EditDelta {
       pub start_byte: usize,
       pub old_end_byte: usize,
       pub new_end_byte: usize,
       pub start_pos: TextPosition,
       pub old_end_pos: TextPosition,
       pub new_end_pos: TextPosition,
       pub old_line_count: usize,
       pub new_line_count: usize,
   }
   ```
   which directly feeds Tree-sitter `InputEdit`, LSP `TextDocumentContentChangeEvent`, `LineHeightMap` splice/invalidation, and syntax-cache invalidation.

---

### 3.2 Why Not Retrofit `TextFieldState` / `TextArea`?

`TextFieldState` (`lumina-ui/src/widgets/text_input.rs:85`) is intentionally built around `Signal<String>` and single-`View` form ergonomics (`validate()`, `placeholder()`, `max_rows()`, `resizable()`). Retrofitting a rope underneath `Signal<String>` would either break `0.3.x` SemVer or force O(n) `String` materialization on every read of `.value()`, defeating the entire buffer.

**Decision:** Keep `TextInput` / `TextArea` / `TextFieldState` unchanged for form fields. Introduce `DocumentBuffer` (`lumina::text`) + `CodeEditorState` + `code_editor()` (`lumina-ui::widgets::code_editor`) as strictly additive types.

---

### 3.3 Viewport Rendering: Per-Visible-Line `View::text` vs. Single Joined Visible Window

We evaluated two ways to render the visible line window `[first_line..last_line]`:

| Criterion | Option B: One joined `View::text` for visible lines | Option A (Recommended): One `View::text` per visible logical line |
|---|---|---|
| Typing on line 42 | Changes entire visible string → **invalidates all ~60 lines** in `BufferCache` + `TextInstanceCache` | Only line 42's string changes → **59/60 lines hit `TextInstanceCache` 100%** |
| Damage rect on typing | Full editor viewport | Single line row |
| Gutter alignment with soft-wrap | 1-frame-late `row_bounds` readback (wobble on resize/edit) | **Exact same-frame flex alignment** (gutter cell + line text share one row container) |
| Active-line highlight, git diff bars, fold buttons, inline diagnostics | Manual Y-offset overlay math | Native row styling & children |
| Multi-cursor across lines | Single `TextEditInfo::caret` cannot represent multiple carets | Each line with a caret draws it cleanly; primary caret drives IME/a11y |
| Engine seams required | None (but hits fatal reshape & wrap-alignment cliffs) | **One tiny 2-function caret-priority fix in `lumina`** (verified below) |

**Recommendation: Option A (One `View::text` per visible logical line).**

#### Verified Engine Seams in `lumina` (Minimal, Strictly Additive for `0.3.x`)

Auditing `lumina/src/compositor/render/text_helpers.rs:1487-1560`, `lumina/src/layout/view_tree_winit.rs:183-192`, and `lumina/src/a11y/text_runs.rs:38-49` revealed three exact engine interactions:

1. **Caret-first lookup in `find_edit_text` and `edit_text_of` (REQUIRED — ~25 LOC in `lumina`):**
   - `collect_item_text_decorations` (`text_helpers.rs:1487`) only populates `TextHitCache` for views with `text.edit_info.is_some()`.
   - When every visible line carries `TextEditInfo { caret: None, selection: None }` so pointer hit-testing works on any line, `find_edit_text` (`view_tree_winit.rs:183`) and `edit_text_of` (`a11y/text_runs.rs:38`) currently return the **first** descendant with `edit_info.is_some()` — which would be the top visible line instead of the active caret's line!
   - **Fix:** Update both `find_edit_text` and `edit_text_of` to select by priority:
     1. First descendant with `edit_info.caret.is_some()` (the active cursor line — anchors `ImeSurroundingText`, `ime_cursor_rect`, and AccessKit `TextRun`s),
     2. Else first descendant with `edit_info.selection.is_some()`,
     3. Else first descendant with `edit_info.is_some()`.
   - Behavior for all existing single-text widgets (`TextInput`, `TextArea`, `NumberInput`, `SelectableText`) is 100% identical (only 1 text node exists in their subtree).
2. **Multi-line selection newline-tail indicator (pure `lumina-ui` in `0.3.x`):**
   - When a selection spans past a line's `\n`, that line's `TextEditInfo::selection` covers `start..line_byte_len`; appending a small trailing selection quad (half-em width after line end, or full row width when configured) makes empty selected lines visibly selected just like native editors.
3. **Multiple carets/selections on the same line (`0.3.x` vs `0.4.0`):**
   - `TextEditInfo` (`lumina/src/api/text_content.rs:1515`) has `pub` fields without `#[non_exhaustive]` in `0.3.x`, so adding fields directly would break `0.3.x` SemVer.
   - In `0.3.x`: the primary cursor on a line uses `TextEditInfo::caret` (so IME + AccessKit track it natively) and primary selection uses `TextEditInfo::selection`. Any *secondary* carets/selections on the same line render as positioned overlay quads using the line's `with_text_geometry` `TextHitCache` (exact glyph x-offsets, zero SemVer break).
   - In `0.4.0`: once `TextEditInfo` becomes `#[non_exhaustive]` (already queued in `lumina-04-native-parity.md` §3.4), promote secondary carets/selections into `TextEditInfo` natively so all cursors share one compositor pass.

---

### 3.4 Breaking the ~400k-Line `f32` Scroll Ceiling: Window-Relative `f64` Viewport

`virtual_list` currently places lead and trail spacers in Taffy (`f32` layout coordinates), which loses 1-px precision around $2^{23} \approx 8.39\text{M px}$ (~419k lines at 20 px) and subpixel precision around ~100k lines.

For `code_editor()`, Taffy must **never** see a document-scale spacer:

1. **Authoritative scroll state in `f64`:** `CodeEditorState` stores `(scroll_y: f64, scroll_x: f64)` plus velocity/momentum state (integrated at `dt` via the runner's tick/physics path, matching `ScrollOverscroll` and `ThemeTiming` scrollbar fades).
2. **Quantized visible window (`Computed<Range<usize>>`):**
   - Given `viewport_height` and `scroll_y`, compute `visible_lines = first..last` quantized to blocks of `OVERSCAN_LINES = 8`.
   - The `component(editor_key, ...)` rebuilds **only** when `visible_lines` changes, a visible line's text/highlights change, or cursor/selection state changes.
3. **Zero-rebuild smooth scrolling between block crossings:**
   - The visible window container lays out **only** the `~50–80` mounted lines inside an `Overflow::Hidden` viewport (`height = viewport_h`).
   - Its `window_origin_y: f64` is the exact document Y of `visible_lines.start`.
   - Every scroll tick applies a render-time `NodeTransform` translation:
     - Text column: `(-scroll_x as f32, -(scroll_y - window_origin_y) as f32)`
     - Gutter column: `(0.0, -(scroll_y - window_origin_y) as f32)` — **horizontally pinned, vertically synchronized to the sub-pixel!**
   - Because `0.0 <= scroll_y - window_origin_y <= overscan_px` (~160–400 px), every coordinate Taffy and `NodeTransform` ever see is a small, full-precision `f32` regardless of whether the user is on line 5 or line 10,000,000!
4. **Soft-wrap heights (`LineHeightMap`):**
   - When `soft_wrap == false`: `line_top(i) = i as f64 * line_h` ($O(1)$ arithmetic, zero per-line memory!).
   - When `soft_wrap == true`: reuse the proven `f64` Fenwick tree pattern (`lumina-ui/src/widgets/virtual_list.rs:140`), seeded with estimated wrap counts (`ceil(line_bytes / est_cols) * line_h`) and updated in $O(\log n)$ as mounted lines report their real `TextHitCache::rows.len()`, with upward scroll-anchor compensation so lines above the viewport never jump!

---

### 3.5 SemVer-Safe Theming (`0.3.x`)

`Theme` (`lumina-ui/src/theme/mod.rs:6365`) already uses defaulted methods for newer widgets (`badge()`, `toolbar()`, `breadcrumb()`, `status_bar()`, `tooltip_theme()`, `popover_theme()`).

- Add `#[non_exhaustive] pub struct CodeEditorTheme` with `Option<Color>` fields (falling back to semantic `ThemeColors` tokens at resolution time per `aesthetic-defaults`, never raw hex literals):
  - `background`, `gutter_background`, `gutter_text`, `gutter_active_text`, `gutter_border`
  - `active_line_background`, `selection_color`, `secondary_selection_color`, `caret_color`, `caret_width`
  - `matching_bracket_background`, `search_match_background`, `active_search_match_background`
  - `diagnostic_error`, `diagnostic_warning`, `diagnostic_info`, `diagnostic_hint`
  - `syntax: SyntaxPalette` (`#[non_exhaustive]`: `keyword`, `string`, `number`, `comment`, `type_name`, `function`, `operator`, `constant`, `attribute`, `punctuation` — derived cleanly from light/dark theme contrast budgets so any built-in or user theme gets legible syntax colors automatically)
  - `font_tier: TextTier`, `line_height_multiplier: Option<f32>`, `gutter_padding_h: f32`, `content_padding_h: f32`
- Add a **defaulted** method `fn code_editor(&self) -> CodeEditorTheme { CodeEditorTheme::default() }` on `trait Theme` — 100% SemVer-additive for external `Theme` implementors.
- Override `code_editor()` in built-in themes where surface/gutter/palette craft benefits (Frosted, Obsidian, Aqua, Vista, Breeze, HighContrast).

---

## 4. Public API Sketch

### 4.1 `lumina::text` (Engine Layer — Pure Rust, Zero New Deps)

```rust
// Persistent B-tree rope + O(1) immutable snapshots
pub struct TextRope { /* Arc<Node> root */ }
pub struct RopeSnapshot { /* Arc<Node> root, Send + Sync */ }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextPosition {
    pub line: usize,       // 0-based logical line
    pub col_utf8: usize,   // byte offset from line start
    pub col_utf16: usize,  // UTF-16 code units from line start (LSP)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding { Lf, CrLf }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionRange {
    pub anchor: usize,     // byte offset
    pub active: usize,     // byte offset (caret end)
    pub preferred_x: Option<u32>, // bits of f32 visual x for vertical navigation
}

/// Normalized, sorted, non-overlapping multi-cursor set (always >= 1 selection).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionSet { /* primary_index + SmallVec/Vec<SelectionRange> */ }

/// Full editable document: rope + multi-cursor + grouped transaction undo + edit log.
pub struct DocumentBuffer { /* rope, selections, undo, line_ending, version: u64 */ }

impl DocumentBuffer {
    pub fn new(text: &str) -> Self;
    pub fn snapshot(&self) -> RopeSnapshot;             // O(1), Send + Sync
    pub fn version(&self) -> u64;
    pub fn line_count(&self) -> usize;                   // O(1)
    pub fn longest_line_bytes(&self) -> usize;           // O(1)
    pub fn line_range(&self, line: usize) -> Option<Range<usize>>; // O(log n)
    pub fn line_str_into(&self, line: usize, out: &mut String);    // reuses scratch
    pub fn byte_to_position(&self, byte: usize) -> TextPosition;   // O(log n)
    pub fn position_to_byte(&self, pos: TextPosition) -> usize;    // O(log n)
    pub fn utf16_to_byte(&self, line: usize, utf16_col: usize) -> usize;

    // Atomic multi-cursor / programmatic edits returning exact EditDeltas
    pub fn insert(&mut self, text: &str) -> Vec<EditDelta>;
    pub fn apply_edits(&mut self, edits: &[(Range<usize>, &str)]) -> Vec<EditDelta>;
    pub fn delete_backward(&mut self) -> Vec<EditDelta>;
    pub fn delete_forward(&mut self) -> Vec<EditDelta>;
    pub fn undo(&mut self) -> Option<Vec<EditDelta>>;
    pub fn redo(&mut self) -> Option<Vec<EditDelta>>;
    pub fn begin_transaction(&mut self);
    pub fn commit_transaction(&mut self);
}
```

### 4.2 `lumina-ui::widgets::code_editor` (Widget Layer)

```rust
/// Syntax/semantic highlight provider — implement for sync line lexers or
/// async snapshot-backed Tree-sitter / LSP highlighters.
pub trait SyntaxHighlighter: 'static {
    /// Called synchronously when edits occur so incremental parsers can call
    /// `tree.edit(...)` or invalidate cached lines.
    fn on_edits(&mut self, _snapshot: &RopeSnapshot, _deltas: &[EditDelta]) {}

    /// Return styled spans for logical `line_idx` (byte offsets relative to
    /// the start of `line_text`, without trailing `\n`).
    fn highlight_line(
        &mut self,
        line_idx: usize,
        line_text: &str,
        palette: &SyntaxPalette,
        out: &mut Vec<StyledSpan>,
    );
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EditorDiagnostic {
    pub range: Range<usize>, // document byte range
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GutterMarker {
    pub line: usize,
    pub kind: GutterMarkerKind, // Breakpoint, GitAdded, GitModified, GitDeleted, Custom(Color)
}

#[derive(Clone)]
pub struct CodeEditorState { /* Rc<RefCell<CodeEditorInner>> */ }

impl CodeEditorState {
    pub fn new(initial: &str) -> Self;
    pub fn from_buffer(buffer: DocumentBuffer) -> Self;
    pub fn snapshot(&self) -> RopeSnapshot;         // O(1) Send+Sync for worker threads
    pub fn version(&self) -> u64;                   // reactive signal read
    pub fn cursor_position(&self) -> TextPosition;  // reactive (status-bar "Ln 42, Col 8")
    pub fn set_highlighter(&self, hl: impl SyntaxHighlighter);
    pub fn invalidate_highlights(&self, line_range: Option<Range<usize>>); // wakes UI from async worker
    pub fn set_diagnostics(&self, diagnostics: Vec<EditorDiagnostic>);
    pub fn set_search_matches(&self, matches: Vec<Range<usize>>, active: Option<usize>);
    pub fn set_gutter_markers(&self, markers: Vec<GutterMarker>);
    pub fn scroll_to_line(&self, line: usize, align: ScrollAlign);
    pub fn with_buffer<R>(&self, f: impl FnOnce(&DocumentBuffer) -> R) -> R;
    pub fn edit(&self, f: impl FnOnce(&mut DocumentBuffer) -> Vec<EditDelta>);
}

// 1-line lazy ergonomics:
pub fn code_editor(state: &CodeEditorState) -> CodeEditor;
```

Builder methods on `CodeEditor`:
- `.key(...)` (structural persistent key via `SignalId` by default)
- `.read_only(bool)` (disables mutation while preserving selection, copy, search, and navigation)
- `.soft_wrap(bool)` (default `false` for code; `true` for prose/notes)
- `.line_numbers(bool)` (default `true`)
- `.highlight_active_line(bool)` (default `true`)
- `.tab_width(usize)` (default `4`), `.insert_spaces(bool)` (default `true`)
- `.placeholder(&str)`
- `.on_edit(impl Fn(&[EditDelta]) + 'static)`
- `.on_key_override(impl Fn(&KeyEvent, &CodeEditorState) -> EventResult + 'static)`
- `.theme(&dyn Theme)`

---

## 5. Accessibility, IME & Platform Parity

- **AccessKit (desktop) & ARIA (web):**
  - Container carries `Role::TextField` (multiline via `ImeContentType::new(ImeContentKind::Text).multiline()`), `.label(...)`, and `.focusable(true)`.
  - Never serialize a 10 MB rope into `.a11y_value(...)`. Publish a bounded context window around the active line (e.g., active line ± 2 lines, capped at 4 KiB) with `edit_text_of` selecting the active caret line so VoiceOver/NVDA read characters, words, and lines at the caret immediately.
  - `AccessibilityAction::SetTextSelection` maps line-local offsets back into document byte offsets on the active line.
- **IME (CJK / dead keys / mobile keyboards):**
  - Active preedit text is spliced visually into the primary caret's line view only, shifting that line's syntax/diagnostic `StyledSpan`s via `map_spans_for_ime` (already battle-tested in `text_input.rs` / `text_area.rs`).
  - `find_edit_text` caret-priority ensures `ime_cursor_rect` and `ImeSurroundingText` anchor to the active line even when 60 visible lines carry `TextHitCache`.
- **Responder chain & clipboard:**
  - `on_command` handles `Undo`, `Redo`, `Cut`, `Copy`, `Paste`, `SelectAll`.
  - Multi-cursor copy joins selections with `\n`; multi-cursor paste with matching line count distributes one line per cursor (standard VS Code / Zed / Sublime behavior).
- **Pointer & touch interaction:**
  - Single-click places caret (Alt/Option+click adds secondary cursor; Shift+click extends selection); double-click selects word; triple-click selects logical line; dragging past top/bottom viewport edge auto-scrolls smoothly on the runner tick.

---

## 6. Phased Implementation Plan

### Phase 1 — Core Rope & `DocumentBuffer` (`lumina`)
- **Files:** `lumina/src/text/rope.rs`, `lumina/src/text/document.rs`, `lumina/src/text/selection_set.rs`, wired from `lumina/src/text/mod.rs`.
- **Deliverables:**
  - `TextRope`, `RopeSnapshot` (`Send + Sync`), `TextSummary` monoid, chunk/line iterators, bottom-up bulk `from_str`.
  - Byte ↔ `TextPosition` (UTF-8 + UTF-16 + line) conversions, grapheme/word navigation operating directly on rope cursors (no full-file `&str` flattening).
  - `SelectionSet` (multi-cursor normalization/merging + edit-delta offset adjustment).
  - `DocumentBuffer` with transaction-grouped undo/redo (`Vec<EditDelta>` + inverse patches), CRLF/LF preservation, and `version: u64`.
- **Exit gate:** `proptest` stateful equivalence suite (10,000+ random edit/cursor/undo/UTF-16/CRLF operations against a `String` oracle), `Send + Sync` snapshot concurrency test, criterion benchmarks at 100 KB / 10 MB / 100 MB, `cargo test --no-default-features`, `wasm32` check, zero `unsafe`.

### Phase 2 — Minimal Engine Seams (`lumina`)
- **Files:** `lumina/src/layout/view_tree_winit.rs` (`find_edit_text`), `lumina/src/a11y/text_runs.rs` (`edit_text_of`).
- **Deliverables:**
  - Caret-first selection priority (`caret.is_some()` > `selection.is_some()` > `edit_info.is_some()`) so multi-line virtualized editors anchor IME cursor rect, `ImeSurroundingText`, and AccessKit `TextRun`s on the active caret line while all visible lines still populate `TextHitCache`.
- **Exit gate:** Unit tests covering multi-child `TextEditInfo` subtrees (caret on middle line, selection across multiple lines, no caret fallback), `cargo semver-checks` clean.

### Phase 3 — Virtualized Viewport, `f64` Scroll & Core `code_editor()` (`lumina-ui`)
- **Files:** `lumina-ui/src/widgets/code_editor/mod.rs`, `state.rs`, `viewport.rs`, `input.rs`, `lumina-ui/src/theme/mod.rs` (`CodeEditorTheme` + defaulted `Theme::code_editor()`).
- **Deliverables:**
  - `CodeEditorState` + `code_editor(&state)` widget.
  - Window-relative `f64` vertical & horizontal scroll with render-time `NodeTransform` translation (0 rebuilds inside overscan blocks, pinned gutter column, normalized scrollbar thumbs/fades).
  - Per-visible-line `View::text` rows with `TextHitCache` click/drag/double/triple-click selection, keyboard navigation (`TextEditAction`), `StandardCommand` responder handling, IME preedit splicing, and `CodeEditorTheme` across all built-in themes.
- **Exit gate:** Headless `TestHarness` interaction tests (typing, selection, undo/redo, clipboard, `StandardCommand`, IME preedit, 1M-line scroll precision), `cargo semver-checks --baseline-rev v0.3.0` clean.

### Phase 4 — Soft-Wrap, Multi-Cursor, Syntax Highlighting & Decorations (`lumina-ui`)
- **Files:** `lumina-ui/src/widgets/code_editor/wrap.rs`, `highlight.rs`, `decorations.rs`.
- **Deliverables:**
  - Fenwick-backed `LineHeightMap` for `.soft_wrap(true)` with post-layout measurement and upward scroll-anchor compensation.
  - Multi-cursor editing (Alt+click, Cmd/Ctrl+D next-occurrence, Cmd/Ctrl+Alt+Up/Down) with secondary caret/selection rendering from `TextHitCache`.
  - `SyntaxHighlighter` trait + per-line span cache invalidated by `EditDelta` + `invalidate_highlights()` hook for async background highlighters.
  - Diagnostic underline spans (`StyledSpan::underline` + severity color), gutter markers, search-match highlights, active-line highlight, and matching-bracket highlight.
- **Exit gate:** Multi-cursor `proptest` invariants, soft-wrap scroll-stability tests, async highlighter snapshot test.

### Phase 5 — Dogfooding, Examples, Visual Tests & Performance Verification
- **Files:** `lumina-ui/examples/code_editor_demo.rs`, `lumina-ui/tests/visual/code_editor.rs`, `lumina-ui/tests/alloc_budgets.rs`, `lumina-builder/src/export_dialog.rs`.
- **Deliverables:**
  - `examples/code_editor_demo.rs`: showcases syntax-highlighted Rust editing (using a small pure-Rust lexer implementing `SyntaxHighlighter`), live 100k-line stress toggle, soft-wrap toggle, find bar, diagnostics/gutter markers, multi-cursor, and status bar (`Ln X, Col Y`, line count, encoding).
  - Dogfood in `lumina-builder/src/export_dialog.rs`: replace `Rc<[ListItem<String>]>` + `virtual_list` with `code_editor(&preview_state).read_only(true)` + Rust/TOML highlighter.
  - Visual tests across light/dark/high-contrast themes, scrolled state, selection across lines, soft-wrap gutter alignment, and diagnostics; inspect via `scripts/review_renders.sh`.
  - Allocation budget test (`alloc_budgets.rs`) for steady-state typing and scrolling on a 100k-line document.
  - Live MCP verification (`--release --features devtools,profiler`): `list_elements`, `screenshot`, `type_text`, `press_key`, `scroll`, `resize`, and `batch(capture_frames: true)` asserting < 1 ms CPU p50 and localized damage.

### Phase 6 — Documentation Parity & `0.4.0` Alignment
- **Docs parity (same task, never a follow-up):**
  - Rustdoc on all new public items (`cargo doc --no-deps` clean in `lumina` and `lumina-ui`).
  - `CHANGELOG.md` `## [Unreleased]` in `lumina`, `lumina-ui`, and `lumina-builder`.
  - `README.md` widget table + `docs/reference/UX_PATTERNS.md` / `THEME_SPECIFICATION.md` in `lumina-ui`.
  - `../lumina-website` (`ui.html`, `engine.html`, `docs/getting-started.html`, `./build.sh docs`).
- **Queued `0.4.0` follow-ups (tracked, not blocking `0.3.x`):**
  - Native multi-caret/multi-selection fields on `#[non_exhaustive] TextEditInfo` (replacing `TextHitCache` overlay quads for secondary carets).
  - Optional wavy/squiggle underline decoration style in `SpanStyle` for IDE diagnostics.
  - Seamless adoption of `parley` shaping and `texture_2d_array` multi-page glyph atlases (both automatic underneath `View::text`).

---

## 7. Explicit Non-Goals

- **No bundled C `tree-sitter` grammars or LSP client in `lumina` / `lumina-ui`:** Keeps core crates zero-C, lean, and WASM-first. Provide the clean `SyntaxHighlighter` + `RopeSnapshot` + `EditDelta` + UTF-16 position hooks so apps or companion crates integrate any parser or language server in ~50 lines.
- **No built-in Vim/Emacs modal state machine:** Provide `.on_key_override(...)` + programmatic `DocumentBuffer` / `SelectionSet` primitives so modal keymaps compose cleanly on top.
- **No CRDT wire protocol in `lumina`:** `EditDelta` + `RopeSnapshot` + `apply_edits` give CRDT crates (`yrs`, `automerge`, `loro`) a clean synchronization seam without coupling core text storage to a specific CRDT algorithm.
