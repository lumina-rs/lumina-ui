# UX Patterns Guide

How features built with Lumina UI should **behave** — interaction models, event handling, state management, accessibility, and structural conventions. This is the behavioral counterpart to `DESIGN_GUIDE.md` (which covers how things look).

Every rule here exists because the wrong choice was made at least once.

---

## 1. Event Handling

### Use `on_click`, not `on_pointer_down`

Buttons, tabs, menu items, and any element where the user performs a discrete action must use `on_click()`. Never `on_pointer_down()` for these.

**Why:** `on_click` fires on pointer-up after a pointer-down on the same element. This lets users press, drag away, and release to cancel — standard across every OS and toolkit. `on_pointer_down` fires immediately on press with no escape hatch. It also means keyboard activation (Enter/Space on a focused button) won't work.

**When `on_pointer_down` is correct:**
- Drag initiation (canvas items, palette drag-to-canvas)
- Press-and-hold interactions (long press to reveal)
- Capturing pointer state before drag threshold is evaluated

```rust
// Correct: button action
widgets::button("Save").build().on_click(|| save())

// Correct: drag initiation
view.on_pointer_down(|e| { start_drag(e); EventResult::Consume })
```

### EventResult: Consume vs Propagate

- **Consume** when you handled the event and nothing else should react to it (button clicked, key handled, drag started).
- **Propagate** when the event isn't relevant to this handler (unrecognized key, event outside your concern).

Never consume events you didn't handle — it silently breaks parent handlers.

---

## 2. Save Models

There are two valid save models. Pick one per context; never mix them.

### Model A: Apply Immediately (no save button)

Changes take effect as the user makes them. No Save/Cancel buttons. Closing the UI is not destructive.

**Use for:** settings that are cheap to change and easy to undo (theme switching, toggle preferences, canvas grid visibility).

**Example:** macOS System Settings, VS Code settings.

### Model B: Explicit Save/Cancel with Snapshot

Changes are previewed live but not persisted until the user explicitly saves. Cancel reverts to the state when the dialog opened.

**Use for:** settings that write to disk, affect project state, or are tedious to undo manually.

**Implementation pattern:**
1. Snapshot current state when the dialog opens.
2. Signal changes apply immediately (live preview).
3. **Save** persists to disk and closes.
4. **Cancel** reverts all signals to the snapshot and closes.
5. **Any other close path** (Escape, click outside, keyboard shortcut) acts as Cancel.

```rust
// On open
self.open_snapshot.set(Some(self.to_settings()));

// On Cancel / close
if let Some(snapshot) = self.open_snapshot.get() {
    self.apply_settings(&snapshot);
}
self.visible.set(false);
```

### What's never valid

- **Save on close with no cancel path.** If the user can't undo, they need an explicit choice.
- **"Done" as the only button.** "Done" is ambiguous — does it save or just close? Use "Save" when persisting, "Close" when not.
- **Persisting on every signal change.** Disk I/O on every keystroke is wasteful and makes cancel impossible.

---

## 3. Dialogs and Modals

### Every modal needs a cancel path

If a modal changes state, the user must be able to back out. This means:
- A visible Cancel button (or Close/X for non-destructive modals).
- Escape key dismisses (`Modal` handles this automatically when `dismiss_on_escape` is enabled).
- Clicking outside dismisses (`Modal` handles this automatically when `dismiss_on_outside` is enabled).
- **Wire `Modal::on_cancel(...)`** (or `on_dismiss(...)`) to the same cancel/revert handler as the Cancel button whenever the modal mutates live state — otherwise Escape and outside-click leave previewed changes applied.
- **Guard outside-click on explicit Save/Cancel forms:** For multi-field editing dialogs like Preferences, set `.dismiss_on_outside(false)` so a stray click outside the card never discards unsaved edits silently (Escape and Cancel still revert cleanly).
- **Guard app-level shortcuts behind open modals:** Any app-global shortcut handler (delete, undo, duplicate, refresh, theme toggle, pan-hold `Space`, canvas overlay stepping) must check whether a modal is currently open before acting on the background workspace.
- **Focus & submit in modals:** If a modal has a primary text or filter input (e.g. a shortcut directory search bar or connection address), call `.request_focus()` on open, wire `.on_submit` / `Enter`-to-confirm on the form, and let `Escape` clear a non-empty filter before dismissing the modal.
- **Prefer `dialog_shell(title, body)`** for custom modals — it provides `flex_shrink(0.0)` header/dividers/footer chrome, density-scaled dimensions, bounded body containment, and theme-ordered Cancel/Confirm buttons automatically.

