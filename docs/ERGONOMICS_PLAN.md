# Lumina UI Ergonomics Plan

Building a Lumina app should feel like building a SwiftUI app: declare your views, bind your state, run. Today the `widgets_demo` is 1,539 lines — roughly 400 of those (26%) are framework ceremony that every app must copy-paste. The widget-building code that remains still carries per-line boilerplate (`.theme()`, `.build()`, click handler plumbing) that compounds into real friction.

This plan eliminates that friction in three tiers, ordered by impact.

---

## Tier 1: App Scaffold & Reactivity

The highest-impact changes. These remove ~300 lines of ceremony from every Lumina app.

### 1.1 App Runner ✅

**Problem.** Every Lumina app manually implements `ApplicationHandler`, creates a window, initializes a renderer, ticks animations, manages frame presentation, converts `wgpu::Color`, and calls `request_redraw()`. The `widgets_demo` spends 190 lines on this — identical boilerplate in every app.

**SwiftUI equivalent:**
```swift
@main struct MyApp: App {
    var body: some Scene { WindowGroup { ContentView() } }
}
```

**Target API:**
```rust
fn main() {
    lumina_ui::app("My App")
        .size(900, 700)
        .min_size(600, 400)
        .build(|cx| my_ui(cx))
        .run();
}
```

Or for apps that need more control (theme switching, inspector, devtools):

```rust
fn main() {
    lumina_ui::app("Widgets Demo")
        .size(900, 700)
        .on_setup(|cx| {
            // Load icons, configure devtools, etc.
            cx.load_widget_icons();
        })
        .build(|cx| build_ui(cx))
        .run();
}
```

**What the runner handles:**
- Window creation (winit `EventLoop` + `Window`)
- Renderer lifecycle (GPU init, resize, surface management)
- Event dispatch (`renderer.dispatch_event()`)
- Animation ticking (`Engine` + `tick_animations`)
- Overlay animation updates
- Frame presentation (`renderer.frame().animated_view_tree().present()`)
- `request_redraw()` scheduling
- ViewTree creation and `set_root()` on rebuild
- OverlayResolver setup (StandardResolver by default)
- Background color from theme
- `env_logger` / tracing init

**What stays with the user:**
- `build(|cx| ...)` — the UI-building function
- `on_setup(|cx| ...)` — one-time initialization (icon loading, devtools)
- State (signals) — owned by the closure or an app state struct
- Keyboard shortcuts — via `cx.on_key(KeyCode, callback)` or similar
- Theme selection — via `cx.set_theme()` or ThemeContext

**Scope:** This lives in `lumina-ui` (not lumina), since it depends on `ThemeContext`, `OverlayResolver`, `WidgetIcons`, and the timer system. Lumina remains a lower-level rendering/layout engine.

**Implementation notes:**
- `AppRunner` struct with builder pattern
- `AppContext` passed to the build function — provides access to renderer, window, timer, etc.
- The runner owns the `Engine`, `Renderer`, `ViewTree`, and runs the event loop
- Feature-gated `inspector` and `devtools` integration with sensible defaults (F12 for inspector)

### 1.2 Automatic Rebuild on Signal Change ✅

**Problem.** The `widgets_demo` has a 95-line `check_state_changes()` method that manually reads every signal, bit-packs values into integers, stores them in thread-local statics, and compares frame-to-frame to decide whether to rebuild. This is the antithesis of having a reactive signal system. Every new signal requires updating this method.

**SwiftUI equivalent:** `@State` triggers rebuilds automatically. There is no manual dirty-checking.

**Target behavior:** When a signal's value changes, the framework schedules a rebuild. The user never writes dirty-checking code.

**Design sketch:**

```rust
// Option A: Signal subscription (preferred)
// Signals gain a version counter. The AppRunner tracks which signals
// were read during the last build() call. On each frame, it compares
// versions. If any changed, it rebuilds.

// Option B: Global dirty flag
// Signal::set() / Signal::update() set a global "needs_rebuild" flag.
// The AppRunner checks this flag each frame.
```

Option B is simpler and probably sufficient — the build function is fast (it produces a View tree, not actual rendering), so rebuilding every time any signal changes is fine for most apps. Option A is an optimization for later if needed.

