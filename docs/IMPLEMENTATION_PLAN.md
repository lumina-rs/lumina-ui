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
**Status**: Complete

- [x] **FocusRingTheme**: Theme struct for focus ring customization (width, offset, color, corner_radius_offset, danger_color, keyboard_only)
- [x] **Theme Integration**: `focus_ring()` method on Theme trait, integrated into FrostedTheme and ObsidianTheme
- [x] **Custom Tab Order**: Via Lumina `View::tab_index(i32)` - positive for order, -1 to exclude
- [x] **Focus Groups**: Via Lumina `View::focus_group(str)` and `ViewTree::navigate_in_group(FocusDirection)`
- [x] **Focusability Override**: Via Lumina `View::focusable(bool)` for explicit control

### Phase 2.9: Scroll Container ✅
**Goal**: Production-ready scrollable container with inertial scrolling, momentum physics, and scrollbars.
**Status**: Complete

Lumina now provides:
- [x] Scissor rect clipping for text and quads
- [x] `Overflow::Hidden` style property
- [x] Hit-testing for scroll position tracking
- [x] Coordinate space conversion helpers
- [x] `ViewTree::handle_window_event()` - unified event dispatch
- [x] Scroll event bubbling to scrollable ancestors
- [x] `lumina::math::spring_step()` for smooth bounce-back physics

lumina-ui implementation:
- [x] **ScrollState**: Momentum physics with spring bounce at edges
- [x] **Inertial Scrolling**: Friction-based velocity decay (240Hz physics)
- [x] **Physics**: Uses `spring_step()` for Apple-like bounce-back (stiffness=1750, damping=1.0)
- [x] **Rubber-Band Resistance**: iOS formula `(d*c)/(d+c*x)` with c=0.55 during overscroll drag
- [x] **OS Momentum Detection**: Trackpad (precise=true) vs mouse wheel handling
- [x] **Interaction**: Mouse wheel support with proper delta handling
- [x] **Scrollbars**: Auto-hiding, themable scrollbars with fade animation
- [x] **ScrollbarState**: Visibility tracking and animation state
- [x] **ScrollbarConfig**: Theme-aware styling (width, colors, radius)
- [x] **General ScrollView**: `scroll_view(content)` builder for any content
- [x] **Demo**: `examples/scroll_demo.rs` with momentum and scrollbar animation
- [x] **Documentation**: `docs/HANDOVER_SCROLL_PHYSICS.md` with all physics constants

## Phase 3: Core & Advanced Widgets
**Status**: In Progress

### Phase 3.0: Animation Foundation ✅
**Goal**: Implicit animations and orchestration.
**Status**: Complete

Lumina already provides:
- [x] `Transition` presets (INSTANT, SNAPPY, SMOOTH, BOUNCY, GENTLE)
- [x] Interactive styles with transitions (`.hover_style()`, `.pressed_style()`, etc.)
- [x] Spring physics via `lumina::Spring`

lumina-ui implementation:
- [x] **Interpolate trait**: For types that can be linearly interpolated (f32, Color, arrays)
- [x] **Animated<T>**: High-level wrapper for automatic property interpolation with spring physics
  - Supports any `Interpolate` type (f32, Color, [f32; N])
  - Uses Lumina's `Transition` presets for timing
  - Optional delay for staggered animations
  - Smooth interruption when target changes mid-animation
- [x] **AnimationGroup**: Coordinate multiple animations
  - `GroupMode::Parallel` - all animations run simultaneously
  - `GroupMode::Sequential` - one after another
  - `GroupMode::Staggered { delay_secs }` - cascading/wave effect
  - Forward/backward/reset control
  - Progress query per animation index
- [x] **Spring::from_transition()**: Proper conversion from Lumina's Transition to spring damping
- [x] **Tests**: 20 unit tests covering interpolation, animated values, and groups

### Phase 3.05: Interaction-State Theme System ✅
**Goal**: Theme-driven per-state widget visuals for macOS-style interactions.
**Status**: Complete

- [x] **InteractionStates\<T\>**: Generic container for idle/hover/pressed/disabled/focused visuals
  - `resolve(hovered, pressed, disabled, focused) -> &T` with fallback chain
  - `uniform(idle)` convenience constructor (all states fall back to idle)
