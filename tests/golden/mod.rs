//! Golden image testing infrastructure for lumina-ui.
//!
//! This module provides utilities for visual regression testing of widgets.
//! It bridges lumina-ui widgets with lumina's headless rendering and golden
//! image comparison infrastructure.
//!
//! # Architecture
//!
//! ```text
//! Widget Functions → View → ViewTree → QuadInstances → HeadlessContext → PNG
//!                                                                          ↓
//!                                                                  Golden::compare()
//!                                                                  ↓              ↓
//!                                                     testing::capture()   GoldenTest::compare()
//! ```
//!
//! Every render compared with a golden is also collected for review under
//! the golden's name, so `scripts/review_renders.sh` shows each scene a
//! branch moved beside its render at the merge-base.
//!
//! # Usage
//!
//! ```ignore
//! use lumina_ui::tests::golden::WidgetTestHarness;
//!
//! let mut harness = pollster::block_on(WidgetTestHarness::new(400, 300))?;
//!
//! let view = button("Primary").build();
//! let result = harness.render_and_compare("button_primary", view)?;
//!
//! assert!(result.matches, "Diff: {:.2}%", result.diff_percentage());
//! ```

// This module is compiled into every integration-test binary that declares
// `mod golden;` (golden_tests, example_smoke_tests, …). Each binary exercises
// a different subset of the scenes and harness methods, so items unused by one
// binary are load-bearing in another — the usual shared-test-support pattern.
#![allow(dead_code)]

pub mod inspect;
pub mod scenes;

use std::env;
use std::path::{Path, PathBuf};

use lumina::backend::headless::{HeadlessAdapter, HeadlessConfig, HeadlessContext, HeadlessError};
use lumina::layout::ViewTree;
use lumina::testing::{CaptureError, ComparisonResult, GoldenTest, GoldenTestError};
use lumina::{PointerEvent, PointerEventKind, Signal, View};

use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};
use lumina_ui::{ScrollState, Viewport, app_root, viewport};

/// Pins the ambient viewport for the guard's lifetime and restores
/// [`Viewport::FALLBACK`] on drop.
///
/// `viewport()` / `width_class()` are thread-local and golden tests share OS
/// threads, so a scene that forces a size class must not leave it behind for
/// its siblings. Build the scene while the guard lives: `build` reads the
/// class and freezes the structure, so the tree is finished before the reset.
pub struct ViewportGuard(());

impl ViewportGuard {
    pub fn set(width: f32, height: f32) -> Self {
        viewport().set(Viewport { width, height });
        Self(())
    }
}

impl Drop for ViewportGuard {
    fn drop(&mut self) {
        viewport().set(Viewport::FALLBACK);
    }
}

/// Combined error type for widget test operations.
#[derive(Debug)]
pub enum WidgetTestError {
    /// Headless rendering error
    Headless(HeadlessError),
    /// Golden comparison error
    Golden(GoldenTestError),
    /// Collecting a render for review failed
    Capture(CaptureError),
    /// Layout error
    Layout(String),
}

impl std::fmt::Display for WidgetTestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Headless(e) => write!(f, "headless error: {}", e),
            Self::Golden(e) => write!(f, "golden test error: {}", e),
            Self::Capture(e) => write!(f, "review capture error: {}", e),
            Self::Layout(e) => write!(f, "layout error: {}", e),
        }
    }
}

impl std::error::Error for WidgetTestError {}

impl From<HeadlessError> for WidgetTestError {
    fn from(e: HeadlessError) -> Self {
        Self::Headless(e)
    }
}

impl From<GoldenTestError> for WidgetTestError {
    fn from(e: GoldenTestError) -> Self {
        Self::Golden(e)
    }
}

impl From<CaptureError> for WidgetTestError {
    fn from(e: CaptureError) -> Self {
        Self::Capture(e)
    }
}

/// A golden comparison whose renders also go to the review: each is
/// collected under the golden's name before it is compared, so a scene that
/// no longer matches, or whose comparison is refused for another GPU's
/// baselines, still reaches the review.
pub struct Golden(GoldenTest);

