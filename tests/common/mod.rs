//! What lumina-ui's integration tests share: thin multi-scene wrappers over
//! [`lumina_ui::testing::TestHarness`], the scenes the visual tests draw, and
//! tree/pixel assertion helpers.
//!
//! ```text
//! scene View → app_root → TestHarness::layout_view (overlays resolved)
//!                             ↓
//!                    HeadlessContext → frame pixels → testing::capture()
//! ```
//!
//! Nothing is compared with a stored image: a test asserts the tree and the
//! frame, or compares two renders made in its own run
//! (`lumina::testing::compare_renders`). Every frame `render` draws is
//! collected for review, so `scripts/review_renders.sh` shows each scene a
//! branch moved beside its render at the merge-base.

// This module is compiled into every integration-test binary that declares
// `mod common;` (visual, example_smoke_tests, …). Each binary exercises
// a different subset of the scenes and harness methods, so items unused by one
// binary are load-bearing in another — the usual shared-test-support pattern.
#![allow(dead_code)]

pub mod inspect;
pub mod scenes;

use lumina::backend::headless::{HeadlessContext, HeadlessError};
use lumina::layout::ViewTree;
use lumina::testing::CaptureError;
use lumina::{PointerEvent, PointerEventKind, Signal, SystemPreferences, View};

use lumina_ui::testing::{TestConfig, TestError, TestHarness};
use lumina_ui::theme::ThemeContext;
use lumina_ui::{ScrollState, Viewport, app_root, viewport};

/// Pins the ambient viewport for the guard's lifetime and restores
/// [`Viewport::FALLBACK`] on drop.
///
/// `viewport()` / `width_class()` are thread-local and tests share OS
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
    /// Collecting a render for review failed
    Capture(CaptureError),
    /// Layout error
    Layout(String),
}

impl std::fmt::Display for WidgetTestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Headless(e) => write!(f, "headless error: {}", e),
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

impl From<CaptureError> for WidgetTestError {
    fn from(e: CaptureError) -> Self {
        Self::Capture(e)
    }
}

impl From<TestError> for WidgetTestError {
    fn from(e: TestError) -> Self {
        Self::Layout(e.to_string())
    }
}

/// Renders scenes as an app built from them does, backed by
/// [`lumina_ui::testing::TestHarness`]: every root goes through [`app_root`],
/// open popovers, menus and dialogs resolve into overlays, every frame clears
/// to the ambient theme's page, and the UI follows display preferences.
pub struct WidgetTestHarness {
    inner: TestHarness,
    width: u32,
    height: u32,
    /// The root scroll viewport's state; `None` (the default) renders as an
    /// app without `.scroll(true)`.
    scroll: Option<Signal<ScrollState>>,
}

impl WidgetTestHarness {
    /// A harness drawing `width × height` frames.
    pub async fn new(width: u32, height: u32) -> Result<Self, WidgetTestError> {
        // Engine warnings (the debug-build layout lint among them) print with
        // a failing test's output, `RUST_LOG` widening or narrowing them; the
        // test writer keeps passing tests quiet.
        let filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_test_writer()
            .try_init();

        let cfg = TestConfig::new(width, height)
            .gpu(true)
            .install_task_spawner(false);
        let inner = TestHarness::with_config(cfg, View::new)?;

        Ok(Self {
            inner,
            width,
            height,
            scroll: None,
        })
    }

    /// Renders from here on as an app whose user has `preferences`: the
    /// context draws under them and the UI follows it. Build the scene
    /// afterwards.
    pub fn set_preferences(&mut self, preferences: SystemPreferences) {
        let _ = self.inner.set_preferences(preferences);
    }