- [x] **ThumbVisuals**: Per-state slider thumb visual properties (size, color, border, shadow, material)
  - `ThumbVisuals::solid()` - solid fill constructor
  - `ThumbVisuals::glass()` - glass/backdrop-blur constructor
- [x] **ThumbMaterial**: Solid vs Glass enum (supports macOS pressed-thumb-becomes-glass effect)
- [x] **SliderTheme updated**: Uses `InteractionStates<ThumbVisuals>` instead of flat thumb fields
- [x] **FrostedTheme**: macOS-style slider — thumb grows 20→26px and switches to Glass on press
- [x] **ObsidianTheme**: Dark variant — glass thumb with lighter border tint on press
- [x] **Tests**: 8 tests covering resolve priority, fallbacks, macOS-style configuration

### Phase 3.1: Core Widgets
- [x] **Checkbox**: `checkbox(checked, label)` - View-based with hover/press transitions, focus ring, a11y
- [x] **Slider**: `slider(value)` - View-based with InteractionStates\<ThumbVisuals\> for per-state thumb (glass on press)
- [x] **TextInput**: `text_input(state)` - View-based with TextField, split-text cursor/selection rendering, IME, clipboard, undo/redo
- [x] **Panel**: `panel()` - View-based container with shadow, border, glassmorphism

### Phase 3.1.1: TextInput Foundation ✅ (Lumina ready)
**Goal**: Full-featured text input with selection and editing.
**Status**: Lumina now provides **complete native text parity** (11 phases complete).

Lumina provides comprehensive text editing infrastructure:

**Hit-Testing & Cursor Positioning:**
- [x] `TextRenderer::hit_test()` - click position to cursor index
- [x] `TextRenderer::get_cursor_pos()` - cursor index to (x, y, height)
- [x] `TextCursor`, `CursorAffinity` - cursor position and affinity

**Selection & Navigation:**
- [x] `TextSelection` - selection state with anchor/active
- [x] Selection expansion: `expand_selection()` with `SelectionGranularity` (Character, Word, Line, Paragraph)
- [x] Cursor navigation: `next_grapheme`, `prev_grapheme`, `next_word`, `prev_word`, `line_start`, `line_end`
- [x] Boundary detection: `find_word_boundaries`, `find_line_boundaries`, `find_paragraph_boundaries`
- [x] Vertical cursor movement: `cursor_up`, `cursor_down` with X affinity preservation
- [x] `TextRenderer::get_selection_rects()` - selection highlight rectangles

**Platform-Aware Keyboard Shortcuts:**
- [x] `TextEditAction` enum - all text editing actions (movement, selection, deletion, clipboard, undo)
- [x] `match_text_edit_action()` - maps key events to actions
- [x] Platform-aware modifiers: Cmd on macOS, Ctrl on Linux/Windows
- [x] Word movement: Option+Arrow (macOS), Ctrl+Arrow (Linux/Windows)
- [x] Line start/end, document start/end shortcuts

**Clipboard Integration:**
- [x] `Clipboard` - cross-platform clipboard access (arboard-based)
- [x] `TextClipboard` trait - copy, cut, paste for text buffers
- [x] `EditableText` - editable text buffer with selection
- [x] Rich text HTML clipboard: `RichText::to_html()`
- [x] WASM support via Browser Clipboard API

**IME Integration:**
- [x] `TextField` struct - complete text field with IME support
- [x] `ImeEvent`, `ImeState`, `PreeditStyle` - composition handling
- [x] `create_buffer_with_preedit()` - preedit rendering
- [x] `get_preedit_underline_rects()`, `get_preedit_cursor_pos()` - preedit visuals
- [x] CJK input support (Japanese, Chinese, Korean tested)

**Undo/Redo:**
- [x] `UndoManager` - command-pattern undo stack with history limit
- [x] `EditCommand` trait - `InsertText`, `DeleteText`, `ReplaceSelection`
- [x] Automatic grouping: consecutive characters merge, space/punctuation breaks groups
- [x] Timeout-based grouping (500ms default)
- [x] TextField integration: `undo()`, `redo()`, `can_undo()`, `can_redo()`

