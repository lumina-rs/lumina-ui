# Claude Code Context for Lumina UI

This file provides context for AI assistants working on the Lumina UI project. Keep this file updated as the project evolves.

## Project Overview

**Lumina UI** is a production-ready UI widget library built on the [Lumina](https://github.com/example/lumina) compositor. While Lumina handles GPU rendering, text shaping, layout, and effects, this crate provides the interactive components that make up complete user interfaces.

### Core Mission

To provide **native-quality UI widgets for Rust** that:
- Match or exceed the quality of platform-native toolkits (SwiftUI, UIKit)
- Work correctly for all users, including those using assistive technology
- Support international users with proper IME and text handling
- Deliver smooth 120fps+ performance on modern hardware

### Standing on Shoulders

This project exists because of the pioneering work of others in the Rust GUI ecosystem:

- **egui** showed that immediate-mode GUI could be productive and ergonomic in Rust
- **iced** demonstrated that Elm-style architecture could produce beautiful, maintainable UI code
- **Druid/Xilem** pushed forward the research on reactive GUI in Rust
- **Slint** proved that declarative UI with native performance was achievable
- **AccessKit** made cross-platform accessibility possible (we use it directly)
- **cosmic-text** and **fontdue** solved text shaping and rendering (Lumina builds on cosmic-text)
- **winit** handles the unglamorous but essential work of cross-platform windowing
- **wgpu** abstracts GPU APIs so we can focus on rendering, not driver quirks

We're not here because others failed—we're here because they succeeded in teaching us what's possible. Lumina UI focuses on a specific niche (accessibility, internationalization, native feel) where we believe we can contribute.

### Project Philosophy: User-Centered Development

**Lumina UI exists to serve users.**

Like all good software, the goal is creating something that genuinely improves people's lives. We try to keep real users in mind with every decision:

**Core Values:**

1. **Accessibility Is Respect**: Screen reader support isn't a feature—it's basic respect for users who are blind or have low vision. If a widget doesn't work with VoiceOver/NVDA/Narrator, we consider it incomplete.

2. **International Users Matter**: 1.5 billion people use CJK input methods. IME support is essential. Text that breaks on non-ASCII characters needs fixing.

3. **Performance Is Kindness**: Laggy UI wastes people's time. Smooth 60fps is the minimum; 120fps is the target for those with high-refresh displays.

4. **Simplicity Serves Users**: Complex APIs can lead to buggy apps. We aim for APIs where the right thing is easy and the wrong thing is hard.

5. **Predictability Builds Trust**: Consistent, platform-appropriate responses build the subconscious trust that makes software feel "native."

These aren't unique insights—every GUI toolkit shares these goals. We're just being explicit about our priorities so contributors understand what we optimize for.

### Relationship to Lumina

```
┌─────────────────────────────────────────────────────────┐
│                   User Application                       │
├─────────────────────────────────────────────────────────┤
│                   lumina-ui                         │
│   Button, TextInput, Slider, List, Panel, ScrollView    │
├─────────────────────────────────────────────────────────┤
│                       lumina                             │
│   Compositor · SDF Renderer · Text · Layout · Signals   │
├─────────────────────────────────────────────────────────┤
│                        wgpu                              │
│              Vulkan · Metal · DX12 · WebGPU             │
└─────────────────────────────────────────────────────────┘
```

Lumina provides: QuadInstance, TextInstance, Color, Signal, Effect, Computed, AccessibilityAttrs, spring physics, layout via Taffy.

Lumina UI provides: Interactive widgets, input handling, focus management, theming.

## CRITICAL: Lumina Integration Architecture

**BEFORE implementing any new system, read this section carefully.**

### Lumina's Core Architecture

Lumina uses a **retained-mode, reactive** architecture:

1. **`lumina::View` is a data STRUCT, not a trait**
   ```rust
   // This is how lumina::View works - it's DATA, not behavior
   pub struct View {
       id: ViewId,
       style: Style,
       children: Vec<View>,
       a11y: AccessibilityAttrs,
   }
   ```

2. **State is managed via reactive Signals**
   ```rust
   let count = Signal::new(0);
   let _effect = Effect::new(move || {
       println!("Count changed: {}", count.get());
   });
   count.set(5);  // Effect runs automatically
   ```

3. **Layout is handled by ViewTree + Taffy** - lumina already has this

4. **Views are built with builder pattern**
   ```rust
   View::new()
       .style(Style::new().background(Color::RED))
       .child(other_view)
   ```

### What lumina-ui MUST Do

**Extend lumina's architecture, don't compete with it:**

- ✅ Create widget **functions** that return `lumina::View`
- ✅ Use `Signal<T>` for widget state (checked, value, text)
- ✅ Add event handling to lumina's View/ViewTree
- ✅ Provide theming that works with lumina::Style

### What lumina-ui MUST NOT Do

**Never create parallel/competing abstractions:**

- ❌ Don't create a `View` trait (lumina::View is a struct)
- ❌ Don't create a new `UI` coordinator (use ViewTree)
- ❌ Don't create new layout contexts (use lumina's Layout)
- ❌ Don't create new ID types that duplicate lumina's ViewId
- ❌ Don't manage state internally when Signals exist

