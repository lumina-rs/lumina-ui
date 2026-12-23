# DevTools Integration Plan

> **Status:** COMPLETE for `lumina-ui` (`DevToolsServer` wired once in `AppRunner` behind the `devtools` feature; MCP tools, tracing, frame capture, and debug overlay live in `lumina-devtools`). Raw `lumina` examples remain standalone by design (`lumina` cannot depend on `lumina-devtools`).

Integrate `lumina-devtools` MCP server with all Lumina ecosystem examples so that AI agents can launch, inspect, and interact with demos programmatically — regardless of which project (lumina, lumina-ui, or third-party) the examples live in.

## Background

`lumina-devtools` (`<workspace>/lumina-devtools`) provides an MCP server (`lumina-mcp`) that exposes 13 tools: `launch`, `connect`, `list_elements`, `click`, `hover`, `type_text`, `press_key`, `scroll`, `screenshot`, `wait_for_idle`, `get_frame_stats`, `set_debug_overlay`, `get_tracing_snapshot`. It works by connecting to a running app's DevTools WebSocket server on port 9229.

Since the tracing integration landed (2026-03-11), `lumina-devtools` also provides:
- **`TracingForwarder`** — a `tracing::Layer` that captures spans/events from lumina and streams them over the WebSocket as `SpanOpen`, `SpanClose`, and `TracingEvent` protocol messages. Controlled by an `AtomicBool` flag (default off), with target-prefix and level filtering.
- **Frame capture streaming** — `FrameCapture` protocol messages with per-frame quad counts, text region counts, render target counts, and per-phase breakdowns.
- **Debug overlay modes** — `SetDebugOverlay` command to switch GPU visualization: `none`, `z_index`, `render_layer`, `material_id`, `wireframe`.

lumina-ui's app runner (`src/app.rs`) embeds `DevToolsServer` behind the `devtools` feature, so every `AppBuilder` example gets it without per-example wiring. No lumina example embeds it: lumina cannot depend on lumina-devtools (circular), and its examples use the in-process `Inspector` overlay (F12 key) behind `#[cfg(feature = "devtools")]`, which exposes no WebSocket for the MCP server to connect to.

Both projects' examples follow the identical `App` struct + `ApplicationHandler` pattern from winit, making the DevToolsServer wiring mechanical and uniform.

## Goals

1. Examples in both lumina and lumina-ui start a DevTools WebSocket server when built with the appropriate feature flag
2. The MCP `launch` tool can target any project directory and pass feature flags
3. `list_elements` returns the full widget tree including overlay content (open menus, select dropdowns, tooltips)
4. Zero impact on normal builds — devtools code is fully behind `#[cfg]` gates

## Architecture

The dependency graph is one-directional — no circular dependencies:

```
lumina-devtools
├── depends on: lumina (with dev-tools feature)
│
lumina (optional dep on lumina-devtools, behind feature gate)
├── examples use: DevToolsServer when feature enabled
│
lumina-ui (optional dep on lumina-devtools, behind feature gate)
├── depends on: lumina
├── examples use: DevToolsServer when feature enabled
```

Both lumina and lumina-ui independently add `lumina-devtools` as an optional dependency. The MCP server's `launch` tool uses a `project_dir` parameter to target whichever project the agent is working in.

## Changes

### 1. Feature flags and dependencies in both projects

**lumina `Cargo.toml`:**

lumina already has `dev-tools` for Inspector/protocol types. Add a new feature that also pulls in the WebSocket server:

```toml
[features]
dev-tools = ["dep:serde", "dep:serde_json", "dep:toml", "dep:notify"]  # existing
devtools-server = ["dev-tools", "dep:lumina-devtools"]                   # new

[dependencies]
lumina-devtools = { path = "../lumina-devtools", optional = true, default-features = false, features = ["websocket"] }
```

**lumina-ui `Cargo.toml`:**

```toml
[features]
devtools = ["lumina/devtools-server", "dep:lumina-devtools"]

[dependencies]
lumina-devtools = { path = "../lumina-devtools", optional = true, default-features = false, features = ["websocket"] }
```

lumina-ui's `devtools` feature transitively enables lumina's `devtools-server` (which enables `dev-tools`), so `ViewTree::snapshot()` and serde derives are available.

