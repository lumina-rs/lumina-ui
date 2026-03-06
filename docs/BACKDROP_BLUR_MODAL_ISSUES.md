# Backdrop Blur Modal Issues - Investigation Handover

## Summary

The overlay demo (`overlay_demo.rs`) works correctly with `ModalBackdrop::Scrim` but is completely broken with `ModalBackdrop::Blur`. This document captures the investigation findings for future work.

## Reproduction

```bash
cd <workspace>/lumina-ui
cargo run --example overlay_demo --features overlays
```

**Working:** Change line 136-139 in `overlay_demo.rs` to use Scrim:
```rust
.backdrop(ModalBackdrop::Scrim(Color::BLACK.with_alpha(0.5)))
```

**Broken:** Using Blur (current code):
```rust
.backdrop(ModalBackdrop::Blur {
    radius: 16.0,
    tint: Some(Color::BLACK.with_alpha(0.5)),
})
```

## Symptoms with Backdrop Blur

1. **No hover events on main UI** - Buttons don't respond to hover before modal opens
2. **Modal buttons non-functional** - Click events don't fire on Cancel/Delete
3. **Excessive blur** - Background is over-blurred, not the subtle 16px requested
4. **Possible text rendering issues** - Text may be ghosted/doubled

## Key Finding

**All issues are specific to `ModalBackdrop::Blur`.** The same demo with `ModalBackdrop::Scrim` works perfectly:
- Hover states work
- Modal buttons respond to clicks
- Backdrop renders correctly

This strongly suggests the bug is in the blur-specific render path in `lumina/src/compositor/render/mod.rs`, not in the overlay system itself.

## What Was Attempted

### 1. Quad/Text Z-Index Partitioning (render/mod.rs)
- **Hypothesis:** Background vs foreground partitioning wasn't respecting z-index
- **Change:** Modified partitioning to use `min_backdrop_z` threshold
- **Result:** Made blur more extreme, didn't fix events

### 2. Skip Text in Pass 1a (render/mod.rs)
- **Hypothesis:** Text was rendering twice (sharp + blurred)
- **Change:** Skip text rendering in Pass 1a for backdrop blur path
- **Result:** Fixed text ghosting but entire screen was blurred

### 3. Coordinate Transform for Overlay Events (view_tree_events.rs)
- **Hypothesis:** Overlay events weren't being coordinate-transformed
- **Change:** Added `inverse_transform()` call before routing to overlay
- **Result:** No change to mouse event behavior

## Files Modified (Need Reversion)

These files have experimental changes that should be reverted:

1. **`lumina/src/compositor/render/mod.rs`**
   - Quad partitioning changes
   - Text rendering skip in Pass 1a
   - Debug logging additions

2. **`lumina/src/layout/view_tree_events.rs`**
   - Coordinate transformation for overlay pointer/scroll events

3. **`lumina-ui/src/overlay/resolver.rs`**
   - Temporary `hovered_view = None` workaround for Phase 7 API

## Root Cause Hypothesis

The backdrop blur render path (`render_with_backdrop_internal` or similar) likely has fundamental issues with:

1. **Pass sequencing** - The multi-pass blur pipeline may not correctly separate what gets blurred vs what renders sharp on top
2. **Event blocking** - Something in the blur path may be interfering with event propagation (possibly a full-screen quad blocking hits?)
3. **Z-ordering** - The blur compositing may not respect the overlay z-index

## Recommended Next Steps

1. **Revert all experimental changes** to get back to clean state
2. **Compare render paths** - Diff what `Scrim` does vs what `Blur` does in the compositor
3. **Add render debugging** - Visualize what each pass is drawing
4. **Check for blocking geometry** - The blur effect may be creating geometry that blocks pointer events

## Reference: Working Multi-ViewTree Demo

`lumina/examples/multi_viewtree_demo.rs` demonstrates working blur with multiple ViewTrees. Key difference: it uses manual Quad-based scrim, not the `Backdrop::blur()` system. This could be a reference for how blur should work.

## Git State

Changes were made after commit `8003533` (Refactor: Extract ViewTree into submodules).

To see current changes:
```bash
cd <workspace>/lumina && git diff
cd <workspace>/lumina-ui && git diff
```
