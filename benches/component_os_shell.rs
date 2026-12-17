//! Benchmarks for the granular-rebuild plan §4d.
//!
//! Validates the load-bearing claim from
//! `lumina/docs/implementation_plans/AUTOMATIC_SCENE_CACHING_AND_GRANULAR_REBUILD_PLAN.md`:
//!
//! > Path B is O(component size), completely independent of total tree size.
//!
//! The benchmark builds the OS shell topology from
//! `lumina_ui::example_scenes::component_os_shell` at three sizes — 4, 16,
//! and 64 windows — and measures the cost of an isolated component update
//! at each size. The §4d success criterion is "<50 μs for an isolated
//! component update regardless of total tree size"; that's verified by
//! reading the criterion output and checking that:
//!
//! 1. All `partial_update/{component}/{size}` benches stay under 50 μs.
//! 2. The numbers don't grow with tree size (the constant-in-tree-size
//!    invariant — the actual point of the test).
//!
//! Two component shapes are measured to show the partial-update cost is
//! component-shape-dependent, not tree-size-dependent:
//!
//! - **clock** — `taskbar.clock`, the smallest component (~4 views).
//!   The fastest case; should hover near the floor of the partial-
//!   update path's per-call overhead.
//! - **window** — `window.0`, a medium component (~58 views). Closer to
//!   the realistic per-update cost; the §4d 50 μs target is set with
//!   this in mind.
//!
//! For comparison, the bench also measures `full_rebuild` at each size
//! — the cost of running the parent build closure end-to-end through
//! `set_root`. This number should grow with tree size (it's O(total
//! tree)), making the contrast with the partial-update path explicit.
//!
//! # Running
//!
//! ```bash
//! cargo bench --bench component_os_shell
//! ```
//!
//! # Headless harness
//!
//! The bench drives the framework via the public component helpers
//! (`process_partial_updates`, `sync_components`) — no winit, no wgpu,
//! no event loop. Build the parent view, install it via `ViewTree::new`,
//! sync the registry, then loop: fire signal → drain dirty → patch.
//! This is the same code path the runner takes, minus the GPU work that
//! isn't being measured.
//!
//! # Why no parent `Effect`
//!
//! The runner wraps the build closure in a top-level `Effect` so that
//! `component()` calls inside it benefit from `CURRENT_EFFECT`
//! save/restore — the mechanism that makes inner-component signal reads
//! invisible to the parent. The benchmark's signals are *only* read by
//! the inner components (by design — the OS shell is structured so
//! every per-component signal is owned exclusively), so there is
//! nothing for the parent's tracking scope to isolate. Building the
//! scene outside an `Effect` exercises an identical partial-update
//! path with one fewer moving part to reason about.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use lumina::{ColorScheme, ViewTree};
use lumina_ui::component::{process_partial_updates, sync_components};
use lumina_ui::example_scenes::component_os_shell::{OsShellState, scene};
use lumina_ui::theme::ThemeContext;

/// Window counts to sweep. The §4d target is 16 (≈1000 views, 23
/// components); 4 and 64 bracket it to expose any tree-size dependence.
const SIZES: &[usize] = &[4, 16, 64];

/// Logical viewport for the headless layout pass. Wide enough that all
/// 64 windows have room when laid out via absolute positioning. Layout
/// is computed once at setup; partial updates do not re-trigger it
/// here, mirroring the runner where the next frame's `layout_view_tree`
/// pass picks up any changes after the patch loop.
const VIEWPORT_W: f32 = 2400.0;
const VIEWPORT_H: f32 = 1600.0;

/// Builds and installs the OS shell at the given size. Returns the
/// live tree paired with the state that owns its signals.
///
/// The returned `OsShellState` must outlive the returned `ViewTree`:
/// the components in the tree hold cloned signal handles, and dropping
/// the state would invalidate them. Both are bundled into the same
/// tuple to make the lifetime relationship structural.
fn install(window_count: usize) -> (OsShellState, ViewTree) {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let state = OsShellState::new(window_count);
    let view = scene(&state);
    let mut tree = ViewTree::new(view).expect("ViewTree::new");
    // Mark every `component()` callsite installed so subsequent dirty
    // events surface through `process_partial_updates`. Without this
    // call the partial-update path no-ops silently — see the
    // `installed` gating in `crate::component::take_dirty`.
    sync_components(&tree);
    // Compute layout once so the tree is at steady state. Skipping
    // this would mean the first patch sees an unmeasured tree and
    // pollutes the timing.
    tree.compute_layout(VIEWPORT_W, VIEWPORT_H)
        .expect("compute_layout");
    (state, tree)
}

// =============================================================================
// Sanity check: full-tree size
// =============================================================================