impl Golden {
    /// Compares renders from `context` with the baselines in `dir`, and
    /// records the context's GPU beside the renders the review collects.
    pub fn new(context: &HeadlessContext, dir: impl AsRef<Path>) -> Result<Self, WidgetTestError> {
        lumina::testing::record_renderer(context.adapter_info())?;
        // GOLDEN_MAX_DIFF_PERCENT grants a pixel-diff budget for comparing
        // against baselines rendered by a different rasterizer (CI's
        // llvmpipe vs the developer GPU that produced them). Unset means
        // exact comparison.
        let max_diff_percent = std::env::var("GOLDEN_MAX_DIFF_PERCENT")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0);
        Ok(Self(
            GoldenTest::new(dir)
                .with_tolerance(2)
                .with_max_diff_fraction(max_diff_percent / 100.0)
                .with_create_if_missing(should_update_golden())
                .with_adapter(context.adapter_info()),
        ))
    }

    /// Collects `pixels`, `width × height` RGBA8, for review as `name`, then
    /// compares them with the golden `{name}.png`.
    pub fn compare(
        &self,
        name: &str,
        pixels: &[u8],
        width: u32,
        height: u32,
    ) -> Result<ComparisonResult, WidgetTestError> {
        lumina::testing::capture(name, pixels, width, height)?;
        Ok(self.0.compare(name, pixels, width, height)?)
    }
}

/// Test harness for lumina-ui widget golden image testing.
///
/// Provides a high-level API for rendering widgets to images and comparing
/// against golden reference images. A scene renders as an app built from it
/// does: every root goes through [`app_root`], open popovers, menus and
/// dialogs resolve into overlays, and every frame clears to the ambient
/// theme's page.
pub struct WidgetTestHarness {
    context: HeadlessContext,
    golden: Golden,
    width: u32,
    height: u32,
    /// The root scroll viewport's state; `None` renders as an app built with
    /// `.scroll(false)`.
    scroll: Option<Signal<ScrollState>>,
}

impl WidgetTestHarness {
    /// Creates a new widget test harness with the given dimensions.
    ///
    /// Uses the default golden directory (`golden/`).
    pub async fn new(width: u32, height: u32) -> Result<Self, WidgetTestError> {
        Self::with_golden_dir(width, height, golden_dir()).await
    }

    /// Creates a new widget test harness with a custom golden directory.
    ///
    /// Automatically loads SVG widget icons (when the `svg` feature is enabled)
    /// and sets up an ambient [`ThemeContext`] so that widget constructors use
    /// the correct theme and icon textures.
    pub async fn with_golden_dir(
        width: u32,
        height: u32,
        golden_dir: impl AsRef<Path>,
    ) -> Result<Self, WidgetTestError> {
        // Rgba8Unorm (not -Srgb) selects gamma-sRGB compositing via
        // BlendSpace::of_format — the lumina-ui app runner's default blend
        // space, so goldens match what apps render.
        let config = HeadlessConfig::new(width, height)
            .with_text()
            .format(wgpu::TextureFormat::Rgba8Unorm)
            .adapter(golden_adapter());

        // Engine warnings (the debug-build layout lint among them) print with
        // a failing test's output, `RUST_LOG` widening or narrowing them; the
        // test writer keeps passing tests quiet. The first harness in a test
        // binary installs the subscriber, later ones find it taken.
        let filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_test_writer()
            .try_init();

        let mut context = HeadlessContext::new(config).await?;
        install_font_defaults(&mut context);

        // Wire icons into the ambient theme so theme-channel widgets
        // (select, number_input, tree_view) get them automatically.
        let theme: Box<dyn lumina_ui::theme::Theme> = {
            #[cfg(feature = "svg")]
            {
                Box::new(FrostedTheme::new().with_widget_icons(lumina_ui::WidgetIcons::builtin()))
            }
            #[cfg(not(feature = "svg"))]
            {
                Box::new(FrostedTheme::new())
            }
        };
        ThemeContext::set_current(ThemeContext::from_boxed(
            theme,
            Box::new(ObsidianTheme::new()),
        ));

        let golden = Golden::new(&context, golden_dir)?;

        Ok(Self {
            context,
            golden,
            width,
            height,
            scroll: Some(Signal::new(ScrollState::new())),
        })
    }

    /// Renders as an app built with `.scroll(enabled)` does. On by default,
    /// as in the runner.
    pub fn scroll(mut self, enabled: bool) -> Self {
        self.scroll = enabled.then(|| Signal::new(ScrollState::new()));
        self
    }

    /// The root the app runner lays out for `view`.
    pub fn app_root(&self, view: View) -> View {
        app_root(view, self.scroll.as_ref())
    }

