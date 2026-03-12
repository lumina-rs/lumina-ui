# User Landscape — Who Lumina Serves After the Gaps Close

This document maps the concrete categories of applications and developers that Lumina + lumina-ui can serve once the five rendering gaps documented in `RENDERING_GAPS.md` are closed (~1,934 LOC). It is an honest assessment — not aspirational marketing — grounded in what the codebase actually delivers.

---

## The Capability Baseline (Post-Gaps)

After the gaps close, the combined stack provides:

- **SDF rendering** of rects, ellipses, arcs, polygons (24v), lines — analytically crisp at any scale
- **Material system** with orthogonal blur, gradient, shadow, specular, displacement, ripple, reveal — freely composable per quad
- **SVG icons and images** via resvg rasterization with DPI-aware caching and tinting
- **Stencil clip shapes** for non-rectangular content masking
- **Post-process effects** for user-defined color grading and filters
- **Native text editing** with IME, undo, rich text, shaping, selection, accessibility announcements
- **17+ widgets** (buttons, inputs, sliders, lists, tabs, menus, trees, color pickers, toasts) with 3 themes and 11 platform abstractions
- **Spring animations** at 240Hz simulation, decoupled from render rate
- **50K+ shapes at 60fps**, single draw call, zero-copy GPU pipeline
- **Accessibility** via AccessKit (desktop) and ARIA (web) with 40+ semantic roles
- **Platforms**: Linux/Vulkan (primary), macOS/Metal, Windows/DX12, Web/WebGPU — same pixels everywhere

This is a specific capability set. Some things it handles exceptionally well. Some things it doesn't handle at all. The user landscape follows from that.

---

## Tier 1: Strong Fit — Lumina Is the Right Choice

These are application categories where Lumina's specific strengths directly address the developer's core problems and where alternative toolkits have clear disadvantages.

### Desktop Applications with Visual Polish Requirements

**Who**: Developers building productivity tools, creative software, dashboards, or any desktop application where visual quality is a product differentiator — not just functional correctness.

**Why Lumina**: The material system is the differentiator. Backdrop blur, glass effects, soft shadows, specular highlights, and displacement are first-class material properties, not multi-pass hacks. A frosted sidebar with vibrancy is one style property. A glassmorphic modal is a panel with `backdrop(24.0)`. This visual vocabulary is available identically on Linux, Windows, macOS, and Web — no platform-specific code paths.

No other Rust UI toolkit provides this. egui renders immediate-mode rectangles. Iced uses wgpu but doesn't expose material effects. Slint has a fixed visual style. Qt requires C++ bindings and platform-specific blur APIs. Electron gets you CSS blur but at 200MB+ runtime cost.

**Concrete examples**: Note-taking apps, project management tools, music production UIs, photo editors, financial dashboards, IDE-like developer tools.

**What they'd use**: Panel with glass effects, rich text labels, virtualized lists (10K+ items at 60fps), tab navigation, tree views for hierarchical data, toast notifications, slider controls, color pickers, dropdown menus, keyboard shortcuts.

### Linux-First Applications

**Who**: Developers who target Linux as their primary platform — SteamOS/Steam Deck, embedded Linux, kiosks, digital signage, or simply developers who are tired of Linux being the afterthought port.

**Why Lumina**: Linux/Vulkan is the *primary* target, not a secondary port. Wayland-native architecture. No X11 assumptions. SteamOS optimization for battery-efficient rendering. Planned DRM/KMS direct rendering for embedded (no compositor required). The visual effects that usually require compositor cooperation (blur, vibrancy) work without it — Lumina does its own compositing.

This matters because Linux desktop visual quality has historically been limited by fragmented compositor support. KWin, Mutter, Sway, and wlroots all handle effects differently (or not at all). Lumina sidesteps this entirely.

**Concrete examples**: Steam Deck overlays, Linux desktop utilities, point-of-sale terminals, industrial control panels, digital signage, automotive infotainment, media center UIs.

