# Session Handoff: lumina-widgets Phase 2

## Mission

**Build the Rust GUI toolkit that finally matches macOS quality.**

The [2025 Survey of Rust GUI Libraries](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html) found that 94.4% of Rust GUI libraries aren't production-ready. After years of attempts—Druid (discontinued), iced (missing critical features), egui (immediate mode limitations), Slint (DSL complexity)—the Rust ecosystem still lacks a toolkit that delivers the polish users expect from native applications.

lumina-widgets will be that toolkit.

## The Problems We're Solving

### 1. Text Rendering Quality

**The pain**: Most Rust GUIs have blurry, pixelated, or inconsistent text. Font rendering looked "horrible" with many libraries. HiDPI/Retina support is often broken or requires workarounds like "create a bigger font then scale down."

**Our solution**: Lumina uses system text APIs (CoreText on macOS, DirectWrite on Windows, FreeType on Linux) ensuring text looks identical to native applications. The compositor handles subpixel positioning and proper HiDPI scaling automatically.

### 2. IME Support (International Text Input)

**The pain**: "Cushy and Floem struggle with IME functionality, either hiding the composer, displaying it awkwardly, or failing to activate it." egui's IME issue has been open for years. This blocks adoption in Asia where IME is essential.

**Our solution**: IME is a first-class citizen, not an afterthought. `TextInput` tracks:
- Composition text (preedit) with proper underline display
- Cursor position within composition
- Commit events with proper state cleanup
- Platform-specific integration points (NSTextInputClient, IMM32/TSF, IBus/Fcitx)

### 3. Accessibility

**The pain**: "Most libraries, such as Floem and Iced, lack Narrator support." The iced accessibility issue has been open for 4.5 years. This isn't just about compliance—it's about basic usability for millions of users.

**Our solution**: Every widget implements `accessibility()` returning proper `AccessibilityAttrs` with:
- Semantic roles (Button, TextField, Slider, etc.)
- Labels and values for screen readers
- State information (checked, disabled, focused)
- Integration with AccessKit for cross-platform support

### 4. Native Feel Without Native Bindings

**The pain**: Teams using Tauri found "the experience wasn't great... felt like it belonged in a 10-year-old version of macOS." But using native bindings (like cacao) means giving up cross-platform.

**Our solution**: GPU-accelerated rendering with platform-appropriate styling:
- Spring physics animations matching iOS/macOS feel
- Proper focus rings that follow platform conventions
- Cursor styles that match platform expectations
- Theme system that can match platform aesthetics while maintaining consistency

### 5. Developer Ergonomics

**The pain**: "iced may require more boilerplate than egui." Slint requires learning a custom DSL. Druid required `Data` bounds that "only works well with immutable data structures."

**Our solution**: Pure Rust with zero DSLs, zero macros required:
```rust
let input = TextInput::new()
    .placeholder("Enter name")
    .on_change(|text| name.set(text.to_string()));
```

Builder pattern, strong types, predictable state management.

### 6. Performance

**The pain**: "egui is incredibly fast at rendering simple UIs, but can become CPU-hungry with many redraws."

**Our solution**:
- Virtualized lists that only render visible items
- Minimal per-frame allocations
- GPU-accelerated rendering via wgpu
- Retained mode with precise invalidation (only re-render what changed)

## Current State (Phase 1 Complete)

### What's Implemented

| Component | Status | Notes |
|-----------|--------|-------|
| `Widget` trait | **Complete** | Core lifecycle, state, bounds, accessibility |
| `WidgetId` | **Complete** | Atomic unique IDs |
| `InputState` | **Complete** | Full event accumulation, pointer, keyboard, IME |
| `KeyCode` | **Complete** | 50+ keys with platform-aware modifiers |
| `FocusManager` | **Complete** | Tab navigation, focus ring visibility |
| `Theme` trait | **Complete** | 14 colors, 6 spacing levels, 8 widget configs |
| `DefaultTheme` | **Complete** | Light and dark variants, WCAG accessible |
| `Button` | **Foundation** | Click detection, hover/press states, styling |
| `TextInput` | **Foundation** | Text manipulation, IME state, validation |
| `Slider` | **Foundation** | Drag interaction, value normalization |
| `Checkbox` | **Foundation** | Toggle, animation state |
| `Label` | **Foundation** | Style configuration |
| `Panel` | **Foundation** | Container styling |
| `ScrollView` | **Foundation** | Momentum physics, auto-hide scrollbar |
| `List` | **Foundation** | Virtualization engine |

