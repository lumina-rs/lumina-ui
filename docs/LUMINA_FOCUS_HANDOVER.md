# Lumina Handover: Custom Tab Order and Focus Groups

This document provides context for implementing custom tab order and focus groups in Lumina's ViewTree, enabling lumina-ui to complete Phase 2.8 focus management.

## Background

lumina-ui is a widget library built on Lumina. Widgets are functions that return `lumina::View`. Focus management is handled by Lumina's `ViewTree`, which currently supports:

- `set_focus(view_id)` - programmatic focus
- `focused()` - query focused view
- Keyboard activation (Space/Enter triggers click on focused element)
- `on_focus` / `on_blur` handlers on View

**What's Missing:**

1. **Custom Tab Order** - No way to control Tab/Shift+Tab navigation order
2. **Focus Groups** - No spatial navigation (arrow keys within groups)

## Feature 1: Custom Tab Order (`tab_index`)

### Requirements

Add a `tab_index` property to View that controls Tab/Shift+Tab navigation order:

```rust
// In lumina-ui widget code:
View::new()
    .tab_index(1)  // Lower numbers focused first
    .text("First field")

View::new()
    .tab_index(2)
    .text("Second field")

View::new()
    .tab_index(-1)  // Negative = skip in tab order (but still focusable programmatically)
    .text("Not in tab order")
```

### Suggested Implementation

1. **Add to View struct** (`src/api/view.rs`):

```rust
pub struct View {
    // ... existing fields
    pub(crate) tab_index: Option<i32>,  // None = use tree order, Some(-1) = skip
}

impl View {
    /// Sets the tab index for keyboard navigation order.
    ///
    /// - `None` (default): Uses tree traversal order
    /// - `Some(n)` where n >= 0: Custom order (lower numbers first)
    /// - `Some(-1)`: Excluded from tab order but still focusable programmatically
    pub fn tab_index(mut self, index: i32) -> Self {
        self.tab_index = Some(index);
        self
    }
}
```

2. **Update ViewTree focus navigation** (`src/layout/view_tree.rs`):

Currently, Tab navigation likely uses tree traversal order. Update to:

```rust
impl ViewTree {
    /// Handles Tab/Shift+Tab navigation.
    pub fn focus_next(&mut self, reverse: bool) -> Option<ViewId> {
        // 1. Collect all focusable views with their tab_index
        // 2. Sort by: (tab_index.unwrap_or(i32::MAX), tree_order)
        // 3. Filter out tab_index == Some(-1)
        // 4. Find current position, move to next/prev
        // 5. Wrap around at ends
    }
}
```

3. **Focusable criteria**: A view is focusable if it has:
   - An `on_click` handler, OR
   - An `on_focus` handler, OR
   - An `on_key_down` handler, OR
   - A Role that implies interactivity (Button, Checkbox, TextInput, etc.)

### Test Cases

```rust
#[test]
fn tab_order_respects_tab_index() {
    let ui = View::new().children(vec![
        View::new().tab_index(3).on_click(|_| EventResult::Consume),  // Third
        View::new().tab_index(1).on_click(|_| EventResult::Consume),  // First
        View::new().tab_index(2).on_click(|_| EventResult::Consume),  // Second
    ]);
    let mut tree = ViewTree::new(ui);

    let first = tree.focus_next(false);
    // Should focus the tab_index(1) view

    let second = tree.focus_next(false);
    // Should focus the tab_index(2) view
}

#[test]
fn negative_tab_index_skipped() {
    let ui = View::new().children(vec![
        View::new().tab_index(1).on_click(|_| EventResult::Consume),
        View::new().tab_index(-1).on_click(|_| EventResult::Consume),  // Skipped
        View::new().tab_index(2).on_click(|_| EventResult::Consume),
    ]);
    let mut tree = ViewTree::new(ui);

    tree.focus_next(false);  // tab_index(1)
    tree.focus_next(false);  // tab_index(2), skips -1
}
```

## Feature 2: Focus Groups (Spatial Navigation)

### Requirements

Allow grouping views for arrow key navigation. Within a focus group, arrow keys move focus spatially rather than linearly.

```rust
// In lumina-ui:
View::new()
    .focus_group("toolbar")  // Views in same group navigate with arrows
    .children(vec![
        button("Bold"),    // ← → moves between these
        button("Italic"),
        button("Underline"),
    ])
```

### Suggested Implementation

1. **Add focus_group to View**:

```rust
pub struct View {
    pub(crate) focus_group: Option<String>,
}

impl View {
    /// Assigns this view to a focus group for spatial navigation.
    ///
    /// Within a focus group, arrow keys move focus based on visual position
    /// rather than tab order.
    pub fn focus_group(mut self, group: impl Into<String>) -> Self {
        self.focus_group = Some(group.into());
        self
    }
}
```

2. **Update ViewTree for arrow key handling**:

```rust
impl ViewTree {
    pub fn handle_key_event(&mut self, event: KeyEvent) -> bool {
        // ... existing handling

        if let KeyEvent::Down { key, .. } = &event {
            match key {
                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                    if let Some(focused_id) = self.focused_view {
                        if let Some(group) = self.get_focus_group(focused_id) {
                            return self.navigate_within_group(focused_id, group, key);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn navigate_within_group(&mut self, current: ViewId, group: &str, direction: &Key) -> bool {
        // 1. Get all views in the same focus group
        // 2. Get their bounds (layout positions)
        // 3. Find nearest neighbor in the arrow direction
        // 4. Set focus to that view

        let current_bounds = self.get_bounds(current)?;
        let candidates: Vec<(ViewId, Rect)> = self.views_in_group(group)
            .filter(|id| *id != current)
            .filter_map(|id| Some((id, self.get_bounds(id)?)))
            .collect();

        let next = match direction {
            Key::ArrowRight => find_nearest_right(current_bounds, &candidates),
            Key::ArrowLeft => find_nearest_left(current_bounds, &candidates),
            Key::ArrowDown => find_nearest_below(current_bounds, &candidates),
            Key::ArrowUp => find_nearest_above(current_bounds, &candidates),
            _ => None,
        };

        if let Some(next_id) = next {
            self.set_focus(Some(next_id));
            true
        } else {
            false
        }
    }
}

fn find_nearest_right(from: Rect, candidates: &[(ViewId, Rect)]) -> Option<ViewId> {
    candidates.iter()
        .filter(|(_, r)| r.x > from.x + from.width * 0.5)  // Center is to the right
        .min_by_key(|(_, r)| {
            let dx = r.x - from.x;
            let dy = (r.y + r.height/2.0) - (from.y + from.height/2.0);
            ((dx * dx + dy * dy) * 1000.0) as i32  // Distance squared
        })
        .map(|(id, _)| *id)
}
```

### Test Cases

```rust
#[test]
fn arrow_keys_navigate_within_group() {
    // Create a horizontal toolbar
    let btn1 = View::new().focus_group("toolbar").on_click(|_| EventResult::Consume);
    let btn2 = View::new().focus_group("toolbar").on_click(|_| EventResult::Consume);
    let btn3 = View::new().focus_group("toolbar").on_click(|_| EventResult::Consume);

    let ui = View::new()
        .style(Style::new().flex_direction(FlexDirection::Row))
        .children(vec![btn1, btn2, btn3]);

    let mut tree = ViewTree::new(ui);
    tree.compute_layout(400.0, 100.0);

    // Focus first button
    tree.set_focus(Some(btn1_id));

    // Arrow right should move to btn2
    tree.handle_key_event(KeyEvent::Down { key: Key::ArrowRight, modifiers: Modifiers::empty() });
    assert_eq!(tree.focused(), Some(btn2_id));
}
```

## Integration with lumina-ui

Once implemented, lumina-ui can expose these in widget builders:

```rust
// In lumina-ui button builder:
impl Button {
    pub fn tab_index(mut self, index: i32) -> Self {
        self.tab_index = Some(index);
        self
    }

    pub fn focus_group(mut self, group: impl Into<String>) -> Self {
        self.focus_group = Some(group.into());
        self
    }

    pub fn build(self) -> View {
        let mut view = View::new()
            // ... existing setup
            ;

        if let Some(idx) = self.tab_index {
            view = view.tab_index(idx);
        }
        if let Some(group) = self.focus_group {
            view = view.focus_group(group);
        }

        view
    }
}
```

## Priority

1. **tab_index** - Higher priority, simpler to implement, immediately useful
2. **focus_group** - Lower priority, more complex, can be done later

## Files to Modify

- `src/api/view.rs` - Add `tab_index` and `focus_group` fields and builder methods
- `src/layout/view_tree.rs` - Update focus navigation logic
- `src/lib.rs` - Export new types if needed
- Tests in respective modules

## Questions to Consider

1. Should `tab_index(0)` be treated as "default order" or "first in order"?
2. Should focus groups be hierarchical (nested groups)?
3. Should there be a `focusable(bool)` method as a simpler alternative to `tab_index(-1)`?
4. How should focus groups interact with scroll containers (scroll focused element into view)?
