# Theme Platform Abstractions — Implementation Plan

This document tracks the work needed in **Lumina** and **lumina-ui** to make all 10 platform abstraction types fully functional. The types already exist in the theme system (`src/theme/mod.rs`); this plan covers the rendering, layout, and behavioral infrastructure they depend on.

## Status Overview

| Theme Property | Status | Blocked On |
|----------------|--------|------------|
| `InteractionFeedback::Tint` | **Ready** | Nothing — already works via `hover_style`/`pressed_style` |
| `InteractionFeedback::Scale` | **Ready** | Nothing — `StyleOverride::scale()` exists |
| `InteractionFeedback::Ripple` | **Blocked** | Lumina: ripple effect system |
| `InteractionFeedback::Reveal` | **Blocked** | Lumina: cursor-tracking radial light shader |
| `InteractionFeedback::None` | **Ready** | Nothing — skip interaction styles |
| `Density` | **Ready** | Nothing — pure math at widget build time |
| `ControlShape::Rounded` | **Ready** | Nothing — `Style::corner_radius()` |
| `ControlShape::Pill` | **Ready** | Nothing — `corner_radius(height / 2.0)` |
| `ControlShape::Sharp` | **Ready** | Nothing — `corner_radius(0.0)` |
| `ControlShape::Squircle` | **Ready** | Nothing — `Style::with_material(Material::new().corner_smoothing(0.6))` |
| `ElevationStyle::Shadow` | **Ready** | Nothing — `Style::shadow()` |
| `ElevationStyle::Tonal` | **Needs impl** | lumina-ui: `tonal_surface()` utility |
| `ElevationStyle::Blur` | **Ready** | Nothing — `Style::backdrop()` |
| `ElevationStyle::Flat` | **Ready** | Nothing — omit shadow/blur |
| `ScrollOverscroll::Bounce` | **Partial** | lumina-ui: already works for scroll_view/list |
| `ScrollOverscroll::Glow` | **Blocked** | lumina-ui: edge glow overlay in scroll widgets |
| `ScrollOverscroll::Clamp` | **Blocked** | lumina-ui: clamp mode in scroll widgets |
| `ButtonOrder` | **Ready** | Nothing — reorder children vec |
| `SeparatorStyle::FullWidth` | **Ready** | Nothing — full-width divider view |
| `SeparatorStyle::Inset` | **Ready** | Nothing — `Style::margin_left()` |
| `SeparatorStyle::None` | **Ready** | Nothing — omit divider |
| `TextFieldVariant::Outlined` | **Ready** | Nothing — `Style::border()` |
| `TextFieldVariant::Underlined` | **Blocked** | Lumina: per-edge borders |
| `TextFieldVariant::Filled` | **Ready** | Nothing — background with no border |
| `TypeScale` (weights) | **Blocked** | Lumina: font weight on simple text |
| `MotionProfile` | **Ready** | Nothing — `Transition::spring(stiffness, damping)` |
| `FocusIndicatorStyle::Ring` | **Ready** | Nothing — existing focus ring rendering |
| `FocusIndicatorStyle::Underline` | **Needs impl** | lumina-ui: underline focus rendering in widgets |
| `ButtonTheme::gradient_strength` | **Needs impl** | lumina-ui: vertical gradient on button backgrounds |

**Summary**: 20/29 ready, 1 partial, 4 blocked on Lumina, 4 blocked on lumina-ui.

---

## Lumina Work Items

### 1. Ripple Effect System

**Priority**: High
**Scope**: ~150 lines across 4 files
**Branch**: `feature/ripple-effect`

A Material Design-style radial ink splash originating from the pointer event coordinates, expanding outward, clipped to the element's shape.

#### What it is

- A semi-transparent circle that starts at the exact (x, y) of a `pointer_down` event
- Expands from radius 0 to covering the entire element over ~300-450ms
- Clipped to the view's bounds and corner radius automatically (SDF mask)
- Fades in opacity as it expands
- Multiple ripples can stack (rapid taps produce overlapping ripples)
- Two phases: expands while held, fades on pointer release

#### Why it can't be faked

The current interaction model (`hover_style`/`pressed_style`) is a boolean state switch between two style snapshots. Ripple needs:

- **A coordinate** — where the click happened, not just "pressed: true"
- **A timeline** — continuous animation from 0% to 100%, not a spring between two states
- **Multiple instances** — each tap creates a new ripple; they overlap and fade independently

#### Implementation

**Shader** (`material.wgsl`) — ~15 lines

Add a ripple color overlay branch to the surface effect system. The SDF shape mask already clips it:

```wgsl
// Inputs: ripple_origin (vec2, normalized 0-1), ripple_progress (0-1), ripple_color (vec4)
let dist = distance(uv, ripple_origin);
let max_radius = max(
    distance(ripple_origin, vec2(0.0, 0.0)),
    max(distance(ripple_origin, vec2(1.0, 0.0)),
    max(distance(ripple_origin, vec2(0.0, 1.0)),
        distance(ripple_origin, vec2(1.0, 1.0))))
);
let radius = ripple_progress * max_radius;
let edge = smoothstep(radius + feather, radius - feather, dist);
let fade = 1.0 - smoothstep(0.6, 1.0, ripple_progress); // fade out in final 40%
color = mix(color, ripple_color.rgb, edge * ripple_color.a * fade);
```

**State tracking** (new `src/ripple.rs` module in Lumina) — ~60 lines

```rust
pub(crate) struct RippleInstance {
    /// Normalized position within the view (0-1).
    pub origin: [f32; 2],
    /// Animation progress (0.0 = just started, 1.0 = complete).
    pub progress: f32,
    /// Whether the pointer has been released (triggers fade phase).
    pub released: bool,
    /// Ripple overlay color.
    pub color: Color,
}
```

ViewTree stores `HashMap<ViewId, Vec<RippleInstance>>` for views that opt in. Maximum 3 concurrent ripples per view — when a 4th is created, the oldest is immediately completed. On each frame tick, advance progress and remove completed ripples.

**View API** (`view.rs`) — ~10 lines

```rust
/// Enables a Material-style ripple effect on pointer interaction.
///
/// The ripple originates from the click/touch point and expands to fill
/// the view's bounds. Color is typically `theme.text.with_alpha(0.12)`.
pub fn ripple(mut self, color: Color) -> Self { ... }
```

**Quad uniform expansion** (`materials.rs`, `buffers.rs`) — ~20 lines

Pass ripple data to the material shader via the per-quad uniform space. Send all active ripples (up to 3) as an array of `(origin, progress, color)` tuples. The shader loops over active ripples and composites them in order.

**ViewTree integration** (`view_tree.rs`) — ~40 lines

- On `PointerEvent::Down` for a view with `.ripple()`: create `RippleInstance` at normalized pointer position
- On `PointerEvent::Up`: mark instance `released = true`
- On tick: advance `progress` based on elapsed time, remove instances where `progress >= 1.0 && released`
- During quad generation: pass active ripple data to the material uniform

#### Reveal Highlight (shares infrastructure)

`InteractionFeedback::Reveal` (Windows Fluent) uses the same shader infrastructure as Ripple but with different behavior: a soft radial gradient follows the pointer position continuously on hover (no click needed), and fades when the pointer leaves. Implementation:

- Reuse the ripple shader's radial gradient logic, but driven by live pointer coordinates instead of a static origin
- Single instance per view (no stacking), updated every frame while hovered
- Radius is fixed (not expanding), opacity modulated by pointer proximity to the view center
- Add `View::reveal_highlight(color: Color)` alongside `View::ripple(color: Color)`

This should be implemented as part of the ripple work item since the shader and uniform plumbing are shared.

#### Testing

- Unit test: ripple instance lifecycle (create, advance, release, complete)
- Visual test: render a button with ripple at known coordinates, compare golden image at 50% progress
- Visual test: render a button with reveal highlight at known pointer position

---

### 2. Font Weight on Simple Text

**Priority**: High
**Scope**: ~30 lines across 2 files
**Branch**: `feature/text-weight`

Simple text (`View::text("hello")`) currently has no way to set font weight. The `TextContent` struct lacks a weight field, even though the cosmic-text backend fully supports all 9 weights and rich text (`SpanStyle`) already exposes them.

#### Current state

- `TextContent` has: `text`, `font_size`, `line_height`, `color`, `align`, `valign`, `overflow`, `shadow`, `outline`, `font_family`
- `SpanStyle` (rich text) has: `weight: Option<FontWeight>` — works correctly
- `FontWeight` enum exists: Thin(100) through Black(900)

#### Implementation

**`text_content.rs`** — Add `weight` field to `TextContent`:

```rust
pub struct TextContent {
    // ... existing fields ...
    /// Font weight (None = Normal/400).
    pub weight: Option<FontWeight>,
}
```

**`view.rs`** — Add builder method:

```rust
/// Sets the font weight for this view's text content.
pub fn text_weight(mut self, weight: FontWeight) -> Self {
    self.ensure_text().weight = Some(weight);
    self
}

/// Shorthand for `.text_weight(FontWeight::Bold)`.
pub fn text_bold(mut self) -> Self {
    self.ensure_text().weight = Some(FontWeight::Bold);
    self
}
```

**`text/renderer.rs`** — Pass weight to cosmic-text buffer creation (it already accepts `FontWeight` for rich text; same path for simple text).

#### Testing

- Unit test: `View::new().text("Bold").text_weight(FontWeight::Bold)` sets weight correctly
- Visual test: render Normal vs Bold side by side, golden image comparison

---

### 3. Per-Edge Borders

**Priority**: Medium
**Scope**: ~60 lines across 2 files
**Branch**: `feature/per-edge-borders`

Currently `Style::border(width, color)` applies a uniform border on all four edges. There is no `border_bottom()`, `border_top()`, etc. This blocks `TextFieldVariant::Underlined` (Fluent/Windows style input with only a bottom border).

#### Current state

- `Style` has: `border_width: f32`, `border_color: Color` — single uniform border
- The quad renderer draws borders as an inset outline with uniform width

#### Implementation

**`style.rs`** — Add per-edge border fields and methods:

```rust
// Replace single border fields with per-edge:
pub border_top: Option<(f32, Color)>,
pub border_right: Option<(f32, Color)>,
pub border_bottom: Option<(f32, Color)>,
pub border_left: Option<(f32, Color)>,

// Keep the uniform shorthand working:
pub fn border(self, width: f32, color: Color) -> Self {
    self.border_top(width, color)
        .border_right(width, color)
        .border_bottom(width, color)
        .border_left(width, color)
}

pub fn border_bottom(mut self, width: f32, color: Color) -> Self {
    self.border_bottom = Some((width, color));
    self
}
// ... same for top, right, left
```

**Quad generation** (`view_tree.rs` or `compositor`) — Render per-edge borders as thin filled rectangle quads. For each edge that has a border set, emit a quad positioned along that edge with the specified width and color. This is simpler than modifying the SDF shader and works with any corner radius (the edge quads are inset within the rounded rect). When all four edges have the same width and color, the existing uniform outline path is used as an optimization.

Each edge stores its own `(f32, Color)` tuple, so edges can have different colors. This enables GTK2/MATE-style 3D-effect borders (light top-left edges, dark bottom-right edges).

#### Testing

- Unit test: `Style::new().border_bottom(1.0, Color::BLACK)` only sets bottom
- Visual test: underlined input field golden image

---

## lumina-ui Work Items

### 4. Tonal Elevation

**Priority**: Low
**Scope**: ~15 lines in 1 file

