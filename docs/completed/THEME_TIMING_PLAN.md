# Theme timing: give delays to the theme, give motion one home

> **Status:** COMPLETE 2026-09-11.

## What this fixes

A theme describes motion twice and controls no delay at all.

`MotionProfile` describes the spring every interactive view animates with, and
the app runner installs it as the renderer default each frame. That half works.
`ThemeAnimation` describes the same spring again in stiffness-and-damping, plus
three durations, and nothing outside `src/theme/` reads any of its five fields.
The durations have no call site because lumina animates with springs and has no
duration-based transition, so they name a unit the motion model does not take.

Meanwhile three real delays are hardcoded and unreachable by a theme:

| delay | file | value |
|---|---|---|
| submenu hover-to-open | `src/widgets/menu.rs:1410` | 200ms |
| submenu hover-to-close | `src/widgets/menu.rs:1421`, `:1502` | 300ms |
| tooltip appearance | `src/overlay/registration.rs:177`, `src/overlay/components.rs:263`, `:278` | 500ms |

Reasoning in full: `docs/analyses/ANIMATION_TIMING_AUDIT.md`.

## What the themes already tell us

Ember and Solstice are the two themes that customise timing, and each expressed
one personality twice in two units:

| theme | `animation.normal` | `motion_profile.spring_response` |
|---|---|---|
| Ember | 0.25 | 0.35 |
| Solstice | 0.15 | 0.20 |

Ember is patient on both axes and Solstice decisive on both. So the surviving
durations are real intent rather than filler, and they are already the right
values for a submenu delay: Ember wants a submenu that waits, Solstice one that
snaps.

## Decisions already made

Settle these only if something below turns out to contradict them.

- **Motion belongs to `MotionProfile`.** Response time and damping ratio are
  the perceptual pair, the pair a designer reasons about, and the pair already
  wired. `ThemeAnimation`'s stiffness pair is a worse parameterisation of one
  spring, not a second spring.
- **The durations survive the struct they are in.** Deleting `ThemeAnimation`
  outright loses the only theme-level statement of pace, which two themes have
  bothered to make and three widgets need.
- **`fast`/`normal`/`slow` become timing, not motion.** They govern how long
  before something happens, never how a value travels once it starts.

## Steps

### 1. Split the type

Replace `ThemeAnimation` with a timing type carrying `fast`, `normal`, `slow`
and one more value for the tooltip. Drop `spring_stiffness` and
`spring_damping`; `MotionProfile` already owns that.

The tooltip's 500ms sits off the fast/normal/slow scale, and most toolkits
treat tooltip delay as its own token rather than a step. Give it a named field.
The accessor on `Theme` keeps its shape; `animation()` becomes the timing
accessor, or is renamed to match.

Every theme declares `animation: ThemeAnimation` in its struct and its
constructor. Ember (`src/theme/ember.rs:180`) and Solstice
(`src/theme/solstice.rs:181`) give real values; the other seven take the
default. Their spring fields go; their durations stay.

### 2. Wire the submenu delays

`MenuThemeColors::from_theme` (`src/widgets/menu.rs:739`) already snapshots the
theme, so add the two delays there and read them at the three schedule sites.
Open uses `normal`, close uses `slow` — which is what the current 200ms and
300ms already are under the default scale, so the neutral themes do not move.

### 3. Wire the tooltip delay

Harder than the menu, because the 500ms lives in `Default` impls
(`TooltipRegistration::default`, and the two `Tooltip` constructors) and a
`Default` cannot read the ambient theme without surprising callers. Take the
value in the constructors — `Tooltip::text` and `Tooltip::custom` — which
already run where a theme is available, and leave `Default` as the neutral
fallback for a registration built without one.

### 4. Settle the two motion flags

`MotionProfile::continuous_press` and `interruptible` are unread. Every theme
sets them to the same values the default does, which is the signature of a knob
nobody has needed. Ask the question that saved `FocusRingTheme::keyboard_only`:
if the engine already behaves the way every theme asks, the flag goes; if a
theme has reason to differ and cannot, that is a missing primitive to record
rather than a field to delete.

### 5. Fix the guide

`docs/reference/DESIGN_GUIDE.md:142` tells authors to take timings from
`ThemeAnimation`, which they cannot apply. Its motion section should describe
the profile, and a timing section should describe the delays and name which
step each belongs to.

## Verifying

- Existing suite green, including the 155 goldens. Steps 2 and 3 should move
  nothing under the neutral themes, since the wired values equal the literals
  they replace. Ember and Solstice have no menu or tooltip golden today; if one
  is added, their delays legitimately differ.
- Add a test that a theme's declared delay reaches the widget, in the shape of
  `layout::tests::a_label_theme_secondary_color_overrides_the_global_token`:
  set a distinct value on a theme, build, assert it arrives. Without one, a
  later refactor can quietly go back to the literal, which is exactly how the
  panel border was lost.

## Open questions

Whether the tooltip delay is a fourth step on the scale or its own named token.
The plan assumes its own token, because 500ms does not belong on a fast/normal/
slow ramp and every toolkit that ships a tooltip treats its delay separately.