### Destructive actions & confirmation

- **Variant proportionality:** A bulk destructive action must never look calmer than a single-item destructive action beside it (e.g. never render `"Discard All"` as neutral `Ghost` next to `"Discard Draft"` as `Danger`).
- **Confirm multi-field wipes and irreversible deletes:** Any single-click control that clears accumulated user work (`Reset`, `Reset All`, `Delete`, `Discard All`) must either open a confirmation dialog or use an inline two-step guard (`Reset` → `Confirm Reset` in `Danger` + `Cancel`) that works identically on desktop and web.
- **State what Restore/Cancel does to saved files:** Recovery and Version History dialogs must tell the user explicitly whether restoring mutates the saved file on disk immediately or loads as unsaved changes until `Save`.

### Dialog structure

```
+-- Header (title, optional close button) ---------------------+
|  Separator (1px, flex_shrink(0.0))                           |
+-- Body ------------------------------------------------------+
|  Content (flex_grow(1.0), min_height(0.0), scroll_view.fill) |
+-- Separator (1px, flex_shrink(0.0)) -------------------------+
+-- Footer (optional destructive left, Cancel + Primary right) +
```

- **Title** is a noun or noun phrase ("Preferences", "Export Settings"), not a verb.
- **Primary action** (Save, Export, Confirm) is a Primary button, placed trailing (bottom-right of the footer).
- **Cancel** is a Ghost button, placed immediately before the primary action in the footer.
- **Destructive or reset actions** (Delete, Reset All) go on the leading (left) side of the footer, separated from the primary flow by a spacer.
- **Chrome stays unshrunk:** Header, 1px separators, and footer MUST set `.flex_shrink(0.0)` so growing/scrollable bodies never collapse them.

### Fixed layout, not resizable

Preference dialogs, confirmation dialogs, and settings panels use fixed dimensions scaled by theme density. Don't use `split_view` for fixed navigation — it implies resizability that adds complexity for zero benefit. Use `columns(...)` (which defaults to `AlignItems::Stretch`) with a fixed-width sidebar.

```rust
// Wrong: resizable divider for 3 static items
split_view(sidebar, content).ratio(&signal).build()

// Right: fixed sidebar stretched to fill dialog body height
columns([sidebar, Divider::vertical().build(), content])
    .gap(Space::Px(0.0))
    .build()
    .with_style(|s| s.flex_grow(1.0).min_height(0.0).width_percent(100.0))
```

### Scale with density

Dialog dimensions must respect the theme's density scale. A 600x480 dialog at Compact density should grow proportionally at Large/ExtraLarge.

```rust
let density = theme.density().scale;
let dialog_w = (600.0 * density).round();
let dialog_h = (480.0 * density).round();
```

---

## 4. Widget Selection

### Choose the right widget for the structure

| Content | Widget | Not this |
|---------|--------|----------|
| 3-5 fixed navigation items | `hstack`/`vstack` with click handlers | `split_view`, `tabs` |
| Resizable panes with meaningful content on both sides | `split_view` | Fixed-width hstack |
| Scrollable list of items | `scroll_view` wrapping a `vstack` | `overflow(Hidden)` (clips without scroll) |
| User text entry | `text_input` | Raw view with key handlers |
| On/off toggle | `toggle` | Checkbox (use for multi-select) |
| Choose one from 3-7 options | `select` dropdown | Radio group (use for always-visible choices) |
| Choose one from 2-3 always-visible options | Radio group | Select (overkill, hides options) |

### Don't ship non-functional UI

If a feature isn't implemented, don't render its UI. A search bar that doesn't filter is worse than no search bar — it looks broken, not incomplete. Keep the TODO in code comments or the implementation plan, not in the rendered interface.

```rust
// Wrong: renders UI that does nothing
let search = text_input(&self.search).placeholder("Search...").build();

// Right: add it when the filtering logic exists
// TODO: search/filter (§1.7 in IMPLEMENTATION_PLAN.md)
```

---

## 5. Input Control Ergonomics

### Direct manipulation is the primary interaction

Every input control must support the most direct way a user would want to set a value. Auxiliary affordances (steppers, sliders, pickers) are secondary — they assist, not gatekeep.

| Control | Primary interaction | Secondary affordance |
|---------|-------------------|---------------------|
| Number input | Type a value | Arrow keys, chevron steppers |
| Color input | Type a hex code | Color picker, swatches |
| Text input | Type text | (none needed) |
| Slider | Drag the thumb | Click the track, arrow keys |