**Implementation notes:**
- Add a global `AtomicBool` or thread-local `Cell<bool>` as the dirty flag
- `Signal::set()` and `Signal::update()` set the flag when the value actually changes (not on no-op sets)
- The `AppRunner` checks the flag each frame and calls `build()` if set
- For the form-controls spinner/cursor-blink case: provide `cx.request_continuous_rebuild()` or have the spinner widget set the dirty flag each frame
- This eliminates `check_state_changes()` entirely

### 1.3 Toggle Animation Sync ✅

**Problem.** After building the UI, the user must manually sync toggle knob animation state:

```rust
ctx.set_selected(toggle_knob_key("Wi-Fi"), self.toggle_wifi.get_untracked());
ctx.set_selected(toggle_knob_key("Dark Mode"), self.toggle_dark.get_untracked());
ctx.set_selected(toggle_knob_key("Notifications"), self.toggle_notifications.get_untracked());
```

This leaks widget internals (`toggle_knob_key`) into user code.

**Target:** The toggle widget registers its own animation state during `build()`. The user never touches `toggle_knob_key`.

**Implementation:** The `AppRunner` (1.1) can expose a hook for widgets to register post-build animation state. Or simpler: toggle's `build()` can push a callback into a thread-local list that the runner executes after `set_root()`.

---

## Tier 2: Widget API Boilerplate

Medium-impact changes that reduce per-line noise across all widget code.

### 2.1 Implicit Theme from ThemeContext ✅

**Problem.** Every widget call requires `.theme(theme)`:

```rust
toggle(&self.toggle_wifi, "Wi-Fi").theme(theme).build()
button("Info").variant(ButtonVariant::Secondary).theme(theme).build()
tabs(&["A", "B"], &signal).theme(theme).build()
```

`ThemeContext` already exists as a thread-local and is set before building. Widgets should read it automatically.

**Target:** `.theme()` is opt-in override only. Widgets read `ThemeContext::current()` by default.

```rust
// Before (30 occurrences in widgets_demo)
toggle(&self.toggle_wifi, "Wi-Fi").theme(theme).build()

// After
toggle(&self.toggle_wifi, "Wi-Fi")
```

**Implementation:**
- In each widget's `build()` method, if no explicit theme was set via `.theme()`, call `ThemeContext::current()` to get the ambient theme
- `.theme()` remains available for overrides (e.g., forcing a dark widget in a light app)
- This is a backward-compatible change — existing `.theme()` calls continue to work, they're just no longer required

### 2.2 Implicit `.build()` via `Into<View>` ✅

**Problem.** Every widget builder requires a terminal `.build()` call:

```rust
label("text").font_size(12.0).color(tc.text_secondary).build()
toggle(&wifi, "Wi-Fi").theme(theme).build()
vstack([a, b, c]).gap(8.0).build()
```

This adds ~50 instances of `.build()` in the demo. Some builders already support `.into()` (e.g., `spacer().into()`), but it's inconsistent.

**Target:** All widget builders implement `Into<View>`. `.build()` is only needed when you want to chain `View` methods (like `.on_click()`) afterward.

```rust
// Before
vstack([
    label("Title").font_size(16.0).color(tc.text).build(),
    toggle(&wifi, "Wi-Fi").theme(theme).build(),
]).gap(8.0).build()

// After
vstack([
    label("Title").font_size(16.0).color(tc.text).into(),
    toggle(&wifi, "Wi-Fi").into(),
]).gap(8.0)  // Into<View> for VStack too
```

**Note on ergonomics vs. type inference:** With `Into<View>`, callers inside arrays/vecs may need `.into()` due to Rust's type inference. This is a known Rust limitation. Two mitigations:

1. Layout functions (`vstack`, `hstack`) accept `impl IntoIterator<Item = impl Into<View>>` — this eliminates `.into()` when all children are the same builder type.
2. For mixed types, `.into()` is still better than `.build()` because it's shorter and signals "I'm done configuring."

**Implementation:**
- Add `impl From<Button> for View`, `impl From<Toggle> for View`, etc. for all widget builders
- These just call `self.build()` internally
- Layout builders (`VStack`, `HStack`, `ZStack`) also implement `Into<View>`
- `.build()` stays as a public method for when users need a `View` to chain methods on

### 2.3 Simplified Click Handlers ✅

**Problem.** Every click handler has ceremony:

```rust
.on_click({
    let sig = self.toast_shown.clone();
    move |_: &PointerEvent| {
        sig.set(Some(ToastVariant::Info));
        EventResult::Consume
    }
})
```

