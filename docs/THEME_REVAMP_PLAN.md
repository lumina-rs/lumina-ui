# Theme Revamp Plan

A complete overhaul of the three default lumina-ui themes to make them feel like one design system with three distinct moods rather than three unrelated themes bolted onto the same trait.

---

## Problem Statement

The current themes — DefaultTheme, FrostedTheme, and ObsidianTheme — have accumulated independently and diverge in ways that undermine cohesion:

- **Mixed accent blues**: Frosted uses `#0066FF` for interactive elements but `#007AFF` for focus rings and selections. Obsidian uses `#2979FF` for buttons but `#0A84FF` for focus/selection. Each theme contains two different blues.
- **Unrelated color families**: DefaultTheme uses Tailwind's cool blue-gray palette (`#111827`, `#6B7280`), while the named themes use Apple HIG neutrals (`#1D1D1F`, `#6E6E73`). Semantic colors differ entirely — Default success is `#059669` (teal-green), Frosted success is `#34C759` (leaf-green).
- **Divergent widget metrics**: Default uses `corner_radius: 6.0` on buttons, `item_height: 32.0` on menus, `heading_size: 24.0` on labels. Frosted/Obsidian use 8.0, 28.0, and 28.0 respectively. Switching themes reshapes the entire UI geometry, not just its color.
- **Flat surface hierarchy**: `ThemeColors` exposes only `background` and `surface`, but both named themes define three tiers (BACKGROUND, SURFACE, SURFACE_ELEVATED) and map `surface` to the highest tier, leaving the middle tier orphaned from the trait API.
- **Half-baked dark variant**: `DefaultTheme::dark()` overrides colors but leaves all widget sub-themes at their light-mode defaults.
- **Ad-hoc toast backgrounds**: Frosted/Obsidian hardcode toast variant backgrounds as bespoke RGB values instead of deriving them from semantic colors. Customizing via `with_accent()` leaves toasts stale.
- **"Frosted" isn't frosted**: The theme named for glassmorphism sets `glass_blur: 0.0` on every panel. The only glass effect is the slider thumb on press.

### Goal

After this revamp, a consumer should be able to switch between any of the three themes and see a different *mood* — not a different *skeleton*. Widget proportions, spacing rhythm, and interactive patterns remain stable. Colors and material effects change.

---

## §1 Shared Skeleton — Unified Widget Metrics

### 1.1 Rationale

Today, DefaultTheme's widget metrics diverge from Frosted/Obsidian, so theme-switching changes the layout geometry. We fix this by defining one canonical set of widget metrics that all three themes share. Color is what makes a theme a theme; shape is structural and should be stable.

### 1.2 Canonical Metrics

These values become the new `Default` for every widget theme struct. All three concrete themes inherit them unless they have a strong reason to override (documented per-theme).

#### Spacing

```
xs: 2.0    sm: 4.0    md: 8.0    lg: 16.0    xl: 24.0    xxl: 32.0
```

No change from today's code. The THEME_SPECIFICATION document envisions a different scale (xs=4, sm=8, md=12, …) — we do **not** adopt that here. The spec will be updated to match the code, not the reverse, because the current scale is already wired into every widget.

#### Radii

```
none: 0.0    sm: 4.0    md: 6.0    lg: 8.0    xl: 12.0    full: 9999.0
```

Change: the current `Default for ThemeRadii` uses `sm: 2.0, md: 4.0, lg: 8.0, xl: 12.0`. The new defaults shift to `sm: 4.0, md: 6.0` to match what Frosted/Obsidian already use and align with the intent (sm for checkboxes/small tags, md for inputs/buttons, lg for cards).

#### Button

| Field | Value | Notes |
|-------|-------|-------|
| `height` | 36.0 | Unchanged |
| `padding_horizontal` | 16.0 | Unchanged |
| `padding_vertical` | 8.0 | Unchanged |
| `corner_radius` | 8.0 | Was 6.0 in Default. Matches Frosted/Obsidian. |
| `border_width` | 1.0 | Unchanged |
| `font_size` | 14.0 | Unchanged |
| `gradient_strength` | 0.0 | Unchanged |

#### Text Input

| Field | Value | Notes |
|-------|-------|-------|
| `height` | 36.0 | Unchanged |
| `padding_horizontal` | 12.0 | Unchanged |
| `corner_radius` | 8.0 | Was 6.0 in Default. Matches Frosted/Obsidian. |
| `border_width` | 1.0 | Unchanged |
| `cursor_width` | 2.0 | Unchanged |
| `cursor_blink_ms` | 530 | Unchanged |
| `font_size` | 14.0 | Unchanged |

