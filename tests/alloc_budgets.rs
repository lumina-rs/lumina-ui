//! Deterministic heap-allocation budget gates for `lumina-ui`.
//!
//! Uses `dhat::Alloc` (zero `unsafe` in this crate) in a dedicated
//! integration-test binary with a single sequential test entry point so no
//! sibling test threads can pollute allocator counts.

#![cfg(not(target_arch = "wasm32"))]

use std::hint::black_box;
use std::rc::Rc;
use std::time::Duration;

use lumina::Space;
use lumina_ui::testing::{TestError, TestHarness, by_key};
use lumina_ui::widgets::{
    CodeEditorState, ListItem, RowExtent, VirtualListState, badge, button, code_editor,
    virtual_list,
};
use lumina_ui::{label, vstack};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn measure_allocs(f: impl FnOnce() -> Result<(), TestError>) -> Result<(u64, u64), TestError> {
    let before = dhat::HeapStats::get();
    f()?;
    let after = dhat::HeapStats::get();
    Ok((
        after.total_blocks.saturating_sub(before.total_blocks),
        after.total_bytes.saturating_sub(before.total_bytes),
    ))
}

fn build_virtual_list_harness(row_count: usize) -> Result<TestHarness, TestError> {
    let state = VirtualListState::new();
    let items: Rc<[ListItem<String>]> = (0..row_count)
        .map(|i| ListItem::new(i as u64, format!("Row {i}")))
        .collect();
    let mut harness = TestHarness::new(400, 600, move || {
        virtual_list(&state, Rc::clone(&items), |_, item| {
            label(&item.data).build()
        })
        .extent(RowExtent::Fixed(32.0))
        .viewport_height(600.0)
        .overscan(4)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
    })?;
    harness.run_until_idle(Duration::from_secs(1))?;
    Ok(harness)
}

#[test]
fn lumina_ui_steady_state_allocation_budgets() -> Result<(), TestError> {
    let _profiler = dhat::Profiler::builder().testing().build();

    // -------------------------------------------------------------------------
    // 1. Unchanged idle `TestHarness::step_frames(1)` stays bounded O(1).
    // -------------------------------------------------------------------------
    let mut idle_harness = TestHarness::new(600, 400, move || {
        vstack([
            label("Performance Gate").build(),
            badge("Ready").build(),
            button("Action").build(),
        ])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
    })?;
    idle_harness.run_until_idle(Duration::from_secs(1))?;
    // Warm up one extra idle frame so lazy thread-local / Taffy scratch buffers settle.
    idle_harness.step_frames(1)?;

    let (idle_1_blocks, idle_1_bytes) = measure_allocs(|| idle_harness.step_frames(1))?;
    let (idle_10_blocks, idle_10_bytes) = measure_allocs(|| idle_harness.step_frames(10))?;
    eprintln!(
        "alloc_budgets: idle TestHarness::step_frames(1) -> {idle_1_blocks} blocks ({idle_1_bytes} B); 10 frames -> {idle_10_blocks} blocks ({idle_10_bytes} B)"
    );
    // Measured baseline: 0 blocks / 0 bytes on both 1 and 10 idle frames.
    // Idle frames must never touch the heap.
    assert_eq!(
        idle_1_blocks, 0,
        "idle TestHarness::step_frames(1) must perform 0 heap allocations, got {idle_1_blocks} ({idle_1_bytes} B)"
    );
    assert_eq!(
        idle_10_blocks, 0,
        "10 idle TestHarness::step_frames must perform 0 heap allocations, got {idle_10_blocks} ({idle_10_bytes} B)"
    );
    drop(idle_harness);

    // -------------------------------------------------------------------------
    // 2. Scroll-offset tick on a 200-row vs. 10,000-row `virtual_list` must
    //    allocate O(1) independent of total row count (50x scale factor).
    // -------------------------------------------------------------------------
    let mut small_list = build_virtual_list_harness(200)?;
    small_list.scroll_at(200.0, 200.0, 0.0, -96.0)?;
    let (small_scroll_blocks, small_scroll_bytes) = measure_allocs(|| small_list.step_frames(5))?;
    black_box(&small_list);
    drop(small_list);

    let mut large_list = build_virtual_list_harness(10_000)?;
    large_list.scroll_at(200.0, 200.0, 0.0, -96.0)?;
    let (large_scroll_blocks, large_scroll_bytes) = measure_allocs(|| large_list.step_frames(5))?;
    black_box(&large_list);
    drop(large_list);

    eprintln!(
        "alloc_budgets: virtual_list scroll(5 frames) -> 200 rows: {small_scroll_blocks} blocks ({small_scroll_bytes} B), 10,000 rows: {large_scroll_blocks} blocks ({large_scroll_bytes} B)"
    );
    // Across a 50x row-count increase (200 -> 10,000 rows), per-tick scroll
    // allocations must remain strictly invariant (measured: 245 blocks on both;
    // ceiling: 320 blocks).
    assert_eq!(
        large_scroll_blocks, small_scroll_blocks,
        "virtual_list scroll allocations scaled with total row count: 200 rows={small_scroll_blocks}, 10,000 rows={large_scroll_blocks}"
    );
    assert!(
        large_scroll_blocks <= 320,
        "virtual_list scroll(5 frames) exceeded O(1) allocation ceiling (320 blocks): got {large_scroll_blocks} ({large_scroll_bytes} B)"
    );

    // -------------------------------------------------------------------------
    // 3. Typing a character into a 200-line vs. 50,000-line `code_editor` must
    //    stay O(visible lines + log n), never scaling with total document size.
    // -------------------------------------------------------------------------
    let build_editor = |lines: usize| -> Result<TestHarness, TestError> {
        let mut src = String::with_capacity(lines * 24);
        for i in 0..lines {
            use std::fmt::Write;
            let _ = writeln!(src, "let row_{i:05} = {i};");
        }
        let state = CodeEditorState::new(&src);
        let mut h = TestHarness::new(700, 500, move || {
            code_editor(&state).key("alloc-ed").height(480.0).build()
        })?;
        h.click(&by_key("alloc-ed"))?;
        h.step_frames(1)?;
        Ok(h)
    };

    let mut small_ed = build_editor(200)?;
    let (small_ed_blocks, small_ed_bytes) = measure_allocs(|| small_ed.type_text("x"))?;
    black_box(&small_ed);
    drop(small_ed);

    let mut large_ed = build_editor(50_000)?;
    let (large_ed_blocks, large_ed_bytes) = measure_allocs(|| large_ed.type_text("x"))?;
    black_box(&large_ed);
    drop(large_ed);

    eprintln!(
        "alloc_budgets: code_editor type('x') -> 200 lines: {small_ed_blocks} blocks ({small_ed_bytes} B), 50,000 lines: {large_ed_blocks} blocks ({large_ed_bytes} B)"
    );
    // Across a 250x line-count increase (200 -> 50,000 lines), per-keystroke
    // allocations must remain within a tiny O(log n) delta of the small file
    // (measured: +6 blocks / +2.6 KiB for the B-tree path copy).
    assert!(
        large_ed_blocks <= small_ed_blocks + 64,
        "code_editor typing allocations scaled with document size: 200 lines={small_ed_blocks} ({small_ed_bytes} B), 50,000 lines={large_ed_blocks} ({large_ed_bytes} B)"
    );
    assert!(
        large_ed_bytes <= small_ed_bytes + 32_768,
        "code_editor typing bytes scaled with document size: 200 lines={small_ed_bytes} B, 50,000 lines={large_ed_bytes} B"
    );

    Ok(())
}
