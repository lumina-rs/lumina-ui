# Lumina UI

**Type-safe visual infrastructure for Rust.**

[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](LICENSE)
[![Rust Version](https://img.shields.io/badge/rust-1.94%2B-orange.svg)](https://www.rust-lang.org/)

---

Most desktop software ships an entire web browser just to render its interface. Slack, Discord, VS Code, Spotify, every game launcher — they're Chromium under the hood. Not because a browser engine is the right tool for buttons and text fields, but because the native alternatives weren't good enough. Qt is massive and GPL-encumbered. GTK is Linux-centric. Win32 and Cocoa are platform-locked. Building cross-platform native UI was harder than embedding a 200MB browser runtime, so that's what the industry did.

Hundreds of megabytes of RAM for a chat app. A full JavaScript runtime for a settings panel. GPU context switches between your actual work and the browser's compositor. Users feel it in battery life, startup time, and the sluggishness of apps that are doing almost nothing.

Lumina UI is the native alternative: a GPU-accelerated widget toolkit that works on every platform without shipping Chromium. Built on [Lumina](https://github.com/lumina-rs/lumina)'s rendering infrastructure, it extends Rust's safety guarantees all the way to the pixel.

The point of making that cheap is the software that becomes viable once it is: tools for communities, for science, for education, for places where shipping a browser was never an option.

| Property | What it means |
|----------|---------------|
| **`#![deny(unsafe_code)]`** | Zero unsafe in the entire widget layer. Not a guideline — a compiler-enforced invariant. |
| **Deterministic rendering** | Same code produces the same pixels on every platform. Visual output is a pure function of state. |
| **Typed state** | `Signal<T>` means your UI state is checked at compile time. No stringly-typed attributes, no nil widget refs at runtime. |
| **Accessible by construction** | Every widget carries `Role`, `label`, and keyboard support. Accessibility isn't a feature — it's a protocol that widgets must implement to be complete. |
| **Smaller attack surface** | No HTML parser, no JS runtime, no cookies. XSS, CSRF, clickjacking, and prototype pollution are structurally impossible — not mitigated, eliminated. No inherited browser CVEs. |

This is infrastructure you can build on without looking inside.

## Standing on shoulders

Lumina UI exists because of work the Rust community already did:

- **egui** proved that productive, ergonomic UI development was possible in Rust
- **iced** brought the elegant Elm architecture with beautiful, clean APIs
- **Druid** advanced GUI research and its ideas live on in Xilem
- **Slint** showed that declarative UI with a custom language could deliver native performance
- **Floem** demonstrated fine-grained signal reactivity driving a retained tree at editor scale, powering Lapce
- **Tauri** made cross-platform desktop apps accessible to web developers everywhere

Lumina UI's own focus is narrower: safety guarantees, accessibility, internationalization, and native feel.

## How it works

Lumina UI is built on [Lumina](https://github.com/lumina-rs/lumina), a GPU-accelerated compositor designed from the ground up for these properties:

| Problem | How Others Fail | Lumina UI |
|---------|-----------------|----------------|
| **Text Quality** | Blurry, pixelated, poor HiDPI | Shaped and rasterized in pure Rust (cosmic-text + swash) at the display's scale: hinted glyphs (on macOS, only at the small sizes the system hints its own) on whole device pixels, positioned to a quarter pixel. Optional distance-field text (`text-sdf`) stays sharp while it scales |
| **IME Support** | Broken, awkward, or missing | First-class composition display, cursor positioning, platform integration |
| **Accessibility** | Often missing entirely | Every widget has AccessKit integration from day one |
| **Native Feel** | Web-like animations, wrong cursors | Spring physics, platform-appropriate styling, correct focus rings |
| **Developer Experience** | DSLs, macros, boilerplate | Pure Rust, builder pattern, strong types |
| **Performance** | CPU-hungry redraws | GPU-accelerated, virtualized lists, retained mode with precise invalidation |

### Completing the Visual Effects Story

[Lumina's README](https://github.com/lumina-rs/lumina#consistent-visual-effects-everywhere) explains why visual effects have historically varied across platforms: tightly integrated stacks can mandate GPU capabilities, while Windows APIs keep changing and Linux compositors each do their own thing.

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

Spring physics animations for responsive, tactile motion:

```rust
// Button press animation uses spring physics
// Matches the tactile feel of native controls
let button = Button::primary("Submit")
    .on_click(|| submit());

// Spring parameters in theme:
// duration: 0.2, bounce: 0.0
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

Every widget is a function returning `lumina::View`, takes its state as `Signal<T>`, and ships with an AccessKit role, keyboard activation, focus ring, and a visual test.

**Controls**

| Widget | Description |
|--------|-------------|
| `button` | Primary, secondary, ghost, danger variants |
| `icon_button` | Icon-only button that shows its label as a tooltip |
| `toggle` | Pill switch with a spring-animated knob |
| `checkbox` | Boolean value with a check mark that springs in |
| `radio_button` / `radio_group` | Mutually exclusive selection |
| `slider` | Numeric value with drag, keyboard, and spring physics |
| `xy_pad` | Two values by direct 2D manipulation |
| `number_input` | Text-first numeric entry with stepper assist and scroll-to-step |
| `select` | Dropdown choice from a list of options |
| `color_picker` / `color_swatch` | HSV picker, inline or in a popover |
| `rotatable` | Alt-drag and keyboard rotation gesture wrapper |
| `draggable` / `drop_zone` / `drag_preview` | Drag-and-drop builders over Lumina's drag primitives |

**Text**

| Widget | Description |
|--------|-------------|
| `text_input` | Single-line editing with IME, selection, clipboard, undo/redo, password masking |
| `text_area` | Multi-line editing with the same IME and clipboard support |
| `label` | Text with theme typography; `.scalable()` takes the SDF path |
| `rich_label` | Mixed-style runs via Lumina's `RichText` |
| `shortcut_label` / `shortcut_overlay` | Platform-aware keyboard shortcut glyphs |
| `validation` | `ValidationRule` trait and built-in rules for form fields |

**Containers and navigation**

| Widget | Description |
|--------|-------------|
| `panel` | Grouping container with glass, border, and shadow from the theme |
| `scroll_view` | Momentum scrolling, rubber-band overscroll, auto-hiding scrollbar |
| `split_view` | Two panes with a draggable divider |
| `tabs` | Horizontal tab bar with arrow-key navigation and active indicator |
| `disclosure_group` | Collapsible section behind a header |
| `breadcrumb` | Clickable path trail |
| `toolbar` | Icon buttons, separators, and spacers |
| `menu_bar` / `menu` | Application menu bar and nested menus with sections and separators |
| `status_bar` | Bottom bar with left, center, and right sections |

**Data display**

| Widget | Description |
|--------|-------------|
| `virtual_list` | Only the visible window of rows is built |
| `list_view` | Virtual list plus selection model and keyboard navigation |
| `table` | Virtualized, sortable multi-column grid |
| `tree_view` | Collapsible hierarchy |
| `badge` / `chip` | Inline count and status labels, interactive tags |
| `icon` | Vector glyphs from embedded sets, SVG, or textures |
| `image` | Textures with fit modes and alt text |
| `progress_bar` / `spinner` | Determinate and indeterminate loading |

**Feedback**

| Widget | Description |
|--------|-------------|
| `toast` / `ToastHost` | Queued notifications with auto-dismiss and stacking |
| `alert_dialog` / `confirm_dialog` / `input_dialog` | Standard dialogs with title, body, and actions |
| `empty_state` | Icon, title, description, and optional action for empty content |
| `skeleton` | Animated loading placeholders |
| `error_state` | Icon, message, and optional retry for an error the app holds as a value |

**Overlays** (`overlays` feature)

`Tooltip`, `Popover`, `Dropdown`, and `Modal` are presented through one overlay layer with anchored positioning and outside-dismiss. `Presentation` covers modal, sheet with detents, edge drawer, and fullscreen. Layout compositions (`vstack`, `hstack`, `zstack`, `responsive_grid`, `form`, `page`, `sidebar_layout`, `list_detail`) live in the `layout` module.

## Theming

Every aspect of widget appearance is customizable:

```rust
use lumina_ui::{DefaultTheme, ThemeColors, ButtonTheme};
use lumina::Color;

let theme = DefaultTheme {
    colors: ThemeColors {
        primary: Color::hex(0x7C3AED),    // Purple brand
        background: Color::hex(0xFAFAFA), // Light gray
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

### Themes Are Just Data

A Lumina theme is plain structured data — colors, spacing, radii, spring parameters. No code, no shaders, no platform bindings. This means themes can be shared as simple text files:

```toml
# studio.theme.toml — drop this in for a clean light glass theme
name = "Studio Light"
dark = false

[colors]
accent = "#007AFF"
accent_hover = "#0066CC"
accent_pressed = "#004C99"
accent_subtle = "rgba(0, 122, 255, 0.10)"
background = "#FFFFFF"
background_secondary = "#F2F2F7"
background_tertiary = "#FFFFFF"
surface = "#FFFFFF"
surface_elevated = "#FFFFFF"
text_primary = "#1D1D1F"
text_secondary = "#86868B"
text_tertiary = "#AEAEB2"
text_disabled = "#C7C7CC"
text_on_accent = "#FFFFFF"
border = "rgba(0, 0, 0, 0.10)"
border_focused = "#007AFF"
divider = "#C6C6C8"
focus_ring = "rgba(0, 122, 255, 0.40)"
selection = "rgba(0, 122, 255, 0.25)"
error = "#FF3B30"
warning = "#FF9500"
success = "#34C759"

[spacing]
unit = 4.0
sm = 8.0
md = 12.0
lg = 16.0
xl = 24.0

[radii]
sm = 6.0
md = 8.0
lg = 12.0
xl = 16.0
full = 9999.0

[typography]
font_size_base = 13.0
font_size_sm = 12.0
font_size_lg = 17.0
font_weight_regular = 400
font_weight_medium = 500
line_height_normal = 1.4

[shadows.raised]
softness = 8.0
offset = [0.0, 2.0]
color = "rgba(0, 0, 0, 0.10)"

[shadows.floating]
softness = 16.0
offset = [0.0, 4.0]
color = "rgba(0, 0, 0, 0.15)"

[shadows.modal]
softness = 24.0
offset = [0.0, 8.0]
color = "rgba(0, 0, 0, 0.20)"

[materials.panel]
blur_radius = 20.0
vibrancy = 1.8
brightness = 0.05
tint = [1.0, 1.0, 1.0, 0.72]
noise_intensity = 0.025

[materials.sidebar]
blur_radius = 40.0
vibrancy = 1.5
brightness = -0.05
tint = [0.9, 0.9, 0.92, 0.9]
noise_intensity = 0.035

[materials.popover]
blur_radius = 30.0
vibrancy = 1.3
tint = [1.0, 1.0, 1.0, 0.4]
noise_intensity = 0.02

[animation.spring]
snappy = { duration = 0.15, bounce = 0.0 }
smooth = { duration = 0.25, bounce = 0.0 }
bouncy = { duration = 0.3, bounce = 0.3 }
gentle = { duration = 0.4, bounce = 0.0 }

[button]
height = 28.0
corner_radius = 6.0
press_scale = 0.97
font_size = 13.0
font_weight = 500
padding_x = 12.0

[text_input]
height = 22.0
corner_radius = 4.0
cursor_width = 1.0
cursor_blink_rate = 500.0

[checkbox]
box_size = 14.0
corner_radius = 4.0
border_width = 1.0

[slider.thumb]
idle = { size = 20.0, material = "solid" }
pressed = { size = 26.0, material = "glass" }
```

**Why this matters:**

- **Community themes are free.** Anyone can share a `.theme.toml` file. No crate to publish, no code to review — just color values and numbers.
- **Platform tracking is fast.** When an OS ships a new visual style, updating a theme file to match is hours of work, not months. It's just colors and numbers — compare, adjust, done.
- **AI can generate themes.** The format is structured data with obvious semantics. Ask any LLM "create a warm dark theme with orange accents" and it can produce a valid theme file. This extends to the upcoming Lumina Builder — describe your design, get a working theme.
- **No runtime cost.** Theme files are parsed once at startup and become the same `Theme` trait objects as built-in themes. Zero overhead compared to hardcoded Rust.

Built-in themes (`FrostedTheme`, `ObsidianTheme`) are just pre-populated instances of this same data. They have no special status.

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
lumina-engine = "0.1"   # the library is still `use lumina::…`
lumina-ui = "0.1"

# Cargo ignores [profile.release] in dependency crates, so add this to your
# app's Cargo.toml for lean binaries. Lumina renders on the GPU, so
# opt-level = "z" cuts native binary size nearly in half with negligible
# frame-time impact.
[profile.release]
opt-level = "z"
lto = "fat"
codegen-units = 1
panic = "abort"
strip = "symbols"
```

```rust
use lumina_ui::prelude::*;

fn main() {
    lumina_ui::app("My App")
        .size(800, 600)
        .build(|_cx| {
            vstack([
                label("Hello, Lumina!").title().build(),
                button("Save").variant(ButtonVariant::Primary).build(),
            ])
            .gap(Space::Lg)
            .build()
        })
        .run()
        .expect("failed to run app");
}
```

Note what the snippet does not contain: no pixel sizes, no colours, no font
sizes. `.title()` asks the theme's type ramp for a title, `Space::Lg` asks its
spacing scale for a large step, and a stack that says nothing about its gap
gets the ordinary one. Change the theme and every one of those re-resolves.

For a complete screen to copy from — a form, a toggle, and an action row, still
with no measured values — run:

```bash
cargo run --example starter
```

## Why Not Just Use Native Platform Toolkits?

Platform-native toolkits (SwiftUI, WinUI, GTK) are strong choices when targeting a single OS. Lumina UI makes a different trade-off:

- **Cross-platform**: Lumina targets macOS, Windows, Linux, and WebAssembly from a single codebase
- **Rust ecosystem**: Use any Rust library for business logic, networking, and data processing
- **Memory safety**: No null pointer exceptions, no use-after-free, no data races
- **Single codebase**: One UI codebase and consistent rendering across every platform

If you only target one OS, its native toolkit is a great choice. If you want Rust's guarantees with native-quality UI everywhere, Lumina is for you.

## How We Fit In

Each Rust GUI library makes different trade-offs. Here's how Lumina UI compares—not to suggest others are inferior, but to help you choose the right tool:

| | Lumina UI | egui | iced | Slint | Floem |
|---|---|---|---|---|---|
| Rendering | GPU (wgpu) | GPU (wgpu/glow) | GPU (wgpu) | GPU/Software | GPU (wgpu) + CPU fallback |
| Architecture | Retained | Immediate | Elm-like | Declarative DSL | Retained + signals |
| Best For | Native-feel apps | Prototypes, tools | Elm fans, clean code | Embedded, designers | Editor-scale tools |
| IME Support | Full | Improving | Improving | Full | Partial |
| Accessibility | AccessKit | In progress | In progress | Full | Not yet |
| Learning Curve | Low (pure Rust) | Very low | Medium | Medium (DSL) | Medium |

**When to choose something else:**
- **egui**: Best for debug UIs, game tools, and rapid prototyping where immediate mode shines
- **iced**: Best if you love Elm's architecture and want functional, predictable state management
- **Slint**: Best for embedded systems or when designers need visual tooling
- **Floem**: Best for editor-style applications with huge virtualized lists — it powers Lapce and shares Lumina's fine-grained-reactivity architecture, though accessibility and a stable release cadence are still ahead of it

## Embedded Support

Lumina UI supports Linux-based embedded systems with careful feature gating:

```toml
# For kiosks, HMIs, and embedded displays
[dependencies]
lumina-ui = { version = "0.1", default-features = false, features = ["embedded"] }

```

### Feature Profiles & Lean Binaries

| Profile | Engine footprint | Accessibility backend | Use Case |
|---------|------------------|-----------------------|----------|
| `default` | Desktop (clipboard, SVG, PNG/JPEG/WebP, bundled Inter) | Yes | Desktop apps |
| `desktop` | `default` + `ime` + `file-dialogs` (rfd/tray) | Yes | Apps using native file dialogs |
| `embedded` | DRM/KMS + text, no desktop deps | No | Pi, kiosks, HMIs |

To trim a text-only app even further, set `default-features = false` and opt into only the capabilities you use (omitting `svg`, `raster-images`, or `default-fonts` when unused; add `raster-images-extra` for GIF/BMP/TIFF/ICO/TGA/QOI/PNM/DDS/Farbfeld). Every profile compiles the full widget set — the linker strips what an app doesn't use. Text-free extreme-constraint builds (icon-only displays, pre-rendered assets) compose lumina directly with its `embedded-minimal` profile; a widget toolkit without text isn't a meaningful product.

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

The detailed implementation plan has been moved to [docs/implementation_plans/IMPLEMENTATION_PLAN.md](docs/implementation_plans/IMPLEMENTATION_PLAN.md).

## Acknowledgments

Lumina UI is built on the work of many:

- The **egui**, **iced**, **Druid**, **Slint**, **Floem**, and **Tauri** teams for pioneering Rust GUI
- **AccessKit** for making cross-platform accessibility possible
- **cosmic-text** for excellent text shaping
- **wgpu** for portable GPU abstraction
- **winit** for cross-platform windowing
- The entire Rust community for building an ecosystem where this is possible

## Contributing

Bug reports and feature requests are welcome without a patch — open an [issue](https://github.com/lumina-rs/lumina-ui/issues). See [CONTRIBUTING.md](CONTRIBUTING.md) for the full guide, including:

- **Feature gating discipline** — new widgets and dependencies must be behind feature flags to protect binary size for embedded and minimal builds
- **AI contributions** — welcome, with clear standards for documentation, code clarity, and visual tests
- **Platform vendor contributions** — the feature gate architecture lets organizations like Apple, Google, KDE, or System76 contribute platform-specific features independently, without affecting other users' binaries or requiring universal consensus

### Quick Reference

- `#![deny(unsafe_code)]` — No unsafe in the widget layer
- `#![warn(missing_docs)]` — Document all public items
- All widgets support accessibility (`Role`, `label`, keyboard navigation)
- All widgets handle IME correctly
- Tests pass: `cargo test`
- Visual changes require visual tests

## AI built, human stewarded

Lumina UI is written with AI, and stewarded by a person. Direction, architecture,
review, and the decision to merge anything are human, and someone who can say
why the code is there answers for it when it turns out to be wrong.

That is said here rather than left to be inferred from the commit history.
Judge it the way you would judge any dependency you are thinking of taking on:
read the source, run the tests, point it at the thing you actually need to
build. Where it falls short, [open an issue](https://github.com/lumina-rs/lumina-ui/issues)
and it gets fixed.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

---

**Lumina UI**: Native UI without the browser. From state to pixel, the compiler has your back.
