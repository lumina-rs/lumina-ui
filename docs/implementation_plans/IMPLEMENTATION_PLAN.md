# Lumina UI Implementation Plan

This document outlines the development roadmap for **lumina-ui**, consolidating the original roadmap with the detailed "Gap Features" analysis. It serves as the central source of truth for feature planning and implementation status.

## Phase 1: Foundation ✅
**Status**: Complete

- [x] **View-based Architecture**: `lumina::View` integration
- [x] **Layout Helpers**: `vstack`, `hstack`, `zstack`, `spacer`, `divider`, `label`
- [x] **Basic Button**: Primary, Secondary, Ghost, Danger variants
- [x] **Focus System**: Basic focus ring support
- [x] **Frosted Theme**: Apple HIG colors
- [x] **Testing**: Visual regression testing — assertions and same-run reftests, no stored images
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
- [x] View API: `.text_overflow()`, `.wrap()`, `.max_lines()`, `.truncate()`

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

- [x] **`virtual_list` primitive**: `virtual_list(&state, items, row)` — a block-quantized `Computed` window inside a `component`; a scrolled pixel rebuilds nothing, a window shift rebuilds only the list's subtree. Fixed or per-item row extents.
- [x] **ListView widget**: `list_view(&state, items, render_fn)` on top of it — selection, keyboard model, activation
- [x] **Multi-selection**: Click, Cmd+click (toggle), Shift+click (range)
- [x] **Runner-driven scroll containers**: content and scrollbar thumbs translated at render time from a registry
- [x] **Keyboard navigation**: Arrow keys, Page Up/Down, Home/End, Cmd+A, Escape, Enter
- [x] **Theme support**: Dark/light mode with selection highlighting
- [x] **Demos**: `examples/list_demo.rs` (10,000 rows), `examples/virtual_list_demo.rs` (100,000 rows of mixed heights)
- [x] **Accessibility**: `Role::List` with item count label, `Role::ListItem` with position labels and `selected` state
- [x] **Golden image tests**: basic, selection, striped, dark, variable extents
- [x] **Scroll-to-index API**: `VirtualListState::scroll_to_index(index, animated)` for fixed and variable heights

### Phase 3.9: Builder-Critical Widgets ✅
**Goal**: Widgets required for the UI builder application.
**Status**: Complete

- [x] **Select**: `select(options, selected)` - trigger button with dropdown menu, theme support, a11y (Role::Menu)
- [x] **Tabs**: `tabs(labels, active)` - horizontal tab bar with active indicator, keyboard focus, a11y (Role::Tab)
- [x] **Tree View**: `tree_view(nodes, render_fn)` - hierarchical collapsible list with expand/collapse, selection, indentation, a11y (Role::Tree/TreeItem)
- [x] **Disclosure Group**: `disclosure_group(title, &expanded, body)` - header that shows/hides a section, lazy body, keyboard toggle, a11y (Role::DisclosureTriangle + expanded)
- [x] **Color Picker**: `color_picker(color)` - HSL color space with hue/saturation/lightness bars, preview swatch, hex display, a11y (Role::Slider per channel)
- [x] **Toast**: `toast(message)` - notification bar with Info/Success/Warning/Error variants, accent bar, optional action button, a11y (Role::Alert)
- [x] **Theme Support**: `TabsTheme` and `ToastTheme` added to Theme trait, DefaultTheme, FrostedTheme, ObsidianTheme
- [x] **Golden Image Tests**: 13 new visual regression tests (tabs: 3, select: 3, toast: 2, tree: 2, color picker: 2)
- [x] **Unit Tests**: 50+ new tests across all widgets

### Phase 3.10: Menu System ✅
**Status**: Complete
**Goal**: Standalone menu widget, menu bar, nested dropdowns, and context menus.

The existing `Dropdown` and `select()` cover single-level menus. A full menu system requires dedicated widgets and interaction logic for menu bars, cascading submenus, and keyboard-driven navigation — none of which exist today. The `select.rs` `build_menu()` function is essentially a vertical menu, but it's private and hardwired to Select's signals.

**Design principle:** `Menu` is a **standalone vertical widget** first — usable inline (sidebar nav, action list, settings panel) — that also works as content inside `Dropdown`, `MenuBar`, and context menus. It is not overlay-only.

**Menu Widget (standalone):**
- [x] `menu(items)` — vertical list of `MenuEntry`s, rendered directly in the view tree
- [x] Works in three contexts: inline (sidebar/nav), inside `Dropdown` overlays, inside context menus
- [x] Builder: `.selected(Option<usize>)`, `.selected_signal(&Signal)`, `.on_select(|idx|)`, `.theme()`, `.dark()`
- [x] Replaces `select.rs`'s private `build_menu()` — Select refactored to use `Menu` internally
- [x] `.close_signal(&Signal<bool>)` — closes menu on Escape/Left arrow/item activation
- [x] Theme support: `MenuTheme` on Theme trait (item height, hover color, shortcut text color, separator style, checkmark glyph, corner radius, highlight inset)
- [x] **Golden Image Tests**: 3 visual regression tests (menu_basic, menu_full, menu_dark)
- [x] **Unit Tests**: 51 tests covering all features including navigation helpers

