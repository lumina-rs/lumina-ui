//! Optional offscreen GPU rendering, [`FidelityReport`] verification,
//! same-run reftests, and render-review capture for [`TestHarness`](super::TestHarness).

use std::env;

use lumina::{
    Dropped, FidelityReport, HeadlessAdapter, HeadlessConfig, HeadlessContext, SystemPreferences,
};

use crate::theme::ThemeContext;

use super::clock::FIXED_TICK_HZ;
use super::{RenderBackend, TestError, TestHarness};

pub use lumina::testing::{Fuzz, RenderDiff, RenderMismatch};

/// An offscreen GPU-rendered frame produced by [`TestHarness::render`].
#[derive(Debug, Clone)]
pub struct RenderedFrame {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    fidelity: FidelityReport,
}

impl RenderedFrame {
    /// Raw RGBA8 pixel bytes in sRGB order, row by row (`4 * width * height`).
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Physical pixel dimensions `(width, height)`.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns the RGBA8 pixel at `(x, y)`, or `None` if out of bounds.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize)
            .checked_mul(self.width as usize)?
            .checked_add(x as usize)?
            .checked_mul(4)?;
        let slice = self.pixels.get(idx..idx + 4)?;
        Some([slice[0], slice[1], slice[2], slice[3]])
    }

    /// Returns the [`FidelityReport`] captured for this frame.
    pub fn fidelity(&self) -> &FidelityReport {
        &self.fidelity
    }
}

pub(crate) fn create_headless_context(
    logical_width: u32,
    logical_height: u32,
    scale: f32,
    preferences: SystemPreferences,
    adapter: Option<HeadlessAdapter>,
) -> Result<HeadlessContext, TestError> {
    let scale = scale.max(0.001);
    let phys_w = ((logical_width.max(1) as f32) * scale).round().max(1.0) as u32;
    let phys_h = ((logical_height.max(1) as f32) * scale).round().max(1.0) as u32;

    // Rgba8Unorm (not -Srgb) selects gamma-sRGB compositing via
    // BlendSpace::of_format — matching `lumina-ui`'s windowed app runner.
    let cfg = HeadlessConfig::new(phys_w, phys_h)
        .scale_factor(scale)
        .with_text()
        .bundled_fonts_only()
        .format(wgpu::TextureFormat::Rgba8Unorm)
        .adapter(adapter.unwrap_or_else(default_adapter))
        .preferences(preferences);

    let mut ctx =
        pollster::block_on(HeadlessContext::new(cfg)).map_err(|e| TestError::Gpu(e.to_string()))?;

    ctx.compositor_mut()
        .set_family_default_features(
            crate::theme::system_font_family(),
            crate::theme::system_font_features(),
        )
        .map_err(|e| TestError::Gpu(e.to_string()))?;

    let _ = lumina::testing::record_renderer(ctx.adapter_info());
    Ok(ctx)
}

fn default_adapter() -> HeadlessAdapter {
    if env::var("LIBGL_ALWAYS_SOFTWARE").is_ok() {
        HeadlessAdapter::Software
    } else {
        HeadlessAdapter::from_env()
    }
}

impl TestHarness {
    /// Explicitly permits `kind` drops in subsequent [`render`](Self::render)
    /// frames, recording `reason` for auditability.
    pub fn allow_dropped(
        &mut self,
        kind: Dropped,
        reason: &'static str,
    ) -> Result<&mut Self, TestError> {
        match &mut self.backend {
            RenderBackend::Gpu { ctx } => {
                ctx.allow_dropped(kind, reason);
                Ok(self)
            }
            RenderBackend::Cpu(_) => Err(TestError::Gpu(
                "allow_dropped requires a GPU-enabled TestHarness (use TestConfig::gpu(true) or TestHarness::new_gpu)".to_owned(),
            )),
        }
    }