**Text Accessibility:**
- [x] `TextAnnouncer` - screen reader announcements for cursor/selection changes
- [x] `AccessibilityAttrs` - text_selection, editable, multiline, placeholder
- [x] AccessKit integration for VoiceOver/NVDA/Narrator
- [x] WASM/ARIA support: aria-multiline, aria-placeholder, contenteditable

lumina-ui integration:
- [x] **TextInput widget**: View-based widget composing `TextField` with split-text rendering
- [x] **Selection rendering**: Split-text approach with themed selection background
- [x] **Cursor rendering**: Thin View between text segments, visible when focused
- [x] **Focus integration**: Focus ring, cursor visibility on focus state
- [x] **Theme integration**: Full theme support (selection, cursor, placeholder colors)

### Phase 3.5: Form Validation ✅
**Goal**: Declarative validation for form inputs.
**Status**: Complete

- [x] **Validation System**: `ValidationRule` trait and `ValidationResult` enum (Valid, Error, Warning)
- [x] **Built-in Rules**: `Required`, `MinLength`, `MaxLength`, `Email`, `Pattern` (predicate-based)
- [x] **TextInput Integration**: `.validate(rule)` builder method, chainable for multiple rules
- [x] **Visual Feedback**: Error/warning border color, focus ring tint, inline message below input
- [x] **Warning State**: Distinct warning visual (amber) separate from error (red), via `ThemeColors`
- [x] **Validation Override**: `.validation(result)` for server-side or external validation
- [x] **Tests**: 27 tests (16 validation unit tests + 5 TextInput integration tests)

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

lumina-ui integration:
- [x] **RichTextLabel widget**: `rich_label(RichText) -> RichLabel` builder, decomposes spans into child Views
- [x] **Theme integration**: Default font size, text color, font family from current theme
- [x] **Builder methods**: `.font_size()`, `.color()`, `.truncate()`, `.wrap()`, `.selectable()`, `.theme()`, `.dark()`
- [x] **Tests**: 15 unit tests

### Phase 3.7: Overlay System & Tooltips ✅
**Goal**: Overlay infrastructure for tooltips, modals, and dropdowns.
**Status**: Complete

> **See**: [OVERLAY_IMPLEMENTATION_PLAN.md](./OVERLAY_IMPLEMENTATION_PLAN.md) for detailed design decisions.

Lumina provides:
- [x] `Style::z_index(f32)` - z-order for views (higher renders on top)
- [x] ViewTree quad sorting by z_index (stable sort preserves tree order)
- [x] `Transition` presets for animations (SNAPPY, SMOOTH, BOUNCY)
- [x] `BackdropRegion` for blur effects
- [x] `Frame::add_animated_view_tree()` - render multiple ViewTrees with z-order
- [x] `ViewTree::merge_animated_render_data()` - combine quads from multiple trees

lumina-ui implementation:
- [x] **OverlayManager**: Parallel to ViewTree, owns `Vec<OverlayEntry>`, intercepts events
- [x] **Core Types**: `OverlayId`, `OverlayKind` (Tooltip, Dropdown, Modal, Alert), `DismissReason`, `AnimationState`
- [x] **Positioning**: `Alignment` enum (12 positions), `OverlayPosition` (Absolute, Anchored, Centered), auto-flip
- [x] **Animations**: Enter/exit transitions via Lumina `Transition` (fade + scale)
- [x] **ModalBackdrop**: `Scrim(Color)`, `Blur { radius, tint }`, `None`
- [x] **Convenience API**: `tooltip()`, `tooltip_anchored()`, `dropdown()`, `modal()` builders
- [x] **Options**: `TooltipOptions`, `DropdownOptions`, `ModalOptions` with sensible defaults
- [x] **Event Handling**: Escape key dismissal, click-outside dismissal
- [x] **Focus**: `focused()`, `set_focus()`, `focus_next()`, focus restoration on close
- [x] **Demo**: `examples/overlay_demo.rs` - modal with scrim over background content
- [x] **Tests**: 17 unit tests for types, options, and manager behavior

### Phase 3.8: Virtualized List ✅
**Goal**: Efficient list for large datasets with multi-selection.
**Status**: Complete

