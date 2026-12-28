//! Public CPU-first (and optional GPU) test harness for `lumina-ui`
//! applications and widgets.
//!
//! Enable the lean `test-harness` feature under `[dev-dependencies]` to run
//! fast, deterministic interaction, focus, IME, AccessKit, and reactive/async
//! tests in `cargo test` without opening a GPU device or OS window:
//!
//! ```ignore
//! use std::time::Duration;
//! use lumina::Signal;
//! use lumina_ui::prelude::*;
//! use lumina_ui::testing::{TestHarness, by_label, by_text};
//!
//! let count = Signal::new(0u32);
//! let c = count.clone();
//! let mut harness = TestHarness::new(400, 300, move || {
//!     let c_click = c.clone();
//!     vstack([
//!         label(format!("Count: {}", c.get())).build(),
//!         button("Increment")
//!             .build()
//!             .on_click(move || c_click.set(c_click.get() + 1)),
//!     ])
//!     .build()
//! })?;
//!
//! harness.click(&by_label("Increment"))?;
//! harness.run_until_idle(Duration::from_secs(1))?;
//! assert!(harness.find(&by_text("Count: 1")).is_ok());
//! ```
//!
//! Enable `test-harness-gpu` (or `testing`) to attach an offscreen GPU context
//! via [`TestHarness::new_gpu`] / [`TestConfig::gpu`] for pixel assertions,
//! [`FidelityReport`] drop checking, same-run reftests, and render-review
//! captures.

mod clock;
mod continuity;
#[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
mod gpu;
mod input;
mod query;

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use lumina::BoxFuture;
use lumina::api::design::DesignTokens;
use lumina::{
    Direction, Effect, InteractionContext, Signal, SystemPreferences, TextRenderer, View, ViewTree,
};

use crate::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use crate::widgets::{ScrollAxis, ScrollController, ScrollState};

pub use continuity::ContinuityStep;
#[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
pub use gpu::{Fuzz, RenderDiff, RenderMismatch, RenderedFrame};
pub use lumina::continuity::{
    Change, ContinuityAllowance, ContinuityPolicy, ContinuityRecorder, ContinuityReport,
    ContinuityViolation, Discontinuity, JUMP_RATIO, MAX_FRAMES, MotionStall, UnsettledRegion,
};
#[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
pub use lumina::{Dropped, FidelityReport, HeadlessAdapter};
pub use query::{
    NodeSnapshot, QueryTarget, by_id, by_key, by_label, by_role, by_role_and_label, by_text,
};

/// Configuration for constructing a [`TestHarness`].
pub struct TestConfig {
    width: u32,
    height: u32,
    scale: f32,
    fps: u32,
    theme: Option<ThemeContext>,
    preferences: SystemPreferences,
    scroll: bool,
    direction: Option<Direction>,
    #[cfg(feature = "i18n")]
    locale: Option<crate::i18n::LocaleTag>,
    #[cfg(feature = "i18n")]
    catalog: Option<std::sync::Arc<dyn crate::i18n::MessageCatalog>>,
    install_task_spawner: bool,
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    gpu: bool,
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    adapter: Option<lumina::HeadlessAdapter>,
}

impl fmt::Debug for TestConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("TestConfig");
        s.field("width", &self.width)
            .field("height", &self.height)
            .field("scale", &self.scale)
            .field("fps", &self.fps)
            .field("custom_theme", &self.theme.is_some())
            .field("preferences", &self.preferences)
            .field("scroll", &self.scroll)
            .field("direction", &self.direction)
            .field("install_task_spawner", &self.install_task_spawner);
        #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
        s.field("gpu", &self.gpu).field("adapter", &self.adapter);
        s.finish()
    }
}

