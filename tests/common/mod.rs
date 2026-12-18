//! What lumina-ui's integration tests share: a harness that renders a scene
//! as the app runner does, the scenes the visual tests draw, and what a test
//! asks of a laid-out tree and its frame.
//!
//! ```text
//! scene View → app_root → ViewTree (laid out, overlays resolved)
//!                             ↓
//!                    HeadlessContext → frame pixels → testing::capture()
//! ```
//!
//! Nothing is compared with a stored image: a test asserts the tree and the
//! frame, or compares two renders made in its own run
//! (`lumina::testing::compare_renders`). Every frame `render` draws is
//! collected for review, so `scripts/review_renders.sh` shows each scene a
//! branch moved beside its render at the merge-base.
//!
//! ```ignore
//! let mut harness = common::harness(400, 300);
//! let scene = harness.render("button_variants", scenes::button_variants())?;
//! assert_eq!(style(&scene.tree, id).background, accent);
//! ```

// This module is compiled into every integration-test binary that declares
// `mod common;` (visual, example_smoke_tests, …). Each binary exercises
// a different subset of the scenes and harness methods, so items unused by one
// binary are load-bearing in another — the usual shared-test-support pattern.
#![allow(dead_code)]

pub mod inspect;
pub mod scenes;

use std::env;

use lumina::backend::headless::{HeadlessAdapter, HeadlessConfig, HeadlessContext, HeadlessError};
use lumina::layout::ViewTree;
use lumina::testing::CaptureError;
use lumina::{PointerEvent, PointerEventKind, Signal, SystemPreferences, View};

use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};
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

/// Renders a scene as an app built from it does: every root goes through
/// [`app_root`], open popovers, menus and dialogs resolve into overlays,
/// every frame clears to the ambient theme's page, and the UI follows the
/// display preferences its context holds.
pub struct WidgetTestHarness {
    context: HeadlessContext,
    width: u32,
    height: u32,
    /// The root scroll viewport's state; `None` (the default) renders as an
    /// app without `.scroll(true)`.
    scroll: Option<Signal<ScrollState>>,
}

impl WidgetTestHarness {
    /// A harness drawing `width × height` frames.
    ///
    /// Loads the SVG widget icons (with the `svg` feature) and installs an
    /// ambient [`ThemeContext`], so widget constructors find their theme and
    /// icon textures, and records the GPU beside the renders the review
    /// collects.
    pub async fn new(width: u32, height: u32) -> Result<Self, WidgetTestError> {
        // Rgba8Unorm (not -Srgb) selects gamma-sRGB compositing via
        // BlendSpace::of_format — the lumina-ui app runner's default blend
        // space, so a frame here is what an app renders.
        let config = HeadlessConfig::new(width, height)
            .with_text()
            .bundled_fonts_only()
            .format(wgpu::TextureFormat::Rgba8Unorm)
            .adapter(adapter());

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
        lumina_ui::follow_preferences(context.preferences());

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

        lumina::testing::record_renderer(context.adapter_info())?;

        Ok(Self {
            context,
            width,
            height,
            scroll: None,
        })
    }