#### Label

| Field | Value | Notes |
|-------|-------|-------|
| `font_size` | 14.0 | Unchanged |
| `heading_size` | 28.0 | Was 24.0 in Default. Matches Frosted/Obsidian. |
| `subheading_size` | 20.0 | Was 18.0 in Default. Matches Frosted/Obsidian. |
| `small_size` | 12.0 | Unchanged |
| `line_height` | 1.4 | Was 1.5 in Default. Matches Frosted/Obsidian. Tighter line height reads as more refined. |

#### Panel

| Field | Value | Notes |
|-------|-------|-------|
| `padding` | 16.0 | Unchanged |
| `gap` | 8.0 | Unchanged |
| `corner_radius` | 12.0 | Was 8.0 in Default. Matches Frosted/Obsidian. |
| `border_width` | 1.0 | Unchanged |
| `shadow` | 8.0 | Was 0.0 in Default. Panels should have presence by default. |
| `shadow_color` | `rgba(0, 0, 0, 0.1)` | Was None. Soft shadow as default. |
| `glass_blur` | 0.0 | Unchanged — glass is opt-in per theme. |

#### Menu

| Field | Value | Notes |
|-------|-------|-------|
| `corner_radius` | 8.0 | Was 6.0. Matches Frosted/Obsidian. |
| `border_width` | 0.5 | Was 1.0. Thinner border reads as more refined for floating elements. |
| `padding` | 4.0 | Unchanged |
| `min_width` | 180.0 | Was 160.0. Slightly wider default for comfortable reading. |
| `shadow` | 12.0 | Was 8.0. Floating menus need more depth than inline panels. |
| `shadow_color` | `rgba(0, 0, 0, 0.2)` | Unchanged |
| `item_height` | 28.0 | Was 32.0. Denser, matching Frosted/Obsidian. |
| `item_padding` | 12.0 | Unchanged |
| `item_radius` | 4.0 | Unchanged |
| `highlight_inset` | 4.0 | Unchanged |

#### Menu Bar

| Field | Value | Notes |
|-------|-------|-------|
| `height` | 24.0 | Was 28.0. Compact, matching Frosted/Obsidian. |
| `border_width` | 0.5 | Was 1.0. Thinner. |
| `title_font_size` | 13.0 | Unchanged |

#### Select

| Field | Value | Notes |
|-------|-------|-------|
| `menu_corner_radius` | 8.0 | Was 6.0. Consistent with Menu. |
| `menu_border_width` | 0.5 | Was 1.0. Consistent with Menu. |
| `menu_min_width` | 180.0 | Was 160.0. Consistent with Menu. |
| `menu_shadow` | 12.0 | Was 8.0. Consistent with Menu. |
| `menu_shadow_color` | `rgba(0, 0, 0, 0.2)` | Consistent with Menu. |

#### List

| Field | Value | Notes |
|-------|-------|-------|
| `item_height` | 44.0 | Was 40.0. Comfortable touch/click targets, matching Frosted/Obsidian. |
| `item_padding` | 16.0 | Was 12.0. More breathing room, matching Frosted/Obsidian. |
| `item_radius` | 0.0 | Was 4.0. Full-width highlight is the standard for list items. |
| `highlight_inset` | 0.0 | Unchanged |

#### Toast

| Field | Value | Notes |
|-------|-------|-------|
| `corner_radius` | 12.0 | Was 8.0. Toasts are floating, larger radius softens them. |
| `shadow` | 12.0 | Was 8.0. More presence for floating notifications. |

#### Icon Button

No changes. `visual_size: 24.0`, `corner_radius: 12.0`, `glyph_size: 11.0`, `hover_opacity: 0.08`.

### 1.3 Implementation

1. Update every `impl Default for *Theme` in `mod.rs` to use the canonical values above.
2. Remove explicit metric overrides from FrostedTheme and ObsidianTheme where they now match the defaults. Each named theme should only specify **color** overrides in their widget configs, not repeat structural metrics.
3. Update `DefaultTheme::dark()` — it already inherits defaults, so this is free.

### 1.4 Breaking Changes

Consumers using `DefaultTheme::default()` will see:
- Slightly larger corner radii (6→8 on buttons/inputs, 8→12 on panels)
- Panels gain a subtle shadow
- Menus become denser (32→28 item height)
- Lists become taller (40→44 item height)