**What they'd use**: Full widget set, theme system (Frosted for light, Obsidian for dark), spring animations, scroll physics, accessibility (required for public-facing kiosks in many jurisdictions).

### Cross-Platform Applications with Pixel-Perfect Consistency

**Who**: Developers who need the *exact same visual output* on every platform — not "similar" or "native-looking on each" but identical pixels.

**Why Lumina**: Deterministic rendering. Same state produces the same pixels on Linux, macOS, Windows, and WebAssembly. No platform-specific rendering paths. No font substitution surprises. No compositor-dependent blur quality. The theme system controls visual output completely — switching between Frosted/Obsidian/custom themes is a signal change, not a platform negotiation.

This is architecturally impossible with native toolkit wrappers (which render differently per platform by design) and difficult with Electron (which delegates to each OS's Chromium instance).

**Concrete examples**: Design tools (Figma-like), collaborative apps where users on different platforms must see the same thing, branded applications with strict visual guidelines, testing/QA tools where visual consistency matters.

### Web Applications via WebGPU

**Who**: Developers building performance-critical web UIs — dashboards with thousands of data points, interactive visualizations, creative tools, or applications where canvas/DOM rendering bottlenecks are a real constraint.

**Why Lumina**: WebGPU is a first-class target. Same codebase compiles to WASM and renders via WebGPU (with WebGL2 fallback). The 50K shape throughput means data-heavy dashboards render smoothly without the DOM overhead. Blur effects, spring animations, and the full widget set work identically in-browser.

The WASM binary is ~4MB in release mode. Not zero, but competitive with a React app bundle. SVG support via resvg adds ~2-3MB (behind a feature flag).

**Concrete examples**: Analytics dashboards, real-time monitoring UIs, collaborative whiteboards, browser-based creative tools, embedded widgets in existing web apps.

**What they'd use**: Virtualized lists for data tables, scroll views with momentum physics, charts (once arc rendering enables pie/donut/radial), theming with runtime switching, accessibility via ARIA bridge.

### Embedded / Kiosk / Single-Purpose Displays

**Who**: Developers building UIs for fixed-function devices — point-of-sale, industrial panels, vehicle infotainment, medical device interfaces, museum exhibits.

**Why Lumina**: Small binary (~2MB), no runtime dependencies (no GLib, no Chromium, no JVM), direct GPU rendering via Vulkan. Planned DRM/KMS support means no window manager required. Accessibility is built in (relevant for public-facing ADA/WCAG compliance). Theme system supports high-contrast modes for outdoor/bright environments.

**Concrete examples**: Retail POS interfaces, factory floor dashboards, smart home control panels, digital menu boards, ATM interfaces.

---

## Tier 2: Good Fit — Lumina Works Well With Some Caveats

These are categories where Lumina is competitive but has specific limitations developers should be aware of.

### Data Visualization Applications

**Who**: Developers building chart-heavy dashboards, analytics tools, or scientific visualization UIs.

**Post-gap state**: Arc rendering enables pie charts, donut charts, progress rings, gauges, and radial layouts. Gradients (linear, radial, conic with 8 stops and Oklab interpolation) cover heatmaps and color-coded displays. 50K shapes at 60fps handles large scatter plots and dense data displays. SVG support enables custom chart icons and annotations.

**Caveat**: No arbitrary path rendering. Line charts with Bezier-smoothed curves between points are not possible natively — they'd need to be approximated with many small line segments or rasterized to texture. Lumina is not a charting library; it's a UI toolkit that can host charts. For highly complex scientific visualization (3D surface plots, contour lines, vector fields), a dedicated library rendered to texture and displayed via `View::image()` is the right architecture.

**What works well**: Bar charts (rectangles), pie/donut charts (arcs), sparklines (line segments), gauges (arcs), progress indicators (arcs), data tables (virtualized lists), tooltip overlays.

**What doesn't**: Smooth Bezier curves between data points, complex SVG-based chart annotations rendered as interactive elements (they'd be rasterized bitmaps, not interactive views).

### Game UI / HUD Overlays

