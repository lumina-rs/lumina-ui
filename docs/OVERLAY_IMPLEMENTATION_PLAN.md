# Z-Ordering / Overlays Implementation Plan

## Overview

Add overlay support (tooltips, modals, dropdowns) to **lumina-ui** via an `OverlayManager`. This follows the pattern of React Portal, Flutter OverlayPortal, and SwiftUI—overlays live in the UI layer.

## Architecture Decision

**Location:** `src/overlay/` (new module in lumina-ui)

**Why lumina-ui, not Lumina core:**
- CLAUDE.md rule: "If it's about *what* the user interacts with, it's lumina-ui"
- Overlays are widgets (tooltips, modals, dropdowns) - user-facing components
- Lumina core provides z-index rendering (already works), lumina-ui provides semantics
- React/Flutter/SwiftUI all implement overlays at UI layer

## What Lumina Core Already Provides

lumina-ui builds on these existing Lumina core features:

1. **Z-index sorting** - ViewTree already sorts quads by `style.z_index` (stable sort)
2. **Hit testing** - `ViewTree::node_at()` and `interactive_view_at()`
3. **Focus management** - `ViewTree::focused_view`, `focus_next()`, Tab navigation
4. **Event dispatch** - `handle_pointer_event()`, `handle_key_event()`
5. **Backdrop effects** - `BackdropRegion` for blur behind modals
6. **Transitions** - `Transition` presets (SNAPPY, SMOOTH, BOUNCY) for animations

The overlay system wraps ViewTree, intercepting events before they reach the main tree.

## Design Decisions

Decisions made after reviewing user stories, API design standards, and reference implementations (SwiftUI, Flutter, macOS).

### 1. Layout Strategy
**Decision:** Absolute positioning for overlay container, shared Taffy for content.

- Overlay *content* uses normal layout (vstack, hstack, etc.) via shared `Layout` instance
- Overlay *container* is positioned absolutely relative to screen or anchor
- Matches SwiftUI/Flutter: internal layout, external absolute positioning

### 2. View Ownership
**Decision:** OverlayManager owns `Vec<OverlayEntry>` parallel to main ViewTree.

- Overlays are NOT injected into main ViewTree (keeps tree clean)
- OverlayManager hit-tests overlays first, falls through to main tree
- Matches Flutter's `Overlay` widget pattern

### 3. Animations
**Decision:** Enter/exit transitions using Lumina's `Transition` presets.

- Default: fade + subtle scale (0.95 → 1.0) over ~150ms (matches macOS)
- Uses existing `Transition::SNAPPY` by default
- Animation state tracked per overlay: `Opening`, `Open`, `Closing`, `Closed`

### 4. Smart Positioning
**Decision:** Anchor-relative positioning with auto-flip (matches Apple).

- `Alignment` enum for preferred placement (12 positions)
- Auto-flip when overlay would clip viewport
- Arrow support for popovers
- Matches `NSPopover.preferredEdge` behavior

### 5. Modal Backdrop
**Decision:** `ModalBackdrop` enum with Scrim (default), Blur, or None.

