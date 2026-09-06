# Testing Audit & Hardening Plan

Audit performed 2026-03-15 against `main` (b816a58). Status updated 2026-09-06.

## Current State

| Category | Count | Notes |
|----------|-------|-------|
| Unit tests (src/) | 1095 | Behavioral coverage now includes number_input, list selection, text_input editing, color_picker round-trips |
| Golden image tests | 156 | Static snapshots; 18 dark and 7 high-contrast variants |
| Integration tests | 1 | `tests/clipboard_shortcuts.rs`: key events through widgets to the clipboard |
| Property-based / fuzz | 0 | — |
| Benchmarks | 2 | criterion: `benches/tree_view_bench.rs`, `benches/component_os_shell.rs` |

Every widget has at least one unit test, but most just verify `view.id()` compiles without panic — they don't assert behavior.

---

## Part 1: Bugs & Panic Vectors

### ~~P0: Rich Label Panic on Empty Spans~~ (Fixed)

~~`rich_label.rs:186` — `.into_iter().next().unwrap()` on a potentially empty vector.~~ Fixed: early return of empty `View` when `children.is_empty()` after filtering empty spans.

### ~~P0: Number Input Division by Zero~~ (Fixed)

~~`number_input` — when `step = 0.0`, the rounding logic produces NaN.~~ Fixed: `step()` setter clamps to `step.abs().max(f32::EPSILON)`. Test `step_never_zero` confirms.

### ~~P0: Slider Min >= Max~~ (Fixed)

~~`slider` — `normalize()` returns 0.0 when `max - min < f32::EPSILON`, but no validation prevents `min > max`.~~ Fixed: `debug_assert!(min < max)` in `range()` builder, swap if inverted in release. `normalize()` now guards against zero denominator with epsilon check.

---

## Part 2: Silent Failures

Lower severity than panics but cause confusing behavior.

| Widget | Issue | Suggested Fix | Status |
|--------|-------|---------------|--------|
| **button** | Empty label → empty key `""`, causing key collisions | Generate a unique fallback key (e.g. `__btn_{counter}`) | **Open** |
| **toast** | `action_label` without `on_action` → clickable dead button | Warn in debug, or don't render button without handler | **Open** |
| **dialog** | Child widgets read ambient `ThemeContext`, not parent theme | Document this; consider propagating theme context in `build()` | **Open** |
| **color_picker** | First drag on 0-width layout frame is silently ignored | Expected (no layout yet); document in widget docs | N/A |
| **scroll_view** | Content size 0 → invalid scrollbar thumb math | Guard against zero division in thumb size calculation | **Fixed** — both scrollbar builders return before the division when `max_scroll <= 0` |
| **progress** | `f32::NAN` → clamps to 0.0 silently | Acceptable; document the clamping behavior | N/A |

---

## Part 3: Hidden Invariants

Implicit contracts that aren't enforced by the type system or documented in code. For each invariant below, we prefer **eliminating the invariant through code changes** over documenting it. Documentation is a last resort for invariants inherent to the design.

### ~~Interaction State Resolution Priority — Doc only~~ (Done)

Doc comment added to `InteractionStates::resolve()` with the priority chain:

```
disabled > pressed > hover > focused > idle
```

### ~~Theme Captured at Construction~~ (Fixed)

All widgets now defer `from_theme()` / `ThemeColors::from_theme()` to `build()` time. Builder structs store `Option<*ThemeColors>` (set by `.theme()`) and fall back to `ThemeContext::current_theme()` in `build()`. The theme active at build time is always the one used.

### ~~Thread-Local Ambient Theme Allocation~~ (Fixed)

`DEFAULT_LIGHT` and `DEFAULT_DARK` thread-locals lazily cache the fallback themes. `current_theme()` and `current_dark()` use `cached_default_light()` / `cached_default_dark()` which allocate once per thread via `get_or_insert_with()`.

### ~~Slider Deferred Thumb Resolution — Doc only~~ (Done)

Now the standard widget pattern. Documented in slider module docs.

