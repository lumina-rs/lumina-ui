# Lumina UI Theme Specification

Exact specifications for the lumina-ui theme system, matching the code in `src/theme/`.

> **Note — two theming systems, one gap.** This `Theme` trait (Rust, per-widget) is
> *not* the same as lumina's plaintext TOML theme format (`lumina/src/tools/style_format.rs`,
> per-`Style`). They're currently unconnected, and the TOML side can't express rich glass
> optics (bevel/specular/vibrancy/tint) because those live only on `Material`, not `Style`.
> The framing and the options for bridging them ("shareable refractive glass in a file") are in
> `lumina/docs/implementation_plans/THEME_SERIALIZATION_PLAN.md`.

---

## Theme Trait

The central interface. Widgets query the theme for colors, spacing, and widget-specific styling. All widget theme methods return structs with `Option<Color>` fields — when `None`, widgets fall back to base `ThemeColors`.

```rust
pub trait Theme {
    // Core
    fn colors(&self) -> &ThemeColors;
    fn spacing(&self) -> &SpacingScale;
    fn radii(&self) -> &RadiusScale;
    fn timing(&self) -> &ThemeTiming;
    fn focus_ring(&self) -> &FocusRingTheme;

    // Widget-Specific
    fn button(&self) -> &ButtonTheme;
    fn text_input(&self) -> &TextInputTheme;
    fn checkbox(&self) -> &CheckboxTheme;
    fn slider(&self) -> &SliderTheme;
    fn label(&self) -> &LabelTheme;
    fn panel(&self) -> &PanelTheme;
    fn list(&self) -> &ListTheme;
    fn menu(&self) -> &MenuTheme;
    fn menu_bar(&self) -> &MenuBarTheme;
    fn select(&self) -> &SelectTheme;
    fn scroll_view(&self) -> &ScrollViewTheme;
    fn tabs(&self) -> &TabsTheme;
    fn segmented_control(&self) -> SegmentedControlTheme; // default: SegmentedControlTheme::default()
    fn toast(&self) -> &ToastTheme;
    fn icon_button(&self) -> &IconButtonMetrics;
    fn markdown(&self) -> MarkdownTheme;                 // default: MarkdownTheme::default()
    fn calendar(&self) -> CalendarTheme;                 // default: CalendarTheme::default()

    // Platform Abstractions (with defaults)
    fn interaction_feedback(&self) -> InteractionFeedback;
    fn density(&self) -> Density;
    fn control_shape(&self) -> ControlShape;
    fn elevation_style(&self) -> ElevationStyle;
    fn scroll_overscroll(&self) -> ScrollOverscroll;
    fn button_order(&self) -> ButtonOrder;
    fn separator_style(&self) -> SeparatorStyle;
    fn text_field_variant(&self) -> TextFieldVariant;
    fn type_scale(&self) -> TypeScale;
    fn motion_profile(&self) -> MotionProfile;

    // Convenience (with defaults)
    fn font_family(&self) -> &str;
    fn monospace_font_family(&self) -> &str;             // system_monospace_font_family() ("monospace")
    fn font_features(&self) -> Option<FontFeatures>;     // None (use family defaults unchanged)
    fn text_style(&self, tier: TextTier) -> TextMetrics;  // tokens().text(tier)
    fn space(&self, step: Space) -> f32;                 // step.resolve(spacing(), &density())
    fn tokens(&self) -> DesignTokens;                    // scales, ramp, density, motion as lumina's bundle
    fn button_height(&self) -> f32;      // button().height
    fn input_height(&self) -> f32;       // text_input().height
    fn focus_ring_width(&self) -> f32;   // focus_ring().width
    fn focus_ring_offset(&self) -> f32;  // focus_ring().offset
}
```

---

## ThemeColors

19 fields. All three concrete themes share this struct — they differ only in values.

```rust
pub struct ThemeColors {
    pub primary: Color,          // Brand/accent (buttons, selections)
    pub secondary: Color,        // Secondary accent
    pub background: Color,       // Page / app chrome
    pub surface: Color,          // Cards, panels, sidebars
    pub surface_elevated: Color, // Popovers, dropdowns, modals
    pub text: Color,             // Primary text
    pub text_secondary: Color,   // Muted text
    pub text_tertiary: Color,    // Placeholders, timestamps, hints
    pub disabled: Color,         // Disabled elements
    pub error: Color,            // Error/danger
    pub success: Color,          // Success/positive
    pub warning: Color,          // Warning
    pub border: Color,           // Default borders
    pub divider: Color,          // Thin separators (lower contrast than border)
    pub focus_ring: Color,       // Focus indicator (typically accent @ alpha)
    pub selection: Color,        // Text/item selection (typically accent @ low alpha)
    pub hover_overlay: Color,    // Semi-transparent hover
    pub press_overlay: Color,    // Semi-transparent press
    pub row_stripe: Color,       // Every other row of a striped list or table
}
```

### Surface Hierarchy

Three tiers — page → card → popover:

| Tier | Purpose | Default | Frosted | Obsidian |
|------|---------|---------|---------|----------|
| `background` | Page / app chrome | `#FFFFFF` | `#E4E4E7` | `#121214` |
| `surface` | Cards, panels | `#F9FAFB` | `#F2F2F7` | `#1C1C1E` |
| `surface_elevated` | Popovers, modals | `#FFFFFF` | `#FFFFFF` | `#2C2C2E` |

### Accent Derivation Rules

Each theme has **one** accent blue. All accent-derived values use that single hue:

| Theme | Accent | Rationale |
|-------|--------|-----------|
| Default | `#0066FF` | Clean, slightly deeper blue |
| Frosted | `#007AFF` | Vivid blue accent |
| Obsidian | `#0A84FF` | Elevated dark-mode blue |

Derived values:

```
focus_ring:     accent @ 50% alpha (light), 40-70% alpha (dark)
selection:      accent @ 25% alpha (light), 30% alpha (dark)
```

### Semantic Colors (Unified)

All themes share the same hue family per intent:

| Intent | Light | Dark |
|--------|-------|------|
| Success | `#34C759` | `#30D158` |
| Warning | `#FF9500` | `#FF9F0A` |
| Error | `#FF3B30` | `#FF453A` |

---

## Structural Tokens

`SpacingScale`, `RadiusScale`, `Space`, `Radius`, `Density`, `TypeScale`,
`TypeRamp`, `TextMetrics`, and `MotionProfile` are defined in lumina
(`lumina::api::design`) and re-exported from `lumina_ui::theme`; a theme chooses
their values.

### SpacingScale

```rust
pub struct SpacingScale {
    pub xs: f32,   // 2.0
    pub sm: f32,   // 4.0
    pub md: f32,   // 8.0
    pub lg: f32,   // 16.0
    pub xl: f32,   // 24.0
    pub xxl: f32,  // 32.0
}
```

### RadiusScale

```rust
pub struct RadiusScale {
    pub none: f32, // 0.0
    pub sm: f32,   // 4.0  — checkboxes, small tags
    pub md: f32,   // 6.0  — inputs, buttons
    pub lg: f32,   // 8.0  — cards
    pub xl: f32,   // 12.0 — panels, modals
    pub full: f32, // 9999.0 — pills, circles
}
```

### ThemeTiming

How long the interface waits before something happens — not how it moves once
it starts, which is `MotionProfile`.

```rust
pub struct ThemeTiming {
    pub fast: Duration,          // 100ms
    pub normal: Duration,        // 200ms — submenu hover-to-open
    pub slow: Duration,          // 300ms — submenu hover-to-close
    pub tooltip_delay: Duration, // 500ms
}
```

`tooltip_delay` sits off the fast/normal/slow scale deliberately: a tooltip
waits far longer than any other delay, so that a pointer passing over a trigger
does not summon it.

---

## Focus Ring

```rust
pub struct FocusRingTheme {
    pub style: FocusIndicatorStyle,    // Ring (default) or Underline
    pub width: f32,                     // 3.0
    pub offset: f32,                    // 1.0 — breathing room from element edge
    pub color: Color,                   // #007AFF @ 50%
    pub corner_radius_offset: f32,      // 2.0 — added to element's radius
    pub danger_color: Color,            // #FF3B30 @ 40%
    pub keyboard_only: bool,            // true — no ring on click
}

pub enum FocusIndicatorStyle {
    Ring,      // macOS, GNOME
    Underline, // KDE Breeze
}
```

---

## Glossy Control Faces

`Gloss` is the flat-widget counterpart to `ButtonSurface`: a vertical
multi-stop gradient (`fill`) plus a shadow stack (`shadows`) in which outer and
inset shadows mix freely. One `Gloss` can therefore carry a face gradient, a
one-pixel inner top hairline (`inset`, zero blur, `[0, 1]` offset), a sunken
crease, and a drop shadow.

Every widget that accepts one takes `Option<Gloss>` defaulting to `None`, where
the widget paints its solid background exactly as before. Set, the gloss
*replaces* that background. `Gloss::apply(style)` is the single application
point; the widget density-scales the geometry first.

| Theme struct | Field(s) |
|---|---|
| `TextInputTheme` | `field_gloss` |
| `CheckboxTheme` | `unchecked_gloss`, `checked_gloss` |
| `RadioTheme` | `circle_gloss` |
| `ListTheme` | `selected_gloss` |
| `TabsTheme` | `active_gloss`, `inactive_gloss` (+ `tab_corner_radii`) |
| `SegmentedControlTheme` | `track_gloss`, `inactive_gloss`, `active_gloss` (+ `style`, `divider`, `track_shadows`) |
| `ProgressTheme` | `track_gloss`, `fill_gloss` (+ `track_border`) |
| `ScrollViewTheme` | `track_gloss`, `thumb_gloss`, `thumb_hover_gloss` |

Two constraints follow from `StyleOverride` carrying a gradient but a widget
still owning only one fill:

- A gloss and an **inline material** are mutually exclusive on the same view —
  a material suppresses the style-level shadows and gradients a gloss is made
  of. `ControlShape::Squircle` corner smoothing is therefore skipped wherever a
  gloss is active, exactly as it is for `ButtonSurface`.
- A **binary state** rendered by a gloss (list selection, active tab) redraws
  rather than animating: the widget drops its flat `StyleOverride::background`
  swap, which the gradient would paint over anyway. Hover on a glossy control
  lightens via `brightness` instead.

`VistaTheme` is the reference consumer.

## Widget Themes

All three themes share these structural metrics. Only colors differ per theme.

### ButtonTheme

| Field | Default | Notes |
|-------|---------|-------|
| `height` | 36.0 | |
| `padding_horizontal` | 16.0 | |
| `padding_vertical` | 8.0 | |
| `corner_radius` | 8.0 | |
| `border_width` | 1.0 | |
| `text` | `TextTier::Control` | Ramp tier for the label |
| `gradient_strength` | 0.0 | KDE Breeze style ~0.03 for gradient |

Color fields (`Option<Color>`, `None` = auto-derive from `ThemeColors`):
`primary_background`, `primary_hover`, `primary_pressed`, `primary_text`,
`secondary_background`, `secondary_text`, `secondary_hover`, `secondary_pressed`,
`danger_background`, `danger_hover`, `danger_pressed`, `danger_text`,
`ghost_hover_background`, `disabled_background`, `disabled_text`

