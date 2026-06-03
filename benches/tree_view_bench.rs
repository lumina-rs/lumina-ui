//! Benchmarks for tree view virtualization (Performance Plan Phase 3).
//!
//! Target from the plan: `bench_tree_5k_expanded` — 5K expanded tree nodes,
//! measure build time. Target: <2ms at 60 FPS.
//!
//! Run with:
//! ```bash
//! cargo bench --bench tree_view_bench
//! ```

use std::collections::HashSet;

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use lumina::{Color, View};
use lumina_ui::widgets::{tree_view, TreeNode};
use lumina_ui::ScrollController;

/// Generates a deep tree that produces `target` expanded nodes.
/// Uses depth/branching to approximate the target count.
fn generate_tree(depth: usize, branch: usize) -> (Vec<TreeNode<String>>, HashSet<u64>) {
    let mut next_id: u64 = 0;
    let mut expanded = HashSet::new();
    let nodes = build_level(&mut next_id, &mut expanded, depth, branch);
    (nodes, expanded)
}

fn build_level(
    next_id: &mut u64,
    expanded: &mut HashSet<u64>,
    depth: usize,
    branch: usize,
) -> Vec<TreeNode<String>> {
    if depth == 0 {
        return (0..branch)
            .map(|i| {
                let id = *next_id;
                *next_id += 1;
                TreeNode::leaf(id, format!("leaf_{i}"))
            })
            .collect();
    }

    (0..branch)
        .map(|i| {
            let id = *next_id;
            *next_id += 1;
            expanded.insert(id);
            let children = build_level(next_id, expanded, depth - 1, branch);
            TreeNode::new(id, format!("dir_{i}")).children(children)
        })
        .collect()
}

fn count_expanded(nodes: &[TreeNode<String>], expanded: &HashSet<u64>) -> usize {
    let mut count = 0;
    for node in nodes {
        count += 1;
        if node.has_children() && expanded.contains(&node.id) {
            count += count_expanded(&node.children, expanded);
        }
    }
    count
}

fn render_label(data: &String, _depth: usize, _selected: bool) -> View {
    View::new().text(data).text_color(Color::WHITE)
}

fn bench_tree_build(c: &mut Criterion) {
    let mut group = c.benchmark_group("tree_view_build");

    // Small tree — ~40 expanded nodes (depth 2, branch 5)
    let (small_nodes, small_expanded) = generate_tree(2, 5);
    let small_count = count_expanded(&small_nodes, &small_expanded);

    // Medium tree — ~300 expanded nodes (depth 3, branch 6)
    let (med_nodes, med_expanded) = generate_tree(3, 6);
    let med_count = count_expanded(&med_nodes, &med_expanded);

    // Large tree — ~5K expanded nodes (depth 4, branch 8)
    let (large_nodes, large_expanded) = generate_tree(4, 8);
    let large_count = count_expanded(&large_nodes, &large_expanded);

    // --- Non-virtualized (builds all rows) ---

    group.bench_with_input(
        BenchmarkId::new("non_virtualized", small_count),
        &(&small_nodes, &small_expanded),
        |b, (nodes, expanded)| {
            b.iter(|| {
                let view = tree_view(black_box(*nodes), render_label)
                    .expanded((*expanded).clone())
                    .build();
                black_box(view);
            });
        },
    );

    group.bench_with_input(
        BenchmarkId::new("non_virtualized", med_count),
        &(&med_nodes, &med_expanded),
        |b, (nodes, expanded)| {
            b.iter(|| {
                let view = tree_view(black_box(*nodes), render_label)
                    .expanded((*expanded).clone())
                    .build();
                black_box(view);
            });
        },
    );

    group.bench_with_input(
        BenchmarkId::new("non_virtualized", large_count),
        &(&large_nodes, &large_expanded),
        |b, (nodes, expanded)| {
            b.iter(|| {
                let view = tree_view(black_box(*nodes), render_label)
                    .expanded((*expanded).clone())
                    .build();
                black_box(view);
            });
        },
    );

    // --- Virtualized (only visible rows) ---

    let viewport_height = 500.0;
    let item_height = 44.0; // Default list item height

    group.bench_with_input(
        BenchmarkId::new("virtualized", small_count),
        &(&small_nodes, &small_expanded),
        |b, (nodes, expanded)| {
            let content_height = small_count as f32 * item_height;
            let scroll = ScrollController::new(viewport_height, content_height);
            b.iter(|| {
                let view = tree_view(black_box(*nodes), render_label)
                    .expanded((*expanded).clone())
                    .controller(&scroll)
                    .build();
                black_box(view);
            });
        },
    );

    group.bench_with_input(
        BenchmarkId::new("virtualized", med_count),
        &(&med_nodes, &med_expanded),
        |b, (nodes, expanded)| {
            let content_height = med_count as f32 * item_height;
            let scroll = ScrollController::new(viewport_height, content_height);
            b.iter(|| {
                let view = tree_view(black_box(*nodes), render_label)
                    .expanded((*expanded).clone())
                    .controller(&scroll)
                    .build();
                black_box(view);
            });
        },
    );

    group.bench_with_input(
        BenchmarkId::new("virtualized", large_count),
        &(&large_nodes, &large_expanded),
        |b, (nodes, expanded)| {
            let content_height = large_count as f32 * item_height;
            let scroll = ScrollController::new(viewport_height, content_height);
            b.iter(|| {
                let view = tree_view(black_box(*nodes), render_label)
                    .expanded((*expanded).clone())
                    .controller(&scroll)
                    .build();
                black_box(view);
            });
        },
    );

    group.finish();
}

criterion_group!(benches, bench_tree_build);
criterion_main!(benches);