**The original `number_input` got this backwards.** It had +/- stepper buttons as the only way to change values, with a read-only display in the middle (`pointer_events(false)`). Want to go from 1 to 99? Click + ninety-eight times. The value couldn't be clicked, selected, or typed into. It was visually themed correctly but fundamentally unusable.

### Design test: the 1-to-99 test

For any numeric or value-selection control, ask: "How does a user go from the minimum to a specific value near the maximum?" If the answer involves more than a few interactions, the control needs direct text entry.

The same question asked of a whole screen rather than one control is section 11.

### Number inputs are text fields with stepper affordance

The correct layout for a number input is: an editable text field with a compact trailing stepper (stacked chevrons). Not flanking +/- buttons with a read-only label between them.

```
Wrong: [ − ]  42.00  [ + ]     ← calculator layout, no direct entry
Right: [ 42.00        ▲▼ ]     ← text field with stepper
```

On focus, select all text so the user can immediately type a replacement value. Enter commits, Escape cancels. Arrow keys increment/decrement. The stepper buttons are for fine adjustment, not primary input.

### Don't stretch narrow-data controls

Number inputs, date fields, and other controls with bounded content should have a sensible default width, not `width_percent(100.0)`. A grid spacing input showing "8" doesn't need 400 pixels. The parent layout constrains overall width; the control should size to its content class.

---

## 6. Scrolling and Overflow

### Content that might overflow must scroll

If a container has bounded height and variable content, wrap the content in `scroll_view`. `overflow(Hidden)` clips without scrolling — content below the fold becomes unreachable.

This is especially important for:
- Dialog content panels (content grows with density)
- Inspector property lists
- Any vstack inside a fixed-height container

```rust
// Wrong: clips content
let panel = vstack(items).build()
    .with_style(|s| s.overflow(Overflow::Hidden));

// Right: scrollable, filling its bounded parent automatically
let panel = scroll_view(vstack(items).build())
    .key_prefix("panel-scroll")
    .build();
```

`scroll_view` fills its parent automatically when no explicit `.viewport_height(...)` is given (pass `.fill()` only to override a `ScrollController` configured with a fixed viewport size). Ensure the parent container bounds the scroller with `.flex_grow(1.0).min_width(0.0).min_height(0.0).overflow(Overflow::Hidden)`, and keep sticky headers or search bars as `.flex_shrink(0.0)` siblings above the `scroll_view`.

By default, `scroll_view` uses `ScrollbarGutter::Auto`: auto-hiding scrollbars (`auto_hide: true`) float over the viewport edge with zero layout inset so centered cards and sticky headers align cleanly, while persistently visible scrollbars (`auto_hide: false`, such as Vista, Aqua, Win11, HighContrast, or `controller.set_auto_hide(false)`) reserve a dedicated trailing rail. Override explicitly with `.scrollbar_gutter(ScrollbarGutter::Stable)`, `StableBothEdges`, or `Overlay` when a surface needs fixed layout space regardless of theme.

### Scroll-linked visuals: state on the signal, style on the timeline

A caption that fades in as its section enters, a hero that recedes as the page scrolls past it, a dot navigation that fills with page progress — any visual tied to scroll position is a **scroll timeline**, evaluated by the engine after layout, not a signal read in `build`. Reading the scroll signal in a build closure rebuilds the whole tree on every moving tick and styles the frame with the previous frame's offset.

```rust
// Wrong: rebuilds at 240 Hz during a fling, one frame behind the content
let t = (scroll.offset() / 300.0).clamp(0.0, 1.0);
let caption = label("Two screens.").build()
    .with_style(|s| s.subtree_opacity(t));

// Right: declared once, evaluated at paint time, exact for the painted offset
let caption = label("Two screens.").build()
    .scroll_timeline(ScrollTimeline::view(ViewRange::Entry).range(0.0, 0.6))
    .scroll_keyframes([
        (0.0, StyleOverride::new().subtree_opacity(0.0).translation(0.0, 32.0)),
        (1.0, StyleOverride::new()),
    ]);
```

`ScrollTimeline::scroll()` measures the container's own progress (`ScrollSource::Root` for the page); `ScrollTimeline::view(range)` measures the element's passage through the viewport (`Entry`, `Exit`, `Cover`, `Contain`), with `.inset()` for a bar that hides part of the viewport and `.range()` to remap a slice of the passage to 0..1. Fade with `subtree_opacity`, which reaches text and descendants; `opacity` dims only the background.

The scroll signal remains right for logic that changes *what is built* as the user scrolls — loading the next page, swapping a section's content. That is state; the timeline is style.

---

## 7. Keyboard Navigation

### Arrow keys for linear navigation