impl TestConfig {
    /// Creates a CPU-only configuration for a `width × height` logical
    /// viewport at 1.0× scale and 60 fps.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
            scale: 1.0,
            fps: 60,
            theme: None,
            preferences: SystemPreferences::default(),
            scroll: false,
            direction: None,
            #[cfg(feature = "i18n")]
            locale: None,
            #[cfg(feature = "i18n")]
            catalog: None,
            install_task_spawner: true,
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            gpu: false,
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            adapter: None,
        }
    }

    /// Sets the logical display scale factor (clamped to `>= 0.001`).
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.001);
        self
    }

    /// Sets the virtual frame rate used by [`TestHarness::step`] and
    /// [`TestHarness::step_frames`].
    pub fn fps(mut self, fps: u32) -> Self {
        self.fps = fps.max(1);
        self
    }

    /// Installs a custom [`ThemeContext`] for the lifetime of the harness.
    pub fn theme(mut self, theme: ThemeContext) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets the simulated [`SystemPreferences`] (color scheme, reduced motion,
    /// reduced transparency, increased contrast).
    pub fn preferences(mut self, preferences: SystemPreferences) -> Self {
        self.preferences = preferences;
        self
    }

    /// Wraps the root view in the runner's root scroll viewport (`.scroll(true)`).
    pub fn scroll(mut self, enabled: bool) -> Self {
        self.scroll = enabled;
        self
    }

    /// Sets the root layout [`Direction`] (`Ltr` or `Rtl`).
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Sets the initial BCP-47 locale for this test harness.
    ///
    /// Restored automatically when the [`TestHarness`] is dropped so parallel
    /// tests never leak ambient locale state.
    #[cfg(feature = "i18n")]
    pub fn locale(mut self, tag: impl AsRef<str>) -> Self {
        if let Ok(parsed) = crate::i18n::LocaleTag::parse(tag.as_ref()) {
            self.locale = Some(parsed);
        }
        self
    }

    /// Sets the initial validated [`LocaleTag`](crate::i18n::LocaleTag) for
    /// this test harness.
    #[cfg(feature = "i18n")]
    pub fn locale_tag(mut self, locale: crate::i18n::LocaleTag) -> Self {
        self.locale = Some(locale);
        self
    }

    /// Installs a [`MessageCatalog`](crate::i18n::MessageCatalog) for this
    /// test harness (restored on drop).
    #[cfg(feature = "i18n")]
    pub fn catalog(mut self, catalog: std::sync::Arc<dyn crate::i18n::MessageCatalog>) -> Self {
        self.catalog = Some(catalog);
        self
    }

    /// Controls whether the harness installs its built-in deterministic local
    /// async task spawner for [`lumina::Resource`] futures (default `true`).
    ///
    /// Set to `false` when a test installs its own custom spawner via
    /// [`lumina::set_task_spawner`] to control out-of-order future completion.
    pub fn install_task_spawner(mut self, install: bool) -> Self {
        self.install_task_spawner = install;
        self
    }

    /// Enables offscreen GPU rendering via [`lumina::HeadlessContext`].
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub fn gpu(mut self, enabled: bool) -> Self {
        self.gpu = enabled;
        self
    }

    /// Selects a specific GPU adapter when GPU rendering is enabled.
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub fn adapter(mut self, adapter: lumina::HeadlessAdapter) -> Self {
        self.adapter = Some(adapter);
        self
    }
}

/// Errors returned by [`TestHarness`] operations.
#[derive(Debug)]
#[non_exhaustive]
pub enum TestError {
    /// The harness or [`AppBuilder`](crate::AppBuilder) has no built view tree.
    NotBuilt,
    /// No view matched the requested [`QueryTarget`].
    NotFound {
        /// Human-readable description of the query target.
        target: String,
    },
    /// Multiple views matched a query that required a unique match.
    Ambiguous {
        /// Human-readable description of the query target.
        target: String,
        /// Number of matching views.
        count: usize,
        /// Summaries of the matching views for diagnosis.
        matches: Vec<String>,
    },
    /// The target view exists but cannot receive pointer input at its center.
    NotHittable {
        /// Human-readable description of the query target.
        target: String,
        /// Logical window point attempted.
        point: (f32, f32),
        /// Why the point could not reach the target view.
        reason: String,
    },
    /// [`TestHarness::run_until_idle`] exceeded its virtual time budget while
    /// rebuilds, async tasks, or animations remained active.
    DidNotSettle {
        /// Virtual time elapsed before giving up.
        elapsed: Duration,
    },
    /// Laying out the view tree failed.
    Layout(String),
    /// Constructing or updating the root [`ViewTree`] failed.
    ViewTree(String),
    /// Initializing or executing offscreen GPU rendering failed.
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    Gpu(String),
    /// The rendered frame dropped content not explicitly permitted via
    /// [`TestHarness::allow_dropped`].
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    DroppedContent(lumina::FidelityReport),
    /// Recording a frame into the render-review directory failed.
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    Capture(String),
    /// Two compared frames differed beyond the allowed [`Fuzz`].
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    RenderMismatch(String),
    /// A recorded interaction violated the asserted [`ContinuityPolicy`].
    Continuity(Box<ContinuityViolation>),
}

impl fmt::Display for TestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotBuilt => write!(f, "test harness has no built view tree"),
            Self::NotFound { target } => write!(f, "no laid-out view matched {target}"),
            Self::Ambiguous {
                target,
                count,
                matches,
            } => {
                writeln!(f, "{count} views matched {target} (expected 1):")?;
                for m in matches {
                    writeln!(f, "  - {m}")?;
                }
                Ok(())
            }
            Self::NotHittable {
                target,
                point,
                reason,
            } => write!(
                f,
                "view matching {target} is not hittable at ({:.1}, {:.1}): {reason}",
                point.0, point.1
            ),
            Self::DidNotSettle { elapsed } => write!(
                f,
                "UI did not settle to idle within {} ms of virtual time",
                elapsed.as_millis()
            ),
            Self::Layout(msg) => write!(f, "layout error: {msg}"),
            Self::ViewTree(msg) => write!(f, "view tree error: {msg}"),
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Gpu(msg) => write!(f, "GPU harness error: {msg}"),
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::DroppedContent(report) => write!(f, "frame dropped content: {report}"),
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Capture(msg) => write!(f, "render capture error: {msg}"),
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::RenderMismatch(msg) => write!(f, "render mismatch: {msg}"),
            Self::Continuity(violation) => write!(f, "motion continuity violation:\n{violation}"),
        }
    }
}

