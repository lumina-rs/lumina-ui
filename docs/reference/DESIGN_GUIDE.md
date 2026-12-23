# Design Guide

How to build applications with Lumina UI that look intentional, coherent, and beautiful.

The mechanics underneath — the type ramp, the spacing and radius steps, the ambient spring, and the resolution of all of them at layout — are lumina's, and lumina's own `docs/reference/DESIGN_GUIDE.md` states them once. This guide is about what a theme adds on top: colour, widget themes, platform feel, and the personalities that make one screen read as macOS and another as Windows.

---

## What Is a Design Language?

A design language is the set of visual rules that make an interface feel like *one thing* rather than a collection of parts. It's the reason you can glance at a macOS app and know it's a macOS app — not because of any single element, but because every element shares the same assumptions about shape, weight, spacing, depth, and motion.

A coherent design language answers these questions consistently:

- **Shape:** Are corners rounded, sharp, or pill-shaped? By how much?
- **Depth:** Is hierarchy expressed through shadows, tonal shifts, blur, or flatness?
- **Density:** How much breathing room exists between elements?
- **Weight:** Are borders thin or thick? Is type light or heavy?
- **Motion:** Are transitions springy or linear? Fast or deliberate?
- **Feedback:** Does a hover tint, scale, ripple, or glow?

When these answers are consistent, the interface feels designed. When they're inconsistent — a pill button next to a sharp-cornered input, a shadow card beside a flat card — the interface feels assembled from spare parts.

The Lumina UI theme system encodes these answers as structured values. **Using the theme system correctly means your application automatically speaks a coherent design language.**

---

## The Theme System as Design Language

Each theme in Lumina UI is not just a color palette — it's a complete visual personality. The three built-in themes demonstrate this:

### FrostedTheme (Light / Glass)
- Soft, luminous surfaces with glass blur
- System blue accent (`#007AFF`)
- Tint-based interaction feedback
- Bounce overscroll
- Shadow elevation
- Rounded corners (not pills, not sharp)

### ObsidianTheme (Dark / Glass)
- Deep, recessed surfaces with glass blur
- Bright blue accent (`#0A84FF`) tuned for dark backgrounds
- Same interaction vocabulary as Frosted — they're siblings, not strangers

### DefaultTheme (Neutral baseline)
- No glass, no platform personality
- Clean shadows, outlined inputs
- Designed to be customized: all fields are public

The point is that each theme makes dozens of coordinated decisions. When you use `theme.colors().surface` instead of a hex literal, you're not just getting "a color" — you're getting the color that *this design language* chose for that semantic role.

---

## Principles

### 1. Hierarchy Through Restraint

The most important aesthetic skill is knowing what *not* to do. Every visual element — color, border, shadow, size difference — consumes a finite budget of user attention. Spend it on what matters.

**Surface hierarchy is your primary tool.** The theme provides three tiers:
- `background` — the ground plane, the app chrome
- `surface` — cards, panels, sidebars (one step up)
- `surface_elevated` — popovers, modals, floating elements (demands attention)

Use these tiers to establish depth. Don't add borders *and* shadows *and* background color differences all at once — pick the mechanism that the active theme favors (`elevation_style()`).

**Text hierarchy is your second tool.** Three text colors exist for a reason:
- `text` — primary content, the thing the user is here to read
- `text_secondary` — supporting content, labels, metadata
- `text_tertiary` — placeholders, timestamps, hints

If everything is `text` color, nothing stands out. If you use `text_tertiary` for body copy, it's unreadable. Match the semantic weight of the content to the right text tier.

### 2. Consistent Spacing

Arbitrary spacing values (`13.0`, `7.0`, `19.0`) create visual noise even when you can't consciously identify why. The theme provides a spacing scale for a reason:

```
xs: 2    sm: 4    md: 8    lg: 16    xl: 24    xxl: 32
```

**The layout builders take a `Space` step, not a number.** `vstack`, `hstack`, and `responsive_grid` accept `Space::Xs` through `Space::Xxl`, each of which resolves against the active theme when the view is built. There is deliberately no conversion from `f32`: a genuinely measured value is spelled `Space::Px(3.0)`, which is longer than the step it declines to use and greps as an exception rather than hiding as ordinary arithmetic.

