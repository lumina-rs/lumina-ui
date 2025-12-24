# Lumina UI Implementation Plan

This document outlines the development roadmap for **lumina-ui**, consolidating the original roadmap with the detailed "Gap Features" analysis. It serves as the central source of truth for feature planning and implementation status.

## Phase 1: Foundation ✅
**Status**: Complete

- [x] **View-based Architecture**: `lumina::View` integration
- [x] **Layout Helpers**: `vstack`, `hstack`, `zstack`, `spacer`, `divider`, `label`
- [x] **Basic Button**: Primary, Secondary, Ghost, Danger variants
- [x] **Focus System**: Basic focus ring support
- [x] **Frosted Theme**: Apple HIG colors
- [x] **Testing**: Golden image visual regression testing
- [x] **CI**: Workflow with artifact upload

## Phase 2: Dark Theme & Core Enhancements ✅
**Status**: Mostly Complete

- [x] **Dark Mode Colors**: `obsidian_palette` (Apple HIG dark)
- [x] **Dark Theme**: `ObsidianTheme` struct
- [x] **Theme Awareness**: `.theme()`, `.dark()`, `.light()` overrides
- [x] **Testing**: Golden images for dark theme (7 scenes)
- [x] **Demo**: Dark mode toggle (press D)

## Phase 2 Extensions: Text & Focus (Current Priority)
**Status**: In Progress (Derived from Gap Analysis)

These features bridge the gap between basic rendering and a usable UI toolkit.

### Phase 2.7: Text Display Features ✅
**Goal**: Production-ready text display with truncation and overflow handling.
**Status**: Complete

Lumina now provides:
- [x] `TextOverflow` enum: `Clip`, `Ellipsis`, `MiddleEllipsis`, `Wrap { max_lines }`
- [x] View API: `.text_overflow()`, `.text_wrap()`

lumina-ui integration:
- [x] **Label Widget**: `.truncate()`, `.truncate_middle()`, `.wrap(max_lines)`, `.overflow(TextOverflow)`
- [x] **Button Widget**: `.truncate()`, `.overflow(TextOverflow)` for constrained-width buttons

### Phase 2.8: Focus Management Enhancements ✅
**Goal**: Complete focus system with custom tab order and styled focus rings.
**Status**: Partially Complete (tab order blocked on Lumina)

- [x] **FocusRingTheme**: Theme struct for focus ring customization (width, offset, color, corner_radius_offset, danger_color, keyboard_only)
- [x] **Theme Integration**: `focus_ring()` method on Theme trait, integrated into FrostedTheme and ObsidianTheme
- [ ] **Custom Tab Order**: Blocked - requires Lumina ViewTree `tab_index` support
- [ ] **Focus Groups**: Blocked - requires Lumina ViewTree spatial navigation support

### Phase 2.9: Scroll Container
**Goal**: Production-ready scrollable container with inertial scrolling and momentum physics.
**Status**: Unblocked (Lumina clipping now available)

- [ ] **View-based ScrollView**: Migrate from Widget trait to View-based implementation
- [ ] **Inertial Scrolling**: Calculate velocity from input events (accumulate impulse) rather than direct offset mapping
- [ ] **Physics**: Momentum decay and friction logic for "modern UI" feel
- [ ] **Scrollbars**: Auto-hiding, themable scrollbars with `ScrollViewTheme`
- [ ] **Clipping**: Use Lumina's clipping to hide overflow content
- [ ] **Interaction**: Drag to scroll, mouse wheel support
- [ ] **API**: `scroll_view(content).bounce(bool).snap_to_items(bool)`

## Phase 3: Core & Advanced Widgets
**Status**: Planned (Lumina dependencies now available)

### Phase 3.0: Animation Foundation
**Goal**: Implicit animations and orchestration.

Lumina already provides:
- [x] `Transition` presets (INSTANT, SNAPPY, SMOOTH, BOUNCY, GENTLE)
- [x] Interactive styles with transitions (`.hover_style()`, `.pressed_style()`, etc.)
- [x] Spring physics via `lumina::Spring`

lumina-ui integration needed:
- [ ] **Animated<T>**: High-level wrapper for automatic property interpolation
- [ ] **Animation Groups**: Coordinate parallel or sequential animations

### Phase 3.1: Core Widgets
- [ ] **Checkbox**: `checkbox(signal, label)` - Toggle with Signal binding
- [ ] **Slider**: `slider(signal, min, max)` - Value slider with spring physics
- [ ] **TextInput**: `text_input(signal)` - Text field with IME support (see Phase 3.1.1)
- [ ] **Panel**: `panel()` - Container with glassmorphism

### Phase 3.1.1: TextInput Foundation ✅ (Lumina ready)
**Goal**: Full-featured text input with selection and editing.
**Status**: Lumina now provides all text editing primitives.