### Correct Widget Pattern

```rust
// CORRECT: Widget function returns lumina::View
pub fn button(label: &str) -> lumina::View {
    View::new()
        .role(Role::Button)
        .label(label)
        .style(button_style())
}

// CORRECT: State via Signals
let checked = Signal::new(false);
let ui = View::new().children([
    checkbox(&checked, "Enable feature"),
]);

// CORRECT: Events modify Signals (mechanism TBD - needs lumina extension)
```

### Before Implementing Any New Module

Ask yourself:
1. Does lumina already provide this? → Use it
2. Does this duplicate lumina concepts? → Don't do it
3. Does this extend lumina naturally? → Good, proceed
4. Am I creating a parallel architecture? → Stop, rethink

## Architecture

### Module Overview

| Module | Purpose | Key Types |
|--------|---------|-----------|
| `widget` | Core widget trait and types | `Widget`, `WidgetId`, `WidgetState`, `WidgetResponse` |
| `memory` | Static buffers for embedded | `StaticVec`, `StaticRenderOutput`, `BufferFullError` |
| `input/` | Keyboard, mouse, touch, IME handling | `InputState`, `InputEvent`, `KeyCode`, `Modifiers` |
| `focus/` | Focus tracking and keyboard navigation | `FocusManager`, `FocusDirection`, `Focusable` |
| `theme/` | Theming system with widget-specific configs | `Theme`, `DefaultTheme`, `ThemeColors`, `*Theme` structs |
| `widgets/` | Widget implementations | `Button`, `TextInput`, `Label`, `Slider`, `Checkbox`, `Panel`, `List`, `ScrollView` |

### Design Patterns

1. **Widget Trait**: All widgets implement `Widget` trait with `update()`, `render()`, `accessibility()`
2. **Input Abstraction**: Platform events → `InputState` → widgets query state, don't process events
3. **Retained State**: Widgets maintain state between frames; updates return `WidgetResponse`
4. **Theme Fallbacks**: Widget themes use `Option<Color>` fields that fall back to base theme colors
5. **Focus Ring Visibility**: Focus ring shown only during keyboard navigation, hidden after mouse interaction

### Widget Lifecycle

```
Per Frame:
1. input.begin_frame()           // Clear per-frame state
2. input.handle_event(...)       // Process platform events
3. widget.update(&input)         // Returns WidgetResponse
4. widget.render(&theme)         // Returns WidgetRenderOutput
5. widget.accessibility()        // Returns AccessibilityAttrs
```

## Embedded Support

Lumina UI supports embedded systems through careful feature gating and memory-efficient data structures.

### Feature Profiles

| Profile | Features | Use Case |
|---------|----------|----------|
| `default` | `full`, `a11y` | Desktop apps with accessibility |
| `desktop` | `full`, `a11y`, `ime` | Full desktop experience |
| `embedded` | `core` | Linux embedded (Pi, kiosks) |
| `embedded-minimal` | `buttons`, `panels` | Minimal embedded UI |

### Building for Embedded

```bash
# Embedded profile (core widgets, no accessibility)
cargo build --release --no-default-features --features embedded

# Minimal profile (buttons and panels only)
cargo build --release --no-default-features --features embedded-minimal
```

### Memory-Efficient Rendering