impl std::error::Error for TestError {}

impl From<Box<ContinuityViolation>> for TestError {
    fn from(violation: Box<ContinuityViolation>) -> Self {
        Self::Continuity(violation)
    }
}

pub(crate) struct CpuBackend {
    text_measurer: TextRenderer,
    interaction_state: InteractionContext,
}

pub(crate) enum RenderBackend {
    Cpu(Box<CpuBackend>),
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    Gpu {
        ctx: Box<lumina::HeadlessContext>,
    },
}

impl RenderBackend {
    pub(crate) fn interaction_state(&self) -> &InteractionContext {
        match self {
            Self::Cpu(cpu) => &cpu.interaction_state,
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Gpu { ctx } => ctx.interaction_state(),
        }
    }

    pub(crate) fn interaction_state_mut(&mut self) -> &mut InteractionContext {
        match self {
            Self::Cpu(cpu) => &mut cpu.interaction_state,
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Gpu { ctx } => ctx.interaction_state_mut(),
        }
    }

    pub(crate) fn reset_interaction_state(&mut self) {
        match self {
            Self::Cpu(cpu) => {
                cpu.interaction_state = InteractionContext::new();
            }
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Gpu { ctx } => ctx.reset_interaction_state(),
        }
    }

    pub(crate) fn text_measurer_mut(&mut self) -> Result<&mut TextRenderer, TestError> {
        match self {
            Self::Cpu(cpu) => Ok(&mut cpu.text_measurer),
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Gpu { ctx } => ctx.compositor_mut().text_renderer_mut().ok_or_else(|| {
                TestError::Layout("headless context has no text renderer".to_owned())
            }),
        }
    }

    pub(crate) fn set_preferences(&mut self, preferences: SystemPreferences) {
        match self {
            Self::Cpu(_) => {
                let _ = preferences;
            }
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Gpu { ctx } => ctx.set_preferences(preferences),
        }
    }

    pub(crate) fn layout_tree(
        &mut self,
        tree: &mut ViewTree,
        width: f32,
        height: f32,
        frame_dt: f32,
        tokens: DesignTokens,
    ) -> Result<(), TestError> {
        match self {
            Self::Cpu(cpu) => {
                tree.set_design_tokens(tokens);
                cpu.interaction_state
                    .layout_frame(tree, width, height, frame_dt, &mut cpu.text_measurer)
                    .map_err(|e| TestError::Layout(e.to_string()))
            }
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Gpu { ctx } => {
                ctx.set_design_tokens(tokens);
                ctx.layout_view_tree(tree, width, height, frame_dt)
                    .map_err(|e| TestError::Layout(e.to_string()))
            }
        }
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32, scale: f32) -> Result<(), TestError> {
        match self {
            Self::Cpu(_) => {
                let _ = (width, height, scale);
                Ok(())
            }
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            Self::Gpu { ctx } => {
                let phys_w = ((width.max(1) as f32) * scale).round().max(1.0) as u32;
                let phys_h = ((height.max(1) as f32) * scale).round().max(1.0) as u32;
                ctx.resize(phys_w, phys_h)
                    .map_err(|e| TestError::Gpu(e.to_string()))
            }
        }
    }
}

#[cfg(feature = "app-runner")]
pub(crate) struct VirtualInterval {
    pub(crate) interval: Duration,
    pub(crate) next_wake: Duration,
    pub(crate) f: Box<dyn FnMut()>,
}

#[cfg(feature = "app-runner")]
pub(crate) struct AppHooks {
    pub(crate) shortcuts: Vec<crate::app::ShortcutEntry>,
    pub(crate) actions: crate::ActionRegistry,
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub(crate) foreign_textures: crate::app::ForeignTextureUpdater,
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub(crate) pre_render_fns: Vec<crate::app::PreRenderFn>,
    #[cfg(feature = "overlays")]
    pub(crate) menu_shortcuts: Rc<RefCell<Vec<crate::app::menu_bar::MenuShortcutEntry>>>,
    #[cfg(feature = "overlays")]
    pub(crate) _menu_bar_effect: Option<Effect>,
    pub(crate) command_fn: Option<Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
    pub(crate) shortcut_interceptors: Vec<Box<dyn FnMut(lumina::Key, lumina::Modifiers) -> bool>>,
    pub(crate) key_event_fns: Vec<Box<dyn FnMut(lumina::Key, bool, lumina::Modifiers)>>,
    pub(crate) tick_fns: Vec<Box<dyn FnMut(f32)>>,
    pub(crate) after_tick_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) after_build_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) after_layout_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) frame_fns: Vec<Box<dyn FnMut(&ViewTree)>>,
    pub(crate) intervals: Vec<VirtualInterval>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) main_rx: std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>,
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub(crate) background: Option<crate::app::BackgroundSource>,
}