**Who**: Game developers who need polished in-game UI — inventory screens, settings menus, health bars, minimaps, dialogue systems.

**Why it works**: The performance profile matches game requirements — zero-allocation hot path, single draw call, decoupled simulation/render loops. Spring animations feel organic for game menus. Material effects (glass, displacement, ripple) can create distinctive game-specific aesthetics. The wobbly edges and grunge texture support enable stylized, non-corporate UI.

**Caveat**: Lumina is 2D only. It doesn't render 3D scenes. It's a UI layer that composites over whatever the game engine renders. Integration requires sharing the wgpu device or rendering to a texture that the game engine composites. This is straightforward architecturally but requires plumbing work per engine.

No particle systems, no skeletal animation, no physics simulation (beyond spring animations). These belong in the game engine, not the UI toolkit.

### Form-Heavy Business Applications

**Who**: Developers building internal tools, admin panels, CRM interfaces, ERP frontends.

**Post-gap state**: Text input with validation, select dropdowns, checkboxes, radio groups (Phase 3.12), tabs, tree views, virtualized lists, tables (Phase 3.13), dialogs (Phase 3.13), toast notifications. Theme system supports density scaling (compact/normal/spacious) for information-dense layouts.

**Caveat**: The widget set is still growing. Phase 3.12 (toggle, radio, progress bar, text area, number input) and Phase 3.13 (split view, table, dialog) must land before form-heavy apps have a complete toolkit. Date pickers, autocomplete inputs, and drag-and-drop list reordering are not yet planned.

For teams that need a complete widget set *today*, Qt or web-based solutions have a broader catalog. Lumina's advantage is that what exists is high-quality (accessible, themed, animated) — it just doesn't cover everything yet.

### Creative / Design Tools

**Who**: Developers building image editors, vector editors, layout tools, or design applications.

**Post-gap state**: SVG rendering (rasterized to texture), image display with fit modes, color picker with proper hue wheel (arc rendering), zoom/pan (View transforms), keyboard shortcuts, undo/redo (built into text system, pattern applicable to any command history).

**Caveat**: No native vector path editing. Users can't draw Bezier curves on a canvas and manipulate control points — that's path rendering, which Lumina doesn't have. A vector design tool would need to render its canvas content via a path library (lyon, vello) to a texture, then display that texture via Lumina. The surrounding UI (toolbars, property inspectors, layer panels, menus) would be Lumina widgets.

This is actually a viable architecture — Figma uses a similar split between its rendering engine and its UI chrome. But it means Lumina isn't a complete solution for the creative canvas itself.

---

## Tier 3: Possible But Not Ideal

### Mobile Applications (iOS / Android)

**State**: iOS and Android are planned but not yet implemented. The architecture supports them (Metal/Vulkan), but platform integration (native keyboard, system notifications, app lifecycle, gesture recognizers) requires significant work beyond rendering.

**When it makes sense**: Cross-platform apps where visual consistency matters more than native platform feel. A music production app that looks the same on iPad and desktop. A kiosk app deployed on Android tablets.

**When it doesn't**: Apps that should feel native to each platform. iOS users expect UIKit gesture semantics and system-level integration that Lumina doesn't replicate. For apps where "feeling native" is paramount, SwiftUI / Jetpack Compose are better choices.

### Document Editors / Word Processors

**State**: Text editing is native-quality (IME, selection, undo, rich text). But document layout — multi-column text flow, embedded images with text wrap, footnotes, headers/footers, pagination — is not in scope. Lumina is a UI toolkit, not a typesetting engine.

**What works**: Code editors (single-font, line-based), Markdown editors with preview pane, note-taking apps with basic formatting. The text area widget (Phase 3.12) handles multi-line input with scrolling.

**What doesn't**: WYSIWYG document editing with complex layout. That requires a layout engine (like a browser's or a purpose-built one) on top of Lumina's text primitives.

---

## Tier 4: Not the Right Tool

### 3D Applications

