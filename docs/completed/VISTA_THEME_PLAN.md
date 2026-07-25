# Vista Theme & Glossy Control Faces

## As Built

`VistaTheme` — Windows Aero, in two appearances (`new()` = Aero Blue,
`graphite()` = the slate color scheme) — plus the theme-layer and engine
primitives it needed. Wired into `widgets_demo` as theme index 7.

The Aqua work established `ButtonSurface` and explicitly deferred "gel surfaces
for other widgets (slider thumb, checkbox, scrollbar)" until that shape proved
itself. It has. This is that follow-up, driven by a theme whose glossiness is
not confined to its buttons.

## What Aero actually is

One face repeated everywhere: a control split hard across its middle into a
lighter upper half and a darker lower half, a one-pixel white hairline just
inside the top edge, and a one-pixel dark rim around everything. The rim is an
inset shadow with spread rather than a border, so the whole appearance lives in
one stack that states can swap.

The signature is the pointer state. Aero does not lighten a control under the
cursor — it **recolors** it, flooding neutral gray with blue. No brightness
adjustment can express that, which is what drove the engine change below.

## Part A: engine — animatable gradient overrides (lumina)

`StyleOverride` could animate a background color, a shadow stack, brightness,
and saturation, but not a gradient. A hover state that swaps a four-stop
neutral face for a four-stop blue one had no way to animate.

- `GradientDefinition::lerp(&to, t)` — blends stop colors, positions, easing,
  and type params when both agree on shape (type, tile mode, color space, stop
  count); swaps at the midpoint otherwise, matching `lerp_filter_chain`.
- `GradientDefinition::flattened_to(color)` — the same geometry with every stop
  set to one color, so a view with no base gradient blends from its flat
  `background` and a solid control can animate into a glossy one.
- `StyleOverride::inline_gradient` + the `apply_override` arm.

`visual_hash` already hashed the full gradient contents, so an interpolated
gradient invalidates per frame with no further change.

## Part B: `Gloss` (`src/theme/mod.rs`)

A vertical multi-stop gradient plus a shadow stack — `ButtonSurface` minus the
blurred highlight layers, label ink, and state deltas. `Option<Gloss>`,
defaulting to `None`, on `TextInputTheme`, `CheckboxTheme`, `RadioTheme`,
`ListTheme`, `TabsTheme`, `ProgressTheme`, and `ScrollViewTheme`. Every
existing theme is byte-identical; `Gloss::apply` is the single application
point, `scaled` handles density and `with_opacity` keeps an auto-hiding
scrollbar's fade working on a gradient thumb.

`ButtonSurface` gained `hover_fill` / `pressed_fill` (per Part A) and
`hover_shadows`, the missing mirror of `pressed_shadows`.

Two constraints are inherent, not deferred work, and are documented in
`docs/reference/THEME_SPECIFICATION.md`: a gloss is mutually exclusive with an
inline material on the same view, and a binary state rendered by a gloss
redraws rather than animating.

`TabsTheme::indicator_height` was loosened from positive to non-negative: a
theme whose active tab is a raised body carries the state in `active_gloss` and
has no indicator strip.

## Part C: `VistaTheme` (`src/theme/vista.rs`)

Palette and control anatomy in the module doc. Notes on the decisions that were
not mechanical:

- **The default button.** Vista marked it with a permanent glow, not a filled
  accent color, so `primary` and `secondary` share a face and differ only by a
  resting halo. Both carry a `focus_shadow`: without one the button falls back
  to the theme's focus *ring*, and a hard rectangle beside a glowing sibling
  reads as two design languages at once.
- **Glass is chrome.** `VistaTheme::glass_material()` is a constructor, not
  `PanelTheme::material`. Vista glazed the window *frame*; the body inside it,
  and every card within that body, stayed opaque. Putting it on `PanelTheme`
  was placement by available slot rather than by meaning — and it showed, as
  gray slabs where the demo's cards should be.
- **No wallpaper.** For the same reason the demo does not paint a desktop
  behind a Vista screen: the page is a window body, and a dark desktop under it
  makes the theme's near-black text unreadable.
- **The danger variant** reuses the window close button's red family in the
  command button's anatomy — Vista had no red command button, and importing one
  from elsewhere would not have belonged.
- **The toggle** is the plainest control the palette allows. Vista had no
  switch, and inventing an Aero one would have been fiction.

## Cut deliberately

- **The progress bar's sweeping sheen.** Vista's determinate bar has a light
  band that travels across the fill. `ContinuousAnimation` rotates, pulses,
  breathes, and shakes — none of which is a sweep — so this needs a new engine
  primitive (an animated gradient phase) rather than an approximation. The
  gradient and the creased trough are here; the travelling highlight is not.
- **Scrollbar stepper arrows.** The widget has no concept of them.
- **Glow text.** `LabelTheme` carries no shadow or outline, so Aero's white
  halo behind titlebar text is unavailable from a theme. `ButtonSurface` labels
  and lumina's `View::text_blur_shadow` can both do it per-call site.
- **A glossy slider thumb.** `ThumbVisuals` is `Copy` and gains a `Vec` if it
  takes a `Gloss`; the same follow-up Aqua named.

## Testing

- `src/theme/vista.rs` unit tests pin the invariants a face has to hold: equal
  stop counts and equal shadow-stack lengths across states (a mismatch makes
  Aero's blue wash pop instead of flood), the hard midline, the default
  button's resting glow, and both appearances passing the debug validators.
- `GradientDefinition::lerp` / `flattened_to` and three `apply_override` cases
  in lumina.
- Goldens: `vista_buttons` (all four states × three variants),
  `vista_widgets` (every glossed control in one image),
  `vista_glass` (the pane over a desktop with hard-edged shapes behind it — a
  smooth gradient blurs to itself and would prove nothing),
  `vista_list_selection`, `vista_graphite_buttons`.