**MenuItem Widget:**
- [x] `menu_item(label)` builder with: `.shortcut("⌘V")` right-aligned accelerator text, `.checked(bool)` checkmark prefix, `.disabled(bool)` grayed + non-interactive
- [x] `.submenu(items)` child menu with chevron indicator, Dropdown overlay, hover-to-open/close
- [x] `.icon(IconSource)` leading icon
- [x] `menu_separator()` divider between item groups
- [x] `menu_section(label)` — non-interactive section header for grouping items
- [x] Accessibility: `Role::Menu` container, `Role::MenuItem` with label, disabled state

**Keyboard Navigation:**
- [x] Enter/Space activates highlighted item (or focused item if no highlight)
- [x] Tab/Shift+Tab navigation between items (via focus group)
- [x] Up/Down arrow keys move highlighted index through items (skip separators and disabled items)
- [x] Right arrow opens submenu of highlighted item, Left arrow closes current submenu and returns to parent
- [x] Type-ahead: typing alphanumeric characters jumps to next matching item (case-insensitive, wraps around)
- [x] Escape closes innermost open menu (via close_signal)
- [x] When inside a `MenuBar`: Left/Right also moves between top-level menus (horizontal); Up/Down (vertical)

**Nested/Cascading Submenus:**
- [x] Submenu anchored to parent item at `Alignment::EndTop` with auto-flip
- [x] Hover-to-open: parent item on_mouse_enter opens submenu
- [x] Hover coordination: shared signals prevent premature close when moving between parent and submenu
- [x] Parent menu stays open while any child submenu is open (dismiss_on_outside=true per submenu)
- [x] Chevron indicator ("›") on items with `.submenu()`
- [x] Arbitrary nesting depth (recursive Menu building)
- [x] Submenus receive close_signal for Left arrow / Escape keyboard dismissal

**Hover Delays:**
- [x] Hover-to-open with delay (~200ms) to prevent flicker
- [x] Hover-to-close with delay (~300ms) with safe-zone check
- Uses Lumina's `TimerHandle` API (`schedule`/`cancel`). Ambient timer via `lumina_ui::set_timer()` — all menus pick it up automatically. Also works with explicit `.timer(handle)` per-widget.

**MenuBar Widget:**
- [x] `menu_bar(menus)` — arranges menu titles with click-to-open dropdowns
- [x] `.direction(Axis)` — `Horizontal` (default, top-of-window) or `Vertical` (sidebar-style, left/right edge)
- [x] Click a title to open its dropdown; hover/move across titles to switch without re-clicking ("armed" state)
- [x] Escape or click-outside closes the bar and all open menus
- [x] Keyboard: axis-primary arrows move between menu titles when a menu is open (Left/Right for horizontal, Up/Down for vertical)
- [x] Submenu direction adapts to bar orientation — horizontal bar opens dropdowns below; vertical bar opens dropdowns to the right
- [x] Each dropdown menu gets persistent highlighted signal and close_signal
- [x] Theme support: `MenuBarTheme` (background, title padding, active title highlight, orientation-specific spacing)

**Context Menus: ✅**
- [x] `ContextMenu` builder: `.trigger(view).items(entries).build()` wires `View::on_context_menu` to show a `Menu` overlay at click coordinates
- [x] Reuses `Menu`, `MenuItem`, and submenu infrastructure; `.items()` auto-wires `close_signal`
- [x] Positioned at click coordinates using zero-size anchor with viewport clamping and auto-flip
- [x] `.content()` escape hatch for custom (non-Menu) content

### Phase 3.11: Icons & Images ✅
**Status**: Complete
**Goal**: First-class icon and image support — the foundation for icon buttons, menu icons, tree view icons, toolbars, and any UI with visual assets.

**Lumina prerequisites (renderer-level):**
- [x] `View::image(TextureId)` — display a texture as a View's content with aspect-ratio options
- [x] `Renderer::load_svg_texture()` — rasterize SVG to texture at a given size (via `resvg`, behind `svg` feature)
- [x] `Renderer::load_png()` — load PNG from in-memory bytes
- [x] `Renderer::rerasterize_svg()` — re-rasterize on DPI change or size change
- [x] DPI-aware rendering — `load_svg_texture()` accepts `scale_factor` parameter
- [x] `Renderer::load_image(bytes)` — load any image format from in-memory bytes (PNG, JPEG, BMP, etc.)
- [x] `Renderer::load_image_file(path)` — convenience for loading from disk

**lumina-ui Image widget:**
- [x] `image(texture_id)` — builder pattern widget wrapping `View::image()`
- [x] Builder: `.fit(ImageFit::Contain | Cover | Fill | ScaleDown)`, `.tint(Color)`, `.alt(label)` for accessibility
- [x] Accessibility: `Role::Image` with `.alt()` as label
- [x] `Image::from_bytes(renderer, bytes, label)` — loads image and creates widget via Renderer