### ~~Linear sRGB Color Space~~ (Fixed)

Palette constants now use `Color::hex()` consistently. The `with_accent()` functions in all three themes were also fixed — they were passing linear `.r/.g/.b` fields to `Color::srgb()` (double-converting); now correctly use `Color::linear_rgb()` for linear-space arithmetic.

### ~~Numeric Theme Values Unvalidated~~ (Fixed)

`debug_validate()` methods added to 35+ widget theme structs using assertion macros (`assert_positive!`, `assert_non_negative!`, `assert_unit!`). Called from `from_theme()` snapshot methods in widgets.

### Density: Scale is Advisory, Min Target Size is Not

- **`scale`** — advisory, documented. Widgets apply it selectively. *(Doc done.)*

- **`min_target_size`** — **accessibility invariant** (WCAG 2.5.8 Target Size). **Status: Open.** The `Density` struct docs promise `debug_assert!` checks in widget `build()` methods, but these assertions have not been implemented in any widget. The docs and the code are inconsistent.

  **Action**: Either add the assertions or remove the claim from the docs.

### ~~InteractionFeedback May Be Unimplemented — Doc only~~ (Done)

Doc comment added to `InteractionFeedback` listing supported modes.

### Color Fallback Chain Split Across Two Locations

**Status: Partial.** `InteractionStates::resolve()` centralizes state resolution. Per-widget-theme `resolve()` methods (e.g. `ButtonTheme::resolve(&self, colors: &ThemeColors) -> ResolvedButtonTheme`) have not been added. Color fallback logic remains inline in widget `from_theme()` code.

**Action**: Add `resolve()` methods to widget theme structs to centralize fallback logic. Lower priority now that theme resolution is deferred to `build()` time — the inline fallback approach works correctly, it's just not DRY.

### ~~Rc<dyn Theme> is Immutable — Doc only~~ (Done)

Documented in `ThemeContext` struct docs under "Snapshot Semantics."

---

## Part 4: Golden Image Test Gaps

### Widgets with Zero Golden Tests

Originally 12 widgets. 7 now have coverage:

- [x] `checkbox` — covered via `hc_form_controls`
- [x] `radio` — covered via `hc_form_controls`
- [x] `toggle` — covered via `hc_form_controls`
- [x] `slider` — covered via `hc_inputs`
- [x] `text_input` — covered via `text_input_with_icons` (1 test)
- [ ] `number_input` — default, min/max, step, dark
- [x] `progress` — covered via `hc_tabs_progress`
- [x] `panel` — covered via `hc_panel`, `inspector_panel` variants
- [ ] `text_area` — empty, multiline, scrolled, dark
- [ ] `scroll_view` — content overflow, scrollbar visible, dark
- [ ] `rich_label` — styled spans, mixed weights, dark
- [ ] `image` — fit modes (cover, contain, fill)

### Dark Theme / High-Contrast Parity

25 dark/HC variant tests now exist (up from 8):

- **Dark variants (18):** checkbox, color_picker, dialog, drag, icons, list, menu_bar, menu, split, table, tabs, toast, toggle, tooltip, and others
- **High Contrast variants (7):** buttons, dialog, form_controls, inputs, menu, panel, tabs_progress

Still missing dark goldens for:
- [ ] button
- [ ] layout
- [ ] tree_view
- [ ] select

### Interactive States

10 interactive state tests now exist (up from 1):

- [x] `button_states` — default/hovered/pressed
- [x] `button_focused`, `button_danger_focused`
- [x] `checkbox_states`, `checkbox_focused`
- [x] `toggle_states`, `toggle_focused`
- [x] `chip_states`
- [x] `tabs_active_middle`
- [x] `inspector_state_tab`

Still missing:
- [ ] list item hover/selected
- [ ] slider thumb hover/pressed
- [ ] menu item hover/highlighted

### DefaultTheme Coverage

DefaultTheme still has zero golden tests.

---

## Part 5: Unit Test Quality

### Smoke Tests → Behavioral Tests