Use `StaticVec` and `StaticRenderOutput` for predictable memory usage:

```rust
use lumina_ui::embedded::*;

// Pre-allocate buffers at startup
let mut output = StaticRenderOutput::new(200, 50);  // 200 quads, 50 text

// Render loop - no allocations
loop {
    output.clear();  // O(1), keeps capacity

    for widget in &widgets {
        let render = widget.render(&theme);
        output.extend_from(&render);  // Uses pre-allocated space
    }

    // Submit to GPU
    render_quads(output.quads());
}
```

### Embedded Prelude

Use the embedded-specific prelude for minimal imports:

```rust
use lumina_ui::embedded::*;

// Includes only: Widget, StaticVec, StaticRenderOutput,
// InputState, FocusManager, Theme, and core widgets
```

### What's Included in Each Profile

| Widget | `full` | `core` | `embedded-minimal` |
|--------|--------|--------|-------------------|
| Button | Yes | Yes | Yes |
| Panel | Yes | Yes | Yes |
| Slider | Yes | Yes | No |
| Checkbox | Yes | Yes | No |
| TextInput | Yes | No | No |
| Label | Yes | No | No |
| List | Yes | No | No |
| ScrollView | Yes | No | No |

### Target Platforms

Lumina UI targets **Linux-based embedded systems** with GPU support:

**Supported:**
- Raspberry Pi 4+ (Vulkan/GLES)
- Jetson Nano/Xavier (Vulkan)
- Industrial Linux SBCs with GPU
- Kiosks, HMIs, automotive displays

**Not Supported:**
- Bare metal / RTOS (requires `std`)
- Microcontrollers (ESP32, STM32)
- Systems without GPU acceleration

## Development Guidelines

### Code Standards

1. **No unsafe code**: `#![deny(unsafe_code)]` is enforced
2. **Document all public items**: `#![warn(missing_docs)]` is enabled
3. **Test accessibility**: Every widget must support screen readers
4. **Test IME**: Text widgets must handle CJK input correctly
5. **Test HiDPI**: All coordinates are logical pixels; scaling is automatic

### The Accessibility Checklist

Before marking any widget complete:

- [ ] Has AccessKit `Role` set correctly
- [ ] Has accessible `label` (what is it?)
- [ ] Has accessible `description` if needed (how to use it?)
- [ ] Has correct `value` for value widgets (sliders, checkboxes)
- [ ] Supports keyboard activation (Enter/Space)
- [ ] Has visible focus indicator
- [ ] Works with VoiceOver (macOS), NVDA (Windows), Orca (Linux)

### The IME Checklist

Before marking any text widget complete:

- [ ] Shows composition text (preedit) with underline
- [ ] Positions cursor correctly within composition
- [ ] Handles ImeCommit event
- [ ] Clears composition on commit
- [ ] Works with Japanese (Hiragana → Kanji conversion)
- [ ] Works with Chinese (Pinyin → Hanzi conversion)
- [ ] Works with Korean (Jamo → Hangul conversion)

### Widget Implementation Pattern

```rust
pub struct MyWidget {
    state: WidgetState,
    // Widget-specific state...
}

impl Widget for MyWidget {
    fn state(&self) -> &WidgetState { &self.state }
    fn state_mut(&mut self) -> &mut WidgetState { &mut self.state }

    fn update(&mut self, input: &InputState) -> WidgetResponse {
        // 1. Update hover state from pointer position
        // 2. Handle press/release
        // 3. Handle keyboard input if focused
        // 4. Return response indicating what happened
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        // 1. Get widget-specific theme config
        // 2. Build QuadInstance for background/shape
        // 3. Build TextInstance for labels
        // 4. Return render output
    }

    fn accessibility(&self) -> Option<AccessibilityAttrs> {
        Some(AccessibilityAttrs {
            role: Role::Button, // or appropriate role
            label: Some("My Widget".into()),
            ..Default::default()
        })
    }
}
```

## Current Implementation Status

### Phase 1: Foundation (COMPLETE)
- [x] Core widget trait and lifecycle - `src/widget.rs`
- [x] Input handling with full IME support - `src/input/mod.rs`
- [x] KeyCode and Modifiers - `src/input/keys.rs`
- [x] Focus management - `src/focus/mod.rs`
- [x] Comprehensive theming system - `src/theme/mod.rs`
- [x] Widget-specific theme configurations
- [x] Light and dark theme variants
- [x] Animation primitives (Spring, Tween) - `src/animation.rs`