```rust
vstack(rows).gap(Space::Lg).build()   // 16px under the default scale
vstack(rows).build()                  // md — the gap you almost always want
```

**A stack that says nothing about its gap gets `md`, and padding has no default.** Both are lumina's rules (its design guide gives the reasoning), so write the gap only where the layout departs from the ordinary: a step up (`Space::Xl`) to separate the regions of a card, or `Space::Px(0.0)` where elements must sit flush — chrome against the content it labels, an activity bar against its pane.

The ratio between nested spacing levels is what creates rhythm. A card with `lg` (16) padding containing items with `md` (8) gaps feels proportioned. A card with `15` padding and `9` gaps feels arbitrary.

### 3. Respect the Shape Language

Every theme has a `control_shape()` that defines its shape vocabulary:

- `Rounded(8.0)` — the default rounded rectangle
- `Pill` — fully rounded ends
- `Sharp` — no rounding at all
- `Squircle` — continuous-curvature superellipse

But shape language goes deeper than the enum. The theme also provides a `RadiusScale` with a scale from `none` to `full`. Widgets use specific tiers:

- `sm` (4) for small elements: checkboxes, tags
- `md` (6) for inputs and buttons
- `lg` (8) for cards
- `xl` (12) for panels and modals

Don't use `corner_radius(20.0)` on a button in a theme where everything else uses `md` (6). The button will look like it wandered in from a different application.

### 4. Color Means Something

Color is the most powerful and most abused visual tool. In a well-designed interface:

- **The accent color appears sparingly.** It marks the primary action, the active tab, the selected item. If accent color is everywhere, it guides the eye nowhere.
- **Semantic colors are reserved for their meaning.** `error` is for errors. `success` is for success. Don't use `error` red for a decorative element. Don't use `success` green for a brand color.
- **Most of the interface is neutral.** Surfaces, text, and borders are doing the structural work. Color is punctuation, not prose.

The theme provides `hover_overlay` and `press_overlay` as semi-transparent tint layers for interaction feedback. Apply them with `StyleOverride::new().background_overlay(colors.hover_overlay)` (and `.background_overlay(colors.press_overlay)`) rather than `.background(...)` — `StyleOverride::background` *replaces* the resting fill and drops opacity on opaque or translucent surfaces (like `panel()`), whereas `background_overlay` composites the tint over whatever fill the view already has. When computing a concrete hover color directly, use `colors.hover_on(base)` / `colors.press_on(base)`.

### 5. Whitespace Is Structure

The empty space between and around elements is not wasted — it's how the user parses groups and relationships. Gestalt principles apply:

- **Elements that are close together are perceived as related.** A label 4px above an input is clearly *its* label. A label 24px above could belong to the section.
- **Groups need separation.** If you have three form fields and a button, the button needs more space above it than the fields have between them. This signals "the fields are a group; the button is the action on that group."
- **Containers need internal breathing room.** A panel with `lg` (16) padding feels considered. A panel with `sm` (4) padding feels cramped. A panel with `xxl` (32) padding feels luxurious. Match the content.

### 6. Alignment Creates Order

Every element should be aligned to something. Ragged left edges, inconsistent indentation, and slightly-off centering all register as sloppiness, even subconsciously.

- **Pick an alignment strategy and commit.** Leading-aligned text with leading-aligned labels and leading-aligned buttons is clean. Mixing center-aligned headers with leading-aligned body text needs deliberate intent.
- **Use layout primitives.** `vstack`, `hstack`, `align_start`, `align_center` — these exist so you don't have to nudge things into place with absolute positioning.
- **Icons and text should share a baseline or center line.** Use `align_center` (cross-axis) for rows containing mixed-height elements.

### 7. Motion Has Personality

The theme's `motion_profile()` defines how things move. A loose spring that overshoots feels playful; a critically damped one that arrives and stops feels calm and deliberate. Why motion is a spring and never a timed curve is lumina's guide; what a theme decides is which spring.