~450 tests still follow the smoke pattern. Priority widgets to upgrade:

- [x] **slider**: `normalize_works()` and `value_from_pointer_works()` with edge cases — done
- [x] **number_input**: step rounding, min/max clamping, NaN handling — done (`step_never_zero`, `format_value_nan`, `at_min_boundary`, `at_max_boundary`, `commit_clamps_to_range`)
- [x] **color_picker**: HSV↔RGB↔HSL round-trips — done and passing (`hsv_round_trip`, `hsl_round_trip`, `hsv_hsl_round_trip`)
- [x] **list**: SelectionState single/toggle/range — done (`selection_state_single`, `selection_state_toggle`, `selection_state_range`)
- [x] **text_input**: cursor movement, selection, undo/redo, submit — done
- [ ] **text_input**: IME composition state
- [ ] **scroll_view**: Assert scroll bounds calculation, overscroll clamping

### Event Handler Tests

Few tests verify that callbacks fire: `submit_callback` (text_input), `on_activate_is_stored_and_builds` (list), and `tests/clipboard_shortcuts.rs` do; the widgets below still lack one. Need a test harness that:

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

Menu, select, and overlay Escape dismissal have keyboard tests. Add for:

- [ ] Tab navigation between form widgets
- [ ] Arrow keys in radio groups
- [ ] Enter/Space activation on buttons, checkboxes, toggles
- [x] Escape to close dialogs, menus, selects — overlay resolver tests

---

## Part 6: Missing Test Infrastructure

### Integration Test Harness

No behavioral integration tests exist. Golden tests can verify visual output but cannot simulate user interactions.

Need a harness that:
- Creates a `ViewTree` with multiple widgets
- Simulates user interaction sequences
- Asserts final state

Use cases:
- [ ] Form with validation: fill fields → submit → verify validation messages
- [ ] Dialog lifecycle: open → interact → confirm/cancel → verify callback
- [ ] Menu bar: click title → navigate submenu → select item → verify action

### Property-Based Testing

No `proptest` or `quickcheck` dependency exists. Candidates:

- [ ] HSV↔RGB↔HSL round-trip (color_picker)
- [ ] Slider normalize/denormalize round-trip
- [ ] Text input cursor invariants (cursor ≤ text.len(), selection start ≤ end)
- [ ] Theme color contrast ratios (WCAG compliance for arbitrary themes)

---

## Execution Priority

### ~~Immediate (fix bugs)~~ Done
1. ~~Guard `rich_label` against empty spans panic~~ ✓
2. ~~Guard `number_input` against step=0 NaN~~ ✓
3. ~~Add `debug_assert!` for slider min < max~~ ✓

### Short-term (remaining invariant fixes)
4. ~~Cache fallback theme in thread-local~~ ✓
5. ~~Add `debug_validate()` to widget theme structs~~ ✓
6. Add `resolve()` methods to widget theme structs (color fallback centralization)
7. ~~Defer theme resolution to `build()` in all widgets~~ ✓
8. Add `debug_assert!` for `min_target_size` in widget `build()` methods (or fix the docs)
9. ~~Doc-only invariants~~ ✓
10. Fix silent failures: button empty key, toast dead action button (~~scroll_view zero-content division~~ ✓)

### Short-term (test coverage)
11. Add golden tests for the 5 remaining uncovered widgets
12. Add dark theme golden parity for button, layout, toast, tree_view, select
13. ~~Upgrade number_input/color_picker/list smoke tests to behavioral~~ ✓

### Medium-term (infrastructure)
14. Build event simulation test harness
15. Add keyboard navigation tests
16. Add integration test suite for multi-widget flows (`WidgetTestHarness` in `tests/golden/mod.rs` drives real trees; the form / dialog / menu-bar flows are unwritten)

### Long-term (quality)
17. Property-based testing for math-heavy code
18. DefaultTheme golden coverage
19. Performance benchmarks for virtualized list/table (criterion is wired; `tree_view` and `component_os_shell` benches exist)
