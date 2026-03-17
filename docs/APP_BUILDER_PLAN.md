# AppBuilder — General-Purpose Application Support

AppBuilder (`lumina_ui::app()`) currently handles demo apps well: single window, bare key shortcuts, signal-driven rebuilds. To support real applications — settings editors, dev tools, creative tools, business apps — it needs a handful of targeted additions.

This plan covers those additions. Each section is independent and can ship in any order.

**Last updated:** 2026-03-17

---

## Current API Surface

```rust
lumina_ui::app("Title")
    .size(900, 700)
    .min_size(600, 400)
    .on_setup(|ctx| { /* one-time: load icons, configure theme */ })
    .build(move |cx| { /* reactive UI — only rebuilds when read signals change */ })
    .shortcut(KeyCode::Escape, || { /* bare key, suppressed during text edit */ })
    .global_shortcut(KeyCode::Escape, || { /* fires even during text edit */ })
    .on_tick(|dt| { /* 240 Hz fixed timestep */ })
    .after_build(|tree| { /* runs after set_root(), e.g. scroll offsets */ })
    .on_frame(|tree| { /* per-frame read-only ViewTree access */ })
    .run();
```

**What it handles automatically:** window/GPU lifecycle, event dispatch, Effect-based signal tracking, overlay resolver setup, animation ticking, theme context, frame presentation, devtools/inspector (feature-gated).

---

## 1. Modifier-Aware Shortcuts

**Problem.** `.shortcut(KeyCode, handler)` only matches bare physical keys. Real apps need Cmd+S, Ctrl+Z, Shift+Delete, etc. The `Shortcut` type in Lumina already models this — AppBuilder just doesn't use it.

**Current state.** Phase 5.5 of IMPLEMENTATION_PLAN.md already identified this gap (the "deferred integration" bullet under Keyboard Shortcut Display). The plan there noted 40 callsites across 11 example files need updating.

### API

```rust
use lumina::Shortcut;

app("Editor")
    .shortcut(Shortcut::cmd(KeyCode::KeyS), "Save", || save())
    .shortcut(Shortcut::cmd_shift(KeyCode::KeyZ), "Redo", || redo())
    .global_shortcut(Shortcut::new(KeyCode::Escape), "Cancel", || cancel())
```

The action name (`&str`) is stored alongside the shortcut for discoverability — it feeds `shortcut_overlay()` automatically.

### Changes

**`src/app.rs`:**
- Change `shortcuts: Vec<(KeyCode, Box<dyn FnMut()>, bool)>` → `Vec<ShortcutEntry>` where `ShortcutEntry { shortcut: Shortcut, name: String, handler: Box<dyn FnMut()>, global: bool }`
- `.shortcut()` and `.global_shortcut()` take `(Shortcut, &str, handler)` instead of `(KeyCode, handler)`
- In `window_event` keyboard handling: replace `PhysicalKey::Code` matching with `shortcut.matches(key, modifiers)` using Lumina's `Shortcut::matches()`. Requires reading modifier state from the event (winit provides this in `KeyEvent`)
- Expose registry via `AppContext::shortcuts() -> &ShortcutRegistry` so the build function can pass it to `shortcut_overlay()`

**Example migration (40 callsites across 11 files):**
```rust
// Before
.shortcut(KeyCode::Escape, || std::process::exit(0))

// After
.shortcut(Shortcut::new(KeyCode::Escape), "Quit", || std::process::exit(0))
```

### Compatibility

Breaking change. All existing `.shortcut()` / `.global_shortcut()` callsites need updating. Only affects lumina-ui examples (40 sites) — no external repos use AppBuilder shortcuts today.

---

## 2. Close Interception

**Problem.** `WindowEvent::CloseRequested` calls `event_loop.exit()` unconditionally. Apps with unsaved state need to prompt first.

### API

```rust
app("Editor")
    .on_close(|| {
        if has_unsaved_changes() {
            show_save_dialog();  // user decides
            false  // don't close yet
        } else {
            true  // allow close
        }
    })
```

### Changes

**`src/app.rs`:**
- Add field: `close_fn: Option<Box<dyn FnMut() -> bool>>`
- Add method: `.on_close(f: impl FnMut() -> bool + 'static) -> Self`
- In `window_event`, `CloseRequested` branch: call `close_fn` if set. Only `event_loop.exit()` if it returns `true` (or if no handler is registered)

### Compatibility

Non-breaking. Existing apps without `.on_close()` behave exactly as before.

---

## 3. File Drop

