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
    .shortcut(Shortcut::key_only(Key::Escape), "Quit", || { /* suppressed during text edit */ })
    .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || { /* fires even during text edit */ })
    .on_tick(|dt| { /* 240 Hz fixed timestep */ })
    .after_build(|tree| { /* runs after set_root(), e.g. scroll offsets */ })
    .on_frame(|tree| { /* per-frame read-only ViewTree access */ })
    .run();
```

**What it handles automatically:** window/GPU lifecycle, event dispatch, Effect-based signal tracking, overlay resolver setup, animation ticking, theme context, frame presentation, devtools/inspector (feature-gated).

---

## 1. Modifier-Aware Shortcuts ✓

**Done.** Shortcuts now use Lumina's `Shortcut` type with full modifier support (Cmd, Ctrl, Shift, Alt). Each shortcut has a name for discoverability via `shortcut_overlay()`.

### API

```rust
use lumina::{Key, Shortcut, Modifier};

app("Editor")
    .shortcut(Shortcut::save(), "Save", || save())
    .shortcut(Shortcut::redo(), "Redo", || redo())
    .global_shortcut(Shortcut::key_only(Key::Escape), "Cancel", || cancel())
```

`AppContext::shortcuts()` returns a `&ShortcutRegistry<String>` for use with `shortcut_overlay()`.

### What changed

- `ShortcutEntry { shortcut: Shortcut, name: String, handler, global }` replaces the old `(KeyCode, handler, bool)` tuple
- Modifier state tracked via `ModifiersChanged` event, matched with `Shortcut::matches()`
- `Key`, `Modifier`, `Shortcut`, `ShortcutRegistry` added to the prelude
- All 40 callsites across 11 example files migrated

---

## 2. Close Interception ✓

**Done.** `.on_close(|| -> bool)` — return `false` to prevent closing.

---

## 3. File Drop ✓

**Done.** `.on_file_drop(|FileDropEvent|)` — receives `Hovered { path }`, `Dropped { path }`, or `Cancelled`. Winit sends one event per file (no position — winit doesn't provide it for file events).

---

## 4. Window Event Hook ✓

**Done.** `.on_window_event(|&WindowEvent|)` — fires before built-in handling, observes but can't consume.

---

## 5. Window State ✓

**Done.** `.maximized(true)`, `.resizable(false)`. Dynamic title via `cx.window().set_title()`.

---

## 6. Custom Background Color ✓

**Done.** `.background(Color)` or `.background_signal(&Signal<Color>)` overrides the theme background.

---

## 7. Background Tasks & Async Integration ✓

**Done.** `cx.main_thread_sender()` returns a cloneable `MainThreadSender` that background threads use to post `FnOnce()` closures back to the main thread. Closures are drained each frame before the rebuild check.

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

All features implemented:

| Priority | Feature | Status |
|----------|---------|--------|
| 1 | **Modifier-aware shortcuts** (§1) | ✓ |
| 2 | **Close interception** (§2) | ✓ |
| 3 | **File drop** (§3) | ✓ |
| 4 | **Background tasks** (§7) | ✓ |
| 5 | **Window state** (§5) | ✓ |
| 6 | **Window event hook** (§4) | ✓ |
| 7 | **Custom background** (§6) | ✓ |

---

## Out of Scope

These are genuine architectural limitations, not missing configuration methods. They would require fundamental changes to AppBuilder and are not planned:

- **Multiple windows** — AppBuilder is single-window. Multi-window apps (floating palettes, detachable inspectors) need a different abstraction or a manual event loop. Few desktop apps actually need this.
- **Custom GPU rendering per frame** — No way to inject draw calls into the render pass. Apps needing this (3D viewports, shader previews) should use Lumina's View system with custom texture-backed views, or use a manual loop.