These are visual improvements, not API changes. No fields are added or removed.

---

## §2 ThemeColors — Richer Surface Hierarchy

### 2.1 Problem

`ThemeColors` has two surface levels (`background`, `surface`) but real UIs need three: page, card, and popover. Both named themes define three internally but map `surface` to the highest level, orphaning the middle tier from the trait API.

### 2.2 New Fields

Add three fields to `ThemeColors`:

```rust
pub struct ThemeColors {
    // ... existing fields ...

    /// Text color for tertiary content (placeholders, timestamps, hints).
    /// Should meet WCAG 3:1 minimum on `background`.
    pub text_tertiary: Color,

    /// Surface background one step above `surface` — popovers, dropdowns,
    /// elevated dialogs. Provides the third tier of the page → card → popover
    /// layering.
    pub surface_elevated: Color,

    /// Divider/separator color — thinner, lower-contrast than `border`.
    /// Used for horizontal rules, list separators, and internal panel divisions.
    pub divider: Color,

    /// Selection background for text or items (typically accent at low alpha).
    pub selection: Color,
}
```

### 2.3 Surface Mapping

| Tier | Purpose | Frosted | Obsidian | Default |
|------|---------|---------|----------|---------|
| `background` | Page / app chrome | `#E4E4E7` | `#121214` | `#FFFFFF` |
| `surface` | Cards, panels, sidebars | `#F2F2F7` | `#1C1C1E` | `#F9FAFB` |
| `surface_elevated` | Popovers, dropdowns, modals | `#FFFFFF` | `#2C2C2E` | `#FFFFFF` |

Note: Frosted currently maps `ThemeColors.surface` to `SURFACE_ELEVATED` (white). This changes — `surface` will now mean the middle tier. Menu/select backgrounds that currently use `palette::SURFACE` will reference `ThemeColors.surface` instead of hardcoding the palette constant, which is the correct behavior.

### 2.4 Text Tertiary

Currently only Frosted/Obsidian palettes define a tertiary text color, and widgets that need placeholder text reach into palette modules. Adding `text_tertiary` to `ThemeColors` makes this accessible through the trait.

| Theme | Value | Contrast on surface |
|-------|-------|-----|
| Default | `#9CA3AF` | 4.1:1 on white |
| Frosted | `#8E8E93` | 3.3:1 on `#F2F2F7` |
| Obsidian | `#636366` | 3.6:1 on `#1C1C1E` |

### 2.5 Divider

Currently: Frosted has `DIVIDER = rgba(0,0,0, 0.12)`, Obsidian has `DIVIDER = #38383A`, Default has no divider concept (uses `border` for everything). Adding `divider` lets widgets distinguish heavy borders (input outlines) from light separators (list dividers, section breaks).

### 2.6 Selection

Currently: Frosted/Obsidian define `SELECTION` in their palettes but it isn't in `ThemeColors`. Text input widgets need a selection color and have to fall back to `Option<Color>` fields. Moving it to `ThemeColors` ensures every theme provides one.

### 2.7 Implementation

1. Add four fields to `ThemeColors`: `text_tertiary`, `surface_elevated`, `divider`, `selection`.
2. Update `Default for ThemeColors` with sensible light-mode values.
3. Update `DefaultTheme::dark()` with dark-mode values.
4. Update Frosted and Obsidian `ThemeColors` construction to use the new mapping (§2.3).
5. Update widgets that reach into palette modules for surface/divider/selection to use `ThemeColors` instead.
6. Update the `with_accent()` methods to derive `selection` from the new accent (e.g., `accent.with_alpha(0.25)`).

### 2.8 Breaking Changes

Adding fields to `ThemeColors` is breaking for anyone constructing it directly with struct literal syntax. Since `ThemeColors` already `#[derive(Default)]`-compatible, consumers using `..Default::default()` are unaffected. For the minority constructing manually, the compiler will guide them to add the new fields.

---

## §3 One Blue Per Theme — Accent Consistency

### 3.1 Problem

Frosted defines `ACCENT = #0066FF` but derives `FOCUS_RING` and `SELECTION` from `#007AFF`. A user sees one blue on the primary button and a different blue on the focus ring next to it. Same issue in Obsidian with `#2979FF` vs `#0A84FF`.

### 3.2 Resolution

Each theme picks **one** accent blue. Every accent-derived value — focus ring, selection, cursor, border-focused, tab indicator — is an alpha variant of that single hue.