**lumina-ui Icon widget:**
- [x] `icon(source)` — small image widget for UI icons
- [x] `IconSource` enum: `Glyph(char)`, `Svg(&'static [u8])`, `Texture(TextureId)`
- [x] Builder: `.size(f32)`, `.color(Color)`, `.theme()`
- [x] `icon_button(source, label)` — icon with hover/press feedback, a11y label
- [x] Refactor widget chrome (toast dismiss, select chevron, tree arrows, menu checkmark/chevron) to use `icon(IconSource)` with SVG texture support

**Built-in SVG icons (`src/icons/`):**
- [x] `WidgetIcons` — pre-loaded textures for standard widget chrome icons
- [x] `WidgetIcons::load(renderer, size)` — rasterizes SVGs in white (tinted at render time via template rendering)
- [x] SVG files: `chevron_down`, `chevron_right`, `close`, `checkmark`, `disclosure_right`, `disclosure_down`
- [x] Widget integration: `.icons(WidgetIcons)` builder method on Select, Toast, Menu, TreeView
- [x] Template rendering: `image_template()` uses texture alpha as stencil for fill color — single texture set works with all themes

**Icon set support:**
- [x] `IconSet` trait — `fn get(&self, name: &str) -> Option<IconSource>` for named icon lookup
- [x] `EmbeddedIconSet` — compile-time embedded SVGs via `include_bytes!`, registered by name, loaded via `load(&mut Renderer)`
- [x] `svg` feature flag in lumina-ui forwarding to `lumina/svg`
- [x] Documentation in `icon.rs` module docs showing how to integrate Material Icons, Lucide, etc. via `EmbeddedIconSet`

**Integration with existing widgets:**
- [x] `MenuItem::icon(IconSource)` — leading icon in menu items
- [x] `Button::icon(IconSource)` — leading or trailing icon alongside label
- [x] `TreeView::node_icon(fn)` — per-node icon callback for file/folder icons
- [x] `MenuBar` vertical mode with `IconSource` titles instead of text

### Phase 3.12: Missing Core Widgets ✅
**Status**: Complete
**Goal**: Essential form controls and feedback widgets that block real application development.

**Toggle/Switch:**
- [x] `toggle(enabled, label)` — inline switch with animated knob, track color change on toggle
- [x] Builder: `.disabled(bool)`, `.theme()`, `.on_change()`
- [x] Theme support: `ToggleTheme` (track width/height, knob size, on/off colors, transition)
- [x] Accessibility: `Role::Checkbox` (semantic switch), label, disabled state

**Radio Group:**
- [x] `radio_group(options, selected)` — vertical or horizontal list of mutually exclusive options
- [x] `radio_button(label, selected)` — individual radio button (circle with filled dot)
- [x] Builder: `.horizontal()`, `.disabled(bool)`, `.on_change()`
- [x] Theme support: `RadioTheme` (circle size, dot size, colors, gap between options)
- [x] Accessibility: `Role::Group` container with `Role::Radio` items

**Progress Indicator:**
- [x] `progress_bar(value)` — determinate horizontal bar (0.0–1.0), animated fill
- [x] `spinner()` — indeterminate circular loading indicator (8-dot rotating pattern)
- [x] Builder: `.label(text)`, `.theme()`, `.size(f32)` (spinner diameter)
- [x] Theme support: `ProgressTheme` (bar height, corner radius, fill color, track color, spinner stroke width)
- [x] Accessibility: `Role::ProgressBar` for determinate, `Role::Image` + "Loading" label for spinner

**Multi-line Text Area:**
- [x] `text_area(state)` — multi-line text input reusing `TextFieldState`, per-line rendering
- [x] Builder: `.rows(usize)` visible rows, `.max_rows(usize)`, `.placeholder()`, `.disabled()`
- [x] `.resizable(&Signal<Option<f32>>)` — corner grip drags the height; the signal persists the user's choice
- [x] Vertical scrolling when content exceeds visible area (cursor-following scroll)
- [x] Logical line cursor movement (Up/Down arrows between `\n`-separated lines)
- [x] Enter inserts newline, Tab inserts 4 spaces
- [x] Full edit action dispatch (selection, clipboard, undo/redo)
- [x] Accessibility: `Role::TextField` with label

**Number Input / Stepper:**
- [x] `number_input(value)` — `Signal<f32>` bound widget with +/− stepper buttons
- [x] Builder: `.range(min, max)`, `.step(f32)`, `.precision(usize)` decimal places, `.disabled(bool)`
- [x] Keyboard: Up/Down arrows to increment/decrement
- [x] Theme support: reuses `TextInputTheme` for styling
- [x] Accessibility: `Role::Slider` with value label

**Unit Tests**: 38 new tests (TextArea: 22, NumberInput: 16), 444 total passing

### Phase 3.13: Compound Widgets
**Status**: In Progress
**Goal**: Higher-level widgets for application-grade layouts and data display.