Any list of items that the user navigates (sidebar categories, tree nodes, list items) must support arrow key navigation:

- **Up/Down** (or Left/Right for horizontal layouts) to move between items.
- Movement wraps or clamps at boundaries (don't silently do nothing).
- The active item updates immediately — no confirmation step needed.

```rust
.on_key_down({
    let selected = signal.clone();
    move |e: &KeyEvent| {
        let Some(key) = e.key() else {
            return EventResult::Propagate;
        };
        match key {
            Key::Down => { /* advance */ EventResult::Consume }
            Key::Up => { /* retreat */ EventResult::Consume }
            _ => EventResult::Propagate,
        }
    }
})
```

### Tab for focus movement

Don't override Tab for navigation within a component. Tab moves focus between components (text inputs, buttons, controls). Arrow keys navigate within a component (list items, tabs, menu items).

---

### What floats above the page is still reachable

A control drawn in an overlay must be reachable without a pointer, in one of two ways.

| Overlay | How the keyboard reaches it |
|---|---|
| A modal, or a popover built with `.trap_focus(true)` | It takes every key: Tab stays inside until it closes, then focus returns to the control that held it before the overlay opened (or the trigger) |
| A popover or presentation that does not trap focus | Tab passes through it right after the control that opened it; closing while focus is inside returns focus to the prior control or trigger |
| A toast | Tab reaches its buttons after the window's other controls; F6 jumps to the newest toast and back (`ToastHost::focus_shortcut` changes or removes the key); Escape dismisses the toast that has focus |
| A tooltip, or a menu driven from its trigger | Not a stop: it holds nothing that is not reachable from its trigger |

A toast does not expire while someone is attending to it: with the pointer over a toast, or
keyboard focus on one, every toast's timer is paused, and each runs on afterwards with the time
it had left. A toast's focus never strands either: when the focused toast goes, focus returns to
where F6 took it from, and otherwise the next Tab starts from the window's first control. A modal still cuts off
everything beneath it, a toast included, until it closes.

## 8. Accessibility

### Minimum requirements for every interactive element

Every interactive view needs:
1. **`role()`** — what kind of element it is.
2. **`label()`** — what it represents, as text a screen reader would speak.

| Element | Role | Label |
|---------|------|-------|
| Modal/dialog container | `Role::Dialog` | Dialog title ("Preferences") |
| Navigation sidebar | `Role::Navigation` | Purpose ("Settings categories") |
| Tab/category item | `Role::Tab` | Tab name ("Appearance"); name the `Role::TabList` with `tabs(...).label(...)` |
| Tab content area | `Role::TabPanel` | Active tab name |
| Button | Set by `widgets::button` | Set by button label |
| Toggle / Checkbox / RadioButton | Set by widget | Inline caption, or `.a11y_label(...)` when the visual caption sits in a separate column |
| Select / Slider / NumberInput / TextInput / TextArea / RadioGroup | Set by widget | `.label(...)` on the builder (reaches the inner control even when validation wraps it), or `field(...)` / `form().field(...)` |

Widgets from `lumina-ui` set their own roles, and controls with inline captions (`button`, `toggle`, `checkbox`, `radio_button`) publish that caption automatically. Controls without an inline caption (`select`, `slider`, `number_input`, `text_input`, `text_area`, `radio_group`, `tabs`) or captionless switches/checkboxes in two-column settings rows MUST pass `.label(...)` or `.a11y_label(...)` (or be wrapped in `field(...)` / `form().field(...)`) so screen readers announce what the control affects rather than `"Select"` or an empty switch. You only need to attach `role()` manually for **custom interactive views** — containers with click handlers, category sidebars, custom controls.

### A role without its state is half a control

A role says what a control *is*; the state says what it currently *says*. A screen reader announces a checkbox that is never checked, a slider at no position, and a text field with no text unless the view carries its state too. Every control the widget set ships now publishes its own, and a new one must:

| What the control holds | What it publishes | Controls |
|---|---|---|
| An independent on/off | `a11y_checked` | checkbox, toggle, radio (platforms read a radio's choice from the toggled property), checkable menu item, chip, toolbar toggle |
| One of a set being current | `a11y_selected` | tab, list row, tree item, table row, menu item |
| A section being open | `a11y_expanded` | disclosure group, select trigger, menu bar title, submenu row, colour well |
| Text it holds | `a11y_value` | text input, text area, number input, select (the chosen option), colour well (the hex) |
| A position in a range | `a11y_number(value, min..=max)` | slider, progress bar, number input, split divider, colour-picker bars |

Two of these are derived, not declared: an `on_ime` handler is what makes a view **editable** (it is the channel a screen reader's SetValue arrives on), and an `ime_content` declaration is what makes it **multiline** or a **password**. A password field publishes no value at all — the accessibility bus is readable by any process that can reach it.

A field's own text is its *value*, never its name. A control that names itself after its contents has no name, and reads as its contents twice over.

### A value control must be operable from the keyboard

A control that answers only the pointer cannot be used without one (WCAG 2.1.1), and the keyboard is also the channel a screen reader's Increment and Decrement ride — so keyboard support is what makes a control operable by assistive technology, with nothing else to wire.

| Keys | What they do |
|---|---|
| Arrows | One step (the control's own `step`, or a hundredth of its range when it declares none) |
| PageUp / PageDown | The coarse adjustment: a tenth of the range, never less than one step |
| Home / End | The ends of the range — except on a control that also edits text, where focus starts an edit and they belong to the caret |

`slider`, `number_input` and `xy_pad` follow this. A new value control must, and must take focus (`focusable(!disabled)` — an interactive style alone lets Tab land on a *disabled* control).

### A press must have something to move, and say so before it happens

A pointer capture is a claim on the whole gesture. Taking one when there is nothing to move — a photograph already fitted to its pane, a divider with no room either side — gives the reader a drag that does nothing and no way to tell why. Gate the capture on the state that makes the drag meaningful, and let the cursor say which case they are in: `Grab` when there is something to pull, `Grabbing` while it is held (`pressed_style(StyleOverride::new().cursor(..))`), and the default cursor when there is not.

The same applies to the affordance before the press: a tile that opens something takes `CursorStyle::Pointer`, and a pane that accepts a dropped file shows it while the drag is over the window — a signal written and never read is not an affordance.

### An interactive view that cannot be named should not be buildable

`text_input`'s trailing icon takes its name with its handler (`on_trailing_icon("Clear", …)`) because the alternative is an unnamed button. Prefer an API that asks for the name over one that lets a caller forget it.

### Labels describe function, not appearance

```rust
// Wrong
.label("blue rectangle")

// Right
.label("Color scheme selector")
```

---

## 9. Form Layout

### Label + control rows

Use a consistent layout for labeled form controls:

```rust
fn pref_row(label_text: &str, control: View, ...) -> View {
    hstack(vec![
        label(label_text).build()
            .with_style(|s| s.min_width(120.0).flex_shrink(0.0)),
        control.with_style(|s| s.flex_grow(1.0)),
    ])
    .build()
    .with_style(|s| s.width_percent(100.0).align(AlignItems::Center))
}
```

Key rules:
- Labels use `min_width` + `flex_shrink(0)`, not fixed `width`. This prevents clipping at larger densities or with longer text.
- Controls use `flex_grow(1.0)` to fill remaining space.
- Vertically center-align so labels and controls line up regardless of height differences.
- Group related controls under section headings with consistent spacing.

### Section headings

```rust
fn section_heading(text: &str, color: Color) -> View {
    label(text)
        .typography(TextTier::Label)
        .color(color)
        .weight(FontWeight::SemiBold)
        .build()
        .with_style(|s| s.padding_top(Space::Sm))
}
```

Use section headings to group related controls (e.g., "Appearance", "Canvas", "Projects" in a preferences panel). Don't use them for single items.

---

## 10. State Deduplication

### Single source of truth for enum-index mappings

When an enum maps to a select widget index, put the conversion on the enum itself:

```rust
impl SchemePreference {
    pub fn to_index(&self) -> usize { ... }
    pub fn from_index(idx: usize) -> Self { ... }
}
```

Never duplicate this mapping in `new()`, `to_settings()`, and `apply_settings()` separately. If you add a variant, you should only need to update one place.

---

## 11. Screens, Not Just Controls

Sections 1–10 are about controls. A screen can be built entirely from correct controls and still trap the person using it, because the thing that went missing belongs to no control: the way out, the title, the chrome for the state you are *in* rather than the state you started in.

### The exit test

**For every state the app can enter, name the pointer-only way out before building the way in.**

A detail view, a full-screen editor, a wizard step, a zoomed canvas — anything the app *goes to* rather than *opens over* — needs an exit a person can click. `Escape` is not an exit: it is a shortcut for one. Plenty of people drive an application with the mouse alone and never learn a key they were not shown.

This is the 1-to-99 test asked of a screen: not "can I reach this value" but "can I reach this state, and get back out of it".

### Plan chrome per state, not per app

Write chrome as a table with one row per state, not a section per region. Rows are the states the app can be in; columns are the regions of chrome. **Empty cells are the bug.**

| | leading | centre | trailing |
|---|---|---|---|
| **library** | Open…, Folder…, sort | — | count, Info |
| **detail** | back, name of the photograph | — | prev, next, zoom, Fit, Info |

A section called "Chrome" gets written once, describing the chrome you can picture — which is the one on the first screen. The chrome of every later state then belongs to no section, so nobody writes it, and the first screen's controls stay on screen describing a pane that is no longer there.

### Give every capability a reach row

For each thing the app can do, fill in every input a user might have. A blank cell is either a bug or a decision that has to be written down.

| capability | pointer | keyboard | touch |
|---|---|---|---|
| zoom | −, +, Fit, double-click, Ctrl+wheel | `+` `-` `0` `1` | pinch |
| leave the detail view | back button | Escape | back gesture |

Capabilities tend to get documented where they were *architecturally interesting* rather than where they were *reachable*. A plan with an exhaustive keyboard table and no pointer table will ship an app whose mouse support is whatever happened to be fun to build.

### A control must act on something the reader can see

A control that orders, filters, or groups by an attribute the view does not display is unreadable: the user clicks it, the content rearranges, and nothing on screen explains why. They cannot tell a working control from a broken one.

Before shipping any sort, filter, or group control, name the pixels that change when it changes. If the answer is "the order, and nothing else", either show the attribute or drop the control.

The image viewer had this exactly backwards: a sort-by-name dropdown over a grid of untitled square crops. The fix was the captions, not the dropdown — the plan had specified them and they were never built.

The related trap is the **bare trigger**. A `select` shows its current *value*, so a toolbar dropdown reading "Name" names neither the axis nor the action. Precede it with the axis ("Sort"), or give it a leading icon that means the axis — but check what the icon actually draws first: `sort_asc`/`sort_desc` in this crate are column-header direction arrows, and a chevron next to a select's own chevron reads as two controls, not one.

And **make the option labels unambiguous against the rest of the app**. "Size" is wrong here because the info panel distinguishes a photograph's pixel count from its size on disk; the option is "Pixels".

### A control in chrome wears the chrome's grammar

A toolbar has one rhythm: every item the same height, on the same line, with the same distance between neighbours, and nothing louder than the action it performs. A widget dropped into a bar in its *form* dress breaks all four at once. The image viewer's sort control was a `select` in its field form between text buttons: 36px tall and bordered beside 32px quiet buttons, held open to the menu's minimum width for a one-word value, with a `label("Sort")` view beside it that carried no button padding and a different text tier, so it sat 2px from the trigger while the buttons sat 16px from each other, on a baseline of its own.

Nothing in the design guide was violated line by line. The tiers were right, the tokens were semantic, the spacing came from the scale. What was wrong was the *grammar*: a form field in a toolbar, a paragraph label in a row of buttons. So, in a bar:

- **Words are `ToolbarItem::label`**, not a `Custom(label(..))`. The item carries the bar's padding and text tier, so it keeps a button's distance and a button's baseline.
- **The bar's name is `ToolbarItem::title`**, not a `Custom` label with `flex_grow`. The bar wraps every item in a content-sized slot so it can measure what to fold, and an ellipsized label's min-content width is nothing: a custom title lays out 0px wide with the bar half empty. A title is the bar's free space, laid out the way a `Spacer` is, and it truncates before any control gives way.
- **A select is `select(..).in_toolbar()`** (or **`select(..).in_status_bar()`** in a status bar), which dresses the trigger as one more item in the bar: the bar's height, padding, radius and hover, no border or fill, as wide as its value.
- **Mutually exclusive mode pickers are `segmented_control`** (or **`ToolbarItem::segmented(...)`** inside a `Toolbar`, which keeps it vertically centered at toolbar density and folds it into a checked submenu inside `⋯` on overflow), not a hand-rolled row of `Secondary`/`Ghost` buttons. `segmented_control` (and `segmented_control_controlled`) provides a shared track, uniform height, `Role::RadioButton`, `a11y_checked`, roving `tab_index`, arrow-key navigation, optional per-segment `.icons(...)`, and `.icon_only(true)` mode (which hides visual text while preserving the option strings as AccessKit labels and automatic delay-grouped hover tooltips) out of the box. In dense inspectors and toolbars, wrap the panel or bar in `with_control_size(ControlSize::Small, || ...)` so sibling controls (`button`, `select`, `text_input`, `number_input`, `segmented_control`, `icon_button`, `menu_button`, `checkbox`, `toggle`, `radio_group`, `tabs`, `slider`, `chip`, `color_swatch`) scale together and share exact row heights.
- **Keyed inspector and panel widget state lives in `StateStore` (or `component_state()`).** Hold a `StateStore` on pane state (calling `store.scope(&selected_id)` when the inspected subject changes) or call `component_state()` inside a `component(...)` closure rather than hand-rolling `HashMap` caches or fixed-size swatch/number arrays. `StateStore` preserves cursor position, undo history, active number edits/scrubbing, popover open flags, and color-picker hue across reactive rebuilds while letting callers choose between model-synced (`text`, `number`, `select`, `swatch`, `synced_bool`, `synced_f32`), external-change-only (`text_on_external_change`), and draft-seeded (`text_draft`, `number_draft`, `swatch_draft`) semantics per field.
- **The first word sits on the content column.** `toolbar(..).content_inset(pad)` aligns the *text* with content padded by `pad`, not the highlight pill.
- **If the bar needs a widget that has no toolbar form, that is the missing primitive.** Building it from `Custom` and a `Style` is how the four breaks above happen; add the form to the widget, so the next bar gets it for free.

The test that catches this is the one the guide already names: put the bar on screen and look at it — and keep a visual test of it (`toolbar_text_and_select` in `tests/visual/toolbars.rs`), because a bar of icons will never show the rhythm a bar of words breaks.

### Global commands belong to the app, not to a pane

A key handler on a view runs while focus is on that view or anywhere inside it: keys bubble from the focused view through its ancestors until one consumes them. So a pane's arrows and Enter keep working after the user clicks a tile in it. They stop the moment focus leaves the pane — the user clicks the toolbar, a sidebar, a field in another panel. A command that is supposed to work *anywhere* must therefore be registered with [`AppBuilder::shortcut`](APP_RUNNER.md), not bound to whichever pane happened to own it when it was written.

The runner suppresses an app-level `Escape` that the tree already consumed, and "the tree" includes every ancestor the key bubbled through, so a view with its own meaning for `Escape` still wins; every other key fires both. Register a key on the app **or** on a pane, not both.

Because a key reaches ancestors, a handler owes them two things:

- **Consume only what you acted on.** A list whose Escape clears a selection propagates Escape when nothing is selected, so the app's back still runs; a pane whose Enter opens a selection propagates Enter without one, so a focused child's Space and Enter still activate it. Space and Enter that nothing consumed activate the focused view afterwards, so an ancestor that claims them pre-empts the control the user is on.
- **Own what you give meaning to.** A text field consumes the key that typed a character even though the character arrives separately, so typing "d" never fires a pane's `d` shortcut. A list or grid that navigates by arrows turns its scroll viewport's keyboard scrolling off (`keyboard_scroll(false)`), or a focused row's arrows scroll the viewport on their way up.

The same holds for the pointer. A click, a press and a drop reach the nearest ancestor that handles them, so a label, a tooltip trigger or a hover-styled box inside a clickable row never takes the row's click; there is no need to wrap children in `pointer_events(false)` or to put the same `on_click` on a control and its row.

---

## 12. Tooltips, Microcopy & Surface Contrast

### When a tooltip is required

Tooltips are not optional polish — they carry discoverability in dense UIs. Attach a `Tooltip` (or `icon_button`, which attaches one from its label) whenever a control falls into any of these five categories:

1. **Icon-only or symbol buttons** (`×`, `↺`, `+`, eye/lock icons, sidebar toggles).
2. **Compact or abbreviated triggers and badges** (`C`/`R`/`E`, `N×`, `Push ↑3 (2)`, `Auto: On`).
3. **Disabled buttons where the reason is non-obvious** — explain what precondition unlocks the action.
4. **Truncated text** (`.truncate()` on file paths, run titles, or error summaries) — hover must reveal the full string.
5. **Controls backed by a keyboard shortcut** — surface the live platform-formatted shortcut via `Tooltip::shortcut(shortcut.display())` or `ActionRegistry`, never a hardcoded `"⌘R"` or `"Alt+S"` literal.

`Tooltip::build()` preserves the trigger's explicit `.key(...)` automatically, replaces an existing `Tooltip` registration in place (so wrapping an `icon_button` or `menu_button` in `Tooltip` overrides its built-in label tooltip cleanly without needing `.no_tooltip()`), and wraps non-tooltip overlays (`Dropdown`, `Popover`) so both survive; when tooltipped views are nested (e.g. an `icon_button` inside a tooltipped row), only the innermost hovered tooltip activates. For simple shortcut or placement overrides on an `icon_button`, prefer `.shortcut(...)`, `.shortcut_hint(...)`, and `.tooltip_placement(...)` directly on `IconButton`. Avoid `.fill_width()` (`width: 100%`) on a tooltipped child inside an `hstack` with siblings — use `.flex_grow(1.0)` instead so siblings share the row.

### Microcopy, formatting & terminology

- **One canonical term per concept:** Pick a single user-facing term across the whole app (e.g. `"Per Side"` everywhere rather than mixing `"Individual"` and `"Per Edge"`; `"Customize in Project"` rather than Git jargon `"Fork"`).
- **Selectable static copy:** Error messages, IDs, digests, file paths, and rendered documentation that users may need to copy should opt into `.selectable(true)` on `label(...)`, `rich_label(...)`, or `markdown(...)` instead of misusing a `text_input` — selectable static text keeps `Role::StaticText` (never summoning a soft keyboard on mobile), draws the active theme's selection fill, and supports drag, word/line multi-click, and `Cmd/Ctrl+A` / `Cmd/Ctrl+C` with zero state boilerplate.
- **No implementation leaks in UI copy:** Never surface raw Rust `{e:?}` debug output, internal struct field paths, internal jargon (`pole`, `slot`, `leaf text`), or literal Markdown backticks inside plain `label(...)` views.
- **Local time + relative age:** Format user-facing timestamps in the user's local timezone paired with concise relative age (`"5m ago"`, `"2h ago"`), never raw UTC unless the domain specifically requires UTC.
- **Units, ranges & truthful readouts:** Label numeric inputs with their unit or range (`px`, `%`, `ms`, `0.0–1.0`), pluralize counts accurately, and never render hardcoded placeholder metrics or summary KPIs that contradict their own detail lists.

### Dynamic backing-surface contrast

`theme.colors().text_secondary` is calibrated against the theme's own chrome surfaces (`background`/`surface`), **not** against arbitrary user-colored or dynamic surfaces (such as a light canvas pasteboard rendered inside a dark studio shell). Whenever text or pills float over a surface whose luminance can diverge from the ambient chrome, resolve ink against the **actual backing color** using `accessible_ink(color, backing, 4.5)` (or `tinted_surface(...)`) rather than reading raw chrome text tokens.

### Preferences & session layout persistence

- **Never keep unwired settings:** If a field is persisted in settings, either wire it visibly or remove it — never expose a dead toggle or carry dead config fields.
- **Persist workspace geometry automatically:** Remember window size/maximized state and split-pane ratios on close (clamped safely on load) and provide a `Reset Panel Layout` action; keep explicit Preferences focused on user-level defaults (directories, signing IDs, interaction timings, behavior toggles).

---

## 13. Checklist

Before considering a feature complete, verify:

- [ ] All buttons/tabs use `on_click`, not `on_pointer_down`
- [ ] Save model is consistent (no hybrid save/close ambiguity)
- [ ] Cancel path exists and reverts state
- [ ] Content that can overflow is scrollable
- [ ] Dimensions scale with theme density
- [ ] Arrow key navigation works for lists/tabs
- [ ] All custom interactive views have `role()`, `label()`, `focusable(true)`, `focused_style(...)`, and live `a11y_selected`/`a11y_expanded`/`a11y_checked` state
- [ ] No non-functional UI or unwired settings are rendered
- [ ] Enum-index mappings have a single source of truth
- [ ] Every state the app can enter has a pointer-only way out
- [ ] Chrome describes the state that is showing, not the one the app started in
- [ ] Every capability has a pointer path and a keyboard path, or a written reason it does not
- [ ] Commands documented as working "anywhere" are app shortcuts, not pane key handlers
- [ ] Every sort/filter/group control acts on an attribute the view actually displays
- [ ] Dropdown triggers name their axis, not just their current value
- [ ] App-level global shortcuts are guarded when any modal is open and formatted via `Shortcut::display()` (never hardcoded `"⌘"`/`"Alt+"`)
- [ ] Icon-only buttons, cryptic badges, truncated labels, and shortcut-backed controls carry tooltips
- [ ] Destructive actions use proportional `Danger` styling and confirm multi-field wipes or deletes
- [ ] Filterable/form modals `.request_focus()` their primary input, clear filters on first `Esc`, and wire `Enter` / `.on_submit`
- [ ] Text and pills over dynamic/user-colored surfaces resolve contrast against the actual backing color
- [ ] Mutually exclusive option bars use `segmented_control` (with `ControlSize::Small` in dense inspectors/toolbars)
- [ ] Every state change that alters layout passes the continuity test ([Design Guide §7](DESIGN_GUIDE.md#7-motion-has-personality)): every region it moves is listed, and each moves on one spring or is instant with a written reason