- **Motion is ambient.** The app runner installs the profile through `theme.tokens()`, so every hover, press, focus, selection and value animation follows the theme without any per-widget wiring. Don't call `.transition()` on a widget to restate the theme; call it only where a view deliberately departs (a drag handle that must track the pointer, say).
- **Don't animate everything.** If a value changes and the user didn't cause it, it usually shouldn't animate. Gratuitous animation is distracting. But what a user action changes indirectly, the user still caused: the content that widens when a panel collapses moves with the panel.
- **A change moves as one thing.** Every region a user-caused change moves arrives together on one spring; one part snapping beside another that glides reads as a glitch. Run lumina's *continuity test* (its design guide, "A change moves as one thing") on every state change that alters layout: list every region whose geometry differs between the before and after screens, not just the view that was clicked, and give each one a way to move or a written reason it is instant. In lumina-ui a state-driven swap arms the morph with `transition_group(shared_transition(), || …)` around the signal write, and a `NavigationStack` push matches `transition_id`s on its own.

  The glass workshop's inspector shows why the list must cover every region. Minifying it swaps the split view for a floating pill, and the region anyone would list is the panel, which a morph into the pill carries. The region nobody lists is the canvas: it widens to the full window, and its glass re-fits to a pane size measured after layout. A morph of the panel alone leaves the glass jumping beside it, and the canvas can only move with the panel once a pane's size can animate and the fit resolves in the same layout pass.

### 8. Timing Is Not Motion

`timing()` governs the pause *before* something happens, which is a separate decision from how it moves once it does. A theme sets both, and they usually agree: Ember is patient on each axis, Solstice decisive on each.

| Step | Default | What it is for |
|------|---------|----------------|
| `fast` | 100ms | Barely a pause — a hint that the interface waited at all |
| `normal` | 200ms | The default hesitation before a hover commits; submenu open |
| `slow` | 300ms | A forgiving pause, long enough to cross a gap; submenu close |
| `tooltip_delay` | 500ms | How long the pointer must rest before a tooltip appears |

- **Delay only what a passing pointer could trigger by accident.** A click is deliberate and needs no delay. A hover is not, which is why every value above is a hover delay.
- **Asymmetry is the point.** Opening uses `normal` and closing uses `slow`, so a submenu forgives the diagonal trip to reach it. Never give a hover affordance the same open and close delay.
- **`tooltip_delay` is its own token, not a fourth step.** Don't reach for it as "extra slow."

### 9. Typography Is a Ramp, Not a Size

The theme's `type_scale()` carries lumina's ramp of ten role tiers — lumina's guide says what each tier is for. Each tier is a unit of size, weight, leading, and tracking, and each theme shapes its own: Aqua reads at 13px, Vista at 12px, the neutral themes at 14px. Ask for the role and let the theme decide the metrics.

- **Use the presets.** `label(..).title()`, `.heading()`, `.subheading()`, `.body()`, `.caption()` are the tiers a page is written in, with the theme's text colors attached. For any other tier, `label(..).tier(TextTier::Callout)`. `rich_label` carries the same vocabulary. On a bare view, `.text_tier(TextTier::Control)`: lumina resolves the tier at layout against the tokens the runner installs from the theme, so a theme or density switch restyles it without a rebuild, and it is the reason a bare `font_size` is never the convenient choice. Text with no tier is `Body`. `.typography(theme.text_style(tier))` is for metrics resolved against a theme other than the ambient one.
- **No `font_size` literals in widgets.** A literal is a size with no leading, no weight, and no theme. If a widget needs a size the ramp lacks, that is usually a tier decision, not a literal.

There are exactly three things a pixel size may still mean, and each should say which in a comment:

1. **A deliberate override of a tier you have already chosen.** `button(..).font_size(12.0)` resolves through the control tier, so the label keeps that tier's rhythm at a smaller size. This is the sanctioned use.
2. **Glyph geometry.** An icon drawn from the font sizes with the control around it, not with the ramp.
3. **Labels inside a diagram.** Numbers in the inspector's box model sit in rings a few pixels tall, the way tick labels sit on a chart axis. They read as picture, not prose, and a tier would size them for reading and burst the rings.