/// Confirms the §4d topology target (~1000 views at 16 windows) holds
/// before running any timing. If this drifts, every other measurement
/// is suspect.
fn assert_topology_size(_size: usize) {
    // We don't currently expose a public view-count from ViewTree;
    // the topology spec is documented in
    // `src/example_scenes/component_os_shell.rs` and verified manually
    // (16 windows × 58 views/window + 13 taskbar + 42 sidebar + 4
    // wrapper ≈ 987 views, 23 components). Left as a stub so future
    // size assertions have an obvious place to land.
}

// =============================================================================
// partial_update/clock — smallest component
// =============================================================================

/// Measures the cost of one isolated update to `taskbar.clock`. This
/// component reads exactly one signal (`state.time`) and produces ~4
/// views, so the timing is dominated by the partial-update path's
/// per-call overhead rather than per-view work.
fn bench_partial_update_clock(c: &mut Criterion) {
    let mut group = c.benchmark_group("partial_update/clock");
    for &size in SIZES {
        assert_topology_size(size);
        group.throughput(Throughput::Elements(1));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            let (state, mut tree) = install(size);
            // Unique value per iteration so the build closure can't
            // accidentally short-circuit on equality. The signal type
            // is `f32`, so we drift it monotonically.
            let mut tick: f32 = 1.0;
            b.iter(|| {
                state.time.set(tick);
                tick += 1.0;
                // The whole partial-update path — drain dirty, take
                // pending view, patch_subtree — runs in one call.
                // Errors are surfaced via panic so a regression that
                // breaks the patch path doesn't silently report bogus
                // timings.
                let patched = process_partial_updates(&mut tree, |k, e| {
                    panic!("patch_subtree({k}) failed: {e}");
                });
                // Defensive: every iteration must patch exactly one
                // component (the clock). Anything else means the tree
                // got into an unexpected state and the timing is
                // meaningless.
                assert_eq!(patched, 1, "expected exactly one patch per tick");
                // Mirror the per-frame dirty_keys clear that
                // production's render path does inside
                // `generate_clipped_scene`. Without this, the bench
                // accumulates stale dirty entries from the initial
                // build across iterations, inflating
                // `propagate_rebuild_dirty` from O(dirty) to O(tree).
                tree.clear_scene_cache_dirty();
                black_box(patched);
            });
            // Keep `state` alive for the entire bench by reading it at
            // the end. Without this, the optimizer might shorten its
            // lifetime past the iteration loop and free the signals
            // out from under the components mid-bench.
            black_box(&state);
        });
    }
    group.finish();
}

// =============================================================================
// partial_update/window — medium component
// =============================================================================

/// Measures the cost of one isolated update to `window.0`. The window
/// component reads four signals (title/position/size/focused) and
/// produces ~58 views, so the timing reflects the realistic mid-sized
/// per-update cost the §4d 50 μs target is calibrated against.
fn bench_partial_update_window(c: &mut Criterion) {
    let mut group = c.benchmark_group("partial_update/window");
    for &size in SIZES {
        assert_topology_size(size);
        group.throughput(Throughput::Elements(1));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            let (state, mut tree) = install(size);
            // Drift the first window's position. Position is the
            // largest-impact field — it changes the layout-affecting
            // style hash, which exercises `patch_subtree`'s
            // layout-change detection branch.
            let pos = state.windows[0].position.clone();
            let (origin_x, origin_y) = pos.get();
            let mut t: f32 = 0.0;
            b.iter(|| {
                t += 1.0;
                pos.set((origin_x + t, origin_y));
                let patched = process_partial_updates(&mut tree, |k, e| {
                    panic!("patch_subtree({k}) failed: {e}");
                });
                assert_eq!(patched, 1, "expected exactly one patch per drift");
                tree.clear_scene_cache_dirty();
                black_box(patched);
            });
            black_box(&state);
        });
    }
    group.finish();
}

// =============================================================================
// full_rebuild — comparison baseline
// =============================================================================

/// Measures the cost of running the entire parent build end-to-end
/// (rebuild scene → `set_root` → re-sync registry → re-layout). This
/// is the path the runner takes when something the parent reads has
/// changed (theme switch, viewport resize, etc.). It should grow with
/// tree size — the explicit contrast with the constant `partial_update`
/// numbers above is the whole point of the granular-rebuild plan.
fn bench_full_rebuild(c: &mut Criterion) {
    let mut group = c.benchmark_group("full_rebuild");
    for &size in SIZES {
        assert_topology_size(size);
        group.throughput(Throughput::Elements(1));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            let (state, mut tree) = install(size);
            b.iter(|| {
                // Rebuild from scratch and re-install. Mirrors what
                // the runner does in `apply_pending_view`.
                let view = scene(&state);
                tree.set_root(view).expect("set_root");
                sync_components(&tree);
                tree.compute_layout(VIEWPORT_W, VIEWPORT_H)
                    .expect("compute_layout");
                black_box(&tree);
            });
            black_box(&state);
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_partial_update_clock,
    bench_partial_update_window,
    bench_full_rebuild,
);
criterion_main!(benches);
