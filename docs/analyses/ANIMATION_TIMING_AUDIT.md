# Animation and Timing Audit

Audit performed 2026-09-10 against `main` (f9b1942).

Two theme types describe how things move. One of them runs. This is what each
governs, why the unused one is unused, and what to do about it.

## The two types

`MotionProfile` carries `spring_response`, `spring_damping`, `continuous_press`
and `interruptible`. Its `transition()` turns the first two into a
`Transition`, and the app runner installs that as the renderer's default spring
on every frame, reading it fresh so a theme switch takes effect without an
extra effect. Ember and Solstice override it; the rest inherit.

`ThemeAnimation` carries `fast` (0.1s), `normal` (0.2s), `slow` (0.3s),
`spring_stiffness` and `spring_damping`. Nothing outside `src/theme/` reads any
of its five fields. It is reachable through `Theme::animation()`, which one
demo theme wrapper forwards and no widget calls.

## Why the unused one is unused

**lumina animates with springs and has no duration-based transition.**
`Transition` offers `spring(stiffness, damping)`, `response(seconds, damping)`
and five named presets. A duration is not something the motion system accepts,
so `fast`/`normal`/`slow` have no call site to be used at — not through
oversight, but because they are denominated in a unit the motion model does not
take. Even `SharedTransition::duration`, the one duration-shaped API in the
crate, immediately converts to a response time by dividing by three settle
constants.

**The spring half is a second parameterisation of the same spring.**
`ThemeAnimation`'s stiffness-and-damping pair maps to `Transition::spring`;
`MotionProfile`'s response-and-damping-ratio pair maps to `Transition::response`.
They describe one physical object. Response time and damping ratio are the
perceptual parameters, they are what a designer can reason about, and they are
the pair already wired. The other pair has no claim.

**`DESIGN_GUIDE.md` currently instructs authors to use the dead one.** Its
motion section says to take timings from `ThemeAnimation` and not to invent
durations. Anyone following that finds no way to apply the value.

## The gap this hides

Durations do exist in this codebase. They are simply not motion, and no theme
can reach them:

| what | where | value |
|---|---|---|
| submenu hover-to-open delay | `widgets/menu.rs` | 200ms |
| submenu hover-to-close delay | `widgets/menu.rs` | 300ms |
| tooltip delay | `overlay/registration.rs`, `overlay/components.rs` | 500ms |

These are *timings* — how long before something happens — rather than motion —
how a value travels once it starts. They are the natural owners of a
fast/normal/slow vocabulary, and two of them already sit exactly on `normal`
and `slow`. A theme that wants a more patient submenu, or a tooltip that
appears sooner for a low-vision user, has no way to say so.

## Two dead flags in the live type

`MotionProfile::continuous_press` and `interruptible` have no consumers either.
Both name real behaviours: whether press-and-hold repeats, and whether a new
gesture can interrupt a running animation. Before deciding, check whether the
engine already settles them the way it settles focus-visible — a flag whose
behaviour is unconditionally correct in the engine should go, and a flag a
theme genuinely needs to vary is a missing primitive, not a dead knob.

## Recommendation

Split the two concepts by what they govern rather than by which struct they
landed in.

1. **Motion stays with `MotionProfile`**, which is already right. Delete
   `ThemeAnimation`'s `spring_stiffness` and `spring_damping`: they are a
   worse parameterisation of a spring the theme already describes.
2. **Rehome the durations as a timing vocabulary** and wire the three delays
   above. The step names survive; what changes is that they stop pretending to
   govern motion. 500ms sits off the fast/normal/slow scale, so either the
   scale gains a fourth step or the tooltip delay becomes its own named value —
   most toolkits treat it as its own token, and that is the safer default.
3. **Settle the two flags** by the test in the section above.
4. **Fix `DESIGN_GUIDE.md`** in the same change, so its motion section
   describes the profile and its timing section describes the delays.

Doing (1) alone is a clean, small deletion. Doing (2) is what actually gives a
theme control it does not have today, and is the reason not to simply delete
`ThemeAnimation` outright and be done.
