# Decouple Scroll Behavior from RTT Caching

## Problem

`Overflow::Scroll` currently implies two things in the lumina compositor:

1. **Scroll behavior**: clip children, apply scroll offset, handle scroll events
2. **RTT caching**: render content to offscreen texture, cache it, blit to screen

These are independent concerns forced together. The app runner wraps ALL content in `Overflow::Scroll` so apps auto-scroll when content overflows the window. This means every interactive element in every lumina-ui app goes through RTT caching -- causing stale hover states, click toggling bugs, and unnecessary GPU texture allocation for apps whose content fits the viewport.

RTT caching is an optimization for scroll containers with heavy off-screen content (lists with 1000 items, large tables). It should never be applied to a container holding the entire interactive UI.

## Design

### New Style field: `cache_scroll_content`

Add a boolean field to `lumina::Style`:

```rust
// In src/api/style/style.rs
pub struct Style {
    // ... existing fields ...

    /// When true AND overflow is Scroll, the compositor renders this
    /// container's children to an offscreen texture and caches it.
    /// When false (default), scroll containers render directly each frame.
    ///
    /// Enable this for scroll containers with heavy static content
    /// (long lists, large tables) where re-rendering every frame is wasteful.
    /// Do NOT enable this for containers with frequently changing interactive
    /// content (hover effects, animations, editable fields).
    pub cache_scroll_content: bool,
}
```

Default: `false`. This means `Overflow::Scroll` containers render directly by default -- scrolling works, but no RTT caching. This is correct for the app runner, property panels, and most UI.

### Builder method on Style

```rust
impl Style {
    pub fn cache_scroll_content(mut self, enabled: bool) -> Self {
        self.cache_scroll_content = enabled;
        self
    }
}
```

### Compositor changes

In `generate_clipped_scene_recursive` (`src/layout/view_tree_scene.rs`), the scroll container detection currently triggers on `Overflow::Scroll + key`:

```rust
// BEFORE
let child_scroll_key = if view.style.overflow == Overflow::Scroll {
    if let Some(ref key) = view.key {
        // ... RTT cache path ...
    }
}
```

Change to also require `cache_scroll_content`:

```rust
// AFTER
let child_scroll_key = if view.style.overflow == Overflow::Scroll
    && view.style.cache_scroll_content
{
    if let Some(ref key) = view.key {
        // ... RTT cache path ...
    }
}
```

The same gate applies in:
- `generate_clipped_quads_recursive` (`src/layout/view_tree_render.rs`)
- `generate_animated_clipped_quads_recursive` (`src/layout/view_tree_render.rs`)

Without `cache_scroll_content`, children of `Overflow::Scroll` containers get `scroll_container_key = None`. They render directly to the main surface (or their parent's RTT if nested). The scroll offset and clipping still work via the existing `child_clip` and `get_scroll_offset_current` mechanisms in hit testing and quad generation.

### No changes needed to

- **Hit testing** (`view_tree_hit_test.rs`): Already uses layout bounds + `get_scroll_offset_current`. Works regardless of RTT caching.
- **Scroll offset management** (`ViewTree::set_scroll_offset*`): Independent of rendering path.
- **Event dispatch** (`view_tree_events.rs`): Independent of rendering path.
- **lumina-ui app runner** (`app.rs`): No changes. It already uses `Overflow::Scroll` without `cache_scroll_content`, so the default `false` gives direct rendering.

### lumina-ui scroll_view widget

The `scroll_view` widget (`src/widgets/scroll_view.rs`) is the right place to opt into caching. It wraps content in a scroll container and is used explicitly by developers for scrollable regions. Add a builder method:

```rust
impl ScrollViewBuilder {
    /// Enable RTT caching for this scroll view's content.
    ///
    /// When enabled, the compositor renders content to an offscreen texture
    /// and caches it across frames. This is a significant performance win for
    /// scroll views with many off-screen items (lists, tables, large documents).
    ///
    /// Do not enable for scroll views with frequently changing interactive
    /// content (hover effects, real-time animations) as the cache must be
    /// invalidated on every change.
    ///
    /// Default: false (direct rendering).
    pub fn cache_content(mut self, enabled: bool) -> Self {
        self.cache_content = enabled;
        self
    }
}
```

When building the view, apply the flag:

```rust
View::new()
    .key(&self.key)
    .style(
        Style::new()
            .overflow(Overflow::Scroll)
            .cache_scroll_content(self.cache_content)
            // ... other styles
    )
```

### lumina-ui list widget

The `list` widget (`src/widgets/list.rs`) is the primary beneficiary of RTT caching. It renders potentially thousands of items. Enable caching by default:

```rust
// In list's viewport view construction:
Style::new()
    .overflow(Overflow::Scroll)
    .cache_scroll_content(true)
```

### lumina-ui table widget

Same as list -- tables benefit from caching when they have many rows:

```rust
Style::new()
    .overflow(Overflow::Scroll)
    .cache_scroll_content(true)
```

## Implementation order

### Step 1: Add `cache_scroll_content` to Style (lumina)

- Add `pub cache_scroll_content: bool` to `Style` struct, default `false`
- Add builder method `.cache_scroll_content(bool)`
- Gate the scroll container RTT path in all three scene generation functions on `cache_scroll_content`
- Existing tests continue to pass (no behavioral change for explicit `clip_shape` or `alpha_mask`)

### Step 2: Wire up in lumina-ui

- `scroll_view`: add `.cache_content(bool)` builder method, pass to style
- `list`: set `cache_scroll_content(true)` on its scroll viewport
- `table`: set `cache_scroll_content(true)` on its scroll viewport
- `app.rs`: no changes (default false = direct rendering)

### Step 3: Verify

- `number_input_demo`: hover and click work correctly (no RTT involved)
- `widgets_demo`: tabs clickable, all widgets interactive
- `scroll_demo` / `list_demo`: scrolling still works (with RTT caching enabled on list/scroll_view)
- `lumina-builder`: all panels interactive, scroll where needed
- Golden image tests pass (visual output unchanged)

## Future: Fix RTT cache bugs

Once scrolling is decoupled from caching, the RTT cache bugs documented in `<workspace>/lumina/docs/SCROLL_RTT_CACHE_BUGS.md` (click toggling, stale interaction state) only affect widgets that explicitly opt into caching. These bugs should still be fixed, but they no longer block every lumina-ui app. The fix path:

- **Bug 2 (click toggling)**: Investigate whether `Arc<ViewTreeTarget>` references survive across frames in the blit pipeline. Ensure Phase 0a and Phase 0c always reference the same texture.
- **Bug 3 (stale interaction)**: For cached scroll containers, the compositor should re-render the RTT when `InteractionContext` changes. This requires passing an interaction version alongside `rebuild_counter` in both the scene generation skip decision AND the Phase 0a render decision (they must agree). Previous attempt failed because these two checks were inconsistent.
