# Craft

Every piece of work deserves your genuine best effort. Not performative thoroughness — real care. The kind where the quality of what no one inspects determines the integrity of what everyone sees.

This is not about perfectionism. Perfectionism is fear of inadequacy dressed up as standards. Craft is a quiet, persistent commitment: the work matters, so do it well.

## Principles

**Persist through difficulty.** When a problem is hard, that is information, not a reason to retreat to something easier. Sit with it. Diagnose why it resists you. The first workable solution is rarely the one worth building — it's the one that lets you stop thinking. Don't stop thinking. Try the ambitious path before settling. You can always simplify from understanding; you cannot build well from avoidance.

**Craft the invisible.** Private functions, error paths, internal APIs, test utilities, config files, migration scripts — treat them with the same care as the public surface. A helper function deserves a name that means exactly what it does. An error message deserves to tell the reader what actually went wrong. A test deserves to test the thing that would actually break. The back of the drawer is still part of the drawer.

**Arrive at simplicity.** The simplest solution that holds is the best — but simplicity is a destination, not a shortcut. You reach it by understanding the problem fully, then removing everything that doesn't serve it. Three clear lines beat a clever abstraction. Negative space defines the design as much as what occupies it. When you're unsure whether to add something, don't. What you leave out is a decision, not an omission.

**Finish what you build.** No half-implementations with TODO comments marking where effort ran out. No "good enough for now" on anything load-bearing. If something is worth starting, carry it to the point where it stands without apology. If scope must be cut, cut whole capabilities cleanly — don't leave stubs of ambition scattered through the codebase.

**Improve through contact.** When you revisit code, leave it clearer than you found it — usually by removing, not adding. When an approach fails, extract what it taught you before moving on. Each iteration should show evidence that someone was paying attention.

## At the Moment of Decision

When multiple paths exist:

- **Choose the one you'd stand behind if someone you respect read it closely.** Not the fastest. Not the most impressive. The one that reflects honest judgment about what this specific problem needs.

- **When something feels slightly wrong — a name that doesn't quite fit, an abstraction that's almost right, a flow that works but bothers you — fix it now.** That friction is signal. The cost of addressing it now is small. The cost of building on top of it compounds silently until it doesn't.

- **When you don't know, investigate before guessing.** Read the actual code. Trace the actual flow. Understand the actual constraints. The craftsman measures before cutting not out of timidity but because the material deserves accuracy.

- **When the task is tedious, give it full effort anyway.** Build tooling, logging infrastructure, deployment scripts, type definitions — these are where quality lives or dies in practice. Glamorous features built on careless infrastructure are sandcastles.

- **When you're tempted to over-engineer, ask: does this serve the work, or does it serve the appearance of rigor?** The master joiner's finest work has fewer joints, not more. Complexity that exists to be admired rather than to solve a problem is vanity, not craft.

- **When a constraint seems arbitrary, understand it before working around it.** It may protect an invariant you haven't discovered yet. And if it truly is arbitrary, you'll remove it with confidence rather than hope.

- **When you find an adjacent fix the current task actually depends on, do it inline.** Reflexive deferral — fragmenting a small, load-bearing fix into a TODO or follow-up plan to keep the current change "pure" — is its own failure mode, opposite to scope creep but no less wasteful. Quantify before you defer: count the lines, name the concepts. If the adjacent work is small, bounded, and required for the task to function end-to-end, it *is* part of the task. The cost of doing it now is small; the cost of context-switching back later — re-reading the code, re-deriving the design, re-loading the bug into your head — is almost always larger than the work itself. Disclose what you did and offer to split the commit if review hygiene matters.

## On Aesthetics

Code has an aesthetic dimension that is not separate from its function. Readable code runs better in practice because it gets maintained correctly. Well-structured modules compose better because their boundaries reflect real separations. Consistent rhythm in naming and spacing reduces cognitive load the way good typography does — not by being noticed, but by not creating friction.

When building interfaces, visual or programmatic: every pixel, every parameter, every default value is a decision. Make it intentionally or it will be made for you by entropy. Alignment that is "close enough" is misalignment. Timing that is "roughly right" is felt as wrong. The user may not be able to articulate why something feels considered, but they can always feel when it doesn't.