struct SavedThreadState {
    prev_theme: Option<ThemeContext>,
    prev_viewport: crate::Viewport,
    prev_preferences: SystemPreferences,
    #[cfg(feature = "i18n")]
    prev_i18n: (
        Option<crate::i18n::LocaleTag>,
        Option<std::sync::Arc<dyn crate::i18n::MessageCatalog>>,
    ),
    installed_spawner: bool,
}

/// Interactive CPU-first (and optional GPU) test harness for `lumina-ui`.
///
/// Runs reactive rebuilds, `component()` partial patches, `StandardResolver`
/// overlays, 240 Hz spring physics, scroll registries, real pointer/keyboard/IME
/// dispatch, and deterministic async task polling on a virtual clock.
///
/// Restores thread-local [`ThemeContext`], [`Viewport`](crate::Viewport),
/// [`SystemPreferences`], and async task spawner state on [`Drop`] so parallel
/// tests never leak ambient state into siblings.
pub struct TestHarness {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) scale: f32,
    pub(crate) fps: u32,
    pub(crate) preferences: SystemPreferences,
    pub(crate) backend: RenderBackend,
    pub(crate) view_tree: Option<ViewTree>,
    pub(crate) pending_view: Rc<RefCell<Option<View>>>,
    pub(crate) needs_rebuild: Rc<Cell<bool>>,
    pub(crate) virtual_elapsed: Rc<Cell<Duration>>,
    pub(crate) tick_accumulator: f64,
    pub(crate) cursor_x: f32,
    pub(crate) cursor_y: f32,
    pub(crate) buttons_down: u8,
    pub(crate) shared_on_complete: Option<crate::shared_transition::OnComplete>,
    pub(crate) continuity: Option<ContinuityRecorder>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) pending_futures: Rc<RefCell<Vec<BoxFuture>>>,
    #[cfg(feature = "app-runner")]
    pub(crate) app_hooks: Option<AppHooks>,
    _build_effect: Option<Effect>,
    saved_env: SavedThreadState,
}

impl TestHarness {
    /// Creates a CPU-only harness for a reactive view builder in a
    /// `width × height` logical viewport.
    pub fn new(
        width: u32,
        height: u32,
        build: impl FnMut() -> View + 'static,
    ) -> Result<Self, TestError> {
        Self::with_config(TestConfig::new(width, height), build)
    }

    /// Creates a CPU-only harness for a single static [`View`] in a
    /// `width × height` logical viewport.
    pub fn from_view(width: u32, height: u32, view: View) -> Result<Self, TestError> {
        let slot = RefCell::new(Some(view));
        Self::with_config(TestConfig::new(width, height), move || {
            slot.borrow_mut().take().unwrap_or_default()
        })
    }

    /// Creates a GPU-enabled harness for a reactive view builder in a
    /// `width × height` logical viewport.
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub fn new_gpu(
        width: u32,
        height: u32,
        build: impl FnMut() -> View + 'static,
    ) -> Result<Self, TestError> {
        Self::with_config(TestConfig::new(width, height).gpu(true), build)
    }

    /// Creates a GPU-enabled harness for a single static [`View`] in a
    /// `width × height` logical viewport.
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub fn from_view_gpu(width: u32, height: u32, view: View) -> Result<Self, TestError> {
        let slot = RefCell::new(Some(view));
        Self::with_config(TestConfig::new(width, height).gpu(true), move || {
            slot.borrow_mut().take().unwrap_or_default()
        })
    }

    /// Creates a harness with explicit [`TestConfig`] options.
    pub fn with_config(
        config: TestConfig,
        build: impl FnMut() -> View + 'static,
    ) -> Result<Self, TestError> {
        let scroll_signal = register_root_scroller(config.scroll);
        let direction = config.direction;
        let build_fn = Rc::new(RefCell::new(build));
        Self::start_internal(
            config,
            #[cfg(feature = "app-runner")]
            None,
            move || {
                wrap_root_build(
                    || (build_fn.borrow_mut())(),
                    scroll_signal.as_ref(),
                    direction,
                )
            },
        )
    }

    /// Creates a CPU-only harness from a full [`AppBuilder`](crate::AppBuilder),
    /// wiring its `build` closure, keyboard shortcuts, actions, intervals,
    /// `MainThreadSender`, and frame hooks without opening a GPU or window.
    ///
    /// Note: `AppBuilder::on_setup` requires a GPU compositor and is skipped in
    /// CPU mode; use [`from_app_gpu`](Self::from_app_gpu) when testing setup
    /// hooks.
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub fn from_app(builder: crate::AppBuilder) -> Result<Self, TestError> {
        Self::from_app_with_config(builder, None)
    }