Issues:
- `|_: &PointerEvent|` type annotation required even when the event is unused
- `EventResult::Consume` must always be returned (it's almost always what you want)
- Signal clone dance (`let sig = self.signal.clone()`) is a Rust ownership constraint

**Target API:**

```rust
// Simple: no-arg closure, auto-Consume
button("Info").on_click(|| toast_shown.set(Some(ToastVariant::Info)))

// With event access (existing API still works)
button("Info").on_click(|e: &PointerEvent| { ... ; EventResult::Consume })
```

**Implementation options:**

**Option A — overloaded `on_click`:** Use a trait to accept both `FnMut()` and `FnMut(&PointerEvent) -> EventResult`. This is clean but requires a helper trait.

```rust
pub trait ClickHandler: 'static {
    fn handle(&mut self, event: &PointerEvent) -> EventResult;
}

impl<F: FnMut() + 'static> ClickHandler for F {
    fn handle(&mut self, _: &PointerEvent) -> EventResult {
        (self)();
        EventResult::Consume
    }
}
```

This won't work directly due to conflicting impls. Instead:

**Option B — separate method:** Add `.on_click_simple(impl FnMut() + 'static)` alongside the existing `.on_click()`. Alternatively, name it `.action()`:

```rust
button("Info").action(|| toast_shown.set(Some(ToastVariant::Info)))
```

**Option C — wrapper type:** `Click::simple(|| ...)` and `Click::with_event(|e| ...)`.

Recommendation: **Option B with `.action()`** — it's unambiguous, doesn't break existing code, and reads well. The signal clone dance is inherent to Rust's ownership model and won't fully go away, but reducing 4 lines to 1 per handler is still a big win.

### 2.4 Semantic Text Styles ✅

**Problem.** Label styling is manual color threading through theme colors:

```rust
let tc = theme.colors();
label("Section Title").font_size(16.0).color(tc.text).build()
label("description").font_size(12.0).color(tc.text_secondary).build()
```

These specific combinations appear over and over:
- `font_size(16.0) + tc.text` — section header (~15 times)
- `font_size(12.0) + tc.text_secondary` — caption/description (~20 times)
- `font_size(14.0) + tc.text` — body text
- `font_size(22.0) + tc.text` — page title

**Target:**

```rust
label("Section Title").heading()     // 16px, text color from theme
label("description").caption()       // 12px, text_secondary from theme
label("Page Title").title()          // 22px, text color from theme
```

**Implementation:**
- Add methods to `LabelView`: `.title()`, `.heading()`, `.subheading()`, `.body()`, `.caption()`
- Each sets font size and resolves color from `ThemeContext::current()` (or the theme set via `.theme()`)
- The `TypeScale` platform abstraction already defines these size/weight relationships — wire it up
- Individual `.font_size()` and `.color()` remain available for custom styling

### 2.5 Convenience Helpers ✅

**Problem.** Two layout patterns repeat constantly:

**Section header** (~15 times):
```rust
label("Toggle / Switch").font_size(16.0).color(tc.text).build()
```

**Form field** (~8 times):
```rust
vstack([
    label("Temperature:").font_size(12.0).color(tc.text_secondary).build(),
    num_temp,
]).gap(4.0).build()
```

**Target:**

```rust
// These are thin helpers, not new widget types
section("Toggle / Switch")

field("Temperature:", num_temp)
```

**Implementation:**
- `pub fn section(title: &str) -> View` — equivalent to `label(title).heading().into()`
- `pub fn field(label_text: &str, content: impl Into<View>) -> View` — vstack with caption label and content, 4px gap
- Both read theme from `ThemeContext` (depends on 2.1)
- Live in `src/layout/mod.rs` alongside existing helpers

---

## Tier 3: Remaining Polish

Lower-impact improvements that round out the ergonomics story.

### 3.1 Theme Constructor Simplification ✅

**Problem.** The `theme()` method in the demo is a 6-branch match to handle `with_widget_icons` optionally:

```rust
fn theme(&self) -> Box<dyn Theme> {
    match (self.theme_index.get_untracked(), self.widget_icons) {
        (0, Some(icons)) => Box::new(DefaultTheme::new().with_widget_icons(icons)),
        (0, None) => Box::new(DefaultTheme::new()),
        (2, Some(icons)) => Box::new(ObsidianTheme::new().with_widget_icons(icons)),
        (2, None) => Box::new(ObsidianTheme::new()),
        (_, Some(icons)) => Box::new(FrostedTheme::new().with_widget_icons(icons)),
        (_, None) => Box::new(FrostedTheme::new()),
    }
}
```

**Target:**

```rust
fn theme(&self) -> Box<dyn Theme> {
    let mut theme: Box<dyn Theme> = match self.theme_index.get_untracked() {
        0 => Box::new(DefaultTheme::new()),
        2 => Box::new(ObsidianTheme::new()),
        _ => Box::new(FrostedTheme::new()),
    };
    if let Some(icons) = self.widget_icons {
        theme.set_widget_icons(icons);
    }
    theme
}
```

**Implementation:** Add `fn set_widget_icons(&mut self, icons: WidgetIcons)` to the `Theme` trait (with a default no-op for themes that don't use icons). This eliminates the combinatorial explosion.

### 3.2 Color Constants ⏳

**Problem.** Colors in user code are verbose:

```rust
Color::from_linear_rgb(1.0, 0.2, 0.2)
```

**Target:** Named color constants or hex constructors:

```rust
Color::RED          // or
Color::hex(0xFF3333)
```

**Scope:** This belongs in lumina (the `Color` type lives there), not lumina-ui. Note it here as a dependency.

### 3.3 Keyboard Shortcut Registration ✅

**Problem.** The demo has 40 lines of keyboard dispatch with manual IME focus checking:

```rust
if tree.focused_view_wants_ime(renderer.interaction_state()) {
    return;
}
match event.physical_key {
    PhysicalKey::Code(KeyCode::Escape | KeyCode::KeyQ) => event_loop.exit(),
    PhysicalKey::Code(KeyCode::KeyD) => { ... }
    PhysicalKey::Code(KeyCode::Digit1) => self.active_tab.set(0),
    // ...
}
```

**Target (with AppRunner from 1.1):**

```rust
cx.shortcut(KeyCode::KeyD, || theme_index.update(|i| *i = (*i + 1) % 3));
cx.shortcut(KeyCode::Digit1, || active_tab.set(0));
cx.shortcut(KeyCode::Escape, || cx.quit());
```

The runner handles IME focus checking — shortcuts are suppressed when a text widget has focus.

### 3.4 AppRunner Continuous Rebuild Opt-in ✅

**Problem.** The form controls tab needs continuous rebuilds for spinner animation and cursor blink. Currently this is a special case in `check_state_changes()`:

```rust
if tab == 5 { self.needs_rebuild = true; }
```

**Target:** Widgets that need continuous updates (spinner, cursor blink) can request it:

```rust
// Inside spinner's build():
cx.request_animation_frame();  // schedules one more rebuild

// Or for the app runner:
cx.set_continuous_rebuild(true);  // rebuilds every frame until turned off
```

This is a detail of the AppRunner (1.1) — the spinner widget calls it internally so the user never needs to think about it.

---

## Implementation Status

All items complete except 3.2 (Color constants — lumina scope, separate PR).

| Item | Status | Actual Impact |
|---|---|---|
| 1.1 App Runner | ✅ | `src/app.rs` — 525 lines replaces ~200 per example |
| 1.2 Auto-rebuild | ✅ | Effect-based signal tracking (not global dirty flag) |
| 1.3 Toggle animation sync | ✅ | `register_post_build` callback system |
| 2.1 Implicit theme | ✅ | Already worked via ThemeContext fallback |
| 2.2 Into\<View\> | ✅ | 11 builders gained `From<T> for View` |
| 2.3 Simplified click | ✅ | `on_click(\|\| ...)` / `on_click_event(\|e\| ...)` |
| 2.4 Semantic text styles | ✅ | `.title()`, `.heading()`, `.caption()` etc. |
| 2.5 Convenience helpers | ✅ | `section()`, `field()` |
| 3.1 Theme constructors | ✅ | `set_widget_icons()` on Theme trait |
| 3.2 Color constants | ⏳ | Lumina scope — `Color::RED`, `Color::hex()` |
| 3.3 Keyboard shortcuts | ✅ | `.shortcut()` + `.global_shortcut()` |
| 3.4 Continuous rebuild | ✅ | Not needed — Effect handles it |

### Actual line reductions across all examples

| Example | Before | After | Reduction |
|---------|--------|-------|-----------|
| widgets_demo | 1667 | 1343 | 19% |
| form_demo | 655 | 406 | 38% |
| select_demo | 566 | 272 | 52% |
| overlay_demo | 481 | 243 | 49% |
| effects_showcase | 471 | 310 | 34% |
| scroll_demo | 408 | 213 | 48% |
| list_demo | 400 | 224 | 44% |
| menu_demo | 309 | 116 | 62% |
| horizontal_scroll | 295 | 120 | 59% |
| scroll_quads | 289 | 114 | 61% |
| **Total** | **5541** | **3361** | **39%** |

## Key Design Decisions & Learnings

### 1.2 — Effect-based rebuild tracking (not global dirty flag)

The original plan proposed a global dirty flag in `Signal::set()`. This was implemented but caused severe issues: widget-internal signals (menu highlights, submenu visibility, hover coordination) triggered tree rebuilds that destroyed overlay interaction state.

**The correct approach:** Run the build function inside a Lumina `Effect`. The Effect automatically tracks which signals are read via `.get()`. Only those signals trigger re-execution. Widget-internal signals are created during build but never `.get()`-ed by the build closure, so they don't trigger rebuilds. This matches how SolidJS and Leptos handle selective reactivity.

**Lesson:** Use existing reactive primitives (Effect) instead of inventing new signal mechanisms (set_quiet, Signal::local, suppress_rebuild).

### Overlay key stability

Overlay and menu ID generators originally used monotonic atomic counters, producing new keys each `build()` call. When `set_root()` runs, it preserves `pointer_down_view` by key lookup — unstable keys broke click handling.

**Fix:** Thread-local counters that reset at the start of each build cycle via `reset_build_ids()`. Same build sequence always produces the same keys.

### Rendering pipeline

The runner must call `renderer.layout_view_tree()` explicitly before rendering with `animated_clipped_view_tree()`. The clipped variant provides GPU scissor clipping for `Overflow::Hidden` containers but takes `&ViewTree` (immutable) and does not perform layout internally. Without explicit layout, overlays aren't resolved and nothing renders.

### TextFieldState and the Effect

`TextFieldState` is not a Signal — it uses internal `RefCell`s that panic if `.get()` is called inside an Effect (double borrow). The form demo uses `on_tick` to poll `TextFieldState::revision()` into a revision Signal that the Effect tracks.

---

## Before & After

### Before (current widgets_demo, simplified excerpt)

```rust
struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,
    theme_index: Signal<usize>,
    active_tab: Signal<usize>,
    toggle_wifi: Signal<bool>,
    // ... 20 more signals ...
    needs_rebuild: bool,
}

impl App {
    fn build_ui(&self) -> View {
        let theme = self.theme();
        let tc = theme.colors();

        let toggle_wifi = toggle(&self.toggle_wifi, "Wi-Fi")
            .theme(&*theme)
            .build();

        let header = label("My App")
            .font_size(22.0)
            .color(tc.text)
            .build();

        let inc_btn = button("+1")
            .variant(ButtonVariant::Secondary)
            .theme(&*theme)
            .build()
            .on_click({
                let count = self.count.clone();
                move |_: &PointerEvent| {
                    count.update(|c| *c += 1);
                    EventResult::Consume
                }
            });

        vstack([header, toggle_wifi, inc_btn])
            .gap(8.0)
            .build()
    }

    fn check_state_changes(&mut self) { /* 95 lines of bit-packing */ }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) { /* 50 lines */ }
    fn window_event(&mut self, ...) { /* 140 lines */ }
    fn about_to_wait(&mut self, ...) { /* 4 lines */ }
}

fn main() {
    env_logger::init();
    let event_loop = EventLoop::new().expect("...");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("...");
}
```

### After (with all ergonomics improvements)

```rust
fn main() {
    let theme_index = Signal::new(1usize);
    let active_tab = Signal::new(0usize);
    let toggle_wifi = Signal::new(true);
    let count = Signal::new(0i32);

    lumina_ui::app("My App")
        .size(900, 700)
        .build(move |cx| {
            let toggle_wifi = toggle(&toggle_wifi, "Wi-Fi");

            let header = label("My App").title();

            let inc_btn = button("+1")
                .variant(ButtonVariant::Secondary)
                .build()
                .on_click({
                    let count = count.clone();
                    move || count.update(|c| *c += 1)
                });

            vstack([header.into(), toggle_wifi.into(), inc_btn.into()])
                .gap(8.0)
        })
        .run();
}
```

No event loop. No renderer. No dirty-checking. No `.theme()`. No `EventResult::Consume`. No `|_: &PointerEvent|`. `.on_click(|| ...)` just works. The user writes UI code and state — nothing else.