Lumina is a 2D compositor. The Z-axis is for layering, not perspective projection. 3D modeling, CAD, scientific 3D visualization — these need a 3D renderer. Lumina can provide the UI around a 3D viewport (menus, inspectors, toolbars) but not the viewport itself.

### Applications That Must Look Native Per Platform

If the goal is "looks like a macOS app on macOS and a Windows app on Windows," Lumina's value proposition (same pixels everywhere) is a liability. Native toolkit wrappers or platform-specific frameworks serve this goal better.

That said, Lumina's theme system is designed for platform adaptation. A macOS-style theme (Frosted), a Windows-style theme (Fluent), and a Linux-style theme (Adwaita) could approximate native appearance. But "approximate" is not "identical" — system-level integration (file dialogs, menu bars, window decorations) remains platform-specific.

### Websites / Content-Heavy Web Pages

Lumina compiles to WASM and renders to a canvas element. It cannot interop with the DOM, render HTML content, or participate in CSS layout. It's appropriate for *application UIs* delivered via the web, not for content websites.

---

## The Developer Persona Map

| Persona | Primary Need | Lumina's Answer |
|---------|-------------|-----------------|
| **Indie app developer** (1-3 person team) | Ship a polished desktop app without a massive framework | Full widget set + visual effects + accessibility in a single crate |
| **Linux desktop developer** | Native-quality UI without GTK/Qt dependency | Vulkan-first, Wayland-native, no C dependencies |
| **Game UI developer** | Performant HUD/menu overlays | 50K shapes/60fps, spring animations, stylized rendering |
| **Dashboard/analytics developer** | Data-dense UIs that stay responsive | Virtualized lists, arc charts, 50K shapes, WebGPU deployment |
| **Embedded/kiosk developer** | Minimal-dependency UI on fixed hardware | 2MB binary, no runtime, DRM/KMS planned, a11y for compliance |
| **Rust OS developer** | Rendering layer for the desktop shell | DRM/KMS + material system + widgets; ~280 LOC Lumina addition + ~3K LOC shell compositor crate |
| **Cross-platform team** | One codebase, identical output everywhere | Deterministic rendering, platform-abstract themes |
| **Rust framework author** | Rendering infrastructure to build on | Lumina as a library, not a framework — compositor API exposed |

### The Framework Author Angle

Lumina's README positions it as infrastructure that other frameworks can build on:

> *"GPU rendering, text shaping, layout, accessibility, visual effects — every UI framework solves these problems from scratch. Each team rebuilds the same hard infrastructure independently. Lumina is the shared foundation."*

This is a real use case. A framework like Dioxus or Iced could use Lumina as its rendering backend, gaining the material system, text editing, and accessibility bridge without building them. The Compositor API is exposed alongside the higher-level Renderer API for exactly this purpose.

Whether framework authors will adopt a shared rendering layer is an ecosystem question, not a technical one. But the API is designed for it.

---

## What Changes in Each Phase

### After Phase 3.11 (Icons + Images) — ~778 LOC

The widget set becomes **application-grade**. Before this, every widget uses Unicode glyphs for icons — functional but not shippable. After:

- Menu items have proper icons
- Toolbars are viable
- Tree views show file/folder icons
- Avatars and thumbnails appear in lists
- Applications can display branding and imagery

**Unlocked personas**: Anyone building a real application (not a prototype).

### After Phase 3.12 (Missing Core Widgets + Arc Rendering) — ~280 LOC for arcs, ~widget LOC varies

The widget set covers **all common form controls**. Before this, no toggles, radio buttons, progress indicators, or multi-line text areas. After:

- Forms with radio groups and toggles
- Loading states with spinners and progress bars
- Multi-line text input
- Numeric steppers

**Unlocked personas**: Business application developers who need complete forms.

### After Phase 3.13 (Compound Widgets)

The widget set supports **application-grade layouts**:

- Split-pane layouts (IDE-style editors, admin panels)
- Data tables with sorting, column resize, virtualized rows
- Modal dialogs with standardized action buttons

**Unlocked personas**: Dashboard developers, admin panel builders, IDE developers.

### After Phase 5 (Builder)

