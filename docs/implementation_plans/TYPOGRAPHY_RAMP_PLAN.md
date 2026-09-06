# Typography Ramp Plan

**Status:** Implemented on `typography-ramp` (moves to `docs/completed/` on merge)
**Closes:** `docs/analyses/GAP_ANALYSIS.md` Gap 2
**Branch:** `typography-ramp` (worktree `<workspace>/lumina-ui-typography`)

## Problem

A theme today decides text *weight* but not text *size*. `TypeScale` carries
three weights and one line-height multiplier; every size lives somewhere else:

| Where | What it hardcodes |
|-------|-------------------|
| `Label` presets (`layout/mod.rs`) | `title` 22, `heading` 16, `subheading` 14, `body` 14, `caption` 12; `build()` line-height = `font_size × 1.2` |
| 13 widget theme structs | `font_size` fields with literal defaults: 14 (Button, TextInput, Checkbox, Toggle, Radio, Label, Tabs, Toast), 13 (MenuBar title, Table header, Badge chip, Toolbar, Breadcrumb), 12 (StatusBar, Tooltip, Shortcut), 11 (Menu section, Badge), Dialog 18/14 |
| `Theme::font_size/heading_size/small_size` | 14 / 20 / 12, read by menu, shortcut overlay, text-input error message |
| Widget `build()` bodies | line-height multipliers 1.2, 1.3, 1.4, 1.5 chosen per widget; `table.rs` body size 14 |
| `LabelTheme` | `heading_size` 28, `subheading_size` 20, `small_size` 12, `line_height` 1.4 — read by nothing (`rich_label` reads `font_size` only) |

`Density` scales padding and gaps in 13 widgets and never touches text. Only
Ember and Solstice override `type_scale()`, and only for weight. Vista and Aqua
express their platform sizes (Segoe 9pt ≈ 12px, Lucida Grande 13px) by
overriding `ButtonTheme.font_size` and friends field by field — Vista does it
seven times.

The result: pick a theme and you get its colors, shapes, motion, and depth, but
its typography is whatever the widget author typed.

## Goal

A ramp on `TypeScale`: named tiers, each a unit of size + weight + line-height
+ letter-spacing, that every theme can shape, that `Label` and the widget
themes read from, and that responds to `Density` per tier rather than by
uniform scaling. Lumina's `View` already exposes `font_size`, `line_height`
(px), and `letter_spacing`; no engine work is needed.

## Prior art

| System | Tiers | Unit | Density / dynamic size |
|--------|-------|------|------------------------|
| SwiftUI text styles (macOS) | 11: largeTitle 26, title 22, title2 17, title3 15, headline 13 bold, body 13, callout 12, subheadline 11, footnote 10, caption 10, caption2 10 | size + weight + leading + tracking from per-size SF tables | Dynamic Type scales each style along its own curve (body moves more than caption2); control sizes large/regular/small/mini shrink *control* text 15/13/11/9 and leave document text alone |
| Material 3 | 15: display/headline/title/body/label × large/medium/small (57…11) | size + weight + line-height px + tracking | None. Density changes component height only |
| Fluent 2 | 12: caption2 10 … body1 14 … subtitle1 20 … title1 32, largeTitle 40, display 68 | size + line-height px + weight | Compact mode changes control padding; type stays |

Two lessons carry over: **tiers are role names, not size names** (nobody
writes `Text14`), and **density is a per-tier response, not a multiplier**:
Apple shrinks control text with the control and leaves headings alone.

## Design

### Tiers

Ten tiers. The neutral ramp reproduces today's sizes so the refactor lands
with no visual change; the second commit shapes it.

