# Lumina UI

**Type-safe visual infrastructure for Rust.**

[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](LICENSE-MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.94%2B-orange.svg)](https://www.rust-lang.org/)

---

Most desktop software ships an entire web browser just to render its interface. Slack, Discord, VS Code, Spotify, every game launcher — they're Chromium under the hood. Not because a browser engine is the right tool for buttons and text fields, but because the native alternatives weren't good enough. Qt is massive and GPL-encumbered. GTK is Linux-centric. Win32 and Cocoa are platform-locked. Building cross-platform native UI was harder than embedding a 200MB browser runtime, so that's what the industry did.

Hundreds of megabytes of RAM for a chat app. A full JavaScript runtime for a settings panel. GPU context switches between your actual work and the browser's compositor. Users feel it in battery life, startup time, and the sluggishness of apps that are doing almost nothing.

Lumina UI is the native alternative: a GPU-accelerated widget toolkit that works on every platform without shipping Chromium. Built on [Lumina](https://github.com/lumina-rs/lumina)'s rendering infrastructure, it extends Rust's safety guarantees all the way to the pixel.

The point of making that cheap is the software that becomes viable once it is: tools for communities, for science, for education, for places where shipping a browser was never an option.

| Property | What it means |
|----------|---------------|
| **`unsafe_code = "forbid"`** | Zero unsafe in the entire widget layer across every target. Not a guideline — a compiler-enforced invariant. |
| **Consistent GPU rendering** | One rendering pipeline across macOS, Windows, Linux, and WebAssembly; text hinting follows platform conventions. |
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
use lumina::{Color, Radius};
use lumina_ui::prelude::*;

// A frosted glass panel that looks right on every platform
let settings_panel = panel()
    .glass(24.0)                             // Real blur, not compositor-dependent
    .background(Color::WHITE.with_alpha(0.1))
    .border(1.0, Color::WHITE.with_alpha(0.2))
    .corner_radius(Radius::Xl)
    .build(vec![
        label("Settings").title().build(),
        // ... your content
    ]);
```

No platform checks. No fallback code paths. No "on Linux, we skip the blur because Mutter doesn't support it." The same code produces consistent visual effects everywhere.

This is what "native feel, cross-platform" actually means: not lowest-common-denominator, but highest-common-quality.

## Show Me The Code

```rust
use lumina::{ImeContentKind, ImeContentType, View};
use lumina_ui::prelude::*;

fn login_form(email: &TextFieldState, password: &TextFieldState) -> View {
    panel()
        .padding(Space::Xl)
        .gap(Space::Md)
        .build(vec![
            label("Sign In").title().build(),
            text_input(email)
                .placeholder("Email")
                .content_type(ImeContentType::new(ImeContentKind::Email))
                .build(),
            text_input(password)
                .placeholder("Password")
                .content_type(ImeContentType::new(ImeContentKind::Password))
                .build(),
            button("Sign In")
                .variant(ButtonVariant::Primary)
                .build()
                .on_click({
                    let email = email.clone();
                    let password = password.clone();
                    move || authenticate(&email.text(), &password.text())
                }),
        ])
}
```

No DSL. No macros. No ceremony. Just Rust.

## Core Principles

### 1. Accessibility Is Not Optional

Every widget ships with proper screen reader support:

```rust
// Works with VoiceOver, NVDA, and Orca out of the box
let volume_slider = slider(&volume)
    .range(0.0, 100.0)
    .build()
    .label("Volume");
```

We use [AccessKit](https://github.com/AccessKit/accesskit) for cross-platform accessibility. If a widget doesn't work with a screen reader, it's a bug.

### 2. International Users Are First-Class

IME support isn't a feature request—it's a requirement:

```rust
// Japanese, Chinese, Korean input works out of the box
let input = text_input(&name)
    .placeholder("名前を入力") // "Enter your name"
    .build();

// IME composition shows with proper underline
// Cursor positions correctly within composition
// No special configuration needed
```

Tested with real IME input on macOS, Windows, and Linux.

### 3. Native Feel, Cross-Platform

Closed-form spring animations for responsive, tactile motion:

```rust
// Button press animation uses the active theme's spring motion profile
let submit_btn = button("Submit")
    .variant(ButtonVariant::Primary)
    .build()
    .on_click(|| submit());
```

Focus rings, cursor styles, and hover states all follow platform conventions.

### 4. Performance By Design

GPU-accelerated rendering via `wgpu` with built-in virtualization:

```rust
// Virtualized list renders only the visible window of rows
let list = virtual_list(&list_state, items, |index, item| {
    label(format!("{index}: {}", item.data)).build()
})
.build();
```

Minimal allocations. Retained mode with precise invalidation.

## Widget Library

Every widget is a function returning `lumina::View`, takes its state as `Signal<T>`, and ships with an AccessKit role, keyboard activation, focus ring, and a visual test.

**Controls**

| Widget | Description |
|--------|-------------|
| `button` | Primary, secondary, ghost, danger variants |
| `icon_button` | Icon-only button that shows its label as a tooltip |
| `menu_button` | Trigger button opening an anchored popup menu |
| `segmented_control` | Segmented single-choice bar with animated selection, optional per-segment icons, and icon-only mode with automatic hover tooltips |
| `toggle` | Pill switch with a spring-animated knob |
| `checkbox` | Boolean value with a check mark that springs in |
| `radio_button` / `radio_group` | Mutually exclusive selection |
| `slider` | Numeric value with drag, keyboard, and spring physics |
| `widgets::xy_pad` | Two values by direct 2D manipulation |
| `number_input` | Text-first numeric entry with stepper assist and scroll-to-step |
| `select` | Dropdown choice from a list of options |
| `combobox` / `multi_combobox` | Searchable single- and multi-select token/chip dropdowns with fuzzy match highlighting, `+N` overflow/wrap chips, inline clear, descriptions, keywords, and optional custom entry |
| `calendar` / `date_picker` | Inline month/range calendar and direct-entry popover date picker |
| `color_picker` / `widgets::color_swatch` | HSV picker, inline or in a popover |
| `widgets::rotatable` | Alt-drag and keyboard rotation gesture wrapper |
| `interactive_surface` | Clickable/focusable custom container with theme hover/press states |
| `draggable` / `drop_zone` / `drag_preview` | Drag-and-drop builders over Lumina's drag primitives |

**Text**

| Widget | Description |
|--------|-------------|
| `text_input` | Single-line editing with IME, selection, clipboard, undo/redo, password masking, leading/trailing icons, and `.clearable(true)` inline clear button |
| `text_area` | Multi-line editing with the same IME and clipboard support |
| `code_editor` | Virtualized rope-backed editor (`DocumentBuffer`) with `f64` scrolling, pinned gutter, soft-wrap, multi-cursor, diagnostics, and pluggable syntax highlighting |
| `label` | Text with theme typography; `.scalable()` takes the SDF path and `.selectable(true)` enables read-only drag/keyboard selection & clipboard copy |
| `rich_label` | Mixed-style runs via Lumina's `RichText` with opt-in `.selectable(true)` selection & copy |
| `markdown` *(opt-in `markdown` feature)* | Pure-Rust CommonMark + GFM (`pulldown-cmark`): headings, inline `RichText` + clickable links, opt-in `.selectable(true)` text selection & copy, lists/tasks, blockquotes & alert callouts, fenced code blocks with Copy button, rules, and tables |
| `shortcut_label` / `shortcut_overlay` | Platform-aware keyboard shortcut glyphs |
| `validation` | `ValidationRule` trait and built-in rules for form fields |

**Containers and navigation**

| Widget | Description |
|--------|-------------|
| `panel` | Grouping container with glass, border, and shadow from the theme |
| `canvas` | Layout-managed `GpuCanvas` drawing surface with optional interactive `ViewportEvent` input and resize forwarding |
| `foreign_viewport` | Interactive viewport for caller-owned `ForeignTextureId` GPU surfaces (`SetupContext::register_foreign_texture`, `on_pre_render`, and same-frame `ForeignTextureUpdater` resize swaps) |
| `scroll_view` | Self-managed by default (opt-in `.controller(&ctrl)` / `.scroll(&sig)` for programmatic control, `scroll_view_static` for static previews), momentum scrolling, rubber-band overscroll, adaptive scrollbar gutter (`ScrollbarGutter::Auto`), auto-hiding scrollbar |
| `split_view` | Two panes with a draggable divider (decoupled visual width and ergonomic hit zone via `divider_width` / `divider_hit_width`, inset bars, spring collapse) |
| `tabs` | Horizontal tab bar with arrow-key navigation and active indicator |
| `collapsible` / `widgets::disclosure_group` | Collapsible section behind a header |
| `breadcrumb` | Clickable path trail |
| `toolbar` | Icon buttons, separators, and spacers |
| `menu_bar` / `menu` / `ContextMenu` / `edit_menu` | Application menu bar (`AppBuilder::menu_bar`: native macOS screen-top bar or drawn bar), nested menus, standard responder-chain Edit menu, and right-click context menus |
| `status_bar` | Bottom bar with left, center, and right sections |

**Data display**

| Widget | Description |
|--------|-------------|
| `virtual_list` | Only the visible window of rows is built |
| `list_view` | Virtual list plus selection model and keyboard navigation |
| `table` | Virtualized, sortable multi-column grid |
| `command_palette` | Modal `Cmd+K` fuzzy command launcher with matched-character highlighting, grouped sections, shortcut badges, recent items, `ActionRegistry` integration, and programmatic `dispatch_action` |
| `tree_view` | Collapsible hierarchy with optional virtualization and `.decorate_row(...)` full-row drag/drop & wrapper hooks |
| `badge` / `chip` | Inline count and status labels, interactive tags |
| `icon` | Vector glyphs from embedded sets, SVG, or textures |
| `image` | Textures with fit modes and alt text |
| `progress_bar` / `spinner` | Determinate (`0.0..=1.0`) and `.indeterminate(true)` continuous sweep progress bars plus loading spinners |

**Feedback**

| Widget | Description |
|--------|-------------|
| `toast` / `ToastHost` | Queued notifications with auto-dismiss and stacking |
| `alert` | Inline informational, warning, success, or error banner |
| `alert_dialog` / `confirm_dialog` / `input_dialog` / `dialog` | Standard and custom-content modal dialogs with title, body, and actions |
| `empty_state` | Icon, title, description, and optional action for empty content |
| `skeleton` | Animated loading placeholders |
| `error_state` | Icon, message, and optional retry for an error the app holds as a value |

**Overlays** (`overlays` feature)

`Tooltip`, `Popover`, `Dropdown`, and `Modal` are presented through one overlay layer with anchored positioning and outside-dismiss. `Presentation` covers modal, sheet with detents, edge drawer, and fullscreen. Layout compositions (`vstack`, `hstack`, `zstack`, `responsive_grid`, `form`, `page`, `sidebar_layout`, `list_detail`) live in the `layout` module.

## Theming

Every aspect of widget appearance is customizable — either by swapping any of the **19 built-in themes** (`FrostedTheme`, `ObsidianTheme`, `GlassTheme` Light/Dark, `Win11Theme` Light/Dark, `BreezeTheme` Light/Dark, `AdwaitaTheme` Light/Dark, `AquaTheme` + Graphite, `VistaTheme` + Graphite, `HighContrastTheme` Light/Dark, `DefaultTheme`, `EmberTheme`, `SolsticeTheme`) or by loading a `.theme.toml` / `.theme.json` file (behind the `serde` feature):

```rust
use lumina_ui::prelude::*;
use lumina_ui::theme::{GlassTheme, ThemeContext};

// Pair light and dark themes so the app follows OS appearance automatically
ThemeContext::set_current(ThemeContext::new(
    GlassTheme::light(),
    GlassTheme::dark(),
));

// Or load a custom theme from TOML (requires `features = ["serde"]`)
let custom = CustomTheme::from_file("midnight-amber.theme.toml")?;
ThemeContext::set_current(ThemeContext::new(custom.clone(), custom));
```

Widget sub-themes use `Option<Color>` for fallback—unset values inherit from semantic theme colors.

### Themes Are Just Data

A Lumina theme is plain structured data (`ThemeConfig`) — colors, spacing, radii, materials, and spring parameters. Sparse theme files inherit any built-in theme via `base = "..."` and override only what you want:

```toml
# midnight-amber.theme.toml — sparse override inheriting Obsidian
name = "Midnight Amber"
base = "obsidian"

[palette]
amber = "#F1CF88"
amber_ring = "rgba(241, 207, 136, 0.5)"

[materials.panel_glass]
corner_smoothing = 0.6
specular_intensity = 0.35

[colors]
primary = "$amber"
focus_ring = "$amber_ring"

[button]
corner_radius = 12.0

[panel]
material = "$panel_glass"

[timing]
fast = 80
```

**Why this matters:**

- **Community themes are free.** Anyone can share a `.theme.toml` file. No crate to publish, no code to review — just color values and numbers.
- **Platform tracking is fast.** When an OS ships a new visual style, updating a theme file to match is hours of work, not months. It's just colors and numbers — compare, adjust, done.
- **Visual editing & AI generation.** The format is structured data with obvious semantics — edit visually in [Lumina Builder](https://github.com/lumina-rs/lumina-builder)'s Theme Studio or generate a valid `.theme.toml` directly.
- **No runtime cost.** Theme files are parsed once at startup into `CustomTheme` implementing `Theme` — zero overhead compared to built-in themes.

## Keyboard Navigation & Focus

Focus order and keyboard navigation are handled automatically by the engine's `ViewTree` and `AppBuilder`:

- Interactive widgets register as focusable automatically (`Tab` / `Shift+Tab` traverses in tree order; composite controls like `tabs`, `menu_bar`, `table`, `tree_view`, and `radio_group` handle arrow keys).
- Focus rings appear during keyboard navigation and stay hidden after pointer clicks, following desktop conventions.
- Modal overlays (`Modal`, `Sheet`, `Drawer`, `Fullscreen`) trap focus and restore it to the trigger when dismissed.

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
lumina-ui = "0.3"
# Optional: add lumina-engine with default-features = false if you import lower-level
# engine types directly, so lumina-ui keeps control of engine features:
# lumina-engine = { version = "0.3", default-features = false }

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

For floating transparent or borderless launcher-style HUD windows, chain `.transparent(true)`, `.decorations(false)`, and `.window_attributes(...)` on `lumina_ui::app(...)` alongside desktop `lumina_ui::drag_window()` and `lumina_ui::set_window_decorations(bool)` (see `cargo run --example transparent_hud_demo`).

For multi-window desktop applications with shared reactive state and isolated per-window viewports, overlays, and scroll containers, chain `.with_window(WindowSpec::new(...), build)` and `.close_policy(ClosePolicy::...)` on `lumina_ui::app(...)` or open/focus/close windows dynamically via `cx.open_window(...)` / `cx.focus_window(...)` / `cx.close_window(...)` (see `cargo ex multi_window_demo`).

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

## Testing Apps (`lumina_ui::testing`)

Enable the lean CPU-only `test-harness` feature under `[dev-dependencies]` to test widgets, focus order, overlays, IME, shortcuts, and reactive/async flows through real layout and event dispatch in `cargo test` — no GPU or window server required:

```toml
[dev-dependencies]
lumina-ui = { version = "0.3", features = ["test-harness"] }
```

```rust
use std::time::Duration;
use lumina::Signal;
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestError, TestHarness, by_label, by_text};

#[test]
fn button_click_updates_label() -> Result<(), TestError> {
    let count = Signal::new(0u32);
    let c = count.clone();
    let mut harness = TestHarness::new(400, 300, move || {
        let c_click = c.clone();
        vstack([
            label(format!("Count: {}", c.get())).build(),
            button("Increment")
                .build()
                .on_click(move || c_click.set(c_click.get() + 1)),
        ])
        .build()
    })?;

    harness.click(&by_label("Increment"))?;
    harness.run_until_idle(Duration::from_secs(1))?;
    assert!(harness.find(&by_text("Count: 1")).is_ok());
    Ok(())
}
```

Add `test-harness-gpu` when a test also needs offscreen GPU rendering (`render()`, `FidelityReport` drop checks, and same-run `compare_renders` reftests). See [docs/reference/TESTING.md](https://github.com/lumina-rs/lumina-ui/blob/main/docs/reference/TESTING.md) for the full guide.

## AI Agents & Live Inspection (MCP)

`lumina-ui` integrates with [`lumina-devtools`](https://github.com/lumina-rs/lumina-devtools) so AI coding agents (Claude Code, Cursor, Codex) and Lumina Builder's Live Connect can launch, inspect, drive, screenshot, and profile your running app directly over a local WebSocket — no OS input automation or screen-scraping required.

1. Add an opt-in `devtools` feature to your app's `Cargo.toml` (zero overhead in release builds):

```toml
[features]
devtools = ["lumina-ui/devtools"]
```

2. Install the MCP server once and register it with your agent:

```bash
cargo install lumina-devtools --features mcp
claude mcp add lumina -- lumina-mcp   # or add `{"mcpServers":{"lumina":{"command":"lumina-mcp"}}}` to `.mcp.json`
```

3. Instruct your agent (e.g. in `CLAUDE.md` / `AGENTS.md`) to call `launch` with `features: ["devtools"]`, inspect with `list_elements`, drive flows with `click`/`type_text`/`press_key`, and verify with `screenshot`, `check_continuity`, and `get_frame_stats`.

For **browser (`wasm32`)** builds, `--features devtools` wires `lumina-devtools`'s reverse-connect `WasmDevToolsClient`, which dials out to Lumina Builder's **Listen for Browser** mode or `lumina-mcp`'s `listen` tool (`ws://127.0.0.1:9229` by default, configurable via `AppBuilder::devtools_url(...)`, `AppBuilder::devtools_port(...)`, or `?devtools=<port|url|off>` in the page URL) with full input replay, continuity checks, async swapchain screenshots, and automatic reconnect across page reloads.

## Visual Trace Debugging (`trace-capture` / `trace-viewer`)

Enable `--features trace-viewer` (off by default to keep release binaries lean) to embed the 5-lens **Trace Scope** flight-recorder inspector directly in any `lumina-ui` app with zero boilerplate:

- Press **`F10`** (remappable via `AppBuilder::trace_hotkey` / `ACTION_TRACE_SCOPE`) to freeze the rolling 16 MiB binary ring buffer first (preventing observer-effect distortion) and inspect the captured frames across a Frame Filmstrip with anomaly pins, CPU/GPU Flamegraph with rolling-median & A/B baseline ghost diffs + Hotspots view, Spatial Wireframe Heatmap (damage rects, diff churn, render cost), State-Machine & Custom `lumina.swimlane` Swimlanes, and Resource/Batching counters — including any `tracing` spans emitted by your own app code (compose with your own `tracing_subscriber` stack via `AppBuilder::trace_recorder`).
- Use `--features trace-capture` alone (zero WebSocket/`tokio` dependencies) with `F10` or `LUMINA_TRACE_OUT=capture.lumina-trace` (and `LUMINA_TRACE_RING_MB` / `AppBuilder::trace_ring_mb`) to dump `.lumina-trace` files for offline inspection in Lumina Builder Live Connect or Perfetto JSON export.

## Embedded Support

Lumina UI supports Linux-based embedded systems with careful feature gating:

```toml
# For kiosks, HMIs, and embedded displays
[dependencies]
lumina-ui = { version = "0.3", default-features = false, features = ["embedded"] }

```

### Feature Profiles & Lean Binaries

| Profile | Engine footprint | Accessibility backend | Use Case |
|---------|------------------|-----------------------|----------|
| `default` | Desktop (clipboard, SVG, PNG/JPEG/WebP, bundled Inter) | Yes | Desktop apps |
| `desktop` | `default` + `file-dialogs` (`rfd`/`tray-icon`) | Yes | Apps using native file dialogs or system tray |
| `embedded` | DRM/KMS + text, no desktop deps | No | Pi, kiosks, HMIs |

To trim a text-only app even further, set `default-features = false` and opt into only the capabilities you use (omitting `svg`, `raster-images`, or `default-fonts` when unused; add `raster-images-extra` for BMP/TIFF/ICO/TGA/QOI/PNM/DDS/Farbfeld, `pdf` for pure-Rust zero-GPU vector PDF 1.7 export via `export_themed_view_to_pdf` and `PdfDocument`, `markdown` for the pure-Rust `pulldown-cmark` `markdown(...)` widget, `i18n` for pure-Rust ICU4X formatting, 15 non-Gregorian calendars, CLDR RTL directionality, and `MessageCatalog` hooks, or `fluent` for Project Fluent `.ftl` bundles with built-in ICU4X functions — see [docs/reference/INTERNATIONALIZATION.md](https://github.com/lumina-rs/lumina-ui/blob/main/docs/reference/INTERNATIONALIZATION.md)). Every default widget module relies on linker dead-code elimination — optional parser/codec dependencies stay behind opt-in features so default and embedded binaries remain lean. Text-free extreme-constraint builds (icon-only displays, pre-rendered assets) compose `lumina-engine` directly with its `embedded-minimal` profile; a widget toolkit without text isn't a meaningful product.

### Target Platforms

- Raspberry Pi 4+ (Vulkan/GLES)
- NVIDIA Jetson (Vulkan)
- Industrial Linux SBCs with GPU
- Kiosks, HMIs, automotive displays

**Note:** Requires Linux with GPU support. Not suitable for bare metal/RTOS or microcontrollers.

## Roadmap

The detailed implementation plan lives in [docs/implementation_plans/IMPLEMENTATION_PLAN.md](https://github.com/lumina-rs/lumina-ui/blob/main/docs/implementation_plans/IMPLEMENTATION_PLAN.md).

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

- **Feature gating discipline** — optional dependencies and heavy capabilities (image codecs, SVG, file dialogs, devtools, serde) stay behind feature flags to protect binary size for minimal and embedded builds; pure-Rust widgets rely on dead-code elimination by the linker
- **AI contributions** — welcome, with clear standards for documentation, code clarity, and visual tests
- **Platform vendor contributions** — the feature gate architecture lets organizations like Apple, Google, KDE, or System76 contribute platform-specific features independently, without affecting other users' binaries or requiring universal consensus

### Quick Reference

- `unsafe_code = "forbid"` — No unsafe in the widget layer across every target
- `missing_docs = "warn"` — Document all public items
- `unwrap_used` / `expect_used` / `panic` denied in library code (`cargo lint`)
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

### Third-party notices

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for attribution notices covering the built-in Feather/Lucide-derived SVG icon set (`src/icons/`) and transitive bundled assets.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

---

**Lumina UI**: Native UI without the browser. From state to pixel, the compiler has your back.
