# Claude Code Context for Lumina UI

Lumina UI is a **widget toolkit** built on Lumina. Lumina handles rendering, layout, and effects; this crate provides interactive components (buttons, inputs, panels).

**Rule of thumb:** If it's about *what* users interact with, it's lumina-ui. If it's about *how* pixels reach the screen, it's Lumina.

## Critical Warnings

### Think Before Acting

**Prefer minimal fixes over invasive changes.** If your solution touches 5+ files or changes core APIs, there's probably a simpler way.

**Example (January 2026):** `tree.hovered()` was removed from Lumina. Wrong approach: add `InteractionContext` to the trait, to `compute_layout_with_text()`, to `layout_view_tree()`, and update 9 test/example files. Right approach: add `set_hovered()` to the resolver, delete one line. The wrong approach was 10x more invasive.

### Git in Multi-Repo Projects

**NEVER `git checkout` files without examining the diff first.**

Lumina (`<workspace>/lumina`) is under active development. A file showing `1799 lines removed` in `git diff --stat` is NOT your small change—it's hours of unrelated refactoring. Check `git diff <file> | head -100` before reverting. Use surgical edits to revert only YOUR lines.

## Core Principles

1. **Extend Lumina, Don't Compete** - Widget functions return `lumina::View`. Use `Signal<T>` for state. Never duplicate lumina concepts (ViewId, Layout, etc.)
2. **No Workarounds** - If Lumina's API is wrong, fix it there. Don't hack around limitations here
3. **Accessibility is Required** - Screen reader support is not optional. Widgets without proper `Role`, `label`, and keyboard support are incomplete
4. **IME Support is Required** - 1.5 billion people use CJK input methods
5. **No Unsafe Code** - `#![deny(unsafe_code)]`
6. **Visual Verification** - After visual changes, run `cargo run --example visual_preview` and inspect the PNGs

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
        .style(Style::new().row().align_center().gap(8.0))
        .children(vec![
            View::new().style(track_style(enabled.get())),
            View::new().text(label),
        ])
        .role(Role::Switch)
        .label(label)
        .on_click({
            let enabled = enabled.clone();
            move |_| { enabled.set(!enabled.get()); EventResult::Consume }
        })
}
```

## Development Guidelines

### Code Standards

- **No unused code** - Delete it, don't comment it out
- **Document public items** - `#![warn(missing_docs)]`
- **Keep modules <1000 lines** - Split by responsibility
- **Test visually** - Golden image tests are mandatory for visual features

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

### Completion Criteria

A widget is **not complete** until:
- AccessKit `Role` and `label` are set
- Keyboard activation works (Enter/Space)
- Focus indicator is visible
- Golden image test exists
- IME works (for text widgets)

### Avoid Over-Engineering

- Only make changes directly requested or clearly necessary
- Don't add error handling for scenarios that can't happen
- Don't create abstractions for one-time operations
- Don't design for hypothetical future requirements

### Testing

```bash
cargo test                              # Unit tests
cargo test --features golden-tests      # Golden image tests
GOLDEN_UPDATE=1 cargo test --features golden-tests  # Update baselines
cargo test --features "golden-tests,example-scenes" --test example_smoke_tests  # Example smoke tests
cargo run --example visual_preview      # Generate preview images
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
| `tests/golden/` | Visual regression tests |

## Documentation

| Document | Purpose |
|----------|---------|
| `docs/IMPLEMENTATION_PLAN.md` | Implementation status and roadmap |
| `docs/THEME_SPECIFICATION.md` | Theme colors and materials |
| `docs/GOLDEN_IMAGE_TESTING.md` | Visual regression testing |

## Visual Verification with MCP Server

An MCP server is available in `lumina-devtools` (`<workspace>/lumina-devtools`) that enables AI agents to visually verify demos and examples. **When creating or modifying examples or widgets, use the MCP server to confirm they render and behave correctly.**

### Setup

Add to your MCP configuration:
```json
{
  "mcpServers": {
    "lumina": {
      "command": "cargo",
      "args": ["run", "--features", "mcp", "--bin", "lumina-mcp"],
      "cwd": "<workspace>/lumina-devtools"
    }
  }
}
```

### Workflow for Examples and Widgets

1. **`launch`** — start an example (`example: "my_example"`)
2. **`screenshot`** — capture what's on screen and visually inspect it
3. **`list_elements`** — get the widget tree with IDs, types, labels, and bounds
4. **`click`/`hover`/`type_text`/`press_key`/`scroll`** — interact with the UI by element ID, label, or coordinates
5. **`wait_for_idle`** — wait for animations to settle before taking screenshots
6. **`screenshot`** again — verify the result after interaction

This is not optional for visual work. If you're building a widget or example, use the MCP server to confirm it looks and behaves correctly rather than guessing.

### Screenshot Discipline

**Screenshots consume significant context window space.** Each image is thousands of tokens. Follow these rules to avoid exhausting context:

- **Use `list_elements` first** for structural verification (layout, widget tree, bounds). It's text and nearly free.
- **Limit screenshots to 2–3 per task.** One to verify initial state, one after changes. Not every interaction needs a screenshot.
- **Use default settings** — the tool defaults to window-only capture at 800px/JPEG 75, which is compact. Only request `format: "png"` or `max_width: 0` when you genuinely need pixel-level detail.
- **Never screenshot in a loop.** If iterating on visual tweaks, use `list_elements` between screenshots to check structure, and only screenshot at milestones.
- **Describe what you see immediately** after viewing a screenshot, then move on. Don't take another screenshot to "double-check" unless something was ambiguous.

## Git Worktrees

**Worktrees must be created in `<workspace>/` as siblings to the real project directories.** The lumina projects (`lumina`, `lumina-ui`, `lumina-devtools`, `lumina-bevy`, `lumina-builder`, `lumina-orbital`, etc.) depend on each other via relative `path = "../lumina"` style paths in their `Cargo.toml` files. If a worktree is created in a nested or unrelated directory, these relative paths will break and the project won't compile.

---

When in doubt, choose quality. Widgets are what users touch every day.