- Scrim is default (cheap, universal)
- Blur opt-in for glass aesthetic (uses Lumina's Kawase blur, ~0.3ms)
- Matches iOS/SwiftUI where blur is explicit opt-in

## Core Data Structures

### OverlayKind (priority tiers)
```rust
pub enum OverlayKind {
    Tooltip,   // priority 1, no focus trap, auto-dismiss on leave
    Dropdown,  // priority 2, click-outside dismisses
    Modal,     // priority 3, focus trap, blocks background
    Alert,     // priority 4, focus trap, explicit dismiss only
}
```

### Alignment (positioning)
```rust
pub enum Alignment {
    TopStart, Top, TopEnd,
    BottomStart, Bottom, BottomEnd,
    StartTop, Start, StartBottom,
    EndTop, End, EndBottom,
}
```

### AnimationState
```rust
pub enum AnimationState {
    Opening { progress: f32 },
    Open,
    Closing { progress: f32 },
    Closed,
}
```

### ModalBackdrop
```rust
pub enum ModalBackdrop {
    /// Solid color overlay (default: black @ 50% alpha)
    Scrim(Color),
    /// Blur with optional tint (uses Kawase, ~0.3ms)
    Blur { radius: f32, tint: Option<Color> },
    /// No backdrop
    None,
}

impl Default for ModalBackdrop {
    fn default() -> Self {
        Self::Scrim(Color::BLACK.with_alpha(0.5))
    }
}
```

### DropdownOptions
```rust
pub struct DropdownOptions {
    pub preferred: Alignment,      // Default: BottomStart
    pub flip: bool,                // Default: true
    pub offset: f32,               // Gap from anchor, default: 4.0
    pub arrow: bool,               // Default: false
}
```

### ModalOptions
```rust
pub struct ModalOptions {
    pub backdrop: ModalBackdrop,   // Default: Scrim
    pub dismiss_on_escape: bool,   // Default: true
    pub dismiss_on_outside: bool,  // Default: false (modals require explicit close)
    pub trap_focus: bool,          // Default: true
}
```

### OverlayEntry
```rust
pub struct OverlayEntry {
    id: OverlayId,
    kind: OverlayKind,
    root: View,                          // overlay content
    position: OverlayPosition,           // computed screen position
    anchor: Option<ViewId>,              // for dropdowns/tooltips
    z_base: f32,                         // computed z-index
    dismiss_on_escape: bool,
    dismiss_on_outside: bool,
    on_dismiss: Option<Box<dyn Fn(DismissReason)>>,
    previous_focus: Option<ViewId>,      // for restoration
    // Animation
    enter_transition: Transition,        // Default: SNAPPY
    exit_transition: Transition,
    animation_state: AnimationState,
}
```

### OverlayPosition
```rust
pub enum OverlayPosition {
    /// Fixed screen coordinates
    Absolute { x: f32, y: f32 },
    /// Relative to anchor view with alignment and flip
    Anchored {
        anchor_id: ViewId,
        alignment: Alignment,
        offset: f32,
        flip: bool,
    },
    /// Centered in viewport
    Centered,
}
```

### OverlayManager
```rust
pub struct OverlayManager {
    stack: Vec<OverlayEntry>,            // LIFO, last = topmost
    next_id: u64,
    layout: Layout,                      // Shared Taffy for overlay content
    viewport: (f32, f32),
}
```

## Event Flow

```
Pointer/Key Event
       │
       ▼
OverlayManager::handle_event()
  1. Hit-test overlays (topmost first)
  2. If hit → dispatch to overlay
  3. If click-outside → dismiss eligible
  4. If modal blocking → consume event
       │
       ▼ (if not consumed)
ViewTree::handle_pointer_event()
```

## Key Features

### Click-Outside Dismissal
- Dismiss overlays with `dismiss_on_click_outside` when click misses all overlays
- Cascade: dismiss all qualifying overlays above the missed one

### Escape Dismissal
- Top overlay with `dismiss_on_escape: true` closes on Escape key

### Focus Trapping (Modals)
- Modal/Alert: Tab cycles within overlay's focusable views
- Store `previous_focus` on open, restore on close
- Announce to accessibility on open/close

### Z-Index Strategy
```
Main ViewTree:    0 - 999
Overlay base:     1000
Per overlay:      +100 per stack level
Per kind:         +10 * priority
```

## Rendering Integration

```rust
// Generate combined quads
let mut all_quads = tree.generate_animated_quads();

// Add modal backdrop if needed
if let Some(backdrop) = overlays.generate_backdrop_quad() {
    all_quads.push(backdrop);
}

// Add overlay quads (with elevated z-index)
all_quads.extend(overlays.generate_quads());

// Sort and render
all_quads.sort_by(|a, b| a.style.z_index.partial_cmp(&b.style.z_index)...);
```

## API Design

```rust
// Tooltip - absolute position, auto-dismiss on mouse leave
let id = overlays.tooltip(content, x, y);

// Dropdown - anchored to view, click-outside dismisses
let id = overlays.dropdown(anchor_id, content, DropdownOptions {
    preferred: Alignment::BottomStart,
    flip: true,
    offset: 4.0,
    arrow: true,
});

// Modal - centered, backdrop, focus trap
let id = overlays.modal(content, ModalOptions {
    backdrop: ModalBackdrop::Blur { radius: 20.0, tint: None },
    dismiss_on_escape: true,
    ..Default::default()
});

// Programmatic control
overlays.close(id, DismissReason::Programmatic);
overlays.close_all();

// Animation tick (call each frame)
overlays.tick(dt);  // Advances enter/exit animations
```

## Files to Create/Modify

| File | Action |
|------|--------|
| `src/overlay/mod.rs` | **Create** - Re-exports |
| `src/overlay/types.rs` | **Create** - OverlayKind, OverlayId, DismissReason, Alignment, AnimationState, ModalBackdrop, OverlayPosition |
| `src/overlay/options.rs` | **Create** - DropdownOptions, ModalOptions, TooltipOptions |
| `src/overlay/entry.rs` | **Create** - OverlayEntry struct |
| `src/overlay/manager.rs` | **Create** - OverlayManager implementation |
| `src/overlay/positioning.rs` | **Create** - Anchor positioning, flip logic, arrow rendering |
| `src/overlay/focus.rs` | **Create** - Focus trapping logic |
| `src/lib.rs` | Add `pub mod overlay;` and re-exports to prelude |
| `Cargo.toml` | Add `overlays` feature flag |

**No changes to Lumina core** - z-index rendering already works.

## Implementation Phases

### Phase 1: Core Types (~80 LOC)
- `OverlayKind`, `OverlayId`, `DismissReason` enums
- `Alignment` enum (12 positions)
- `AnimationState` enum
- `ModalBackdrop` enum with Default impl
- `OverlayPosition` enum
- `OverlayEntry` struct with all fields

### Phase 2: Options & Builders (~60 LOC)
- `DropdownOptions` with defaults (preferred, flip, offset, arrow)
- `ModalOptions` with defaults (backdrop, dismiss_on_escape, trap_focus)
- `TooltipOptions` (delay, offset)

### Phase 3: Lifecycle (~100 LOC)
- `OverlayManager::new()`
- `open()` - push to stack, compute z-base, set `AnimationState::Opening`
- `close()` - set `AnimationState::Closing`, remove when animation completes
- `close_all()` - close all with animation
- `get()`, `get_mut()` accessors

### Phase 4: Positioning (~80 LOC)
- `compute_position()` - resolve `OverlayPosition` to screen coords
- `flip_if_clipped()` - viewport-aware flip logic (~20 LOC)
- `arrow_position()` - compute arrow quad position

### Phase 5: Animation (~60 LOC)
- `tick(dt)` - advance all overlay animations
- Apply opacity/scale based on `AnimationState` and `Transition`
- Remove overlays when `Closing` completes

### Phase 6: Rendering (~100 LOC)
- `generate_quads()` - collect from all overlays with z-offset and animation transforms
- `generate_backdrop_quad()` - modal scrim or blur region
- `generate_arrow_quad()` - arrow triangle for popovers
- Layout computation via shared Taffy

### Phase 7: Event Handling (~150 LOC)
- `handle_pointer_event()` - hit test top-down, dispatch, click-outside
- `handle_key_event()` - Escape handling
- `has_blocking_overlay()` - check if modal is active

### Phase 8: Focus Management (~100 LOC)
- Focus trapping for modals (Tab cycles within)
- Focus restoration on close
- Integration with ViewTree focus state

### Phase 9: Convenience API (~50 LOC)
- `tooltip(content, x, y)` - absolute positioned
- `dropdown(anchor_id, content, options)` - anchored with flip
- `modal(content, options)` - centered with backdrop

### Phase 10: Accessibility (~30 LOC)
- AccessKit announcements for modal open/close
- ARIA role setting (Dialog, Menu)

## Testing Strategy

1. Unit tests for OverlayManager lifecycle (open, close, stack order)
2. Hit testing with overlapping overlays
3. Positioning and flip logic (viewport edge cases)
4. Animation state transitions
5. Focus trapping behavior
6. Click-outside cascading dismissal
7. Escape key dismissal
8. Example: `examples/overlay_demo.rs` (tooltip, dropdown, modal showcase)

## Estimated Total

| Phase | LOC |
|-------|-----|
| 1. Core Types | ~80 |
| 2. Options | ~60 |
| 3. Lifecycle | ~100 |
| 4. Positioning | ~80 |
| 5. Animation | ~60 |
| 6. Rendering | ~100 |
| 7. Events | ~150 |
| 8. Focus | ~100 |
| 9. Convenience API | ~50 |
| 10. Accessibility | ~30 |
| **Total** | **~810** |

## Sources

- [React Portals](https://tiwarivikas.medium.com/understanding-portal-rendering-in-react-447d2b24fcb7)
- [Flutter Overlay](https://api.flutter.dev/flutter/widgets/Overlay-class.html)
- [Flutter OverlayPortal](https://api.flutter.dev/flutter/widgets/OverlayPortal-class.html)
- [Floating UI](https://floating-ui.com/) (positioning algorithms)
- [Apple NSPopover](https://developer.apple.com/documentation/appkit/nspopover) (positioning model)