| Theme | Accent | Rationale |
|-------|--------|-----------|
| Default | `#0066FF` | Clean, slightly deeper blue. Distinctive from Apple's system blue. |
| Frosted | `#007AFF` | Apple's system blue. The Frosted theme's Apple-inspired identity should use the canonical value. Warmer, more optically balanced than `#0066FF`. |
| Obsidian | `#0A84FF` | Apple's dark-mode system blue. Already elevated for dark backgrounds. |

### 3.3 Derivation Rules

From the single accent, derive:

```
accent_hover:    accent darkened 15% (light themes), lightened 20% (dark themes)
accent_pressed:  accent darkened 30% (light themes), darkened 20% (dark themes)
focus_ring:      accent @ 50% alpha (light), 70% alpha (dark)
selection:       accent @ 25% alpha (light), 30% alpha (dark)
border_focused:  accent (solid)
cursor:          accent (solid)
tab_indicator:   accent (solid)
```

### 3.4 Implementation

1. Update `frosted::palette`:
   - Change `ACCENT` from `(0.0, 0.4, 1.0)` to `(0.0, 0.478, 1.0)` — i.e., `#007AFF`.
   - Derive `ACCENT_HOVER` and `ACCENT_PRESSED` from the new base.
   - Derive `FOCUS_RING` and `SELECTION` as alpha variants of the same hue (which they already are, but now consistently).
2. Update `obsidian::palette`:
   - Change `ACCENT` from `(0.161, 0.475, 1.0)` to `(0.039, 0.518, 1.0)` — i.e., `#0A84FF`.
   - Derive hover/pressed from the new base.
3. Update the doc comments in both files — the table at the top of `frosted.rs` says `#007AFF` but the code says `#0066FF`. After this change they'll agree.
4. Verify `with_accent()` methods propagate to all accent-derived values (focus ring, selection, cursor, tabs indicator, checkbox checked bg, list selected bg).

### 3.5 `with_accent()` Completeness

Current `with_accent()` updates: `colors.primary`, `colors.focus_ring`, `button.primary_background`, `button.secondary_text`, `checkbox.checked_background`, `slider.track_fill`, `text_input.focus_border_color`, `text_input.cursor_color`, `list.selected_background`.

Missing from current `with_accent()`:
- `tabs.indicator_color` and `tabs.active_text`
- `menu.hover_background` and `menu.selected_background`
- `colors.selection` (new field from §2)
- Button hover/pressed states (should be derived from new accent)

Add these to both `FrostedTheme::with_accent()` and `ObsidianTheme::with_accent()`.

---

## §4 Unified Semantic Colors

### 4.1 Problem

Default uses Tailwind hues (success `#059669`, warning `#D97706`). Frosted uses Apple light hues (`#34C759`, `#FF9500`). They're recognizably different hues, not just different lightness. A consumer using `theme.colors().success` sees teal-green on Default and leaf-green on Frosted.

### 4.2 Resolution — One Hue Family Per Intent

All three themes will share hue angles for each semantic color, varying only lightness and saturation for dark adaptation.

| Intent | Hue | Light (Frosted + Default) | Dark (Obsidian + Default::dark) | Rationale |
|--------|-----|------|------|-----------|
| **Success** | ~140° green | `#34C759` | `#30D158` | Apple's proven accessible green. Drop Tailwind's teal. |
| **Warning** | ~30° orange | `#FF9500` | `#FF9F0A` | Apple's orange. Close to Tailwind's amber. |
| **Error** | ~0° red | `#FF3B30` | `#FF453A` | Apple's red. Slightly warmer than the current `#E81B1B`. |
| **Info** | ~195° cyan | `#5AC8FA` | `#64D2FF` | Apple's teal-blue. |

### 4.3 Implementation

1. Update `Default for ThemeColors`:
   - `success`: `#34C759` (was `#059669`)
   - `warning`: `#FF9500` (was `#D97706`)
   - `error`: `#FF3B30` (was `#E81B1B`)
2. Add `info` field to `ThemeColors` if not present, or use the existing success/warning/error pattern.
3. Update `DefaultTheme::dark()`:
   - `success`: `#30D158` (was `#10B981`)
   - `warning`: `#FF9F0A` (was `#F59E0B`)
   - `error`: `#FF453A` (was `#FF2626`)
4. Frosted palette stays as-is for success/warning (already `#34C759` / `#FF9500`). Update `ERROR` from `#E81B1B` to `#FF3B30` to match.
5. Obsidian palette stays as-is for all semantics — already correct.