**Problem.** No way to receive files dragged from the OS file browser. Required for importing images, opening projects, etc. Lumina already has `FileDropHandler` / `FileDropState` types — AppBuilder just doesn't wire them.

### API

```rust
app("Builder")
    .on_file_drop(|event| {
        match event {
            FileDropEvent::Hovered { paths, position } => {
                highlight_drop_zone(position);
            }
            FileDropEvent::Dropped { paths, position } => {
                import_files(paths);
            }
            FileDropEvent::Cancelled => {
                clear_drop_zone();
            }
        }
    })
```

### Changes

**`src/app.rs`:**
- Add field: `file_drop_fn: Option<Box<dyn FnMut(FileDropEvent)>>`
- Add method: `.on_file_drop(f: impl FnMut(FileDropEvent) + 'static) -> Self`
- Define `FileDropEvent` enum (or re-export from lumina if it has one):
  ```rust
  pub enum FileDropEvent {
      Hovered { paths: Vec<PathBuf>, position: (f32, f32) },
      Dropped { paths: Vec<PathBuf>, position: (f32, f32) },
      Cancelled,
  }
  ```
- In `window_event`, handle `WindowEvent::DroppedFile`, `WindowEvent::HoveredFile`, `WindowEvent::HoveredFileCancelled` — accumulate paths for multi-file drops, call the handler

### Compatibility

Non-breaking.

---

## 4. Window Event Hook

**Problem.** AppBuilder handles a fixed set of window events. Apps occasionally need access to events it doesn't know about — custom touch handling, gamepad input, window focus changes, etc. Rather than adding a method for every possible event, provide a catch-all.

### API

```rust
app("App")
    .on_window_event(|event| {
        match event {
            WindowEvent::Focused(focused) => { /* ... */ }
            WindowEvent::ScaleFactorChanged { .. } => { /* ... */ }
            _ => {}
        }
    })
```

### Changes

**`src/app.rs`:**
- Add field: `event_fn: Option<Box<dyn FnMut(&WindowEvent)>>`
- Add method: `.on_window_event(f: impl FnMut(&WindowEvent) + 'static) -> Self`
- In `window_event`, call `event_fn` (if set) **before** the built-in match block, passing a reference to the event. The built-in handling still runs afterward — this is observation, not interception

### Compatibility

Non-breaking. The handler receives a `&WindowEvent` (borrow, not move) so it can't consume the event and break built-in handling.

---

## 5. Window State

**Problem.** No way to start maximized, set a window icon, or update the title dynamically. The `on_setup` workaround exists but is clunky for common operations.

### API

```rust
app("Lumina Builder — untitled.lumina")
    .maximized(true)
    .resizable(true)  // true by default, but explicit for clarity
    .build(move |cx| {
        // Dynamic title updates via the window handle
        cx.window().set_title(&format!("Lumina Builder — {}", project_name.get()));
        build_workspace()
    })
```

### Changes

**`src/app.rs`:**
- Add fields: `maximized: bool`, `resizable: Option<bool>`
- Add methods: `.maximized(bool) -> Self`, `.resizable(bool) -> Self`
- In `resumed`, apply to `Window::default_attributes()`:
  - `.with_maximized(self.maximized)`
  - `.with_resizable(self.resizable.unwrap_or(true))`

Dynamic title doesn't need AppBuilder changes — `cx.window().set_title()` already works via `AppContext::window()`.

### Compatibility

Non-breaking. Defaults preserve current behavior (not maximized, resizable).

---

## 6. Custom Background Color

**Problem.** Background color is always derived from `ThemeContext::current_theme().colors().background`. Apps with a canvas (design tools, drawing apps, map views) need a different background behind the chrome.

### API

```rust
app("Builder")
    .background(Color::hex(0x2A2A2A))  // static override
    // or
    .background_signal(&bg_color)       // reactive
```

### Changes

**`src/app.rs`:**
- Add field: `background: Option<BackgroundSource>` where `BackgroundSource` is either a `Color` or a `Signal<Color>`
- Add methods: `.background(Color) -> Self`, `.background_signal(&Signal<Color>) -> Self`
- In the render section of `RedrawRequested`, use the override if set instead of reading from ThemeContext

### Compatibility

Non-breaking. Defaults to theme background.

---

## 7. Background Tasks & Async Integration

**Problem.** Lumina's `Signal<T>` is `Rc<Cell<T>>` — not `Send`. You can't update a signal from a background thread. Apps that do network requests, file I/O, or any off-main-thread work have no built-in way to post results back to the UI.

