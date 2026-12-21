//! Deterministic algorithmic work-count gates for `lumina-ui`.
//!
//! Verifies that `virtual_list`, `table`, and virtualized `tree_view` scale as
//! `O(visible_rows)` across a 250× row-count increase (200 rows vs. 50,000 rows),
//! and that unchanged idle frames skip rebuilds and keep content caches warm.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use lumina::{Signal, Space, View};
use lumina_ui::testing::{TestError, TestHarness};
use lumina_ui::widgets::{
    ListItem, RowExtent, ScrollState, TableColumn, TreeNode, VirtualListState, button, table,
    tree_view, virtual_list,
};
use lumina_ui::{label, vstack};

fn count_views(view: &View) -> usize {
    1 + view.child_views().iter().map(count_views).sum::<usize>()
}

fn count_scene_quads(harness: &TestHarness) -> Result<usize, TestError> {
    let scene = harness
        .tree()?
        .generate_clipped_scene_uncached(harness.interaction_state(), 1.0);
    Ok(scene.quad_groups.iter().map(|g| g.quads.len()).sum())
}

// =============================================================================
// 1. VirtualList: 200 rows vs. 50,000 rows → O(visible_rows)
// =============================================================================

#[test]
fn virtual_list_materialization_and_quads_are_invariant_at_50k_rows() -> Result<(), TestError> {
    let measure = |row_count: usize| -> Result<(usize, usize, usize), TestError> {
        let state = VirtualListState::new();
        let items: Rc<[ListItem<String>]> = (0..row_count)
            .map(|i| ListItem::new(i as u64, format!("Row {i}")))
            .collect();
        let builds = Rc::new(Cell::new(0usize));
        let builds_cb = Rc::clone(&builds);

        let mut harness = TestHarness::new(400, 600, move || {
            let b = Rc::clone(&builds_cb);
            virtual_list(&state, Rc::clone(&items), move |_, item| {
                b.set(b.get() + 1);
                label(&item.data).build()
            })
            .extent(RowExtent::Fixed(32.0))
            .viewport_height(600.0)
            .overscan(4)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        })?;
        harness.run_until_idle(Duration::from_secs(1))?;

        let view_count = count_views(harness.tree()?.root());
        let quad_count = count_scene_quads(&harness)?;
        Ok((builds.get(), view_count, quad_count))
    };

    let (builds_200, views_200, quads_200) = measure(200)?;
    let (builds_50k, views_50k, quads_50k) = measure(50_000)?;

    // 600 px / 32 px = ~19 visible rows + 2*4 overscan -> strictly bounded (< 50).
    assert!(
        builds_50k <= 64,
        "virtual_list built {builds_50k} rows for 50,000 items in 600 px viewport (expected O(visible_rows) <= 64)"
    );
    assert_eq!(
        builds_50k, builds_200,
        "virtual_list row builds must be invariant between 200 ({builds_200}) and 50,000 ({builds_50k}) rows"
    );
    assert_eq!(
        views_50k, views_200,
        "virtual_list materialized View count must be invariant between 200 ({views_200}) and 50,000 ({views_50k}) rows"
    );
    assert_eq!(
        quads_50k, quads_200,
        "virtual_list quad count must be invariant between 200 ({quads_200}) and 50,000 ({quads_50k}) rows"
    );
    Ok(())
}

// =============================================================================
// 2. Table: 200 rows vs. 50,000 rows → O(visible_rows)
// =============================================================================