**Split View / Resizable Panes: ✅**
- [x] `split_view(left, right)` — two panes with a draggable divider
- [x] Builder: `.direction(SplitDirection)` / `.vertical()` horizontal or vertical split, `.ratio(&Signal)` / `.initial_ratio(f32)`, `.min_size(f32)` per pane, `.collapsible(bool)` double-click divider to collapse
- [x] Divider drag with live resize, cursor changes to `ColResize`/`RowResize`
- [x] Pixel-perfect drag via Lumina's `parent_width`/`parent_height` on `PointerEvent` (no estimation)
- [x] Divider owns interaction: hover/pressed styles, `buttons_down` guard for clean release
- [x] Panes have normal `pointer_events` — content is fully interactive
- [x] Theme support: `SplitViewTheme` (divider width, divider color, hover/drag colors, handle style)
- [x] Nestable — split views inside split views for multi-pane layouts (demo: vertical inside horizontal)
- [x] Accessibility: `Role::Slider` on divider, `Role::Group` on container
- [x] **Golden Image Tests**: 3 visual regression tests (split_basic, split_vertical, split_dark)
- [x] **Unit Tests**: 14 tests

**Table / Data Grid: ✅**
- [x] `table(columns, rows, render_cell)` — multi-column data display with builder pattern
- [x] Column definition: `TableColumn::new(header, width)` with `.resizable(bool)`, `.sortable(bool)`, `.min_width(f32)`, `.max_width(f32)`
- [x] Fixed header row with opaque background that stays visible during vertical scroll
- [x] Column resize by dragging header borders (split_view-style pointer capture, `.column_widths(&Signal)` for persistence)
- [x] Sort indicator (SVG chevron icons) in headers, `.on_sort()` callback, click toggles Ascending/Descending
- [x] Row selection (single, Cmd+click toggle, Shift+click range — reuses `SelectionState` from ListView)
- [x] Virtualized rows for large datasets (strict viewport-bounded rendering, reuses `ScrollState` with `Clamp` overscroll)
- [x] Keyboard navigation: Up/Down/Home/End/PageUp/PageDown, Cmd+A select all, Escape clear selection, auto-scroll to focused row
- [x] Theme support: `TableTheme` (header background, header text color, cell padding, row stripe, border style, resize handle, sort indicator)
- [x] Accessibility: header cells as `Role::Heading { level: 2 }`, row containers as `Role::Group` with position labels
- [x] SVG sort icons: `sort_asc.svg`, `sort_desc.svg` added to `WidgetIcons` (glyph fallback when icons not loaded)
- [x] **Golden Image Tests**: 4 visual regression tests (table_basic, table_with_selection, table_sorted, table_dark)
- [x] **Unit Tests**: 18 tests covering builder, themes, virtualization, selection, sort

**Dialog: ✅**
- [x] `confirm_dialog(title, message)` — panel with Cancel/Confirm buttons, wrappable in `Modal` for overlay behavior
- [x] `alert_dialog(title, message)` — panel with single OK button
- [x] `input_dialog(title, prompt, state)` — panel with text input and Cancel/Confirm
- [x] Builder: `.confirm_label(str)`, `.cancel_label(str)`, `.ok_label(str)`, `.danger(bool)` destructive confirm style
- [x] Standardized title/body/actions layout, text wrapping, theme-driven `ButtonOrder` (ConfirmTrailing/ConfirmLeading/Stacked)
- [x] Theme support: `DialogTheme` (width, padding, title size, section gap, corner radius, shadow), reuses `ButtonTheme` via ambient `ThemeContext`
- [x] Accessibility: `Role::Dialog` with title as label
- [x] **Golden Image Tests**: 5 visual regression tests (dialog_confirm, dialog_confirm_danger, dialog_alert, dialog_input, dialog_dark)
- [x] **Unit Tests**: 12 tests covering all dialog kinds, themes, callbacks, button orders

## Phase 4: Builder Prerequisites (lumina-ui) ✅
**Status**: Complete
**Goal**: Widgets and Lumina primitives needed before the builder can be built.

These items stay in lumina / lumina-ui because they are general-purpose:

**Drag and Drop** (Lumina-level primitive + lumina-ui convenience layer):

Lumina prerequisites (engine-level — `<workspace>/lumina`): **✅ Complete**
- [x] `DragInteraction` state machine: `Idle → Threshold → Dragging → Dropped/Cancelled`
  - Encapsulates drag threshold detection (5px default, configurable via `View::drag_threshold()`)
  - Manages pointer capture lifecycle (`ConsumeAndCapture` → `Release`) automatically
  - Cursor management: auto-switches `Grabbing` / `NoDrop` based on drop target validity via `InteractionContext::cursor_override`
  - Escape-to-cancel: intercepts `Key::Escape` during drag and transitions to `Cancelled` state
  - Drop target discovery: calls `interactive_view_at(x, y)` during drag to find targets, checks `DragConfig` for `DropTarget` registration
  - Fires lifecycle callbacks: `on_drag_start`, `on_drag_enter`, `on_drag_leave`, `on_drop(DragData, x, y)`
  - Drag state preserved across `ViewTree::set_root()` rebuilds via ViewId key remapping
