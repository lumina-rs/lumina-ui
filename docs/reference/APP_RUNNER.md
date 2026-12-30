# App Runner

How `lumina_ui::app("Title").build(|cx| ...).run()` drives a window: the order of a frame, why each hook fires where it does, when the loop sleeps, and how an event is claimed. Per-hook semantics (arguments, defaults, examples) live in the rustdoc on `src/app.rs`; this document covers what no single hook's doc can — the ordering between them and the reasons for it.

**Keep this in step with `src/app.rs`.** When the frame order, the pacer inputs, or the dispatch order change, this document changes in the same commit.

---

## Mental model

Three objects, one loop.

- **`AppBuilder`** is a bag of configuration and boxed closures. Builder methods push onto it (including optional declarative secondary windows via [`with_window`](../../src/app.rs) and [`close_policy`](../../src/app.rs)); nothing runs until `run()`.
- **`RunnerState`** owns a map of per-window **`WindowSession`**s keyed by [`WindowId`] (`WindowId::PRIMARY` for the primary window plus any opened secondary windows), along with app-wide shortcuts, `ActionRegistry`, `on_interval`, `WindowManager`, and optional devtools/inspector/profiler handles. Each `WindowSession` owns its own `Arc<Window>`, `Renderer`, `Engine`, `ViewTree`, `FramePacer`, build `Effect`, `WindowAmbient`, and per-window callbacks. `run()` moves the builder into `RunnerState` and hands it to winit as the `ApplicationHandler`.
- **The build Effect** wraps the build closure in a lumina `Effect`. Signals read during the build are its dependencies; when one changes the Effect re-runs, stages a new root in `pending_view`, and sets `needs_rebuild`. Overlay content is not built here: the resolver builds it during layout, outside any tracking scope, so a read there registers no dependency and the content rebuilt every resolve carries the new value. That is what keeps hovering a row of an open dropdown from rebuilding the app. A widget built inline in the main tree is inside the Effect, so the state it reads — a standalone menu's highlight — is a dependency and does rebuild.

```
Startup (once)
  run() ──▶ resumed() ──▶ finish_init()
  EventLoop   window +      on_setup · build Effect · first ViewTree
              Renderer            │
                                  ▼
Event loop (forever)
  window_event(e) ──▶ RedrawRequested ──▶ about_to_wait()
  input, resize,       rebuild · tick ·     FramePacer decides
  close, drops         layout · render          │
       ▲                    ▲                   │
       │                    └── Pace::Render ───┤  window.request_redraw()
       └──────────── Pace::Sleep / WakeAt ──────┘  block until input or deadline
```

The runner never spins. After every batch of events the pacer either requests a redraw, sets a wall-clock deadline, or blocks until the OS delivers something. Springs, scroll momentum, cursor blink, and periodic intervals are all *reasons handed to the pacer*, not timers of their own.

---

## Startup

`run()` does, in order: install the `tracing` subscriber (desktop, non-devtools builds; `RUST_LOG`, default `warn`) or the console panic hook (web); install the widget panic-capture hook; verify a build closure was provided (`AppRunError::NotBuilt` otherwise); create the `EventLoop` in `ControlFlow::Wait` (or `Poll` under `continuous_redraw()`, and with `with_default_menu(false)` on macOS so `MacOsAppMenu` can install a default app menu whose Quit / `⌘Q` item routes through `on_close`); create the `MainThreadSender` channel and proxy (native); install the `beforeunload` listener on `wasm32` when `on_before_unload` was registered; build the display-only `ShortcutRegistry`; register the root scroll container (keys `app-scroll-viewport` / `app-scroll-content`) when auto-scroll is on; anchor `start_time` and every `on_interval` first-fire to one `Instant::now()`; move everything into `RunnerState`. Desktop then blocks in `run_app`; web hands ownership to the browser with `spawn_app` and returns. On Android, `run_android(app: AndroidApp)` builds the `EventLoop` with `with_android_app(app)` and delegates to the same runner (`run_with_event_loop`), sharing `suspended()` and re-entrant `resumed()` with desktop; apps install their own logcat logger before calling it.

winit callbacks return `()`, so a renderer failure inside `resumed()` cannot propagate. It is stashed in `startup_error`, the loop exits, and `run()` returns it once the loop unwinds.

`resumed()` is re-entrant. On the first call, desktop blocks on `Renderer::create_window_with_config`, installs the default macOS application menu (`MacOsAppMenu::install`, routing `Quit` / `⌘Q` through `request_close()`), and goes straight to `finish_init`; web reads the browser viewport, creates the canvas at that size styled to `100vw × 100vh`, and spawns async GPU init whose result the next `RedrawRequested` adopts.

`suspended()` pauses the pacer (`observe_suspended`), clears `pending_resize`, calls `renderer.release_surface()`, drops every window reference (including the shared slot read by the build Effect, component redraw requester, and devtools wake hook), and sets `ControlFlow::Wait` while keeping the GPU device, compositor pipelines, glyph atlas, textures, `ViewTree`, and reactive subscriptions intact. A subsequent `resumed()` calls `renderer.resume_window`, updates `viewport()` and the profiler refresh target, restores the shared window slot, notifies the pacer (`observe_resumed`), and requests a redraw.

