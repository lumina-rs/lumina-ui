# Lumina UI: Lumina API Reference

This document covers the Lumina APIs used by lumina-ui. For implementation status, see README.md. For coding guidelines, see CLAUDE.md.

**Principle:** Always use the highest-level API available. If a feature doesn't work with high-level APIs, flag it for fixing in Lumina rather than working around with low-level code.

---

## Rendering Pipeline

```
User Application
     │
     ├── Build UI: vstack([button("Save").build()]).build()
     │
     ├── Create tree: ViewTree::new(ui)
     │
     ├── Layout: renderer.layout_view_tree(&mut tree, w, h, dt)
     │
     └── Render: renderer.frame(clear, time).view_tree(&tree).present()
```

---

## Renderer

The `Renderer` owns the GPU context:

```rust
use lumina::Renderer;

let mut renderer = Renderer::from_arc_window(window, width, height).await?;

// Layout and render a ViewTree (preferred)
renderer.layout_view_tree(&mut tree, width, height)?;
renderer.frame(wgpu::Color::WHITE, time)?
    .view_tree(&tree)
    .present()?;

// Or render raw quads (lower level)
renderer.frame(wgpu::Color::BLACK, time)?
    .quads(&quads)
    .present()?;
```

Key methods: `layout_view_tree()`, `frame()`, `resize()`, `set_scale_factor()`, `to_logical()`

---

## View

`View` is a data struct for UI elements:

```rust
use lumina::{View, Style, Color, EventResult, Radius};

View::new()
    .style(Style::new()
        .width(200.0)
        .height(100.0)
        .background(Color::WHITE)
        .corner_radius(Radius::Lg))
    .text("Hello")
    .font_size(16.0)
    .text_color(Color::BLACK)
    .text_centered()
    .children(vec![child1, child2])
    .on_click(|e| EventResult::Consume)
    .role(Role::Button)
    .label("Accessible name")
```

---

## ViewTree

`ViewTree` manages layout and events:

```rust
use lumina::{ViewTree, PointerEvent, PointerEventKind};

let mut tree = ViewTree::new(ui)?;

// Layout is handled by renderer.layout_view_tree()
// Rendering is handled by frame.view_tree()

// Event handling
tree.handle_pointer_event(event, PointerEventKind::Down);
tree.handle_key_event(key_event);

// State queries
let focused = tree.focused();
let hovered = tree.hovered();
let cursor = tree.hovered_cursor();
let bounds = tree.get_bounds(view_id);
```

---

## Reactive State

```rust
use lumina::{Signal, Effect, Computed, batch};

let count = Signal::new(0);

let _effect = Effect::new({
    let count = count.clone();
    move || println!("Count: {}", count.get())
});

let doubled = Computed::new({
    let count = count.clone();
    move || count.get() * 2
});

count.set(5);  // Effect runs
batch(|| { count.set(10); count.set(20); });  // Effect runs once
```

---

## Style

```rust
Style::new()
    // Layout
    .width(200.0).height(100.0).width_fill()
    .padding(Space::Lg).gap(Space::Md)
    .flex_direction(FlexDirection::Column)
    .align(AlignItems::Center).justify(JustifyContent::Center)

    // Visual
    .background(Color::WHITE)
    .corner_radius(Radius::Lg)
    .border(1.0, Color::BLACK)
    .shadow(16.0, Color::BLACK.with_alpha(0.2), [0.0, 4.0])

    // Transforms
    .rotate(0.1)
    .rotation_3d(Rotation3D::rotate_y(15.0))

    // Cursor
    .cursor(CursorStyle::Pointer)
```

---

## EventResult

```rust
EventResult::Propagate        // Not handled: the event continues to the parent
EventResult::Consume          // Handled: stop here
EventResult::ConsumeAndCapture // Handled + every later move and release comes here alone (drag)
EventResult::Release          // Handled + release pointer capture
```

Events walk from the view they land on toward the root until a handler returns anything but
`Propagate`:

- **Pointer**: a press is owned by the first view on the pointer's path whose `on_pointer_down`
  handles it, or that has a click handler or is a drag source; labels and hover-styled children
  are transparent. The owner gets the release, the click (which then bubbles, unless the owner
  consumed the press) and the drag. Hover covers every interactive view the pointer is inside.
- **Scroll**: the scrollers under the pointer in turn; a gesture stays with the scroller that took
  it. `Style::contain_scroll()` stops the walk.
- **Keys**: the focused view, then its ancestors; an unconsumed Space or Enter then clicks the
  focused view.

Lumina's `docs/reference/EVENT_DISPATCH.md` has the full rules.

---

## High-Level ViewTree Integration

Lumina provides a convenience API for rendering ViewTree directly:

```rust
// Layout and render in one go
renderer.layout_view_tree(&mut tree, width, height)?;
renderer.frame(clear_color, time)?
    .view_tree(&tree)
    .present()?;
```

No manual text queuing or measurer implementation needed - `TextRenderer` implements `TextMeasurer` and `Frame::view_tree()` handles everything internally.