### 2. Embed DevToolsServer in examples — both projects

The wiring is identical in every example across both projects. All examples share the `App` struct + `ApplicationHandler` pattern.

**In the struct:**
```rust
#[cfg(feature = "devtools-server")]  // lumina examples
// or
#[cfg(feature = "devtools")]         // lumina-ui examples
devtools: Option<lumina_devtools::DevToolsServer>,
```

**In `resumed()` (after window/renderer created):**
```rust
#[cfg(feature = "...")]
{
    let mut dt = lumina_devtools::DevToolsServer::new(9229);
    let _ = dt.start();
    self.devtools = Some(dt);
}
```

**In `RedrawRequested` (after layout, before frame present):**
```rust
#[cfg(feature = "...")]
if let (Some(dt), Some(tree)) = (&self.devtools, &self.view_tree) {
    dt.broadcast_snapshot(tree);
    dt.process_commands(|cmd| {
        use lumina_devtools::protocol::InspectorCommand;
        match cmd {
            InspectorCommand::EnableFrameCapture => dt.enable_frame_capture(),
            InspectorCommand::DisableFrameCapture => dt.disable_frame_capture(),
            InspectorCommand::EnableTracing { level, target } => {
                dt.enable_tracing();
                // TracingForwarder level/target are set via the forwarder ref (see section 2a)
            }
            InspectorCommand::DisableTracing => dt.disable_tracing(),
            InspectorCommand::SetDebugOverlay { mode } => {
                // Forward to renderer — requires lumina to expose set_debug_overlay()
            }
            other => {
                // Core inspector commands (Highlight, Select, etc.) handled by lumina
            }
        }
    });
}
```

**Note:** Frame capture broadcast is handled by the `on_frame_capture` callback registered in `resumed()` (see section 2b), not per-frame in the render loop.

**In the constructor:**
```rust
#[cfg(feature = "...")]
devtools: None,
```

**Scope:** ~20 lines per example. lumina has ~30 examples, lumina-ui has 10.

lumina examples that already use `#[cfg(feature = "dev-tools")]` for the local Inspector should keep that — Inspector (F12 overlay) and DevToolsServer (remote WebSocket) are complementary features.

### 2a. Install TracingForwarder as a tracing layer

The `TracingForwarder` must be installed as a `tracing::Layer` on the subscriber for `get_tracing_snapshot` to receive data. This changes how examples initialize tracing.

**In `main()` or `resumed()`, after `DevToolsServer::start()`:**
```rust
#[cfg(feature = "...")]
{
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    let trace_tx = dt.tracing_sync_sender(4096)
        .expect("devtools server must be started first");
    let enabled_flag = dt.tracing_enabled_flag();
    let forwarder = lumina_devtools::TracingForwarder::new(trace_tx, enabled_flag);

    tracing_subscriber::registry()
        .with(forwarder)
        .with(tracing_subscriber::fmt::layer()) // keep console output
        .init();
}
```

`tracing_sync_sender(capacity)` creates a bounded `sync_channel` and spawns a lightweight bridge thread that drains it into the main outbound WebSocket channel. This preserves ring-buffer back-pressure (when full, `TracingForwarder` silently drops the oldest entry via `try_send`) while routing tracing messages through the existing broadcast path. No per-frame drain loop needed in examples.

If the example already calls `tracing_subscriber::fmt::init()`, replace it with the layered setup above.

### 2b. Lumina renderer APIs (both already exist)

**Debug overlay (resolved):** Lumina already has full debug overlay support behind the `debug-overlay` feature flag:

- `DebugOverlayMode` enum: `None`, `ZIndexHeatmap`, `RenderLayerView`, `MaterialIdView`, `Wireframe`
- `Compositor::set_debug_overlay(mode: DebugOverlayMode)` and `Compositor::debug_overlay()` getter
- Accessible via `renderer.compositor_mut().set_debug_overlay(mode)`
- Shader-side implementation in `sdf.wgsl` — all 5 modes fully implemented (heatmaps, wireframe SDF edges, etc.)
- Existing example: `examples/performance/debug_overlay_demo.rs`

The `process_commands` handler converts the string mode from the protocol to `DebugOverlayMode`:

```rust
InspectorCommand::SetDebugOverlay { mode } => {
    use lumina::DebugOverlayMode;
    let overlay = match mode.as_str() {
        "z_index" => DebugOverlayMode::ZIndexHeatmap,
        "render_layer" => DebugOverlayMode::RenderLayerView,
        "material_id" => DebugOverlayMode::MaterialIdView,
        "wireframe" => DebugOverlayMode::Wireframe,
        _ => DebugOverlayMode::None,
    };
    renderer.compositor_mut().set_debug_overlay(overlay);
}
```

**Frame capture (resolved):** `FrameCapture` is populated via a callback pattern, not a getter:

- `Compositor::on_frame_capture(callback: impl Fn(&FrameCapture) + Send + 'static)` — registers a callback fired each frame
- No `last_frame_capture()` getter exists; the callback is the only access point
- `FrameCapture` contains: `frame_number`, `timestamp`, `phases: Vec<CapturePhase>`, `quad_count`, `text_region_count`, `render_target_count`

For devtools integration, register the callback to forward captures to `DevToolsServer`:

```rust
#[cfg(feature = "...")]
{
    let dt_ref = /* shared reference to DevToolsServer */;
    renderer.compositor_mut().on_frame_capture(move |capture| {
        dt_ref.broadcast_frame_capture(capture);
    });
}
```

This replaces the per-frame `broadcast_frame_capture` call shown in section 2 — the callback fires automatically. The `DevToolsServer::frame_capture_enabled` flag still gates whether the message is actually serialized and sent.

**Feature flags required:** lumina's `devtools-server` feature should also enable `debug-overlay` so that both capabilities are available together:

```toml
devtools-server = ["dev-tools", "debug-overlay", "dep:lumina-devtools"]
```

### 3. lumina-devtools app_launcher.rs — support `--features` and `project_dir`

**File:** `<workspace>/lumina-devtools/src/mcp/app_launcher.rs`

The `launch()` method currently hardcodes `["run", "--release", "--example", example]` and uses a fixed `project_dir` resolved once from `LUMINA_PROJECT_DIR`. It needs two additions:

- **`features`**: optional cargo features to pass through (e.g., `"devtools"`, `"devtools-server"`)
- **`project_dir`**: per-call directory override, essential for git worktrees where the code lives at a different path than the default

```rust
pub async fn launch(
    &mut self,
    example: &str,
    features: Option<&str>,
    project_dir: Option<&str>,
) -> Result<(), LaunchError> {
    let dir = project_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| self.project_dir.clone());
    if !dir.exists() {
        return Err(LaunchError::ProjectNotFound(dir));
    }
    let mut args = vec!["run", "--release", "--example", example];
    if let Some(f) = features {
        args.push("--features");
        args.push(f);
    }
    let child = tokio::process::Command::new("cargo")
        .args(&args)
        .current_dir(&dir)
        // ...
}
```

**File:** `<workspace>/lumina-devtools/src/mcp/server.rs`

Add fields to `LaunchParams`:

```rust
#[derive(Debug, Deserialize, JsonSchema)]
pub struct LaunchParams {
    pub example: String,
    pub timeout_secs: Option<u64>,
    /// Cargo features to enable (e.g., "devtools" or "devtools-server").
    pub features: Option<String>,
    /// Project directory override. Useful when targeting a different project
    /// (lumina vs lumina-ui) or a git worktree. If omitted, uses
    /// LUMINA_PROJECT_DIR or the default.
    pub project_dir: Option<String>,
}
```

### 4. lumina-devtools broadcast — include overlay trees in snapshot

**File:** `<workspace>/lumina-devtools/src/websocket.rs`

`broadcast_snapshot` currently calls `view_tree.snapshot()` which only walks the main tree. Overlay content (open menus, select dropdowns, tooltips, modals) lives in separate `OverlayLayer` ViewTrees. These are accessible via `view_tree.overlays()`, and each `OverlayLayer` has a public `tree: ViewTree` field.

Merge overlay snapshots into the root:

```rust
pub fn broadcast_snapshot(&self, view_tree: &ViewTree) {
    let mut root = view_tree.snapshot();
    for layer in view_tree.overlays() {
        root.children.push(layer.tree.snapshot());
    }
    // ... serialize and broadcast root
}
```

