# Rendering Capability Gaps — Remaining Work

Lumina's rendering architecture is SDF-based and material-first: shapes are evaluated analytically per-pixel in GPU shaders, and visual effects (blur, gradients, specular, displacement) are orthogonal material properties — not bolted-on post-processing.

> **Last updated:** 2026-03-11. Gaps 1 (arc rendering), 3 (polygon vertex limit), 4 (path-based clipping + alpha masks), and 5 (SVG rendering) are all resolved. One gap remains: custom shader / user effect pipeline (~1,305 LOC across 2 tiers).

---

## Gap: No Custom Shader / User Effect Pipeline

### What's Missing

All shaders are compiled into the binary. Users cannot write custom fragment shaders, register new pipelines, or extend the material evaluation logic at runtime. The effect vocabulary (blur, gradient, specular, displacement, ripple, reveal) is rich but closed.

### Root Cause

The rendering pipeline dispatches to hardcoded pipelines via a `Pipeline` enum in `src/backend/pipelines/mod.rs`. Materials are a fixed 480-byte struct (`QuadMaterial`) with known fields. The SDF and material shaders are monolithic WGSL files (1515 and 1429 lines respectively). There is no plugin point, no runtime shader compilation, and no bind group extension mechanism.

### Design Principles

Custom shader support is split into two independent tiers based on scope — **screen-space** (post-process) and **element-space** (per-quad). Both tiers follow the same core principle: **user shaders are complete, standalone pipelines that receive textures as input and output color.** Users never inject code into lumina's internal shaders.

This decoupling is critical: lumina's SDF and material shaders (currently ~3,000 lines combined) will continue to evolve. Shader injection (merging user WGSL into the material mega-shader at marked injection points) would create an implicit public API contract on internal shader structure — every renamed variable, reordered evaluation step, or refactored function signature would break user code. Separate-pass composition avoids this entirely. This is the same architecture used by Unity's post-processing stack, Unreal's material graph, and Bevy's render graph.

### Implementation Decomposition

#### Tier 1: Post-Process Effect Slots (screen-space) — ~535 LOC, Medium priority

Chainable post-process passes that run after the main composite, before present. Each pass is a standalone WGSL fragment shader that receives the composite texture and outputs a transformed color. Multiple passes compose via the render plan's existing multi-step execution.

**Shader Interface Contract:**

The user's fragment shader receives a well-defined set of inputs via bind groups. This contract is the true API surface — it must be documented, versioned, and stable:

| Bind Group | Binding | Type | Contents |
|------------|---------|------|----------|
| 0 | 0 | `texture_2d<f32>` | Composite texture (previous pass output, or final composite for first pass) |
| 0 | 1 | `sampler` | Linear filtering sampler |
| 1 | 0 | `uniform` | `PostProcessUniforms { viewport: vec2<f32>, time: f32, cursor_x: f32, cursor_y: f32, cursor_pressure: f32, pass_index: u32, _pad: u32 }` |
| 2 | 0 | `uniform` | User-defined uniforms (opaque byte buffer, user's responsibility to match layout) |

The user provides a WGSL fragment function with signature:
```wgsl
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32>
```

**Ordering:** Each post-process pass has an explicit `priority: i32`. Passes execute in ascending priority order. This allows framework authors (e.g., lumina-ui theme authors) to layer effects predictably — a theme's color grading at priority 100 won't fight with an accessibility filter at priority 1000.

| File | Change | LOC |
|------|--------|-----|
| `lumina/src/backend/pipelines/post_process.rs` | `PostProcessPipeline` struct: compiles user WGSL into a render pipeline. Owns uniform buffer, bind group layouts, sampler. `encode_pass()` records a full-screen quad render pass. Caches compiled pipelines by shader source hash. | ~220 |
| `lumina/src/backend/shaders/post_process.wgsl` | Vertex shader for full-screen quad (shared across all post-process passes). Documents the bind group contract with inline comments. | ~40 |
| `lumina/src/compositor/render/plan.rs` | `Effect::PostProcess { pipeline_id, priority }` variant. Damage propagation: pass-through (post-process doesn't change damage bounds). | ~30 |
| `lumina/src/compositor/render/executor.rs` | Match `Effect::PostProcess`, resolve source/target textures, call `encode_pass()`. | ~40 |
| `lumina/src/compositor/compositor.rs` | `post_process_passes: Vec<PostProcessPass>` on `CompositorResources`. Insert post-process steps into render plan after composite, sorted by priority. | ~50 |
| `lumina/src/api/mod.rs` | `Renderer::add_post_process(wgsl_source: &str, priority: i32) -> Result<PostProcessId>`, `Renderer::remove_post_process(id)`, `Renderer::set_post_process_uniforms(id, &[u8])` | ~50 |
| Error handling | WGSL compilation errors surfaced as `Result<_, ShaderCompileError>` with source location info | ~25 |
| Tests | Passthrough identity, custom tint, chained passes (tint + vignette), priority ordering, compilation error recovery, uniform upload | ~80 |
| **Subtotal** | | **~535** |

**Near-term value:** Accessibility color filters (daltonize, protanopia/deuteranopia simulation, high contrast) — aligned with lumina's "accessibility is non-negotiable" principle.

#### Tier 2: Per-Quad Custom Pipelines (element-space) — ~770 LOC, Future priority

Per-element custom effects via **separate render-to-texture passes** — not shader injection. When a quad has a custom pipeline assigned, the compositor renders it to an intermediate RTT, runs the user's standalone shader pipeline on that texture, and composites the result back at the quad's screen position.

**Architecture:**

```
Step N:   Render quad (SDF pipeline) → RTT(custom_N)
Step N+1: Run user's standalone pipeline on RTT(custom_N) → RTT(custom_N)
Step N+2: Blit RTT(custom_N) → Output at quad's screen-space rect
```

The user writes a **complete shader** — vertex + fragment — that receives the rendered quad as a texture. It is a black box to lumina. The user's shader has its own bind group (group 3, currently free) for custom uniforms and textures, fully independent of lumina's internal bind group layout.

**Shader Interface Contract:**

| Bind Group | Binding | Type | Contents |
|------------|---------|------|----------|
| 0 | 0 | `texture_2d<f32>` | Rendered quad texture (SDF output for this element) |
| 0 | 1 | `sampler` | Linear filtering sampler |
| 1 | 0 | `uniform` | `CustomPipelineUniforms { quad_size: vec2<f32>, time: f32, cursor_x: f32, cursor_y: f32, cursor_pressure: f32, _pad: vec2<f32> }` |
| 2 | 0..N | user-defined | User uniforms, textures, storage buffers (user's responsibility) |

| File | Change | LOC |
|------|--------|-----|
| `lumina/src/backend/pipelines/custom.rs` | `CustomPipeline` struct: compiles user WGSL into a complete render pipeline with user-defined bind group layout. Uniform buffer for `CustomPipelineUniforms`. `encode_effect()` renders full-screen quad with user shader. Pipeline cache keyed by shader source hash. | ~250 |
| `lumina/src/backend/pipelines/registry.rs` | `Pipeline::Custom(CustomPipelineId)` variant. Custom pipelines registered separately from preset pipelines — they don't participate in `PipelineSet` pre-warming (compiled on first use or explicit warm-up call). | ~30 |
| `lumina/src/compositor/render/plan.rs` | `Effect::CustomPipeline { pipeline_id, source: RenderTarget, quad_rect: [u32; 4] }` variant. Damage propagation: bounded to quad rect. | ~30 |
| `lumina/src/compositor/render/executor.rs` | Match `Effect::CustomPipeline`: render source quad to RTT, run custom pipeline, blit result to output. RTT allocated from a pool (reused across frames, sized to quad bounds). | ~80 |
| `lumina/src/compositor/compositor.rs` | `custom_pipelines: HashMap<CustomPipelineId, CustomPipeline>` on `CompositorResources`. During render plan construction, detect quads with `custom_pipeline_id` and insert RTT → custom → blit steps. | ~70 |
| `lumina/src/compositor/resources.rs` | RTT pool for per-quad intermediate textures. Power-of-two size buckets to minimize allocations. Textures reused across frames via LRU. | ~120 |
| `lumina/src/api/mod.rs` | `Renderer::register_custom_pipeline(wgsl_source: &str, bind_group_layout: &[BindingDescriptor]) -> Result<CustomPipelineId>`. `Style::custom_pipeline(id: CustomPipelineId)`. `Renderer::set_custom_uniforms(id, &[u8])`. | ~60 |
| Error handling | WGSL compilation errors, bind group validation, RTT allocation failure | ~30 |
| Tests | Identity passthrough, custom tint per-quad, multiple quads with different pipelines, RTT pool reuse, pipeline cache hit/miss, error recovery | ~100 |
| **Subtotal** | | **~770** |

**Complexity: Tier 1 is Medium, Tier 2 is Medium-High.** Tier 1 is a contained addition — one new pipeline type, render plan integration, priority-ordered chaining. Tier 2 introduces RTT pooling and per-quad render plan modification, but follows the same architectural pattern as the existing backdrop blur system (render subset → intermediate texture → effect → composite back).

### Why Not Shader Injection?

1. **Maintenance trap.** Every injection point becomes an implicit public API contract on internal shader structure. The material shader (1,429 lines) will continue to evolve — renamed variables, reordered evaluation, refactored functions would all break user code.
2. **Unnecessary complexity.** Runtime shader composition (parsing WGSL, merging at injection points, validating, caching by hash) is fragile and hard to debug.
3. **Industry consensus.** Game engines (Unity, Unreal, Bevy) all use separate-pass composition for custom effects — decoupling user code from engine internals allows both to evolve independently.

The separate-pass approach has a small per-quad cost (one extra RTT + blit per custom-pipeline quad), but this is bounded by the number of quads using custom pipelines — typically single digits in a UI frame. The RTT pool amortizes allocation cost across frames.

### What This Enables

| User Story | Tier | Description |
|------------|------|-------------|
| **Accessibility filters** (daltonize, high contrast) | 1 | Post-process color transformation |
| **Custom color grading** | 1 | Post-process pass with user LUT or color math |
| **CRT / retro effects** | 1 | Scanline + chromatic aberration in post-process |
| **Vignette** | 1 | Radial darkening in post-process |
| **Transition effects** (page curl, dissolve) | 1 | Custom shader driven by animation progress |
| **Theme-specific effects** | 1 | Theme authors can ship custom post-process shaders |
| **Game UI effects** (energy shields, holographic) | 2 | Arbitrary per-quad procedural effects via standalone pipeline |
| **Data visualization shaders** (heatmaps, contour plots) | 2 | Custom pipeline per visualization quad |

---

## Summary

| Tier | Approach | LOC | Priority |
|------|----------|-----|----------|
| Post-process effect slots (screen-space) | Chainable post-process passes | ~535 | Medium |
| Per-quad custom pipelines (element-space) | Separate RTT + user shader pass | ~770 | Future (Phase 12: Bevy) |
| **Total remaining** | | **~1,305** | |
