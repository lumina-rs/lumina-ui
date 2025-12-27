# Overlay Demo Remaining Issues

This document tracks issues found and fixed in the overlay demo.

## Fixed Issues

### Lumina: Painter's Algorithm for Z-Ordering
**Status:** FIXED in Lumina commits `725529b`, `13debcb`

Modal text was disappearing behind scrim. Fixed by implementing unified batching in Frame API so quads and text are sorted together by z-index.

### Lumina: Transition Presets Too Slow
**Status:** FIXED in Lumina

Original presets had stiffness values ~5x too low. Fixed using Apple's formula: `stiffness = (2π / response_seconds)²`

### lumina-ui: Modal Content Height (Issue 1 & 2)
**Status:** FIXED

**Root Cause:** `View::style(new_style)` replaces the entire style, overwriting `flex_direction: Column` from `vstack()`.

**Fix:** Use `with_style(|s| s.background(...))` instead of `.style(card_style)` for containers.

**Files Changed:** `examples/overlay_demo.rs`

### lumina-ui: Animation Speed Configuration (Issue 3)
**Status:** FIXED

**Implementation:** Added `Spring1D` to `OverlayEntry` for proper spring physics. Transitions now use `enter_transition`/`exit_transition` stiffness and damping.

**Files Changed:**
- `src/overlay/entry.rs` - Added `progress_spring` field
- `src/overlay/manager.rs` - Use spring physics in `tick()`
- `src/overlay/options.rs` - Modal defaults to SNAPPY

---

## Remaining Issues

### Lumina: RenderTransform Scale Causes Text Wrap

**Status:** Pending fix in Lumina

**Symptom:** During modal open/close animation (scale 0.98→1.0), button text briefly wraps to a new line.

**Root Cause:** Text is laid out at 100% size but rendered at 98% scale. The slight size reduction causes "Cancel" button text to overflow and wrap.

**Impact:** Minor visual glitch during animation. Functional but noticeable.

**Investigation Points:**
1. Is text being clipped to unscaled bounds while quads scale?
2. Is scissor rect applied at unscaled coordinates?
3. Should RenderTransform scale affect text layout bounds?

**Files to Check:**
- `lumina/src/layout/view_tree.rs` - Transform application to text
- `lumina/src/compositor/` - Text rendering, scissor rects

### Lumina: View::style() Ergonomics

**Status:** Design decision needed

**Issue:** `View::style(style)` replaces entire style instead of merging. Surprising when adding styling to layout containers.

**Current Workaround:** Use `with_style(|s| s.property(...))` for merging.

**Options:**
1. Change `style()` to merge (breaking change)
2. Add `add_style()` or `apply_style()` for merging
3. Deprecate `style()` in favor of `with_style()`
4. Document current behavior prominently

---

## Testing

```bash
cargo run --example overlay_demo --features overlays
```

Expected behavior:
- Main UI text stacks vertically in cards
- Modal shows full content (title, message, buttons)
- Modal is properly centered with scrim
- Animation is smooth (~150-200ms)
- Text is properly obscured by scrim (z-ordering works)