`finish_init()` registers the bundled font's default features (`system_font_features()`: slashed zero and tailed l for Inter, which a run opts out of per tag) so `on_setup` can override them, follows the renderer's display preferences (`follow_renderer`: the renderer read the system as it was created, and `on_setup` may read `preferences()`), runs the `on_setup` closure, follows the renderer again (taking as the app's any override `on_setup` set on the renderer it was handed, so the first build sees it), sets the renderer's scale factor and window handle (without these HiDPI renders at half size and cursor changes never reach the OS), publishes the real inner size to the ambient `viewport()` signal (the builder's size is not authoritative — maximized windows and window-manager clamping both differ) and seeds `safe_area_insets()` so edge-to-edge mobile layouts clear system bars on frame 0, installs the interaction timer as the ambient hover-delay timer, resets `start_time`, lets `ThemeContext::ensure_current()` install the system context (Frosted or Obsidian by the colour scheme, high contrast when the user asks for more) if setup set none, starts the devtools transport (feature `devtools`: on desktop, `DevToolsServer` listening on the port resolved from `LUMINA_DEVTOOLS_PORT` → `AppBuilder::devtools_port` → `9229`; on wasm32, `WasmDevToolsClient` dialing the URL resolved from `?devtools=...` → `AppBuilder::devtools_url` → `ws://127.0.0.1:<port>`, or disabled by `?devtools=off`; both register a wake hook so inbound commands and disconnects wake an idle loop), creates the build Effect and installs its first view, and on `wasm32` (when `AppBuilder::browser_back` is `true`, the default) installs the `window` `popstate` listener and adopts any existing `"__lumina_back"` history sentinel.

---

## Anatomy of a frame

Everything `RedrawRequested` does, in order. The ordering constraints marked **why** are load-bearing; the rest is convention.

### Ingest

1. **Web only: adopt the async renderer.** If GPU init finished, run `finish_init` and resize to the canvas; otherwise request another frame and return.
2. **Drain the main-thread channel, async `Resource` completions, and `wasm32` browser-back `popstate` queue.** Closures posted through `MainThreadSender`, completed `lumina::Resource` futures (`lumina::drain_async_tasks()`, woken via `lumina::set_task_waker` → `EventLoopProxy`), pending `StandardCommand`s, and queued browser `popstate` back requests (`drain_web_browser_back` → `dispatch_back`, re-arming the `"__lumina_back"` sentinel when targets remain or forwarding `history.back()` once with a re-entrancy guard when declined) run here. *Why before the rebuild check:* their signal writes must land in this frame, not the next.
3. **Replay devtools-injected input and drain remote inspector commands.** Pointer events re-enter through `window_event` so they take exactly the path a real mouse does; text goes straight to the renderer. Remote `Highlight`, `Select`, and `ClearSelection` commands preserved by `drain_input` update the remote highlight state (and mirror into `InspectorPanel` when `inspector` is also enabled, without echoing back); when all clients disconnect, any active remote highlight is cleared.

### Rebuild

4. **Begin profiler timing (feature `profiler`), follow the renderer's display preferences (`follow_renderer`), then, if `needs_rebuild`, install the pending view.** Starting the profiler clock here means `FrameProfile::wall_time_us` and budget calculations cover rebuild, tick, layout, and render (with passive vsync acquire wait excluded inside `Renderer::frame`). Following hands the renderer the app's `set_preference_overrides` and publishes the renderer's preferences to `preferences()`, with its reading of the system to `system_preferences()`. The build Effect reads them, because every build reads the ambient theme and which theme that is follows them, so a change re-runs the build on the spot. *Why before the rebuild check:* an override the app just set, or a system change the renderer read on a window event (focus, reveal, theme), is then built and installed in this frame. Installing (`apply_pending_view`): give the tree the motion preference (*why first:* presence exits are captured inside `set_root`, before the renderer hands the tree its preference at layout); arm any pending shared-element transition (*why before the swap:* the engine snapshots the old side during `set_root`); `set_root`, or create the `ViewTree` and install the `StandardResolver` the first time; sync the component registry so components whose keys vanished drop their subscriptions; run **`after_build`** callbacks; drain post-build animation sync. Inspector and profiler panels update right after (the profiler panel throttles live view-tree rebuilds to 10 Hz and does not force continuous redraws on idle apps; when both `devtools` and `inspector` are enabled, local `InspectorPanel` selection changes are broadcast via `DevToolsServer::broadcast_selection`).

### Tick

5. **Reset engine timing after idle or reveal.** *Why:* a long sleep would otherwise replay as a burst of catch-up ticks.
6. **Snapshot scroll offsets as "previous".** Rendering interpolates between previous and current offsets.
7. **Fixed-timestep loop at 240 Hz.** Per tick: sync focus visibility for themes with `FocusRingTheme::keyboard_only == false`, then engine springs and timers, overlay animations, screen transition, shared-element transition, then registered scroll-container physics, then **`on_tick`** closures. *Why scroll before `on_tick`:* an app's tick sees this tick's scroll positions. The simulated time consumed here is remembered as `frame_dt`; size springs (step 14) and presence (step 15) advance by it.
8. **Fire due intervals** (**`on_interval`**). Each fired entry reschedules from *now*; missed fires are dropped, not replayed (`setInterval` semantics, no catch-up burst after suspend).
9. **Cursor blink & partial component updates.** If a text field accepts IME and the 500 ms blink phase crossed since the last frame, advance the scoped caret-blink signal (`advance_caret_blink`, with redraw requests suppressed because patching runs immediately below) — only the focused text widget's own caret `component(...)` subscribes to it, so blinking patches that leaf on this frame with zero root rebuilds and no extra wake frame. Then **process partial component updates.** *Why after physics:* a subtree whose signal moved during a tick — a virtual list's window or a blinking caret — is patched into this frame, not the next.
10. **Drive scroll offsets into the tree, then scrollbar fades**, then **`after_tick`** callbacks with `&mut ViewTree`. *Why before layout (step 14):* a shared element's destination resolves at the tail of `compute_layout` from bounds that fold in each ancestor's scroll offset, so a grid that rebuilt from nothing — a scroll container the outgoing tree did not have, which `set_root` therefore cannot restore an offset for — is already true by the time the morph matches. Lay out first and every hero inside a scrolled container flies to where an unscrolled one would have put it, with no diagnostic. The fade writes each bar's opacity as a `NodeTransform` (`scroll_registry::drive_fades`), skipping bars already at that opacity — a node transform marks content changed for the frame, which bypasses every content-layer cache, so a resting bar must not be written at all. *This step is not optional:* a bar is in the tree whenever there is something to scroll — so a screen reader can read the position from it at rest — and it is **built fully opaque**, so anything that renders a tree without this step draws every hidden bar at full strength. The test harness drives it for that reason.
11. **`on_frame`** observers: read-only tree access, once per frame rather than per tick.

### Layout

12. **Re-entrancy guard.** macOS can fire a nested `RedrawRequested` mid-render; if a surface texture is alive, stop here.
13. **Apply a pending resize and sync safe-area insets.** Publish the new logical size to `viewport()`, then publish `renderer.safe_area_insets()` to the reactive `safe_area_insets()` signal (which deduplicates unchanged values so steady frames stay zero-cost). A build that reads either signal re-runs synchronously and is installed now, so *this* frame lays out the adapted tree (with zero one-frame lag on mobile keyboard appear/dismiss or rotation). *Why the surface was configured back in `Resized` but the signal is published here:* `surface.configure()` panics while a surface texture is alive, and a render may be in flight when `Resized` arrives.
14. **Install the theme's design tokens on the renderer (their motion profile is the default transition), then `layout_view_tree(tree, w, h, frame_dt)`.** Inside it (`InteractionContext::layout_frame`): the main tree is laid out as written (the *natural* pass); each view with `animate_size()` takes its natural size as its spring's target; while any spring is in flight, the springs tick by `frame_dt` and the tree is laid out again with each animating view pinned to its spring's size (the *animated* pass), so its neighbours reflow with it; then overlays resolve and lay out, measuring text; then presence reconciles. *Why the size springs tick between the passes and not in the tick loop (step 7):* a spring's target is its view's natural size, which exists only after this frame's natural pass, and everything laid out from the size — overlays anchored to it, presence's bounds, scroll extents, `after_layout` — must see the size that is painted this frame. Ticked in step 7 against last frame's target, a change would sit still for a frame and then chase. *Why presence reads a third, held pass:* on a frame a size spring is in flight and the tree has children that FLIP, the tree is also laid out with each animating view held at last frame's size, and presence detects moves against that: a sibling's reflow is the spring's motion and must never become a FLIP, while a real move from the same rebuild still glides (see `size_transition.rs` in lumina). A size change caused only by the viewport lands at once: a window being resized is being manipulated directly. Right after layout the runner ORs the tree's `has_animating_sizes()` into `animations_active`, because the springs moved after the tick loop decided it. SVG images rasterise right after, at their laid-out size.
15. **Tick presence animations by `frame_dt`.** *Why after layout:* enter springs, exit ghosts, and FLIP moves reconcile against final bounds.
16. **Wake checks for things layout or the resolver just started.** A context menu opened this frame, a screen transition at progress 0, an armed shared morph, or a cross-rebuild base-style / overlay animation started inside layout would render frozen without forcing the next frame, so each sets `animations_active`.
17. **Post-layout bookkeeping:** drain post-build sync for overlay content and screen-transition snapshots (built inside layout, so they need a second drain); initialize animations on any active screen-transition snapshots (`outgoing` and `incoming`) so newly mounted controls inside a sliding screen render already settled in their selected state instead of flashing from `t = 0`; push laid-out bounds into registered scroll containers and immediately snap the tree's scroll offsets for any `stick_to_bottom` container whose bottom moved (so newly laid-out content renders pinned on the same frame); **drive scroll timelines** (`InteractionContext::drive_scroll_timelines`) — *why here:* a timeline maps this frame's scroll offset (step 10, or a `stick_to_bottom` snap right here) through this frame's bounds (step 14) to a style, and both are current only after layout and before render, so the painted style is exact for the painted offset; **`after_layout`** callbacks; push measured viewport sizes into fill-mode virtual lists, measure mounted row heights for `RowExtent::Estimated` virtual lists (updating Fenwick spacers and snapping anchor-compensated scroll offsets on the same frame), and push measured slot bounds into sliding-indicator controls (`apply_measured_sizes`); sync cached on-screen bounds and emit `ViewportEvent::Resize` for any interactive `canvas` or `foreign_viewport` whose laid-out size or display scale changed (`sync_viewports`, returning `true` to keep convergence/redraws awake when a resize handler writes signals); sync the remote `__devtools_highlight` overlay (feature `devtools`, cached by resolved window-space geometry) right before `layout_pending_overlays` so highlights match this frame's layout, scroll offsets, and overlay transforms without dirtying idle frames; and on `wasm32`, synchronize the browser-back history sentinel against `back_target_flags(tree)` so opening an overlay or pushing a route arms `"__lumina_back"` on the same frame without touching `window.history` while idle at the root.

### Render

18. **Flush queued foreign-texture updates** (`ForeignTextureUpdater` — queued from `ViewportEvent::Resize` or UI callbacks — swaps bind groups on the renderer/headless context ahead of `on_pre_render` so resized foreign textures draw on the same frame) and resolve the **clear colour**: static `background()`, reactive `background_signal()`, or the theme's `background` (or `Color::TRANSPARENT` when `AppBuilder::transparent(true)` is set with no explicit background; explicit background alpha is preserved when transparent).
19. **`renderer.frame(clear, time)` → `interpolation_alpha(alpha)` → `animated_view_tree(tree)` → `present()`** (running any `SetupContext::on_pre_render` command buffers ahead of Lumina's compositor pass in both windowed and headless runs). `time` comes from the pacer and is frozen while the window is hidden, so continuous animations resume in place. `alpha` is the engine's interpolation fraction between the last two ticks.

### After present

20. **Follow the renderer's display preferences again, then publish text hit-test caches and safe-area insets** for the next build. *Why follow twice:* the renderer reads the system again as `frame()` starts (every frame on macOS, after a change was announced elsewhere), so this frame may have drawn under preferences the build has not seen. Following here re-runs the build, and `about_to_wait` asks for the frame that shows it; without it an idle app would keep its old theme until something else woke it.
21. **Reveal the focused widget.** Edge-triggered on inset or focus change, never continuous, so a user can scroll a field back under the keyboard. Nearest scroll ancestor first, clamp-aware, remainder bubbling outward through the containers' registered signals.
22. **Track IME focus for cursor blink.** Record `output.ime_allowed` for `cursor_blink_next_wake`; on the `false → true` transition, anchor `last_blink_phase` to the current 500 ms window so `about_to_wait` sleeps cleanly to the next boundary instead of firing an immediate no-op blink frame.
23. **Transient surface errors are swallowed.** Occluded, detached, lost, outdated, and timeout recover next frame; only real failures are logged.

---

## Staying asleep

After every batch of events winit calls `about_to_wait`. The runner gathers three inputs and hands them to lumina's `FramePacer`:

| Input | True when |
|---|---|
| `animations_active` | Any spring (a size spring included, through `has_animating_sizes`), overlay, transition, presence ghost, or registered scroll container is still moving (including a scrollbar fading). |
| `has_continuous` | The tree declares time-driven animations (rotate, pulse, breathe) or a continuous `GpuCanvas`, `continuous_redraw()` was requested, or a connected devtools client has enabled frame capture streaming (`get_frame_stats`). Continuous redraw is deliberately expressed this way so a hidden window still stops rendering. |
| `external_deadline` | The earliest of the cursor-blink boundary, the tooltip hover delay, the soonest pending widget timer (`InteractionContext::next_timer_deadline`), the next `on_interval` wake, and the F9 profiler panel's trailing 100 ms refresh deadline (only armed while live frames arrived inside the 10 Hz throttle window). A deadline already in the past passes through unfiltered so the pacer renders immediately. |

Inside the pacer, `needs_frame` also consumes three latched flags: input arrived, a signal was dirtied, or something called `request_frame()`. The runner latches a frame request whenever `needs_rebuild` is set, so a signal write always produces a frame.

| Outcome | Meaning |
|---|---|
| `Pace::Render` | Something needs a frame, or a deadline elapsed. `window.request_redraw()`. |
| `Pace::WakeAt(t)` | Nothing to draw, but a deadline is pending. `ControlFlow::WaitUntil(t)`. |
| `Pace::Sleep` | Nothing pending. `ControlFlow::Wait`; only an OS event wakes the loop. |

Visibility gates all of it. An explicit `Occluded` event pauses the animation clock and drops to deadline-only waking. On platforms that never send one, a surface acquire that reports occlusion or times out infers "hidden", and the pacer probes once a second to notice a reveal. Input or focus counts as reveal evidence, and the reveal frame always renders because the last presented image may be stale.

Wall-clock sources are merged into a single deadline (`earliest_wake`) so the most urgent one wins regardless of which subsystem registered it — a 200 ms blink must not preempt a 50 ms interval. Web never schedules `WaitUntil`: the loop is `requestAnimationFrame`-driven, so blink, tooltips, and intervals fire inside the next frame.

> **Widget timers run on wall-clock time, not the tick loop.** A timer scheduled through `TimerHandle` is a deadline, not simulation, so the runner advances it by real elapsed time (`last_timer_tick`) and `Engine::tick_animations` deliberately leaves it alone. Sharing the fixed-timestep clock would strand it: that clock is reset after an idle period so springs do not replay a burst of catch-up ticks, and a timer would lose exactly the seconds it was waiting on — the loop wakes at the deadline, resets, advances nothing, and sleeps again. Both halves are load-bearing; with only the wake the timer never advances, and with only the clock nothing wakes to advance it. The symptom is a hover-delayed submenu that opens only while the pointer keeps moving. Before `dispatch_to_tree` runs on any input event, the runner also flushes `last_timer_tick` to `now` (ticking any already-active timers first) so a timer newly scheduled by that event — such as a touch long-press, hover delay, or password echo — never inherits the idle gap that elapsed before the event arrived.

> **`on_tick` does not keep the loop alive.** If a tick closure is the only source of activity and touches no signals or animations, the loop idles within a few frames and the closure stops firing. Wall-clock cadence belongs in `on_interval`.

---

## Event dispatch

The order `window_event` handles one OS event:

1. **The pacer observes it** — marks input for interactive events, tracks occlusion, requests a frame on resize, scale, or theme changes. A focus change also requests a frame so focus rings and tooltips update.
2. **`on_window_event`** sees the raw `&WindowEvent`. Observe only; it cannot consume.
3. **Inspector pointer tracking & element picking (feature-gated), then `renderer.dispatch_to_tree(tree, &event)`.** On `CursorMoved`, cursor coordinates feed `InspectorPanel` (or lightweight remote picking under `devtools` without `inspector`). While element picking is active over app content, a left mouse press selects the element under the cursor, broadcasts `SelectionChanged` when `devtools` is enabled, exits one-shot picking, and consumes both the press and its matching release so picking never activates underlying widgets. Otherwise `renderer.dispatch_to_tree(tree, &event)` routes pointer, keyboard, touch, IME, and scroll into the tree (where `ViewTree` also updates the overlay resolver's overlay-aware hover target for tooltips on cursor moves, capture, and `CursorLeft`), followed by `sync_focus_visibility` so themes with `FocusRingTheme::keyboard_only == false` keep pointer-acquired focus visible. Its return records whether the tree consumed the event — for a key, whether the focused view *or any ancestor it bubbled through* consumed it, so a widget that gives Escape no meaning must propagate it for the app's Escape and back to run. Any `StandardCommand` enqueued via `dispatch_command(...)` (for example by clicking a drawn `edit_menu()` item) is drained immediately after tree dispatch through `ViewTree::handle_command` and `AppBuilder::on_command`.
4. **`on_key_event`** closures fire for every press and release with the current modifiers, regardless of focus. (On macOS under `MenuBarStyle::Platform`, keys claimed as native `NSMenuItem` key equivalents deliver only the matching release event to winit, never the press.)
5. **Built-in handling by kind:**
   - *CloseRequested*: ask `on_close`; exit (or on Android background the task via `Activity.moveTaskToBack(true)` so relaunch avoids winit's one-shot `EVENT_LOOP_CREATED` guard) unless it returns `false`. `request_close()` from app code (a Quit shortcut, a menu item) and macOS `Quit` / `⌘Q` from the default app menu are answered the same way, in `about_to_wait` of the same turn, once the handler that called it has returned. Native macOS menu clicks (`muda::MenuEvent`) and any commands they enqueue via `dispatch_command(...)` also drain in `about_to_wait`.
   - *Key press*: F12 toggles `InspectorPanel` (feature `inspector`) or one-shot remote element picking while a devtools client is connected (`devtools` without `inspector`), and F9 toggles the profiler (feature-gated). If the key is **Escape and the tree already consumed it** (a sheet closed, a drag cancelled), stop — closing a modal must not also trigger an app-level Escape. Next, **menu bar shortcuts** from the latest `AppBuilder::menu_bar` run: if the tree already consumed the key (e.g. a focused text field handled `Ctrl+C`), the menu item stands down; otherwise command-class menu shortcuts (`Primary`/`Cmd`/`Ctrl` chords and `F1`–`F12`) fire even while a text widget has IME focus, disabled items claim the chord and do nothing, and a menu item always wins over a colliding `AppBuilder::shortcut` / `global_shortcut` (with a logged warning). Then **global shortcuts**. Then, if `tree_consumed` or the focused widget wants IME, stop — typing never triggers app shortcuts. Then **`on_shortcut_key` interceptors**, then **normal shortcuts**. Finally an unclaimed Escape pops the innermost back scope through `dispatch_back`. The runner never quits on Escape by itself; an app registers a shortcut for that. Discrete system-back keys (`NamedKey::BrowserBack` / `NamedKey::GoBack`, including Android's `Keycode::Back` which winit delivers with `PhysicalKey::Unidentified`, or physical `KeyCode::BrowserBack`) run full `dispatch_back` (topmost overlay first, then innermost back scope); on Android, an unconsumed root-back asks `on_close` and moves the task to the background via `moveTaskToBack(true)`.
   - *Mouse back button*: full system-back dispatch, topmost overlay first, then the innermost back scope.
   - *Resized*: on native targets, once the window, renderer, and `ViewTree` are initialized and no render is already in flight (`!self.rendering`), syncs `renderer.sync_live_resize()` (enabling macOS `CAMetalLayer.presentsWithTransaction` only while `NSWindow.inLiveResize` is true), clears pre-render pacer latches (`pacer.activity().clear_pending()`), and invokes `render_frame()` synchronously so AppKit's CoreAnimation resize transaction and Wayland's `configure`/`ack_configure` commit receive a frame at the exact new size on the same display refresh. During startup, on `wasm32`, or if a re-entrant `Resized` arrives mid-render, stashes `pending_resize` and requests a redraw instead. In `about_to_wait`, `renderer.sync_live_resize()` restores pipelined presentation as soon as an interactive live-resize drag ends.
   - *ModifiersChanged*: cached for shortcut matching.
   - *HoveredFile / DroppedFile / HoveredFileCancelled*: forwarded to `on_file_drop`, one event per file.

The Escape guard is Escape-scoped on purpose. For every other key, global shortcuts still fire even when a widget handled the key.

---

## Where each hook runs

| Hook | Frame step | Access |
|---|---|---|
| `on_setup` | Once in `finish_init` (or headless init), before the first build | `&mut SetupContext` (`size`, `scale_factor`, `compositor`, `device`/`device_arc`, `queue`/`queue_arc`, `register_foreign_texture`, `on_pre_render`, `foreign_textures`, optional `renderer`/`window`) |
| `menu_bar` | Immediately in `finish_init`, then on its own reactive Effect whenever its read signals change | `&AppContext`; syncs native macOS `NSMenu` diffs (`Platform`) or updates the pinned drawn bar component (`Drawn` / non-macOS) |
| `build` | Immediately, then on any dependency change (installed at step 4 or 13) | `&AppContext` (`elapsed`, `shortcuts`, `actions`, `foreign_textures`, `set_title`, optional `window`, `main_thread_sender`) |
| `after_build` | Step 4, after each root swap, before layout | `&mut ViewTree` |
| `on_tick` | Step 7, per 240 Hz tick, after scroll physics | `dt` |
| `on_interval` | Step 8, wall-clock, self-waking | — |
| `after_tick` | Step 10, once per frame after scroll offsets and fades | `&mut ViewTree` |
| `on_frame` | Step 11, once per frame before layout | `&ViewTree` |
| `after_layout` | Step 17, after layout and scroll bounds | `&mut ViewTree` |
| `on_window_event`, `on_key_event`, `on_command`, `shortcut`, `global_shortcut`, `on_close`, `on_file_drop` | Event dispatch, above (`on_command` also drains in `about_to_wait` and frame step 2) | — |

---

## Headless PNG rendering & scripted CLI

On desktop (`not(target_arch = "wasm32")`) with the opt-in `headless` feature enabled (included in `testing` and `cargo ex`), `AppBuilder` can run headlessly through `lumina::HeadlessContext` without opening an OS window or event loop:

- **Programmatic:** `builder.run_headless(config)`, `builder.render_to_png(SnapConfig::new(path))`, or `builder.render_to_png_bytes(config)` (with optional `ScriptAction`s on `SnapConfig::script`).
- **CLI / env auto-dispatch inside `run()`:** activated whenever any headless trigger flag is present — `--snap <path>`, `--script <file.json>`, `--tree <path>`, `--trace <path>`, or `--video <dir>` — together with optional `--scale <f32>`, `--size <W>x<H>`, `--after-ms <u64>`, and `--fps <u32>` (and `LUMINA_CAPTURE_*` env fallbacks). Explicit CLI flags override env vars; when no trigger flag or env var is present, `run()` leaves all arguments untouched for the app.
- **Scripted actions (`--script`):** JSON array (or `{"actions": [...]}`) supporting `move`, `press`, `release`, `click`, `click_key`, `click_label`, `drag`, `key`, `type`, `scroll`, `resize`, `wait`, `snap`, and `tree`. Relative output paths resolve against the script file's directory; `key` events share the runner's shortcut and system-back dispatch (`dispatch_app_key_core`).
- **Tree & trace outputs:** `--tree` serializes the laid-out main `ViewTree` and active overlays (bounds, keys, text, accessibility attributes, focus/hover state) as JSON. `--trace` writes per-frame JSONL records (virtual time, rebuilds, partial patches, animation state, node/overlay counts, and motion discontinuities over `painted_regions()`). `--video` writes numbered PNG frames (`frame_0000.png`, …) for each virtual frame.

The headless driver runs the same frame pipeline (steps 2, 4, 6–11, 14–19) on a deterministic virtual clock (`AppContext::elapsed()`, `on_interval`, widget timers, and 240 Hz fixed ticks all advance by virtual `dt`, never `Instant::now()`). After initial layout and after scripted interactions, it runs a bounded convergence pass (up to 4 passes) if `after_layout` or `apply_measured_sizes` dirtied signals or component subtrees, resolving images before GPU rendering and writing output files atomically through a sibling `.partial` file.

---

## Multi-window runner and per-window isolation

Desktop apps can open additional native windows declaratively at startup (`AppBuilder::with_window(WindowSpec::new(...), build)`) or dynamically at runtime (`cx.open_window(spec, build)` from `on_setup`, button `on_click`, menus, or shortcuts), returning an opaque `WindowId` immediately.

- **Per-window `WindowAmbient` (`src/window_scope.rs`):** `WindowId::PRIMARY` uses the thread's default ambient (preserving compatibility with `viewport()` or state captured before `run()`), while each secondary window owns an isolated `Rc<WindowAmbient>`. Entering `window_event`, `render_frame`, `finish_init_session`, a window's build `Effect`, or any `component()` `Effect` created within that window pushes that window's `WindowAmbient` onto an RAII stack (`enter_ambient`). As a result:
  - `viewport()`, `width_class()`, `safe_area_insets()`, `titlebar_clearance()`, `current_timer()`, `component()` registries and redraw requesters, `scroll_registry`, `TEXT_HIT_CACHE` / geometry revisions, `MEASURED_SIZES` / `MEASURED_SLOTS` / `ANIMATING_SIZE_KEYS`, `POST_BUILD_CALLBACKS`, `PENDING_COMMANDS`, `CARET_BLINK_TICK`, widget key counters/uncontrolled caches, menu caches, rotatable caches, `canvas`/`foreign_viewport` registries, `ToastHost` shortcut focus, `drag_window()`, and `set_window_decorations()` stay completely isolated per window.
  - App-wide state (`ThemeContext`, `preferences()`, `i18n` locale/catalog, `WidgetIcons`, `Breakpoints`, clipboard fallback, and any user-created `Signal<T>`) is shared across all windows. Writing a shared `Signal<T>` in Window B synchronously runs Window A's subscribed build or `component()` `Effect` inside Window A's `WindowAmbient` and immediately calls `window_a.request_redraw()`.
- **Unified multi-window pacing (`about_to_wait`):** `about_to_wait` first drains queued `WindowManager` commands (`Open`, `Close`, `Focus`, `SetTitle`, `SetMacosChrome`), then evaluates `FramePacer::decide` across every open `WindowSession`. Every window returning `Pace::Render` gets `window.request_redraw()`; when no window needs an immediate render, the event loop sleeps with `ControlFlow::WaitUntil(earliest)` using the minimum deadline across all open windows (or `ControlFlow::Wait` if all sleep).
- **Native macOS window chrome (`AppBuilder` / `WindowSpec` / `AppContext` / `titlebar_clearance()`):** `.macos_chrome(...)`, `.unified_titlebar()`, `.traffic_light_inset(x, y)`, and `.macos_vibrancy(material)` configure unified transparent titlebars, relocated traffic lights, behind-window `NSVisualEffectView` vibrancy underlays (automatically enabling `.transparent(true)` on macOS only while leaving non-macOS surfaces opaque unless explicitly opted in), and floating utility windows. Pre-creation `WindowAttributesExtMacOS` flags avoid a frame-0 titlebar flash, `finish_init_session` applies the full `MacosWindowChrome` via `Renderer::apply_macos_chrome` (which refreshes traffic lights on `Resized` / `ScaleFactorChanged`), `AppContext::set_macos_chrome` / `WindowManager::set_macos_chrome` update chrome live at runtime via `WindowCommand::SetMacosChrome`, and the per-window reactive `titlebar_clearance()` signal publishes the active leading clearance for native in-frame controls (`0.0` on non-macOS targets, undecorated windows, standard titlebars, and native macOS full-screen mode).
- **Close semantics (`ClosePolicy`):** Closing a secondary window asks only its `WindowSpec::on_close`, tears down its `WindowSession` (dropping its build `Effect`, clearing its `WindowAmbient` so all component `Effect`s and `Owner`s drop immediately, and closing the OS window), updates the reactive `open_windows_signal()`, and keeps the app running. Closing `WindowId::PRIMARY` exits the app under `ClosePolicy::ExitOnPrimaryClose` (the default, after checking open windows' `on_close` hooks) or closes only the primary window under `ClosePolicy::ExitWhenAllClosed` (exiting once the last open window closes). `request_close()` and macOS `Quit` / `⌘Q` always request an app-wide quit (consulting every open window's `on_close`).
- **DevTools targeting:** `RunnerState` tracks `devtools_target: WindowId` (defaulting to `WindowId::PRIMARY` and falling back to the next open window if primary closes under `ExitWhenAllClosed`) alongside a `window_summaries()` snapshot helper ready for multi-window DevTools protocol commands.

---

## Other threads

Signals are main-thread only. `cx.main_thread_sender()` returns a cloneable `Send` handle wrapping an `mpsc` sender and a winit event-loop proxy. `send(closure)` queues the closure and posts a user event; the runner's `user_event` handler requests a frame, and step 2 of the next frame drains the queue on the main thread, where signal writes trigger rebuilds normally. Component effects use the same idea: the runner installs a redraw requester so an effect firing outside the build cycle can wake the loop.

---

## Desktop, Android, iOS, and web

| Concern | Desktop | Android | iOS | wasm32 |
|---|---|---|---|---|
| Entry point | `run()` (`EventLoop::new()`) | `run_android(app: AndroidApp)` (`with_android_app(app)`) | `run()` (registers `LuminaIosSceneDelegate` before `EventLoop::new()`) | `run()` (`spawn_app`) |
| Running the loop | `run_app` blocks; `run()` returns on exit | `run_app` blocks inside `android_main` | `run_app` enters `UIApplicationMain` | `spawn_app` takes ownership; the browser drives it |
| Renderer creation | Synchronous in `resumed` | Synchronous in `resumed`; `suspended()` drops surface and subsequent `resumed()` calls `resume_window` | Synchronous in `resumed` (attaches `UIWindow` to active `UIWindowScene` at scene bounds) | `spawn_local`; adopted at frame step 1 |
| Initial size | Builder size, then the real inner size is published | Activity window size from Android | Full-screen `UIWindowScene.coordinateSpace.bounds` (ignores desktop `.with_inner_size`) | Browser viewport; canvas styled to fill it |
| Idle | `Wait` / `WaitUntil` | `Wait` / `WaitUntil` | `Wait` / `WaitUntil` | Never schedules `WaitUntil`; deadlines fire in the next rAF frame |
| Startup errors | Returned from `run()` as `AppRunError` | Returned from `run_android()` as `AppRunError` | Logged via `tracing::error!` and returned as `AppRunError` | Logged to the browser console |
| `on_close`, `request_close`, `on_file_drop`, `MainThreadSender` | Available | Available | Available (`on_file_drop` unused on iOS) | Not compiled |
| `on_before_unload` | No-op (`on_close` handles desktop close) | No-op | No-op | Registers browser `beforeunload` guard (`UnloadDecision::Prompt` sets `preventDefault` + `returnValue = ""`) |
| `browser_back` | No-op (Escape / mouse back handle desktop) | No-op (Android `Keycode::Back` handles mobile) | No-op | Routes `window` `popstate` into `dispatch_back` via a single `"__lumina_back"` history sentinel (default `true`; pass `false` for custom URL routers) |
| Time | `web_time::Instant` everywhere — `std::time::Instant` compiles on wasm and panics at runtime | | | |

---

## Invariants worth knowing before you edit the loop

- **The renderer owns the display preferences; the runner only follows.** Colour scheme, motion, transparency and contrast are read and held by the renderer, overrides included. `preferences()` is a copy published at steps 4 and 20, and nothing in lumina-ui reads the system itself. The theme is not switched by the runner: a `ThemeContext` picks its member from `preferences()` whenever it is read, so the only thing a change needs is the rebuild the build Effect's dependency gives it.
- **Resize is re-entrancy-safe and synchronous on native.** `Renderer::handle_window_event` records the new size without calling `surface.configure()` while a surface texture might be alive; on native targets, `WindowEvent::Resized` invokes `render_frame()` synchronously whenever `!self.rendering`, publishing `viewport()` (step 13), reconfiguring the surface inside `Renderer::frame()`, and presenting inside the OS resize transaction (with macOS `presentsWithTransaction` toggled on only while `inLiveResize` is true and restored in `about_to_wait`). Any re-entrant `Resized` that arrives while `self.rendering` is true defers via `pending_resize` to the next redraw.
- **Presence ticks after layout, by the tick loop's simulated time.** Moving it earlier breaks enter and exit springs.
- **Size springs tick inside layout, by the same time.** Their target is this frame's natural layout, so they cannot tick before it; a pin they write lasts one pass, so between frames the layout tree holds the styles as written.
- **Scroll physics runs before `on_tick`; partial updates run after the tick loop; scroll bounds are pushed before `after_layout`.** Widgets built on the scroll registry depend on all three.
- **A scrollbar's auto-hide is a render-time channel, never a rebuild.** The build decides only whether a bar exists; step 10 drives its opacity. A build that reads the bar's opacity — or any other field of the same `ScrollbarState` signal, which the fade writes every tick — rebuilds the whole scroll subtree for each frame of the fade, and every one of those bumps the ViewTree rebuild counter that content-layer caches key on, so the container re-renders its offscreen texture in full fidelity for the length of the fade. Read that state through `bar_build_state`, which projects only the three flags that change what is built.
- **Scroll timelines are driven after layout, never in a build.** A view styled from a scroll `Signal` inside `build` rebuilds every moving tick and paints with the previous frame's offset (the rebuild at step 4 precedes this frame's physics at step 7). `View::scroll_timeline` + `scroll_keyframes` is the engine path: no rebuild, exact offset.
- **The root scroller (`.scroll(true)`, off by default) has fixed keys**, `app-scroll-viewport` and `app-scroll-content`, and is registered like any other container, so reveal and bounds flow through it without special cases. The wrapper is a column chain because in a column heights are main-axis sizes derived from content, which is what lets a tall root produce a scrollable extent; it claims only vertical intent with room to move, so horizontal swipes and edge-pinned scrolls propagate to a pan or outer scroller underneath.
- **Root fill is per axis and touches only `Auto`.** See [Root sizing](LAYOUT_PATTERNS.md#root-sizing-the-app-runner-fills-for-you).
- **Intervals have no cancellation** and clamp `Duration::ZERO` to 1 ms. Check a flag inside the callback to no-op.
- **Shortcuts are gated on IME focus, not any focus.** A focused button does not swallow Ctrl+S; a focused text field does, unless the shortcut is global.
- **DevTools multi-window routing (`feature = "devtools"`).** `RunnerState` publishes the live window inventory (`"primary"`, `"window-1"`, …) to `DevToolsServer` / `WasmDevToolsClient` via `set_windows` and drains `SelectWindow` requests in `about_to_wait` and at the top of `render_frame`, retargeting inspection, synthetic input, and swapchain screenshots to the selected window (clearing stale remote highlights on the previous target and falling back cleanly if the targeted window closes).