### 4.4 Breaking Changes

Consumers who've built designs around the specific Tailwind green/amber hues in DefaultTheme will see different semantic colors. This is intentional — the old values were arbitrary and didn't coordinate with the named themes.

---

## §5 Derived Toast Backgrounds

### 5.1 Problem

Toast backgrounds are hardcoded RGB values (e.g., `Color::from_linear_rgb(0.922, 0.949, 1.0)` for info in Frosted). They don't trace back to semantic colors, so `with_accent()` or a custom theme leaves toasts showing stale hues.

### 5.2 Resolution

Toast variant backgrounds should be computed from semantic colors by blending the semantic hue at low opacity onto the surface color. The exact approach:

**Light themes:**
```
info_background:    info @ 8% alpha over surface_elevated
success_background: success @ 8% alpha over surface_elevated
warning_background: warning @ 10% alpha over surface_elevated  (orange needs slightly more saturation to read)
error_background:   error @ 8% alpha over surface_elevated
```

**Dark themes:**
```
info_background:    info @ 12% alpha over surface_elevated
success_background: success @ 10% alpha over surface_elevated
warning_background: warning @ 12% alpha over surface_elevated
error_background:   error @ 10% alpha over surface_elevated
```

### 5.3 Implementation Options

**Option A — Compute at construction time.** In `FrostedTheme::new()` and `ObsidianTheme::new()`, compute the blended colors and store them. Pros: simple, zero runtime cost. Cons: `with_accent()` still doesn't update toast backgrounds unless we add a `recompute_toasts()` step.

**Option B — Store None, derive at render time.** Widget implementations resolve `None` toast backgrounds by blending `theme.colors().success` (etc.) over `theme.colors().surface_elevated`. Pros: always correct, `with_accent()` just works. Cons: tiny runtime cost per toast render.

**Recommendation: Option B.** Set all four toast variant backgrounds to `None` in the named themes and implement the derivation in the toast widget's render path. This makes custom themes work correctly out of the box. The `Default for ToastTheme` already has `None` for all four, so this is mostly about removing the hardcoded values from Frosted/Obsidian and implementing the fallback in the widget.

---

## §6 Frosted Gets Glass

### 6.1 Problem

FrostedTheme is named for glassmorphism but sets `glass_blur: 0.0` on every panel. The theme's defining visual effect is absent.

### 6.2 Resolution

Enable glass on specific surfaces in Frosted. The effect should be subtle and opt-in at the widget level — panels get glass, menus get glass, other widgets don't.

### 6.3 Values

| Surface | `glass_blur` | Tint | Notes |
|---------|-------------|------|-------|
| Panel | 12.0 | `rgba(1.0, 1.0, 1.0, 0.72)` | Subtle frosting. Panels still read as white but show depth. |
| Menu (future) | 16.0 | `rgba(1.0, 1.0, 1.0, 0.65)` | Slightly more translucent for floating elements. |
| Toast (future) | 12.0 | `rgba(1.0, 1.0, 1.0, 0.72)` | Same as panel. |

The exact tint values are from the THEME_SPECIFICATION's material system and tuned for legibility with text on top.

### 6.4 Obsidian Glass

Obsidian can also get subtle glass, but darker:

| Surface | `glass_blur` | Tint | Notes |
|---------|-------------|------|-------|
| Panel | 12.0 | `rgba(0.15, 0.15, 0.15, 0.85)` | Dark frosting. Darker tint keeps text legible. |
| Menu (future) | 16.0 | `rgba(0.2, 0.2, 0.2, 0.8)` | Slightly more translucent. |

### 6.5 DefaultTheme

DefaultTheme keeps `glass_blur: 0.0`. It's the clean, no-frills baseline. Consumers who want glass can use Frosted/Obsidian.

### 6.6 Renderer Dependency

Glass effects require backdrop blur support in the renderer. If the renderer doesn't support it, `glass_blur > 0.0` should fall back gracefully to the solid `background` color. The panel widget should already handle this — if not, add the fallback as part of this work.

### 6.7 Implementation

1. Set `glass_blur: 12.0` in FrostedTheme's panel construction.
2. Set `glass_blur: 12.0` in ObsidianTheme's panel construction.
3. Verify the panel widget gracefully falls back when backdrop blur is unavailable.
4. Leave menu glass_blur for a follow-up — menus need the glass_blur field added to MenuTheme first.

---