- [x] **ListView widget**: `list_view(items, render_fn)` with builder pattern
- [x] **Virtualization**: Only renders visible items + 2-item buffer
- [x] **Multi-selection**: Click, Cmd+click (toggle), Shift+click (range)
- [x] **ScrollState**: Momentum scrolling with spring bounce-back
- [x] **Keyboard navigation**: Arrow keys, Page Up/Down, Home/End, Cmd+A, Escape
- [x] **Theme support**: Dark/light mode with selection highlighting
- [x] **Demo**: `examples/list_demo.rs` with 10,000 items
- [x] **Accessibility**: `Role::List` with item count label, `Role::ListItem` with position labels and `selected` state
- [x] **Golden image tests**: 4 visual regression tests (basic, selection, striped, dark)
- [x] **Scroll-to-item API**: `ScrollState::scroll_to_item(index)` and `ScrollController::scroll_to_item(index, item_height)`

### Phase 3.9: Builder-Critical Widgets ✅
**Goal**: Widgets required for the UI builder application.
**Status**: Complete

- [x] **Select**: `select(options, selected)` - trigger button with dropdown menu, theme support, a11y (Role::Menu)
- [x] **Tabs**: `tabs(labels, active)` - horizontal tab bar with active indicator, keyboard focus, a11y (Role::Tab)
- [x] **Tree View**: `tree_view(nodes, render_fn)` - hierarchical collapsible list with expand/collapse, selection, indentation, a11y (Role::Tree/TreeItem)
- [x] **Color Picker**: `color_picker(color)` - HSL color space with hue/saturation/lightness bars, preview swatch, hex display, a11y (Role::Slider per channel)
- [x] **Toast**: `toast(message)` - notification bar with Info/Success/Warning/Error variants, accent bar, optional action button, a11y (Role::Alert)
- [x] **Theme Support**: `TabsTheme` and `ToastTheme` added to Theme trait, DefaultTheme, FrostedTheme, ObsidianTheme
- [x] **Golden Image Tests**: 13 new visual regression tests (tabs: 3, select: 3, toast: 2, tree: 2, color picker: 2)
- [x] **Unit Tests**: 50+ new tests across all widgets

## Phase 4: Builder Prerequisites (lumina-ui)
**Status**: Planned
**Goal**: Widgets and Lumina primitives needed before the builder can be built.

These items stay in lumina / lumina-ui because they are general-purpose:

- [ ] **Drag and Drop**: Internal drag-and-drop primitive (Lumina-level: events, hit-test, visual feedback)
- [ ] **Context Menus**: Right-click menus for general widget/tree operations (lumina-ui widget)

## Phase 5: UI Builder — `lumina-builder` (separate crate)
**Status**: Planned
**Repo**: `<workspace>/lumina-builder`
**Goal**: Ship the flagship application — a visual UI builder built entirely with Lumina UI.

The builder is a **separate application crate** (`lumina-builder`), not part of the lumina-ui widget library. It depends on `lumina` and `lumina-ui` but contains no general-purpose widget code. This keeps lumina-ui focused as a lean toolkit while the builder owns all editor-specific infrastructure.

### Builder Infrastructure (Phase 5a)
- [ ] **UI Description Format**: Serializable representation of a View tree (JSON/RON), round-trips to Lumina UI views
- [ ] **Property Inspector**: Typed property editors bound to the description format (color, number, enum, text, spacing)
- [ ] **Canvas**: Pannable/zoomable workspace for placing and arranging widgets
- [ ] **Code Export**: Template-based Rust code generation from the UI description

### Builder Application (Phase 5b)
- [ ] **Workspace**: Split-pane layout — widget palette, canvas, property inspector, tree view
- [ ] **Widget Palette**: Drag widgets from sidebar onto canvas
- [ ] **Live Preview**: Real-time rendering of the UI being designed (it IS Lumina UI rendering)
- [ ] **Debug Overlay Integration**: Toggle Lumina's animation curves, layout bounds, frame timing, accessibility tree
- [ ] **Save/Load**: Local project files using the UI description format
- [ ] **Code Export**: Generate clean, idiomatic Lumina UI Rust code from any design
- [ ] **Theme Switching**: Preview designs in Frosted/Obsidian/custom themes
- [ ] **Self-hosting**: The builder's own UI is defined in its description format and editable within itself