**The spacing scale is per theme, and three themes vary it.** The neutral scale is a doubling, and the themes that model a real design language do not follow it. Vista carries the Windows UX Guide's spacing table resolved for 9pt Segoe UI at 96 dpi, which is why its steps are odd numbers: 3, 5, 7, 11, 16, 22. Aqua carries the Aqua HIG's layout chapter at regular control size: 4, 8, 12, 16, 20, 24. In both, `md` is the value its own guideline gives for the space between buttons, which is exactly what a stack's default gap is. HighContrast runs half again the neutral scale, because separation carries grouping the way contrast carries legibility.

The lesson generalises past those three. Before inventing a scale for a new theme, find the layout table of the language it models. Every step below `xl` in both of these is a relationship its guideline names by hand.

**Neither reference language needs a second axis, and it was worth checking.** The Aqua HIG specifies one number for buttons "aligned horizontally or stacked vertically". Windows dialog units *are* anisotropic by definition, a horizontal unit being the average character width over four and a vertical one the average height over eight, yet the UX Guide's published pixel table gives one value per relationship because for its reference font the two work out within two percent. What does vary per edge is a window's own margin: Aqua insets 20 at the sides and bottom and 14 below the title bar. That is a container's inset rather than a rhythm, and `padding_edges` on the stack builders already says it. Control padding is the genuinely anisotropic thing, and it lives on the widget themes where it belongs.

**A dense panel is a density, not a smaller size.** When a whole surface needs to read tighter — a tool palette, a data table — do not hand-pick sizes below the ramp. Resolve the same tiers at `TextDensity::Compact`, which moves heading through caption down one pixel and pins the rest. The devtools do this in `src/tools/ramp.rs`: role still chooses the tier, density chooses how tight it reads. Hand-picking is how those panels had drifted to four sizes no theme could move.
- **Weight comes from the role.** Headings use the theme's `heading_weight`, subheading and footnote use `label_weight`, everything else `body_weight`. Ember makes body medium and headings bold; a widget that sets its own weight fights that.
- **Glyphs are disambiguated by default.** The runner registers `system_font_features()` for the bundled font: a slashed zero and a tailed l, so `0`/`O` and `l`/`I`/`1` never read alike in an ID, a code, or a table. A theme can layer typeface-wide OpenType defaults via `Theme::font_features()` (or `[font_features]` in `ThemeConfig`), and individual widgets can opt into tabular numerals with `.tabular_nums()` or override tags with `.font_features(FontFeatures::new().disable(b"zero"))`. Pair a theme's monospace typeface via `Theme::monospace_font_family()` and reach for it with `.monospace()` on `Label`, `RichLabel`, `TextInput`, and `TextArea`.

---

## Using the Theme System Correctly

### Always Use Semantic Tokens

```rust
// Wrong: hardcoded color
Style::new().background_color(Color::from_hex(0xF9FAFB))

// Wrong: accessing the theme but picking the wrong token
Style::new().background_color(theme.colors().background)  // if this is a card, not the page

// Right: semantic token for the element's role
Style::new().background_color(theme.colors().surface)      // this is a card
```

The semantic token ensures your widget looks correct in every theme. `surface` is `#F9FAFB` in DefaultTheme but `#1C1C1E` in Obsidian. A hardcoded light gray becomes invisible or garish in dark mode.

### Let the Theme Make Coordinated Decisions

Don't override individual values when the theme provides a coordinated set. For example:

```rust
// Wrong: manually assembling a button's visual properties
Style::new()
    .background_color(Color::from_hex(0x007AFF))
    .corner_radius(8.0)
    .padding_horizontal(16.0)
    .height(36.0)

// Right: let the button theme drive it
let bt = theme.button();
Style::new()
    .background_color(bt.primary_background.unwrap_or(theme.colors().primary))
    .corner_radius(bt.corner_radius)
    .padding_horizontal(bt.padding_horizontal)
    .height(bt.height)
```

The theme has already decided that buttons in this design language are 36px tall with 8px corners. Don't second-guess it for individual instances unless you have a specific design reason.

### Use Widget Themes for Widget-Level Decisions