This makes `list_elements` return open dropdown menus, select options, tooltip content, and modal dialogs. Agents can then `click` by label on items inside open overlays.

**Note:** Overlay ViewTrees are positioned in screen-absolute coordinates during `resolve_dropdown`, so `element_center()` calculations in the MCP client should work correctly. Verify during implementation.

### 5. Update CLAUDE.md in both projects

**lumina-ui `CLAUDE.md`:**

```json
{
  "mcpServers": {
    "lumina-ui": {
      "command": "cargo",
      "args": ["run", "--features", "mcp", "--bin", "lumina-mcp"],
      "cwd": "<workspace>/lumina-devtools",
      "env": { "LUMINA_PROJECT_DIR": "<workspace>/lumina-ui" }
    }
  }
}
```

Agents call `launch` with `features: "devtools,overlays"` for full widget + overlay support.

**lumina `CLAUDE.md`:**

```json
{
  "mcpServers": {
    "lumina": {
      "command": "cargo",
      "args": ["run", "--features", "mcp", "--bin", "lumina-mcp"],
      "cwd": "<workspace>/lumina-devtools",
      "env": { "LUMINA_PROJECT_DIR": "<workspace>/lumina" }
    }
  }
}
```

Agents call `launch` with `features: "devtools-server"` for lumina examples.

**Document all 13 MCP tools in both CLAUDE.md files:**

| Tool | Purpose |
|------|---------|
| `launch` | Start an example with feature flags |
| `connect` | Connect to an already-running app |
| `list_elements` | Widget tree with IDs, types, labels, bounds |
| `click` | Click by element ID, label, or coordinates |
| `hover` | Hover (also triggers devtools highlight) |
| `type_text` | Simulated keyboard text input |
| `press_key` | Press a key (enter, tab, escape, arrows, etc.) |
| `scroll` | Mouse wheel scroll |
| `screenshot` | Capture PNG screenshot |
| `wait_for_idle` | Wait for animations to settle |
| `get_frame_stats` | Capture render frame statistics (draw calls, quad counts, phase durations) |
| `set_debug_overlay` | GPU debug visualization (z_index, render_layer, material_id, wireframe) |
| `get_tracing_snapshot` | Capture a burst of tracing spans/events for performance analysis |

## Implementation Order

1. ~~**lumina-devtools: `launch` tool params** (features + project_dir) — unblocks everything, no breaking changes~~ **DONE** (2026-03-11)
2. ~~**lumina-devtools: overlay snapshot merging** — `list_elements` sees overlay content~~ **DONE** (2026-03-11)
3. ~~**lumina-devtools: tracing integration** — `TracingForwarder` layer, frame capture streaming, debug overlay commands, 3 new MCP tools~~ **DONE** (2026-03-11)
4. **lumina: Cargo.toml `devtools-server` feature** + one example wired up — prove it works
   - Feature: `devtools-server = ["dev-tools", "debug-overlay", "dep:lumina-devtools"]`
   - Includes: `DevToolsServer` start, `broadcast_snapshot`, command handling (debug overlay via `compositor_mut()`), `TracingForwarder` layer install, frame capture callback registration
   - Prerequisite: add `DevToolsServer::tracing_sync_sender()` to lumina-devtools (small change)
   - Status: the feature exists as a pass-through (`devtools-server = ["devtools", "debug-overlay"]`) because lumina cannot depend on lumina-devtools; `tracing_sync_sender` landed. No lumina example is wired, and whether any should be (lumina has no runner to wire once) is an open call.
5. ~~**lumina-ui: Cargo.toml `devtools` feature** + one example wired up — prove it works~~ **DONE** — wired once in the app runner (`src/app.rs`: `DevToolsServer::new(9229)`, `start_with_tracing()`, per-frame `tick`), so the per-example boilerplate in §2 is superseded
6. **Remaining examples** — lumina-ui: moot (runner-level). lumina: open, only if step 4 resolves in favor of per-example wiring
7. **CLAUDE.md updates in both projects** — document all 15 tools for agents. lumina-ui's covers the interaction tools but not `connect`, `get_frame_stats`, `set_debug_overlay`, `get_tracing_snapshot`, or the `features` / `project_dir` launch parameters

Steps 4-5 can be done in parallel. All required lumina APIs already exist — no new renderer methods needed.