## §7 Complete DefaultTheme::dark()

### 7.1 Problem

`DefaultTheme::dark()` only overrides `ThemeColors`. All widget sub-themes stay at their light-mode defaults. Widgets that need dark-aware values (text input background, slider track background, checkbox unchecked border, scrollbar thumb) fall through to `None`, relying on auto-derivation that may or may not produce correct results.

### 7.2 Strategy

Audit every widget's `None`-fallback behavior. For each, determine whether the `None` path produces a dark-mode-correct result when `ThemeColors` is dark. Document the result and fix any that fail.

### 7.3 Audit

| Widget | Field | None Fallback | Dark-Correct? | Action |
|--------|-------|--------------|---------------|--------|
| Button | `primary_background` | `colors.primary` | Yes | None |
| Button | `primary_text` | `colors.background` | Depends — if `background` is dark, this gives dark text on dark button. | Fix: fall back to `Color::WHITE` when background luminance < 0.5, or add a dedicated `text_on_primary` field. |
| Button | `disabled_background` | `colors.disabled` | Yes (if `disabled` is set correctly in dark palette) | None |
| TextInput | `background` | `colors.surface` | Yes (new surface mapping is dark) | None |
| TextInput | `border_color` | `colors.border` | Yes | None |
| TextInput | `text_color` | `colors.text` | Yes | None |
| TextInput | `placeholder_color` | `colors.text_secondary` | Acceptable but not ideal — `text_tertiary` would be better. | Consider using `text_tertiary` as the fallback. |
| Checkbox | `unchecked_background` | `colors.surface` | Yes with new surface mapping | None |
| Checkbox | `unchecked_border` | `colors.border` | Yes | None |
| Slider | `track_background` | `colors.border` or similar | Needs verification | Verify |
| ScrollView | `thumb_color` | Unknown | Dark theme needs white-based thumb, not black-based. | Fix: derive from `colors.text` at low alpha. |
| List | `hover_background` | `colors.hover_overlay` | Yes (dark themes use white-based overlay) | None |
| Menu | `background` | `colors.surface` | Yes | None |
| Tabs | `indicator_color` | `colors.primary` | Yes | None |
| Toast | variant backgrounds | None → computed from semantics (§5) | Yes | None |

### 7.4 Implementation

1. Audit every widget's `None`-fallback code path (in the widget implementations, not the theme structs).
2. Fix fallbacks that produce wrong results for dark `ThemeColors`.
3. For `primary_text` fallback: use contrast-aware derivation — if `primary` luminance > 0.5, use dark text; otherwise use white. This is the only safe default.
4. For `thumb_color` fallback: derive as `colors.text.with_alpha(0.3)` (light text on dark = white at 30%).
5. For `placeholder_color` fallback: use `text_tertiary` (new from §2).
6. After fixes, `DefaultTheme::dark()` should need only a `ThemeColors` override — all widget themes auto-derive correctly. This is the desired end state.

---

## §8 Minor Cohesion Fixes

### 8.1 Slider Thumb Border Visibility

Frosted idle thumb has `border_color: rgba(0, 0, 0, 0.04)` — nearly invisible, effectively no border. Either remove it (`border_width: 0.0`) or make it visible (`alpha: 0.12`). Recommendation: `0.12` — a faint border defines the thumb edge on light backgrounds.

### 8.2 Menu Separator Token

Frosted menu uses `palette::BORDER` for separators, Obsidian uses `palette::DIVIDER`. These are semantically the same thing (a thin internal separator) but resolve to different values. Both should use `ThemeColors.divider` (new from §2).

### 8.3 Focus Ring Offset

Both themes use `offset: 0.0`, meaning the ring sits exactly on the element edge. The builder's DESIGN_SYSTEM specifies a 1px offset. For lumina-ui's general-purpose themes, a 1px offset gives the ring breathing room and prevents it from overlapping the element border. Change `FocusRingTheme::default()` `offset` from `0.0` to `1.0`.

### 8.4 Icon Button Hover Opacity

Obsidian uses `hover_opacity: 0.10` (slightly brighter on dark), Frosted uses `0.08`. This is correct — dark themes need stronger hover indicators. Default should derive this: `0.08` for light, `0.10` for dark. Since DefaultTheme doesn't know its own scheme, keep `0.08` as the light default and have `DefaultTheme::dark()` override it.

### 8.5 MenuBar Height