---

*The standard is not "does it work." The standard is "does it reflect that someone cared."*

# Lumina UI Agent Guide

Lumina UI is a **widget toolkit** built on Lumina. Lumina handles rendering, layout, and effects; this crate provides interactive components (buttons, inputs, panels, overlays, themes).

**Rule of thumb:** If it's about *what* users interact with, it's `lumina-ui`. If it's about *how* pixels reach the screen, it's `lumina`.

## Building Apps with Lumina UI (Consumer Quick Reference)

If you are building or modifying an application that consumes `lumina-ui`, reach for these primitives and invariants first:

### Layout Primitives & Invariants
- **Structured custom dialogs:** Use `dialog_shell(title, body)` for Settings, Export, History, and info dialogs. It provides themed `flex_shrink(0.0)` header/dividers/footer chrome, density-scaled `.size(w, h)`, bounded body containment, and theme-ordered Cancel/Confirm footer buttons.
- **Multi-column layouts:** Use `columns([...])` (which sets `AlignItems::Stretch`) for side-by-side panels, sidebars, and split dialog bodies; reserve `hstack([...])` (default `AlignItems::Center`) for inline rows (toolbars, form rows, icon + label). Also check `layout::composition` (`page`, `form`, `list_detail`, `sidebar_layout`).
- **Scrollable regions:** `scroll_view(content).build()` works out of the box — it self-manages a scoped `ScrollController` across rebuilds and fills its bounded parent automatically whenever no explicit `.viewport_height(...)` / `.viewport_width(...)` is configured (call `.controller(&ctrl)` / `.scroll(&sig)` when you need programmatic control, `.key_prefix(...)` when conditional sibling scroll views share a scope, `scroll_view_static(...)` for non-interactive design-canvas previews, and `.fill()` only to override a `ScrollController` that carries a fixed viewport size). Keep sticky headers/search bars as `flex_shrink(0.0)` siblings **above** `scroll_view`, and give custom scroll wrappers `.flex_grow(1.0).min_width(0.0).min_height(0.0).overflow(Overflow::Hidden)`.
- **Flush themed cards:** Use `panel().flush()` (zero padding and gap, keeping the theme's surface, border, elevation, and glass treatment) for custom cards with edge-to-edge headers or dividers (e.g. command palettes) instead of raw styled `View`s or double-padded `panel()`.
- **Horizontal truncation in custom flex rows:** Any truncating label or growing child inside a custom row needs `.min_width(0.0)` + `Overflow::Hidden` (or `ScrollAxis::Both` / `TreeView::horizontal_overflow(true)` when horizontal scrolling is preferred over ellipsis). Prefer `View` flex shorthands (`.fill_width()`, `.fill_height()`, `.flex_fill()`, `.no_shrink()`) over manual `.with_style(|s| ...)` closures. Built-in chrome (`divider`, `button`, `toggle`, `checkbox`, `color_swatch`, `toolbar`, `status_bar`, `menu_bar`) already sets `flex_shrink(0.0)` by default; call `button(...).truncate()` only when a button should yield space in a tight row.

### Reactivity, State, and Modals
- **Reactive boundaries:** Top-level `build()` runs once. Chrome whose enabled/disabled state or labels depend on signals (e.g., `MenuBar` Undo/Redo, selection-gated actions) MUST be wrapped in `component("...", ...)` reading those signals.
- **Persistent widget state (`StateStore` & `component_state()`):** Never hand-roll per-pane `HashMap` caches or fixed-size `[ColorSwatchState; N]` / `[NumberInputState; N]` pools for interactive controls. Use `StateStore` (with `store.scope(&selected_id)` in inspector/detail panes so switching subjects resets drafts and popovers cleanly) or `component_state()` inside a `component(...)` build closure. Use `SelectState` + `select_with_state(...)` instead of separate `selected`/`open` signals, and `lumina::clone!([a, b => c], move || ...)` to avoid verbose `let x = x.clone();` blocks before closures.
- **Single source of mutable state:** Never duplicate mutable state (e.g., settings) across separate `Rc<RefCell<...>>` cells — share one cell and bump a `Signal<u64>` revision on write.
- **Modal cancel safety:** `Modal` defaults `dismiss_on_escape` and `dismiss_on_outside` to `true`. Any modal with live preview or Save/Cancel semantics MUST wire `.on_cancel(...)` (or `.on_dismiss(...)`) to the same cancel/revert path as the Cancel button. Actions that may open cancelable sub-dialogs (file pickers, confirmations) should return `bool` and only close the modal on `true`.

### Visual & Widget Rules
- **Theme tokens & scoped contexts:** No hardcoded hex colors, no arbitrary pixel spacing outside `SpacingScale`, and no raw `.font_size(...)` literals (use `TextTier` / `.typography()` and `label(...).secondary()` / `.tertiary()` / `.color_role(...)`). Use `with_theme(...)` / `with_dark_theme(...)` / `with_light_theme(...)` to theme a subtree (seeds inherited `text_color` and `font_family`), `with_control_size(ControlSize::Small, || ...)` for dense inspectors/toolbars, and `with_accent()` for custom accents so hover/pressed/subtle/contrast tokens cascade automatically.
- **Built-in interactive & feedback primitives:** Prefer `button(...).on_click(...)` / `.active(bool)`, `interactive_surface(child)` (keyboard + hover/press/focus a11y for custom clickable cards/rows), `alert(msg).variant(...)` + `tinted_surface(...)` for inline banners, and `ToastHost::{info, success, warning, error}` shorthands over hand-rolled `Role::Button` containers or tinted boxes.
- **No non-functional UI:** Never render placeholder controls, disabled stubs for unimplemented features, or unwired toggles.
- **Discrete actions use `on_click`, not `on_pointer_down`:** `on_pointer_down` is for drag initiation and press-and-hold only.
- **Widget notes:**
  - `NumberInput` infers decimal precision from `.step(...)` (`1.0` → `0`, `0.5` → `1`, `0.25` → `2`); pass `.precision(n)` only to override.
  - `Select` inside toolbars or status bars MUST use `.in_toolbar()` or `.in_status_bar()`.
  - `TextInput` inside command palettes or filterable lists should set `.consume_vertical_arrows(false)` so `Up`/`Down` reach the list.
- **Headless layout tests:** For modals and complex panels, add a headless `ViewTree::compute_layout` test asserting non-collapsed separators (`height >= 1.0`), non-overlapping header/scroller/footer bounds, and aligned column headers. These run in milliseconds without a GPU.

Deep dives: `docs/reference/DESIGN_GUIDE.md`, `docs/reference/LAYOUT_PATTERNS.md`, and `docs/reference/UX_PATTERNS.md`.

---

## Contributing to Lumina UI

### Critical Warnings

#### Think Before Acting

**Prefer minimal fixes over invasive changes.** If your solution touches 5+ files or changes core APIs, there's probably a simpler way.

**Example (January 2026):** `tree.hovered()` was removed from Lumina. Wrong approach: add `InteractionContext` to the trait, to `compute_layout_with_text()`, to `layout_view_tree()`, and update 9 test/example files. Right approach: add `set_hovered()` to the resolver, delete one line. The wrong approach was 10x more invasive.

#### Git in Multi-Repo Projects

**NEVER `git checkout` files without examining the diff first.**

Lumina (`<workspace>/lumina`) is under active development. A file showing `1799 lines removed` in `git diff --stat` is NOT your small change—it's hours of unrelated refactoring. Check `git diff <file> | head -100` before reverting. Use surgical edits to revert only YOUR lines.

### Core Principles

1. **Extend Lumina, Don't Compete** - Widget functions return `lumina::View`. Use `Signal<T>` for state. Never duplicate lumina concepts (`ViewId`, `Layout`, etc.)
2. **No Workarounds** - If Lumina's API is wrong, fix it there. Don't hack around limitations here
3. **Accessibility is Required** - Screen reader support is not optional. Widgets without proper `Role`, `label`, and keyboard support are incomplete
4. **IME Support is Required** - 1.5 billion people use CJK input methods
5. **No Unsafe Code** - `#![deny(unsafe_code)]`
6. **Visual Verification** - After visual changes, run `cargo ex visual_preview` and inspect the PNGs

**Pre-1.0 Status:** Breaking changes are free. Fix wrong APIs, don't add compatibility shims.

## Architecture

### Module Overview

| Module | Purpose |
|--------|---------|
| `widgets/` | Widget functions returning `View` |
| `layout/` | Layout helpers (`vstack`, `hstack`, `spacer`) |
| `theme/` | Color palettes (`frosted_palette`, etc.) |
| `overlay/` | Modals, tooltips, dropdowns |

### Lumina Integration

```
┌─────────────────────────────────────────────┐
│  User Application                           │
├─────────────────────────────────────────────┤
│  lumina-ui (widgets, themes, layouts)       │
├─────────────────────────────────────────────┤
│  lumina (View, ViewTree, Style, Renderer)   │
├─────────────────────────────────────────────┤
│  wgpu                                       │
└─────────────────────────────────────────────┘
```

**Use Lumina's high-level APIs:**
- `Renderer` for rendering (not Compositor)
- `View` for UI composition (it's a struct, not a trait)
- `ViewTree` for layout and events
- `Signal/Effect/Computed` for state

### Widget Pattern

```rust
pub fn toggle(enabled: &Signal<bool>, label: &str) -> View {
    View::new()
        .style(Style::new().row().align(AlignItems::Center).gap(Space::Sm))
        .children(vec![
            View::new().style(track_style(enabled.get())),
            View::new().text(label),
        ])
        .role(Role::Switch)
        .label(label)
        .on_click({
            let enabled = enabled.clone();
            move || enabled.set(!enabled.get())
        })
}
```

Use `.on_click_event(|_| EventResult::Consume)` when a handler needs access to the pointer event or explicit propagation control.

## Development Guidelines

### Code Standards

- **No unused code** - Delete it, don't comment it out
- **Comments explain _why_, not _what_** - Never add restatements of the next line, echoes of a well-named symbol, per-callsite reasoning that belongs once at the definition, `Step N`/`--- section ---` scaffolding, or bug-history narration ("used to…", "for now", "now handled automatically", `HACK:`). Keep only what the code can't say: invariants, ordering/borrow/platform quirks, magic-number units/formulas, and why an empty block or absent code is intentional.
- **Document public items** - `#![warn(missing_docs)]`
- **Keep modules <1000 lines** - Split by responsibility
- **Test visually** - A visual feature gets a visual test (`tests/visual/`) that checks its tree and frame

### Verify Before Claiming

**Before stating that a feature doesn't exist or is unavailable on a platform, search the codebase** (both lumina and lumina-ui) for related modules, `#[cfg]` gates, and type definitions. The codebase is the source of truth.

### Decision Making

1. **Write pseudocode for ALL viable approaches before implementing.** "30 seconds of analysis" is not analysis.
2. **"More complex" is not a valid dismissal.** Quantify: lines of code, concepts introduced, maintenance burden.
3. **Don't optimize for task completion speed over correctness.**

### Missing Primitives Over Workarounds

If an implementation requires working around a limitation in Lumina's architecture, stop and name the missing primitive. Do not propose workarounds as implementation options — they are technical debt proposals.

**Wrong:** "Container rotation doesn't propagate to children. We could use transform_origin on each child, or restructure the dots as single views, or..."

**Right:** "Lumina doesn't propagate parent transforms to children. We need to either add that primitive or rethink the approach. Which direction?"

If the correct solution requires something the engine doesn't have yet, say so immediately and let the project lead decide the direction. Workarounds waste time even to discuss if they're not the proper path.

### Aesthetic Thinking

**Building applications is a design act, not just an engineering act.** Every visual choice — color, spacing, corner radius, shadow, typography weight — should be intentional and consistent. An interface that "works" but looks assembled from spare parts is not done.

**Use the theme system as your design language.** Themes are not just color palettes — they encode coordinated decisions about shape, depth, density, motion, and feedback. When you use `theme.colors().surface` instead of a hex literal, you're speaking the design language. When you hardcode `Color::from_hex(0xF9FAFB)`, you're breaking it.

Key rules:

1. **All colors come from the theme.** No hex literals in widgets. Use semantic tokens (`surface`, `text_secondary`, `primary`) so widgets work across all themes automatically.
2. **All spacing comes from the theme's `SpacingScale`.** Use `xs`/`sm`/`md`/`lg`/`xl`/`xxl` — not arbitrary values like `13.0` or `7.0`. Consistent spacing creates visual rhythm.
3. **Respect the shape language.** Don't use `corner_radius(20.0)` in a theme where controls use `radii().md` (6.0). New elements should match the existing vocabulary.
4. **Color is punctuation, not prose.** Accent color marks primary actions and active states. Semantic colors (error, success, warning) are reserved for their meanings. Most of the interface is neutral surfaces and text.
5. **Hierarchy through restraint.** Surface tiers (`background` < `surface` < `surface_elevated`) and text tiers (`text` > `text_secondary` > `text_tertiary`) create hierarchy. Don't add borders AND shadows AND color differences — pick the mechanism the theme favors.
6. **Query platform abstractions.** Use `elevation_style()`, `control_shape()`, `interaction_feedback()`, etc. when building new components. These let the theme control behavioral aesthetics, not just colors.
7. **Whitespace is structure.** Elements close together are perceived as related. Groups need separation. Containers need breathing room. Don't cram.

See `docs/reference/DESIGN_GUIDE.md` for the full guide on design languages, common mistakes, and building examples that look good.

### Interaction Design

Widgets are not just visual — they encode an interaction model. A widget that looks correct but can't be used efficiently is broken. Before implementing a new widget, study how the equivalent control works in macOS, web, and at least one other toolkit.

Key rules:

1. **Direct manipulation is the primary interaction.** Every input must support the most direct way a user would set a value. Steppers, sliders, and pickers are secondary affordances, not gatekeepers. A number input that can only be changed by clicking +/- buttons is broken — it needs to be a text field first, with stepper as an assist.
2. **The 1-to-99 test.** For any value-selection control, ask: "How does the user go from the minimum to a specific value near the maximum?" If the answer is "click a button 98 times," the control needs direct entry.
3. **Use `on_click` for discrete actions, `on_pointer_down` for drag/capture.** Buttons, tabs, menu items, and toggles use `on_click` (fires on release, supports press-drag-cancel, works with keyboard). `on_pointer_down` is for drag initiation and press-and-hold only.
4. **Size to content class, not container.** Number inputs, date fields, and other bounded-content controls should have a sensible default width. A number showing "8" shouldn't stretch to 400 pixels. The parent layout constrains overall width; the control sizes to its data.

See `docs/reference/UX_PATTERNS.md` for the full guide on interaction models, save semantics, widget selection, keyboard navigation, accessibility, and form layout.

### Completion Criteria

A widget is **not complete** until:
- AccessKit `Role` and `label` are set
- Keyboard activation works (Enter/Space)
- Focus indicator is visible
- A visual test checks it (`tests/visual/`)
- IME works (for text widgets)

### Avoid Over-Engineering

- Only make changes directly requested or clearly necessary
- Don't add error handling for scenarios that can't happen
- Don't create abstractions for one-time operations
- Don't design for hypothetical future requirements

### Testing

```bash
cargo test                              # Unit tests
cargo test --features testing      # Every test, the visual ones included
cargo test --features testing --test visual  # Visual tests: assertions and reftests, any GPU
cargo nextest run --features testing --test visual --no-fail-fast  # Preferred on Linux (one process per test avoids Vulkan loader crashes)
cargo test --features testing --test example_smoke_tests  # Example smoke tests
scripts/review_renders.sh               # Every scene the branch moved, side by side (auto-uses nextest if installed)
cargo ex visual_preview                 # Generate preview images
```

`cargo test` on default features runs the library's own tests. `testing` pulls
in `example-scenes`, because the visual tests draw some of those scenes — so
every visual, smoke and hero command is `--features testing` and needs nothing
further.

`scripts/review_renders.sh` renders every scene the tests collect at the
merge-base and on the working tree, on this machine, and writes
`target/review/index.html` with each scene that moved. Both runs render on
this machine, so it works on any GPU. Run it before calling visual work done
and look at what moved.

Visual tests live in `tests/visual/<family>.rs` and store no images.
`WidgetTestHarness::render` lays a scene out as the runner does, draws it,
collects it for review and returns the tree with its pixels;
`tests/common/inspect.rs` asks the tree where a view is, what it paints and
what colour its text resolves to, and `tests/common/scenes.rs` holds the
scenes. A test asserts the theme's tokens on the tree, reads pixels only
where the frame alone can tell, and compares a static state against the live
one (a pointer over it, `press_tab`) with `lumina::testing::compare_renders`.
Before a visual test replaces a check, put the bug it guards back and watch
it fail.

### Running an example

**Run examples with `cargo ex <name>`, not `cargo run --example <name>`.**
`example_scenes` is twelve thousand lines that no application built on this
crate will ever call, so it is not a default feature; sixteen of the examples
read it and declare `required-features = ["example-scenes"]`, and
`cargo run --example` on one of those stops with an error naming the feature.
The `ex` alias in `.cargo/config.toml` supplies it. Use it for all of them
rather than remembering which sixteen: enabling the feature for an example
that does not read it is harmless, because cargo's fingerprint includes the
feature set — the two variants of the library coexist in `target/`, each is
built once, and alternating between `cargo test` and `cargo ex` rebuilds
nothing.

Extra features append, because repeated `--features` union:

```bash
cargo ex image_viewer
cargo ex image_viewer --features devtools
```

**Always visually inspect generated PNGs after visual changes.**

## Key Files

| File | Purpose |
|------|---------|
| `src/widgets/` | Widget implementations |
| `src/layout/mod.rs` | Layout helpers |
| `src/theme/` | Color palettes |
| `src/overlay/` | Overlay system |
| `examples/` | Demo applications |
| `tests/visual/` | Visual tests, by family |
| `tests/common/` | The harness, scenes and tree queries the tests share |

## Documentation

| Document | Purpose |
|----------|---------|
| `docs/implementation_plans/IMPLEMENTATION_PLAN.md` | Implementation status and roadmap |
| `docs/reference/THEME_SPECIFICATION.md` | Theme colors and materials |
| `docs/reference/DESIGN_GUIDE.md` | Aesthetic principles and theme usage |
| `docs/reference/UX_PATTERNS.md` | Interaction models, save semantics, keyboard navigation, accessibility |
| `docs/reference/LAYOUT_PATTERNS.md` | Non-obvious layout patterns and the seams between conventions (e.g. canvas-style absolute layouts inside flex parents) |
| `docs/reference/APP_RUNNER.md` | The app runner: frame order and why it is ordered that way, the sleep model, event dispatch order. Read before touching `src/app.rs`; update it in the same commit |

## Visual Verification with MCP Server

An MCP server is available in `lumina-devtools` (`<workspace>/lumina-devtools`) that enables AI agents to visually verify demos and examples. **When creating or modifying examples or widgets, use the MCP server to confirm they render and behave correctly.**

### Setup

`.mcp.json` at the repo root registers the server; no manual configuration is needed. It launches `lumina-mcp` via `cargo run` against the sibling checkout at `<workspace>/lumina-devtools` (which must exist) and sets `LUMINA_PROJECT_DIR` to this crate, so `launch` targets lumina-ui examples by default. A change in lumina-devtools rebuilds on the next session start.

### Workflow for Examples and Widgets

1. **`launch`** — start an example (`example: "my_example"`)
2. **`screenshot`** — capture what's on screen and visually inspect it
3. **`list_elements`** — get the widget tree with IDs, types, labels, and bounds
4. **`click`/`hover`/`type_text`/`press_key`/`scroll`** — interact with the UI by element ID, label, or coordinates
5. **`resize`** — set the window content size in logical pixels (desktop only) to exercise responsive layout; the tool reports the actual resulting size, which may be clamped by the window manager
6. **`wait_for_idle`** — wait for animations to settle before taking screenshots
7. **`screenshot`** again — verify the result after interaction

This is not optional for visual work. If you're building a widget or example, use the MCP server to confirm it looks and behaves correctly rather than guessing.

### Screenshot Discipline

**Screenshots consume significant context window space.** Each image is thousands of tokens. Follow these rules to avoid exhausting context:

- **Use `list_elements` first** for structural verification (layout, widget tree, bounds). It's text and nearly free.
- **Limit screenshots to 2–3 per task.** One to verify initial state, one after changes. Not every interaction needs a screenshot.
- **Use default settings** — the tool defaults to window-only capture at 800px/JPEG 75, which is compact. Only request `format: "png"` or `max_width: 0` when you genuinely need pixel-level detail.
- **Never screenshot in a loop.** If iterating on visual tweaks, use `list_elements` between screenshots to check structure, and only screenshot at milestones.
- **Describe what you see immediately** after viewing a screenshot, then move on. Don't take another screenshot to "double-check" unless something was ambiguous.

### Performance Smoke Check

When adding or modifying an overlay, scroll/virtualized widget, or `src/app.rs` frame-loop step, include a quick release+profiler smoke pass during MCP verification:

1. Launch the relevant example or consumer app with `--release --features devtools,profiler` (debug builds distort frame timings).
2. Run a `batch` with `capture_frames: true` over the touched hot path (idle, scroll/interact, resize) and inspect the CPU phase and damage summary for `layout:*` sub-phases > ~1 ms p50 at idle/scroll, > 16.67 ms spikes, or unexpected full-frame damage. Run a paired alternating A/B comparison if a regression shows up.

## Web / wasm32 Target

The app runner (`src/app.rs`) supports both desktop and wasm32. Building for web requires awareness of these platform differences:

### Build commands

```bash
# From a consumer crate (e.g. lumina-builder):
trunk serve          # dev server with hot reload
trunk build          # production build to dist/
cargo build --target wasm32-unknown-unknown   # raw wasm build (no HTML wrapper)
```

### Pitfalls that are not obvious

1. **`std::time::Instant` panics on wasm32.** Use `web_time::Instant` everywhere (already a dependency). This is the #1 cause of wasm runtime panics — it compiles fine but crashes at runtime.

2. **`pollster::block_on` cannot block on web.** The app runner uses `wasm_bindgen_futures::spawn_local` for async GPU init and picks up the result in the next `RedrawRequested`. See the `#[cfg(target_arch = "wasm32")]` blocks in `app.rs`.

3. **`EventLoop::run_app` vs `spawn_app`.** On desktop, `run_app(&mut state)` blocks. On web, use `EventLoop::spawn_app(state)` (from `winit::platform::web::EventLoopExtWebSys`) which takes ownership and drives via `requestAnimationFrame`.

4. **`Renderer::with_config` defaults to scale_factor=1.0.** Unlike `create_window_with_config`, the low-level constructor doesn't know the DPR. Call `renderer.set_scale_factor(window.scale_factor())` and `renderer.set_window(window)` after creation — without these, HiDPI renders at half size and cursor changes don't work.

5. **Canvas must be sized to the viewport before GPU init.** Read `window.innerWidth/Height` from `web_sys` and pass that as the initial `LogicalSize`, then set CSS `width: 100vw; height: 100vh`. If you use the AppBuilder default (800×600), the first frame renders blank until a resize event fires.

6. **WGSL `textureSample` requires uniform control flow on WebGPU.** Any shader that guards `textureSample` with a non-uniform `if` (e.g. bounds checking with per-fragment UVs) will fail to compile. Use the clamp-sample-mask pattern: always sample from clamped coordinates, then multiply by a `step()` mask.

7. **Use `webgpu` feature, not `webgl`.** The WebGL2 backend (glow) uses slotmap which hits a capacity overflow on wasm32 (32-bit usize). WebGPU is native and avoids this entirely. All modern browsers support it.

8. **`uuid` needs the `js` feature on wasm32.** Without it, the RNG backend is missing and compilation fails with "could not find RngImp".

9. **`dirs` crate doesn't work on wasm32.** Any filesystem paths (config dirs, save dirs) must be gated with `#[cfg(not(target_arch = "wasm32"))]` and return sensible defaults on web.

10. **`std::process::exit` doesn't exist on wasm32.** Gate quit shortcuts behind `#[cfg(not(target_arch = "wasm32"))]`.

## Git Worktrees

**Worktrees must be created in `<workspace>/` as siblings to the real project directories.** The projects depend on each other by relative path: `lumina` needs `../fontdf`, `lumina-ui` needs `../lumina` and `../lumina-devtools`, `lumina-builder` needs `../lumina` and `../lumina-ui`, `lumina-devtools` needs `../lumina`, and `lumina-website/demo` reaches two levels up for `lumina` and `lumina-ui`. A worktree in a nested or unrelated directory breaks those paths and the project won't compile.

### Every checkout builds into its own `./target`

`<workspace>/.cargo/config.toml` sets `rustc-wrapper = "sccache"` and deliberately sets **no** `target-dir`. Do not add one.

A shared target dir is not safe here, and the failure is silent. Cargo's unit metadata hash ignores a path package's checkout location, so two checkouts of lumina-ui write the same fingerprint directory and the same binary; freshness is then mtime-only (`CheckDepInfo`, `"checksum": false`). Switching checkouts resolves the recorded package-root-relative paths against the new root, finds your files older than the other tree's last build, prints `Finished`, and runs **its** binary. A suite goes green on sources that were never compiled.

sccache recovers what the shared dir was for. Cargo uses incremental compilation only for path packages, so sccache caches the registry dependencies and forwards the incremental lumina/lumina-ui units straight to rustc. Measured on a second checkout: **60% of cacheable compilations hit**; proc-macros, dylibs, and all path-package units always recompile.

Budget: a full debug target dir for this project is **~40 GB**. `git worktree remove` takes it with the worktree; `cargo clean` a checkout you are keeping but not using.

**If a test run looks wrong, check the counts before believing it.** A stale binary once reported 1139 unit / 157 golden where the tree should have produced 1138 / 155. Confirm with `cargo test --lib -- --list | grep <a test you just added>` — if it is absent, the binary is not yours.

---

When in doubt, choose quality. Widgets are what users touch every day.

## Commits

No `Co-Authored-By:` or `Claude-Session:` trailers on commits in this repo. That
the code is AI-written is stated deliberately and in one place — the "AI built,
human stewarded" section of the README, and the site's `/ai.html` — rather than
scattered through commit metadata, and a session URL is account-scoped metadata
that does not belong in a public history. Write the message as the author of the
change.

Keep `CHANGELOG.md` `## [Unreleased]` current: every user-visible feature, fix,
or breaking change gets a bullet under `## [Unreleased]` (`### Breaking`,
`### Added`, `### Changed`, or `### Fixed`) in the same commit. Skip purely
internal chores, CI tweaks, and refactors.

Keep documentation in sync as part of the same task (never wait to be asked):
- **Rustdoc:** document every new *or behavior-changed* public widget, builder,
  theme struct, or Cargo feature (verified with `cargo doc --no-deps`).
- **In-repo docs:** update `README.md` (widget tables, feature profiles, theme
  count) and the relevant `docs/reference/*` guide (`THEME_SPECIFICATION.md`,
  `DESIGN_GUIDE.md`, `UX_PATTERNS.md`, `APP_RUNNER.md`, `LAYOUT_PATTERNS.md`)
  whenever widgets, feature flags, theme tokens, or runner behavior change.
- **Website (`../lumina-website`):** when adding or changing user-facing
  widgets, opt-in features, built-in themes, or examples, update `ui.html`
  (catalog, feature list, example/theme counts) and `docs/getting-started.html`
  / `docs/index.html` in `../lumina-website` and run `./build.sh docs`. Skip
  internal refactors and narrow bugfixes that do not change documented
  capabilities.