## Verification

### Widget inspection (lumina-ui):
```
launch(example: "menu_demo", features: "devtools,overlays",
       project_dir: "<workspace>/lumina-ui")
screenshot()                          → see the menu demo window
list_elements()                       → see Menu Demo label, menu bar titles
click(label: "File")                  → open File menu
list_elements()                       → see File menu items in overlay
press_key(key: "escape")              → close menus
```

### Widget inspection (lumina):
```
launch(example: "backdrop_demo", features: "devtools-server",
       project_dir: "<workspace>/lumina")
screenshot()                          → see the backdrop demo
list_elements()                       → see widget tree
click(x: 200, y: 150)                → interact with demo
```

### Performance profiling:
```
launch(example: "widgets_demo", features: "devtools",
       project_dir: "<workspace>/lumina-ui")
get_frame_stats(frame_count: 30)      → see draw call counts, quad counts, phase durations
get_tracing_snapshot(                  → capture compositor/layout span timings
  duration_ms: 500,
  target: "lumina::compositor"
)
```

### Debug visualization:
```
set_debug_overlay(mode: "wireframe")  → switch to wireframe rendering
screenshot()                          → visually verify wireframe mode
set_debug_overlay(mode: "z_index")    → switch to z-index heatmap
screenshot()                          → verify z-ordering visualization
set_debug_overlay(mode: "none")       → restore normal rendering
```

### Tracing during interaction:
```
get_tracing_snapshot(                  → start a 2-second capture
  duration_ms: 2000,
  level: "trace",
  target: "lumina"
)
# (interact with the app during the capture window)
                                      → see span hierarchy: layout → resolve → composite → render
                                      → per-span durations in microseconds
```

### In a worktree:
```
launch(example: "menu_demo", features: "devtools,overlays",
       project_dir: "/Users/you/Dev/lumina-ui-my-branch")
```

## Resolved Questions

All three open questions have been investigated against the lumina codebase (2026-03-11):

- **TracingForwarder channel plumbing:** `TracingForwarder::new()` takes `SyncSender<String>` (bounded); `DevToolsServer::tracing_sender()` returns `Option<Sender<String>>` (unbounded). **Resolution:** Add `DevToolsServer::tracing_sync_sender(capacity: usize) -> Option<SyncSender<String>>` that creates a bounded channel sharing the outbound broadcast path. This preserves ring-buffer back-pressure. One small change in lumina-devtools, no per-example boilerplate.

- **Debug overlay API:** Fully implemented in lumina behind the `debug-overlay` feature flag. `DebugOverlayMode` enum (5 modes), `Compositor::set_debug_overlay()` / `debug_overlay()`, shader-side rendering in `sdf.wgsl`, working example at `examples/performance/debug_overlay_demo.rs`. **Resolution:** No new APIs needed. Access via `renderer.compositor_mut().set_debug_overlay(mode)`. Just ensure `devtools-server` feature enables `debug-overlay`.

- **Frame capture access:** `FrameCapture` is populated via callback — `Compositor::on_frame_capture(callback)` — not a getter. Fires each frame when registered, contains `frame_number`, `phases`, `quad_count`, `text_region_count`, `render_target_count`. **Resolution:** No new APIs needed. Register the callback in `resumed()` to forward captures to `DevToolsServer::broadcast_frame_capture()`. The `frame_capture_enabled` flag on DevToolsServer gates actual serialization.

## Non-Goals

- **No runtime auto-detection.** Examples don't check env vars to start devtools. The feature flag is the toggle.
- **No MCP protocol changes.** The existing `WidgetSnapshot` / `InspectorCommand` format is sufficient. The tracing protocol extensions (`SpanOpen`, `SpanClose`, `TracingEvent`, `FrameCapture`) are already landed.
- **No devtools in libraries.** Neither lumina nor lumina-ui depend on devtools at the library level. Only examples use it, gated behind features.
- **No breaking the local Inspector.** lumina examples that use `#[cfg(feature = "dev-tools")]` for the F12 overlay keep that. DevToolsServer is additive.
- **No always-on tracing.** The `TracingForwarder` is default-off (`AtomicBool` flag). It only starts forwarding when an MCP client sends `EnableTracing`. Zero overhead when no client is profiling.