    /// Renders from here on as an app whose user has `preferences`: the
    /// context draws under them and the UI follows it, as the runner has the
    /// UI follow its renderer. Build the scene afterwards. A context starts
    /// with no preference on any axis, whatever machine it runs on.
    pub fn set_preferences(&mut self, preferences: SystemPreferences) {
        self.context.set_preferences(preferences);
        lumina_ui::follow_preferences(self.context.preferences());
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
        let pixels = self
            .context
            .render_clipped_view_tree(tree, clear_color())
            .map_err(|e| WidgetTestError::Layout(format!("{e:?}")))?;
        let hit_caches = self.context.compositor().text_hit_caches().clone();
        lumina_ui::set_text_hit_cache(hit_caches);
        Ok(pixels)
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
        // The runner installs the theme's tokens before every layout, and
        // its renderer the motion preference.
        tree.set_design_tokens(ThemeContext::current_theme().tokens());
        tree.set_motion_preference(self.context.preferences().motion);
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

    /// Resets interaction state (hover, press, focus, active transitions) and
    /// root scroll state so one GPU harness can test multiple independent
    /// scenes without state leaking between deterministic keys.
    pub fn reset_interaction_state(&mut self) {
        self.context.reset_interaction_state();
        self.scroll = self
            .scroll
            .is_some()
            .then(|| Signal::new(ScrollState::new()));
    }

    /// Converts a View into a laid-out ViewTree with text measurement.
    pub fn view_to_tree(&mut self, view: View) -> Result<ViewTree, WidgetTestError> {
        let mut tree = ViewTree::new(self.app_root(view))
            .map_err(|e| WidgetTestError::Layout(e.to_string()))?;
        tree.set_overlay_resolver(Some(Box::new(lumina_ui::overlay::StandardResolver::new())));
        // The runner installs the theme's tokens before every layout, and
        // its renderer the motion preference.
        tree.set_design_tokens(ThemeContext::current_theme().tokens());
        tree.set_motion_preference(self.context.preferences().motion);
        let text_measurer = self
            .context
            .compositor_mut()
            .text_renderer_mut()
            .expect("HeadlessConfig must enable .with_text() for widget testing");
        tree.compute_layout_with_text(self.width as f32, self.height as f32, text_measurer)
            .map_err(|e| WidgetTestError::Layout(e.to_string()))?;
        settle_overlays(&mut tree);
        // Same post-layout pass the app runner performs: image sources
        // become textures, as in the live app.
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

/// Preferences are thread-local and tests share OS threads: the next test on
/// this one starts with none followed.
impl Drop for WidgetTestHarness {
    fn drop(&mut self) {
        lumina_ui::follow_preferences(SystemPreferences::default());
    }
}

/// A harness drawing `width × height` frames, for a test that can't go on
/// without one.
pub fn harness(width: u32, height: u32) -> WidgetTestHarness {
    pollster::block_on(WidgetTestHarness::new(width, height)).expect("test harness")
}

/// CPU-only widget layout and interaction harness using bundled Inter shaping
/// with no GPU device, render target, or readback.
///
/// Matches [`WidgetTestHarness`]'s tree construction, overlay resolution,
/// theme/preference setup, and interaction dispatch so tree/layout/token/focus
/// tests run in milliseconds under `cargo test` instead of booting lavapipe.
pub struct TreeTestHarness {
    text_measurer: lumina::text::TextRenderer,
    width: u32,
    height: u32,
    scroll: Option<Signal<ScrollState>>,
    interaction_state: lumina::InteractionContext,
    preferences: SystemPreferences,
}

impl TreeTestHarness {
    /// Creates a CPU-only harness laying out scenes in a `width × height` viewport.
    pub fn new(width: u32, height: u32) -> Self {
        let mut text_measurer = lumina::text::TextRenderer::new_bundled();
        text_measurer.set_family_default_features(
            lumina_ui::theme::system_font_family(),
            lumina_ui::theme::system_font_features(),
        );
        let preferences = SystemPreferences::default();
        lumina_ui::follow_preferences(preferences);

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

        Self {
            text_measurer,
            width,
            height,
            scroll: None,
            interaction_state: lumina::InteractionContext::new(),
            preferences,
        }
    }

    /// Updates the display preferences followed by the UI and layout pass.
    pub fn set_preferences(&mut self, preferences: SystemPreferences) {
        self.preferences = preferences;
        lumina_ui::follow_preferences(preferences);
    }

    /// Configures whether scenes are wrapped in the runner's root scroll viewport.
    pub fn scroll(mut self, enabled: bool) -> Self {
        self.scroll = enabled.then(|| Signal::new(ScrollState::new()));
        self
    }

    /// Resets interaction and scroll state between independent scenes.
    pub fn reset_interaction_state(&mut self) {
        self.interaction_state = lumina::InteractionContext::new();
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
        tree.set_design_tokens(ThemeContext::current_theme().tokens());
        tree.set_motion_preference(self.preferences.motion);
        tree.compute_layout_with_text(
            self.width as f32,
            self.height as f32,
            &mut self.text_measurer,
        )
        .map_err(|e| WidgetTestError::Layout(e.to_string()))
    }

    /// Converts a `View` into a laid-out `ViewTree` with real text measurement.
    pub fn view_to_tree(&mut self, view: View) -> Result<ViewTree, WidgetTestError> {
        let mut tree = ViewTree::new(self.app_root(view))
            .map_err(|e| WidgetTestError::Layout(e.to_string()))?;
        tree.set_overlay_resolver(Some(Box::new(lumina_ui::overlay::StandardResolver::new())));
        tree.set_design_tokens(ThemeContext::current_theme().tokens());
        tree.set_motion_preference(self.preferences.motion);
        tree.compute_layout_with_text(
            self.width as f32,
            self.height as f32,
            &mut self.text_measurer,
        )
        .map_err(|e| WidgetTestError::Layout(e.to_string()))?;
        settle_overlays(&mut tree);
        lumina_ui::run_post_build(&mut self.interaction_state);
        self.interaction_state.init_animations_from_tree(
            &tree,
            ThemeContext::current_theme().motion_profile().transition(),
        );
        self.interaction_state.settle_animations();
        lumina_ui::scroll_registry::drive_fades(&mut tree);
        Ok(tree)
    }

    /// Presses Tab in `tree` and settles focus animations.
    pub fn press_tab(&mut self, tree: &mut ViewTree) {
        use lumina::{Key, KeyEvent, Modifiers};
        tree.handle_key_event(
            &mut self.interaction_state,
            KeyEvent::down(Key::Tab, Modifiers::default()),
        );
        self.interaction_state.init_animations_from_tree(
            tree,
            ThemeContext::current_theme().motion_profile().transition(),
        );
        self.interaction_state.settle_animations();
    }

    /// Delivers a pointer event to `tree` and settles animations.
    pub fn pointer(&mut self, tree: &mut ViewTree, kind: PointerEventKind, event: PointerEvent) {
        let (x, y) = (event.x, event.y);
        tree.handle_pointer_event(&mut self.interaction_state, event, kind);
        lumina_ui::sync_focus_visibility(&mut self.interaction_state);
        if kind == PointerEventKind::Move
            && let Some(resolver) = tree.overlay_resolver()
        {
            resolver.set_hovered(tree.node_at(x, y));
        }
        self.interaction_state.init_animations_from_tree(
            tree,
            ThemeContext::current_theme().motion_profile().transition(),
        );
        self.interaction_state.settle_animations();
    }

    /// Direct mutable access to the interaction state.
    pub fn interaction_state_mut(&mut self) -> &mut lumina::InteractionContext {
        &mut self.interaction_state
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

impl Drop for TreeTestHarness {
    fn drop(&mut self) {
        lumina_ui::follow_preferences(SystemPreferences::default());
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
        r: page.r as f64,
        g: page.g as f64,
        b: page.b as f64,
        a: 1.0,
    }
}

/// The GPU the harness renders on.
///
/// `LIBGL_ALWAYS_SOFTWARE` (CI runners without a GPU) pins a software
/// adapter; otherwise lumina's own pin applies, which honors
/// `LUMINA_ADAPTER`.
fn adapter() -> HeadlessAdapter {
    if env::var("LIBGL_ALWAYS_SOFTWARE").is_ok() {
        HeadlessAdapter::Software
    } else {
        HeadlessAdapter::from_env()
    }
}

/// Registers the bundled font's default features on a headless context,
/// so a scene shapes its text exactly as the app runner does.
pub fn install_font_defaults(context: &mut HeadlessContext) {
    context
        .compositor_mut()
        .set_family_default_features(
            lumina_ui::theme::system_font_family(),
            lumina_ui::theme::system_font_features(),
        )
        .expect("headless context is built with text");
}