    /// Replaces `tree`'s root as the runner's rebuild does. Lay it out with
    /// [`layout`](Self::layout) afterwards.
    pub fn set_root(&self, tree: &mut ViewTree, view: View) -> Result<(), WidgetTestError> {
        tree.set_root(self.app_root(view))
            .map_err(|e| WidgetTestError::Layout(e.to_string()))
    }

    /// Lays `view` out as the runner does, draws it, and collects the frame
    /// for review as `name`.
    pub fn render(&mut self, name: &str, view: View) -> Result<Rendered, WidgetTestError> {
        let tree = self.view_to_tree(view)?;
        self.render_tree(name, tree)
    }

    /// Draws an already laid-out tree and collects the frame for review as
    /// `name`.
    pub fn render_tree(&mut self, name: &str, tree: ViewTree) -> Result<Rendered, WidgetTestError> {
        let pixels = self.draw(&tree)?;
        lumina::testing::capture(name, &pixels, self.width, self.height)?;
        Ok(Rendered {
            tree,
            pixels,
            width: self.width,
        })
    }

    /// Draws a laid-out tree without collecting it: the reference side of a
    /// reftest, which the review need not show twice.
    pub fn draw(&mut self, tree: &ViewTree) -> Result<Vec<u8>, WidgetTestError> {
        self.context
            .render_clipped_view_tree(tree, clear_color())
            .map_err(|e| WidgetTestError::Layout(format!("{e:?}")))
    }

    /// Presses Tab in `tree` as a keyboard user does, then lets the focus
    /// animation finish, so the focused control draws as keyboard focus
    /// shows it.
    pub fn press_tab(&mut self, tree: &mut ViewTree) {
        use lumina::{Key, KeyEvent, Modifiers};
        let state = self.context.interaction_state_mut();
        tree.handle_key_event(state, KeyEvent::down(Key::Tab, Modifiers::default()));
        state.init_animations_from_tree(
            tree,
            ThemeContext::current_theme().motion_profile().transition(),
        );
        state.settle_animations();
    }

    /// Delivers `event` to `tree` as the runner does, a move telling the
    /// overlay resolver what is now hovered, then lets the transitions it
    /// starts finish, so the next draw shows the state it leaves at rest.
    pub fn pointer(&mut self, tree: &mut ViewTree, kind: PointerEventKind, event: PointerEvent) {
        let (x, y) = (event.x, event.y);
        let state = self.context.interaction_state_mut();
        tree.handle_pointer_event(state, event, kind);
        if kind == PointerEventKind::Move
            && let Some(resolver) = tree.overlay_resolver()
        {
            resolver.set_hovered(tree.node_at(x, y));
        }
        state.init_animations_from_tree(
            tree,
            ThemeContext::current_theme().motion_profile().transition(),
        );
        state.settle_animations();
    }

    /// Lets the pointer rest where [`pointer`](Self::pointer) left it: the
    /// frames that carry a hovered tooltip with no delay past its timer and
    /// through its entrance.
    pub fn rest(&mut self, tree: &mut ViewTree) -> Result<(), WidgetTestError> {
        // The first layout starts the tooltip's timer; the next shows it.
        self.layout(tree)?;
        self.layout(tree)?;
        settle_overlays(tree);
        Ok(())
    }

    /// Renders a widget view and compares against a golden image.
    ///
    /// # Arguments
    /// * `name` - Test name (used to find `{name}.png` in golden dir)
    /// * `view` - The widget View to render
    ///
    /// # Returns
    /// Comparison result indicating whether the images match.
    pub fn render_and_compare(
        &mut self,
        name: &str,
        view: View,
    ) -> Result<ComparisonResult, WidgetTestError> {
        let tree = self.view_to_tree(view)?;
        let pixels = self
            .context
            .render_clipped_view_tree(&tree, clear_color())
            .map_err(|e| WidgetTestError::Layout(format!("{e:?}")))?;

        self.golden.compare(name, &pixels, self.width, self.height)
    }

    /// Renders an already-laid-out tree — e.g. one mid-way through a
    /// shared-element transition — and compares against a golden image.
    /// [`render_and_compare`](Self::render_and_compare) covers the common
    /// single-`View` case.
    pub fn compare_tree(
        &mut self,
        name: &str,
        tree: &ViewTree,
    ) -> Result<ComparisonResult, WidgetTestError> {
        let pixels = self
            .context
            .render_clipped_view_tree(tree, clear_color())
            .map_err(|e| WidgetTestError::Layout(format!("{e:?}")))?;
        self.golden.compare(name, &pixels, self.width, self.height)
    }

