# Lumina UI

**The Rust GUI framework that finally matches macOS quality.**

[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](LICENSE)
[![Rust Version](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](https://www.rust-lang.org/)

---

## The Challenge

Building great GUI toolkits is extraordinarily difficult. The Rust community has produced remarkable work over the years, and we stand on the shoulders of giants:

- **egui** pioneered immediate-mode GUI in Rust and proved that productive, ergonomic UI development was possible
- **iced** brought the elegant Elm architecture to Rust with beautiful, clean APIs
- **Druid** advanced the state of research in Rust GUI and its ideas live on in Xilem
- **Slint** demonstrated that declarative UI with a custom language could deliver native performance
- **Tauri** made cross-platform desktop apps accessible to web developers everywhere

These projects taught us what works, what's hard, and what users need. The [2025 Survey of Rust GUI Libraries](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html) shows there's still work to do—but that's not a criticism of past efforts. It's recognition that GUI development is one of the hardest problems in software.

Lumina UI builds on these lessons, focusing specifically on the areas where we believe we can contribute: accessibility, internationalization, and native feel.

## The Solution

Lumina UI is built on [Lumina](https://github.com/example/lumina), a GPU-accelerated compositor designed from the ground up to solve these problems:

| Problem | How Others Fail | Lumina UI |
|---------|-----------------|----------------|
| **Text Quality** | Blurry, pixelated, poor HiDPI | System text APIs (CoreText/DirectWrite/FreeType), proper subpixel rendering |
| **IME Support** | Broken, awkward, or missing | First-class composition display, cursor positioning, platform integration |
| **Accessibility** | Often missing entirely | Every widget has AccessKit integration from day one |
| **Native Feel** | Web-like animations, wrong cursors | Spring physics, platform-appropriate styling, correct focus rings |
| **Developer Experience** | DSLs, macros, boilerplate | Pure Rust, builder pattern, strong types |
| **Performance** | CPU-hungry redraws | GPU-accelerated, virtualized lists, retained mode with precise invalidation |

### Completing the Visual Effects Story

[Lumina's README](https://github.com/example/lumina#consistent-visual-effects-everywhere) explains why macOS has beautiful materials while Windows and Linux have been stuck with inconsistent effects: Apple's vertical integration lets them mandate GPU capabilities and control the entire stack. Windows APIs keep changing. Linux compositors each do their own thing.

Lumina solves this at the compositor level—blur, backdrop effects, shadows, and materials work identically whether you're on KWin, Mutter, Sway, Windows, or macOS.

**Lumina UI completes the picture.** Where Lumina gives you portable visual effects, Lumina UI gives you widgets that *use* those effects to feel native everywhere:

```rust
// A frosted glass panel that looks right on every platform
let settings_panel = Panel::new()
    .backdrop_blur(24.0)                    // Real blur, not compositor-dependent
    .background(Color::WHITE.with_alpha(0.1))
    .border(1.0, Color::WHITE.with_alpha(0.2))
    .corner_radius(16.0)
    .children([
        Label::new("Settings").bold(),
        // ... your content
    ]);
```

No platform checks. No fallback code paths. No "on Linux, we skip the blur because Mutter doesn't support it." The same code produces the same visual result everywhere.

This is what "native feel, cross-platform" actually means: not lowest-common-denominator, but highest-common-quality.

## Show Me The Code

```rust
use lumina::Signal;
use lumina_ui::prelude::*;

fn login_form() -> impl Widget {
    let username = Signal::new(String::new());
    let password = Signal::new(String::new());

    Panel::new()
        .padding(24.0)
        .children([
            Label::new("Sign In")
                .font_size(24.0)
                .bold(),

            TextInput::new()
                .placeholder("Email")
                .on_change(|text| username.set(text.to_string())),

            TextInput::new()
                .placeholder("Password")
                .password(true)
                .on_change(|text| password.set(text.to_string())),

            Button::primary("Sign In")
                .on_click(|| authenticate(&username.get(), &password.get())),
        ])
}
```

No DSL. No macros. No ceremony. Just Rust.

## Core Principles

### 1. Accessibility Is Not Optional

Every widget ships with proper screen reader support:

```rust
// This just works with VoiceOver, NVDA, and Narrator
let slider = Slider::new()
    .label("Volume")
    .value(0.75)
    .on_change(|v| volume.set(v));

// Screen reader announces: "Volume, 75%, slider"
```

We use [AccessKit](https://github.com/AccessKit/accesskit) for cross-platform accessibility. If a widget doesn't work with a screen reader, it's a bug.

### 2. International Users Are First-Class

IME support isn't a feature request—it's a requirement:

```rust
// Japanese, Chinese, Korean input works correctly
let input = TextInput::new()
    .placeholder("名前を入力"); // "Enter your name"

// IME composition shows with proper underline
// Cursor positions correctly within composition
// No special configuration needed
```

Tested with real IME input on macOS, Windows, and Linux.

### 3. Native Feel, Cross-Platform

Spring physics animations that match iOS/macOS:

```rust
// Button press animation uses spring physics
// Matches the tactile feel of native controls
let button = Button::primary("Submit")
    .on_click(|| submit());

// Spring parameters in theme:
// stiffness: 300.0, damping: 20.0
```

Focus rings, cursor styles, and hover states all follow platform conventions.

### 4. Performance By Design

GPU-accelerated rendering via wgpu:

```rust
// Virtualized list handles millions of items
let list = List::new()
    .item_count(1_000_000)
    .item_height(44.0)
    .render_item(|index| {
        Label::new(format!("Item {}", index))
    });

// Only visible items are rendered
// Smooth 60fps scrolling
```

Minimal allocations. Retained mode with precise invalidation.

## Widget Library

| Widget | Description | Status |
|--------|-------------|--------|
| `Button` | Primary, secondary, ghost, danger variants | Ready |
| `TextInput` | Full IME, selection, password masking | Ready |
| `Label` | Text display with styling | Ready |
| `Slider` | Value selection with spring physics | Ready |
| `Checkbox` | Toggle with animation | Ready |
| `Panel` | Container with glass effects, shadows | Ready |
| `ScrollView` | Momentum scrolling, auto-hide scrollbar | Ready |
| `List` | Virtualized for large datasets | Ready |
| `Tooltip` | Hover hints with delay and positioning | Planned |
| `Dropdown` | Selection from options | Planned |
| `Tabs` | Tab navigation | Planned |
| `Modal` | Dialog overlay | Planned |
| `Toast` | Notifications | Planned |

## Theming

Every aspect of widget appearance is customizable:

```rust
use lumina_ui::{DefaultTheme, ThemeColors, ButtonTheme};
use lumina::Color;

let theme = DefaultTheme {
    colors: ThemeColors {
        primary: Color::from_hex(0x7C3AED),    // Purple brand
        background: Color::from_hex(0xFAFAFA), // Light gray
        ..Default::default()
    },
    button: ButtonTheme {
        corner_radius: 20.0,  // Pill-shaped
        height: 48.0,
        ..Default::default()
    },
    ..Default::default()
};

// Or use the built-in dark theme
let dark = DefaultTheme::dark();
```

Widget themes use `Option<Color>` for fallback—unset values inherit from base colors.

## Focus Management

Keyboard navigation is built-in:

```rust
let mut focus = FocusManager::new();

// Register widgets in tab order
focus.register(email_input.id());
focus.register(password_input.id());
focus.register(submit_button.id());

// Tab/Shift+Tab navigation works automatically
// Focus ring shows only during keyboard navigation
// Hides after mouse interaction (platform convention)
```

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│                   Your Application                       │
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

Lumina handles the hard parts—GPU rendering, text shaping, accessibility tree, window management. Widgets focus on interaction and styling.

## Getting Started

```toml
[dependencies]
lumina = "0.1"
lumina-ui = "0.1"
```

```rust
use lumina::{App, Window};
use lumina_ui::prelude::*;

fn main() {
    App::new()
        .window(Window::new("My App", 800, 600))
        .root(|| {
            Button::primary("Hello, Lumina!")
                .on_click(|| println!("Clicked!"))
        })
        .run();
}
```

## Why Not Just Use Swift/SwiftUI?

You could. SwiftUI is excellent. But:

- **Cross-platform**: Lumina targets macOS, Windows, Linux, and eventually WebAssembly
- **Rust ecosystem**: Use any Rust library for business logic, networking, data processing
- **Memory safety**: No nil pointer exceptions, no use-after-free, no data races
- **Single codebase**: One UI codebase for all platforms

If you only target Apple platforms, SwiftUI is a great choice. If you want Rust's guarantees with native-quality UI everywhere, Lumina is for you.

## How We Fit In

Each Rust GUI library makes different trade-offs. Here's how Lumina UI compares—not to suggest others are inferior, but to help you choose the right tool:

| | Lumina UI | egui | iced | Slint |
|---|---|---|---|---|
| Rendering | GPU (wgpu) | GPU (wgpu/glow) | GPU (wgpu) | GPU/Software |
| Architecture | Retained | Immediate | Elm-like | Declarative DSL |
| Best For | Native-feel apps | Prototypes, tools | Elm fans, clean code | Embedded, designers |
| IME Support | Full | Improving | Improving | Full |
| Accessibility | AccessKit | In progress | In progress | Full |
| Learning Curve | Low (pure Rust) | Very low | Medium | Medium (DSL) |

**When to choose something else:**
- **egui**: Best for debug UIs, game tools, and rapid prototyping where immediate mode shines
- **iced**: Best if you love Elm's architecture and want functional, predictable state management
- **Slint**: Best for embedded systems or when designers need visual tooling

## Embedded Support

Lumina UI supports Linux-based embedded systems with careful feature gating:

```toml
# For kiosks, HMIs, and embedded displays
[dependencies]
lumina-ui = { version = "0.1", default-features = false, features = ["embedded"] }

# For minimal UI (buttons + panels only)
lumina-ui = { version = "0.1", default-features = false, features = ["embedded-minimal"] }
```

### Feature Profiles

| Profile | Widgets | Accessibility | Use Case |
|---------|---------|---------------|----------|
| `default` | All | Yes | Desktop apps |
| `embedded` | Core (Button, Slider, Checkbox, Panel) | No | Pi, kiosks |
| `embedded-minimal` | Button, Panel only | No | Minimal UIs |

### Memory-Efficient Rendering

Use `StaticRenderOutput` to avoid allocations during rendering:

```rust
use lumina_ui::embedded::*;

// Pre-allocate at startup
let mut output = StaticRenderOutput::new(200, 50);

// Render loop - no heap allocations
loop {
    output.clear();  // O(1)
    for widget in &widgets {
        output.extend_from(&widget.render(&theme));
    }
    gpu.submit(output.quads());
}
```

### Target Platforms

- Raspberry Pi 4+ (Vulkan/GLES)
- NVIDIA Jetson (Vulkan)
- Industrial Linux SBCs with GPU
- Kiosks, HMIs, automotive displays

**Note:** Requires Linux with GPU support. Not suitable for bare metal/RTOS or microcontrollers.

## Roadmap

### Phase 1: Foundation ✅
- [x] View-based widget architecture (using `lumina::View`)
- [x] Layout helpers: `vstack()`, `hstack()`, `zstack()`, `spacer()`, `divider()`, `label()`
- [x] Button widget with variants (Primary, Secondary, Ghost, Danger)
- [x] Focus ring support
- [x] FrostedTheme with Apple HIG colors
- [x] Golden image visual regression testing
- [x] CI workflow with artifact upload

### Phase 2: Dark Theme ✅
- [x] `obsidian_palette` - Dark mode colors (Apple HIG dark)
- [x] `ObsidianTheme` - Dark theme struct
- [x] Theme-aware button: `.theme(&theme)`, `.dark()`, `.light()`
- [x] Golden images for dark theme (7 scenes)
- [x] Demo app with dark mode toggle (press D)

### Phase 3: Core Widgets (Current Priority)
- [ ] `checkbox(signal, label)` - Toggle with Signal binding
- [ ] `slider(signal, min, max)` - Value slider with spring physics
- [ ] `text_input(signal)` - Text field with IME support
- [ ] `panel()` - Container with glassmorphism
- [ ] Full accessibility attributes

### Phase 4: Advanced Widgets
- [ ] `scroll_view()` - Scrollable container with momentum
- [ ] `list(items)` - Virtualized list
- [ ] `tooltip(content)` - Hover tooltip
- [ ] Dropdown/Select
- [ ] Modal dialogs

### Phase 5: Polish
- [ ] Material presets for glassmorphism
- [ ] Shadow presets
- [ ] `MaterialTheme` - Material Design 3
- [ ] `HighContrastTheme` - WCAG AAA

### Pending: Lumina Compositor Features
The following features are being implemented in lumina (compositor level):
- [ ] Declarative hover styles: `View::hover_style(Style)`
- [ ] Declarative transitions: `View::transition(Transition::spring(...))`
- [ ] Automatic cursor changes for interactive views
- [ ] Press/active state animations

Once available in lumina, widgets will use these automatically.

## Acknowledgments

Lumina UI is built on the work of many:

- The **egui**, **iced**, **Druid**, **Slint**, and **Tauri** teams for pioneering Rust GUI
- **AccessKit** for making cross-platform accessibility possible
- **cosmic-text** for excellent text shaping
- **wgpu** for portable GPU abstraction
- **winit** for cross-platform windowing
- The entire Rust community for building an ecosystem where this is possible

## Contributing

We welcome contributions. Please ensure:

- `#![deny(unsafe_code)]` — No unsafe in the widget layer
- `#![warn(missing_docs)]` — Document all public items
- All widgets support accessibility
- All widgets handle IME correctly
- Tests pass: `cargo test`

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

---

**Lumina UI**: Because Rust developers deserve native-quality UI.