| Tier | Role | Neutral size | Weight | Line-height | Tracking | Density step | Consumers today |
|------|------|-------------:|--------|------------:|---------:|-------------:|-----------------|
| `display` | Hero numbers, splash, marketing | 28 | heading | 1.15 | −0.5 | 0 | new |
| `title` | Page title, one per screen | 22 | heading | 1.2 | −0.25 | 0 | `Label::title` |
| `subtitle` | Dialog and sheet titles, card lead | 18 | heading | 1.25 | 0 | 0 | `DialogTheme.title_font_size` |
| `heading` | Section heading | 16 | heading | 1.25 | 0 | 1 | `Label::heading`, `section()` |
| `subheading` | Emphasized body, row titles | 14 | label | 1.4 | 0 | 1 | `Label::subheading` |
| `body` | Reading text | 14 | body | 1.4 | 0 | 1 | `Label::body`, toast, dialog body, table cells, rich label |
| `control` | Text inside controls | 14 | body | 1.2 | 0 | 1 | button, text input, number input, select, checkbox, toggle, radio, tabs |
| `callout` | Chrome one step under body | 13 | body | 1.4 | 0 | 1 | toolbar, breadcrumb, table header, chip, menu-bar title |
| `caption` | Secondary description | 12 | body | 1.35 | 0 | 1 | `Label::caption`, tooltip, status bar, shortcut, error message, color picker |
| `footnote` | Smallest legible label | 11 | label | 1.3 | +0.3 | 0 | badge, menu section header |

*Weight* names the existing `TypeScale` weight role so a theme that only
changes `heading_weight` still gets the tiers it expects. *Density step* is
the px moved per density step (see below). The neutral commit uses today's
line-heights (1.2 for labels, the widget-local multipliers elsewhere); the
values in this table are the shaped neutral ramp.

`callout` follows the Apple name for "one step under body". `subtitle` sits
between `title` and `heading` as in Fluent. `subheading` is what Apple calls
`headline`: same size as body, emphasized.

### Types

```rust
/// A tier in the type ramp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextTier { Display, Title, Subtitle, Heading, Subheading, Body, Control, Callout, Caption, Footnote }

/// One tier's unresolved definition, as a theme writes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextTierStyle {
    pub size: f32,             // logical px at default density
    pub weight: TextWeightRole, // Body | Heading | Label → TypeScale weight
    pub line_height: f32,      // multiplier
    pub letter_spacing: f32,   // px
    pub density_step: f32,     // px moved per density step
}

/// A tier resolved against density: what a widget hands to `View`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub line_height: f32,      // px
    pub letter_spacing: f32,
}

pub struct TypeScale {
    pub body_weight: u16,
    pub heading_weight: u16,
    pub label_weight: u16,
    pub ramp: TypeRamp,        // [TextTierStyle; 10], indexed by TextTier
}

impl TypeScale {
    pub fn tier(&self, tier: TextTier) -> TextTierStyle;
    pub fn resolve(&self, tier: TextTier, density: &Density) -> TextStyle;
}

pub trait Theme {
    /// Resolved text style for a tier at this theme's density.
    fn text_style(&self, tier: TextTier) -> TextStyle {
        self.type_scale().resolve(tier, &self.density())
    }
}
```

`TypeScale.line_height` (the single multiplier) is removed; the tiers carry
it. `TypeRamp` is a newtype over an array with `Index<TextTier>` and builder
methods (`with(tier, style)`) so a theme can override one tier without
restating the other nine.

`Label` grows a `.tier(TextTier)` method that applies size, weight, line-height
and tracking together; the presets become one-liners over it. Explicit
`.font_size()` / `.line_height()` / `.weight()` calls after a preset still win.

### Widget themes

Widget theme `font_size` fields are replaced by `TextTier` fields:
`ButtonTheme { text: TextTier }` (default `Control`),
`DialogTheme { title: TextTier, body: TextTier }`, and so on. A widget resolves
its tier through `theme.text_style(tc.text)` at build time. Builder-level
overrides (`Button::font_size`, `Badge::font_size`) stay as app escape hatches.

Vista's seven `font_size: 12.0` overrides and Aqua's `font_size: 13.0` become
one ramp override each: the theme's `control` (and `body`, `callout`) tier.

`Theme::font_size()`, `heading_size()`, `small_size()` are deleted; the three
consumers read tiers. `LabelTheme` loses its four dead size fields and the
unread `line_height`, keeping `color` and `secondary_color`.

### Density

`Density` gains a text axis:

```rust
pub enum TextDensity { Compact, #[default] Standard, Comfortable }
pub struct Density { pub scale: f32, pub min_target_size: f32, pub text: TextDensity }
```

Resolution: `size = tier.size + tier.density_step × step` where step is −1, 0,
+1; line-height stays a multiplier so it follows. Tiers with `density_step: 0`
(display, title, subtitle, footnote) are fixed: large text has no reason to
track control density, and footnote is already at the legibility floor.
Compact takes body 14→13 and control 14→13 while title stays 22, which is the
behaviour the gap analysis asks for and what macOS control sizes do.

Padding continues to use `scale`. The two axes are independent on purpose: a
theme can pack controls tighter without shrinking text (Fluent compact), or
shrink control text without changing spacing (Apple small controls).

### Per-theme ramps (commit 2)

| Theme | Shaping |
|-------|---------|
| Default, Frosted, Obsidian, Glass, High-contrast | Shaped neutral ramp (table above) |
| Aqua | Lucida Grande metrics: body/control/subheading 13, callout 12, caption 11, footnote 10, heading 15, subtitle 17, title 22, display 26; label tracking 0.5 already on the gel |
| Vista | Segoe 9pt: body/control 12, callout 12, caption 11, footnote 10, heading 14, subtitle 16, title 20, display 24 |
| Ember | Keeps medium body / bold headings; slightly looser body leading 1.45; display tracking −0.75 |
| Solstice | Regular body / semibold headings; tight title tracking −0.5, display −1.0; body 1.4 |

## Sequence

1. **Ramp + neutral defaults, zero golden diff.** Types, `Theme::text_style`,
   `Label::tier`, widget themes on tiers, `Density.text`, consumers rerouted.
   Neutral tier values equal today's literals, including the 1.2 label
   line-height. Widgets whose one-off literal has no tier (shortcut overlay
   heading 20) keep it in their theme struct for this commit.
2. **Shape the ramps, curate goldens.** Neutral ramp gets its designed
   line-heights and tracking; stragglers snap to tiers; per-theme ramps land.
   Goldens regenerated with `--exact` names, verified with `git status`, PNGs
   inspected.
3. **Docs.** `THEME_SPECIFICATION.md`, `DESIGN_GUIDE.md` Typography section,
   `GAP_ANALYSIS.md` Gap 2 → Resolved, `IMPLEMENTATION_PLAN.md` entry.

## Tests

- Unit: every tier resolves; density steps move stepped tiers by their step
  and leave fixed tiers alone; Comfortable is the mirror of Compact; a theme
  overriding one tier keeps the other nine; weight role maps to the theme's
  weight; line-height resolves to `size × multiplier`.
- `all_themes_share_label_metrics` becomes `all_themes_share_ramp` across the
  neutral-ramp themes; Aqua and Vista are pinned separately.
- New golden `typography_ramp`: every tier, one line each, under the neutral
  theme; `typography_ramp_compact` at compact density; `typography_aqua` and
  `typography_vista` for the platform ramps.
- Existing `Label` preset tests assert tier values rather than literals.

## Pre-existing golden state

On this machine 67 of 141 goldens already fail before any change
(pixel-drift mismatches of at most 828 px, mostly under 20). The list is
saved with the job; commit 2's curation regenerates only tests whose diff is
attributable to typography.

## Decision log

Filled in as each question is settled with the lead.

| # | Question | Decision |
|---|----------|----------|
| 1 | Tier set | Ten role tiers: display, title, subtitle, heading, subheading, body, control, callout, caption, footnote |
| 2 | Widget-theme `font_size` fields | Replaced by `TextTier` references; builder-level px overrides stay for app code |
| 3 | Density | `Density.text: TextDensity` axis; each tier carries a px `density_step`; display/title/subtitle/footnote fixed |
| 4 | `Theme::font_size/heading_size/small_size`, dead `LabelTheme` sizes | Deleted; readers route through tiers (shortcut-overlay heading 20 → subtitle 18 in the shaping commit) |
| 5 | Line-height | Unitless multiplier per tier, resolved to px by `TypeScale::resolve`; the single `TypeScale.line_height` is removed |