    /// Re-lays-out `tree` at the harness dimensions (after a `set_root`).
    pub fn layout(&mut self, tree: &mut ViewTree) -> Result<(), WidgetTestError> {
        // The runner installs the theme's tokens before every layout.
        tree.set_design_tokens(ThemeContext::current_theme().tokens());
        let text_measurer = self
            .context
            .compositor_mut()
            .text_renderer_mut()
            .expect("HeadlessConfig must enable .with_text() for widget testing");
        tree.compute_layout_with_text(self.width as f32, self.height as f32, text_measurer)
            .map_err(|e| WidgetTestError::Layout(e.to_string()))
    }

    /// Direct access to the headless context for multi-frame test flows
    /// (warm renders, scene-cache passes).
    pub fn context_mut(&mut self) -> &mut HeadlessContext {
        &mut self.context
    }

    /// Converts a View into a laid-out ViewTree with text measurement.
    pub fn view_to_tree(&mut self, view: View) -> Result<ViewTree, WidgetTestError> {
        let mut tree = ViewTree::new(self.app_root(view))
            .map_err(|e| WidgetTestError::Layout(e.to_string()))?;
        tree.set_overlay_resolver(Some(Box::new(lumina_ui::overlay::StandardResolver::new())));
        // The runner installs the theme's tokens before every layout.
        tree.set_design_tokens(ThemeContext::current_theme().tokens());
        let text_measurer = self
            .context
            .compositor_mut()
            .text_renderer_mut()
            .expect("HeadlessConfig must enable .with_text() for widget testing");
        tree.compute_layout_with_text(self.width as f32, self.height as f32, text_measurer)
            .map_err(|e| WidgetTestError::Layout(e.to_string()))?;
        settle_overlays(&mut tree);
        // Same post-layout pass the app runner performs: image sources
        // become textures so goldens match the live app.
        self.context.resolve_images(&mut tree, 1.0);
        // The runner's post-build pass: widgets sync selection and value
        // state (toggle knob, check mark, progress fill), and with no frames
        // to animate through the springs settle at once.
        let state = self.context.interaction_state_mut();
        lumina_ui::run_post_build(state);
        state.init_animations_from_tree(
            &tree,
            ThemeContext::current_theme().motion_profile().transition(),
        );
        state.settle_animations();
        // The runner's step 10: a scrollbar is built fully opaque and its
        // auto-hide rides a node transform, so without this every bar renders
        // at full strength — including the ones resting invisible.
        lumina_ui::scroll_registry::drive_fades(&mut tree);
        Ok(tree)
    }

    /// Returns the dimensions of the render target.
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Smoke-tests a view: builds the view tree, computes layout, and
    /// generates quads.
    ///
    /// Returns the number of renderable quads. Panics on construction or
    /// layout errors, which is exactly what smoke tests want to catch.
    pub fn smoke_test(&mut self, view: View) -> SmokeTestResult {
        let tree = self
            .view_to_tree(view)
            .expect("View tree construction/layout failed");
        let quad_count = tree.generate_quads().len();
        SmokeTestResult { quad_count }
    }
}

/// A harness drawing `width × height` frames, for a test that can't go on
/// without one.
pub fn harness(width: u32, height: u32) -> WidgetTestHarness {
    pollster::block_on(WidgetTestHarness::new(width, height)).expect("test harness")
}

/// A scene as the harness laid it out and drew it.
pub struct Rendered {
    /// The tree, laid out as the runner lays it out.
    pub tree: ViewTree,
    /// The frame, RGBA8 in sRGB, row by row.
    pub pixels: Vec<u8>,
    width: u32,
}

impl Rendered {
    /// The frame's RGBA bytes at `(x, y)`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        pixel(&self.pixels, self.width, x, y)
    }

    /// The frame's width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, (self.pixels.len() / 4) as u32 / self.width)
    }
}

/// The RGBA bytes at `(x, y)` of a frame `width` pixels wide.
pub fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = (y * width + x) as usize * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

/// Result of a smoke test — lightweight structural check.
#[derive(Debug)]
pub struct SmokeTestResult {
    /// Number of renderable quads in the laid-out view tree.
    pub quad_count: usize,
}

/// Steps of a second each that every overlay entrance animation finishes in.
const OVERLAY_SETTLE_STEPS: usize = 10;