- [x] `View::draggable(DragData)` — marks a view as a drag source with typed payload (`DragData` uses `Rc<dyn Any>` for cheap cloning)
- [x] `View::drop_target(accepts)` — registers a view as a drop zone via dedicated `DragConfig` field, with `accepts::<T>()` type predicate
- [x] Drop target feedback: auto-applies `drag_over_style` (StyleOverride) to valid targets during drag via `InteractionContext::drag_over` state, applied in `compute_effective_style()`
- [x] OS file drop types renamed for clarity: `FileDropHandler`, `FileDropState` (was `DragDropHandler`, `DragState`)
- [x] `ViewTree::drag_position()` — returns `Option<[f32; 2]>` with current pointer position during active drag
- [x] 67 tests (unit + integration), `examples/layout/drag_demo.rs`

lumina-ui integration: **✅ Complete**
- [x] `Draggable` builder — `draggable(content, data)` wraps a view with drag source behavior, theme-driven hover/pressed overlays, preserves content style
  - Builder: `.threshold(f32)`, `.on_start(fn)`, `.theme()`, `.dark()`
- [x] `DropZone` builder — `drop_zone(content)` wraps a view with drop target registration + theme-driven highlight (border, background tint, glow)
  - Builder: `.accepts::<T>()`, `.accepts_fn(fn)`, `.on_drop(fn)`, `.on_enter(fn)`, `.on_leave(fn)`, `.highlight_style(StyleOverride)`, `.theme()`, `.dark()`
- [x] `DragPreview` — absolutely-positioned floating view that tracks cursor position during drag, positioned via `Signal<Option<[f32; 2]>>`
  - Builder: `drag_preview(&signal)`, `.content(view)`, `.offset(x, y)`, `.theme()`, `.dark()`
  - Position signal driven by `AppBuilder::on_frame` + `ViewTree::drag_position()` (pointer_move is consumed by Lumina's drag system, so signal-from-callback approach doesn't work)
- [x] `DragTheme` — theme configuration: `preview_opacity`, `drop_highlight_color`, `drop_highlight_border_width`, `drop_highlight_background_alpha`, `drop_highlight_glow`, `invalid_indicator_color`, `source_drag_scale`, `source_drag_opacity`
  - Default impl on `Theme` trait — all themes inherit, `Option<Color>` fields fall back to base theme colors
- [x] `AppBuilder::on_frame(fn(&ViewTree))` — per-frame callback with read-only ViewTree access, for querying transient state like drag position
- [x] **Golden Image Tests**: 4 visual regression tests (drag_sources, drop_zones, drag_and_drop_full, drag_dark)
- [x] **Unit Tests**: 24 tests covering builders, themes, From trait
- [x] **Demo**: `examples/drag_demo.rs` — colored cards dragged into slots, ghost preview at cursor, dark/light mode, reset

## Phase 4.5: Navigation & Presentation Runtime (lumina-ui) ✅
**Status**: Complete (lumina-ui slice), including animated screen transitions on the lumina `ScreenTransition` primitive
**Goal**: A route-driven screen stack and presentation overlays — the navigation runtime that both hand-written apps and the lumina-builder code generator target instead of hand-rolling a stack + overlay scaffolding. Design of record: `docs/completed/NAVIGATION_PLAN.md`.

**Navigation model** (`src/nav/`): **✅ Complete**
- [x] `NavPath<R>` — reactive history of `NavEntry { route, id }` with stable per-push identity (same route twice = distinct entries): `push` / `pop` / `pop_to` / `pop_to_where` / `pop_to_root` / `replace_top` / `set_root` / `from` / `top` (→ `Option<R>`, panic-free) / `depth` / `can_pop` / `routes` / `signal`
- [x] `EntryScope` — per-entry signal store keyed to entry identity; survives rebuilds while on the stack, dropped on pop (substrate for the result channel + back-state retention)
- [x] Typed result channel — `push_for_result` / `pop_with` (type-erased + downcast; wrong type is a debug-assert / release no-op, never a panic; a plain pop expires the pending callback)
- [x] Pop guard — `block_pop` + `on_pop_blocked` catch every pop source (back / programmatic / system back) through one path; `PopAttempt::proceed` performs the held pop; `pop_with` bypasses the guard (explicit completion)

**NavigationStack** (`src/nav/stack.rs`): **✅ Complete**
- [x] `NavigationStack::new(&path).destination(|route, &EntryScope| -> View).build()` — renders the top route as live main-tree content
- [x] Per-screen widget-key isolation: each screen wrapped in `component("nav-entry-{id}")`, so widgets on different screens never share interaction state and returning restores it
- [x] `on_appear` / `on_disappear` fire once per committed navigation; a11y focus moves to the labeled screen container on navigate (the screen-change announcement)
- [x] `NavTransition { SlidePush, Fade, None, Custom }` + `transition_for(from, to)` — animates over the live screen via the lumina `ScreenTransition` primitive (Model B: live content is continuous, snapshots composite on top); reduced motion collapses to instant. Design of record: `NAVIGATION_PLAN.md` → "Animated transitions (as built)"