    /// Renders as an app built with `.scroll(enabled)` does. Off by default,
    /// matching the runner.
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
        let ctx = self.context_mut();
        let pixels = ctx
            .frame(clear_color())
            .animated_view_tree(tree)
            .render()
            .map_err(|e| WidgetTestError::Layout(format!("{e:?}")))?;
        let hit_caches = ctx.compositor().text_hit_caches().clone();
        lumina_ui::set_text_hit_cache(hit_caches);
        Ok(pixels)
    }

    /// Presses Tab in `tree` as a keyboard user does, then lets the focus
    /// animation finish, so the focused control draws as keyboard focus
    /// shows it.
    pub fn press_tab(&mut self, tree: &mut ViewTree) {
        use lumina::{Key, KeyEvent, Modifiers};
        let state = self.inner.interaction_state_mut();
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
        let state = self.inner.interaction_state_mut();
        tree.handle_pointer_event(state, event, kind);
        lumina_ui::sync_focus_visibility(state);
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

    /// Re-lays-out `tree` at the harness dimensions (after a `set_root`).
    pub fn layout(&mut self, tree: &mut ViewTree) -> Result<(), WidgetTestError> {
        Ok(self.inner.relayout_tree(tree)?)
    }

    /// Direct access to the headless context for multi-frame test flows
    /// (warm renders, scene-cache passes).
    pub fn context_mut(&mut self) -> &mut HeadlessContext {
        self.inner
            .headless_context_mut()
            .expect("WidgetTestHarness always uses a GPU backend")
    }

    /// Resets interaction state (hover, press, focus, active transitions) and
    /// root scroll state so one GPU harness can test multiple independent
    /// scenes without state leaking between deterministic keys.
    pub fn reset_interaction_state(&mut self) {
        self.inner.reset_interaction_state();
        self.scroll = self
            .scroll
            .is_some()
            .then(|| Signal::new(ScrollState::new()));
    }

    /// Converts a View into a laid-out ViewTree with text measurement.
    pub fn view_to_tree(&mut self, view: View) -> Result<ViewTree, WidgetTestError> {
        let root = self.app_root(view);
        Ok(self.inner.layout_view(root)?)
    }

    /// Returns the dimensions of the render target.
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Smoke-tests a view: builds the view tree, computes layout, and
    /// generates quads.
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

/// CPU-only widget layout and interaction harness backed by
/// [`lumina_ui::testing::TestHarness`] with no GPU device, render target, or
/// readback.
pub struct TreeTestHarness {
    inner: TestHarness,
    scroll: Option<Signal<ScrollState>>,
}

impl TreeTestHarness {
    /// Creates a CPU-only harness laying out scenes in a `width × height` viewport.
    pub fn new(width: u32, height: u32) -> Self {
        let cfg = TestConfig::new(width, height).install_task_spawner(false);
        let inner = TestHarness::with_config(cfg, View::new).expect("CPU tree harness");
        Self {
            inner,
            scroll: None,
        }
    }

    /// Updates the display preferences followed by the UI and layout pass.
    pub fn set_preferences(&mut self, preferences: SystemPreferences) {
        let _ = self.inner.set_preferences(preferences);
    }

    /// Configures whether scenes are wrapped in the runner's root scroll viewport.
    pub fn scroll(mut self, enabled: bool) -> Self {
        self.scroll = enabled.then(|| Signal::new(ScrollState::new()));
        self
    }

    /// Resets interaction and scroll state between independent scenes.
    pub fn reset_interaction_state(&mut self) {
        self.inner.reset_interaction_state();
        self.scroll = self
            .scroll
            .is_some()
            .then(|| Signal::new(ScrollState::new()));
    }

    /// The root the app runner lays out for `view`.
    pub fn app_root(&self, view: View) -> View {
        app_root(view, self.scroll.as_ref())
    }

    /// Replaces `tree`'s root as the runner's rebuild does.
    pub fn set_root(&self, tree: &mut ViewTree, view: View) -> Result<(), WidgetTestError> {
        tree.set_root(self.app_root(view))
            .map_err(|e| WidgetTestError::Layout(e.to_string()))
    }

    /// Re-lays-out `tree` at the harness dimensions.
    pub fn layout(&mut self, tree: &mut ViewTree) -> Result<(), WidgetTestError> {
        Ok(self.inner.relayout_tree(tree)?)
    }

    /// Converts a `View` into a laid-out `ViewTree` with real text measurement.
    pub fn view_to_tree(&mut self, view: View) -> Result<ViewTree, WidgetTestError> {
        let root = self.app_root(view);
        Ok(self.inner.layout_view(root)?)
    }

    /// Presses Tab in `tree` and settles focus animations.
    pub fn press_tab(&mut self, tree: &mut ViewTree) {
        use lumina::{Key, KeyEvent, Modifiers};
        let state = self.inner.interaction_state_mut();
        tree.handle_key_event(state, KeyEvent::down(Key::Tab, Modifiers::default()));
        state.init_animations_from_tree(
            tree,
            ThemeContext::current_theme().motion_profile().transition(),
        );
        state.settle_animations();
    }

    /// Delivers a pointer event to `tree` and settles animations.
    pub fn pointer(&mut self, tree: &mut ViewTree, kind: PointerEventKind, event: PointerEvent) {
        let (x, y) = (event.x, event.y);
        let state = self.inner.interaction_state_mut();
        tree.handle_pointer_event(state, event, kind);
        lumina_ui::sync_focus_visibility(state);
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

    /// Direct mutable access to the interaction state.
    pub fn interaction_state_mut(&mut self) -> &mut lumina::InteractionContext {
        self.inner.interaction_state_mut()
    }

    /// Smoke-tests a view without initializing a GPU context.
    pub fn smoke_test(&mut self, view: View) -> SmokeTestResult {
        let tree = self
            .view_to_tree(view)
            .expect("View tree construction/layout failed");
        let quad_count = tree.generate_quads().len();
        SmokeTestResult { quad_count }
    }
}

/// A CPU-only harness laying out scenes in a `width × height` viewport.
pub fn tree_harness(width: u32, height: u32) -> TreeTestHarness {
    TreeTestHarness::new(width, height)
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

/// The runner's clear for an app that sets no background: the ambient
/// theme's page, read per frame as the runner reads it.
fn clear_color() -> wgpu::Color {
    let page = ThemeContext::current_theme().colors().background;
    wgpu::Color {
        r: page.linear_r() as f64,
        g: page.linear_g() as f64,
        b: page.linear_b() as f64,
        a: 1.0,
    }
}