Each widget type has its own theme struct (`ButtonTheme`, `PanelTheme`, `ListTheme`, etc.) because widgets have specific aesthetic needs. A panel's corner radius is larger than a button's. A menu's shadow is different from a card's. These differences are intentional and coordinated.

### Use Platform Abstractions for Behavioral Decisions

When building a new widget or layout, query the platform abstractions:

```rust
let elevation = theme.elevation_style();
match elevation {
    ElevationStyle::Shadow => { /* add shadow */ }
    ElevationStyle::Tonal => { /* use tonal_surface() */ }
    ElevationStyle::Blur => { /* add backdrop blur */ }
    ElevationStyle::Flat => { /* no depth decoration */ }
}
```

This means your widget automatically adapts its depth strategy to the design language. A tonal theme might use surface tinting; a glass theme uses shadows and blur; a flat theme uses neither.

### The `with_accent()` Cascade

When using `FrostedTheme::new().with_accent(my_brand_color)`, the accent propagates to ~20 coordinated values: button backgrounds, focus rings, selection highlights, slider fills, tab indicators, and more. This is the proper way to brand an application — one call that updates the entire design language.

Don't manually set accent-derived values in individual widgets. You'll miss some, and the ones you hit won't be coordinated with the ones you didn't.

---

## Common Mistakes

### The "It Works" Trap

A widget can be functionally correct — it handles clicks, updates state, is accessible — and still look wrong. "It works" is a necessary but not sufficient bar. Does it look like it belongs next to the other widgets? Does it breathe? Does the type hierarchy make sense? These are not cosmetic concerns; they are usability concerns. Users trust interfaces that look intentional and distrust interfaces that look accidental.

### Decoration Without Purpose

Adding a border, shadow, *and* background color difference to distinguish a section is redundant. Each of those alone is sufficient. Together, they shout. Pick one and let it do the work.

Similarly: don't add icons to every label, color to every status, bold to every heading. If everything is emphasized, nothing is.

### Ignoring the Existing Design Language

When adding a new widget or layout to an existing application, study what's already there. What corner radii are in use? What spacing values? What's the density? A new component should feel like a natural extension of the existing vocabulary, not a new dialect.

### Cargo-Culting Platform Aesthetics

"Frosted themes use glass, so I'll add `glass_blur: 12.0` to everything" misunderstands why glass exists. Glass is used on surfaces that overlay content — sidebars, toolbars, popovers — because it maintains spatial context. Glass on a standalone card in the middle of the page is decorative noise. Let the theme's `elevation_style()` guide where glass, shadows, and tonal shifts are appropriate.

---

## Building Examples That Look Good

Examples are the first thing people see. They should demonstrate not just functionality but taste.

1. **Use realistic content.** "Lorem ipsum" is fine for layout testing but terrible for demos. Use plausible labels, reasonable data, actual words. A file browser with files named "test1", "test2" looks like a test. One with "quarterly-report.pdf", "vacation-photos/" looks like a product.

2. **Don't cram everything into one screen.** A widget demo should show the widget in context — with appropriate surrounding whitespace, at a reasonable size, in a layout that makes sense. Cramming 15 widget variants into a 600px window makes none of them look good.

3. **Show the theme's strengths.** If using FrostedTheme, include a surface with glass blur. If using ObsidianTheme, let the deep surfaces and bright accents do their work. A theme demo that doesn't exercise the theme's personality is a missed opportunity.

4. **Match density to purpose.** A settings panel is naturally denser than a welcome screen. A data table is denser than a form. Don't force uniform density across screens with different purposes.

---

## The Test That Falsifies All of This

Write the shortest program that puts a screen up, and look at it. Not what a careful author can achieve with the full vocabulary — what the laziest possible call produces. `examples/starter.rs` is that program kept honest: a complete screen with no measured values anywhere in it, covered by a visual test so a change to a default that would leave it looking wrong fails instead of shipping. lumina keeps the same test one layer down, in its `examples/basics/starter.rs`, for the engine's own defaults.

A guide binds only the people already paying attention. A default is a decision that gets made for everyone. Where the two disagree, the default wins — so when you find a rule here that the API makes inconvenient to follow, the API is the bug.

---

*The theme system gives you a design language for free. Use it.*
