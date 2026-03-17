# Testing Audit & Hardening Plan

Audit performed 2026-03-15 against `main` (b816a58). This document catalogs test coverage gaps, hidden invariants, and a prioritized plan to address them.

## Current State

| Category | Count | Notes |
|----------|-------|-------|
| Unit tests (src/) | 556 | ~450 smoke, ~75 behavioral |
| Golden image tests | 46 | Static snapshots only |
| Integration tests | 0 | — |
| Property-based / fuzz | 0 | — |
| Benchmarks | 0 | — |

Every widget has at least one unit test, but most just verify `view.id()` compiles without panic — they don't assert behavior.

---

## Part 1: Bugs & Panic Vectors

These should be fixed immediately, not deferred.

### P0: Rich Label Panic on Empty Spans

`rich_label.rs:186` — `.into_iter().next().unwrap()` on a potentially empty vector. If all `RichSpan` texts are empty strings, the filter removes them all and the unwrap panics.

**Fix**: Return an empty `View` when no non-empty spans remain.

### P0: Number Input Division by Zero

`number_input` — when `step = 0.0`, the rounding logic `((val - min) / step).round()` produces NaN. NaN propagates to the Signal and corrupts state.

**Fix**: Clamp step to `f32::EPSILON` minimum, or skip rounding when step is zero.

### P0: Slider Min >= Max

`slider` — `normalize()` returns 0.0 when `max - min < f32::EPSILON`, but no validation prevents `min > max`. Backwards normalization inverts the slider silently.

**Fix**: `debug_assert!(min < max)` in builder, swap if inverted in release.

---

## Part 2: Silent Failures

Lower severity than panics but cause confusing behavior.

| Widget | Issue | Suggested Fix |
|--------|-------|---------------|
| **button** | Empty label → empty key `""`, causing key collisions | Generate a unique fallback key (e.g. `__btn_{counter}`) |
| **toast** | `action_label` without `on_action` → clickable dead button | Warn in debug, or don't render button without handler |
| **dialog** | Child widgets read ambient `ThemeContext`, not parent theme | Document this; consider propagating theme context in `build()` |
| **color_picker** | First drag on 0-width layout frame is silently ignored | Expected (no layout yet); document in widget docs |
| **scroll_view** | Content size 0 → invalid scrollbar thumb math | Guard against zero division in thumb size calculation |
| **progress** | `f32::NAN` → clamps to 0.0 silently | Acceptable; document the clamping behavior |

---

## Part 3: Hidden Invariants

Implicit contracts that aren't enforced by the type system or documented in code. For each invariant below, we prefer **eliminating the invariant through code changes** over documenting it. Documentation is a last resort for invariants inherent to the design.

### Interaction State Resolution Priority — Doc only

`InteractionStates::resolve()` uses this priority:

```
disabled > pressed > hover > focused > idle
```

This is the single source of truth for all widget visual states. The priority chain is correct by design and cannot be "fixed away."

**Action**: Add a `# Resolution Priority` section to the `InteractionStates` struct doc comment explaining the chain. *(Doc only — the behavior is intentional.)*

### Theme Captured at Construction — **Fix: defer to `build()`**

Widgets resolve theme colors in their constructor (`Button::new()`, etc.), not in `.build()`. Changing `ThemeContext::set_current()` after creating a widget doesn't retroactively update it.

This is the wrong behavior — the slider already does it correctly by deferring `from_theme()` to `build()` time. All widgets should follow the slider's pattern.

**Action**: Move `from_theme()` / `ThemeColors::from_theme()` calls from widget constructors into `build()`. The builder structs store an `Option<Rc<dyn Theme>>` (set by `.theme()`) and fall back to `ThemeContext::current_theme()` in `build()`. This eliminates the invariant: the theme active at build time is always the one used.

**Scope**: Every widget with a `*ThemeColors` or `*ThemeData` snapshot struct — button, checkbox, toggle, radio, text_input, number_input, slider (already correct), select, list, tabs, toast, panel, progress, scroll_view, split_view, table, dialog, menu, rich_label, color_picker, tree_view, badge, toolbar, breadcrumb, status_bar, tooltip, shortcut.

**Risk**: Low — this is a move, not a rewrite. The resolution logic stays the same; it just runs later. Builder method order already doesn't matter for other fields.

### Thread-Local Ambient Theme Allocation — **Fix: cache fallback**

If `ThemeContext::set_current()` is never called, every `current_theme()` call allocates a fresh `Rc<FrostedTheme>`. Not a bug, but wasteful.

**Action**: Add a second thread-local `DEFAULT_THEME: RefCell<Option<Rc<dyn Theme>>>` that lazily caches the fallback. `current_theme()` checks `AMBIENT_THEME` first, then `DEFAULT_THEME` (initializing once on first access), avoiding per-call allocation. Also add a `debug_assert!` so the missing-context case is caught in development.