DefaultTheme's `MenuBarTheme` default should be 24.0 (matching the canonical metric). Already covered in §1 but calling it out: the current Default is 28.0, which is too tall for a compact system menu bar.

---

## §9 Documentation Updates

### 9.1 THEME_SPECIFICATION.md

After the revamp, the spec and code should agree. Update:
- ThemeColors struct definition to include the four new fields.
- Spacing scale to match the code (not the other way around).
- Radii scale to match the new canonical values.
- Widget theme examples to reflect the unified metrics.
- Frosted/Obsidian color tables to reflect the corrected accent blues.
- Remove the separate `ThemeTypography`, `ThemeShadows`, and `ThemeMaterials` structs from the spec if they aren't in the code, or mark them as "planned."
- Add a section on the derivation rules (§3.3, §5.2) that named themes follow.

### 9.2 Module Doc Comments

Update `mod.rs` module-level doc comments to explain:
- The three themes share structural metrics; they differ in color and material.
- DefaultTheme is the customizable baseline. Frosted/Obsidian have curated palettes.
- `with_accent()` propagates to all accent-derived values.
- Toast backgrounds auto-derive from semantic colors.

### 9.3 Palette Doc Comments

Fix the header comments in `frosted.rs` and `obsidian.rs` where hex values don't match the actual constants.

---

## §10 Implementation Order

The changes have dependencies. The recommended order minimizes intermediate breakage:

### Phase 1: ThemeColors expansion (§2)

Add the four new fields to ThemeColors. Update Default, Frosted, and Obsidian to populate them. Update widgets to use the new fields instead of reaching into palette modules.

**This is the structural foundation — §3–§8 all depend on it.**

### Phase 2: Unified metrics (§1)

Update the `Default` impls for all widget theme structs to the canonical metrics. Strip metric-only overrides from Frosted/Obsidian.

### Phase 3: Accent consistency (§3)

Fix the two-blues-per-theme issue. Update palette constants, derivation rules, and `with_accent()` completeness.

### Phase 4: Semantic color unification (§4)

Align DefaultTheme semantics with the Apple hues shared by Frosted/Obsidian.

### Phase 5: Toast derivation (§5)

Remove hardcoded toast backgrounds from named themes. Implement the semantic-color derivation in the toast widget.

### Phase 6: Glass enablement (§6)

Set glass_blur on panels in Frosted/Obsidian. Verify renderer fallback.

### Phase 7: Dark mode audit (§7)

Audit and fix None-fallback paths for dark themes. Verify DefaultTheme::dark() produces correct UI with no explicit widget overrides.

### Phase 8: Minor fixes (§8) + docs (§9)

Apply the small cohesion improvements and update all documentation.

---

## §11 Testing Strategy

### 11.1 Automated

- **Contrast tests**: For each theme, assert WCAG AA contrast (4.5:1) for `text` on `background`, `text` on `surface`, `text_secondary` on `surface`, `text_tertiary` on `surface` (3:1 minimum). Already partially in place for Obsidian — extend to Frosted and Default (both light and dark).
- **Accent derivation test**: For each theme, assert that `focus_ring`, `selection`, and `border_focused` derive from the same hue as `primary`. Compute hue angle and assert within ±2°.
- **Metric equality test**: Assert that `FrostedTheme::new().button().corner_radius == ObsidianTheme::new().button().corner_radius == DefaultTheme::new().button().corner_radius` for all metric fields. Any intentional per-theme override must be documented and tested explicitly.
- **Dark mode completeness test**: Construct `DefaultTheme::dark()`, iterate all widget theme fields. For any `Option<Color>` field that is `None`, resolve the fallback and assert the result has appropriate luminance for dark mode (light-on-dark).

### 11.2 Visual

- **Theme gallery**: Update the demo app in `lumina-builder/src/main.rs` (or create one in `lumina-ui/examples/`) that renders every widget in all three themes side by side. This is the ground truth for "does it look cohesive?"
- **Screenshot comparison**: If golden image testing is available (see `GOLDEN_IMAGE_TESTING.md`), capture before/after screenshots.

---

## Appendix A: Full Color Tables (Post-Revamp)

### Default Light