Making signals thread-safe (`Arc<Mutex<T>>`) would add atomic overhead to every clone/get/set — including the 95% that never leave the main thread — and would still require a cross-thread wake mechanism inside the signal implementation to schedule rebuilds. The complexity isn't justified when the thread boundary can be handled explicitly.

Instead, AppBuilder provides a main-thread callback channel: background threads send closures that run on the main thread, where signal updates are safe and rebuilds trigger naturally.

### API

```rust
let data = Signal::new(None);
let loading = Signal::new(false);

app("Dashboard")
    .build(move |cx| {
        let fetch_btn = button("Fetch").build().on_click({
            let sender = cx.main_thread_sender();
            let data = data.clone();
            let loading = loading.clone();
            move || {
                loading.set(true);
                let sender = sender.clone();
                let data = data.clone();
                let loading = loading.clone();
                std::thread::spawn(move || {
                    let result = expensive_network_call();
                    sender.send(move || {
                        data.set(Some(result));
                        loading.set(false);
                    });
                });
            }
        });

        // UI reads signals normally — rebuilds when they change
        let content = if loading.get() {
            spinner().build()
        } else {
            label(&format!("{:?}", data.get())).build()
        };

        vstack([fetch_btn, content]).gap(8.0).build()
    })
    .run();
```

### Design

**`MainThreadSender`** — a cloneable, `Send` handle that accepts `FnOnce()` closures:

```rust
pub struct MainThreadSender {
    tx: std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>,
}

impl MainThreadSender {
    pub fn send(&self, f: impl FnOnce() + Send + 'static) {
        let _ = self.tx.send(Box::new(f));
    }
}

impl Clone for MainThreadSender { /* clone the mpsc::Sender */ }
unsafe impl Send for MainThreadSender {}
unsafe impl Sync for MainThreadSender {}
```

### Changes

**`src/app.rs`:**
- Add to `RunnerState`: `main_thread_rx: std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>` and corresponding `Sender` stored for cloning
- Add to `AppContext`: `main_thread_sender: MainThreadSender`
- Add method: `AppContext::main_thread_sender(&self) -> MainThreadSender`
- In `RedrawRequested`, **before** the rebuild check, drain the channel and run all queued closures:
  ```rust
  while let Ok(f) = self.main_thread_rx.try_recv() {
      f();
  }
  ```
  Signal updates inside these closures trigger the Effect system normally, scheduling a rebuild on the same frame.

### Compatibility

Non-breaking.

### Future: `cx.spawn()` convenience (optional, not planned)

For apps where async I/O is the primary activity — chat clients, collaborative editors, API dashboards, dev tools with LSP connections — the manual thread + sender pattern gets repetitive. A future addition could provide:

```rust
cx.spawn(async {
    let data = fetch_api().await;
    data_signal.set(data);  // runs on main thread
});
```

This would require bundling an async runtime (tokio or smol, ~300KB compiled) and is an opinionated choice. The `MainThreadSender` is the foundation either way — `cx.spawn()` would be sugar on top that manages the runtime and posts completions through the same channel. This can be evaluated once real apps show whether the manual pattern is sufficient.

---

## Implementation Order

Recommended priority based on how many real apps each feature unblocks:

| Priority | Feature | Effort | Impact |
|----------|---------|--------|--------|
| 1 | **Modifier-aware shortcuts** (§1) | Medium (API change + 40 callsites) | Every app with Cmd+key shortcuts |
| 2 | **Close interception** (§2) | Small | Every app with unsaved state |
| 3 | **File drop** (§3) | Small | Design tools, editors, import workflows |
| 4 | **Background tasks** (§7) | Small | Any app with network/IO |
| 5 | **Window state** (§5) | Small | Professional apps that start maximized |
| 6 | **Window event hook** (§4) | Small | Escape hatch for edge cases |
| 7 | **Custom background** (§6) | Small | Canvas-based tools |

Sections 2–7 are all non-breaking and independent — they can ship as individual commits. Section 1 is the only breaking change and should be coordinated with the example migration.

---

## Out of Scope

These are genuine architectural limitations, not missing configuration methods. They would require fundamental changes to AppBuilder and are not planned:

- **Multiple windows** — AppBuilder is single-window. Multi-window apps (floating palettes, detachable inspectors) need a different abstraction or a manual event loop. Few desktop apps actually need this.
- **Custom GPU rendering per frame** — No way to inject draw calls into the render pass. Apps needing this (3D viewports, shader previews) should use Lumina's View system with custom texture-backed views, or use a manual loop.