Lumina now provides:
- [x] `TextCursor`, `CursorAffinity` - cursor position and affinity
- [x] `TextSelection` - selection state
- [x] Selection expansion: `expand_selection()` with `SelectionGranularity` (Character, Word, Line, Paragraph)
- [x] Cursor navigation: `next_grapheme`, `prev_grapheme`, `next_word`, `prev_word`, `line_start`, `line_end`
- [x] Boundary detection: `find_word_boundaries`, `find_line_boundaries`, `find_paragraph_boundaries`
- [x] Grapheme-aware movement: `grapheme_at`
- [x] IME events: `ImeEvent`, `ImeState`, `PreeditStyle`

lumina-ui integration needed:
- [ ] **TextInput widget**: Compose cursor, selection, and editing into a widget
- [ ] **Selection rendering**: Visual selection highlight
- [ ] **Cursor rendering**: Blinking cursor with proper positioning
- [ ] **Keyboard shortcuts**: Ctrl+A, Ctrl+C, Ctrl+V, etc.
- [ ] **IME composition display**: Underlined preedit text

### Phase 3.5: Form Validation
**Goal**: Declarative validation for form inputs.

- [ ] **Validation System**: `ValidationRule` trait and `ValidationResult` enum
- [ ] **Built-in Rules**: Required, MinLength, Email, Pattern, etc.
- [ ] **TextInput Integration**: `.validate(Rule)` builder method
- [ ] **Visual Feedback**: Error styling (inline) and message display
- [ ] **Warning State**: Distinct "warning" visual state separate from error

### Phase 3.6: Rich Text Widget ✅ (Lumina ready)
**Goal**: Display formatted text with multiple styles.
**Status**: Lumina now provides all rich text primitives.

Lumina now provides:
- [x] `RichText` - builder for multi-styled text
- [x] `TextSpan` - individual styled segments with helpers: `TextSpan::bold()`, `TextSpan::italic()`, `TextSpan::colored()`
- [x] `SpanStyle` - per-span overrides: font_size, color, weight, style, font_family, underline, strikethrough
- [x] `FontWeight` - Thin, ExtraLight, Light, Normal, Medium, SemiBold, Bold, ExtraBold, Black
- [x] `FontStyle` - Normal, Italic, Oblique
- [x] `TextBody` - enum for Plain vs Rich text
- [x] Text effects: `TextShadow`, `TextOutline` (via View API: `.text_shadow()`, `.text_outline()`)
- [x] Text transform: `TextStyle` with skew/italic, rotation, scale

lumina-ui integration needed:
- [ ] **RichTextLabel widget**: `rich_label(RichText) -> View` helper function
- [ ] **Theme integration**: Default styles for rich text that respect current theme

### Phase 3.7: Tooltip System
**Goal**: Contextual help that appears on hover.
**Dependency**: Lumina Z-ordering (Phase 15A.3)

- [ ] **TooltipManager**: Global state for active tooltip, delay, and positioning
- [ ] **Widget API**: `.tooltip(text)` and `.tooltip_rich(content)`
- [ ] **Rendering**: Overlay rendering with animations

### Other Advanced Widgets
- [ ] **List**: Virtualized list implementation
- [ ] **Dropdown/Select**: Selection from options
- [ ] **Modal**: Dialog overlay
- [ ] **Toast**: Notifications
- [ ] **Tabs**: Tab navigation

## Phase 4: Polish
**Status**: Planned

- [ ] **Context Menus**: Right-click menus (moved from Future)
- [ ] **Theme Presets**: Material Design 3, High Contrast (WCAG AAA)
- [ ] **Shadow Presets**: Standardized shadow levels

## Phase 5: Future Features
**Status**: Research

- [ ] **Shared Element Transitions**: Morphing widgets between views/routes
- [ ] **Drag and Drop**: Cross-application and internal drag and drop

## Lumina Compositor Feature Status

Features previously blocked on Lumina that are **now available**:

| Feature | Status | Notes |
|---------|--------|-------|
| Rich Text (`RichText`, `TextSpan`, `SpanStyle`) | ✅ Available | Full support for styled spans |
| Text Overflow (`Clip`, `Ellipsis`, `MiddleEllipsis`, `Wrap`) | ✅ Available | Via View API |
| Text Effects (`TextShadow`, `TextOutline`) | ✅ Available | Via View API |
| Text Editing Primitives | ✅ Available | Cursor, selection, boundaries |
| Interactive Styles | ✅ Available | `.hover_style()`, `.pressed_style()`, etc. |
| Transitions | ✅ Available | Spring-based with presets |

Features still pending in Lumina:

| Feature | Status | Required for |
|---------|--------|--------------|
| Z-Ordering / Overlays | Pending | Tooltips, Modals, Dropdowns |
| Tab Index | Pending | Custom focus order in ViewTree |
| Focus Groups | Pending | Spatial navigation with arrow keys |

Features now available (previously pending):

| Feature | Status | Notes |
|---------|--------|-------|
| Clipping | ✅ Available | Enables ScrollView content clipping |

---

**Note**: This plan supersedes the roadmap previously found in README.md.