    /// Creates a GPU-enabled harness from a full [`AppBuilder`](crate::AppBuilder),
    /// including running `on_setup` with a headless [`SetupContext`](crate::SetupContext).
    #[cfg(all(
        feature = "app-runner",
        feature = "test-harness-gpu",
        not(target_arch = "wasm32")
    ))]
    pub fn from_app_gpu(builder: crate::AppBuilder) -> Result<Self, TestError> {
        let cfg =
            TestConfig::new(builder.configured_width(), builder.configured_height()).gpu(true);
        Self::from_app_with_config(builder, Some(cfg))
    }

    /// Creates a harness from an [`AppBuilder`](crate::AppBuilder) with an
    /// explicit [`TestConfig`] override (viewport size, scale, preferences,
    /// theme, or GPU enablement).
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub fn from_app_with_config(
        builder: crate::AppBuilder,
        config: Option<TestConfig>,
    ) -> Result<Self, TestError> {
        let parts = builder.into_test_parts().ok_or(TestError::NotBuilt)?;
        #[cfg(feature = "i18n")]
        let mut cfg = config.unwrap_or_else(|| TestConfig::new(parts.width, parts.height));
        #[cfg(not(feature = "i18n"))]
        let cfg = config.unwrap_or_else(|| TestConfig::new(parts.width, parts.height));
        #[cfg(feature = "i18n")]
        {
            if cfg.locale.is_none() {
                cfg.locale = parts.locale;
            }
            if cfg.catalog.is_none() {
                cfg.catalog = parts.catalog;
            }
        }
        let scroll_signal = register_root_scroller(parts.scrollable || cfg.scroll);
        let direction = cfg.direction.or(parts.direction);
        let shortcut_registry = crate::app::build_shortcut_registry(&parts.shortcuts);
        let actions = parts.actions.clone();
        let foreign_textures = crate::app::ForeignTextureUpdater::default();
        let (main_tx, main_rx) = std::sync::mpsc::channel();
        let main_thread_sender = crate::app::MainThreadSender::headless(main_tx);
        let virtual_elapsed = Rc::new(Cell::new(Duration::ZERO));
        let clock = crate::app::AppClock::Virtual(virtual_elapsed.clone());
        let build_fn = Rc::new(RefCell::new(parts.build_fn));

        #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
        let setup_fn = parts.setup_fn;

        let intervals = parts
            .intervals
            .into_iter()
            .map(|(interval, f)| VirtualInterval {
                interval,
                next_wake: interval,
                f,
            })
            .collect();

        #[cfg(feature = "overlays")]
        let drawn_menu_items: Rc<RefCell<Vec<crate::widgets::MenuBarItem>>> =
            Rc::new(RefCell::new(Vec::new()));
        #[cfg(feature = "overlays")]
        let drawn_menu_revision = Signal::new(0u64);
        #[cfg(feature = "overlays")]
        let menu_shortcuts: Rc<RefCell<Vec<crate::app::menu_bar::MenuShortcutEntry>>> =
            Rc::new(RefCell::new(Vec::new()));
        #[cfg(feature = "overlays")]
        let draw_menu_bar = parts.menu_bar_fn.is_some() && parts.menu_bar_style.draws_in_window();
        #[cfg(feature = "overlays")]
        let menu_bar_effect = parts.menu_bar_fn.map(|menu_bar_fn| {
            let menu_bar_fn = Rc::new(RefCell::new(menu_bar_fn));
            let shortcut_registry = shortcut_registry.clone();
            let actions = actions.clone();
            let foreign_textures = foreign_textures.clone();
            let main_thread_sender = main_thread_sender.clone();
            let clock = clock.clone();
            let drawn_menu_items = drawn_menu_items.clone();
            let drawn_menu_revision = drawn_menu_revision.clone();
            let menu_shortcuts = menu_shortcuts.clone();
            let warned = Rc::new(RefCell::new(std::collections::HashSet::new()));
            let app_shortcut_meta: Rc<Vec<_>> = Rc::new(
                parts
                    .shortcuts
                    .iter()
                    .map(|s| (s.action_id, s.shortcut.clone(), s.name.clone()))
                    .collect(),
            );
            Effect::new(move || {
                let cx = crate::app::AppContext::for_test(
                    clock.clone(),
                    shortcut_registry.clone(),
                    actions.clone(),
                    foreign_textures.clone(),
                    main_thread_sender.clone(),
                );
                let menus = (menu_bar_fn.borrow_mut())(&cx);
                let sc = crate::app::menu_bar::collect_menu_shortcuts(&menus);
                crate::app::menu_bar::warn_shortcut_collisions(
                    &sc,
                    &app_shortcut_meta,
                    &actions,
                    &mut warned.borrow_mut(),
                );
                *menu_shortcuts.borrow_mut() = sc;
                if draw_menu_bar {
                    *drawn_menu_items.borrow_mut() = menus;
                    drawn_menu_revision.update(|r| *r = r.wrapping_add(1));
                }
            })
        });

        let hooks = AppHooks {
            shortcuts: parts.shortcuts,
            actions: parts.actions,
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            foreign_textures: foreign_textures.clone(),
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            pre_render_fns: Vec::new(),
            #[cfg(feature = "overlays")]
            menu_shortcuts,
            #[cfg(feature = "overlays")]
            _menu_bar_effect: menu_bar_effect,
            command_fn: parts.command_fn,
            shortcut_interceptors: parts.shortcut_interceptors,
            key_event_fns: parts.key_event_fns,
            tick_fns: parts.tick_fns,
            after_tick_fns: parts.after_tick_fns,
            after_build_fns: parts.after_build_fns,
            after_layout_fns: parts.after_layout_fns,
            frame_fns: parts.frame_fns,
            intervals,
            main_rx,
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            background: parts.background,
        };

        let mut harness = Self::start_internal_with_elapsed(
            cfg,
            virtual_elapsed,
            Some(hooks),
            #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
            setup_fn,
            move || {
                let cx = crate::app::AppContext::for_test(
                    clock.clone(),
                    shortcut_registry.clone(),
                    actions.clone(),
                    foreign_textures.clone(),
                    main_thread_sender.clone(),
                );
                let wrapped = wrap_root_build(
                    || (build_fn.borrow_mut())(&cx),
                    scroll_signal.as_ref(),
                    direction,
                );
                #[cfg(feature = "overlays")]
                if draw_menu_bar {
                    return crate::app::menu_bar::wrap_with_drawn_menu_bar(
                        wrapped,
                        drawn_menu_items.clone(),
                        drawn_menu_revision.clone(),
                    );
                }
                wrapped
            },
        )?;
        harness.converge()?;
        Ok(harness)
    }

    /// Returns a reference to the current laid-out [`ViewTree`].
    pub fn tree(&self) -> Result<&ViewTree, TestError> {
        self.view_tree.as_ref().ok_or(TestError::NotBuilt)
    }

    /// Returns a reference to the active [`InteractionContext`].
    pub fn interaction_state(&self) -> &InteractionContext {
        self.backend.interaction_state()
    }

    /// Returns a mutable reference to the active [`InteractionContext`].
    pub fn interaction_state_mut(&mut self) -> &mut InteractionContext {
        self.backend.interaction_state_mut()
    }

    /// Updates simulated [`SystemPreferences`] (color scheme, reduced motion,
    /// transparency, contrast, text scale, accent color) and converges
    /// reactive rebuilds.
    pub fn set_preferences(&mut self, preferences: SystemPreferences) -> Result<(), TestError> {
        self.preferences = preferences;
        self.backend.set_preferences(preferences);
        crate::follow_preferences(preferences);
        self.converge()?;
        Ok(())
    }

    /// Returns the current logical viewport dimensions `(width, height)`.
    pub fn viewport_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Replaces the root view of a static harness with `view`, re-laying out
    /// and converging reactive/overlay state without recreating the text
    /// renderer or GPU context.
    pub fn set_view(&mut self, view: View) -> Result<(), TestError> {
        let wrapped = wrap_root_build(move || view, None, None);
        *self.pending_view.borrow_mut() = Some(wrapped);
        self.needs_rebuild.set(false);
        self.install_pending_view()?;
        self.layout_and_post(0.0)?;
        self.converge()?;
        Ok(())
    }

    /// Clears hover, press, focus, active spring transitions, and pointer
    /// tracking so a reused harness can exercise independent scenes cleanly.
    pub fn reset_interaction_state(&mut self) {
        self.backend.reset_interaction_state();
        crate::set_timer(self.backend.interaction_state().timer_handle());
        self.cursor_x = 0.0;
        self.cursor_y = 0.0;
        self.buttons_down = 0;
        self.tick_accumulator = 0.0;
    }

    /// Lays `view` out into an independent [`ViewTree`] using this harness's
    /// text measurer, theme tokens, and display preferences, returning the
    /// settled tree. Useful for multi-scene visual or reftest harnesses.
    pub fn layout_view(&mut self, view: View) -> Result<ViewTree, TestError> {
        let mut tree = ViewTree::new(view).map_err(|e| TestError::ViewTree(e.to_string()))?;
        #[cfg(feature = "overlays")]
        tree.set_overlay_resolver(Some(Box::new(crate::overlay::StandardResolver::new())));
        tree.set_scale_factor(self.scale);
        tree.set_design_tokens(ThemeContext::current_theme().tokens());
        tree.set_motion_preference(self.preferences.motion);
        let width = self.width as f32;
        let height = self.height as f32;
        {
            let measurer = self.backend.text_measurer_mut()?;
            tree.compute_layout_with_text(width, height, measurer)
                .map_err(|e| TestError::Layout(e.to_string()))?;
        }
        for _ in 0..16 {
            if !tree.update_overlay_animations(1.0) {
                break;
            }
        }
        #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
        if let RenderBackend::Gpu { ctx } = &mut self.backend {
            ctx.resolve_images(&mut tree, self.scale);
        }
        let state = self.backend.interaction_state_mut();
        crate::run_post_build(state);
        state.init_animations_from_tree(
            &tree,
            ThemeContext::current_theme().motion_profile().transition(),
        );
        state.settle_animations();
        crate::scroll_registry::drive_fades(&mut tree);
        Ok(tree)
    }

    /// Re-lays-out an already constructed [`ViewTree`] at this harness's
    /// viewport dimensions using its text measurer, tokens, and motion
    /// preference.
    pub fn relayout_tree(&mut self, tree: &mut ViewTree) -> Result<(), TestError> {
        tree.set_scale_factor(self.scale);
        tree.set_design_tokens(ThemeContext::current_theme().tokens());
        tree.set_motion_preference(self.preferences.motion);
        let width = self.width as f32;
        let height = self.height as f32;
        let measurer = self.backend.text_measurer_mut()?;
        tree.compute_layout_with_text(width, height, measurer)
            .map_err(|e| TestError::Layout(e.to_string()))
    }

    fn start_internal(
        config: TestConfig,
        #[cfg(feature = "app-runner")] app_hooks: Option<AppHooks>,
        build_view: impl FnMut() -> View + 'static,
    ) -> Result<Self, TestError> {
        Self::start_internal_with_elapsed(
            config,
            Rc::new(Cell::new(Duration::ZERO)),
            #[cfg(feature = "app-runner")]
            app_hooks,
            #[cfg(all(
                feature = "app-runner",
                feature = "test-harness-gpu",
                not(target_arch = "wasm32")
            ))]
            None,
            build_view,
        )
    }

    fn start_internal_with_elapsed(
        mut config: TestConfig,
        virtual_elapsed: Rc<Cell<Duration>>,
        #[cfg(feature = "app-runner")] app_hooks: Option<AppHooks>,
        #[cfg(all(
            feature = "app-runner",
            feature = "test-harness-gpu",
            not(target_arch = "wasm32")
        ))]
        setup_fn: Option<Box<dyn FnOnce(&mut crate::SetupContext)>>,
        build_view: impl FnMut() -> View + 'static,
    ) -> Result<Self, TestError> {
        let prev_viewport = crate::viewport().get_untracked();
        let prev_preferences = crate::preferences::preferences_untracked();
        #[cfg(feature = "i18n")]
        let prev_i18n = crate::i18n::snapshot_ambient_i18n();
        #[cfg(feature = "i18n")]
        {
            if let Some(locale) = config.locale.take() {
                crate::i18n::set_locale_tag(locale);
            }
            if let Some(catalog) = config.catalog.take() {
                crate::i18n::set_catalog(catalog);
            }
        }
        let theme = config.theme.take().unwrap_or_else(default_test_theme);
        let prev_theme = ThemeContext::swap_current(Some(theme));

        #[cfg_attr(
            not(all(
                feature = "app-runner",
                feature = "test-harness-gpu",
                not(target_arch = "wasm32")
            )),
            allow(unused_mut)
        )]
        let mut backend = build_backend(&config)?;

        #[cfg(feature = "app-runner")]
        #[cfg_attr(
            not(all(feature = "test-harness-gpu", not(target_arch = "wasm32"))),
            allow(unused_mut)
        )]
        let mut app_hooks = app_hooks;

        #[cfg(all(
            feature = "app-runner",
            feature = "test-harness-gpu",
            not(target_arch = "wasm32")
        ))]
        if let Some(setup) = setup_fn
            && let RenderBackend::Gpu { ctx } = &mut backend
        {
            if let Some(hooks) = app_hooks.as_mut() {
                let mut setup_cx = crate::SetupContext::headless(
                    ctx,
                    &mut hooks.pre_render_fns,
                    hooks.foreign_textures.clone(),
                );
                setup(&mut setup_cx);
            } else {
                let mut scratch_pre_render = Vec::new();
                let mut setup_cx = crate::SetupContext::headless(
                    ctx,
                    &mut scratch_pre_render,
                    crate::app::ForeignTextureUpdater::default(),
                );
                setup(&mut setup_cx);
            }
        }

        crate::follow_preferences(config.preferences);
        crate::viewport().set(crate::layout::Viewport {
            width: config.width as f32,
            height: config.height as f32,
        });
        crate::set_timer(backend.interaction_state().timer_handle());
        crate::component::set_redraw_requester(Rc::new(|| {}));

        #[cfg(not(target_arch = "wasm32"))]
        let pending_futures: Rc<RefCell<Vec<BoxFuture>>> = Rc::new(RefCell::new(Vec::new()));
        #[cfg(not(target_arch = "wasm32"))]
        if config.install_task_spawner {
            let queue = Rc::clone(&pending_futures);
            lumina::set_task_spawner(Some(Rc::new(move |fut| {
                queue.borrow_mut().push(fut);
            })));
        }

        let pending_view: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));
        let needs_rebuild = Rc::new(Cell::new(false));
        let build_view = Rc::new(RefCell::new(build_view));
        let build_effect = Effect::new({
            let pending_view = Rc::clone(&pending_view);
            let needs_rebuild = Rc::clone(&needs_rebuild);
            let build_view = Rc::clone(&build_view);
            move || {
                let _ = crate::preferences();
                crate::reset_build_ids();
                let view = (build_view.borrow_mut())();
                *pending_view.borrow_mut() = Some(view);
                needs_rebuild.set(true);
            }
        });

        let mut harness = Self {
            width: config.width,
            height: config.height,
            scale: config.scale,
            fps: config.fps,
            preferences: config.preferences,
            backend,
            view_tree: None,
            pending_view,
            needs_rebuild,
            virtual_elapsed,
            tick_accumulator: 0.0,
            cursor_x: 0.0,
            cursor_y: 0.0,
            buttons_down: 0,
            shared_on_complete: None,
            continuity: None,
            #[cfg(not(target_arch = "wasm32"))]
            pending_futures,
            #[cfg(feature = "app-runner")]
            app_hooks,
            _build_effect: Some(build_effect),
            saved_env: SavedThreadState {
                prev_theme,
                prev_viewport,
                prev_preferences,
                #[cfg(feature = "i18n")]
                prev_i18n,
                installed_spawner: config.install_task_spawner,
            },
        };

        harness.needs_rebuild.set(false);
        harness.install_pending_view()?;
        if harness.view_tree.is_none() {
            return Err(TestError::NotBuilt);
        }
        if let Some(tree) = harness.view_tree.as_mut() {
            crate::component::process_partial_updates(tree, |_, _| {});
            crate::scroll_registry::drive_offsets(tree);
            crate::scroll_registry::drive_fades(tree);
            #[cfg(feature = "app-runner")]
            if let Some(hooks) = harness.app_hooks.as_mut() {
                for f in &mut hooks.after_tick_fns {
                    f(tree);
                }
                for f in &mut hooks.frame_fns {
                    f(tree);
                }
            }
        }
        harness.layout_and_post(0.0)?;
        harness.converge()?;
        Ok(harness)
    }
}