**Presentation layer** (`src/overlay/`): **✅ Complete**
- [x] `Presentation { Modal, Sheet, Drawer, Fullscreen }` + `Detent` (Medium/Large) + logical `DrawerEdge` (Leading/Trailing/Top/Bottom; resolves LTR today, flips for RTL when the engine exposes resolved direction)
- [x] `Presented` headless builder + `PresentExt` view modifiers (`.sheet` / `.drawer` / `.fullscreen_cover` / `.modal`); carriers ride as zero-size children so `.sheet().drawer()` composition is layout-neutral
- [x] `Modal` folded into `Presentation::Modal` — `ModalRegistration` / `OverlayRegistration::Modal` removed; one resolver code path
- [x] `resolve_presentation` maps each style to one `OverlayLayer` (anchor, backdrop, entry slide/fade); entry animates, exit is instant (deferred)
- [x] Dismissal — backdrop tap + programmatic + Escape. `StandardResolver::handle_escape` (engine `OverlayResolver::handle_escape` hook) honors `dismiss_on_escape`; the app runner skips a global Escape shortcut when an overlay will consume the key, so overlay dismissal composes with an app-level Escape (back/quit) with zero app wiring

**Tests / demo / docs**: **✅ Complete**
- [x] **Unit Tests**: 48 (25 navigation: NavPath / EntryScope / result channel / pop guard / NavigationStack lifecycle; 17 presentation: resolver anchoring / Escape dismissal / builders; 6 screen-transition: `NavTransition`→style mapping, reduced-motion collapse, direction derivation, pending-state, and the resolver begin→keep→clear completion handshake)
- [x] **Golden Image Tests**: `navigation_screen`, `navigation_screen_dark` (header + body, light/dark)
- [x] **Demo**: `examples/navigation_demo.rs` — Library → Item → Settings, bottom sheet + leading drawer + pop-guard-driven discard modal, per-entry scoped tap count
- [x] **Doc**: `docs/completed/NAVIGATION_PLAN.md` status updated to implemented

**Animated transitions** (on the lumina `ScreenTransition` primitive — `<workspace>/lumina/docs/implementation_plans/SCREEN_TRANSITION_PLAN.md`): **✅ Complete**
- [x] Animated `SlidePush` / `Fade` / `Custom` screen transitions, composited over the live screen; reduced motion → instant
- [x] App-runner tick + force-frame after begin; resolver begin→keep→clear completion handshake; clean interruption (fresh id replaces the in-flight transition)

**Follow-ups** (landed after the initial slice):
- [x] Interactive swipe-back gesture; sheet / drawer swipe-to-dismiss — on lumina's gesture→spring primitive (`<workspace>/lumina/docs/completed/INTERACTIVE_GESTURE_TRANSITION_PLAN.md`): `NavigationStack::back_swipe_edge_width`, `Presentation` swipe-to-dismiss, drawer edge-swipe-to-open
- [x] Exit animations for resolver-driven overlays — engine generalized its `is_closing` exit lifecycle to resolver layers (route 1); reduced motion snaps both ways (`<workspace>/lumina/docs/implementation_plans/OVERLAY_EXIT_ANIMATION_PLAN.md`)

## Phase 5: Polish & Ecosystem
**Status**: Planned
**Goal**: Production readiness — accessibility, missing application-level widgets, transitions, and theme coverage.

### Phase 5.1: High Contrast Theme (WCAG AAA)
**Goal**: Fully accessible theme for users with low vision.

- [x] `HighContrastTheme` — 7:1 contrast ratios (WCAG AAA), thicker borders (2px minimum), no transparency/blur
- [x] All widget sub-themes tuned: bold focus rings (3px), high-contrast selection, visible disabled states
- [x] `ThemeContext::high_contrast()` convenience constructor
- [ ] Forced-color-mode detection: `ColorScheme::HighContrast` variant, `ThemeContext::from_color_scheme()` support
- [x] Golden image tests for all widget categories in high contrast (7 scenes: buttons, form controls, inputs, tabs/progress, panel, menu, dialog)
- [ ] Demo: `examples/high_contrast_demo.rs` (deferred — the visual tests cover the theme)

**Lumina prerequisite (deferred):** `ColorScheme` in Lumina currently only has `Light` and `Dark` variants. A full high-contrast story requires:
- `ColorScheme::HighContrastLight` and `ColorScheme::HighContrastDark` variants added to Lumina's `ColorScheme` enum (in `src/platform/mod.rs`, `src/platform/desktop/preferences.rs`, `src/web/preferences.rs`)
- OS-level detection: `prefers-contrast: more` on web (CSS media query), `SystemParametersInfo(SPI_GETHIGHCONTRAST)` on Windows, `NSWorkspace.accessibilityDisplayShouldIncreaseContrast` on macOS
- `ThemeContext::from_color_scheme()` extended to handle the new variants with a `HighContrastTheme` (light) and a future `HighContrastDarkTheme` (dark) pair
- A dark variant of `HighContrastTheme` (e.g., `HighContrastDarkTheme` — white/yellow text on black background, Windows High Contrast Black style)

### Phase 5.2: Shadow & Elevation Presets ✅
**Goal**: Standardized shadow levels for consistent depth across widgets.
**Status**: Complete