/// Finishes the entrance of every overlay `tree` shows: with no frames to
/// animate through, at once, a second per step.
fn settle_overlays(tree: &mut ViewTree) {
    for _ in 0..OVERLAY_SETTLE_STEPS {
        if !tree.update_overlay_animations(1.0) {
            break;
        }
    }
}

/// Returns the default golden images directory.
pub fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("golden")
}

/// The runner's clear for an app that sets no background: the ambient
/// theme's page, read per frame as the runner reads it.
fn clear_color() -> wgpu::Color {
    let page = ThemeContext::current_theme().colors().background;
    wgpu::Color {
        r: page.r as f64,
        g: page.g as f64,
        b: page.b as f64,
        a: 1.0,
    }
}

/// Returns true if golden images should be updated instead of compared.
///
/// Set `UPDATE_GOLDEN=1` to update golden images. The predicate lives in lumina
/// so both repos answer the question identically.
pub fn should_update_golden() -> bool {
    lumina::testing::update_golden_requested()
}

/// The GPU the golden harness renders on.
///
/// `LIBGL_ALWAYS_SOFTWARE=1` or `GOLDEN_SOFTWARE=1` (CI runners without a
/// GPU) pins a software adapter; otherwise lumina's own pin applies, which
/// honors `LUMINA_ADAPTER`.
pub fn golden_adapter() -> HeadlessAdapter {
    let software = env::var("LIBGL_ALWAYS_SOFTWARE").is_ok()
        || env::var("GOLDEN_SOFTWARE")
            .map(|v| v == "1")
            .unwrap_or(false);
    if software {
        HeadlessAdapter::Software
    } else {
        HeadlessAdapter::from_env()
    }
}

/// Registers the bundled font's default features on a headless context,
/// so goldens shape text exactly as the app runner does.
pub fn install_font_defaults(context: &mut HeadlessContext) {
    context
        .compositor_mut()
        .set_family_default_features(
            lumina_ui::theme::system_font_family(),
            lumina_ui::theme::system_font_features(),
        )
        .expect("headless context is built with text");
}

/// Macro to generate golden image tests for a scene.
///
/// Creates a test that renders the scene and compares against a golden image.
///
/// # Example
///
/// ```ignore
/// golden_test!(button_primary, 400, 300, {
///     button("Primary").build()
/// });
/// ```
#[macro_export]
macro_rules! golden_test {
    ($name:ident, $width:expr, $height:expr, $scene:expr) => {
        #[test]
        fn $name() {
            let mut harness = pollster::block_on(
                $crate::golden::WidgetTestHarness::new($width, $height)
            ).expect("Failed to create test harness");

            let view = $scene;
            let result = harness.render_and_compare(stringify!($name), view)
                .expect("Failed to render and compare");

            assert!(
                result.matches,
                "Golden image mismatch for '{}': {:.2}% different ({} pixels differ, max error: {})",
                stringify!($name),
                result.diff_percentage(),
                result.differing_pixels,
                result.max_error
            );
        }
    };
}

/// Macro to generate golden image tests for multiple themes.
///
/// Creates separate tests for each theme variant.
///
/// # Example
///
/// ```ignore
/// golden_test_themed!(button_states, 400, 300, |theme| {
///     vstack([
///         button("Default").build(),
///         button("Hovered").hovered(true).build(),
///         button("Pressed").pressed(true).build(),
///     ]).gap(8.0).build()
/// });
/// ```
#[macro_export]
macro_rules! golden_test_themed {
    ($name:ident, $width:expr, $height:expr, $scene_fn:expr) => {
        paste::paste! {
            #[test]
            fn [<$name _frosted>]() {
                use lumina_ui::theme::FrostedTheme;
                let theme = FrostedTheme::new();
                let view = ($scene_fn)(&theme);

                let mut harness = pollster::block_on(
                    $crate::golden::WidgetTestHarness::new($width, $height)
                ).expect("Failed to create test harness");

                let result = harness.render_and_compare(
                    &format!("{}_frosted", stringify!($name)),
                    view,
                ).expect("Failed to render and compare");

                assert!(
                    result.matches,
                    "Golden image mismatch: {:.2}% different",
                    result.diff_percentage()
                );
            }

            // TODO: Add obsidian theme test when ObsidianTheme is implemented
        }
    };
}

// Macros are available for future use but not currently used by golden_tests.rs
// pub use golden_test;
// pub use golden_test_themed;