impl Drop for TestHarness {
    fn drop(&mut self) {
        // Dispose the build effect first so restoring ambient state never
        // triggers a rebuild of a dropped harness.
        self._build_effect = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.pending_futures.borrow_mut().clear();
            if self.saved_env.installed_spawner {
                lumina::set_task_spawner(None);
                let _ = lumina::drain_async_tasks();
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = self.saved_env.installed_spawner;
        crate::component::sync_with_tree(|_| false);
        crate::clear_measured_registries();
        crate::widgets::viewport::clear_viewport_registry();
        crate::viewport().set(self.saved_env.prev_viewport);
        crate::follow_preferences(self.saved_env.prev_preferences);
        #[cfg(feature = "i18n")]
        crate::i18n::restore_ambient_i18n(std::mem::take(&mut self.saved_env.prev_i18n));
        let prev_theme = self.saved_env.prev_theme.take();
        let _ = ThemeContext::swap_current(prev_theme);
    }
}

fn default_test_theme() -> ThemeContext {
    let light: Box<dyn Theme> = {
        #[cfg(feature = "svg")]
        {
            Box::new(FrostedTheme::new().with_widget_icons(crate::WidgetIcons::builtin()))
        }
        #[cfg(not(feature = "svg"))]
        {
            Box::new(FrostedTheme::new())
        }
    };
    let dark: Box<dyn Theme> = {
        #[cfg(feature = "svg")]
        {
            Box::new(ObsidianTheme::new().with_widget_icons(crate::WidgetIcons::builtin()))
        }
        #[cfg(not(feature = "svg"))]
        {
            Box::new(ObsidianTheme::new())
        }
    };
    ThemeContext::from_boxed(light, dark)
}

fn build_backend(config: &TestConfig) -> Result<RenderBackend, TestError> {
    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    if config.gpu {
        let ctx = gpu::create_headless_context(
            config.width,
            config.height,
            config.scale,
            config.preferences,
            config.adapter.clone(),
        )?;
        return Ok(RenderBackend::Gpu { ctx: Box::new(ctx) });
    }
    let _ = config;

    let mut text_measurer = TextRenderer::new_bundled();
    text_measurer.set_family_default_features(
        crate::theme::system_font_family(),
        crate::theme::system_font_features(),
    );
    Ok(RenderBackend::Cpu(Box::new(CpuBackend {
        text_measurer,
        interaction_state: InteractionContext::new(),
    })))
}

fn register_root_scroller(scrollable: bool) -> Option<Signal<ScrollState>> {
    if !scrollable {
        return None;
    }
    let signal = Signal::new(ScrollState::new());
    let controller = ScrollController::from_signals(&signal, None, None, ScrollAxis::Vertical);
    crate::register_scroll_container(
        crate::ScrollContainer::new("app-scroll-viewport", &controller)
            .content_key("app-scroll-viewport"),
    );
    Some(signal)
}

fn wrap_root_build(
    build: impl FnOnce() -> View,
    scroll: Option<&Signal<ScrollState>>,
    direction: Option<Direction>,
) -> View {
    #[cfg(feature = "i18n")]
    let effective_direction = direction.or_else(crate::i18n::active_locale_direction);
    #[cfg(not(feature = "i18n"))]
    let effective_direction = direction;
    match effective_direction {
        Some(dir) => crate::with_direction(dir, || {
            let raw = build();
            crate::app_root(raw, scroll).with_style(|s| {
                if s.direction.is_none() {
                    s.direction(dir)
                } else {
                    s
                }
            })
        }),
        None => {
            let raw = build();
            crate::app_root(raw, scroll)
        }
    }
}