The builder unlocks **non-Rust-expert users**:

- Visual UI design that exports production Rust code
- Theme exploration without code changes
- Rapid prototyping

**Unlocked personas**: Designers, rapid prototypers, teams where UI development should not require deep Rust expertise.

---

## Tier 1.5: The OS Shell Use Case

A Rust operating system that controls its own display hardware doesn't need Wayland or X11 — Lumina *is* the compositor. This is a distinct use case from "desktop application" and deserves its own analysis.

### What an OS Shell Renders

1. **The shell's own UI** — taskbar, app launcher, notification center, system tray, settings panels, lock screen, login greeter, volume/brightness overlays, workspace switcher
2. **Window decorations** — title bars, close/minimize/maximize buttons, resize handles
3. **Application window content** — pixel buffers from other processes, composited into the scene
4. **Desktop chrome** — wallpaper, desktop icons, workspace transition animations
5. **System overlays** — screenshot tools, accessibility magnifier, on-screen keyboard
6. **Cursor** — hardware or software cursor

Categories 1, 2, 4, and 5 are the shell's *own content* — Views built with lumina-ui, styled with the material system. This is fully supported today, no differently than any Lumina application.

Category 3 — **application surfaces** — is the only one that requires content from other processes. Each app window is a rectangle of pixels the shell must import and display.

### What Lumina Already Provides

| Requirement | Status | Mechanism |
|-------------|--------|-----------|
| Direct display output (no X11/Wayland needed) | **Done** | DRM/KMS with GBM zero-copy GPU buffers |
| Hardware input | **Done** | evdev: keyboard, mouse, multitouch with gesture recognition |
| Layered UI compositing | **Done** | `add_animated_view_tree()` — multiple ViewTrees per frame |
| Display arbitrary textures in the scene | **Done** | `TextureManager` + `Style::texture()` |
| Blur/glass/shadow effects on shell panels | **Done** | Full material system |
| 50K+ shapes at 60fps | **Done** | SDF instancing, zero-copy GPU pipeline |
| Text editing for shell search/settings | **Done** | Full native text parity with IME |
| Accessibility for shell UI | **Done** | AccessKit integration |
| Shell widgets (panels, lists, tabs, menus) | **Done** | lumina-ui widget set |

### What's Missing (~280 LOC in Lumina)

**Surface texture lifecycle API (~80 LOC):**
- `TextureManager::create_surface_texture(w, h) -> TextureId` — allocate a texture for an app window
- `TextureManager::update_surface_region(id, x, y, w, h, &[u8])` — upload damaged region from shared memory
- `TextureManager::resize_surface_texture(id, new_w, new_h)` — handle app window resize

This is almost already possible — `update_region()` exists — but the lifecycle management (create at window size, resize on demand, destroy on window close) needs a clean API.

**DMA-BUF texture import (~200 LOC, optional optimization):**
- `TextureManager::import_dmabuf(fd, w, h, format, modifier) -> TextureId` — zero-copy import of a GPU buffer from another process via `wgpu::hal::vulkan` + `VK_KHR_external_memory_fd`
- GPU fence synchronization for cross-process rendering
- Behind `compositor-dmabuf` feature flag
- Only needed for GPU-accelerated apps (games, video players); SHM is sufficient for most applications

### What is NOT Lumina's Problem

These belong in a separate "shell compositor" crate:

| Concern | Why It's Not Rendering | Approximate Scope |
|---------|----------------------|-------------------|
| **Surface protocol** | IPC design for apps to register windows, report damage, request resize | ~800 LOC |
| **Window manager** | Focus tracking, stacking order, tiling/floating policy, workspaces | ~1,200 LOC |
| **Input router** | Forwarding evdev events to the focused app process | ~400 LOC |
| **Cursor management** | DRM cursor plane for hardware cursor, fallback to software | ~200 LOC |
| **Session lifecycle** | Login, lock screen, display power management | ~400 LOC |

**Total shell compositor orchestration: ~3,000 LOC in a separate crate.**

### The Architecture

