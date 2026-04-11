# Decouple Scroll Behavior from RTT Caching

## Problem

`Overflow::Scroll` currently implies two things in the lumina compositor:

1. **Scroll behavior**: clip children, apply scroll offset, handle scroll events
2. **RTT caching**: render content to offscreen texture, cache it, blit to screen

These are independent concerns forced together. The app runner wraps ALL content in `Overflow::Scroll` so apps auto-scroll when content overflows the window. This means every interactive element in every lumina-ui app goes through RTT caching -- causing unnecessary GPU texture allocation and extra compositing overhead for apps whose content fits the viewport.

RTT caching is an optimization for scroll containers with heavy off-screen content (long documents, large scroll views). It should never be applied to a container holding the entire interactive UI.

Note: The three RTT cache bugs documented in `<workspace>/lumina/docs/SCROLL_RTT_CACHE_BUGS.md` (eviction counter, click toggling, stale interaction state) are all fixed. The decoupling is still needed because the app runner's `Overflow::Scroll` wrapper forces every frame through an unnecessary offscreen render + blit pipeline, even when content fits the viewport and nothing is scrolled.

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
    /// (long documents, large scroll views) where re-rendering every
    /// frame is wasteful. The cache is automatically invalidated when
    /// interaction state changes (hover, pressed, focus) thanks to the
    /// InteractionContext::is_animating() check in the compositor.
    ///
    /// Default: false (direct rendering).
    pub cache_scroll_content: bool,
}
```

Default: `false`. This means `Overflow::Scroll` containers render directly by default -- scrolling works, but no RTT caching. This is correct for the app runner and most UI.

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

There are four locations where `Overflow::Scroll` triggers RTT-related behavior. All must be gated on `cache_scroll_content`:

#### 1. Scene cache replay — early return for cached containers

`src/layout/view_tree_scene.rs` lines 167-173:

```rust
// BEFORE
if view.style.overflow == Overflow::Scroll
    && let Some(ref key) = view.key
    && cached_scroll_keys.contains(key.as_ref())
{
    scroll_containers.extend(cached.scroll_containers.clone());
    return;
}

// AFTER — add cache_scroll_content gate
if view.style.overflow == Overflow::Scroll
    && view.style.cache_scroll_content
    && let Some(ref key) = view.key
    && cached_scroll_keys.contains(key.as_ref())
{
    scroll_containers.extend(cached.scroll_containers.clone());
    return;
}
```

#### 2. Scene cache replay — scroll key re-tagging

`src/layout/view_tree_scene.rs` lines 178-182:

```rust
// BEFORE
let replay_scroll_key = if view.style.overflow == Overflow::Scroll {
    view.key.as_deref()
} else {
    None
};

// AFTER — add cache_scroll_content gate
let replay_scroll_key = if view.style.overflow == Overflow::Scroll
    && view.style.cache_scroll_content
{
    view.key.as_deref()
} else {
    None
};
```

#### 3. Child scroll key assignment + subtree skip

`src/layout/view_tree_scene.rs` lines 497-518:

```rust
// BEFORE
let child_scroll_key = if view.style.overflow == Overflow::Scroll {
    if let Some(ref key) = view.key {
        // ... ScrollContainerInfo + cache skip ...
        Some(key.as_ref())
    } else {
        current_scroll_key
    }
} else {
    current_scroll_key
};

// AFTER — add cache_scroll_content gate
let child_scroll_key = if view.style.overflow == Overflow::Scroll
    && view.style.cache_scroll_content
{
    if let Some(ref key) = view.key {
        // ... ScrollContainerInfo + cache skip ...
        Some(key.as_ref())
    } else {
        current_scroll_key
    }
} else {
    current_scroll_key
};
```

#### 4. Text scroll key propagation

`src/layout/view_tree_text.rs` lines 610-618:

```rust
// BEFORE
let child_scroll_key = if view.style.overflow == Overflow::Scroll {
    if let Some(ref key) = view.key {
        Some(key.as_ref())
    } else {
        current_scroll_key
    }
} else {
    current_scroll_key
};

// AFTER — add cache_scroll_content gate
let child_scroll_key = if view.style.overflow == Overflow::Scroll
    && view.style.cache_scroll_content
{
    if let Some(ref key) = view.key {
        Some(key.as_ref())
    } else {
        current_scroll_key
    }
} else {
    current_scroll_key
};
```

### No changes needed to

- **Hit testing** (`view_tree_hit_test.rs`): Uses layout bounds + `get_scroll_offset_current`. Works regardless of RTT caching. Confirmed: no references to `child_scroll_key` or RTT textures.
- **Scroll offset management** (`ViewTree::set_scroll_offset*`): Pure HashMap offset tracking. Invalidates scene fragment cache, not RTT cache. Independent.
- **Event dispatch** (`view_tree_events.rs`): Calls user scroll handlers via hit testing. No RTT references.
- **lumina-ui app runner** (`app.rs`): No changes. Uses `Overflow::Scroll` without `cache_scroll_content`, so the default `false` gives direct rendering.
- **lumina-ui list widget** (`list.rs`): Already uses `Overflow::Hidden` with manual virtualization. Does not trigger RTT caching.
- **lumina-ui table widget** (`table.rs`): Same as list — uses `Overflow::Hidden` with virtualization.

### lumina-ui scroll_view widget

The `scroll_view` widget (`src/widgets/scroll_view.rs`) is the right place to opt into caching. It wraps content in a scroll container and is used explicitly by developers for scrollable regions. Add a builder method:

```rust
impl ScrollViewBuilder {
    /// Enable RTT caching for this scroll view's content.
    ///
    /// When enabled, the compositor renders content to an offscreen texture
    /// and caches it across frames. This is a performance win for scroll views
    /// with heavy off-screen content (long documents, large forms). The cache
    /// is automatically invalidated when interaction state changes (hover,
    /// pressed, focus).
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

## Implementation order

### Step 1: Add `cache_scroll_content` to Style (lumina)

- Add `pub cache_scroll_content: bool` to `Style` struct, default `false`
- Add builder method `.cache_scroll_content(bool)`
- Gate all four RTT-coupled locations in `view_tree_scene.rs` (3 locations) and `view_tree_text.rs` (1 location) on `cache_scroll_content`
- Existing tests continue to pass (no behavioral change for explicit `clip_shape` or `alpha_mask`)

### Step 2: Wire up in lumina-ui

- `scroll_view`: add `.cache_content(bool)` builder method, pass to style
- `app.rs`, `list`, `table`: no changes needed

### Step 3: Verify

- `number_input_demo`: hover and click work correctly (no RTT involved)
- `widgets_demo`: tabs clickable, all widgets interactive
- `scroll_demo` / `list_demo`: scrolling still works
- `lumina-builder`: all panels interactive, scroll where needed
- Golden image tests pass (visual output unchanged)
