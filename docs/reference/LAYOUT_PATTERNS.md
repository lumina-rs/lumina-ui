# Layout Patterns

Non-obvious layout patterns in lumina-ui — how to express them, and which seams in the API to know about. This document is reference material for patterns that aren't obvious from the type signatures alone, especially where two reasonable conventions interact in surprising ways.

---

## Canvas-style layouts

> **Pattern:** absolutely-positioned children inside a stretchy flex parent. Window managers, node editors, kanban boards, drawing surfaces, free-form whiteboards, OS shells — any case where children sit at explicit `(x, y)` coordinates inside a container that takes its size from its surroundings rather than from its content.

### The full pattern

```rust
use lumina::{Overflow, Position, Style, View};
use lumina_ui::layout::{columns, vstack};

// The canvas itself: a box that stretches to fill its parent and
// clips at its own edge. Children render at absolute positions
// inside it.
let canvas = View::new()
    .style(
        Style::new()
            .position(Position::Relative)   // (1) positioning context for children
            .flex_grow(1.0)                 // (2) take the available main-axis space
            .overflow(Overflow::Hidden),    // (3) clip children at the edge
    )
    .children(absolutely_positioned_children);

// Use `columns(...)` (which sets `AlignItems::Stretch`), NOT `hstack(...)`
// (which defaults to `AlignItems::Center`).
vstack([
    header,
    columns([canvas, sidebar])              // (4) ESSENTIAL — Stretch alignment
        .build()
        .with_style(|s| s.flex_grow(1.0)),
])
.build()
```

The four numbered requirements are all load-bearing. Removing any one of them produces a different bug:

| Missing | Symptom |
|---|---|
| (1) `Position::Relative` on the canvas | Absolute children position relative to the *next* positioned ancestor — typically the window root, so they ignore the canvas entirely |
| (2) `flex_grow(1.0)` on the canvas | The canvas takes its intrinsic size (≈0 for an absolute-only container), leaving an empty slot in the hstack |
| (3) `Overflow::Hidden` on the canvas | Children that drift outside the canvas (animations, drag overshoot, anything off-screen) bleed onto sibling regions |
| (4) `.align(AlignItems::Stretch)` on the parent hstack | The canvas collapses to height 0 and all absolute children render in the visual *middle* of the screen (or disappear entirely if (3) is also set) |

The fourth one is the sharp edge. The other three are normal CSS-flex requirements that anyone familiar with web layout would already know. The fourth interacts with a lumina-ui-specific convention.

---

## The HStack alignment footgun

### What goes wrong

`HStack::new` in lumina-ui defaults to `AlignItems::Center` — vertically centering its children. This is the SwiftUI/Flutter convention (see comparison below) and it's the right default for the most common case: a row of mixed-height children like `[icon] [label]` where centering looks correct without any explicit alignment.

It's the *wrong* default for a canvas, and the failure mode is non-obvious.

A canvas's children are all `Position::Absolute`. In Taffy (the Flexbox-based layout engine lumina-ui sits on), absolute children **do not contribute to their parent's intrinsic content size**. So Taffy measures the canvas's natural height as **0** — there's no flow content to measure.

Center-aligning a zero-height box in a, say, 600-tall hstack does exactly what you'd expect from the geometry: it places the box's top at `(600 - 0) / 2 = 300`. All absolute children then render relative to that 0-height parent at `y = 300 + their_offset`, which is nowhere near where you positioned them.

If you've also added `Overflow::Hidden` to the canvas (a defensive habit from web layout), the absolute children get clipped against the canvas's 0-height bounds and **disappear entirely**.

The signal you've hit this:

- Your absolutely-positioned children are showing up in the visual *middle* of their parent instead of at the coordinates you wrote
- Or worse: they're invisible after you added `Overflow::Hidden`, and the smoke test still passes because the views *exist* in the tree, they just have zero render bounds

### The fix

Use `columns([canvas, sidebar])` (which sets `AlignItems::Stretch`), or `.align(AlignItems::Stretch)` on `hstack`. With Stretch, the canvas takes the full row height regardless of its intrinsic content size. The absolute children then render at their intended `(col × W, row × H)` offsets from the canvas's top-left, and `Overflow::Hidden` clips at the actual canvas edge.

### Why this isn't a bug in `HStack`

The center default exists because it makes the *common* case correct without configuration. Most hstacks in a normal app are icon-and-text rows, button bars, taskbar items — content where centering is what you want. Defaulting to Stretch would make every one of those rows look wrong by default, and the developer would have to remember to set `.align(AlignItems::Center)` everywhere.

The center default trades the rare case (canvas-style absolute layout) for the common case (mixed-height rows). This is a defensible trade — the cost is exactly one explicit `.align(AlignItems::Stretch)` call at canvas-style layout sites, versus saving an `.align(AlignItems::Center)` call at every normal hstack site. The latter is far more common.