### Phase 1.5: Event Handling & Widget Functions (CURRENT PRIORITY)
**Extending lumina's View with interactivity.** See `docs/LAYOUT_SYSTEM.md` for original design (now superseded).

**Approach**: Extend lumina's existing architecture rather than creating parallel systems.

#### Step 1: Event System (in lumina crate)
- [ ] Add event callback storage to `lumina::View`
- [ ] Add `on_click`, `on_change`, `on_focus` builder methods to View
- [ ] Extend ViewTree to handle input events and dispatch to views
- [ ] Connect to platform input (winit events → ViewTree → View callbacks)

#### Step 2: Widget Functions (in lumina-ui crate)
- [ ] `button(label) -> View` with click handling
- [ ] `checkbox(signal, label) -> View` bound to Signal<bool>
- [ ] `slider(signal, min, max) -> View` bound to Signal<f32>
- [ ] `text_input(signal) -> View` bound to Signal<String>
- [ ] `label(text) -> View` for static text display

#### Step 3: Layout Helpers (in lumina-ui crate)
- [ ] `vstack(children) -> View` - vertical layout
- [ ] `hstack(children) -> View` - horizontal layout
- [ ] `spacer() -> View` - flexible space
- [ ] Padding/margin helper functions

#### Step 4: Theming Integration
- [ ] Theme applies to lumina::Style
- [ ] Widget functions use theme for default styling
- [ ] Theme can be overridden per-widget

### Phase 2: Production Widgets
- [ ] Complete text rendering integration with Lumina
- [ ] TextInput with cursor, selection, scroll, IME display
- [ ] Button with spring animations and variants
- [ ] Slider with value tooltip and spring physics
- [ ] Checkbox with check animation
- [ ] Full accessibility attributes for all widgets

### Phase 3: Advanced Widgets
- [ ] Tooltip (hover hints with delay, positioning, theming)
- [ ] Dropdown/Select
- [ ] Tabs
- [ ] Modal dialogs
- [ ] Toast notifications
- [ ] Tree view
- [ ] Data grid

### Phase 4: Polish
- [ ] Animation system integration
- [ ] Comprehensive test suite
- [ ] Performance optimization
- [ ] Documentation and examples

## Key Files

| File | Purpose | Tests |
|------|---------|-------|
| `Cargo.toml` | Dependencies and feature flags | - |
| `src/lib.rs` | Crate root, public exports, prelude, embedded prelude | - |
| `src/widget.rs` | Core `Widget` trait, `WidgetState`, `WidgetResponse` | 3 tests |
| `src/memory.rs` | `StaticVec`, `StaticRenderOutput` for embedded | 18 tests |
| `src/input/mod.rs` | `InputState`, `InputEvent`, event handling | 4 tests |
| `src/input/keys.rs` | `KeyCode`, `Modifiers` enums | - |
| `src/focus/mod.rs` | `FocusManager`, keyboard navigation | 3 tests |
| `src/theme/mod.rs` | `Theme` trait, `DefaultTheme`, widget theme configs | 2 tests |
| `src/widgets/button.rs` | `Button` widget | 2 tests |
| `src/widgets/label.rs` | `Label` widget | - |
| `src/widgets/text_input.rs` | `TextInput` widget | 4 tests |
| `src/widgets/slider.rs` | `Slider` widget | - |
| `src/widgets/checkbox.rs` | `Checkbox` widget | - |
| `src/widgets/panel.rs` | `Panel` container widget | - |
| `src/widgets/list.rs` | `List` virtualized widget | - |
| `src/widgets/scroll_view.rs` | `ScrollView` widget | - |

## Widget Reference