| Token | Value | Notes |
|-------|-------|-------|
| `primary` | `#0066FF` | Default's own accent — slightly deeper than Apple's blue |
| `secondary` | `#6B7280` | Cool gray, Tailwind-familiar |
| `background` | `#FFFFFF` | Pure white |
| `surface` | `#F9FAFB` | Very light gray — cards, panels |
| `surface_elevated` | `#FFFFFF` | Popovers, modals — same as background |
| `text` | `#111827` | Near-black |
| `text_secondary` | `#6B7280` | Medium gray |
| `text_tertiary` | `#9CA3AF` | Lighter gray — placeholders |
| `disabled` | `#D1D5DB` | Light gray |
| `error` | `#FF3B30` | Unified red |
| `success` | `#34C759` | Unified green |
| `warning` | `#FF9500` | Unified orange |
| `border` | `#E5E7EB` | Light border |
| `divider` | `#F3F4F6` | Very subtle separator |
| `focus_ring` | `#0066FF` @ 50% | Blue glow |
| `selection` | `#0066FF` @ 25% | Blue tint |
| `hover_overlay` | `black` @ 4% | |
| `press_overlay` | `black` @ 8% | |

### Default Dark

| Token | Value | Notes |
|-------|-------|-------|
| `primary` | `#2979FF` | Elevated blue |
| `secondary` | `#9CA3AF` | Light gray |
| `background` | `#111827` | Dark blue-gray |
| `surface` | `#1F2937` | Slightly lighter |
| `surface_elevated` | `#374151` | Elevated |
| `text` | `#F9FAFB` | Near-white |
| `text_secondary` | `#9CA3AF` | Medium gray |
| `text_tertiary` | `#6B7280` | Darker gray |
| `disabled` | `#4B5563` | Medium gray |
| `error` | `#FF453A` | Elevated red |
| `success` | `#30D158` | Elevated green |
| `warning` | `#FF9F0A` | Elevated orange |
| `border` | `#374151` | Dark border |
| `divider` | `#1F2937` | Subtle separator |
| `focus_ring` | `#2979FF` @ 50% | Blue glow |
| `selection` | `#2979FF` @ 30% | Blue tint |
| `hover_overlay` | `white` @ 4% | |
| `press_overlay` | `white` @ 8% | |

### Frosted (Light)

| Token | Value | Notes |
|-------|-------|-------|
| `primary` | `#007AFF` | Apple system blue (was `#0066FF`) |
| `secondary` | `#6E6E73` | Warm gray |
| `background` | `#E4E4E7` | Cool-warm gray page |
| `surface` | `#F2F2F7` | Light gray cards (**changed from `#FFFFFF`**) |
| `surface_elevated` | `#FFFFFF` | White popovers (new field) |
| `text` | `#1D1D1F` | Near-black |
| `text_secondary` | `#6E6E73` | 4.5:1 on surface |
| `text_tertiary` | `#8E8E93` | 3.3:1 — placeholders |
| `disabled` | `#E8E8E8` | |
| `error` | `#FF3B30` | Unified red (was `#E81B1B`) |
| `success` | `#34C759` | Apple green |
| `warning` | `#FF9500` | Apple orange |
| `border` | `rgba(0,0,0, 0.18)` | |
| `divider` | `rgba(0,0,0, 0.12)` | New field |
| `focus_ring` | `#007AFF` @ 50% | Consistent hue (was different blue) |
| `selection` | `#007AFF` @ 25% | New field, consistent hue |
| `hover_overlay` | `rgba(0,0,0, 0.04)` | |
| `press_overlay` | `rgba(0,0,0, 0.08)` | |

### Obsidian (Dark)

| Token | Value | Notes |
|-------|-------|-------|
| `primary` | `#0A84FF` | Apple dark system blue (was `#2979FF`) |
| `secondary` | `#98989D` | Warm gray |
| `background` | `#121214` | Soft dark |
| `surface` | `#1C1C1E` | Dark cards (was `#2C2C2E`) |
| `surface_elevated` | `#2C2C2E` | Elevated (new field) |
| `text` | `#FFFFFF` | White |
| `text_secondary` | `#98989D` | |
| `text_tertiary` | `#636366` | Placeholders |
| `disabled` | `#333335` | |
| `error` | `#FF453A` | Apple dark red (was `#FF2626`) |
| `success` | `#30D158` | Apple dark green |
| `warning` | `#FF9F0A` | Apple dark orange |
| `border` | `rgba(1,1,1, 0.15)` | |
| `divider` | `#38383A` | New field |
| `focus_ring` | `#0A84FF` @ 70% | Consistent hue |
| `selection` | `#0A84FF` @ 30% | New field, consistent hue |
| `hover_overlay` | `rgba(1,1,1, 0.05)` | |
| `press_overlay` | `rgba(1,1,1, 0.10)` | |