What *would* be a real bug is if there were no escape hatch. There is — `.align(AlignItems::Stretch)` — and it's discoverable from the `HStack` API.

---

## Root sizing: the app runner fills for you

> **Pattern:** the view returned from `app(...).build(|cx| ...)` fills the window with no sizing styles at all.

### The non-obvious requirement

There isn't one anymore — that's the point. A root with `Auto` width/height used to collapse to fit-content, so every example ended with `.with_style(|s| s.width_percent(100.0).height_percent(100.0))`. The runner now applies that default itself, per axis, and only to axes left `Auto`: a root that sets any explicit size (px or percent, on either axis) keeps it.

The two runner modes fill differently, and the difference is load-bearing:

- **Non-scrollable** (the default): both `Auto` axes become `100%`.
- **Scrollable** (`.scroll(true)`): the scroll wrapper stretches an `Auto` width, and an `Auto` height gains `min_height: 100%` instead of a definite height — the root reaches the bottom edge when content is short, but grows past the window when content is tall, which is what produces a scrollable extent. Giving the root a definite `height_percent(100.0)` here caps nothing (it resolves against the grown wrapper), but it's noise; leave the height alone.

### The signal you've hit it

You haven't sized the root, the layout looks plausible, but the background stops at the content's edge and the rest of the window renders as void. If you see this today, you're not going through the runner (direct `ViewTree` consumers — headless tests, embedded compositors — get no fill; fit-content roots are legitimate there).

### The fix

Delete the boilerplate. Style the root for what it is (`background`, padding, direction) and let the runner size it. To opt out, size the root explicitly — any non-`Auto` axis is respected.

---

## Proportional fills: `flex(n)`, not `flex_grow` alone

> **Pattern:** a row (or column) whose children share space in a fixed ratio — sidebar + content, split panes, equal-width button rows.

### The non-obvious requirement

`flex_grow` alone distributes *leftover* space on top of each child's natural size (its `Auto` flex basis), so the ratio you wrote isn't the ratio you get: a child with more content starts bigger. Worse, when a growing child sits next to a `max_width`-capped sibling, taffy doesn't rescue the capped child's excess with an auto basis — it becomes dead space.

The old workaround was `width(0.0).flex_grow(1.0)` — zero basis smuggled in through width. That version breaks silently in column containers, where the main-axis basis is the *height*.

### The fix

`Style::flex(n)` — the CSS `flex: n` shorthand: grow `n`, shrink `1`, basis `0`. Axis-agnostic, so the same call is correct in rows and columns, and space freed by a capped sibling is reabsorbed:

```rust
let sidebar = panel().build(children).with_style(|s| s.width(220.0));
let content = panel().build(children).with_style(|s| s.flex(1.0));
hstack([sidebar, content]).gap(Space::Lg).build()
```

For a bare basis without the shorthand, `Style::flex_basis(px)` / `flex_basis_percent(p)` map straight to taffy's `flex_basis`.

One spec subtlety worth knowing: grow factors that sum below `1.0` receive only that *fraction* of the free space (CSS spec behavior, not a bug). Use whole-number factors — `flex(1.0)`, `flex(3.0)` — unless you want that effect.

---

## Filling children need a bounded parent

> **Pattern:** a `list_view` (or a filling `scroll_view`) that should take the height its container leaves it — or an `empty_state` / `error_state` that should center in it.

### The non-obvious requirement

`flex_grow` distributes *free space* along the main axis, and free space only exists when the container has a **definite** main size. A column that sizes to its content — a bare `vstack`, or any parent never given a height — has no free space, so a filling child falls back to its flex basis. For a virtualized `list_view` (a filling column that measures its own height after layout, so its intrinsic height is 0) that basis is 0: the list collapses to nothing. This is CSS flexbox's definite-height-must-propagate rule, inherited faithfully through taffy — not a lumina bug, and the same reason `height_percent(100.0)` needs a sized parent to resolve against.

### The signal you've hit it

You put a `list_view` in a column and it renders one row tall (or blank) though the window has room. Passing `viewport_height(px)` "fixes" it — because that opts *out* of filling — which is the tell that the parent was content-sized, not bounded.

### The fix

Put the fill inside a container that establishes a bounded height — the composition widgets all do. `page(content)` fills the window and hands its content a bounded height; `SidebarLayout` and `ListDetail` panes are bounded through `split_view`. So `page(list_view(&state, items, row).build())` just works, no magic number. Assembling raw stacks instead, keep the height chain definite from the root down: the app runner fills the root for you (see *Root sizing*), so the break is almost always a content-sized `vstack` in the middle — give it `height_percent(100.0)` or `flex(1.0)`. Or opt out of filling entirely with `.viewport_height(px)` for a fixed-height list.