Per-variant borders (`Option<(f32, Color)>` = `(width, color)`, `None` = the
legacy look): `primary_border` (default: no border — solid fill),
`secondary_border` (default: accent border at `border_width`),
`danger_border` (default: no border). This is what lets a theme express the
"accent-rimmed face" default-button idiom — `BreezeTheme` is the reference
consumer.

**Gel surfaces** (`Option<ButtonSurface>`, `None` = flat colors):
`primary_surface`, `secondary_surface`. A `ButtonSurface` is a complete
decorated button — multi-stop gradient fill, stacked box-shadows, blurred
`SurfaceHighlight` layers (shine/glow) clipped by the button shape, a focus
halo appended to the shadow stack (replacing the focus ring), hover/pressed
brightness deltas, per-state fills and shadow stacks, and `SurfaceLabel` ink
(outline, blurred shadow, tracking). Geometry is logical px designed against the theme's button height;
the widget density-scales it. `AquaTheme` is the reference consumer — its
values derive from lumina's gel parity fixture (see `docs/completed/AQUA_THEME_PLAN.md`).
**Per-state deltas.** `hover_brightness` / `pressed_brightness` wash the
resting fill toward white or black. A state that changes *hue* — Aero's neutral
button flooding blue under the pointer — needs `hover_fill` / `pressed_fill`,
which restate the stops and blend against `fill` stop-wise (via lumina's
`StyleOverride::inline_gradient`). `hover_shadows` / `pressed_shadows` do the
same for the shadow stack. Give each state the same stop and shadow *count* as
the resting one, or the engine cuts between them at the transition midpoint
instead of blending.

Surfaces are incompatible with `ControlShape::Squircle` (an inline material
suppresses the style-level shadows and gradients a surface is made of);
corner smoothing is skipped when a surface is active. Disabled buttons always
render the flat path.

### TextInputTheme

| Field | Default | Notes |
|-------|---------|-------|
| `height` | 36.0 | |
| `padding_horizontal` | 12.0 | |
| `corner_radius` | 8.0 | |
| `border_width` | 1.0 | |
| `cursor_width` | 2.0 | |
| `cursor_blink_ms` | 530 | Standard blink rate |
| `text` | `TextTier::Control` | Ramp tier for the field text |
| `line_height_multiplier` | `None` | Multi-line leading; `None` = the `Body` tier's ratio |

Color fields: `background`, `border_color`, `focus_border_color`, `text_color`,
`placeholder_color`, `selection_color`, `cursor_color`

### CheckboxTheme

| Field | Default |
|-------|---------|
| `size` | 18.0 |
| `corner_radius` | 4.0 |
| `border_width` | 2.0 |
| `label_gap` | 8.0 |
| `text` | `TextTier::Control` |

Color fields: `unchecked_background`, `unchecked_border`, `checked_background`,
`check_color`, `hover_background`

### SliderTheme

| Field | Default |
|-------|---------|
| `track_height` | 4.0 |
| `track_radius` | 2.0 |
| `show_tooltip` | true |

The thumb uses `InteractionStates<ThumbVisuals>` for per-state appearance (idle/hover/pressed/disabled). Default is `ThumbVisuals::solid(16.0, Color::WHITE)`. Frosted/Obsidian use glass-on-press:

```rust
thumb: InteractionStates {
    idle: ThumbVisuals::solid(20.0, Color::WHITE),
    pressed: Some(ThumbVisuals::glass(26.0, 10.0, tint)),
    ..
}
```

### LabelTheme

