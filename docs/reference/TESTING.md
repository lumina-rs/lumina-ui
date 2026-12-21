# Testing Lumina UI Applications

`lumina-ui` ships a public, CPU-first (and optionally GPU-backed) test harness under `lumina_ui::testing` so applications and custom widgets can be tested through real layout, hit-testing, accessibility, pointer/keyboard/IME dispatch, and reactive/async convergence without booting an OS window or display server.

## Cargo Features

Add `test-harness` under `[dev-dependencies]` so production binaries pay zero compile or size cost:

```toml
[dev-dependencies]
lumina-ui = { version = "0.2", features = ["test-harness"] }
```

| Feature | Footprint | Capabilities |
|---|---|---|
| `test-harness` | Pure CPU (`default-fonts` only; no `winit`, `pollster`, `muda`, `resvg`, `pulldown-cmark`, `arboard`, or `rfd`) | `TestHarness`, `TestConfig`, `TestError`, AccessKit-first semantic queries, occlusion-checked pointer/keyboard/IME/scroll/resize dispatch, 240 Hz virtual clock, `run_until_idle`, `from_app` (when `app-runner` is enabled), and RAII thread-local isolation |
| `test-harness-gpu` | `test-harness` + `lumina/testing` + `pollster` + `wgpu` (no `example-scenes`) | Offscreen GPU `render()`, `RenderedFrame`, `FidelityReport` drop checking (`allow_dropped`), same-run `compare_renders`, and `capture_for_review` |

## Quick Start (CPU-Only)

Drive controls through real pointer and keyboard input rather than mutating signals directly — that exercises focus, hit-testing, overlays, and handler composition:

```rust
use std::time::Duration;
use lumina::{Role, Signal};
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestError, TestHarness, by_label, by_role_and_label, by_text};

#[test]
fn counter_increments_on_click() -> Result<(), TestError> {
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
        .gap(Space::Md)
        .padding(Space::Md)
        .build()
    })?;

    let btn = harness.find(&by_role_and_label(Role::Button, "Increment"))?;
    assert!(btn.bounds.width > 0.0);

    harness.click(&by_label("Increment"))?;
    harness.run_until_idle(Duration::from_secs(1))?;

    assert_eq!(count.get(), 1);
    assert!(harness.find(&by_text("Count: 1")).is_ok());
    Ok(())
}
```