### What's Stubbed

- **Text rendering**: Widgets return empty `WidgetRenderOutput.text` - lumina's text system will be integrated
- **Spring animations**: Animation values stored but easing not computed
- **Clipboard**: Insert/delete work, but no system clipboard integration yet
- **Complex selection**: Basic selection exists, but drag-to-select not implemented

### Test Results

```
running 20 tests
test focus::tests::focus_manager_set_focus ... ok
test focus::tests::focus_ring_visibility ... ok
test focus::tests::focus_manager_navigation ... ok
test input::keys::tests::modifiers_only_shift ... ok
test input::keys::tests::modifiers_any ... ok
test input::tests::input_state_handles_ime ... ok
test input::tests::input_state_accumulates_text ... ok
test input::tests::input_state_tracks_keys ... ok
test input::tests::input_state_tracks_pointer ... ok
test theme::tests::dark_theme_inverts_colors ... ok
test theme::tests::default_theme_colors_are_accessible ... ok
test widget::tests::widget_id_is_unique ... ok
test widget::tests::widget_response_merge ... ok
test widget::tests::widget_state_contains_point ... ok
test widgets::button::tests::button_click_detection ... ok
test widgets::button::tests::button_disabled_ignores_input ... ok
test widgets::text_input::tests::text_input_insert_text ... ok
test widgets::text_input::tests::text_input_max_length ... ok
test widgets::text_input::tests::text_input_password_display ... ok
test widgets::text_input::tests::text_input_readonly ... ok

test result: ok. 20 passed; 0 failed; 0 ignored
```

## Phase 2: Complete Widget Implementations

### Priority Order

Complete widgets in dependency order—each builds on the previous:

#### 2.1 Text Rendering Integration (Prerequisite)

**Goal**: Connect widgets to lumina's text rendering system.

**Files to modify**:
- `src/widgets/label.rs` - Add text instance generation
- `src/widgets/button.rs` - Add label text rendering
- `src/widgets/text_input.rs` - Add text and cursor rendering
- `src/widgets/checkbox.rs` - Add label text rendering
- `src/widgets/slider.rs` - Add value tooltip text

**Implementation**:
```rust
// In render(), create TextInstance for lumina
fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
    let mut output = WidgetRenderOutput::new();

    // Background quad (existing)
    output.push_quad(bg);

    // Text rendering (new)
    output.push_text(TextInstance {
        text: self.text.clone(),
        position: [x + padding, y + baseline_offset],
        font_size: theme.label().font_size,
        color: theme.colors().text,
        // ... other fields
    });

    output
}
```

**Verification**: Render a Label and Button in lumina example, verify text appears correctly.

#### 2.2 TextInput Complete Implementation

**Goal**: Production-ready text input matching macOS TextField quality.

**Current state**: Text manipulation works, rendering stubbed.

**Tasks**:

1. **Cursor rendering** (`text_input.rs`)
   - Blinking cursor (500ms on/off)
   - Proper positioning based on text measurement
   - I-beam during typing, hidden during IME composition

2. **Selection rendering**
   - Selection highlight quad behind selected text
   - Selection color from theme (`colors.primary.with_alpha(0.3)`)
   - Handle wrapped text selection (future, for multi-line)

3. **IME composition display**
   - Underlined preedit text
   - Composition cursor distinct from main cursor
   - Clear composition on focus loss

4. **Password masking**
   - Use existing `display_text()` method in render
   - Masked text should still support selection
   - Brief character reveal on input (optional, like iOS)

5. **Scroll for long text**
   - Horizontal scroll when text exceeds bounds
   - Keep cursor visible during typing
   - Smooth scroll animation

**Test cases to add**:
```rust
#[test]
fn cursor_stays_visible_during_scroll() { ... }

#[test]
fn ime_composition_renders_underlined() { ... }

#[test]
fn selection_renders_highlight() { ... }
```

#### 2.3 Button with Spring Animations

**Goal**: Buttons that feel alive, matching iOS/macOS tactile feedback.

**Current state**: Click detection works, animation value stored but not applied.

**Tasks**:

