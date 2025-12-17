# Claude Code Context for Lumina UI

This file provides context for AI assistants working on the Lumina UI project. Keep this file updated as the project evolves.

## Project Overview

**Lumina UI** is a production-ready UI widget library built on the [Lumina](https://github.com/example/lumina) compositor. While Lumina handles GPU rendering, text shaping, layout, and effects, this crate provides the interactive components that make up complete user interfaces.

### Development Status

**This project is pre-release.** Key implications:

- **No backward compatibility required** - We can break APIs freely
- **No deprecation warnings needed** - Just delete/replace old code
- **Clean breaks preferred** - Don't maintain parallel implementations
- **Iterate fast** - Get it right, don't preserve mistakes

### Lumina Dependency

Lumina is a local crate at `<workspace>/lumina`. When you need to understand the API:

```
<workspace>/lumina/src/
├── api/
│   ├── view.rs      # View struct, builder methods
│   ├── style.rs     # Style struct, layout/visual properties
│   ├── state.rs     # Signal, Effect, Computed
│   └── events.rs    # Event handlers, PointerEvent, KeyEvent
├── layout/
│   └── mod.rs       # ViewTree, layout computation
├── compositor/
│   └── mod.rs       # BackdropConfig, blur effects
└── text/
    └── mod.rs       # TextRenderer, GlyphAtlas
```

**Always check the lumina source** for current API signatures - it's co-developed with lumina-ui and may have new features not yet documented.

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
┌─────────────────────────────────────────────────────────────────────┐
│                        User Application                              │
│         fn my_ui(state: &AppState) -> View { ... }                  │
├─────────────────────────────────────────────────────────────────────┤
│                         lumina-ui                                    │
│   ┌─────────────┐  ┌─────────────┐  ┌─────────────┐                │
│   │   Widgets   │  │   Themes    │  │   Layouts   │                │
│   │  button()   │  │ AppleLight  │  │  vstack()   │                │
│   │ checkbox()  │  │ AppleDark   │  │  hstack()   │                │
│   │  slider()   │  │  Material   │  │   grid()    │                │
│   │text_input() │  │   Custom    │  │  spacer()   │                │
│   └─────────────┘  └─────────────┘  └─────────────┘                │
├─────────────────────────────────────────────────────────────────────┤
│                           lumina                                     │
│   View · ViewTree · Style · Signal · Effect · QuadInstance          │
│   BackdropConfig · Spring · Color · AccessibilityAttrs              │
├─────────────────────────────────────────────────────────────────────┤
│                            wgpu                                      │
│                  Vulkan · Metal · DX12 · WebGPU                     │
└─────────────────────────────────────────────────────────────────────┘
```

**Lumina provides:**
- **View/ViewTree**: Retained-mode view hierarchy with event dispatch
- **QuadInstance**: Rounded corners, gradients, shadows, SDF distortion, textures
- **BackdropConfig/BackdropRegion**: Apple-quality glassmorphism with vibrancy, blur, tint, and rounded corner masking
- **Signal/Effect/Computed**: Reactive state management
- **Spring/Spring1D**: Critically-damped spring physics
- **Layout**: Taffy-based flexbox/grid layout
- **AccessibilityAttrs**: AccessKit integration

**Lumina UI provides:**
- Widget functions that return `lumina::View`
- Polished themes with glassmorphism (Frosted Light, Obsidian Dark, Material, High Contrast)
- Layout helpers (vstack, hstack, grid, spacer)
- Performance profiles (Ultra, Quality, Balanced, Performance, Minimal)
- Golden image visual regression testing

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

### Visual Verification (CRITICAL FOR AI AGENTS)

**After ANY visual change to widgets, you MUST generate and inspect preview images.**

This catches rendering bugs that compile-time checks and unit tests cannot detect (e.g., text not centered, wrong sizes, layout issues).

#### Generate Preview Images

```bash
cargo run --example visual_preview
```

This creates PNG files in `previews/`:
- `button_variants.png` - All button types
- `button_states.png` - Normal, hovered, pressed
- `button_focused.png` - Focus ring visibility
- `text_centering.png` - Text vertical centering verification
- `demo_layout.png` - Full demo layout
- And more...

#### Inspect the Images

Use the Read tool to view the generated PNG files:

```
Read previews/text_centering.png
Read previews/button_variants.png
```

#### What to Check

- [ ] Text is vertically centered in buttons (not too high or low)
- [ ] Button heights match specification (36px default)
- [ ] Focus rings are visible and properly positioned
- [ ] Colors match the theme specification
- [ ] Spacing and padding look correct
- [ ] No visual artifacts or rendering glitches

#### Why This Matters

A previous bug in text measurement caused buttons to be 47px instead of 36px, with text appearing too high. This wasn't caught because:
1. Code compiled without errors
2. Unit tests passed
3. No one actually *looked* at the rendered output

**Always verify visual output after changes.**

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

> See `docs/IMPLEMENTATION_PLAN.md` for the complete plan.

### Completed

- [x] **View-based button** - `button(label) -> View` with embedded text content, variants, states, focus ring
- [x] **Layout helpers** - `vstack()`, `hstack()`, `zstack()`, `spacer()`, `divider()`, `label()`
- [x] **Text-aware layout** - `compute_layout_with_text()` + `generate_render_data()`
- [x] **FrostedTheme** - Light mode with Apple HIG colors
- [x] **frosted_palette** - Color constants exported
- [x] **Golden image testing** - 12 tests covering buttons and layouts
- [x] **CI workflow** - `.github/workflows/golden.yml` with artifact upload

### Phase 1: Golden Image Testing (COMPLETED)
**Goal:** Visual regression testing infrastructure.

- [x] Test infrastructure with image comparison (`tests/golden/`)
- [x] Headless rendering to texture (via lumina's `HeadlessContext`)
- [x] Golden images for button widget (12 scenes)
- [x] CI integration with diff artifacts

### Phase 2: Demo Application (COMPLETED)
**Goal:** Validate architecture end-to-end.

- [x] Demo app scaffold with ViewTree integration
- [x] Text rendering via `renderer.frame()` API
- [x] Text-aware layout via `compute_layout_with_text()`
- [x] Button widget with embedded text (`View.text()`)
- [x] Label helper for text views (`label()`)
- [x] PositionedText rendering pipeline

### Phase 3: ObsidianTheme (Dark Mode)
**Goal:** Validate theme system with second theme.

- [ ] `ObsidianTheme` - Dark mode with vibrancy
- [ ] `obsidian_palette` - Dark mode colors
- [ ] Theme-aware button styling
- [ ] Golden images for dark theme

### Phase 4: Remaining Widgets
**Goal:** Complete widget set with stable signatures.

- [ ] `checkbox(signal, label) -> View` with spring animations
- [ ] `slider(signal, min, max) -> View` with spring physics
- [ ] `text_input(signal) -> View` with full IME support
- [ ] `panel()` with glassmorphism
- [ ] `scroll_view()` with momentum scrolling
- [ ] `list(items)` with virtualization
- [ ] `tooltip(content)` with delay and positioning

### Phase 5: Visual Effects Integration
**Goal:** Leverage lumina's full visual effects system.

- [ ] Backdrop blur with `BackdropConfig`
- [ ] Shadow presets (raised, floating, modal, elevated)
- [ ] Gradient support for buttons
- [ ] Spring animations for all interactions

### Phase 6: Additional Themes & Profiles
**Goal:** Complete theme and profile coverage.

- [ ] `MaterialTheme` - Material Design 3
- [ ] `HighContrastTheme` - WCAG AAA
- [ ] Performance profiles (Ultra, Quality, Balanced, Performance, Minimal)

## Documentation

| Document | Purpose |
|----------|---------|
| `docs/IMPLEMENTATION_PLAN.md` | Complete architectural redesign plan |
| `docs/THEME_SPECIFICATION.md` | Exact theme colors, materials, and configurations |
| `docs/GOLDEN_IMAGE_TESTING.md` | Visual regression testing infrastructure |
| `docs/LAYOUT_SYSTEM.md` | Original layout design (historical reference) |

## Key Files

### Core Files
| File | Purpose | Status |
|------|---------|--------|
| `Cargo.toml` | Dependencies and feature flags | - |
| `src/lib.rs` | Crate root, public exports, prelude | - |
| `src/widgets/button.rs` | `button(label) -> View` | Planned |
| `src/widgets/checkbox.rs` | `checkbox(signal, label) -> View` | Planned |
| `src/widgets/slider.rs` | `slider(signal, min, max) -> View` | Planned |
| `src/widgets/text_input.rs` | `text_input(signal) -> View` | Planned |
| `src/layout/stack.rs` | `vstack()`, `hstack()`, `zstack()` | Planned |
| `src/theme/frosted.rs` | `FrostedTheme` - light glass | Planned |
| `src/theme/obsidian.rs` | `ObsidianTheme` - dark vibrancy | Planned |
| `src/profile/mod.rs` | Performance profiles | Planned |
| `src/memory.rs` | `StaticVec`, `StaticRenderOutput` for embedded | Existing |
| `src/input/mod.rs` | `InputState`, `InputEvent`, event handling | Existing |
| `src/focus/mod.rs` | `FocusManager`, keyboard navigation | Existing |

## Widget Reference (Target Architecture)

| Widget Function | Description | Visual Effects | Status |
|-----------------|-------------|----------------|--------|
| `button(label)` | Primary, secondary, ghost, danger variants | Spring press, gradients, shadows | Planned |
| `text_input(signal)` | Full IME, selection, password masking | Focus ring, cursor blink | Planned |
| `label(text)` | Text display with styling | Text shadows, colors | Planned |
| `slider(signal, range)` | Value selection with spring physics | Thumb shadow, track gradient | Planned |
| `checkbox(signal, label)` | Toggle with animation | Spring check, focus ring | Planned |
| `panel()` | Container with glass effects | Backdrop blur, vibrancy | Planned |
| `scroll_view()` | Momentum scrolling, auto-hide scrollbar | Fade scrollbar | Planned |
| `list(items)` | Virtualized for large datasets | Selection highlight | Planned |
| `tooltip(content)` | Hover hints with delay | Shadow, fade animation | Planned |

### Layout Helpers

| Function | Description | Status |
|----------|-------------|--------|
| `vstack(children)` | Vertical flexbox layout | Planned |
| `hstack(children)` | Horizontal flexbox layout | Planned |
| `zstack(children)` | Overlay/layered layout | Planned |
| `grid(children)` | CSS Grid-style layout | Planned |
| `spacer()` | Flexible space | Planned |
| `divider()` | Visual separator | Planned |

## Theme System

See `docs/THEME_SPECIFICATION.md` for complete theme specifications.

### Available Themes

| Theme | Description | Glassmorphism | Status |
|-------|-------------|---------------|--------|
| `FrostedTheme` | Light mode with frosted glass | Frosted glass, thick sidebar | Planned |
| `ObsidianTheme` | Dark mode with vibrancy | Vibrant dark, blur effects | Planned |
| `MaterialTheme` | Material Design 3 adaptation | Surface tints | Planned |
| `HighContrastTheme` | WCAG AAA accessibility | Solid colors only | Planned |

### Color Palette

| Token | Frosted (Light) | Obsidian (Dark) | Purpose |
|-------|-----------------|-----------------|---------|
| `accent` | `#007AFF` | `#0A84FF` | Primary accent (blue) |
| `success` | `#34C759` | `#30D158` | Success states (green) |
| `warning` | `#FF9500` | `#FF9F0A` | Warning states (orange) |
| `error` | `#FF3B30` | `#FF453A` | Error states (red) |
| `text_primary` | `#1D1D1F` | `#FFFFFF` | Primary text |
| `text_secondary` | `#86868B` | `#98989D` | Secondary text |
| `background` | `#FFFFFF` | `#000000` | App background |
| `surface` | `#F2F2F7` | `#1C1C1E` | Cards, panels |

### Material Presets (Glassmorphism)

| Preset | Blur | Vibrancy | Brightness | Use Case |
|--------|------|----------|------------|----------|
| `frosted_glass()` | 20 | 1.8 | +0.05 | Sheets, popovers |
| `vibrant_dark()` | 20 | 1.6 | -0.15 | Dark sidebars |
| `ultra_thin()` | 30 | 1.3 | 0.0 | Menu bars |
| `thick()` | 40 | 1.5 | -0.05 | Sidebars |

### Shadow Presets

| Level | Softness | Y-Offset | Alpha | Use Case |
|-------|----------|----------|-------|----------|
| Raised | 8px | 2px | 10% | Buttons, cards |
| Floating | 16px | 4px | 15% | Dropdowns |
| Modal | 24px | 8px | 20% | Modals |
| Elevated | 32px | 12px | 25% | Context menus |

## Common Tasks

### Adding a new widget

1. Create `src/widgets/my_widget.rs`
2. Create a function that returns `lumina::View`:
   ```rust
   pub fn my_widget(signal: &Signal<T>) -> View {
       View::new()
           .role(Role::MyRole)
           .style(my_widget_style())
           .on_click(...)
   }
   ```
3. Add widget-specific theme configuration to theme module
4. Export from `src/widgets/mod.rs` and `src/lib.rs`
5. Add to prelude
6. Add golden image test
7. Update this CLAUDE.md file

### Adding a new theme

1. Create `src/theme/my_theme.rs`
2. Implement `Theme` trait with all required methods
3. Define colors using the `ThemeColors` structure
4. Define materials using `BackdropConfig` presets
5. Add to theme exports
6. Add golden images for new theme

### Adding a new performance profile

1. Add variant to `PerformanceProfile` enum
2. Configure blur algorithm and downsample factor
3. Define which effects are enabled/disabled
4. Add golden images for new profile

## Testing Strategy

See `docs/GOLDEN_IMAGE_TESTING.md` for visual regression testing details.

- **Unit tests**: Widget state logic, input handling, focus navigation
- **Integration tests**: Full widget lifecycle with mock input
- **Golden image tests**: Visual regression with ~60 reference images
- **Accessibility tests**: Screen reader compatibility (manual with VoiceOver/NVDA/Orca)
- **IME tests**: Input method editor compatibility (manual with Japanese/Chinese/Korean IME)

### Running Tests

```bash
# Unit and integration tests
cargo test

# Golden image tests
cargo test --features golden-tests

# Update golden images after visual review
GOLDEN_UPDATE=1 cargo test --features golden-tests
```

### Golden Image Matrix

Tests are run for each combination of:
- **Themes**: Frosted, Obsidian, Material, High Contrast
- **Profiles**: Ultra, Quality, Balanced, Performance, Minimal
- **Scenes**: Widget showcase, glass effects, typography, etc.

## Performance Considerations

### Performance Profiles

| Profile | Target Device | Blur Algorithm | Frame Budget |
|---------|---------------|----------------|--------------|
| Ultra | Pro workstations | Gaussian 2-pass | <4ms |
| Quality | Dedicated GPU | Kawase 6-iter | <8ms |
| Balanced | Integrated GPU | Kawase 4-iter | <12ms |
| Performance | Embedded/Mobile | Kawase 2-iter | <16ms |
| Minimal | Low-end | DualFilter/solid | <20ms |

### Guidelines

- **Minimize allocations**: Reuse `Vec` buffers where possible
- **Virtualize lists**: Only render visible items
- **Batch rendering**: Group quads by texture/shader state
- **Lazy layout**: Only recompute layout when needed
- **Adaptive quality**: Auto-downgrade profile if frame budget exceeded

### Blur Performance Reference

From lumina benchmarks at 1080p:
- Gaussian: ~2.1ms (highest quality)
- Kawase: ~0.3ms (7x faster)
- DualFilter: ~0.15ms (14x faster)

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