Every fallible method on `TestHarness` returns `Result<_, TestError>` (matching the crate's panic-free library standard), so tests propagate failures cleanly with `?`.

## Semantic Queries & Occlusion Checks

`TestHarness::find` and `find_all` walk active overlays front-to-back before the main view tree, returning `NodeSnapshot`s with window-space `bounds` (folding in overlay `RenderTransform`s and per-view transforms):

- `by_label("Save")` — accessibility label
- `by_role(Role::Button)` — accessibility `Role`
- `by_role_and_label(Role::CheckBox, "Remember me")` — combined role + label
- `by_key("sidebar")` — declared `.key(...)`
- `by_text("Count: 1")` — exact text content (falling back to label when no separate text run exists)
- `by_id(view_id)` — exact `ViewId`

`find` returns `TestError::NotFound` when nothing matches and `TestError::Ambiguous` (with a formatted list of matched roles, labels, keys, layers, and bounds) when multiple nodes match.

Targeted pointer actions (`click`, `double_click`, `right_click`, `hover`, `scroll`) verify that the target's center is actually reachable through `ViewTree::node_at` and overlay routing before dispatching. If a modal backdrop, higher overlay, or sibling covers the control—or if its bounds collapsed to zero—the call fails with `TestError::NotHittable` instead of silently clicking the covering view.

## Keyboard, IME, and Full `AppBuilder` Lifecycle

- **Focus & keyboard:** `press_tab()`, `press_shift_tab()`, `focused()`, `press_key(key, modifiers)`, and `type_text("...")`.
- **IME composition:** `ime_preedit(text, cursor)` and `ime_commit(text)` route directly through `ViewTree::handle_ime_event`. Password fields (`ImeContentKind::Password`) expose masked bullets in `NodeSnapshot::value`, never plaintext.
- **Full app runner wiring:** `TestHarness::from_app(builder)` (under `app-runner`) drives `AppBuilder` shortcuts, actions, `on_interval` timers on the virtual clock, `MainThreadSender` callbacks, and `after_layout` hooks on CPU without opening a window.
- **Deterministic stepping:** `step(Duration)` advances virtual time at the configured FPS (default 60 fps) with 240 Hz fixed-step physics, drains `component()` partial updates and `lumina::Resource` futures through a local task queue, and converges layout. `run_until_idle(max_duration)` steps until all rebuilds, async tasks, and springs settle—returning `Err(TestError::DidNotSettle)` instead of hanging.
- **Thread-local isolation:** `TestHarness` saves and restores `ThemeContext`, `viewport()`, `SystemPreferences`, and the async task spawner on `Drop`, keeping parallel `cargo test` threads isolated.

## Motion Continuity Gates (CPU-Only)

`TestHarness` integrates `lumina::continuity` directly so motion continuity—no snapping beside smooth motion, no mid-flight stalls, no cut exits, and no unsettled springs—runs deterministically in `cargo test` without a GPU:

```rust
use std::time::Duration;
use lumina_ui::testing::{ContinuityPolicy, ContinuityStep, TestError, TestHarness, by_label};

#[test]
fn drawer_open_and_retarget_are_continuous() -> Result<(), TestError> {
    let mut harness = TestHarness::new(800, 600, move || /* ... */)?;

    // Single interaction: open and settle smoothly.
    let report = harness.record_continuity(Duration::from_millis(900), 60, |h| {
        h.click(&by_label("Open Drawer"))
    })?;
    report.check(&ContinuityPolicy::smooth())?;

    // Mid-flight retarget: open, then reverse closed at t = 120 ms.
    let retarget = harness.record_continuity_sequence(
        60,
        [
            ContinuityStep::new(Duration::from_millis(120), |h| h.click(&by_label("Open Drawer"))),
            ContinuityStep::new(Duration::from_millis(900), |h| h.click(&by_label("Close Drawer"))),
        ],
    )?;
    retarget.check(&ContinuityPolicy::smooth())?;
    Ok(())
}
```

- `ContinuityPolicy::smooth()` fails on any `beside_motion` jump, unallowed `instant` jump, mid-flight `MotionStall`, `cut_exit`, `never_settled` region, or truncated recording.
- `ContinuityPolicy::instant()` (for `MotionPreference::Reduce` tests) permits wholly instant changes while still rejecting mixed snap-beside-motion, stalls, cut exits, and stuck `never_settled` animations.
- Deliberate exceptions (such as a looping spinner or intentional snap) require a documented reason via `.allow_unsettled(pattern, reason)` or `.allow_instant(pattern, reason)`.

## Offscreen GPU Rendering & Reftests (`test-harness-gpu`)

Enable `test-harness-gpu` to render offscreen frames through `HeadlessContext` without pulling `example-scenes`:

```rust
use lumina_ui::testing::{Fuzz, TestError, TestHarness, by_label};

#[test]
fn toggle_changes_rendered_pixels() -> Result<(), TestError> {
    let mut harness = TestHarness::new_gpu(320, 200, move || /* ... */)?;
    harness.settle_animations()?;

    let before = harness.render()?;
    assert!(before.fidelity().is_complete());

    harness.click(&by_label("Toggle"))?;
    harness.settle_animations()?;
    let after = harness.render()?;

    assert!(harness.compare_renders("toggle_changed", &after, &before, Fuzz::EXACT).is_err());
    Ok(())
}
```

- `render()` checks `FidelityReport` automatically and returns `Err(TestError::DroppedContent(report))` if any draw, glyph, or effect was dropped unless explicitly permitted with `allow_dropped(kind, reason)`.
- `compare_renders(name, &actual, &reference, fuzz)` compares two frames rendered in the same run on the same GPU (no stored reference PNGs).
- `capture_for_review(name, &frame)` writes frames when `LUMINA_RENDER_DIR` is set (used by `scripts/review_renders.sh`).
- `TestHarness::from_app_gpu(builder)` also invokes `AppBuilder::on_setup` with a headless `SetupContext`.

## Deterministic Performance & Complexity Gates

Rather than gating CI on noisy wall-clock timings, `lumina-ui` ships two deterministic CPU-only regression suites in `ci.yml`:

- `cargo test --features test-harness --test alloc_budgets -- --test-threads=1` — uses `dhat` (zero `unsafe` in crate code) to enforce 0-allocation idle frames and `O(1)` scroll-tick allocations across 200 vs. 10,000 `virtual_list` rows.
- `cargo test --features test-harness --test complexity_budgets` — enforces `O(visible_rows)` view materialization and quad count invariance across 200 vs. 50,000 rows for `virtual_list`, `table`, and virtualized `tree_view`, plus zero-rebuild idle quiescence.

## Stateful Property Tests (`proptest`)

`lumina-ui` runs two stateful property-testing suites in `ci.yml` (tuned to finish in < 1 s in debug mode on CI and overrideable via `PROPTEST_CASES=10000` for deep local soaks):

- `cargo test --features test-harness --test proptest_text_edit` — randomized Unicode/CJK/RTL/combining/ZWJ text edits, IME preedit/commit/cancel, `TextArea` wrap resizes, `TextInput` undo/redo symmetry, password AccessKit non-leak + Copy/Cut swallowing, `NumberInput` finiteness/clamping, and `UndoManager` history cap invariants.
- `cargo test --features test-harness --test proptest_reactive_seams` — randomized `component()` partial rebuilds, `Modal`/`Popover` open/close churn, `Tab`/`Shift+Tab`/`Escape`, and pointer dispatch verifying finite bounds and zero leaked overlays at teardown.

## Fuzzing & Regression Corpus Replay

- `cargo test --features markdown,serde --test fuzz_corpus_replay` — replays the checked-in `fuzz/corpus/fuzz_markdown_and_theme/` seeds through `markdown(...)` and `ThemeConfig::{from_toml, from_json}` on stable CI.
- `.github/workflows/fuzz.yml` runs nightly `cargo-fuzz` (`libFuzzer` + AddressSanitizer) on `fuzz_markdown_and_theme`; `fuzz/` is isolated in its own workspace and excluded from published crates.io tarballs.

## GPU Visual & Headless Browser E2E CI

- **Software-GPU visual & `test-harness-gpu` CI (`.github/workflows/visual.yml`):** runs `visual`, `test_harness_gpu_suite`, and `headless_png` on Mesa lavapipe (`LUMINA_ADAPTER=llvmpipe`) under `cargo-nextest` on every push and PR, uploading `target/render-mismatch/` artifacts on failure.
- **Headless Chrome WASM E2E (`scripts/web_e2e.mjs`, `.github/workflows/extended.yml`):** builds `examples/form_demo_web` with `trunk build --features devtools` and drives it in real headless Chrome (WebGPU/SwiftShader + CDP) to verify `<canvas>` mount, `WasmDevToolsClient` reverse-connect + live `WidgetSnapshot`, `WebAccessibilityBridge` ARIA DOM nodes, `WebIme` focus + `ImeFieldIdentity` + ASCII/IME commit, `InjectInput` acknowledgements, and async WebGPU `CaptureScreenshot` PNG readback with zero JS/WASM errors.