1. **Press animation**
   - Scale down slightly on press (0.97x)
   - Spring back on release
   - Use theme's spring physics (stiffness: 300, damping: 20)

2. **Hover animation**
   - Subtle brightness increase
   - Smooth transition in/out

3. **Focus animation**
   - Focus ring fade in on keyboard focus
   - Ring follows button bounds with offset

4. **Implementation pattern**:
```rust
fn update(&mut self, input: &InputState, dt: f32) -> WidgetResponse {
    // Spring physics for press animation
    let target = if self.state.pressed { 0.97 } else { 1.0 };
    let spring = theme.animation().spring;
    self.button_state.scale = spring_toward(
        self.button_state.scale,
        target,
        spring.stiffness,
        spring.damping,
        dt
    );
    // ...
}
```

5. **Add spring utility** (new file `src/animation.rs`):
```rust
/// Calculate spring physics step
pub fn spring_toward(current: f32, target: f32, stiffness: f32, damping: f32, dt: f32) -> f32 {
    let delta = target - current;
    let spring_force = delta * stiffness;
    let damping_force = -current_velocity * damping; // need velocity tracking
    // ... Hooke's law with damping
}
```

#### 2.4 Slider with Value Display

**Goal**: Precise value selection with visual feedback.

**Current state**: Drag works, value normalized correctly.

**Tasks**:

1. **Thumb rendering improvements**
   - Shadow under thumb
   - Subtle scale on drag

2. **Value tooltip**
   - Show current value above thumb while dragging
   - Format based on step (integer if step >= 1, decimal otherwise)
   - Fade in/out animation

3. **Track tick marks** (optional)
   - For discrete sliders, show tick marks at step positions
   - Snap animation when releasing near a tick

4. **Keyboard support**
   - Left/Right arrows adjust by step
   - Home/End go to min/max
   - Page Up/Down for larger jumps

#### 2.5 Checkbox with Check Animation

**Goal**: Satisfying toggle with smooth check mark appearance.

**Tasks**:

1. **Check mark rendering**
   - Animated stroke drawing (0% to 100% over 150ms)
   - Use path rendering from lumina

2. **Box state transitions**
   - Background color fade on check/uncheck
   - Border color transition

3. **Indeterminate state** (for tree views)
   - Dash instead of check
   - `checked: Option<bool>` where `None` = indeterminate

#### 2.6 Complete Accessibility

**Goal**: Full screen reader support on all platforms.

**Tasks for each widget**:

| Widget | Label | Value | Actions | States |
|--------|-------|-------|---------|--------|
| Button | Button text | - | Click | disabled, focused |
| TextInput | Placeholder or custom | Current text (masked if password) | - | disabled, focused, readonly |
| Slider | Custom label | "{value} of {min} to {max}" | Increment, Decrement | disabled, focused |
| Checkbox | Label text | "checked"/"unchecked" | Toggle | disabled, focused, checked |
| List | "List with N items" | - | - | - |
| ListItem | Item text | - | Click | selected, disabled |

**Implementation**:
```rust
fn accessibility(&self) -> Option<AccessibilityAttrs> {
    Some(AccessibilityAttrs {
        role: Role::Slider,
        label: self.label.clone(),
        value: Some(format!("{:.1}", self.value)),
        value_min: Some(self.min),
        value_max: Some(self.max),
        actions: vec![Action::Increment, Action::Decrement],
        ..Default::default()
    })
}
```

### Architecture Decisions for Phase 2

#### Animation System

Create `src/animation.rs`:

```rust
//! Animation utilities for smooth widget transitions.

/// Spring physics state for a single value.
#[derive(Debug, Clone)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
}

impl Spring {
    pub fn new(initial: f32) -> Self {
        Self { value: initial, velocity: 0.0, target: initial }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Advance the spring by dt seconds using the given parameters.
    pub fn step(&mut self, stiffness: f32, damping: f32, dt: f32) {
        let delta = self.target - self.value;
        let spring_force = delta * stiffness;
        let damping_force = self.velocity * damping;
        let acceleration = spring_force - damping_force;

        self.velocity += acceleration * dt;
        self.value += self.velocity * dt;
    }

    /// Returns true if the spring has settled (within epsilon of target).
    pub fn is_settled(&self, epsilon: f32) -> bool {
        (self.value - self.target).abs() < epsilon && self.velocity.abs() < epsilon
    }
}

/// Easing functions for non-spring animations.
pub mod easing {
    pub fn ease_out_cubic(t: f32) -> f32 {
        1.0 - (1.0 - t).powi(3)
    }

    pub fn ease_in_out_cubic(t: f32) -> f32 {
        if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
        }
    }
}
```