The same requirement governs the [content patterns](GAP_ANALYSIS.md#gap-6-content-patterns). `empty_state`, `error_state`, and a filling skeleton layout all stretch to their parent and center on both axes — so they only *look* centered inside a height-bounded parent. Dropped into `page()`, a `SidebarLayout`/`ListDetail` pane, or any region given `flex(1.0)` and a definite height, they fill and center as intended; dropped into a bare content-sized `vstack` there is no height to center within, and they collapse to their content and sit at the top. `ListDetail` uses `empty_state` for its default placeholder precisely because its detail pane is already bounded.

---

## Scroll containment is per-axis, so a wrapper leaks the other one

> **Pattern:** anything that wraps an `Overflow::Scroll` view in another view — the way `scroll_view` puts the viewport and its absolutely-positioned scrollbars inside a shared positioning context.

### The non-obvious requirement

A scroll container stops its content's size from reaching its parent, but **only along the axis it scrolls**. That is CSS's `min-height: auto` rule for scroll containers, inherited through taffy, and it is per-axis by design: the cross axis is still measured from content, because a vertical scroller genuinely does need to be as wide as its rows.

Which axis is "main" depends on the *parent's* flex direction, not the scroller's. So a plain wrapper — `Style::new()`, which is `FlexDirection::Row` — turns a vertical scroller's height into a cross-axis measurement, and the content's full extent flows out to the grandparent as though nothing scrolled.

### The signal you've hit it

A sibling with a fixed size gets smaller when the scroll view's content grows. A 40px header beside a scroller over 800px of content lays out at 29px: the parent's flex solver saw a demand of 40 + 800 against 600 of space and shrank both in proportion. Nothing reports an error — the numbers are simply wrong, and they change as content does.

### The fix

Give the wrapper `Overflow::Hidden`. That contains both axes at once and does not depend on getting the direction right, which matters for `ScrollAxis::Both` where no single direction protects both. `min_height(0.0)` does *not* fix it: the leak is the content-size contribution that feeds `flex_basis: auto`, not a minimum-size clamp.

`scroll_view` does this on the wrapper it builds around the viewport. A custom scrollable widget that wraps its own viewport needs the same.

## How lumina-ui compares to other UI engines

Three clusters of UI engines on this question:

| Engine | Default cross-axis alignment for hstack-like row |
|---|---|
| **lumina-ui** `HStack` | `Center` |
| **SwiftUI** `HStack` | `.center` |
| **Flutter** `Row` | `CrossAxisAlignment.center` |
| **CSS Flexbox** | `align-items: stretch` |
| **React Native / Yoga** | `align-items: stretch` (Flexbox) |
| **Taffy** (lumina-ui's underlying engine) | `stretch` (Flexbox) |
| **Jetpack Compose** `Row` | `Alignment.Top` |

lumina-ui's choice — center-by-default — matches SwiftUI and Flutter. The doc comment in `src/layout/mod.rs` even says "Default to vertical centering for hstack", matching the ergonomics of declarative stack layouts.

So **the default itself isn't unique**. What's unique to lumina-ui is the *interaction* between two conventions it borrows from different ecosystems:

- The **center default** comes from SwiftUI/Flutter, where it's safe because those frameworks **don't expose CSS-style `position: absolute`**. SwiftUI has `ZStack`, `.offset()`, and `.position()` modifiers, but a row's children are always flow children — there's no equivalent of "this child's content is all absolutely positioned and therefore has zero intrinsic height." That scenario simply doesn't exist in their layout model.
- **`Position::Absolute`** comes from CSS Flexbox via Taffy, where it works fine because the cross-axis default is Stretch — so collapsing-to-zero never happens.

lumina-ui sits at the seam: SwiftUI's center default plus CSS's absolute escape hatch. Both individually sensible. Their intersection — a canvas child of a flex parent — is the gap, and neither parent ecosystem has a precedent for warning about it because neither parent ecosystem can construct the case.

This is the kind of footgun that only shows up when you build something neither convention's authors had in mind. Anybody building a window manager, a node editor, a free-form drawing surface, or an OS shell will eventually hit it. Anyone building a normal app won't.

---

## Possible canvas helper (proposed, not yet implemented)

Documenting the gotcha is the cheap fix. The proper fix is probably a named helper that bakes in all four requirements above, so the pattern becomes a one-line affordance:

```rust
// Hypothetical
let workspace = canvas(absolutely_positioned_children).build();
```

A `canvas()` helper would return a `View` with `Position::Relative + flex_grow(1.0) + Overflow::Hidden` set, and would document in its rustdoc that the parent flex container should use `.align(AlignItems::Stretch)`. That's the smallest API surface that captures the pattern correctly while leaving the hstack default alone.

This isn't built yet because — until §4d's `src/example_scenes/component_os_shell.rs` (`benches/component_os_shell.rs`) — no widget or example in lumina-ui needed canvas-style layout. The single use case in the tree is the OS shell benchmark scene. If a second use case comes up (drawing tool, node editor, kanban, free-form board, IDE workspace), the helper becomes worth introducing. Until then, the four-requirement pattern documented above is the canonical recipe.

---

## Fitted stages & zoomable canvases: `Style::content_fit`

> **Pattern:** scaling and centering a fixed-size scene, artboard, diagram, or live preview inside a flexible pane (with optional zoom levels and drag-to-move elements) without a 1-frame-late `after_layout` measurement loop.

```rust
use lumina::{ContentFit, Overflow, PointerEvent, Space, Style, View};

let stage = View::new()
    .style(
        Style::new()
            .fill()
            // Reserve breathing room and a bottom chrome strip inside the fit box.
            .padding_edges(
                Space::Px(24.0),
                Space::Px(24.0),
                Space::Px(56.0 + 24.0),
                Space::Px(24.0),
            )
            .content_fit(ContentFit::Contain) // or Cover / ScaleDown / Scale(zoom)
            .content_fit_scale_bounds(0.25, 4.0),
    )
    .child(scene_view_400x300);

// Put Overflow::Hidden on the outer pane so fixed zooms > fit fill all the way
// to the pane edge instead of clipping inside the stage's padding.
let pane = View::new()
    .style(Style::new().fill().overflow(Overflow::Hidden))
    .child(stage)
    .child(bottom_chrome_overlay);
```

### The non-obvious requirements

1. **Use `Style::content_fit(...)` instead of `register_measured_size` + `subtree_scale`.** Reading the pane size in `after_layout` and feeding it back into a signal always paints one frame behind every window resize or `animate_size()` spring frame. `ContentFit` resolves each direct child's scale and centering offset inside the same layout pass that sizes the container.
2. **Convert window drag deltas with `PointerEvent::scale`.** `e.local_x`/`e.local_y` and `e.view_width`/`e.view_height` are in painted pixels (so ratio-based widgets like sliders and `rotatable` work automatically), while `e.x`/`e.y` are window pixels. To move a child in its own scene coordinates during a drag, divide window deltas by `e.scale` (`(e.x - start_x) / e.scale`) instead of threading a captured zoom factor into every handler.
3. **Padding defines the fit box; `Overflow::Hidden` goes where you want clipping.** `Contain`, `Cover`, `ScaleDown`, and `Scale(z)` fit inside the container's content box (inside borders and padding). When zoomed past the pane (`Cover` or `Scale(2.0)`), placing `Overflow::Hidden` on an outer pane clips at the pane edge while keeping the margin padding for `Contain`.

---

## Shrink-wrapping in `vstack` without breaking row centering: `Style::width_fit_content`

> **Pattern:** a compact control (like a non-`full_width` `SegmentedControl` or pill bar) that should shrink-wrap its contents inside a default `vstack` (`AlignItems::Stretch`) while still centering vertically inside `toolbar` or `hstack` and horizontally inside `vstack(...).align(AlignItems::Center)`.

### The non-obvious requirement

Do **not** use `.align_self(AlignItems::Start)` to stop a widget from stretching horizontally in a `vstack`. `align_self` always acts on the parent's **cross axis** — horizontal in a column, **vertical** in a row — so `.align_self(AlignItems::Start)` silently overrides `AlignItems::Center` in every `toolbar` and `hstack` and pins the widget to the top edge (and pins it left inside centered `vstack`s).

### The signal you've hit it

A compact control looks right inside a `vstack`, but sits flush against the top edge of a `toolbar` or taller `hstack` next to vertically centered buttons and selects.

### The fix

Use `Style::width_fit_content()` (`Dimension::FitContent`) instead of `align_self(AlignItems::Start)`:

```rust
Style::new().row().width_fit_content().height(height)
```

Because `Dimension::FitContent` is not `Auto`, Taffy skips cross-axis stretch under `AlignItems::Stretch` in columns while leaving `align_self` unset so every parent container's alignment (`Center`, `End`, `Stretch`) works naturally.

---

## Adding to this document

This doc is the home for layout patterns whose surface area is wider than a single widget but narrower than the full architecture. If you discover a layout interaction that's non-obvious from the type signatures and that you had to figure out by experiment, add a section here. Each section should cover:

1. **The pattern.** What it does and what it looks like in code.
2. **The non-obvious requirement.** What makes the pattern fragile.
3. **The signal you've hit it.** What the bug looks like before you understand it.
4. **The fix.** Concretely.
5. *(Optional)* **Why the API is the way it is.** When the surprising default exists for a good reason at a different layer, document the reason so the next reader doesn't try to "fix" it.
