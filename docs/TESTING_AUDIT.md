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

Implicit contracts that aren't enforced by the type system or documented in code. These need documentation and, where practical, `debug_assert!` guards.

### Interaction State Resolution Priority

`InteractionStates::resolve()` uses this priority:

```
disabled > pressed > hover > focused > idle
```

This is the single source of truth for all widget visual states. It's only documented in the resolver method itself — widget authors must know this rule. **Action**: Add a doc comment to the `InteractionStates` struct explaining the priority chain.

### Theme Captured at Construction

Widgets resolve theme colors in their constructor (`Button::new()`, etc.), not in `.build()`. Changing `ThemeContext::set_current()` after creating a widget doesn't retroactively update it. **Action**: Document this in the widget pattern section of CLAUDE.md.

### Thread-Local Ambient Theme Allocation

If `ThemeContext::set_current()` is never called, every `current_theme()` call allocates a fresh `Rc<FrostedTheme>`. Not a bug (widgets work), but wasteful. **Action**: Add a `debug_assert!` or one-time warning when ambient theme is missing.

### Slider Deferred Thumb Resolution

Slider stores `InteractionStates<ThumbVisuals>` and defers `.resolve()` to `build()` time. This means builder method order doesn't matter (`.pressed(true)` works before or after `.theme()`), but it's unique among widgets. **Action**: Document in slider module docs.

### ~~Linear sRGB Color Space~~ (Fixed)

~~All palette colors use `Color::from_linear_rgb()`.~~ Fixed: palette constants now use `Color::hex()` consistently. The `with_accent()` functions in all three themes were also fixed — they were passing linear `.r/.g/.b` fields to `Color::srgb()` (double-converting); now correctly use `Color::linear_rgb()` for linear-space arithmetic. Two tests (`accent_derivation_hue_consistency`, `with_accent_propagates_to_all_accent_fields`) that were silently broken by this bug now pass.

### Numeric Theme Values Unvalidated

All `f32` fields in theme structs (size, alpha, corner_radius, border_width, shadow_softness) accept any value including NaN, Infinity, and negatives. **Action**: Add `debug_assert!` guards in theme constructors for `size > 0.0`, `alpha in 0..=1`, `corner_radius >= 0.0`.

### Density Scale is Advisory

`Density::scale` is never auto-applied to widget dimensions. Widgets must manually multiply padding/gaps. **Action**: Document in Theme trait docs.

### InteractionFeedback May Be Unimplemented

A widget that only handles `Tint` and `None` will silently ignore `Scale`/`Ripple`/`Reveal`. **Action**: Document which feedback modes each widget supports.

### Color Fallback Chain Split Across Two Locations

`Option<Color>` fields in widget theme structs (e.g. `ButtonTheme::primary_background`) fall back to `ThemeColors` constants, but the fallback logic lives in widget code, not the theme. **Action**: Consider adding `resolve_or(default)` helpers on widget theme structs.

### Rc<dyn Theme> is Immutable

Themes are snapshot-on-create. Mutating the source data after wrapping in `Rc` doesn't propagate. **Action**: Document in ThemeContext docs.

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

### Short-term (test coverage)
4. Add golden tests for the 12 uncovered widgets
5. Add dark theme golden parity for existing widgets
6. Upgrade slider/number_input/color_picker smoke tests to behavioral
7. Document InteractionStates priority in code

### Medium-term (infrastructure)
8. Build event simulation test harness
9. Add keyboard navigation tests
10. Add integration test suite for multi-widget flows

### Long-term (quality)
11. Property-based testing for math-heavy code
12. `debug_assert!` guards on all theme numeric fields
13. DefaultTheme golden coverage
14. Performance benchmarks for virtualized list/table