- [x] `ShadowLevel` enum: `None`, `Xs`, `Sm`, `Md`, `Lg`, `Xl`
- [x] `ShadowPreset` struct with `softness`, `color`, `offset` fields
- [x] `Theme::shadow_preset(ShadowLevel)` method with default implementation
- [x] Theme-driven shadow palette — Frosted (subtle), Obsidian (deeper), HighContrast (none)
- [x] Normalized hardcoded shadow offsets in menu and toast (was `[0.0, 4.0]`, now computed from softness)
- [ ] `Style::shadow_level(ShadowLevel)` convenience method on Lumina's Style (deferred — requires Lumina change)

### Phase 5.3: Application Shell Widgets ✅
**Status**: Complete
**Goal**: Widgets for application-level chrome that most desktop/web apps need.

**Toolbar: ✅**
- [x] `toolbar(items)` — horizontal bar with icon buttons (`IconSource::Texture`), text buttons, separators, spacers
- [x] `ToolbarItem::icon(source, label, on_click)`, `ToolbarItem::text(label, on_click)`, `Separator`, `Spacer`
- [x] Bottom border via `Style::border_bottom()`, disabled state support
- [x] Theme support: `ToolbarTheme` (background, height, icon size, separator color, item gap)
- [x] Golden image test with real SVG icons from `WidgetIcons`
- [x] Unit tests: 5

**Breadcrumb: ✅**
- [x] `breadcrumb(segments)` — clickable path trail with separator glyphs
- [x] Builder: `.separator(str)`, `.on_navigate(fn(index))`, `.truncate(max_visible)`
- [x] Truncation: first segment + "…" + tail segments
- [x] Accessibility: `Role::Navigation` with `Role::Link` items
- [x] Golden image tests: 2 (basic, truncated)
- [x] Unit tests: 5

**Status Bar: ✅**
- [x] `status_bar()` — bottom bar with left/center/right sections
- [x] Builder: `.left(views)`, `.center(views)`, `.right(views)`
- [x] Top border, three-column flex layout
- [x] Theme support: `StatusBarTheme` (background, text color, height, border)
- [x] Golden image test: 1
- [x] Unit tests: 3

**Badge / Chip: ✅**
- [x] `badge(text)` — small inline pill label (notification count, status tag)
- [x] Builder: `.variant(Default|Info|Success|Warning|Error)`, `.theme()`, `.dark()`
- [x] `chip(label)` — interactive tag for filters/selections, `.selected(bool)`, `.on_click()`, `.removable(on_remove)`
- [x] Theme support: `BadgeTheme` (badge + chip sizing, shared struct)
- [x] Golden image tests: 2 (badge variants, chip states)
- [x] Unit tests: 6

### Phase 5.4: Shared Element Transitions ✅
**Status**: Complete
**Goal**: Hero animations that morph a widget between two states or positions.

Lumina prerequisites (shipped in lumina, `SHARED_ELEMENT_TRANSITION_PLAN.md`):
- [x] Element identity tracking across `ViewTree::set_root()` rebuilds (match by key)
- [x] `View::transition_id(str)` — marks a view for shared-element matching
- [x] Snapshot captured before rebuild: bounds, style, frozen content fragment
- [x] Interpolation engine: lerp position, size, corner radius, opacity, background between old and new state
- [x] Transition renders in a dedicated z-band (`[900, 1000)`) for the animation window

lumina-ui integration (`src/shared_transition.rs`):
- [x] `SharedTransition` builder — `.duration(f32)`, `.curve(Transition)`, `.on_complete(fn)`.
  `curve` takes lumina's `Transition` presets directly (the vocabulary every other
  lumina-ui animation API already uses) rather than a parallel `TransitionCurve` enum;
  `.duration` remaps the curve's speed (response = duration / 3) keeping its damping.
  `.transition()` exposes the mapped engine spring for direct-`ViewTree` consumers.
- [x] Route-level API: `transition_group(transition, swap)` — arms matching, then runs
  the state change that triggers the rebuild (in the reactive model the runner owns
  `set_root`, so the API wraps the *swap*, not the two views). `NavigationStack`
  routes need nothing: `begin_screen_transition` auto-matches tagged views.
- [x] App-runner wiring: arm before `set_root`, `update_shared_transition(dt)` tick,
  post-layout completed→`on_complete`→clear handshake (screen-synced slots left to
  `clear_screen_transition`)
- [x] Demo: `examples/shared_transition_demo.rs` — card expanding into detail view
- [x] Golden image tests: 2 (`shared_transition_midflight`, `shared_transition_settled`)
- [x] Unit tests: 10 (builder mapping, ambient arm, lifecycle handshake, superseding)

### Phase 5.5: Keyboard Shortcut Display ✅
**Status**: Complete
**Goal**: Discoverable keyboard shortcuts for power users.