## Phase 6: Polish & Ecosystem
**Status**: Planned

- [ ] **Theme Presets**: Material Design 3, High Contrast (WCAG AAA)
- [ ] **Shadow Presets**: Standardized shadow levels
- [ ] **Shared Element Transitions**: Morphing widgets between views/routes

## Lumina Compositor Feature Status

### Recent Infrastructure Additions

| Feature | API | Notes |
|---------|-----|-------|
| Unified Event Handling | `ViewTree::handle_window_event()` | Handles pointer, scroll, keyboard, IME |
| Scroll Event Bubbling | `scrollable_view_at()`, `find_scrollable_ancestor()` | Events bubble to scrollable ancestors |
| Automatic Scale Factor | `Renderer::layout_view_tree()` | Auto-syncs scale factor to ViewTree |
| Keyboard Activation | `ViewTree::dispatch_click()` | Enter/Space triggers on_click handlers |
| Keyboard Pointer Type | `PointerType::Keyboard` | Distinguishes keyboard vs mouse clicks |

Features previously blocked on Lumina that are **now available**:

| Feature | Status | Notes |
|---------|--------|-------|
| Rich Text (`RichText`, `TextSpan`, `SpanStyle`) | ✅ Available | Full support for styled spans |
| Text Overflow (`Clip`, `Ellipsis`, `MiddleEllipsis`, `Wrap`) | ✅ Available | Via View API |
| Text Effects (`TextShadow`, `TextOutline`) | ✅ Available | Via View API |
| Interactive Styles | ✅ Available | `.hover_style()`, `.pressed_style()`, etc. |
| Transitions | ✅ Available | Spring-based with presets |
| Clipping / Scissor Rects | ✅ Available | Enables ScrollView content clipping |

### Native Text Parity (Complete) ✅

Lumina has achieved **complete native text editing parity** with 11 phases implemented:

| Feature | Status | Key APIs |
|---------|--------|----------|
| Hit-Testing & Coordinate Mapping | ✅ Complete | `hit_test()`, `get_cursor_pos()`, `TextCursor` |
| Selection Logic & Boundaries | ✅ Complete | `TextSelection`, `expand_selection()`, `SelectionGranularity` |
| Middle Truncation | ✅ Complete | `TextOverflow::MiddleEllipsis` (40/60 split) |
| Rich Text Primitives | ✅ Complete | `RichText`, `TextSpan`, `SpanStyle`, `TextBody` |
| Verification & Clipping | ✅ Complete | Scissor rect support, ScrollView integration |
| Vertical Cursor Movement | ✅ Complete | `cursor_up`, `cursor_down` with X affinity |
| Platform-Aware Shortcuts | ✅ Complete | `TextEditAction`, `match_text_edit_action()` |
| Clipboard Integration | ✅ Complete | `Clipboard`, `TextClipboard`, `EditableText`, HTML clipboard |
| IME Integration | ✅ Complete | `TextField`, `ImeEvent`, preedit rendering, CJK tested |
| Undo/Redo | ✅ Complete | `UndoManager`, `EditCommand`, auto-grouping, 500ms timeout |
| Text Accessibility | ✅ Complete | `TextAnnouncer`, AccessKit integration, ARIA support |

This means lumina-ui's **TextInput widget** can now be implemented as a thin wrapper around `lumina::text::TextField`, focusing on View composition and theme integration rather than text editing logic.

### Features Now Available in Lumina (Previously Pending)

| Feature | Status | Notes |
|---------|--------|-------|
| Tab Index | ✅ Available | `View::tab_index(i32)` - custom Tab order |
| Focus Groups | ✅ Available | `View::focus_group(str)` + `ViewTree::navigate_in_group()` |
| Focusability | ✅ Available | `View::focusable(bool)` - explicit control |
| Multiple ViewTrees | ✅ Available | `Frame::add_animated_view_tree()` for overlays |

### Previously Thought Pending (Now Available)

| Feature | Status | Notes |
|---------|--------|-------|
| Z-Ordering | ✅ Available | `Style::z_index(f32)` + ViewTree sorting |

---

**Note**: This plan supersedes the roadmap previously found in README.md.