# Scroll Physics Implementation

## Overview

Lumina UI implements Apple-style scroll physics matching iOS/macOS native behavior. The implementation handles both trackpad (OS-provided momentum) and mouse wheel (custom momentum) inputs.

## Implementation Status

- [x] Velocity estimation from scroll samples
- [x] OS momentum detection (trackpad vs mouse wheel)
- [x] Custom momentum physics for mouse wheel
- [x] Elastic bounce-back with spring physics
- [x] Rubber-band resistance during overscroll

## Key Files

- `src/widgets/list_view.rs` - `ScrollState`, `AxisState`, `ScrollController`
- `src/widgets/scroll_view.rs` - `ScrollView` widget using `ScrollController`
- `examples/scroll_demo.rs` - Demo for testing scroll behavior

## Physics Constants

All constants derived from Apple documentation and WWDC 2018 "Designing Fluid Interfaces":

| Constant | Value | Description |
|----------|-------|-------------|
| `DECELERATION_RATE` | 0.998 | Per-millisecond velocity decay (normal) |
| `RUBBER_BAND_COEFFICIENT` | 0.55 | Overscroll resistance factor |
| `BOUNCE_STIFFNESS` | 1750.0 | Spring stiffness for bounce-back |
| `BOUNCE_DAMPING` | 1.0 | Critical damping ratio |
| `VELOCITY_WINDOW` | 0.1s | Time window for velocity estimation |
| `INPUT_GRACE_PERIOD` | 0.05s | Delay before momentum kicks in |
| `MAX_SAMPLES` | 10 | Ring buffer size for velocity samples |
| `MAX_MOMENTUM_VELOCITY` | 4000.0 | Velocity cap (px/s) |

## Architecture

### Input Handling

```
Scroll Event
    │
    ├── precise=true (Trackpad)
    │   └── Apply delta directly, clear velocity
    │       (OS provides momentum via continued events)
    │
    └── precise=false (Mouse Wheel)
        ├── Apply delta to position
        └── Record sample for velocity estimation
```

### Rubber-Band Resistance

When scrolling past content bounds, resistance increases progressively using iOS formula:

```
resistance = (d * c) / (d + c * x)

where:
  d = viewport dimension
  c = 0.55 (rubber band coefficient)
  x = overscroll distance
```

At the edge (x=0): resistance = 0.55 (55% of delta applied)
As x increases: resistance approaches 0 (infinite resistance)
Maximum theoretical overscroll: ~35% of viewport

### Elastic Bounce-Back

When released in overscroll, content springs back using critically-damped spring:

```
acceleration = -stiffness * displacement - damping * velocity

where:
  stiffness = 1750.0 (derived from WWDC 2018)
  damping = 1.0 (critical damping)
```

This produces a fast, non-oscillating return to bounds.

### Velocity Estimation

For mouse wheel input, velocity is estimated from recent samples:

```rust
struct ScrollSample {
    timestamp_secs: f32,
    delta: f32,
}
```

Algorithm:
1. Collect samples in ring buffer (last 100ms)
2. Compute total delta and time span
3. Estimate velocity = total_delta / time_span
4. Apply damping and clamp to MAX_MOMENTUM_VELOCITY

### Momentum Physics

After input stops (grace period elapsed):

```
velocity *= decay^(dt * 1000)
position += velocity * dt

where:
  decay = 0.998 per millisecond
  After 1 second: 0.998^1000 ≈ 13.5% velocity remaining
```

## Usage

### ScrollController (Recommended)

```rust
let scroll = ScrollController::new();

// In your scroll handler:
scroll.handle_scroll_event(delta_y, precise);

// In your tick/update loop:
scroll.tick(dt);

// Get current offset for rendering:
let offset = scroll.offset();
```

### ScrollView Widget

```rust
let controller = ScrollController::new();

ScrollView::new(controller.signal())
    .axis(ScrollAxis::Vertical)
    .content(|_| {
        // Your scrollable content
    })
    .build()
```

## Testing

Run the scroll demo:
```bash
cargo run --example scroll_demo
```

Test checklist:
- [x] Smooth on 60Hz display
- [x] Smooth on 120Hz+ display
- [x] Works with macOS trackpad (OS momentum)
- [x] Works with mouse scroll wheel (custom momentum)
- [x] Overscroll feels stretchy/natural
- [x] Bounce-back is snappy but not jarring
- [ ] Works on Windows
- [ ] Works on Linux

## References

- [Apple DecelerationRate Documentation](https://developer.apple.com/documentation/uikit/uiscrollview/decelerationrate)
- [WWDC 2018: Designing Fluid Interfaces](https://developer.apple.com/videos/play/wwdc2018/803/)
- [UIScrollView's Inertia, Bouncing and Rubber-Banding](https://holko.pl/2014/07/06/inertia-bouncing-rubber-banding-uikit-dynamics/)
