//! Scene function for `examples/tree_demo.rs`.

use std::collections::HashSet;

use lumina::{ColorScheme, Radius, Signal, Style, View};

use crate::ScrollController;
use crate::component::component;
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::{Space, ThemeContext};
use crate::widgets::{TreeNode, tree_view};

/// Generates a synthetic file system tree with the given depth and branching factor.
pub fn generate_file_tree(depth: usize, branch: usize) -> Vec<TreeNode<String>> {
    let mut next_id: u64 = 0;
    generate_dir(&mut next_id, "", depth, branch)
}

fn generate_dir(
    next_id: &mut u64,
    prefix: &str,
    depth: usize,
    branch: usize,
) -> Vec<TreeNode<String>> {
    if depth == 0 {
        return (0..branch)
            .map(|i| {
                let id = *next_id;
                *next_id += 1;
                let ext = match i % 4 {
                    0 => "rs",
                    1 => "toml",
                    2 => "md",
                    _ => "txt",
                };
                TreeNode::leaf(id, format!("{prefix}file_{i}.{ext}"))
            })
            .collect();
    }

    let mut nodes = Vec::new();
    for i in 0..branch {
        let id = *next_id;
        *next_id += 1;
        let dir_name = if prefix.is_empty() {
            DIRECTORY_NAMES
                .get(i)
                .copied()
                .unwrap_or("misc")
                .to_string()
        } else {
            format!("{prefix}dir_{i}")
        };
        let children = generate_dir(next_id, &format!("{dir_name}/"), depth - 1, branch);
        nodes.push(TreeNode::new(id, dir_name).children(children));
    }
    // Add some leaf files at this level
    for i in 0..2 {
        let id = *next_id;
        *next_id += 1;
        let name = if prefix.is_empty() {
            ROOT_FILES
                .get(i)
                .copied()
                .unwrap_or("README.md")
                .to_string()
        } else {
            format!("{prefix}mod.rs")
        };
        nodes.push(TreeNode::leaf(id, name));
    }
    nodes
}

const DIRECTORY_NAMES: &[&str] = &["src", "tests", "examples", "docs", "benches"];
const ROOT_FILES: &[&str] = &["Cargo.toml", "README.md"];

/// Returns the set of IDs for nodes that should be expanded by default.
pub fn default_expanded(nodes: &[TreeNode<String>]) -> HashSet<u64> {
    // Expand root-level directories
    nodes
        .iter()
        .filter(|n| n.has_children())
        .map(|n| n.id)
        .collect()
}

/// Counts total nodes in a tree.
pub fn count_nodes(nodes: &[TreeNode<String>]) -> usize {
    nodes.iter().map(|n| 1 + count_nodes(&n.children)).sum()
}

/// Counts expanded (visible) nodes given an expanded set.
pub fn count_visible(nodes: &[TreeNode<String>], expanded: &HashSet<u64>) -> usize {
    let mut count = 0;
    for node in nodes {
        count += 1;
        if node.has_children() && expanded.contains(&node.id) {
            count += count_visible(&node.children, expanded);
        }
    }
    count
}

/// Builds the tree demo view.
pub fn scene(
    dark: bool,
    nodes: &[TreeNode<String>],
    expanded: &Signal<HashSet<u64>>,
    selected: &Signal<Option<u64>>,
    scroll: &ScrollController,
) -> View {
    ThemeContext::set_current(if dark {
        ThemeContext::from_color_scheme(ColorScheme::Dark)
    } else {
        ThemeContext::from_color_scheme(ColorScheme::Light)
    });

    let theme = ThemeContext::current_theme();
    let colors = theme.colors().clone();
    let item_height = theme.list().item_height;

    // Tree view
    let selected_val = selected.get();
    let expanded_snapshot = expanded.get();

    let mut tree = tree_view(nodes, {
        move |data: &String, _depth, _selected| label(data).body().truncate().build()
    })
    .expanded_signal(expanded.clone())
    .controller(scroll)
    .on_select({
        let selected = selected.clone();
        move |id| selected.set(Some(id))
    })
    .a11y_label(|data| data.clone());

    if let Some(sel_id) = selected_val {
        tree = tree.selected(sel_id);
    }

    let tree_view = tree.build();

    let total_nodes = count_nodes(nodes);
    let visible_nodes = count_visible(nodes, &expanded_snapshot);

    let title = label("Virtualized Tree View").title().build();

    let subtitle = label("Large virtualized file tree — only visible rows are rendered")
        .caption()
        .build();

    // Isolate scroll-signal reads inside a component so scrolling only patches
    // the stats strip instead of rebuilding the whole tree every frame.
    let stats = component("tree-stats", {
        let scroll = scroll.clone();
        let success = colors.success;
        move || {
            let scroll_offset = scroll.offset();
            let viewport_height = scroll.viewport_height();
            let rendered = {
                let first = (scroll_offset / item_height).floor() as usize;
                let last = ((scroll_offset + viewport_height) / item_height).ceil() as usize;
                last.saturating_sub(first).min(visible_nodes)
            };
            hstack([
                label(format!("Total: {total_nodes}")).caption().build(),
                label(format!("Expanded: {visible_nodes}"))
                    .caption()
                    .build(),
                {
                    let mut l = label(format!("Rendered: {rendered}")).caption();
                    if rendered < visible_nodes {
                        l = l.color(success);
                    }
                    l.build()
                },
                label(format!(
                    "Selected: {}",
                    selected_val.map_or("-".into(), |id| id.to_string())
                ))
                .caption()
                .build(),
            ])
            .gap(Space::Lg)
            .build()
        }
    });

    let tree_container = View::new()
        .style(
            Style::new()
                .background(colors.surface)
                .corner_radius(Radius::Lg)
                // A hairline inset, not a spacing step: it keeps the child's square
                // corners from bleeding past this surface's radius.
                .padding(Space::Px(1.0)),
        )
        .child(tree_view);

    let instructions =
        vstack([
            label("Click: Select / Expand  |  \u{2318}D: Dark mode  |  Q: Quit")
                .caption()
                .build(),
        ])
        .build();

    vstack([
        title,
        subtitle,
        stats,
        spacer().min(4.0).into(),
        tree_container,
        spacer().min(4.0).into(),
        instructions,
    ])
    .padding(Space::Xxl)
    .build()
    .with_style(move |s| s.background(colors.background))
}