#### Text Measurement

Widgets need to know text dimensions for layout. Add to widget trait or theme:

```rust
pub trait TextMeasure {
    /// Measure the width of text at the given font size.
    fn measure_text(&self, text: &str, font_size: f32) -> f32;

    /// Get the baseline offset for the given font size.
    fn baseline_offset(&self, font_size: f32) -> f32;
}
```

This will be implemented by lumina's text system and passed to widgets.

#### Update Loop Changes

Widgets need delta time for animations. Modify `Widget::update`:

```rust
pub trait Widget {
    /// Update widget state. Returns response indicating what changed.
    ///
    /// # Arguments
    /// * `input` - Current input state
    /// * `dt` - Delta time since last update, in seconds
    fn update(&mut self, input: &InputState, dt: f32) -> WidgetResponse;

    // ... rest of trait
}
```

### Files to Create

| File | Purpose |
|------|---------|
| `src/animation.rs` | Spring physics, easing functions |
| `src/text_measure.rs` | Text measurement trait (may merge with theme) |

### Files to Modify

| File | Changes |
|------|---------|
| `src/lib.rs` | Export animation module |
| `src/widget.rs` | Add `dt` parameter to update, add TextMeasure |
| `src/widgets/button.rs` | Spring animations, text rendering |
| `src/widgets/text_input.rs` | Cursor, selection, IME rendering |
| `src/widgets/slider.rs` | Value tooltip, keyboard support |
| `src/widgets/checkbox.rs` | Check animation |
| `src/widgets/label.rs` | Text rendering |
| All widgets | Update `update()` signature for dt |

### Testing Strategy

1. **Unit tests** for animation math (spring settling, easing curves)
2. **Widget tests** for state transitions
3. **Integration tests** with lumina for rendering verification
4. **Manual testing** checklist:
   - [ ] TextInput: Type English, Japanese (IME), emoji
   - [ ] TextInput: Select with shift+arrows, delete selection
   - [ ] Button: Click, keyboard activate (Space/Enter)
   - [ ] Slider: Drag, keyboard arrows, verify value snapping
   - [ ] Checkbox: Click, keyboard toggle, verify animation
   - [ ] All: Tab navigation, focus ring visibility
   - [ ] All: Screen reader announces correctly (VoiceOver, NVDA)

### Success Criteria for Phase 2

- [ ] All widgets render text correctly
- [ ] TextInput handles IME for Japanese input without glitches
- [ ] Button press animation feels native (spring physics)
- [ ] Slider shows value tooltip while dragging
- [ ] Checkbox animates check mark drawing
- [ ] VoiceOver on macOS reads all widgets correctly
- [ ] All existing tests pass
- [ ] No new compiler warnings
- [ ] Example app demonstrates all widgets

## Design Principles to Maintain

1. **No unsafe code** - `#![deny(unsafe_code)]` stays
2. **Accessibility is not optional** - Every widget must work with screen readers
3. **IME is not an afterthought** - Test with real IME input
4. **Performance matters** - Profile before optimizing, but don't regress
5. **Simple API** - If it needs a tutorial, simplify it
6. **Platform feel** - Animations should feel native, not web-like

## Resources

- [Zed's GPUI approach](https://zed.dev/blog/videogame) - GPU rendering at 120 FPS
- [Spring animation math](https://www.ryanjuckett.com/damped-springs/) - Damped spring implementation
- [AccessKit](https://github.com/AccessKit/accesskit) - Cross-platform accessibility
- [macOS HIG](https://developer.apple.com/design/human-interface-guidelines/) - Native feel reference
- [cosmic-text](https://github.com/pop-os/cosmic-text) - Text shaping reference

## Quick Start for Next Session

```bash
cd /Users/you/Dev/lumina-widgets

# Run tests to verify state
cargo test

# Check for warnings
cargo check

# Start with text rendering integration
# Edit src/widgets/label.rs first - simplest widget
```

Begin with **2.1 Text Rendering Integration** - everything else depends on it.