Sizes come from the type ramp (see [Type Ramp](#type-ramp)); the struct
carries only colors a theme may pin instead of deriving from `ThemeColors`.

| Field | Default |
|-------|---------|
| `color` | `None` (→ `text`) |
| `secondary_color` | `None` (→ `text_secondary`) |

### PanelTheme

| Field | Default | Notes |
|-------|---------|-------|
| `padding` | 16.0 | |
| `gap` | 8.0 | |
| `corner_radius` | 12.0 | |
| `border_width` | 1.0 | |
| `shadow` | 8.0 | Softness |
| `glass_blur` | 0.0 | Frosted/Obsidian: 12.0 |

### ListTheme

| Field | Default |
|-------|---------|
| `item_height` | 44.0 |
| `item_padding` | 16.0 |
| `item_radius` | 0.0 |
| `highlight_inset` | 0.0 |
| `striped` | false |
| `stripe_color` | `None` (the theme's `row_stripe`) |

### MenuTheme

| Field | Default | Notes |
|-------|---------|-------|
| `corner_radius` | 8.0 | |
| `border_width` | 0.5 | Thinner for floating elements |
| `padding` | 4.0 | |
| `min_width` | 180.0 | |
| `shadow` | 12.0 | |
| `item_height` | 28.0 | Dense |
| `item_padding` | 12.0 | |
| `item_radius` | 4.0 | |
| `highlight_inset` | 4.0 | Inset pill highlight |
| `separator_height` | 1.0 | |
| `separator_inset` | 12.0 | |
| `separator_padding` | 4.0 | |
| `item_text` | `TextTier::Control` | Item labels; shortcuts one px smaller |
| `section_text` | `TextTier::Footnote` | Section headers |
| `checkmark_glyph` | `✓` | |

### MenuBarTheme

| Field | Default |
|-------|---------|
| `height` | 24.0 |
| `border_width` | 0.5 |
| `title_padding_horizontal` | 12.0 |
| `title_text` | `TextTier::Callout` |
| `gap` | 0.0 |

### SelectTheme

The trigger takes its field chrome from `TextInputTheme` and the menu it opens
is a `MenuTheme` menu, so this holds only what is the select's own.

| Field | Default |
|-------|---------|
| `trigger_min_width` | 180.0 |

### TabsTheme

| Field | Default |
|-------|---------|
| `height` | 40.0 |
| `padding_horizontal` | 16.0 |
| `indicator_height` | 2.0 |
| `indicator_radius` | 1.0 |
| `border_width` | 1.0 |
| `text` | `TextTier::Control` |

### SegmentedControlTheme

Serialized under `[segmented_control]` in `ThemeConfig` (`serde` feature). `Option` fields inherit from `ThemeColors` and `ButtonTheme` when `None`.

| Field | Default | Notes |
|-------|---------|-------|
| `style` | `SegmentedControlStyle::Track` | `Track` = recessed trough + sliding active pill; `Joined` = flush edge-to-edge segments with outer-end radii and shared 1px internal hairlines (used by `AquaTheme`) |
| `padding_horizontal` | `None` | Per-segment horizontal padding before density scaling (`None` derives from `button.padding_horizontal`) |
| `border_width` | `None` | `None` falls back to `button.border_width` (`Track`) or `1.0` (`Joined`) |
| `track_padding` | `None` | Inset between outer track and segments in `Track` mode (`None` = `2.0`; ignored in `Joined`) |
| `segment_gap` | `None` | Gap between segments in `Track` mode (`None` = `track_padding`; ignored in `Joined`) |
| `divider` | `None` | Internal hairline `(width, color)` between resting joined segments (`None` falls back to `border_width` + `track_border`) |
| `track_background` / `track_border` | `None` | Fall back to `text_input.background` (translucent themes) or `colors.background`, and `colors.border` |
| `active_background` / `active_border` | `None` | Fall back to `colors.selection` and `colors.primary` @ 55% alpha |
| `active_text` / `inactive_text` | `None` | Fall back to `colors.text` and `colors.text_secondary` |
| `track_gloss` / `inactive_gloss` / `active_gloss` | `None` | Optional `Gloss` faces; glossy segments lighten/darken on hover/press via `brightness` |
| `track_shadows` | `[]` | Unified outer shadow stack on the control shell (e.g. Aqua's capsule drop shadow) |

### ToastTheme

| Field | Default | Notes |
|-------|---------|-------|
| `min_height` | 44.0 | |
| `padding_horizontal` | 16.0 | |
| `padding_vertical` | 12.0 | |
| `corner_radius` | 12.0 | |
| `shadow` | 12.0 | |
| `text` | `TextTier::Body` | |
| `max_width` | 360.0 | |
| `dismiss_placement` | `Inline` | |

Toast variant backgrounds (`info_background`, `success_background`, `warning_background`, `error_background`) default to `None`. When `None`, the toast widget derives them by blending the semantic color onto `surface_elevated`:
- Light: `surface_elevated.lerp(semantic, 0.08)` (0.10 for warning)
- Dark: `surface_elevated.lerp(semantic, 0.10-0.12)`

### ScrollViewTheme

| Field | Default |
|-------|---------|
| `scrollbar_width` | 8.0 |
| `min_thumb_height` | 32.0 |
| `scrollbar_radius` | 4.0 |
| `auto_hide` | true |
| `fade_duration` | 0.3 |

### SplitViewTheme

Serialized under `[split_view]` in `ThemeConfig` (`serde` feature). `Option` color fields inherit from `ThemeColors` (`divider`, `primary`, `text_secondary`).

| Field | Default | Notes |
|-------|---------|-------|
| `divider_width` | `4.0` | Visual and layout thickness along the split axis (`px`) |
| `divider_hit_width` | `8.0` | Decoupled pointer reaction zone along the split axis via `Style::hit_slop`; clamps up to `divider_width`. Overridable per widget via `SplitView::divider_hit_width` |
| `divider_inset` | `0.0` | Cross-axis inset on both ends of the divider bar (`px`); `> 0.0` shortens the bar away from rounded pane corners with pill end caps. Overridable per widget via `SplitView::divider_inset` |
| `show_handle` | `true` | Draws a centered 2 px grip pill when `divider_width >= 3.0` |
| `handle_length` | `24.0` | Grip pill length along the cross-axis (`px`) |
| `divider_color` / `divider_hover_color` / `divider_drag_color` / `handle_color` | `None` | Fall back to `divider`, `primary @ 0.3`, `primary`, and `text_secondary` |

### IconButtonMetrics

| Field | Default | Notes |
|-------|---------|-------|
| `visual_size` | 24.0 | Visual size != touch target |
| `corner_radius` | 12.0 | Circular |
| `glyph_size` | 11.0 | |
| `hover_opacity` | 0.08 | 0.10 for dark themes |

### MarkdownTheme

Defaulted on `Theme::markdown()` and serialized under `[markdown]` in `ThemeConfig` (`serde` feature). `Option` fields inherit from `ThemeColors`, `SpacingScale`, `RadiusScale`, and `system_monospace_font_family()` (`"monospace"`).

| Field | Default | Notes |
|-------|---------|-------|
| `heading_tiers` | `[Title, Subtitle, Heading, Subheading, Callout, Caption]` | H1–H6 mapped to `TypeRamp` / `TextTier` |
| `heading_divider_max_level` | `1` | Draws a subtle bottom divider for headings `<=` level (0 disables) |
| `body_text` / `code_text` / `table_header_text` | `Body` / `Callout` / `Body` | Text tiers for prose, code, and table headers |
| `code_font_family` | `None` | Falls back to `theme.monospace_font_family()` (`"monospace"` by default) |
| `block_gap` / `list_item_gap` / `list_indent` | `None` / `None` / `20.0` | Block & list vertical rhythm (`None` → `spacing.md` / `spacing.xs`) |
| `link_color` / `link_underline` | `None` / `true` | `None` → `colors.primary` |
| `inline_code_color` / `inline_code_background` | `None` / `None` | `None` → `colors.text` on tinted `colors.surface` |
| `code_block_*` | `None` / `12.0` / `None` / `true` | Surface, header bar, border, padding, radius, and `show_copy_button` |
| `blockquote_*` | `3.0` / `None` / `12.0` | Inline-start accent border (flips automatically in RTL), fill, padding |
| `table_*` | `None` / `8.0` / `6.0` / `true` | Header/stripe/border fills, cell padding, zebra striping |
| `rule_color` / `rule_thickness` | `None` / `1.0` | Horizontal rule (`None` → `colors.divider`) |

### CalendarTheme

Defaulted on `Theme::calendar()` and serialized under `[calendar]` in `ThemeConfig` (`serde` feature). `Option` fields inherit from `ThemeColors`, `SpacingScale`, `RadiusScale`, `ControlShape`, and `best_ink(...)`.

| Field | Default | Notes |
|-------|---------|-------|
| `header_text` / `weekday_text` / `day_text` | `Subheading` / `Caption` / `Callout` | Typography tiers for month header, weekday labels, and grid cells |
| `cell_size` / `cell_gap` | `32.0` / `2.0` | Base square day cell dimensions (scaled by `ControlSize` and `Density`) |
| `cell_radius` | `None` | Falls back to `ControlShape` (`Pill` → `cell_size / 2`, `Sharp` → `0`, else `radii.sm`) |
| `container_padding` / `container_radius` | `None` / `None` | Standalone framed container (`None` → `spacing.md` / `radii.md`) |
| `background` / `border_color` / `border_width` | `None` / `None` / `1.0` | Standalone surface (`None` → `colors.surface_elevated` / `colors.divider`) |
| `selected_background` / `selected_text` | `None` / `None` | Selected day and range endpoints (`None` → `colors.primary` / `best_ink(selected_background)`) |
| `range_background` / `range_text` | `None` / `None` | Interior range span (`None` → `colors.selection` / `colors.text`) |
| `range_style` | `Connected` | `CalendarRangeStyle::Connected` joins consecutive range days into one gapless horizontal ribbon per week row (while keeping vertical week gaps and unselected cell spacing); `Separated` renders individual rounded tiles separated by `cell_gap` |
| `today_border_color` | `None` | Unselected today ring (`None` → `colors.primary`) |
| `hover_background` | `None` | Composited via `background_overlay` (`None` → `colors.hover_overlay`) |
| `outside_month_text` / `weekday_color` | `None` / `None` | Muted outside-month days (`colors.text_tertiary`) and weekday header ink (`colors.text_secondary`) |
| `disabled_opacity` | `0.38` | Alpha multiplier applied to disabled cells, nav icons, and footer actions |

### ControlPlacement

```rust
pub enum ControlPlacement {
    Inline,      // Flows with content (default)
    TopStart,    // Absolute top-left (LTR)
    TopCenter,
    TopEnd,      // Absolute top-right (LTR)
    BottomStart,
    BottomCenter,
    BottomEnd,
}
```

---

## Platform Abstractions

All have defaults on the `Theme` trait — override per-theme for platform personality.

| Abstraction | Type | Default | Purpose |
|------------|------|---------|---------|
| `InteractionFeedback` | Enum: Tint/Scale/Ripple/Reveal/None | Tint | Hover/press visual style |
| `Density` | Struct: scale + min_target_size + text | 1.0 / 24px / Standard | Spacing multiplier and text density step |
| `ControlShape` | Enum: Rounded/Pill/Sharp/Squircle | Rounded(8.0) | Shape language |
| `ElevationStyle` | Enum: Shadow/Tonal/Blur/Flat | Shadow | Depth expression |
| `ScrollOverscroll` | Enum: Bounce/Glow/Clamp | Bounce | Edge behavior |
| `ButtonOrder` | Enum: ConfirmTrailing/ConfirmLeading/Stacked | ConfirmTrailing | Dialog buttons |
| `SeparatorStyle` | Enum: FullWidth/Inset/None | FullWidth | List dividers |
| `TextFieldVariant` | Enum: Outlined/Underlined/Filled | Outlined | Input structure |
| `TypeScale` | Struct: body/heading/label weights + `TypeRamp` | 400/600/500 / neutral ramp | Weights and the type ramp (below) |
| `MotionProfile` | Struct: spring_duration/spring_bounce | 300 ms/0.0 | Animation personality; `transition()` is the ambient spring the app runner installs as the renderer default, so every interactive view follows it unless it sets its own `.transition()` |

---

## Type Ramp

`TypeScale::ramp` is a `TypeRamp`: one `TextTierStyle` per `TextTier`, indexed
by tier. A tier is a role, not a size — widgets and `Label` presets ask for a
tier and receive a `TextMetrics` (size, `FontWeight`, line height in px, letter
spacing) resolved against the theme's weights and `Density`.

```rust
pub enum TextTier { Display, Title, Subtitle, Heading, Subheading, Body, Control, Callout, Caption, Footnote }

pub struct TextTierStyle {
    pub size: f32,               // logical px at standard text density
    pub weight: TextWeightRole,  // Body | Heading | Label → the TypeScale weight
    pub line_height: f32,        // multiplier
    pub letter_spacing: f32,     // px
    pub density_step: f32,       // px moved per TextDensity step; 0 pins the tier
}

pub struct TextMetrics { pub size: f32, pub weight: FontWeight, pub line_height: f32 /* px */, pub letter_spacing: f32 }

View::new().text("Save").text_tier(TextTier::Control)  // lumina resolves it at layout
label("Title").tier(TextTier::Title)           // Label; presets are one-liners over this
theme.text_style(TextTier::Control)            // resolved now, for this theme
View::new().text("Save").typography(style)     // explicit metrics the tier won't replace
```

A tier is stored on the text and resolved by lumina at layout against the
`DesignTokens` the runner installs from `theme.tokens()` each frame; text with
no tier is `Body`. `typography` is for metrics resolved against a theme other
than the ambient one, such as a builder previewing a project's theme.

### Neutral ramp

The ramp shared by Default, Frosted, Obsidian, Glass, and High Contrast.

| Tier | Size | Weight role | Line height | Tracking | Density step | Used by |
|------|-----:|-------------|------------:|---------:|-------------:|---------|
| `Display` | 28 | Heading | 1.15 | −0.5 | 0 | hero numbers, splash |
| `Title` | 22 | Heading | 1.2 | −0.25 | 0 | `Label::title` |
| `Subtitle` | 18 | Heading | 1.25 | 0 | 0 | dialog titles, shortcut overlay title |
| `Heading` | 16 | Heading | 1.25 | 0 | 1 | `Label::heading`, `section()` |
| `Subheading` | 14 | Label | 1.4 | 0 | 1 | `Label::subheading` |
| `Body` | 14 | Body | 1.4 | 0 | 1 | `Label::body`, bare `label()`, toast, dialog body, table cells, rich label, tree rows |
| `Control` | 14 | Body | 1.2 | 0 | 1 | button, text input, number input, select, checkbox, toggle, radio, tabs, menu items |
| `Callout` | 13 | Body | 1.3 | 0 | 1 | toolbar, breadcrumb, table header, chip, menu-bar title |
| `Caption` | 12 | Body | 1.35 | 0 | 1 | `Label::caption`, tooltip, status bar, shortcut label, field error, color picker |
| `Footnote` | 11 | Label | 1.3 | +0.3 | 0 | badge, menu section header |

### Density

`Density.text` is a `TextDensity` (`Compact` / `Standard` / `Comfortable`).
Resolution is `size + density_step × (−1 | 0 | +1)`; line height follows
because it is a ratio. Compact takes body and control 14 → 13 while display,
title, subtitle, and footnote hold. Spacing (`Density.scale`) and text density
are independent axes.

### Per-theme ramps

| Theme | Ramp |
|-------|------|
| Aqua | Lucida Grande 13pt: display 26, subtitle 17, heading 15, subheading/body/control 13, callout 12, caption 11, footnote 10 |
| Vista | Segoe UI 9pt: display 24, title 20, subtitle 16, heading 14, subheading/body/control 12, callout/caption 11, footnote 10 |
| Solstice | Neutral sizes one step down in the reading band (subheading/body/control 13, callout 12, footnote 10); display tracked −1.0, title −0.5 |
| Ember | Neutral sizes; body and subheading leading 1.45; display tracked −0.75; weights 500 / 700 / 500 |

A theme overrides one tier without restating the others:

```rust
fn type_scale(&self) -> TypeScale {
    TypeScale {
        ramp: TypeRamp::neutral().with_size(TextTier::Control, 12.0),
        ..TypeScale::default()
    }
}
```

## InteractionStates and ThumbVisuals

The `InteractionStates<T>` generic wraps idle/hover/pressed/disabled/focused states with a `resolve()` fallback chain. Used by `SliderTheme` for per-state thumb visuals.

```rust
pub struct InteractionStates<T> {
    pub idle: T,
    pub hover: Option<T>,
    pub pressed: Option<T>,
    pub disabled: Option<T>,
    pub focused: Option<T>,
}
```

Resolution priority: disabled > pressed > hover > focused > idle.

`ThumbVisuals` defines the slider thumb appearance:

```rust
pub struct ThumbVisuals {
    pub size: f32,
    pub color: Color,
    pub border_width: f32,
    pub border_color: Color,
    pub shadow_softness: f32,
    pub shadow_color: Color,
    pub shadow_offset: [f32; 2],
    pub material: ThumbMaterial,
}

pub enum ThumbMaterial {
    Solid,
    Glass { blur_radius: f32, tint: Color },
}
```

---

## Concrete Themes

### DefaultTheme

Customizable baseline. Every widget `*Theme` struct, core token struct (`ThemeColors`, `ThemeTiming`, `ShadowPreset`, `ShadowScale`, `IconButtonMetrics`, `ThumbVisuals`, `SurfaceLabel`, `SyntaxPalette`, `ButtonSurface`, `SurfaceHighlight`, `Gloss`, `InteractionStates`, `ControlSizeMetrics`), and config struct (`DefaultTheme`, `ThemeConfig`, `ThemeSeed`) is `#[non_exhaustive]` with `pub` fields for direct reading and ergonomic `::build(|t| ...)` / `.with(|t| ...)` helpers for external construction and customization (in place of struct-update syntax `..Default::default()`, which `#[non_exhaustive]` reserves for forward-compatible field additions).

```rust
use lumina::Color;
use lumina_ui::theme::{ButtonTheme, DefaultTheme, SplitViewTheme, ThemeColors};

let theme = DefaultTheme::build(|t| {
    t.colors = ThemeColors::build(|c| {
        c.primary = Color::hex(0x7C3AED); // Custom purple
    });
    t.button = ButtonTheme::build(|b| {
        b.corner_radius = 12.0;
    });
    t.split_view = SplitViewTheme::build(|sv| {
        sv.divider_width = 1.0;
        sv.divider_hit_width = 12.0;
        sv.divider_inset = 16.0;
    });
});

// Or customize an existing theme value in place:
let compact = theme.clone().with(|t| {
    t.button = t.button.clone().with(|b| b.corner_radius = 6.0);
});
```

Structs without `Default` (`ButtonSurface`, `SurfaceHighlight`, `Gloss`, `InteractionStates`, `ControlSizeMetrics`) provide constructors (`::new(...)` / `::uniform(...)` / `::default_for(...)`) paired with `.with(|s| ...)`.

`DefaultTheme::dark()` overrides only `ThemeColors` and `icon_button.hover_opacity` — all widget themes auto-derive correct dark-mode values from the dark palette.

### FrostedTheme (Light, Frosted Glass)

- Accent: `#007AFF` (vivid blue)
- Glass: `glass_blur: 12.0` on panels
- `with_accent(color)` propagates to all accent-derived values

### ObsidianTheme (Dark, Frosted Glass)

- Accent: `#0A84FF` (elevated dark-mode blue)
- Glass: `glass_blur: 12.0` on panels
- `with_accent(color)` propagates to all accent-derived values

### VistaTheme (Windows Aero)

- Accent: `#3C7FB1` — the "hot" rim, focus halo, and selection
- Every glossy control is one four-stop face split hard at `0.5`; pointer
  states recolor it rather than lightening it
- Appearances: `new()` (Aero Blue) and `graphite()`. Vista predates dark modes
  and its color schemes retinted the glass, not the window body — neither is a
  dark theme, mirroring `AquaTheme::graphite`
- `glass_material()` returns the Aero pane for **window chrome** (a titlebar, a
  frame). It is deliberately not on `PanelTheme`: Vista glazed the frame, and
  the cards and group boxes inside stayed opaque. A content panel given it has
  only the window's light background to blur, spending a backdrop pass to
  arrive at the color it started from

### BreezeTheme (KDE Plasma)

- Accent: `#3DAEE9` — selection, focus ring, and the hover paint; unchanged in
  both color modes
- Flat: solid faces, one-pixel borders, four-pixel radii. No gloss or gradient
  slots are set anywhere — Breeze's pointer states are *different solid
  colors* (the scheme's "alternate background" row), not lightened copies of
  the rest face
- Buttons: Breeze's default button is the **accent-rimmed face** — the button
  face tinted with a light share of the accent, a darkened-accent rim, the
  active-foreground label — not a solid fill. Regular buttons keep the plain
  face under a neutral rim; danger keeps the plain face under the error rim.
  This is the idiom the per-variant border fields on `ButtonTheme` exist for
- Appearances: `new()` (Breeze Light) and `dark()` (Breeze Dark). Unlike
  Aqua and Vista, Breeze is natively a light/dark pair — the two slots are
  the same design language in both modes, which is the OS-replication theme
  that pairs directly into `ThemeContext::new(light, dark)`
- Every palette value is sourced from the scheme files KDE ships
  (`color-schemes/BreezeLight.colors` / `BreezeDark.colors`); the values Breeze
  keeps in its compiled style instead (borders `#bcbebf`/`#535659`, grooves,
  scrollbars) are the style's constants
- KDE-specific behavior: confirm button leading in dialog rows, full-width row
  separators, clamped scrolling (no rubber band), solid accent focus rings that
  persist after click, 13px control text (10pt)
- No `with_accent()` — KDE rebrands its accent through the color scheme, and
  the scheme's hover/pressed rows are what this theme pins, not derivations

### AdwaitaTheme (GNOME / libadwaita)

- Accent: `#3584E4` (`--accent-blue`, white ink) — shared across suggested
  actions, active switches, checked boxes, solid-disc radio buttons, slider
  fills, and progress bars
- Flat & tonal: borderless controls (`6px` radius) whose standard secondary
  faces use translucent cool-neutral fills (`#E6E6E9` light / `#3E3E44` dark)
  stepping darker/lighter on hover and press; solid `#3584E4` suggested-action
  primary buttons and solid `#E01B24` / `#C01C28` destructive danger buttons;
  `12px` card/menu/popover surfaces and `15px` dialog shells
- Appearances: `new()` (Adwaita Light, `#FAFAFB` window / `#FFFFFF` cards) and
  `dark()` (Adwaita Dark, `#222226` window / `#303035` cards / `#38383D`
  elevated dialogs & popovers), sourced from libadwaita 1.7+ cool-neutral
  tokens
- Controls: `TextFieldVariant::Filled` borderless tonal entries (`34px` tall),
  borderless `46×26` pill switches with white circular knobs, solid-disc radio
  buttons (`RadioTheme::checked_background`), `20px` white circular slider
  thumbs over `4px` pill tracks, and dark floating tooltips/toasts in both
  modes
- GNOME-specific behavior: confirm button trailing (`Cancel  Save`), inset row
  separators (`12px`), overshoot glow scrolling (`ScrollOverscroll::Glow`),
  keyboard-only 2px blue focus rings, 15px body / 14px control text, and
  critically damped 200ms transitions

### `with_accent()` Propagation

Both named themes support `with_accent(accent: Color)` which updates:

| Target | Value |
|--------|-------|
| `colors.primary` | accent |
| `colors.focus_ring` | accent @ alpha |
| `colors.selection` | accent @ alpha |
| `button.primary_background` | accent |
| `button.primary_hover` | darkened 15% (light) / lightened 20% (dark) |
| `button.primary_pressed` | darkened 30% (light) / darkened 20% (dark) |
| `button.secondary_text` | accent |
| `checkbox.checked_background` | accent |
| `slider.track_fill` | accent |
| `text_input.focus_border_color` | accent |
| `text_input.cursor_color` | accent |
| `list.selected_background` | accent |
| `tabs.indicator_color` | accent |
| `tabs.active_text` | accent |
| `menu.hover_background` | accent |
| `menu.selected_background` | accent |

---

## ThemeContext

The themes an app shows, and which one is in effect. A context holds a light
and a dark theme and, optionally, the pair shown under increased contrast.
The theme in effect follows the user's display preferences, which the app
runner takes from the renderer every frame (`lumina_ui::preferences()`): the
colour scheme picks light or dark, and `ContrastPreference::More` picks the
high-contrast pair of a context that has one. Nothing switches a context by
hand.

```rust
// The default, installed by the runner when the app sets none:
// Frosted / Obsidian, and HighContrastTheme in the same scheme under
// increased contrast.
let ctx = ThemeContext::system();

// An app's own pair. Without `with_high_contrast` it keeps its own design
// when the user asks for more contrast.
let ctx = ThemeContext::new(SolsticeTheme::new(), EmberTheme::new())
    .with_high_contrast(HighContrastTheme::new(), HighContrastTheme::dark());
ThemeContext::set_current(ctx);

// One theme, whatever the scheme: pass it twice.
let ctx = ThemeContext::new(AquaTheme::new(), AquaTheme::new());

// Read the theme in effect
let theme = ctx.get();
let colors = theme.colors();
```

| Constructor / Builder | Shows |
|---|---|
| `system()` | Frosted or Obsidian by scheme; high contrast, light or dark, under increased contrast; follows system `text_scale` and `accent_color` (except on high contrast) |
| `new(light, dark)` / `from_boxed` | `light` or `dark` by scheme; follows system `text_scale`; keeps designed accent unless `.follow_system_accent(true)` |
| `.with_high_contrast(light, dark)` | adds the pair shown under increased contrast |
| `.follow_system_text_scale(bool)` | scales `Theme::type_scale()` by `SystemPreferences::text_scale` (default `true`) |
| `.follow_system_accent(bool)` | re-tints non-high-contrast themes with `SystemPreferences::accent_color` via `apply_accent_to` (`true` on `system()`, `false` on named contexts) |
| `high_contrast()` | high contrast always, light or dark by scheme |
| `from_color_scheme(scheme)` | the system context held at `scheme`: a scene that must look one way (a test, a screenshot) |

`ctx.set(theme)` shows one theme whatever the preferences say (a theme picked
by name); the pair stays for `with_light_theme` / `with_dark_theme`, which
resolve to the high-contrast pair too while the user asks for more contrast.

**Choosing for the user.** An appearance menu or an accessibility screen sets
the preference, not the theme, and an axis it leaves alone keeps following
the system. A dark-mode switch is one call:

```rust
lumina_ui::app("Notes")
    .shortcut(
        Shortcut::new(Modifier::Primary, Key::D),
        "Toggle Dark Mode",
        lumina_ui::toggle_color_scheme,
    )
```

`toggle_color_scheme` shows the other scheme. The app follows the system
until its user switches, and a switch back onto what the system prefers drops
the override, so the app follows the system again from there. Read
`lumina_ui::preferences().color_scheme` for the scheme in effect (the label
of the switch, an image per scheme).

Any axis, or a three-way System / Light / Dark picker, goes through the
overrides themselves (or `AppContext::{set_text_scale_override, set_accent_color_override}`):

```rust
lumina_ui::set_preference_overrides(
    lumina_ui::preference_overrides()
        .with_color_scheme(ColorScheme::Dark)
        .with_motion(MotionPreference::Reduce)
        .with_text_scale(1.25),
);
```

`lumina_ui::system_preferences()` is the system's own reading under any
override: what "System" currently means in such a picker.

The runner hands the overrides to the renderer, so the theme, glass fallbacks
and motion all act on one answer. Under reduced motion screen transitions and
presentations appear at once.

---

## Color Tables

### Default Light

| Token | Value |
|-------|-------|
| primary | `#0066FF` |
| secondary | `#6B7280` |
| background | `#FFFFFF` |
| surface | `#F9FAFB` |
| surface_elevated | `#FFFFFF` |
| text | `#111827` |
| text_secondary | `#6B7280` |
| text_tertiary | `#9CA3AF` |
| disabled | `#D1D5DB` |
| error | `#FF3B30` |
| success | `#34C759` |
| warning | `#FF9500` |
| border | `#E5E7EB` |
| divider | `#F3F4F6` |
| focus_ring | `#0066FF` @ 50% |
| selection | `#0066FF` @ 25% |
| hover_overlay | black @ 4% |
| press_overlay | black @ 8% |
| row_stripe | black @ 2% |

### Default Dark

| Token | Value |
|-------|-------|
| primary | `#2979FF` |
| background | `#111827` |
| surface | `#1F2937` |
| surface_elevated | `#374151` |
| text | `#F9FAFB` |
| text_secondary | `#9CA3AF` |
| text_tertiary | `#6B7280` |
| error | `#FF453A` |
| success | `#30D158` |
| warning | `#FF9F0A` |
| hover_overlay | white @ 4% |
| press_overlay | white @ 8% |

### Frosted

| Token | Value |
|-------|-------|
| primary | `#007AFF` |
| background | `#E4E4E7` |
| surface | `#F2F2F7` |
| surface_elevated | `#FFFFFF` |
| text | `#1D1D1F` |
| text_secondary | `#6E6E73` |
| text_tertiary | `#8E8E93` |
| error | `#FF3B30` |
| success | `#34C759` |
| warning | `#FF9500` |
| focus_ring | `#007AFF` @ 40% |
| selection | `#007AFF` @ 25% |
| row_stripe | black @ 2% |

### Obsidian

| Token | Value |
|-------|-------|
| primary | `#0A84FF` |
| background | `#121214` |
| surface | `#1C1C1E` |
| surface_elevated | `#2C2C2E` |
| text | `#FFFFFF` |
| text_secondary | `#98989D` |
| text_tertiary | `#636366` |
| error | `#FF453A` |
| success | `#30D158` |
| warning | `#FF9F0A` |
| focus_ring | `#0A84FF` @ 50% |
| selection | `#0A84FF` @ 30% |
| row_stripe | white @ 2% |

---

## Utility: tonal_surface()

Material 3-style tonal elevation. Blends a tint color onto a surface at logarithmic alpha.

```rust
pub fn tonal_surface(surface: Color, tint: Color, elevation_dp: f32) -> Color;
// 0dp → 0%, 1dp → 5.1%, 6dp → 10.8%, 12dp → 13.5%, 24dp → 16.5%
```

---

*Matches code as of March 2026.*