```
┌───────────────────────────────────────────────┐
│           Application Processes               │
│  (render to SHM buffer or DMA-BUF)            │
├───────────────────────────────────────────────┤
│    Shell Compositor (separate crate)          │
│    ┌────────────┐ ┌──────────┐ ┌───────────┐  │
│    │  Surface   │ │  Window  │ │  Input    │  │
│    │  Protocol  │ │  Manager │ │  Router   │  │
│    └─────┬──────┘ └────┬─────┘ └─────┬─────┘  │
│          │ buffer      │ z-order     │         │
│          ▼             ▼             │         │
│    ┌───────────────────────────┐     │         │
│    │     Scene Builder        │     │         │
│    │  - Shell UI (lumina-ui)  │     │         │
│    │  - App window textures   │     │         │
│    │  - Window decorations    │     │         │
│    └────────────┬─────────────┘     │         │
├─────────────────┼───────────────────┼─────────┤
│                 ▼                   ▼         │
│              LUMINA                           │
│  DRM/KMS · ViewTree · TextureManager · evdev  │
├───────────────────────────────────────────────┤
│              wgpu (Vulkan)                    │
├───────────────────────────────────────────────┤
│           DRM/KMS + GPU Driver                │
└───────────────────────────────────────────────┘
```

The shell compositor sees Lumina exactly as any application does: build Views, set styles, add textures, call `frame().add_animated_view_tree().present()`. The only difference is that some textures came from other processes instead of being generated locally.

### Why This Split Is Clean

A Rust OS doesn't need Wayland — it needs the *pattern* (shared buffer + metadata protocol + texture compositing) implemented with Rust-native IPC and type-safe protocols. Lumina handles "render the final scene to the display." The shell compositor handles "decide what the scene contains."

This matches Lumina's design philosophy: *"Lumina is infrastructure. It should disappear."* The shell compositor shouldn't care how blur works or how text gets shaped — it says "put this app window at (200, 100) with a 12px shadow and blur the panel behind it" and Lumina handles the rest.

### What the Shell Gets for Free

Because Lumina's material system works identically for shell UI and app window compositing:
- **Frosted taskbar** blurring the app windows behind it — one `backdrop(24.0)` style property
- **Window preview thumbnails** with live blur — render app texture at reduced size with backdrop effect
- **Workspace transition animations** — spring-animated view transforms
- **Glass window decorations** — material effects on title bars
- **App window shadows** — `shadow()` on the texture quad, automatic SDF soft shadow
- **Rounded window corners** — `corner_radius()` on the texture quad with stencil clipping (Gap 4)
- **Notification center** with glass panels — standard lumina-ui panels
- **Lock screen blur** — full-screen backdrop blur over the desktop

These are effects that Wayland compositors spend thousands of lines implementing. In Lumina, they're style properties.

---

## Honest Gaps That Remain Even After All Planned Work

These are capabilities that Lumina does not plan to add and that users should solve with complementary tools:

| Gap | Recommended Complement |
|-----|----------------------|
| Arbitrary Bezier path rendering | `lyon` for tessellation or `vello` for GPU paths, rendered to texture |
| 3D rendering | `wgpu` directly, or a 3D engine; Lumina provides the UI chrome |
| Native platform widgets | Not a goal — Lumina provides its own consistent widgets |
| DOM interop on web | Not possible — Lumina renders to canvas only |
| Document layout (pagination, text flow) | Purpose-built typesetting engine on top of Lumina's text primitives |
| Video playback | Decode frames externally, upload via `StreamingTexture` |
| Complex charts (Bezier line charts, area charts) | Chart library rendering to texture, displayed via `View::image()` |
| OS shell compositor orchestration | Separate crate (~3K LOC): surface protocol, window manager, input router |

These are architectural boundaries, not bugs. A toolkit that tried to do all of these would be a browser engine. Lumina's value is in being a *focused* rendering layer that does its scope exceptionally well — and for the OS shell use case, that focus is exactly right. The shell compositor is orchestration logic; Lumina is the rendering engine it orchestrates.