Material 3 expresses depth through surface color tinting rather than shadows. Higher elevation = more primary color blended into the surface. The tint alpha follows a logarithmic curve from the [Material 3 specification](https://github.com/purofle/material3/blob/main/ColorScheme.kt): `alpha = (4.5 * ln(dp + 1) + 2) / 100`.

#### Decision

Implement as a **public utility function in `src/theme/mod.rs`** in lumina-ui. No Lumina changes needed — this is pure color math called at widget build time. The function takes elevation in dp (as `f32`) and uses the real M3 logarithmic formula.

```rust
/// Computes a tonal surface color at the given elevation.
///
/// Uses the Material 3 logarithmic formula: `alpha = (4.5 × ln(dp + 1) + 2) / 100`.
/// The `tint` color (typically the theme's primary color) is composited over
/// `surface` at the computed alpha.
///
/// Reference values:
///   0dp → 0%,  1dp → 5.1%,  2dp → 6.9%,  3dp → 8.2%,
///   4dp → 9.2%,  6dp → 10.8%,  8dp → 11.9%,  12dp → 13.5%,  24dp → 16.5%
pub fn tonal_surface(surface: Color, tint: Color, elevation_dp: f32) -> Color {
    if elevation_dp <= 0.0 {
        return surface;
    }
    let alpha = ((4.5 * (elevation_dp + 1.0).ln()) + 2.0) / 100.0;
    Color::from_rgba(
        surface.r + (tint.r - surface.r) * alpha,
        surface.g + (tint.g - surface.g) * alpha,
        surface.b + (tint.b - surface.b) * alpha,
        surface.a,
    )
}
```

Widgets that use `ElevationStyle::Tonal` call `tonal_surface(theme.colors().surface, theme.colors().primary, dp)` to compute their background color. The `dp` value comes from the widget's semantic elevation (e.g., cards at 1dp, menus at 2dp, FABs at 3dp, modals at 6dp).

#### Testing

- Unit test: `tonal_surface(WHITE, BLUE, 0.0)` returns pure white; `tonal_surface(surface, tint, 6.0)` produces ~10.8% alpha blend
- Visual test: panel at elevation levels 0, 1, 3, 6, 12, 24 side by side, golden image comparison

### 5. Scroll Overscroll Modes

**Priority**: Medium
**Scope**: ~80 lines in `scroll_view.rs` and `list.rs`

The scroll widgets already implement Apple-style bounce (`ScrollOverscroll::Bounce`). Two modes need adding.

#### `ScrollOverscroll::Clamp`

Remove the rubber-band resistance and spring bounce-back. When the user scrolls past the edge, clamp the offset to `[0, max_scroll]` immediately. This is the simplest change — skip the elastic physics branch.

**In `ScrollState`** / `AxisState`:
- When overscroll is detected and mode is `Clamp`, set offset to the boundary instead of allowing overshoot
- Skip the `RUBBER_BAND_COEFFICIENT` resistance formula
- Skip the spring bounce-back animation

#### `ScrollOverscroll::Glow`

An edge glow effect (like Android's overscroll) instead of rubber-banding. When the user scrolls past the edge:

1. Track overscroll distance (how far past the boundary)
2. Render a gradient overlay at the top or bottom edge of the scroll container
3. The glow intensity is proportional to overscroll velocity/distance
4. Fades out when the user stops scrolling

**Implementation:**
- Add a `glow_intensity: f32` field to `ScrollState` (0.0 = no glow, 1.0 = max)
- On overscroll: set `glow_intensity` based on velocity, clamp offset to boundary
- On tick: decay `glow_intensity` with exponential falloff
- In the scroll_view/list `build()`: when `glow_intensity > 0`, add an absolute-positioned gradient child at the overscrolled edge

The gradient can be a semi-transparent view with vertical linear gradient (colored at the edge, transparent toward center). Lumina supports gradients via `Style::gradient()`.

#### Wiring

Both scroll widgets (`scroll_view.rs`, `list.rs`) read the theme's `scroll_overscroll()` value and branch on it when processing scroll events. This replaces the current hardcoded bounce behavior.

---

### 6. Widget Integration Pass

**Priority**: Medium (after Lumina items land)
**Scope**: Varies per widget

Once the Lumina features are available, each widget needs to actually read the theme properties and use them. This is a per-widget sweep:

| Widget | Properties to consume |
|--------|-----------------------|
| `button` | `InteractionFeedback`, `ControlShape`, `Density`, `MotionProfile`, `gradient_strength` |
| `checkbox` | `InteractionFeedback`, `ControlShape`, `Density` |
| `slider` | `InteractionFeedback`, `Density` |
| `text_input` | `TextFieldVariant`, `ControlShape`, `Density`, `TypeScale` (weight) |
| `panel` | `ElevationStyle`, `ControlShape` |
| `toast` | `ControlPlacement` (done), `ElevationStyle`, `ControlShape` |
| `list` / `scroll_view` | `ScrollOverscroll`, `SeparatorStyle`, `highlight_inset` + `item_radius` |
| `tabs` | `InteractionFeedback`, `SeparatorStyle`, `Density` |
| `select` | `InteractionFeedback`, `ControlShape`, `Density` |
| `tree_view` | `InteractionFeedback`, `SeparatorStyle`, `Density`, `highlight_inset` + `item_radius` |
| Dialog (future) | `ButtonOrder`, `ElevationStyle`, `ControlShape` |
| Labels | `TypeScale` (weights via `text_weight()`) |
| All focusable | `FocusIndicatorStyle` (ring vs underline) |

This does NOT need to happen all at once. Each widget can be updated independently as themes that need the properties are created.

#### Highlight inset wiring (`list`, `tree_view`)

`ListTheme` has `highlight_inset` and `item_radius` fields. Currently neither `list` nor `tree_view` applies them to hover/selection backgrounds. During Phase D, the row style in both widgets needs:

```rust
// Row gets horizontal margin + corner radius from theme
let row_style = Style::new()
    .row()
    .height(tc.item_height)
    .corner_radius(tc.item_radius)
    .margin_left(tc.highlight_inset)
    .margin_right(tc.highlight_inset)
    .padding_left(tc.item_padding - tc.highlight_inset) // keep content alignment
    .padding_right(tc.item_padding - tc.highlight_inset)
    // ...
```

With `highlight_inset: 0.0` and `item_radius: 0.0` (current default), behavior is unchanged. An Apple-style theme sets `highlight_inset: 4.0` and `item_radius: 6.0` for inset pill highlights.

#### Button gradient wiring (`button`)

When `ButtonTheme::gradient_strength > 0.0`, the button widget should apply a vertical gradient instead of a solid background. The top color is lightened by `gradient_strength` relative to the base color:

```rust
if tc.gradient_strength > 0.0 {
    let top = lighten(bg, tc.gradient_strength); // e.g., 3% lighter
    style = style.gradient(top, bg); // top-to-bottom linear gradient
}
```

With `gradient_strength: 0.0` (default), the button uses a flat solid color as today.

#### Focus indicator wiring (all focusable widgets)

When `FocusRingTheme::style` is `FocusIndicatorStyle::Underline`, the focus indicator is rendered as a horizontal line below the element instead of an outline ring. The line uses `FocusRingTheme::width` for thickness and `FocusRingTheme::color` for color. Widgets that render focus rings (button, checkbox, text_input, slider, tabs, list items) need to branch on this field. The underline is an absolute-positioned child view at the bottom of the element.

---

## Implementation Order

```
Phase A — Lumina prerequisites (unblocks theme properties)
  1. Font weight on simple text         [~30 lines, high priority]
  2. Per-edge borders                    [~60 lines, medium priority]
  3. Ripple + reveal effect system       [~180 lines, high priority]

Phase B — lumina-ui scroll modes
  4. ScrollOverscroll::Clamp             [~20 lines]
  5. ScrollOverscroll::Glow              [~60 lines]

Phase C — lumina-ui utilities
  6. tonal_surface() helper              [~15 lines]

Phase D — Widget integration pass
  7. Wire theme properties into widgets  [per-widget, incremental]
```

Phases A and B can run in parallel. Phase C is trivial. Phase D is incremental and ongoing — each widget gets updated as needed, not in a single sweep.

---

## Verification Checklist

After all phases complete, every variant of every theme property should be demonstrable:

- [ ] `InteractionFeedback::Tint` — button darkens on hover (existing)
- [ ] `InteractionFeedback::Scale` — button shrinks to 0.97 on press
- [ ] `InteractionFeedback::Ripple` — button shows radial ink splash from click point
- [ ] `InteractionFeedback::Reveal` — button shows cursor-tracking radial light on hover (Fluent)
- [ ] `InteractionFeedback::None` — button has no hover/press visual
- [ ] `Density` — same layout at 0.8x (compact) and 1.2x (spacious)
- [ ] `ControlShape::Rounded` — 8px corner radius button
- [ ] `ControlShape::Pill` — capsule button
- [ ] `ControlShape::Sharp` — square-cornered button
- [ ] `ControlShape::Squircle` — iOS superellipse button
- [ ] `ElevationStyle::Shadow` — panel with drop shadow
- [ ] `ElevationStyle::Tonal` — panel with tinted surface (Material 3)
- [ ] `ElevationStyle::Blur` — panel with backdrop blur
- [ ] `ElevationStyle::Flat` — panel with no depth
- [ ] `ScrollOverscroll::Bounce` — rubber-band at edges (existing)
- [ ] `ScrollOverscroll::Glow` — Android-style edge glow
- [ ] `ScrollOverscroll::Clamp` — hard stop at edges
- [ ] `ButtonOrder::ConfirmTrailing` — OK on the right (macOS)
- [ ] `ButtonOrder::ConfirmLeading` — OK on the left (Windows)
- [ ] `ButtonOrder::Stacked` — vertical buttons (iOS)
- [ ] `SeparatorStyle::FullWidth` — full-width list divider
- [ ] `SeparatorStyle::Inset` — iOS-style inset divider
- [ ] `SeparatorStyle::None` — no divider
- [ ] `TextFieldVariant::Outlined` — bordered input (existing)
- [ ] `TextFieldVariant::Underlined` — bottom-border-only input
- [ ] `TextFieldVariant::Filled` — filled background input
- [ ] `TypeScale` — heading in semibold, body in regular, label in medium
- [ ] `MotionProfile` — snappy (0.15s) vs gentle (0.4s) spring transitions
- [ ] `FocusIndicatorStyle::Ring` — outline ring around focused element (existing)
- [ ] `FocusIndicatorStyle::Underline` — bottom line under focused element (KDE Breeze)
- [ ] `ButtonTheme::gradient_strength` — subtle top-to-bottom gradient on button (KDE Breeze)
- [ ] `ListTheme::highlight_inset` — inset pill highlight vs full-bleed (Apple menus)