### Slider Deferred Thumb Resolution — Doc only (becomes moot)

Slider stores `InteractionStates<ThumbVisuals>` and defers `.resolve()` to `build()` time. Once all widgets defer theme resolution to `build()` (see above), this is no longer unique — it's the standard pattern.

**Action**: Add a brief note to the slider module docs. Once the `build()`-time resolution refactor lands, update the note to say this is the standard widget pattern.

### ~~Linear sRGB Color Space~~ (Fixed)

~~All palette colors use `Color::from_linear_rgb()`.~~ Fixed: palette constants now use `Color::hex()` consistently. The `with_accent()` functions in all three themes were also fixed — they were passing linear `.r/.g/.b` fields to `Color::srgb()` (double-converting); now correctly use `Color::linear_rgb()` for linear-space arithmetic. Two tests (`accent_derivation_hue_consistency`, `with_accent_propagates_to_all_accent_fields`) that were silently broken by this bug now pass.

### Numeric Theme Values Unvalidated — **Fix: validate**

All `f32` fields in theme structs (size, alpha, corner_radius, border_width, shadow_softness) accept any value including NaN, Infinity, and negatives.

**Action**: Add a `validate()` method to each widget theme struct that `debug_assert!`s field constraints:
- `size > 0.0`, `height > 0.0`, `width > 0.0`
- `0.0 <= alpha <= 1.0` for opacity/alpha fields
- `corner_radius >= 0.0`, `border_width >= 0.0`
- `shadow_softness >= 0.0`
- `!value.is_nan() && !value.is_infinite()` for all f32 fields

Call `validate()` from the `Theme` trait accessor boundary — i.e., wrap the trait's default `fn button(&self) -> &ButtonTheme` pattern so validation runs once when the theme is first queried, not on every widget construction. Alternatively, validate inside the `from_theme()` snapshot methods since those already read every field.

### Density: Scale is Advisory, Min Target Size is Not

`Density` has two fields with very different severity:

- **`scale`** — advisory, doc-only. Widgets apply it selectively to padding/gap because different widgets have different layout needs (a compact menu item doesn't scale like a dialog button). Auto-applying would produce bad results. **Action**: Document that widgets are responsible for reading and applying `scale`.

- **`min_target_size`** — **accessibility invariant** (WCAG 2.5.8 Target Size). If a widget silently ignores this, users with motor impairments get inaccessible hit targets. This is not "nice to have." **Action (fix)**: Add a `debug_assert!` in widget `build()` methods that the root view's height/width meets `density.min_target_size`. This catches undersized widgets during development without imposing runtime overhead in release.

### InteractionFeedback May Be Unimplemented — Doc only

A widget that only handles `Tint` and `None` will silently ignore `Scale`/`Ripple`/`Reveal`. This is inherent to the design — widgets opt into feedback modes they support.

**Action**: Add a doc comment to `InteractionFeedback` listing which modes are currently supported by which widgets. *(Doc only — a per-widget declaration would be over-engineering.)*

### Color Fallback Chain Split Across Two Locations — **Fix: centralize resolution**

`Option<Color>` fields in widget theme structs (e.g. `ButtonTheme::primary_background`) fall back to `ThemeColors` constants, but the fallback logic lives in widget code, not the theme.

**Action**: Add a `resolve(&self, colors: &ThemeColors) -> Resolved*Theme` method to each widget theme struct (e.g., `ButtonTheme::resolve(&self, colors: &ThemeColors) -> ResolvedButtonTheme`). The resolved struct has concrete `Color` fields (no `Option`s). This moves all fallback logic into the theme module, and widget builders consume the resolved struct. The existing `*ThemeColors` / `*ThemeData` snapshot structs in widget code become thin wrappers around the resolved struct or are replaced by it entirely.

**Synergy with #2**: If theme resolution moves to `build()` time, the `resolve()` call naturally lives there too — `build()` calls `theme.button().resolve(theme.colors())` and gets a fully-resolved color set.

### Rc<dyn Theme> is Immutable — Doc only

Themes wrapped in `Rc` are immutable snapshots. Mutating the source data after wrapping doesn't propagate. This is inherent to `Rc`.

**Action**: Document in `ThemeContext` struct docs. *(Doc only — this is fundamental to Rust's `Rc` semantics.)*

---

## Part 4: Golden Image Test Gaps

### Widgets with Zero Golden Tests (12)

These are fundamental interactive widgets that need visual regression coverage:

- [ ] `checkbox` — unchecked, checked, disabled, focused, dark
- [ ] `radio` — unselected, selected, disabled, group, dark
- [ ] `toggle` — off, on, disabled, dark
- [ ] `slider` — default, dragged, disabled, range, dark
- [ ] `text_input` — empty, filled, placeholder, focused, error, dark
- [ ] `number_input` — default, min/max, step, dark
- [ ] `text_area` — empty, multiline, scrolled, dark
- [ ] `progress` — linear 0/50/100%, circular, indeterminate, dark
- [ ] `panel` — glass, shadow, border variants, dark
- [ ] `scroll_view` — content overflow, scrollbar visible, dark
- [ ] `rich_label` — styled spans, mixed weights, dark
- [ ] `image` — fit modes (cover, contain, fill)

### Dark Theme Parity

Only 8/46 golden tests have dark variants. All widgets should have at least one Obsidian test:

- [ ] button (has light variants, missing dark)
- [ ] layout (missing dark)
- [ ] toast (missing dark)
- [ ] tree_view (missing dark)
- [ ] select (missing dark)

### Interactive States

Only `button_states` captures hover/pressed. Add interaction state goldens for:

- [ ] checkbox hover/pressed
- [ ] list item hover/selected
- [ ] tab hover/active transition
- [ ] slider thumb hover/pressed
- [ ] toggle hover/pressed
- [ ] menu item hover/highlighted

### DefaultTheme Coverage

DefaultTheme has zero golden tests. Add at least one representative scene per widget category.

---

## Part 5: Unit Test Quality

### Smoke Tests → Behavioral Tests

~450 tests follow this pattern:
```rust
let view = widget("label").build();
let _ = view.id(); // just verify no panic
```

Priority widgets to upgrade with behavioral assertions:

- [ ] **slider**: Assert `normalize()` and `value_from_pointer()` with edge cases (min=max, negative range, NaN)
- [ ] **number_input**: Assert step rounding, min/max clamping, NaN handling
- [ ] **color_picker**: Assert HSV↔RGB round-trip accuracy, hue wrapping at 360°
- [ ] **list**: Assert SelectionState with multi-select, range select, empty list
- [ ] **text_input**: Assert cursor movement, selection, IME composition state
- [ ] **scroll_view**: Assert scroll bounds calculation, overscroll clamping

### Event Handler Tests

No test verifies that `on_click`/`on_pointer_move`/`on_key_down` callbacks actually fire. Need a test harness that:

1. Creates a widget with a Signal-mutating callback
2. Simulates the event
3. Asserts the Signal changed

Priority:
- [ ] Button click → callback fires
- [ ] Slider drag → value Signal updates
- [ ] Checkbox click → checked Signal toggles
- [ ] Text input keypress → text Signal updates
- [ ] Number input increment/decrement buttons

### Keyboard Navigation Tests

Only menu and select have keyboard tests. Add for:

- [ ] Tab navigation between form widgets
- [ ] Arrow keys in radio groups
- [ ] Enter/Space activation on buttons, checkboxes, toggles
- [ ] Escape to close dialogs, menus, selects

---

## Part 6: Missing Test Infrastructure

### Integration Test Harness

No integration tests exist. Need a harness that:
- Creates a `ViewTree` with multiple widgets
- Simulates user interaction sequences
- Asserts final state

Use cases:
- [ ] Form with validation: fill fields → submit → verify validation messages
- [ ] Dialog lifecycle: open → interact → confirm/cancel → verify callback
- [ ] Menu bar: click title → navigate submenu → select item → verify action

### Property-Based Testing

Candidates for `proptest` or `quickcheck`:

- [ ] HSV↔RGB↔HSL round-trip (color_picker)
- [ ] Slider normalize/denormalize round-trip
- [ ] Text input cursor invariants (cursor ≤ text.len(), selection start ≤ end)
- [ ] Theme color contrast ratios (WCAG compliance for arbitrary themes)

---

## Execution Priority

### Immediate (fix bugs)
1. Guard `rich_label` against empty spans panic
2. Guard `number_input` against step=0 NaN
3. Add `debug_assert!` for slider min < max

### Short-term (hidden invariant fixes)
4. Cache fallback theme in thread-local (Part 3: ambient allocation)
5. Add `validate()` to widget theme structs (Part 3: numeric validation)
6. Add `resolve()` methods to widget theme structs (Part 3: color fallback centralization)
7. Defer theme resolution to `build()` in all widgets (Part 3: theme-at-construction)
8. Add `debug_assert!` for `min_target_size` in widget `build()` methods (Part 3: density accessibility)
9. Doc-only invariants: InteractionStates priority, Density scale advisory, InteractionFeedback support, Rc immutability, slider deferred resolution

### Short-term (test coverage)
10. Add golden tests for the 12 uncovered widgets
11. Add dark theme golden parity for existing widgets
12. Upgrade slider/number_input/color_picker smoke tests to behavioral

### Medium-term (infrastructure)
13. Build event simulation test harness
14. Add keyboard navigation tests
15. Add integration test suite for multi-widget flows

### Long-term (quality)
16. Property-based testing for math-heavy code
17. DefaultTheme golden coverage
18. Performance benchmarks for virtualized list/table