| Widget | Description | Accessibility Role | Status |
|--------|-------------|-------------------|--------|
| `Button` | Primary, secondary, ghost, danger variants | `Role::Button` | Scaffolded |
| `TextInput` | Full IME, selection, password masking | `Role::TextField` | Scaffolded |
| `Label` | Text display with styling | `Role::StaticText` | Scaffolded |
| `Slider` | Value selection with spring physics | `Role::Slider` | Scaffolded |
| `Checkbox` | Toggle with animation | `Role::Checkbox` | Scaffolded |
| `Panel` | Container with glass effects, shadows | `Role::Group` | Scaffolded |
| `ScrollView` | Momentum scrolling, auto-hide scrollbar | `Role::ScrollArea` | Scaffolded |
| `List` | Virtualized for large datasets | `Role::List` | Scaffolded |
| `Tooltip` | Hover hints with delay and positioning | `Role::Tooltip` | Planned |

## Theme System

### Base Theme Colors

| Color | Light Default | Dark Default | Purpose |
|-------|--------------|--------------|---------|
| `primary` | `#0066CC` | `#3B82F6` | Brand, buttons, selections |
| `secondary` | `#6B7280` | `#9CA3AF` | Secondary actions |
| `background` | `#FFFFFF` | `#111827` | App background |
| `surface` | `#F9FAFB` | `#1F2937` | Cards, dialogs |
| `text` | `#111827` | `#F9FAFB` | Primary text |
| `text_secondary` | `#6B7280` | `#9CA3AF` | Muted text |
| `error` | `#DC2626` | `#EF4444` | Error states |
| `focus_ring` | `#3B82F6` (50%) | `#60A5FA` (50%) | Focus indicator |

### Widget-Specific Themes

Each widget type has its own theme struct (e.g., `ButtonTheme`, `TextInputTheme`) with `Option<Color>` fields. When `None`, widgets fall back to base theme colors. This allows fine-grained customization:

```rust
let theme = DefaultTheme {
    button: ButtonTheme {
        corner_radius: 20.0,  // Pill-shaped
        primary_background: Some(Color::from_hex(0x7C3AED)),  // Purple
        ..Default::default()
    },
    ..Default::default()
};
```

## Common Tasks

### Adding a new widget

1. Create `src/widgets/my_widget.rs`
2. Implement `Widget` trait with `update()`, `render()`, `accessibility()`
3. Add widget-specific theme struct to `src/theme/mod.rs`
4. Export from `src/widgets/mod.rs` and `src/lib.rs`
5. Add to prelude
6. Update this CLAUDE.md file

### Adding a new input event

1. Add variant to `InputEvent` enum in `src/input/mod.rs`
2. Handle in `InputState::handle_event()`
3. Add query methods if needed
4. Add tests

### Adding a new theme property

1. Add field to appropriate struct in `src/theme/mod.rs`
2. Add to `Default` implementation
3. Add to both light and dark themes if color-related
4. Update widgets that use the property

## Testing Strategy

- **Unit tests**: Widget state logic, input handling, focus navigation
- **Integration tests**: Full widget lifecycle with mock input
- **Accessibility tests**: Screen reader compatibility (manual)
- **IME tests**: Input method editor compatibility (manual)
- **Visual tests**: Golden image comparison (future, via Lumina's testing infrastructure)

Run tests with:
```bash
cargo test
```

## Performance Considerations

- **Minimize allocations**: Reuse `Vec` buffers where possible
- **Virtualize lists**: Only render visible items
- **Batch rendering**: Group quads by texture/shader state
- **Lazy layout**: Only recompute layout when needed
- **Frame budget**: Target <2ms for all widget updates combined

## Documentation Sync Checklist

When making significant changes, update:
- [ ] This file (CLAUDE.md)
- [ ] README.md - Keep feature list and roadmap in sync
- [ ] Module-level doc comments
- [ ] Public item doc comments

**README/CLAUDE.md Sync Rule**: When updating implementation status in CLAUDE.md, always update the README.md roadmap table to match.

## Guiding Principle

When in doubt about an implementation decision, ask: **"Does this serve the user?"**

- Is this reliable enough that users can depend on it?
- Is this fast enough that users don't notice any lag?
- Can a user with a screen reader complete their task?
- Can a user with a Japanese keyboard type their name?

These are the same questions every GUI toolkit asks. We just want to make sure we keep asking them, even when deadlines are tight or the code is getting complex.

## Gratitude

This project is possible because of countless hours of work by others: the Rust GUI pioneers, the wgpu team, the AccessKit maintainers, the cosmic-text authors, and everyone who filed issues, wrote docs, or helped a newcomer. Thank you.