#[test]
fn table_materialization_and_quads_are_invariant_at_50k_rows() -> Result<(), TestError> {
    let measure = |row_count: usize| -> Result<(usize, usize, usize), TestError> {
        let columns = vec![
            TableColumn::new("Name", 160.0),
            TableColumn::new("Role", 140.0),
            TableColumn::new("Score", 80.0),
        ];
        let rows: Vec<usize> = (0..row_count).collect();
        let cell_builds = Rc::new(Cell::new(0usize));
        let cells_cb = Rc::clone(&cell_builds);

        let mut harness = TestHarness::new(500, 640, move || {
            let c = Rc::clone(&cells_cb);
            table(&columns, &rows, move |&row_idx, col_idx, _selected| {
                c.set(c.get() + 1);
                View::new().text(format!("r{row_idx}c{col_idx}"))
            })
            .viewport_height(600.0)
            .overscan(4)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        })?;
        harness.run_until_idle(Duration::from_secs(1))?;

        let view_count = count_views(harness.tree()?.root());
        let quad_count = count_scene_quads(&harness)?;
        Ok((cell_builds.get(), view_count, quad_count))
    };

    let (cells_200, views_200, quads_200) = measure(200)?;
    let (cells_50k, views_50k, quads_50k) = measure(50_000)?;

    // 3 columns × (~19 visible + overscan) << 250 cells, invariant across 250x growth.
    assert!(
        cells_50k <= 250,
        "table built {cells_50k} cells for 50,000 rows in 600 px viewport (expected <= 250)"
    );
    assert_eq!(
        cells_50k, cells_200,
        "table cell builds must be invariant between 200 ({cells_200}) and 50,000 ({cells_50k}) rows"
    );
    assert_eq!(
        views_50k, views_200,
        "table materialized View count must be invariant between 200 ({views_200}) and 50,000 ({views_50k}) rows"
    );
    assert_eq!(
        quads_50k, quads_200,
        "table quad count must be invariant between 200 ({quads_200}) and 50,000 ({quads_50k}) rows"
    );
    Ok(())
}

// =============================================================================
// 3. Virtualized TreeView: 200 nodes vs. 50,000 nodes → O(visible_rows)
// =============================================================================

#[test]
fn tree_view_materialization_and_quads_are_invariant_at_50k_nodes() -> Result<(), TestError> {
    let measure = |node_count: usize| -> Result<(usize, usize, usize), TestError> {
        let nodes: Vec<TreeNode<u32>> = (0..node_count)
            .map(|i| TreeNode::leaf(i as u64, i as u32))
            .collect();
        let scroll = Signal::new(ScrollState::new());
        let row_builds = Rc::new(Cell::new(0usize));
        let rows_cb = Rc::clone(&row_builds);

        let mut harness = TestHarness::new(400, 600, move || {
            let r = Rc::clone(&rows_cb);
            tree_view(&nodes, move |id, _depth, _selected| {
                r.set(r.get() + 1);
                label(format!("Node {id}")).build()
            })
            .viewport_height(600.0)
            .overscan(4)
            .scroll(&scroll)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        })?;
        harness.run_until_idle(Duration::from_secs(1))?;

        let view_count = count_views(harness.tree()?.root());
        let quad_count = count_scene_quads(&harness)?;
        Ok((row_builds.get(), view_count, quad_count))
    };

    let (builds_200, views_200, quads_200) = measure(200)?;
    let (builds_50k, views_50k, quads_50k) = measure(50_000)?;

    assert!(
        builds_50k <= 80,
        "tree_view built {builds_50k} rows for 50,000 nodes in 600 px viewport (expected <= 80)"
    );
    assert_eq!(
        builds_50k, builds_200,
        "tree_view row builds must be invariant between 200 ({builds_200}) and 50,000 ({builds_50k}) nodes"
    );
    assert_eq!(
        views_50k, views_200,
        "tree_view materialized View count must be invariant between 200 ({views_200}) and 50,000 ({views_50k}) nodes"
    );
    assert_eq!(
        quads_50k, quads_200,
        "tree_view quad count must be invariant between 200 ({quads_200}) and 50,000 ({quads_50k}) nodes"
    );
    Ok(())
}

// =============================================================================
// 4. Unchanged idle frames skip rebuilds and stay quiescent
// =============================================================================

#[test]
fn idle_frames_skip_rebuilds_and_preserve_content_cache_quiescence() -> Result<(), TestError> {
    let mut harness = TestHarness::new(600, 400, move || {
        vstack([
            label("Idle skip gate").build(),
            button("Primary").build(),
            button("Secondary").build(),
        ])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
    })?;
    harness.run_until_idle(Duration::from_secs(1))?;

    let baseline_rebuilds = harness.tree()?.rebuild_counter();
    for frame in 0..10 {
        harness.step_frames(1)?;
        let tree = harness.tree()?;
        assert_eq!(
            tree.rebuild_counter(),
            baseline_rebuilds,
            "frame {frame}: idle frame triggered unexpected ViewTree rebuild"
        );
        assert!(
            !tree.should_bypass_content_caches(harness.interaction_state()),
            "frame {frame}: idle tree bypassed content caches"
        );
    }
    Ok(())
}