    /// Renders the current laid-out tree to an offscreen RGBA8 frame,
    /// enforcing that no unexpected content was dropped unless permitted via
    /// [`allow_dropped`](Self::allow_dropped).
    pub fn render(&mut self) -> Result<RenderedFrame, TestError> {
        let clear = self.resolve_clear_color();
        let time = self.virtual_elapsed.get().as_secs_f64();
        let alpha = ((self.tick_accumulator * FIXED_TICK_HZ) as f32).clamp(0.0, 1.0);
        let scale = self.scale;

        let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
        let RenderBackend::Gpu { ctx } = &mut self.backend else {
            return Err(TestError::Gpu(
                "render() requires a GPU-enabled TestHarness (use TestConfig::gpu(true) or TestHarness::new_gpu)".to_owned(),
            ));
        };

        ctx.resolve_images(tree, scale);
        #[cfg(feature = "app-runner")]
        if let Some(hooks) = self.app_hooks.as_mut() {
            hooks.foreign_textures.flush_headless(ctx);
            if !hooks.pre_render_fns.is_empty() {
                let mut cmds = Vec::new();
                for cb in &mut hooks.pre_render_fns {
                    if let Some(cmd) = cb(ctx.device(), ctx.queue()) {
                        cmds.push(cmd);
                    }
                }
                if !cmds.is_empty() {
                    ctx.queue().submit(cmds);
                }
            }
        }
        let pixels = ctx
            .frame(clear)
            .time(time)
            .interpolation_alpha(alpha)
            .animated_view_tree(tree)
            .render()
            .map_err(|e| {
                let fidelity = ctx.last_fidelity_report();
                if fidelity.dropped_kinds().next().is_some() {
                    TestError::DroppedContent(fidelity)
                } else {
                    TestError::Gpu(e.to_string())
                }
            })?;
        let fidelity = ctx.last_fidelity_report();
        let hit_caches = ctx.compositor().text_hit_caches().clone();
        crate::set_text_hit_cache(hit_caches);
        let (width, height) = ctx.dimensions();

        Ok(RenderedFrame {
            pixels,
            width,
            height,
            fidelity,
        })
    }

    /// Compares two same-run [`RenderedFrame`]s using
    /// [`lumina::testing::compare_renders`].
    pub fn compare_renders(
        &self,
        name: &str,
        actual: &RenderedFrame,
        reference: &RenderedFrame,
        fuzz: Fuzz,
    ) -> Result<RenderDiff, TestError> {
        if actual.size() != reference.size() {
            return Err(TestError::RenderMismatch(format!(
                "{name}: frame size mismatch ({:?} vs {:?})",
                actual.size(),
                reference.size()
            )));
        }
        let (w, h) = actual.size();
        lumina::testing::compare_renders(name, actual.pixels(), reference.pixels(), w, h, fuzz)
            .map_err(|m| TestError::RenderMismatch(m.to_string()))
    }

    /// Collects `frame` into the render-review directory when
    /// `LUMINA_RENDER_DIR` is set, returning the written path if captured.
    pub fn capture_for_review(
        &self,
        name: &str,
        frame: &RenderedFrame,
    ) -> Result<Option<std::path::PathBuf>, TestError> {
        let (w, h) = frame.size();
        lumina::testing::capture(name, frame.pixels(), w, h)
            .map_err(|e| TestError::Capture(e.to_string()))
    }

    /// Provides mutable access to the underlying [`HeadlessContext`] when this
    /// harness was created with GPU support.
    pub fn headless_context_mut(&mut self) -> Option<&mut HeadlessContext> {
        match &mut self.backend {
            RenderBackend::Gpu { ctx } => Some(ctx.as_mut()),
            RenderBackend::Cpu(_) => None,
        }
    }

    fn resolve_clear_color(&self) -> wgpu::Color {
        #[cfg(feature = "app-runner")]
        if let Some(hooks) = self.app_hooks.as_ref() {
            return crate::app::resolve_clear_color(hooks.background.as_ref(), false);
        }
        let page = ThemeContext::current_theme().colors().background;
        wgpu::Color {
            r: f64::from(page.linear_r()),
            g: f64::from(page.linear_g()),
            b: f64::from(page.linear_b()),
            a: 1.0,
        }
    }
}