- [x] `shortcut_label(&Shortcut)` — renders Lumina's `Shortcut::display()` as themed inline view
- [x] Platform-aware rendering: ⌘⇧K on macOS, Ctrl+Shift+K on Windows/Linux
- [x] `shortcut_overlay(&ShortcutRegistry)` — dialog panel showing all registered shortcuts with action names
- [x] `ShortcutTheme` on Theme trait (font size, text color, overlay dimensions)
- [x] Golden image tests: 2 (inline labels, overlay panel)
- [x] Unit tests: 5
- [ ] Integration with `AppBuilder::shortcut()` registry for automatic discovery (deferred)
  - **AppBuilder API change** (`src/app.rs`): change `shortcut(KeyCode, handler)` → `shortcut(Shortcut, &str, handler)` storing Lumina `Shortcut` + action name + handler; rewrite keyboard matching block (~20 lines) to use `Shortcut::matches()` with modifier state; expose registry via `AppContext::shortcuts()`
  - **40 callsites in 11 example files** need updating (all within lumina-ui): `widgets_demo` (12), `list_demo` (6), `effects_showcase` (5), `scroll_demo` (3), `overlay_demo` (3), `select_demo` (3), `drag_demo` (2), `menu_demo` (2), `form_demo` (2), `horizontal_scroll_demo` (1), `scroll_quads_demo` (1)
  - **No external repo impact**: lumina-builder and lumina-devtools have zero callsites
  - **Optional**: `MenuItem::shortcut()` could additionally accept `&Shortcut` for auto-display (the string API has ~60 callsites across menu.rs tests/docs/examples and would remain as-is)

### Phase 5.6: Tooltip Enhancements ✅
**Status**: Complete
**Goal**: Rich tooltip content beyond plain text.

- [x] `TooltipTheme` on Theme trait (background, text color, font size, padding, corner radius, shadow level, border, arrow size)
- [x] Refactored `create_tooltip_text_view()` from hardcoded frosted palette to theme-driven
- [x] `Tooltip::rich(|| view)` — arbitrary view content in tooltips (alias for `custom()`)
- [x] `Tooltip::interactive(true)` — tooltip stays open with 300ms grace period when cursor leaves trigger, blocks pointer so tooltip receives hover events
- [x] `Tooltip::delay_group(name)` — hovering between triggers in the same group skips the show delay (armed-hover behavior, like menu bars)
- [x] `TooltipRegistration` extended with `interactive` and `delay_group` fields
- [x] `StandardResolver` updated with delay group state tracking and interactive grace period
- [ ] Arrow/pointer on tooltip pointing to anchor (deferred — requires triangle shape rendering or SVG arrow asset)

### Phase 5.7: Typography Ramp ✅
**Goal**: A per-theme type ramp so picking a theme sets typography along with color, shape, depth, and motion. Design of record: `docs/completed/TYPOGRAPHY_RAMP_PLAN.md`.
**Status**: Complete

- [x] **`TextTier`** — ten role tiers: display, title, subtitle, heading, subheading, body, control, callout, caption, footnote
- [x] **`TypeRamp` on `TypeScale`** — a `TextTierStyle` (size, weight role, line-height ratio, tracking, density step) per tier; `with` / `with_size` for one-tier overrides
- [x] **`Theme::text_style(tier)`** → `TextStyle`; `StyledText::typography` applies it to a `View`
- [x] **`Density.text: TextDensity`** — compact / standard / comfortable, stepped per tier; display, title, subtitle, footnote pinned
- [x] **Widget themes reference tiers** — `font_size` literals replaced by `TextTier` fields across 13 structs; `Theme::font_size/heading_size/small_size` and `LabelTheme` sizes removed
- [x] **`Label::tier`** — presets are tiers; bare `label()` is body text; `.font_size()` after a preset keeps the tier's leading ratio
- [x] **Per-theme ramps** — Aqua (13px), Vista (12px), Solstice (13px, tight tracking), Ember (looser leading)
- [x] **Goldens** — `typography_ramp`, `typography_ramp_compact`, `typography_{aqua,vista,ember,solstice}`; suite re-curated for the shaped leading
- [x] **Demo** — Typography section in `widgets_demo`

### Phase 5.8: Theme Timing
**Goal**: A theme controls its delays, and describes motion in one place instead of two. Design of record: `docs/completed/THEME_TIMING_PLAN.md`; findings in `docs/analyses/ANIMATION_TIMING_AUDIT.md`.
**Status**: Complete

- [x] **Split `ThemeAnimation`** — `ThemeTiming` carries `fast`/`normal`/`slow` plus `tooltip_delay`, all `Duration`; `spring_stiffness`/`spring_damping` go, since `MotionProfile` already describes that spring in the parameterisation the runner uses
- [x] **Submenu delays from the theme** — `normal` for hover-to-open, `slow` for hover-to-close, snapshotted in `MenuThemeColors::from_theme`
- [x] **Tooltip delay from the theme** — taken in the `Tooltip` constructors, since a `Default` impl cannot read the ambient theme without surprising callers
- [x] **Settle `MotionProfile::continuous_press` / `interruptible`** — both deleted: lumina's springs retarget in flight, so `interruptible: true` is unconditional, and nothing in the toolkit repeats on press-and-hold, which is a widget decision rather than a theme personality
- [x] **Guide** — `DESIGN_GUIDE.md` motion section describes the profile; a timing section describes the delays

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