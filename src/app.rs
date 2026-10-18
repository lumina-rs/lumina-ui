//! App runner — eliminates event loop and renderer boilerplate.
//!
//! # Example
//!
//! ```ignore
//! fn main() {
//!     let count = Signal::new(0i32);
//!
//!     lumina_ui::app("My App")
//!         .size(900, 700)
//!         .build(move |_cx| {
//!             let inc = button("+1").build().on_click({
//!                 let count = count.clone();
//!                 move || count.update(|c| *c += 1)
//!             });
//!             vstack([label(&format!("{}", count.get())).title().into(), inc])
//!                 .gap(Space::Md)
//!                 .into()
//!         })
//!         .run();
//! }
//! ```

use std::cell::{Cell, RefCell};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use web_time::Instant;

use lumina::backend::{RenderError, SurfaceFailure};
use lumina::{
    Color, DecideInputs, Dimension, Effect, Engine, EventResult, FramePacer, Key, Modifiers,
    MotionPreference, Overflow, Pace, Renderer, Shortcut, ShortcutRegistry, Signal, Style, View,
    ViewTree,
};
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::Window;

#[cfg(feature = "overlays")]
use crate::overlay::StandardResolver;
use crate::theme::ThemeContext;

/// Why an [`AppBuilder::run`] ended before the window closed normally.
///
/// The happy path (window opened, ran, closed) returns `Ok(())`. These are
/// the ways startup or the event loop can fail instead — each fatal, with no
/// state left to recover to.
#[derive(Debug)]
pub enum AppRunError {
    /// The winit event loop could not be created, or ran into an OS error.
    EventLoop(winit::error::EventLoopError),
    /// The renderer could not be initialized (window or GPU surface).
    Renderer(RenderError),
    /// [`run`](AppBuilder::run) was called without a preceding
    /// [`build`](AppBuilder::build) — there is no view to render.
    NotBuilt,
}

impl std::fmt::Display for AppRunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EventLoop(e) => write!(f, "event loop error: {e}"),
            Self::Renderer(e) => write!(f, "renderer initialization failed: {e}"),
            Self::NotBuilt => write!(f, "run() called before build()"),
        }
    }
}

impl std::error::Error for AppRunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::EventLoop(e) => Some(e),
            Self::Renderer(e) => Some(e),
            Self::NotBuilt => None,
        }
    }
}

impl From<winit::error::EventLoopError> for AppRunError {
    fn from(e: winit::error::EventLoopError) -> Self {
        Self::EventLoop(e)
    }
}

impl From<RenderError> for AppRunError {
    fn from(e: RenderError) -> Self {
        Self::Renderer(e)
    }
}

/// A cloneable, `Send` handle for posting closures to the main thread.
///
/// Background threads can use this to safely update signals after completing
/// async work. Closures sent through this channel run on the main thread
/// during the next frame, where signal updates are safe.
///
/// Obtained via [`AppContext::main_thread_sender()`].
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub struct MainThreadSender {
    tx: std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>,
    proxy: winit::event_loop::EventLoopProxy<()>,
}

#[cfg(not(target_arch = "wasm32"))]
impl MainThreadSender {
    /// Sends a closure to be executed on the main thread.
    ///
    /// The closure runs during the next frame's `RedrawRequested` handling,
    /// before the rebuild check. Signal updates inside the closure trigger
    /// rebuilds naturally.
    ///
    /// Wakes the event loop if it's idle so the callback is processed promptly.
    pub fn send(&self, f: impl FnOnce() + Send + 'static) {
        let _ = self.tx.send(Box::new(f));
        // Wake the event loop so the callback is drained even when idle.
        let _ = self.proxy.send_event(());
    }
}

/// An OS-level file drag-and-drop event.
///
/// Winit sends one event per file, so multi-file drops produce
/// multiple `Dropped` events in sequence.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub enum FileDropEvent {
    /// A file is being dragged over the window.
    Hovered {
        /// The file path being dragged.
        path: PathBuf,
    },
    /// A file was dropped on the window.
    Dropped {
        /// The dropped file path.
        path: PathBuf,
    },
    /// The drag operation was cancelled (files left the window).
    Cancelled,
}

/// Source for a custom window background color.
enum BackgroundSource {
    /// A fixed color.
    Static(Color),
    /// A reactive color that updates when the signal changes.
    Reactive(Signal<Color>),
}

/// A registered keyboard shortcut with its handler.
struct ShortcutEntry {
    shortcut: Shortcut,
    name: String,
    handler: Box<dyn FnMut()>,
    global: bool,
}

/// Context passed to the build function each frame.
pub struct AppContext {
    window: Arc<Window>,
    start_time: Instant,
    shortcut_registry: Rc<ShortcutRegistry<String>>,
    #[cfg(not(target_arch = "wasm32"))]
    main_thread_sender: MainThreadSender,
}

impl AppContext {
    /// Returns the window.
    pub fn window(&self) -> &Window {
        &self.window
    }

    /// Elapsed time since the app started, in seconds.
    pub fn elapsed(&self) -> f64 {
        self.start_time.elapsed().as_secs_f64()
    }

    /// Returns the shortcut registry for use with [`shortcut_overlay()`](crate::shortcut_overlay).
    pub fn shortcuts(&self) -> &ShortcutRegistry<String> {
        &self.shortcut_registry
    }

    /// Returns a sender for posting closures to the main thread.
    ///
    /// Use this to safely update signals from background threads.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let sender = cx.main_thread_sender();
    /// let data = data_signal.clone();
    /// std::thread::spawn(move || {
    ///     let result = expensive_work();
    ///     sender.send(move || data.set(result));
    /// });
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn main_thread_sender(&self) -> MainThreadSender {
        self.main_thread_sender.clone()
    }
}

/// Context passed to the setup function (runs once after window creation).
pub struct SetupContext<'a> {
    /// The GPU renderer.
    pub renderer: &'a mut Renderer<'static>,
    /// The window.
    pub window: &'a Arc<Window>,
}

/// Builder for a Lumina UI application.
///
/// Created via [`app()`]. Configure with builder methods, then call [`.run()`](Self::run).
pub struct AppBuilder {
    title: String,
    width: u32,
    height: u32,
    min_width: Option<u32>,
    min_height: Option<u32>,
    maximized: bool,
    resizable: Option<bool>,
    background: Option<BackgroundSource>,
    setup_fn: Option<Box<dyn FnOnce(&mut SetupContext)>>,
    build_fn: Option<Box<dyn FnMut(&AppContext) -> View>>,
    shortcuts: Vec<ShortcutEntry>,
    #[cfg(not(target_arch = "wasm32"))]
    close_fn: Option<Box<dyn FnMut() -> bool>>,
    #[cfg(not(target_arch = "wasm32"))]
    file_drop_fn: Option<Box<dyn FnMut(FileDropEvent)>>,
    event_fn: Option<Box<dyn FnMut(&WindowEvent)>>,
    key_event_fns: Vec<Box<dyn FnMut(Key, bool, Modifiers)>>,
    tick_fns: Vec<Box<dyn FnMut(f32)>>,
    after_tick_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    after_build_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    after_layout_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    frame_fns: Vec<Box<dyn FnMut(&ViewTree)>>,
    /// Recurring callbacks registered via [`AppBuilder::on_interval`].
    /// Stored as `(interval, callback)` here; converted into
    /// [`IntervalCallback`] entries with their first `next_wake`
    /// computed from `Instant::now()` when the runner is constructed,
    /// not when `on_interval` is called.
    intervals: Vec<(Duration, Box<dyn FnMut()>)>,
    scrollable: bool,
    continuous_redraw: bool,
    /// What the renderer the runner creates is built with: the builder's
    /// renderer options fill it.
    renderer_config: lumina::RendererConfig,
}

/// A recurring callback scheduled by [`AppBuilder::on_interval`].
///
/// Owned by [`RunnerState`] for the lifetime of the application.
/// `next_wake` is updated after each fire by adding `interval` to
/// the current `Instant::now()`, which drops missed intervals
/// instead of replaying them (matches `setInterval` semantics).
struct IntervalCallback {
    interval: Duration,
    next_wake: Instant,
    f: Box<dyn FnMut()>,
}

/// Fires every interval whose `next_wake` is at or before `now`,
/// rescheduling each fired interval to `now + interval`.
///
/// Drops missed intervals — if an interval was due to fire 5 times
/// since the last call, it fires once and reschedules from `now`.
/// Matches `setInterval` semantics and avoids catch-up bursts after
/// a long pause (e.g. system sleep, an unusually slow frame).
///
/// Extracted as a free function so it can be exercised by unit
/// tests without constructing a real [`RunnerState`].
fn fire_due_intervals(intervals: &mut [IntervalCallback], now: Instant) {
    for interval in intervals.iter_mut() {
        if interval.next_wake <= now {
            (interval.f)();
            interval.next_wake = now + interval.interval;
        }
    }
}

/// Returns the earliest `next_wake` across all intervals, or `None`
/// if there are no intervals registered.
///
/// Used by `about_to_wait` to compute the deadline for
/// `ControlFlow::WaitUntil` so the event loop sleeps exactly long
/// enough for the next interval rather than busy-polling.
#[cfg(not(target_arch = "wasm32"))]
fn next_interval_wake(intervals: &[IntervalCallback]) -> Option<Instant> {
    intervals.iter().map(|i| i.next_wake).min()
}

/// Returns the earliest deadline among a set of optional `Instant`s,
/// or `None` if every entry is `None`.
///
/// `about_to_wait` uses this to merge wall-clock wake-up sources
/// (cursor blink, tooltip delay, periodic intervals) into a single
/// `ControlFlow::WaitUntil` so the most urgent deadline wins
/// regardless of which subsystem registered it. Without this merge,
/// a 200 ms-from-now cursor blink could preempt a 50 ms-from-now
/// interval just because the blink branch ran first.
///
/// A deadline already in the past is *not* filtered — it propagates
/// out so the caller can detect "elapsed" and request a redraw on
/// the spot rather than calling `WaitUntil` with a stale instant.
///
/// Extracted as a free function so it can be exercised by unit
/// tests without constructing a real [`RunnerState`].
#[cfg(not(target_arch = "wasm32"))]
fn earliest_wake(deadlines: &[Option<Instant>]) -> Option<Instant> {
    deadlines.iter().filter_map(|d| *d).min()
}

impl AppBuilder {
    fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: 800,
            height: 600,
            min_width: None,
            min_height: None,
            maximized: false,
            resizable: None,
            background: None,
            setup_fn: None,
            build_fn: None,
            shortcuts: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            close_fn: None,
            #[cfg(not(target_arch = "wasm32"))]
            file_drop_fn: None,
            event_fn: None,
            key_event_fns: Vec::new(),
            tick_fns: Vec::new(),
            after_tick_fns: Vec::new(),
            after_build_fns: Vec::new(),
            after_layout_fns: Vec::new(),
            frame_fns: Vec::new(),
            intervals: Vec::new(),
            scrollable: true,
            continuous_redraw: false,
            renderer_config: lumina::RendererConfig {
                blend_space: lumina::BlendSpace::Srgb,
                ..Default::default()
            },
        }
    }

    /// Sets the initial window size in logical pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Sets the minimum window size in logical pixels.
    pub fn min_size(mut self, width: u32, height: u32) -> Self {
        self.min_width = Some(width);
        self.min_height = Some(height);
        self
    }

    /// Start the window maximized.
    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    /// Set whether the window is resizable. Defaults to `true`.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = Some(resizable);
        self
    }

    /// Sets the breakpoint thresholds [`width_class()`](crate::width_class)
    /// classifies the viewport against: widths below `compact_below` are
    /// [`SizeClass::Compact`](crate::SizeClass::Compact), widths at or above
    /// `expanded_above` are
    /// [`SizeClass::Expanded`](crate::SizeClass::Expanded). Defaults are
    /// 600/1024.
    ///
    /// Takes effect immediately (the thresholds are a thread-local ambient,
    /// written here on the main thread where builds run). Set-once-at-startup
    /// is the contract — see [`set_breakpoints`](crate::set_breakpoints) for
    /// why a mid-session change only applies at the next resize.
    pub fn breakpoints(self, compact_below: f32, expanded_above: f32) -> Self {
        crate::set_breakpoints(crate::Breakpoints {
            compact: compact_below,
            expanded: expanded_above,
        });
        self
    }

    /// Sets the color space alpha blending and compositing run in.
    ///
    /// lumina-ui apps default to [`BlendSpace::Srgb`](lumina::BlendSpace::Srgb):
    /// gamma-encoded compositing, the space UI colors are designed in — it is
    /// how native toolkits, browsers, and design tools blend, so theme values
    /// render the way they were picked. Filter chains (blur) stay linear
    /// underneath; this only affects blending and gradient interpolation.
    ///
    /// Pass [`BlendSpace::Linear`](lumina::BlendSpace::Linear) for physically
    /// correct light mixing (lumina's engine default) — appropriate for
    /// game-adjacent apps that composite widgets over linear-light scenes.
    pub fn blend_space(mut self, space: lumina::BlendSpace) -> Self {
        self.renderer_config.blend_space = space;
        self
    }

    /// Sets how many backdrop-blur regions a frame may render.
    ///
    /// Every glass surface on screen (a raised [`panel()`](crate::widgets::panel)
    /// on a frosted theme, a blurred overlay) costs one region. Past the
    /// limit the engine warns once and renders the excess regions unblurred.
    /// The default is 8; the engine clamps to at most 16.
    pub fn max_backdrop_regions(mut self, regions: usize) -> Self {
        self.renderer_config =
            std::mem::take(&mut self.renderer_config).with_max_backdrop_regions(regions);
        self
    }

    /// Sets the initial glyph atlas size in pixels (width = height).
    ///
    /// Default: 1024 (auto-doubled to 2048 on HiDPI displays).
    /// The atlas auto-grows up to the max size when more space is needed.
    ///
    /// Only set this if you know your app has unusual text demands.
    /// Most apps should use the default.
    pub fn glyph_atlas_size(mut self, size: u32) -> Self {
        self.renderer_config.glyph_atlas_size = Some(size);
        self
    }

    /// Sets the maximum glyph atlas size for auto-growth.
    ///
    /// Default: 4096. The atlas grows from the initial size up to this cap,
    /// then evicts least-recently-used glyph shelves to make room.
    ///
    /// Increase for apps with many simultaneous font sizes or large character
    /// sets (CJK, emoji). Decrease to limit GPU memory on constrained devices.
    pub fn glyph_atlas_max_size(mut self, max_size: u32) -> Self {
        self.renderer_config.glyph_atlas_max_size = Some(max_size);
        self
    }

    /// Sets whether text is fitted to the pixel grid.
    ///
    /// The default, [`GlyphHinting::Hinted`](lumina::GlyphHinting::Hinted),
    /// runs each font's hinting, which keeps small text crisp on a 1x screen
    /// such as the Steam Deck's.
    /// [`GlyphHinting::Unhinted`](lumina::GlyphHinting::Unhinted) keeps outlines
    /// as designed: softer at small sizes on a 1x screen, the way macOS draws
    /// text, and the same shape at every size, so text keeps its form while
    /// its size animates and lines up with scalable text. At 2x the two are
    /// hard to tell apart.
    pub fn glyph_hinting(mut self, hinting: lumina::GlyphHinting) -> Self {
        self.renderer_config.glyph_hinting = hinting;
        self
    }

    /// Disables idle frame suppression, rendering every frame continuously.
    ///
    /// By default, the app only renders when there is activity (input events,
    /// signal changes, animations). This is ideal for battery life and CPU
    /// usage. Call this to force continuous rendering at the display refresh
    /// rate, which is useful for:
    ///
    /// - Debugging frame timing or rendering issues
    /// - Apps with external state changes not tracked by signals
    /// - Benchmarking sustained frame rates
    pub fn continuous_redraw(mut self) -> Self {
        self.continuous_redraw = true;
        self
    }

    /// Overrides the theme background color with a fixed color.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(BackgroundSource::Static(color));
        self
    }

    /// Overrides the theme background color with a reactive signal.
    pub fn background_signal(mut self, color: &Signal<Color>) -> Self {
        self.background = Some(BackgroundSource::Reactive(color.clone()));
        self
    }

    /// Registers a one-time setup function that runs after the window is created.
    ///
    /// Use this to load icons, set themes, configure devtools, etc.
    pub fn on_setup(mut self, f: impl FnOnce(&mut SetupContext) + 'static) -> Self {
        self.setup_fn = Some(Box::new(f));
        self
    }

    /// Sets the UI build function. Called each frame when state changes.
    ///
    /// The closure should capture signals and return a [`View`] tree.
    pub fn build(mut self, f: impl FnMut(&AppContext) -> View + 'static) -> Self {
        self.build_fn = Some(Box::new(f));
        self
    }

    /// Registers a keyboard shortcut. Suppressed when a text widget has focus.
    ///
    /// The `name` is stored for discoverability — pass the registry from
    /// [`AppContext::shortcuts()`] to [`shortcut_overlay()`](crate::shortcut_overlay)
    /// to display all registered shortcuts.
    pub fn shortcut(
        mut self,
        shortcut: Shortcut,
        name: &str,
        handler: impl FnMut() + 'static,
    ) -> Self {
        self.shortcuts.push(ShortcutEntry {
            shortcut,
            name: name.to_string(),
            handler: Box::new(handler),
            global: false,
        });
        self
    }

    /// Registers a keyboard shortcut that fires even when a text widget has focus.
    ///
    /// Use this for Escape/quit shortcuts that should always work.
    pub fn global_shortcut(
        mut self,
        shortcut: Shortcut,
        name: &str,
        handler: impl FnMut() + 'static,
    ) -> Self {
        self.shortcuts.push(ShortcutEntry {
            shortcut,
            name: name.to_string(),
            handler: Box::new(handler),
            global: true,
        });
        self
    }

    /// Registers a close handler that can prevent the window from closing.
    ///
    /// Return `true` to allow the close, `false` to cancel it.
    /// If no handler is registered, the window closes immediately.
    ///
    /// # Example
    ///
    /// ```ignore
    /// app("Editor")
    ///     .on_close(|| {
    ///         if has_unsaved_changes() {
    ///             show_save_dialog();
    ///             false  // don't close yet
    ///         } else {
    ///             true   // allow close
    ///         }
    ///     })
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn on_close(mut self, f: impl FnMut() -> bool + 'static) -> Self {
        self.close_fn = Some(Box::new(f));
        self
    }

    /// Registers a handler for OS-level file drag-and-drop events.
    ///
    /// Called when files are dragged over the window, dropped, or the drag is cancelled.
    ///
    /// # Example
    ///
    /// ```ignore
    /// app("Builder")
    ///     .on_file_drop(|event| match event {
    ///         FileDropEvent::Hovered { path } => println!("Hovering: {path:?}"),
    ///         FileDropEvent::Dropped { path } => import_file(path),
    ///         FileDropEvent::Cancelled => clear_drop_highlight(),
    ///     })
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn on_file_drop(mut self, f: impl FnMut(FileDropEvent) + 'static) -> Self {
        self.file_drop_fn = Some(Box::new(f));
        self
    }

    /// Registers a handler that observes all window events.
    ///
    /// The handler receives a `&WindowEvent` **before** AppBuilder's built-in
    /// handling, so it can observe but not consume events. Use this for events
    /// AppBuilder doesn't handle directly (focus changes, scale factor, etc.).
    ///
    /// # Example
    ///
    /// ```ignore
    /// app("App")
    ///     .on_window_event(|event| {
    ///         if let WindowEvent::Focused(focused) = event {
    ///             println!("Window focused: {focused}");
    ///         }
    ///     })
    /// ```
    pub fn on_window_event(mut self, f: impl FnMut(&WindowEvent) + 'static) -> Self {
        self.event_fn = Some(Box::new(f));
        self
    }

    /// Registers a global key event callback that fires for both press and release.
    ///
    /// Unlike shortcuts (which are action-based and fire-and-forget), this callback
    /// fires for every key state change regardless of focus, making it suitable for
    /// hold-to-activate behaviors like Figma's Space-to-pan.
    ///
    /// The callback receives the [`Key`], whether it is pressed (`true`) or released
    /// (`false`), and the current [`Modifiers`].
    ///
    /// Multiple callbacks can be registered and all will fire.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let space_held = Signal::new(false);
    ///
    /// lumina_ui::app("Canvas")
    ///     .on_key_event({
    ///         let space_held = space_held.clone();
    ///         move |key, pressed, _mods| {
    ///             if key == Key::Space {
    ///                 space_held.set(pressed);
    ///             }
    ///         }
    ///     })
    ///     .build(move |_cx| { /* ... */ })
    ///     .run();
    /// ```
    pub fn on_key_event(mut self, f: impl FnMut(Key, bool, Modifiers) + 'static) -> Self {
        self.key_event_fns.push(Box::new(f));
        self
    }

    /// Registers a fixed-timestep tick callback (called at 240 Hz **while
    /// the event loop is already awake**).
    ///
    /// Use this for per-frame work that's tied to an active animation or
    /// simulation: scroll physics, spring updates, dragging, particle
    /// systems. The `dt` parameter is the fixed timestep interval in
    /// seconds.
    ///
    /// # Liveness coupling
    ///
    /// `on_tick` does **not** keep the event loop alive on its own. The
    /// app runner aggressively idles via `ControlFlow::Wait` whenever no
    /// signal was dirtied, no animation is ticking, no view declared
    /// continuous animations, no input arrived, and no one-shot frame
    /// was requested since the last frame. If your tick callback is the
    /// only thing producing activity (no signals, no animations, no
    /// continuous markers), the loop will idle within a few frames of
    /// startup and your callback will stop firing until something else
    /// wakes the loop.
    ///
    /// **For wall-clock recurring callbacks** that should fire regardless
    /// of liveness — clocks, polling, "N seconds ago" labels, status
    /// indicators — use [`on_interval`](Self::on_interval) instead. It
    /// schedules `ControlFlow::WaitUntil` from `about_to_wait` so the
    /// loop wakes itself at the right cadence.
    ///
    /// # Example
    ///
    /// Scroll physics needs no callback here: registered scroll containers
    /// are ticked by the runner before these run.
    ///
    /// # Example
    ///
    /// ```ignore
    /// lumina_ui::app("Particles")
    ///     .on_tick({
    ///         let particles = particles.clone();
    ///         move |dt| particles.update(|p| p.advance(dt))
    ///     })
    ///     .build(move |_cx| { /* ... */ })
    ///     .run();
    /// ```
    pub fn on_tick(mut self, f: impl FnMut(f32) + 'static) -> Self {
        self.tick_fns.push(Box::new(f));
        self
    }

    /// Registers a recurring callback that fires every `interval`,
    /// **even while the event loop would otherwise be idle**.
    ///
    /// Unlike [`on_tick`](Self::on_tick), `on_interval` is wall-clock
    /// driven and self-sustaining: the runner schedules
    /// `ControlFlow::WaitUntil(next_wake)` from `about_to_wait` whenever
    /// no other activity is keeping the loop awake, so the callback
    /// fires on schedule regardless of input, animations, or signal
    /// changes. Use this for clocks, polling, procedural updates,
    /// "N seconds ago" labels, "connected/reconnecting" status badges,
    /// and other recurring work whose cadence is independent of user
    /// interaction.
    ///
    /// # Semantics
    ///
    /// - **First fire** is `interval` after the runner starts (not
    ///   immediately on registration).
    /// - **Drift handling** matches browser `setInterval`: after each
    ///   fire, `next_wake` is rescheduled to `now + interval`. Missed
    ///   fires (e.g. after system suspend or an unusually slow frame)
    ///   are dropped, not replayed. The callback receives a single
    ///   "fire now" notification rather than a burst of catch-ups.
    /// - **`Duration::ZERO`** is clamped to 1 ms to avoid a hot spin.
    ///   Pass at least 1 ms if you mean it.
    /// - **No cancellation** in this initial version. Callbacks live
    ///   for the app's lifetime. Check a flag inside the callback if
    ///   you need to no-op.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use std::time::Duration;
    ///
    /// let time = Signal::new(0.0_f32);
    ///
    /// lumina_ui::app("Clock")
    ///     .on_interval(Duration::from_millis(100), {
    ///         let time = time.clone();
    ///         move || time.update(|t| *t += 0.1)
    ///     })
    ///     .build(move |_cx| { /* ... */ })
    ///     .run();
    /// ```
    pub fn on_interval(mut self, interval: Duration, f: impl FnMut() + 'static) -> Self {
        let interval = if interval.is_zero() {
            Duration::from_millis(1)
        } else {
            interval
        };
        self.intervals.push((interval, Box::new(f)));
        self
    }

    /// Registers a callback that runs once per frame after all physics ticks,
    /// with mutable access to the [`ViewTree`].
    ///
    /// Registered scroll containers have already been translated to their
    /// Scrollers' offsets by the time it runs (see [`crate::scroll_registry`]);
    /// use it for per-frame tree updates of your own, such as a custom
    /// container's `set_scroll_offset_current_by_key`.
    pub fn after_tick(mut self, f: impl FnMut(&mut ViewTree) + 'static) -> Self {
        self.after_tick_fns.push(Box::new(f));
        self
    }

    /// Registers a callback that runs after each UI rebuild.
    ///
    /// Use this to apply ViewTree modifications that must happen after
    /// `set_root()`. Per-frame updates belong in [`after_tick`](Self::after_tick).
    ///
    /// # Example
    ///
    /// ```ignore
    /// lumina_ui::app("Scroll Demo")
    ///     .after_build({
    ///         let rebuilds = rebuilds.clone();
    ///         move |_tree| rebuilds.update(|n| *n += 1)
    ///     })
    ///     .build(move |_cx| { /* ... */ })
    ///     .run();
    /// ```
    pub fn after_build(mut self, f: impl FnMut(&mut ViewTree) + 'static) -> Self {
        self.after_build_fns.push(Box::new(f));
        self
    }

    /// Registers a callback that runs every frame with read access to the [`ViewTree`].
    ///
    /// Unlike [`on_tick`](Self::on_tick), this runs once per frame (not per physics tick)
    /// and receives the current [`ViewTree`], allowing you to query transient state
    /// like [`ViewTree::drag_position()`].
    ///
    /// # Example
    ///
    /// ```ignore
    /// let drag_pos = Signal::new(None);
    /// lumina_ui::app("App")
    ///     .on_frame({
    ///         let drag_pos = drag_pos.clone();
    ///         move |tree| {
    ///             drag_pos.set(tree.drag_position());
    ///         }
    ///     })
    ///     .build(move |_cx| { /* ... */ })
    ///     .run();
    /// ```
    pub fn on_frame(mut self, f: impl FnMut(&ViewTree) + 'static) -> Self {
        self.frame_fns.push(Box::new(f));
        self
    }

    /// Registers a callback that runs after each layout pass.
    ///
    /// Use this to query layout results (e.g., content sizes) or apply
    /// scroll offsets that depend on computed layout.
    pub fn after_layout(mut self, f: impl FnMut(&mut ViewTree) + 'static) -> Self {
        self.after_layout_fns.push(Box::new(f));
        self
    }

    /// Sets whether the app's root content is automatically scrollable.
    ///
    /// When enabled (the default), the app wraps your content in a scroll
    /// container so that content taller than the window can be scrolled.
    /// Disable this for apps that manage their own scrolling, or that use
    /// fixed layouts (games, canvas tools, split panes).
    pub fn scroll(mut self, enabled: bool) -> Self {
        self.scrollable = enabled;
        self
    }

    /// Runs the application.
    ///
    /// On desktop, this blocks until the window is closed, then returns
    /// `Ok(())` — or an [`AppRunError`] if the event loop, window, or renderer
    /// failed to start. On web, it sets up the event loop and returns `Ok(())`
    /// immediately; startup errors there surface through the browser console.
    pub fn run(self) -> Result<(), AppRunError> {
        #[cfg(all(not(feature = "devtools"), not(target_arch = "wasm32")))]
        {
            use tracing_subscriber::EnvFilter;
            tracing_subscriber::fmt()
                .with_env_filter(
                    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
                )
                .init();
        }
        #[cfg(target_arch = "wasm32")]
        console_error_panic_hook::set_once();
        // After the console hook on web, so the capture hook delegates to it
        // for uncaught panics. On abort targets boundaries never arm, so this
        // is pure delegation there.
        crate::widgets::install_panic_capture();

        let event_loop = EventLoop::new()?;
        if self.continuous_redraw {
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            // Wait mode: the event loop sleeps when idle instead of busy-polling.
            // ActivityState.needs_frame() wakes it via request_redraw() only when
            // there is actual work to do (input, signal changes, animations).
            event_loop.set_control_flow(ControlFlow::Wait);
        }

        // Main-thread callback channel for background tasks (desktop only)
        #[cfg(not(target_arch = "wasm32"))]
        let (main_tx, main_rx) = std::sync::mpsc::channel();
        #[cfg(not(target_arch = "wasm32"))]
        let proxy = event_loop.create_proxy();
        #[cfg(not(target_arch = "wasm32"))]
        let main_thread_sender = MainThreadSender { tx: main_tx, proxy };

        // Build display-only registry for shortcut_overlay()
        let shortcut_registry = Rc::new({
            let mut reg = ShortcutRegistry::new();
            for entry in &self.shortcuts {
                reg.register(entry.shortcut.clone(), entry.name.clone());
            }
            reg
        });

        // Auto-scroll infrastructure. The root is a registered scroll
        // container like any other: the runner ticks its physics, measures
        // its bounds after layout, translates its content after the ticks,
        // and routes focus reveal through its signal.
        let scroll_signal = if self.scrollable {
            let signal = Signal::new(crate::ScrollState::new());
            let controller = crate::ScrollController::from_signals(
                &signal,
                None,
                None,
                crate::ScrollAxis::Vertical,
            );
            crate::register_scroll_container(
                crate::ScrollContainer::new("app-scroll-viewport", &controller)
                    .content_key("app-scroll-content"),
            );

            Some(signal)
        } else {
            None
        };

        // Hoist `now` so `start_time` and the per-interval `next_wake`
        // values share the same reference instant — keeps the first
        // fire of every registered interval anchored to runner startup.
        let now = Instant::now();

        let intervals: Vec<IntervalCallback> = self
            .intervals
            .into_iter()
            .map(|(interval, f)| IntervalCallback {
                interval,
                next_wake: now + interval,
                f,
            })
            .collect();

        let runner = RunnerState {
            title: self.title,
            width: self.width,
            height: self.height,
            min_width: self.min_width,
            min_height: self.min_height,
            maximized: self.maximized,
            resizable: self.resizable,
            background: self.background,
            setup_fn: self.setup_fn,
            build_fn: Rc::new(RefCell::new(self.build_fn.ok_or(AppRunError::NotBuilt)?)),
            shortcuts: self.shortcuts,
            shortcut_registry,
            #[cfg(not(target_arch = "wasm32"))]
            close_fn: self.close_fn,
            #[cfg(not(target_arch = "wasm32"))]
            file_drop_fn: self.file_drop_fn,
            event_fn: self.event_fn,
            key_event_fns: self.key_event_fns,
            modifiers: winit::keyboard::ModifiersState::empty(),
            tick_fns: self.tick_fns,
            after_tick_fns: self.after_tick_fns,
            after_build_fns: self.after_build_fns,
            after_layout_fns: self.after_layout_fns,
            frame_fns: self.frame_fns,
            intervals,
            renderer_config: self.renderer_config,
            scrollable: self.scrollable,
            scroll_signal,
            pending_resize: None,
            rendering: false,
            #[cfg(not(target_arch = "wasm32"))]
            startup_error: None,
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            start_time: now,
            shared_on_complete: None,
            pending_view: Rc::new(RefCell::new(None)),
            needs_rebuild: Rc::new(Cell::new(false)),
            pacer: FramePacer::new(now),
            last_timer_tick: None,
            animations_active: false,
            has_continuous_animations: false,
            ime_active: false,
            reveal_insets: lumina::api::SafeAreaInsets::ZERO,
            reveal_focused: None,
            continuous_redraw: self.continuous_redraw,
            blink_tick: Signal::new(0u32),
            last_blink_phase: false,
            #[cfg(not(target_arch = "wasm32"))]
            main_thread_sender,
            #[cfg(not(target_arch = "wasm32"))]
            main_thread_rx: main_rx,
            _build_effect: None,
            #[cfg(feature = "devtools")]
            devtools: None,
            #[cfg(feature = "inspector")]
            inspector: lumina::Inspector::new(),
            #[cfg(feature = "inspector")]
            inspector_panel: crate::tools::InspectorPanel::new(),
            #[cfg(feature = "profiler")]
            profiler_panel: crate::tools::ProfilerPanel::new(),
            #[cfg(target_arch = "wasm32")]
            web_pending_init: Rc::new(RefCell::new(None)),
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut runner = runner;
            event_loop.run_app(&mut runner)?;
            // A fatal error inside a winit callback (renderer init) can't
            // propagate out of `run_app`; the callback stashes it here and
            // exits the loop, so surface it once the loop unwinds.
            if let Some(err) = runner.startup_error.take() {
                return Err(err);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::EventLoopExtWebSys;
            event_loop.spawn_app(runner);
        }
        Ok(())
    }
}

/// Creates a new app builder.
///
/// # Example
///
/// ```ignore
/// lumina_ui::app("My App")
///     .size(900, 700)
///     .build(|_cx| label("Hello").title().into())
///     .run();
/// ```
pub fn app(title: impl Into<String>) -> AppBuilder {
    AppBuilder::new(title)
}

// ---------------------------------------------------------------------------
// Internal runner state
// ---------------------------------------------------------------------------

struct RunnerState {
    // Config
    title: String,
    width: u32,
    height: u32,
    min_width: Option<u32>,
    min_height: Option<u32>,
    maximized: bool,
    resizable: Option<bool>,
    background: Option<BackgroundSource>,
    setup_fn: Option<Box<dyn FnOnce(&mut SetupContext)>>,
    build_fn: Rc<RefCell<Box<dyn FnMut(&AppContext) -> View>>>,
    shortcuts: Vec<ShortcutEntry>,
    shortcut_registry: Rc<ShortcutRegistry<String>>,
    #[cfg(not(target_arch = "wasm32"))]
    close_fn: Option<Box<dyn FnMut() -> bool>>,
    #[cfg(not(target_arch = "wasm32"))]
    file_drop_fn: Option<Box<dyn FnMut(FileDropEvent)>>,
    event_fn: Option<Box<dyn FnMut(&WindowEvent)>>,
    key_event_fns: Vec<Box<dyn FnMut(Key, bool, Modifiers)>>,
    modifiers: winit::keyboard::ModifiersState,
    tick_fns: Vec<Box<dyn FnMut(f32)>>,
    after_tick_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    after_build_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    after_layout_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    frame_fns: Vec<Box<dyn FnMut(&ViewTree)>>,
    /// Recurring callbacks scheduled via [`AppBuilder::on_interval`].
    /// Each entry's `next_wake` is the absolute deadline for its next
    /// fire; `about_to_wait` schedules `ControlFlow::WaitUntil` for the
    /// earliest deadline so the loop sleeps until something is due.
    intervals: Vec<IntervalCallback>,

    /// What the renderer is built with (see the builder's renderer options).
    renderer_config: lumina::RendererConfig,

    // Occlusion-aware idle frame suppression
    pacer: FramePacer,
    /// When widget timers were last advanced. `None` until the first frame,
    /// which then falls back to one tick rather than inventing an interval.
    last_timer_tick: Option<Instant>,
    animations_active: bool,
    has_continuous_animations: bool,
    ime_active: bool,
    /// Edge-detection state for focused-widget reveal (keyboard avoidance):
    /// last seen safe-area insets and focused key. Adjustments fire only on
    /// changes, so users can scroll a focused field back under the keyboard
    /// without the runner fighting them.
    reveal_insets: lumina::api::SafeAreaInsets,
    reveal_focused: Option<String>,
    continuous_redraw: bool,

    // Cursor blink
    blink_tick: Signal<u32>,
    last_blink_phase: bool,

    // Auto-scroll
    scrollable: bool,
    scroll_signal: Option<Signal<crate::ScrollState>>,

    // Pending resize — stored in Resized, applied in RedrawRequested.
    // surface.configure() panics if a SurfaceTexture is alive, so we can't
    // resize during Resized (a render may be in-flight on macOS).
    pending_resize: Option<(u32, u32)>,

    // Re-entrancy guard: macOS can fire frame_did_change → Resized →
    // RedrawRequested while a render is in progress. Prevents calling
    // surface.configure() while a SurfaceTexture is alive.
    rendering: bool,

    // A fatal error raised inside a winit callback (renderer init), stashed
    // so `run()` can return it after the loop exits — callbacks return `()`.
    #[cfg(not(target_arch = "wasm32"))]
    startup_error: Option<AppRunError>,

    // Framework
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,
    start_time: Instant,

    // The completion callback of the in-flight shared-element transition,
    // parked at arm time and fired by the post-layout handshake.
    shared_on_complete: Option<crate::shared_transition::OnComplete>,

    // Build tracking — Effect-based dependency tracking.
    //
    // The build function runs inside an Effect, which tracks which signals
    // it reads (via Signal::get()). Only those signals trigger rebuilds.
    // Overlay content is built later in the frame by the resolver, outside
    // the Effect: a read there registers nothing, and the content rebuilt
    // every resolve carries the new value instead. A widget built into the
    // main tree reads its state here, so moving that state — a menu's
    // highlight, a submenu's visibility — does rebuild.
    pending_view: Rc<RefCell<Option<View>>>,
    needs_rebuild: Rc<Cell<bool>>,
    #[cfg(not(target_arch = "wasm32"))]
    main_thread_sender: MainThreadSender,
    #[cfg(not(target_arch = "wasm32"))]
    main_thread_rx: std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>,
    _build_effect: Option<Effect>,

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,
    #[cfg(feature = "inspector")]
    inspector: lumina::Inspector,
    #[cfg(feature = "inspector")]
    inspector_panel: crate::tools::InspectorPanel,
    #[cfg(feature = "profiler")]
    profiler_panel: crate::tools::ProfilerPanel,

    // Web: async renderer initialization result
    #[cfg(target_arch = "wasm32")]
    web_pending_init: Rc<RefCell<Option<Renderer<'static>>>>,
}

impl RunnerState {
    /// Creates (or recreates) the build Effect.
    ///
    /// The Effect runs the build function immediately (producing a pending View)
    /// and tracks which signals were read. When those signals change later, the
    /// Effect re-runs automatically, producing a new pending View.
    ///
    /// This is the key mechanism for selective rebuilds: only signals read
    /// during the build function trigger rebuilds. Widget state that only
    /// overlay content reads — an open dropdown's rows — is invisible here,
    /// because the resolver builds that content during layout, outside this
    /// Effect. Such a write still wakes the loop through the activity latch,
    /// and the resolve it wakes rebuilds the content.
    fn create_build_effect(&mut self) {
        // Drop old effect first (cleans up signal subscriptions)
        self._build_effect = None;

        let build_fn = self.build_fn.clone();
        let pending_view = self.pending_view.clone();
        let needs_rebuild = self.needs_rebuild.clone();
        // Only reached via `finish_init`, which runs after `self.window` is set.
        #[allow(clippy::unwrap_used)]
        let window = self.window.clone().unwrap();

        // Install the component system's redraw requester so that
        // `component()` effects can wake the event loop when they
        // fire outside of the normal build cycle. Pointed at the
        // same window that the build effect drives.
        crate::component::set_redraw_requester(Rc::new({
            let window = window.clone();
            move || window.request_redraw()
        }));
        let start_time = self.start_time;
        let shortcut_registry = self.shortcut_registry.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let main_thread_sender = self.main_thread_sender.clone();
        let scrollable = self.scrollable;
        let scroll_signal = self.scroll_signal.clone();
        let blink_tick = self.blink_tick.clone();

        self._build_effect = Some(Effect::new(move || {
            // Track blink_tick so the Effect re-runs when cursor phase changes
            let _ = blink_tick.get();
            crate::reset_build_ids();
            let cx = AppContext {
                window: window.clone(),
                start_time,
                shortcut_registry: shortcut_registry.clone(),
                #[cfg(not(target_arch = "wasm32"))]
                main_thread_sender: main_thread_sender.clone(),
            };
            let view = seed_root_text_color((build_fn.borrow_mut())(&cx));
            // Root-fill default: an app root fills the window unless it sizes
            // itself. Which axes need help differs by mode — the scrollable
            // wrapper stretches width and must leave height content-driven,
            // while an unwrapped root fills both axes directly.
            let view = match &scroll_signal {
                Some(scroll) if scrollable => {
                    wrap_in_scroll_container(fill_auto_scroll_root(view), scroll)
                }
                _ => fill_auto_root_axes(view),
            };
            *pending_view.borrow_mut() = Some(view);
            needs_rebuild.set(true);
        }));
    }

    /// Installs the pending view (produced by the build Effect) into the ViewTree.
    fn apply_pending_view(&mut self) {
        let view = match self.pending_view.borrow_mut().take() {
            Some(v) => v,
            None => return,
        };

        // Sync the ambient reduced-motion preference before the rebuild:
        // presence exits snap (no ghost) under Reduce, and that capture
        // happens inside set_root itself.
        let motion = if crate::reduce_motion() {
            MotionPreference::Reduce
        } else {
            MotionPreference::NoPreference
        };

        if let Some(ref mut tree) = self.view_tree {
            tree.set_motion_preference(motion);
            // Arm any pending shared-element transition before the root swap —
            // the engine captures old-side snapshots during set_root itself.
            crate::shared_transition::arm_pending(tree, &mut self.shared_on_complete);
            if let Err(e) = tree.set_root(view) {
                eprintln!("Failed to set root: {e}");
            }
        } else {
            crate::shared_transition::drain_pending_without_tree();
            match ViewTree::new(view) {
                Ok(mut tree) => {
                    tree.set_motion_preference(motion);
                    #[cfg(feature = "overlays")]
                    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
                    self.view_tree = Some(tree);
                }
                Err(e) => eprintln!("Failed to create ViewTree: {e}"),
            }
        }

        // Sync the component registry with the new tree: mark
        // still-present components as installed, drop components whose
        // keys no longer appear (releases their signal subscriptions).
        //
        // Runs before the next `layout_view_tree`, so bounds aren't
        // yet computed — `sync_components` uses `id_for_key`, the
        // bounds-free path.
        if let Some(ref tree) = self.view_tree {
            crate::component::sync_components(tree);
        }

        // Run after-build callbacks (scroll offsets, etc.)
        if let Some(ref mut tree) = self.view_tree {
            for f in &mut self.after_build_fns {
                f(tree);
            }
        }

        // Run post-build animation sync (e.g., toggle knob positions)
        if let Some(renderer) = &mut self.renderer {
            crate::run_post_build(renderer.interaction_state_mut());
        }
    }
}

impl RunnerState {
    /// Completes initialization after the renderer is available.
    ///
    /// On desktop this runs synchronously in `resumed()`. On web it runs in
    /// `RedrawRequested` once the async GPU initialization finishes.
    fn finish_init(&mut self, mut renderer: Renderer<'static>) {
        // Both call sites set `self.window = Some(_)` immediately before this.
        #[allow(clippy::expect_used)]
        let window = self
            .window
            .clone()
            .expect("window must be set before finish_init");

        // Before user setup, so an app can override the bundled font's
        // disambiguation defaults from `on_setup`.
        if let Err(e) = renderer.set_family_default_features(
            crate::theme::system_font_family(),
            crate::theme::system_font_features(),
        ) {
            eprintln!("Failed to set default font features: {e}");
        }

        // Run user setup (icon loading, theme configuration, etc.)
        if let Some(setup) = self.setup_fn.take() {
            let mut ctx = SetupContext {
                renderer: &mut renderer,
                window: &window,
            };
            setup(&mut ctx);
        }

        // Set scale factor from the window (critical for HiDPI / web)
        renderer.set_scale_factor(window.scale_factor() as f32);

        // Store window reference so dispatch_event can apply cursor/IME feedback.
        // create_window_with_config does this automatically, but with_config does not.
        renderer.set_window(window.clone());

        // Publish the real window size before the first build runs. The
        // configured AppBuilder size is not authoritative — `.maximized(true)`
        // and window-manager clamping both produce a different actual size.
        {
            let size = window.inner_size();
            let scale = window.scale_factor() as f32;
            crate::viewport().set(crate::layout::Viewport {
                width: size.width as f32 / scale,
                height: size.height as f32 / scale,
            });
        }

        // Set up ambient timer for hover delays (menus, tooltips)
        crate::set_timer(renderer.interaction_state().timer_handle());

        self.renderer = Some(renderer);
        self.start_time = Instant::now();

        // Set system theme if user didn't configure one in on_setup
        ThemeContext::ensure_current();

        #[cfg(feature = "devtools")]
        {
            let mut dt = lumina_devtools::DevToolsServer::new(9229);
            match dt.start_with_tracing() {
                Ok(()) => {
                    // Inbound tool commands (resize, snapshot requests) must
                    // wake the loop — an idle app (ControlFlow::Wait) would
                    // otherwise leave them queued until the next OS event.
                    let wake = window.clone();
                    dt.set_wake_hook(move || wake.request_redraw());
                    self.devtools = Some(dt);
                }
                Err(e) => eprintln!("Failed to start devtools server: {e}"),
            }
        }

        // Create the build Effect — runs build_fn immediately, tracks signal deps
        self.create_build_effect();
        self.apply_pending_view();
        self.needs_rebuild.set(false);
    }
}

/// Wall-clock wake-up sources used by `about_to_wait` to schedule
/// a single `ControlFlow::WaitUntil` deadline. Each helper returns
/// the next instant at which its subsystem needs the loop to wake,
/// or `None` if the subsystem has nothing pending. A returned
/// instant in the past means "redraw immediately" — `about_to_wait`
/// detects that case after taking the minimum across all sources.
///
/// Gated to non-wasm because the wasm event loop runs continuously
/// via `requestAnimationFrame` and never schedules `WaitUntil`.
#[cfg(not(target_arch = "wasm32"))]
impl RunnerState {
    /// Returns the next wake-up needed by the IME cursor blink, or
    /// `None` if no text field is currently accepting IME input.
    ///
    /// When the blink phase has already crossed a 500 ms boundary
    /// since the last redraw (`phase != last_blink_phase`), this
    /// returns `now` so the unified deadline check fires a redraw
    /// on the spot — `last_blink_phase` is then updated inside
    /// `RedrawRequested`. Otherwise it returns the next phase
    /// boundary so the loop sleeps exactly long enough to flip the
    /// cursor at the right time.
    fn cursor_blink_next_wake(&self, now: Instant) -> Option<Instant> {
        if !self.ime_active {
            return None;
        }
        let elapsed_ms = self.start_time.elapsed().as_millis() as u64;
        let phase = (elapsed_ms / 500).is_multiple_of(2);
        if phase != self.last_blink_phase {
            // Phase already crossed — caller will redraw this frame.
            return Some(now);
        }
        let next_phase_ms = ((elapsed_ms / 500) + 1) * 500;
        let wait_ms = next_phase_ms.saturating_sub(elapsed_ms);
        Some(now + Duration::from_millis(wait_ms))
    }

    /// Returns the next wake-up needed by a pending tooltip delay,
    /// delegating to the overlay resolver. `None` if no tooltip is
    /// waiting on its hover delay.
    fn tooltip_next_wake(&self) -> Option<Instant> {
        #[cfg(feature = "overlays")]
        {
            self.view_tree
                .as_ref()
                .and_then(|t| t.overlay_resolver())
                .and_then(|r| r.next_wake())
        }
        #[cfg(not(feature = "overlays"))]
        None
    }

    /// When the soonest widget timer scheduled through [`crate::current_timer`]
    /// comes due.
    ///
    /// Timers only advance on a frame, so an idle loop has to be woken for
    /// them: a submenu whose open delay elapses while the pointer rests still
    /// has no other reason to render.
    fn widget_timer_next_wake(&self, now: Instant) -> Option<Instant> {
        self.renderer
            .as_ref()?
            .interaction_state()
            .next_timer_deadline()
            .map(|remaining| now + remaining)
    }
}

impl winit::application::ApplicationHandler for RunnerState {
    // On wasm the canvas is sized by the page, so the window attributes
    // built here are only consumed by the native path.
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(LogicalSize::new(self.width, self.height))
            .with_maximized(self.maximized)
            .with_resizable(self.resizable.unwrap_or(true));

        let attrs = if let (Some(w), Some(h)) = (self.min_width, self.min_height) {
            attrs.with_min_inner_size(LogicalSize::new(w, h))
        } else {
            attrs
        };

        let renderer_config = self.renderer_config.clone();

        #[cfg(not(target_arch = "wasm32"))]
        {
            let (renderer, window) = match pollster::block_on(Renderer::create_window_with_config(
                attrs,
                event_loop,
                renderer_config,
            )) {
                Ok(pair) => pair,
                Err(err) => {
                    self.startup_error = Some(err.into());
                    event_loop.exit();
                    return;
                }
            };
            self.window = Some(window);
            self.finish_init(renderer);
        }

        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;

            // Use the browser viewport size instead of the AppBuilder default
            let dpr = web_sys::window()
                .map(|w| w.device_pixel_ratio())
                .unwrap_or(1.0);
            let (vp_w, vp_h) = web_sys::window()
                .map(|w| {
                    let w_val = w
                        .inner_width()
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(800.0);
                    let h_val = w
                        .inner_height()
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(600.0);
                    (w_val as u32, h_val as u32)
                })
                .unwrap_or((800, 600));

            let attrs = Window::default_attributes()
                .with_title(&self.title)
                .with_inner_size(LogicalSize::new(vp_w, vp_h))
                .with_append(true);

            let window = Arc::new(
                event_loop
                    .create_window(attrs)
                    .expect("Failed to create window"),
            );
            self.window = Some(window.clone());

            // Style the canvas for full-viewport rendering
            {
                use winit::platform::web::WindowExtWebSys;
                if let Some(canvas) = window.canvas() {
                    let style = canvas.style();
                    let _ = style.set_property("width", "100vw");
                    let _ = style.set_property("height", "100vh");
                    let _ = style.set_property("display", "block");
                }
            }

            // Spawn async GPU initialization at the correct physical size
            let phys_w = (vp_w as f64 * dpr) as u32;
            let phys_h = (vp_h as f64 * dpr) as u32;
            let pending = self.web_pending_init.clone();
            wasm_bindgen_futures::spawn_local(async move {
                match Renderer::with_config(window, phys_w.max(1), phys_h.max(1), renderer_config)
                    .await
                {
                    Ok(renderer) => {
                        *pending.borrow_mut() = Some(renderer);
                    }
                    Err(e) => {
                        let msg = format!("Failed to create renderer: {e}");
                        web_sys::console::error_1(&msg.into());
                    }
                }
            });
        }
    }

    // The browser owns the lifecycle, so nothing here exits the loop on wasm.
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        // Feed the pacer: this marks input for interactive events, tracks
        // window occlusion (Occluded, and reveal via input/focus), and
        // requests a frame on resize/scale/theme changes.
        let now = Instant::now();
        self.pacer.observe_window_event(&event, now);
        // A focus change should also wake a frame (focus rings appear/clear,
        // tooltips dismiss) without altering visibility — the pacer treats
        // focus as reveal-evidence at most, not as a frame driver.
        if matches!(&event, WindowEvent::Focused(_)) {
            self.pacer.activity().request_frame();
        }

        // User event hook — observes all events before built-in handling
        if let Some(f) = &mut self.event_fn {
            f(&event);
        }

        // Whether a view or engine interaction consumed the event during
        // dispatch — an overlay taking Escape, a drag cancel, a focused
        // widget. Gates the app-level Escape fallbacks below so closing a
        // sheet (or cancelling a drag) can't also trigger them.
        let mut tree_consumed = false;

        // The renderer's own part of the event (surface size, scale factor,
        // cursor, theme) is the runner's, tree or not; the tree gets the rest.
        if let Some(renderer) = &mut self.renderer {
            renderer.handle_window_event(&event);
        }
        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            tree_consumed = renderer.dispatch_to_tree(tree, &event);

            // Update overlay hover tracking for tooltips
            if matches!(event, WindowEvent::CursorMoved { .. }) {
                let (cx, cy) = renderer.cursor().read();
                let hovered = tree.node_at(cx, cy);
                if let Some(resolver) = tree.overlay_resolver() {
                    resolver.set_hovered(hovered);
                }
            }
        }

        // Global key event callbacks — fire for both press and release
        if let WindowEvent::KeyboardInput {
            event: ref key_event,
            ..
        } = event
            && let PhysicalKey::Code(code) = key_event.physical_key
            && let Some(key) = Key::from_winit(code)
        {
            let pressed = key_event.state == ElementState::Pressed;
            let mods = Modifiers {
                shift: self.modifiers.shift_key(),
                ctrl: self.modifiers.control_key(),
                alt: self.modifiers.alt_key(),
                meta: self.modifiers.super_key(),
            };
            for f in &mut self.key_event_fns {
                f(key, pressed, mods);
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let should_close = match &mut self.close_fn {
                        Some(f) => f(),
                        None => true,
                    };
                    if should_close {
                        event_loop.exit();
                    }
                }
            }

            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let key = match Key::from_winit(code) {
                        Some(k) => k,
                        None => return,
                    };

                    // F12 toggles inspector (works even during text editing)
                    #[cfg(feature = "inspector")]
                    if key == Key::F12 {
                        self.inspector_panel.toggle();
                        return;
                    }
                    // F9 toggles profiler
                    #[cfg(feature = "profiler")]
                    if key == Key::F9 {
                        self.profiler_panel.toggle();
                        return;
                    }
                    // The tree just consumed this Escape during dispatch (an
                    // overlay closed itself or swallowed the key, a drag was
                    // cancelled, a focused widget took it). Don't also run app
                    // shortcuts or system back — closing a sheet/modal must
                    // not trigger a global Escape-to-quit/back. Deliberately
                    // Escape-scoped: for other keys, global shortcuts keep
                    // firing even when a widget handled the key.
                    if key == Key::Escape && tree_consumed {
                        return;
                    }

                    let ctrl = self.modifiers.control_key();
                    let shift = self.modifiers.shift_key();
                    let alt = self.modifiers.alt_key();
                    let cmd = self.modifiers.super_key();

                    // Global shortcuts fire even when a text widget has focus
                    for entry in &mut self.shortcuts {
                        if entry.global && entry.shortcut.matches(key, ctrl, shift, alt, cmd) {
                            (entry.handler)();
                            return;
                        }
                    }

                    // Skip normal shortcuts when a text widget has focus
                    if let (Some(renderer), Some(tree)) = (&self.renderer, &self.view_tree)
                        && tree.focused_view_wants_ime(renderer.interaction_state())
                    {
                        return;
                    }

                    for entry in &mut self.shortcuts {
                        if !entry.global && entry.shortcut.matches(key, ctrl, shift, alt, cmd) {
                            (entry.handler)();
                            return;
                        }
                    }

                    // Automatic system back: an Escape nothing else wanted —
                    // no overlay, no drag, no focused widget, no app shortcut
                    // — pops the most local back scope (a NavigationStack's
                    // registered handler). The overlay tier of dispatch_back
                    // is vacuous here: an open blocking overlay would have
                    // consumed the key during dispatch above. Apps opt into
                    // Escape-to-quit with a shortcut, which ran first.
                    if key == Key::Escape
                        && let Some(tree) = &mut self.view_tree
                    {
                        crate::back::dispatch_back(tree);
                    }
                }
            }

            // The mouse back button (thumb button) is a discrete system-back
            // source: full dispatch — topmost open overlay first, then the
            // innermost registered back scope.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: winit::event::MouseButton::Back,
                ..
            } => {
                if let Some(tree) = &mut self.view_tree {
                    crate::back::dispatch_back(tree);
                }
            }

            WindowEvent::Resized(size) => {
                // handle_window_event above has already configured the
                // surface and cleared the size-dependent caches (the content
                // layer's scroll RTTs); compute_layout invalidates the scene
                // cache when the dimensions change. The viewport follows at
                // the next redraw.
                if size.width > 0 && size.height > 0 {
                    self.pending_resize = Some((size.width, size.height));
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            WindowEvent::RedrawRequested => {
                // On web, pick up async-initialized renderer
                #[cfg(target_arch = "wasm32")]
                {
                    if self.renderer.is_none() {
                        let pending = self.web_pending_init.borrow_mut().take();
                        if let Some(renderer) = pending {
                            self.finish_init(renderer);
                            // Force the renderer to match the actual canvas size
                            if let (Some(window), Some(renderer)) =
                                (&self.window, &mut self.renderer)
                            {
                                let size = window.inner_size();
                                renderer.resize(size.width, size.height);
                            }
                        }
                        if self.renderer.is_none() {
                            // Still waiting for GPU init — request another frame
                            if let Some(window) = &self.window {
                                window.request_redraw();
                            }
                            return;
                        }
                    }
                }

                // Drain main-thread callback channel (background task results)
                #[cfg(not(target_arch = "wasm32"))]
                while let Ok(f) = self.main_thread_rx.try_recv() {
                    f();
                }

                // Replay input a devtools client (the MCP server) injected,
                // before this frame's rebuild and layout. Pointer events go
                // through `window_event` so they take exactly the path a
                // real mouse does; key events enter at the renderer, since
                // winit's key events cannot be constructed outside winit.
                #[cfg(feature = "devtools")]
                if let Some(window_id) = self.window.as_ref().map(|w| w.id()) {
                    let injected = match &self.devtools {
                        Some(dt) => dt.drain_input(self.renderer.as_mut()),
                        None => Vec::new(),
                    };
                    for input in injected {
                        match input {
                            lumina_devtools::InjectedInput::Window(event) => {
                                self.window_event(event_loop, window_id, event);
                            }
                            lumina_devtools::InjectedInput::Text(event) => {
                                if let (Some(renderer), Some(tree)) =
                                    (&mut self.renderer, &mut self.view_tree)
                                {
                                    renderer.dispatch_text_input(tree, event);
                                }
                            }
                        }
                    }
                }

                #[cfg(feature = "profiler")]
                let rebuild_start = Instant::now();

                if self.needs_rebuild.get() {
                    self.needs_rebuild.set(false);
                    self.apply_pending_view();
                }

                #[cfg(feature = "profiler")]
                let rebuild_dur = rebuild_start.elapsed();

                #[cfg(feature = "inspector")]
                if let Some(tree) = &mut self.view_tree {
                    self.inspector_panel.update(tree, &mut self.inspector);
                }

                #[cfg(feature = "profiler")]
                if let (Some(renderer), Some(tree)) = (&self.renderer, &mut self.view_tree) {
                    self.profiler_panel
                        .update(tree, renderer.compositor().profiler());
                    if self.profiler_panel.is_visible() {
                        self.pacer.activity().request_frame();
                    }
                }

                // Reset engine timing after an idle period — or after the
                // window was revealed from hidden — to avoid a burst of
                // catch-up ticks from accumulated time. take_resume_pending
                // is called unconditionally so the reveal flag is always
                // cleared, even when we were also idle.
                let resumed = self.pacer.take_resume_pending();
                if self.pacer.activity().was_idle() || resumed {
                    self.engine.reset_after_idle();
                }

                // Tick animations and user callbacks
                #[cfg(feature = "profiler")]
                let tick_start = Instant::now();

                // Simulated time consumed by this frame's tick loop. Size
                // springs and presence advance by the same amount, but inside
                // and after layout: both read the bounds it produces.
                let mut frame_dt = 0.0_f32;

                if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
                    self.engine.update_timing();
                    let dt = self.engine.tick_rate().as_secs_f32();

                    // Widget timers run on real elapsed time, outside the
                    // fixed-timestep loop below. That loop's clock is reset
                    // after an idle period so springs do not replay a burst of
                    // catch-up ticks, and a timer sharing it would lose the
                    // very seconds it was waiting on: the loop would wake at
                    // the deadline, reset, advance nothing, and sleep again.
                    // A hover-delayed submenu would then open only while the
                    // pointer kept moving.
                    let timer_now = Instant::now();
                    let timer_dt = self
                        .last_timer_tick
                        .replace(timer_now)
                        .map_or(dt, |prev| (timer_now - prev).as_secs_f32());
                    // The return (timers still pending) deliberately does not
                    // feed `animations_active`: a pending timer is a deadline
                    // the pacer already wakes for, not a reason to render every
                    // frame until it fires.
                    renderer.interaction_state_mut().tick_timers(timer_dt);

                    // Snapshot scroll offsets as "prev" for interpolation
                    tree.tick_scroll_offsets();

                    let mut animations_active = false;
                    while self.engine.consume_tick() {
                        animations_active |= self
                            .engine
                            .tick_animations(renderer.interaction_state_mut());
                        animations_active |= tree.update_overlay_animations(dt);
                        animations_active |= tree.update_screen_transition(dt);
                        animations_active |= tree.update_shared_transition(dt);
                        frame_dt += dt;
                        // Registered scroll containers integrate first, so an
                        // app's own tick sees this tick's positions.
                        crate::scroll_registry::drive_physics(dt);
                        for f in &mut self.tick_fns {
                            f(dt);
                        }
                    }
                    // A scroll container mid-motion — momentum, an animated
                    // target, a bounce back from the edge, a bar due to fade
                    // — needs the next tick, which a wake-for-work loop would
                    // otherwise never schedule after a lone input event.
                    self.animations_active =
                        animations_active || crate::scroll_registry::any_animating();
                    self.has_continuous_animations = tree.has_continuous_animations();

                    // Fire any periodic callbacks whose deadlines have
                    // been reached. Reschedules each fired entry from
                    // `now` (drops missed intervals) — see the doc on
                    // `fire_due_intervals` for the rationale.
                    fire_due_intervals(&mut self.intervals, Instant::now());

                    // Partial component updates are drained after the ticks
                    // so a subtree whose signal moved during physics — a
                    // virtual list's window — is patched into this frame,
                    // not the next. Event-driven updates land here too. A
                    // full rebuild that fired earlier this frame has already
                    // replaced the tree, and the parent build recreated its
                    // components clean, so nothing stale is patched.
                    crate::component::process_partial_updates(tree, |key, err| {
                        eprintln!("patch_subtree({}) failed: {}", key, err);
                    });

                    // Then registered scroll containers follow their
                    // Scrollers (current offsets only, for interpolation),
                    // their scrollbars follow the fade, then the app's own
                    // after-tick work.
                    crate::scroll_registry::drive_offsets(tree);
                    crate::scroll_registry::drive_fades(tree);
                    for f in &mut self.after_tick_fns {
                        f(tree);
                    }
                }

                #[cfg(feature = "profiler")]
                let tick_dur = tick_start.elapsed();

                // Per-frame callbacks (read-only ViewTree access, e.g. drag position)
                if let Some(tree) = &self.view_tree {
                    for f in &mut self.frame_fns {
                        f(tree);
                    }
                }

                // Guard against re-entrancy: macOS can fire frame_did_change
                // during a render, causing a nested RedrawRequested. Skip if
                // a SurfaceTexture is already alive from an in-flight render.
                if self.rendering {
                    return;
                }

                // Apply pending resize: publish the new logical size to the
                // ambient viewport signal. Builds that read viewport() are
                // re-run synchronously by set() through normal dependency
                // tracking; builds that don't are left alone — the per-frame
                // layout pass below adapts pure flex layouts to the new
                // dimensions on its own. Surface was already configured in
                // the Resized handler; scene cache is auto-invalidated by
                // compute_layout.
                if let Some((w, h)) = self.pending_resize.take() {
                    if let Some(window) = &self.window {
                        let scale = window.scale_factor() as f32;
                        crate::viewport().set(crate::layout::Viewport {
                            width: w as f32 / scale,
                            height: h as f32 / scale,
                        });
                    }
                    // If the viewport write re-ran the build, install the
                    // fresh view now so this frame lays out the adapted tree.
                    if self.needs_rebuild.get() {
                        self.needs_rebuild.set(false);
                        self.apply_pending_view();
                    }
                }

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                // Layout (resolves overlays, measures text)
                #[cfg(feature = "profiler")]
                let layout_start = Instant::now();

                // The theme's tokens are what views resolve against, and its
                // motion profile is the ambient spring for every interactive
                // view that doesn't set its own; reading them per frame keeps
                // a theme switch in step without an extra effect.
                renderer.set_design_tokens(ThemeContext::current_theme().tokens());
                let (w, h) = renderer.size();
                if let Err(e) = renderer.layout_view_tree(tree, w, h, frame_dt) {
                    eprintln!("Layout error: {e}");
                }
                // Size springs tick inside layout, after this frame's tick
                // loop decided whether anything moves.
                self.animations_active |= tree.has_animating_sizes();

                // Image sources (raster bytes, SVGs at their laid-out size)
                // become textures here, so this must run after layout and
                // before quads are generated.
                renderer.resolve_images(tree);

                // Per-view presence (enter springs, exit ghosts, FLIP) ticks
                // AFTER layout: reconciliation reads final bounds, and ghosts
                // must tick after reconcile — the engine method handles the
                // internal ordering and the overlay trees. Its return keeps
                // the loop awake until the last ghost expires.
                self.animations_active |= renderer
                    .interaction_state_mut()
                    .update_presence_animations(tree, frame_dt);

                // Overlays inserted by the resolver (e.g. a context menu opened
                // by right-click) start with `animation_progress = 0.0` and only
                // tick once `update_overlay_animations` runs at the top of the
                // next frame. Without forcing that next frame here, the overlay
                // would render at opacity 0 and stay invisible until the next
                // external input event arrived. Re-checking after layout picks
                // up these freshly-inserted overlays.
                if tree.has_pending_overlay_animation() {
                    self.animations_active = true;
                }

                // A screen transition is installed by the resolver during the
                // layout above — after this frame's tick loop already ran — so a
                // freshly-begun one sits at progress 0 until ticked. Force the
                // next frame to start its spring; a running transition then keeps
                // requesting frames through the tick loop until it settles.
                if tree
                    .screen_transition()
                    .is_some_and(|st| !st.is_completed())
                {
                    self.animations_active = true;
                }

                // Shared-element completion handshake. Runs after layout so the
                // instant-completion cases (nothing matched, reduced motion) —
                // which resolve during the layout above — finish the same frame.
                crate::shared_transition::finish_completed(tree, &mut self.shared_on_complete);

                // A standalone morph armed this frame resolved at the layout
                // above at progress 0 (the screen-transition situation exactly);
                // force the next frame to start its spring.
                if tree.shared_transition().is_some_and(|t| !t.is_completed()) {
                    self.animations_active = true;
                }

                // Drain post-build callbacks registered during overlay content
                // builds (e.g. toggle knob animation sync). The main-tree callbacks
                // are drained in apply_pending_view(); overlay content is built by
                // the resolver inside layout_view_tree, so a second drain is needed.
                crate::run_post_build(renderer.interaction_state_mut());

                // Registered scroll containers learn their laid-out bounds
                // before the app's own after-layout callbacks run.
                crate::scroll_registry::drive_bounds(tree);

                // Scroll timelines read this frame's offsets (step 10) against
                // this frame's bounds (step 14): both are current only here.
                renderer
                    .interaction_state_mut()
                    .drive_scroll_timelines(tree);

                // After-layout callbacks (content size queries, scroll offsets)
                for f in &mut self.after_layout_fns {
                    f(tree);
                }

                // Push each fill-mode container's measured height into its
                // signal, so a virtualized list that fills its parent learns
                // how tall it actually is and re-renders the right rows.
                crate::apply_measured_sizes(tree);

                #[cfg(feature = "profiler")]
                let layout_dur = layout_start.elapsed();

                // Record app-level phase timings into the profiler's span
                // collector. These are drained alongside compositor spans
                // when end_frame() runs inside present().
                #[cfg(feature = "profiler")]
                {
                    let profiler = renderer.compositor().profiler();
                    profiler.record_phase("app:rebuild", rebuild_dur);
                    profiler.record_phase("app:tick", tick_dur);
                    profiler.record_phase("app:layout", layout_dur);

                    // Drain sub-phase measurements recorded by build closures
                    // via the thread-local accumulator.
                    let build_phases = crate::drain_build_phases();
                    for &(label, dur) in &build_phases {
                        profiler.record_phase(label, dur);
                    }

                    // Log all phases on rebuild frames (rebuild_dur > 0 means
                    // the build closure ran this frame).
                    if rebuild_dur.as_micros() > 0 {
                        tracing::info!(
                            rebuild_us = rebuild_dur.as_micros() as u64,
                            tick_us = tick_dur.as_micros() as u64,
                            layout_us = layout_dur.as_micros() as u64,
                            "rebuild frame"
                        );
                        for (label, dur) in &build_phases {
                            tracing::info!(
                                phase = label,
                                us = dur.as_micros() as u64,
                                "  build phase"
                            );
                        }
                    }
                }

                // Render

                let bg = match &self.background {
                    Some(BackgroundSource::Static(c)) => *c,
                    Some(BackgroundSource::Reactive(s)) => s.get(),
                    None => ThemeContext::current_theme().colors().background,
                };
                let clear_color = wgpu::Color {
                    r: bg.r as f64,
                    g: bg.g as f64,
                    b: bg.b as f64,
                    a: 1.0,
                };

                // Paced animation time: frozen across any interval the window
                // was hidden, so continuous animations resume in place rather
                // than jumping forward on reveal.
                let time = self.pacer.time(now);
                let alpha = self.engine.interpolation_alpha();
                self.rendering = true;
                let frame_result = renderer.frame(clear_color, time);
                // Observe the acquire outcome for occlusion inference: a
                // SurfaceOccluded/timeout here is how a hidden window is
                // detected on platforms without an Occluded event.
                self.pacer.observe_frame_result(&frame_result, now);
                let result = frame_result
                    .map(|frame| frame.animated_clipped_view_tree(tree, alpha).present());
                self.rendering = false;

                match result {
                    Ok(Ok(output)) => {
                        // Update text hit-test cache for click-to-position
                        let hit_caches = renderer.text_hit_caches().clone();
                        crate::set_text_hit_cache(hit_caches);

                        // Publish keyboard-occlusion insets to build closures
                        crate::set_safe_area_insets(renderer.safe_area_insets());

                        // Keep the focused widget clear of the on-screen
                        // keyboard (and reveal it when focus moves offscreen)
                        reveal_focused_widget(
                            renderer,
                            tree,
                            &mut self.reveal_insets,
                            &mut self.reveal_focused,
                        );

                        // A screen reader asked for a view to be brought into
                        // sight. The engine recorded the request during the
                        // frame rather than scrolling, because scroll position
                        // is ours — the registered containers' signals — so it
                        // is performed here, the same way as above.
                        if let Some(key) = tree.take_reveal_request()
                            && let Some(visible) = unobscured_region(renderer, tree)
                        {
                            reveal_in_tree(tree, &key, visible);
                        }

                        // Track IME state for cursor blink scheduling
                        self.ime_active = output.ime_allowed;

                        // When a text field is focused, check if the cursor blink
                        // phase changed. Incrementing blink_tick triggers the build
                        // Effect to re-run, producing a view with the updated
                        // cursor visibility.
                        if output.ime_allowed {
                            let elapsed = self.start_time.elapsed().as_millis() as u64;
                            let phase = (elapsed / 500).is_multiple_of(2);
                            if phase != self.last_blink_phase {
                                self.last_blink_phase = phase;
                                self.blink_tick.update(|t| *t = t.wrapping_add(1));
                            }
                        }
                    }
                    // Transient surface states (hidden window, reconfiguring
                    // surface) are not real errors — the pacer has already
                    // recorded any occlusion and the renderer recovers next
                    // frame. Only genuine failures are worth logging.
                    Ok(Err(e)) if !is_transient_surface_error(&e) => {
                        eprintln!("Render error: {e}")
                    }
                    Err(e) if !is_transient_surface_error(&e) => {
                        eprintln!("Frame error: {e}")
                    }
                    Ok(Err(_)) | Err(_) => {}
                }

                // If a re-entrant Resized arrived during rendering (from
                // surface.configure() triggering frame_did_change), request
                // another frame so it gets applied in the next Phase 1.
                if self.pending_resize.is_some()
                    && let Some(window) = &self.window
                {
                    window.request_redraw();
                }

                #[cfg(feature = "devtools")]
                if let (Some(dt), Some(tree)) = (&self.devtools, &self.view_tree) {
                    dt.tick(tree, self.renderer.as_mut());
                }

                // Frame request is handled by about_to_wait() via ActivityState
            }

            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = mods.state();
            }

            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::HoveredFile(path) => {
                if let Some(f) = &mut self.file_drop_fn {
                    f(FileDropEvent::Hovered { path });
                }
            }

            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::DroppedFile(path) => {
                if let Some(f) = &mut self.file_drop_fn {
                    f(FileDropEvent::Dropped { path });
                }
            }

            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::HoveredFileCancelled => {
                if let Some(f) = &mut self.file_drop_fn {
                    f(FileDropEvent::Cancelled);
                }
            }

            _ => {}
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: ()) {
        // Woken by MainThreadSender — a background task posted a callback.
        // Request a frame so RedrawRequested fires and drains the channel.
        self.pacer.activity().request_frame();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();

        // Signal-driven rebuilds (e.g. cursor moved via arrow key) need an
        // immediate redraw so the updated view is applied this frame — latch
        // a frame request the pacer will honour below.
        if self.needs_rebuild.get() {
            self.pacer.activity().request_frame();
        }

        // Wall-clock wake-up sources: cursor blink, tooltip delays, and
        // periodic intervals all need the loop to wake at a specific
        // instant even when no input or animation is pending. Collect each
        // subsystem's next deadline and pick the earliest — a single wake
        // ensures the most urgent deadline wins regardless of which
        // subsystem registered it (a 200 ms blink must not preempt a 50 ms
        // interval). Native only: the wasm loop is rAF-driven and runs
        // continuously while visible, so these fire inside the next
        // RedrawRequested without WaitUntil scheduling.
        let external_deadline = self.next_external_deadline(now);

        // continuous_redraw is expressed as a perpetual continuous animation
        // so the pacer still gates it on visibility — unlike the old
        // unconditional bypass, a hidden window now stops rendering.
        let pace = self.pacer.decide(
            now,
            DecideInputs {
                animations_active: self.animations_active,
                has_continuous: self.has_continuous_animations || self.continuous_redraw,
                external_deadline,
            },
        );

        match pace {
            Pace::Render => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            Pace::WakeAt(deadline) => {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            }
            Pace::Sleep => {
                event_loop.set_control_flow(ControlFlow::Wait);
            }
        }
    }
}

impl RunnerState {
    /// The earliest wall-clock instant a timing subsystem needs the loop to
    /// wake at — cursor blink, tooltip delay, a widget timer, or a periodic
    /// interval — regardless of input or animation. `None` when nothing is
    /// scheduled.
    ///
    /// Native only: on wasm the loop is `requestAnimationFrame`-driven, so
    /// these subsystems fire inside the next frame without a scheduled wake.
    #[cfg(not(target_arch = "wasm32"))]
    fn next_external_deadline(&self, now: Instant) -> Option<Instant> {
        let deadlines = [
            self.cursor_blink_next_wake(now),
            self.tooltip_next_wake(),
            self.widget_timer_next_wake(now),
            next_interval_wake(&self.intervals),
        ];
        earliest_wake(&deadlines)
    }

    #[cfg(target_arch = "wasm32")]
    fn next_external_deadline(&self, _now: Instant) -> Option<Instant> {
        None
    }
}

/// Whether a render/frame failure is a transient surface state to skip
/// silently rather than log: the window is hidden (occlusion is tracked by
/// the [`FramePacer`]) or the surface is mid-reconfigure, both of which the
/// renderer recovers from on the next frame.
fn is_transient_surface_error(err: &RenderError) -> bool {
    matches!(
        err,
        RenderError::SurfaceOccluded
            | RenderError::SurfaceAcquire(
                SurfaceFailure::Lost | SurfaceFailure::Outdated | SurfaceFailure::Timeout,
            )
    )
}

// ---------------------------------------------------------------------------
// Auto-scroll helpers
// ---------------------------------------------------------------------------

/// Margin kept between a revealed widget and the visible-region edge — a
/// field flush against the keyboard reads as clipped.
const REVEAL_MARGIN: f32 = 8.0;

/// Scrolls the focused widget into the unobscured region when the on-screen
/// keyboard changes or focus moves.
///
/// This is the runner half of platform reveal behavior (`scrollIntoView`,
/// `scrollRectToVisible`); the geometry lives in
/// [`lumina::layout::reveal_delta`] and the ancestor walk in
/// [`ViewTree::scroll_ancestors_of_key`]. Adjustments are routed through the
/// signals scroll containers registered via
/// [`register_scroll_container`](crate::register_scroll_container) — the
/// signal each container's gestures already drive stays the single authority
/// over scroll position.
///
/// Edge-triggered: fires when the safe-area insets or the focused key change,
/// never continuously. Containers are adjusted nearest-first; the predicted
/// (clamp-aware) shift carries to outer containers so what an inner container
/// can't reveal bubbles outward.
fn reveal_focused_widget(
    renderer: &Renderer,
    tree: &ViewTree,
    last_insets: &mut lumina::api::SafeAreaInsets,
    last_focused: &mut Option<String>,
) {
    let insets = renderer.safe_area_insets();
    let focused: Option<String> = renderer
        .interaction_state()
        .focused()
        .map(|k| k.to_string());

    let edge = insets != *last_insets || focused != *last_focused;
    *last_insets = insets;
    *last_focused = focused.clone();
    if !edge {
        return;
    }

    let Some(key) = focused else { return };
    let Some(visible) = unobscured_region(renderer, tree) else {
        return;
    };
    reveal_in_tree(tree, &key, visible);
}

/// The window minus whatever platform UI obscures it — the region a revealed
/// view has to end up inside.
fn unobscured_region(renderer: &Renderer, tree: &ViewTree) -> Option<lumina::Rect> {
    let insets = renderer.safe_area_insets();
    let root = tree.cached_bounds()?;
    Some(lumina::Rect::new(
        root.x + insets.left,
        root.y + insets.top,
        (root.width - insets.left - insets.right).max(0.0),
        (root.height - insets.top - insets.bottom).max(0.0),
    ))
}

/// Adjusts registered scroll containers, nearest first, so the view with
/// `key` sits inside `visible`. The tree+registry core of
/// [`reveal_focused_widget`], separated so it's testable without a renderer.
fn reveal_in_tree(tree: &ViewTree, key: &str, visible: lumina::Rect) {
    let Some((_, mut rect)) = tree.view_by_key(key) else {
        return;
    };

    for (container_key, container_bounds) in tree.scroll_ancestors_of_key(key) {
        let Some(region) = container_bounds.intersection(&visible) else {
            continue;
        };
        let (dx, dy) = lumina::layout::reveal_delta(rect, region, REVEAL_MARGIN);
        if dx == 0.0 && dy == 0.0 {
            continue;
        }
        let Some(signal) = crate::scroll_container_signal(&container_key) else {
            continue;
        };

        let mut state = signal.get();
        // Clamp-aware application: predict the actual shift so outer
        // containers pick up what an inner container couldn't reveal.
        let max_y = (state.content_height() - state.viewport_height()).max(0.0);
        let max_x = (state.content_width() - state.viewport_width()).max(0.0);
        let applied_y = (state.offset() + dy).clamp(0.0, max_y) - state.offset();
        let applied_x = (state.offset_x() + dx).clamp(0.0, max_x) - state.offset_x();
        if applied_x == 0.0 && applied_y == 0.0 {
            continue;
        }
        if applied_y != 0.0 {
            state.scroll_to(state.offset() + applied_y, true);
        }
        if applied_x != 0.0 {
            state.scroll_to_x(state.offset_x() + applied_x, true);
        }
        signal.set(state);
        rect.x -= applied_x;
        rect.y -= applied_y;
    }
}

/// Wraps a user's content view in a scroll container.
///
/// The viewport fills the window and clips overflow. The content wrapper
/// gets scroll offset applied after layout to enable smooth scrolling.
/// Sizes the root view to fill the window on any axis the app left `Auto`.
///
/// An unsized root collapses to fit-content: layout still "works", the tree
/// just doesn't reach the window edges — a silent failure every windowed app
/// used to paper over with `.width_percent(100.0).height_percent(100.0)`.
/// The fill is per-axis and touches only `Auto`, so a root that sizes itself
/// (px or percent, on either axis) keeps that size.
///
/// This is the non-scrollable variant; roots headed into the scroll wrapper
/// go through [`fill_auto_scroll_root`] instead, because a definite height
/// would cap the scrollable extent at one screen.
fn fill_auto_root_axes(view: View) -> View {
    view.with_style(|mut s| {
        if matches!(s.width, Dimension::Auto) {
            s.width = Dimension::Percent(100.0);
        }
        if matches!(s.height, Dimension::Auto) {
            s.height = Dimension::Percent(100.0);
        }
        s
    })
}

/// Gives the app root the theme's text colour unless it sets its own, so a
/// bare `View::new().text(..)` anywhere in the app inherits a themed colour
/// instead of the engine's black fallback.
fn seed_root_text_color(view: View) -> View {
    let text = ThemeContext::current_theme().colors().text;
    view.with_style(|mut s| {
        if s.text_color.is_none() {
            s.text_color = Some(text);
        }
        s
    })
}

/// Prepares the app root for the scrollable wrapper.
///
/// Inside the column-direction wrapper an `Auto` width already stretches to
/// the window (flex cross-axis stretch), and an `Auto` height must stay
/// content-driven so content taller than the window produces a scrollable
/// extent. The one gap is content *shorter* than the window: a pure-auto
/// root would stop above the bottom edge, so an `Auto` height gains
/// `min_height: 100%` — tall content still grows past it and scrolls.
fn fill_auto_scroll_root(view: View) -> View {
    view.with_style(|mut s| {
        if matches!(s.height, Dimension::Auto) && matches!(s.min_height, Dimension::Auto) {
            s.min_height = Dimension::Percent(100.0);
        }
        s
    })
}

fn wrap_in_scroll_container(content: View, scroll: &Signal<crate::ScrollState>) -> View {
    let scroll_signal = scroll.clone();

    // The viewport→content chain is column-direction on purpose: heights are
    // then flex MAIN-axis sizes, which taffy derives from content, so a tall
    // app root propagates its full extent up to the viewport's content size
    // (what `content_size_by_key` reports and scrolling runs on). In a row
    // chain, heights are cross-axis sizes and align-items stretch clamps
    // every level to the window — the scroll extent can never exceed one
    // screen. Widths are unaffected: the cross-axis stretch is exactly what
    // makes the content fill the window horizontally.
    View::new()
        .key("app-scroll-viewport")
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .overflow(Overflow::Scroll),
        )
        .on_scroll(move |event| {
            let mut state = scroll_signal.get();

            // This viewport scrolls only vertically, so it must not claim a drag
            // it cannot apply. A horizontal-dominant event (trackpad swipe,
            // shift+wheel) belongs to a horizontal scroller or the pan waiting on
            // this edge; a vertical event pinned at its bound (or with nothing to
            // scroll) belongs to whatever is behind it. Everything else propagates
            // — which on the touch path is `ScrollDelivery::Declined`, keeping the
            // sequence for the waiting recognizer instead of starving it into a
            // scroll. `can_consume_vertical` is judged on the clamped offset, so a
            // rubber-band bounce is not mistaken for room.
            let vertical_intent = event.delta_y.abs() >= event.delta_x.abs();
            if !vertical_intent || !state.can_consume_vertical(event) {
                return EventResult::Propagate;
            }

            state.apply_event_vertical(event);
            scroll_signal.set(state);
            EventResult::Consume
        })
        .child({
            let mut style = Style::new().column().width_percent(100.0);
            style.min_height = Dimension::Percent(100.0);
            style.flex_shrink = 0.0;
            View::new()
                .key("app-scroll-content")
                .style(style)
                .child(content)
        })
}

#[cfg(test)]
mod root_fill_tests {
    use super::*;
    use lumina::{Style, View, ViewTree};

    fn bounds_of(tree: &ViewTree, key: &str) -> lumina::Rect {
        let (_, bounds) = tree.view_by_key(key).expect("view is registered by key");
        bounds
    }

    #[test]
    fn auto_sized_root_fills_the_window() {
        let child = View::new().style(Style::new().width(100.0).height(50.0));
        let root = fill_auto_root_axes(View::new().key("root").child(child));

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");

        let bounds = bounds_of(&tree, "root");
        assert_eq!(bounds.width, 800.0, "auto width fills the window");
        assert_eq!(bounds.height, 600.0, "auto height fills the window");
    }

    /// A raw text view with no colour of its own inherits the theme's text
    /// colour through the seeded root rather than the engine's black fallback.
    #[test]
    fn raw_text_under_the_root_inherits_the_theme_colour() {
        ThemeContext::ensure_current();
        let expected = ThemeContext::current_theme().colors().text;
        let caption = View::new().text("hello");
        let caption_id = caption.id();
        let root =
            fill_auto_root_axes(seed_root_text_color(View::new().key("root").child(caption)));

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");
        let text = tree.generate_positioned_text(None);
        let caption = text
            .iter()
            .find(|t| t.view_id == caption_id)
            .expect("caption is positioned");
        assert_eq!(
            caption.color,
            [expected.r, expected.g, expected.b, expected.a],
            "raw text takes the theme text colour"
        );
    }

    /// A root that sets its own text colour keeps it.
    #[test]
    fn root_text_colour_is_left_alone() {
        ThemeContext::ensure_current();
        let caption = View::new().text("hello");
        let caption_id = caption.id();
        let root = seed_root_text_color(
            View::new()
                .style(Style::new().text_color(lumina::Color::RED))
                .child(caption),
        );

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");
        let text = tree.generate_positioned_text(None);
        let caption = text
            .iter()
            .find(|t| t.view_id == caption_id)
            .expect("caption is positioned");
        assert_eq!(
            caption.color,
            [1.0, 0.0, 0.0, 1.0],
            "the root's own colour wins"
        );
    }

    #[test]
    fn explicitly_sized_axis_is_left_alone() {
        let root = fill_auto_root_axes(View::new().key("root").style(Style::new().width(300.0)));

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");

        let bounds = bounds_of(&tree, "root");
        assert_eq!(bounds.width, 300.0, "explicit width is respected");
        assert_eq!(bounds.height, 600.0, "the auto axis still fills");
    }

    /// Lays out an app root through the same path the build effect uses in
    /// scrollable mode: root-fill, then the scroll wrapper.
    fn layout_scrollable(app_root: View, w: f32, h: f32) -> ViewTree {
        let signal = Signal::new(crate::ScrollState::new());
        let wrapped = wrap_in_scroll_container(fill_auto_scroll_root(app_root), &signal);
        let mut tree = ViewTree::new(wrapped).expect("tree");
        tree.compute_layout(w, h).expect("layout");
        tree
    }

    /// A view fading inside the app renders as one layer: the scroll
    /// viewport's clip rides the layer's composite instead of forcing every
    /// fade to premultiply per primitive.
    #[test]
    fn a_fade_under_the_scroll_viewport_renders_as_one_layer() {
        let card = View::new()
            .key("card")
            .style(
                Style::new()
                    .width(200.0)
                    .height(100.0)
                    .background(lumina::Color::RED),
            )
            .child(
                View::new().style(
                    Style::new()
                        .width(80.0)
                        .height(20.0)
                        .background(lumina::Color::WHITE),
                ),
            );
        let mut tree = layout_scrollable(View::new().key("root").child(card), 800.0, 600.0);
        assert!(tree.set_node_transform_by_key(
            "card",
            lumina::layout::NodeTransform {
                opacity: 0.5,
                ..Default::default()
            },
        ));

        let scene = tree.generate_clipped_scene(&lumina::layout::InteractionContext::new(), 0.0);
        let group = scene
            .quad_groups
            .iter()
            .find(|g| g.filter.as_ref().is_some_and(|f| f.is_fade()))
            .expect("the fading card renders in a fade region");
        assert_eq!(group.filter.as_ref().map(|f| f.opacity), Some(0.5));
        assert_eq!(group.quads.len(), 2, "the card and its child are one layer");
        let viewport = bounds_of(&tree, "app-scroll-viewport");
        assert_eq!(
            group.clip_rect,
            Some([viewport.x, viewport.y, viewport.width, viewport.height]),
            "the viewport's clip is the layer's"
        );
    }

    /// Content taller than the window: the viewport fills the window while
    /// its content size — what the runner reads via `content_size_by_key`
    /// to drive scrolling — reports the full overflowing extent, and the
    /// auto-width root still stretches to the window edge.
    #[test]
    fn scrollable_root_reports_overflowing_extent() {
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column())
            .child(View::new().style(Style::new().width(100.0).height(900.0)));
        let tree = layout_scrollable(app_root, 400.0, 600.0);

        let viewport = bounds_of(&tree, "app-scroll-viewport");
        assert_eq!(viewport.width, 400.0, "viewport fills the window width");
        assert_eq!(viewport.height, 600.0, "viewport fills the window height");

        let root = bounds_of(&tree, "app-root");
        assert_eq!(root.width, 400.0, "auto-width root stretches to the window");
        assert_eq!(root.height, 900.0, "root height stays content-driven");

        let (_, extent) = tree
            .content_size_by_key("app-scroll-viewport")
            .expect("viewport reports a content size");
        assert_eq!(
            extent, 900.0,
            "scrollable extent is the full content height"
        );
    }

    /// Content shorter than the window: the root's min-height fill keeps its
    /// background reaching the bottom edge, and the extent matches the
    /// window so scrolling never engages.
    #[test]
    fn scrollable_root_shorter_than_window_reaches_the_bottom() {
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column())
            .child(View::new().style(Style::new().width(100.0).height(100.0)));
        let tree = layout_scrollable(app_root, 400.0, 600.0);

        let root = bounds_of(&tree, "app-root");
        assert_eq!(root.width, 400.0, "root stretches to the window width");
        assert_eq!(root.height, 600.0, "root reaches the bottom edge");

        let (_, extent) = tree
            .content_size_by_key("app-scroll-viewport")
            .expect("viewport reports a content size");
        assert_eq!(extent, 600.0, "nothing to scroll");
    }

    /// Builds a tree through the real scroll wrapper with the content/viewport
    /// heights the runner would measure post-layout. `content_h > viewport_h`
    /// puts the wrapper in its "content overflows" state — the state in which
    /// the pre-fix handler consumed *every* event regardless of axis.
    fn scrollable_wrapper(
        content_h: f32,
        viewport_h: f32,
    ) -> (ViewTree, Signal<crate::ScrollState>) {
        // Bounds the registry driver would push after layout.
        let mut seeded = crate::ScrollState::new();
        seeded.set_bounds(0.0, 0.0, content_h, viewport_h);
        let signal = Signal::new(seeded);
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column())
            .child(View::new().style(Style::new().width_percent(100.0).height(content_h)));
        let wrapped = wrap_in_scroll_container(fill_auto_scroll_root(app_root), &signal);
        let mut tree = ViewTree::new(wrapped).expect("tree");
        tree.compute_layout(400.0, viewport_h).expect("layout");
        (tree, signal)
    }

    /// A horizontal scroll over a vertically-scrollable root is not claimed:
    /// the wrapper only ever applies vertical motion, so consuming a horizontal
    /// swipe would silently drop it. A shift+wheel (`delta_x` dominant with a
    /// residual `delta_y`) must not be misread as vertical either.
    #[test]
    fn a_horizontal_scroll_is_not_consumed_by_the_vertical_wrapper() {
        let (mut tree, signal) = scrollable_wrapper(900.0, 600.0);
        let mut ctx = lumina::InteractionContext::new();
        let before = signal.get().offset();

        let pure_horizontal = lumina::ScrollEvent::new(200.0, 300.0, -80.0, 0.0).with_precise(true);
        assert!(
            !tree.handle_scroll_event(&mut ctx, pure_horizontal),
            "a vertical-only viewport must propagate a horizontal scroll, not swallow it"
        );

        let shift_wheel = lumina::ScrollEvent::new(200.0, 300.0, -80.0, -20.0);
        assert!(
            !tree.handle_scroll_event(&mut ctx, shift_wheel),
            "a horizontal-dominant wheel is not vertical intent"
        );

        assert_eq!(
            signal.get().offset(),
            before,
            "and neither moves the vertical offset"
        );
    }

    /// Vertical scrolling still consumes and still moves the offset.
    #[test]
    fn a_vertical_scroll_still_consumes_and_moves_the_offset() {
        let (mut tree, signal) = scrollable_wrapper(900.0, 600.0);
        let mut ctx = lumina::InteractionContext::new();

        // A downward wheel: negative `delta_y` scrolls the content down, so the
        // offset advances from the top where there is room to travel.
        let event = lumina::ScrollEvent::new(200.0, 300.0, 0.0, -120.0).with_precise(true);
        assert!(
            tree.handle_scroll_event(&mut ctx, event),
            "a vertical scroll with room is consumed"
        );
        assert!(
            signal.get().offset() > 0.0,
            "and the offset advances, got {}",
            signal.get().offset()
        );
    }

    /// Pinned at the top, a further scroll-up has nowhere to go, so the wrapper
    /// propagates rather than claim it. This is the deliberate edge behaviour §2
    /// relies on: the touch tri-state reads it as `Declined` and keeps the
    /// sequence for a waiting pan / ancestor instead of stranding the drag.
    #[test]
    fn a_vertical_scroll_pinned_at_the_edge_propagates() {
        let (mut tree, signal) = scrollable_wrapper(900.0, 600.0);
        let mut ctx = lumina::InteractionContext::new();

        // At offset 0, a scroll *up* (positive `delta_y`) pushes past the top.
        let event = lumina::ScrollEvent::new(200.0, 300.0, 0.0, 120.0).with_precise(true);
        assert!(
            !tree.handle_scroll_event(&mut ctx, event),
            "a scroller pinned at its edge propagates"
        );
        assert_eq!(signal.get().offset(), 0.0, "and stays put");
    }

    /// Content shorter than the window: `max_scroll` is 0, so even a vertical
    /// wheel has no room. Guards the removed `content <= viewport` early return,
    /// now folded into `can_consume_vertical`.
    #[test]
    fn a_vertical_scroll_with_nothing_to_scroll_propagates() {
        let (mut tree, signal) = scrollable_wrapper(400.0, 600.0);
        let mut ctx = lumina::InteractionContext::new();

        let event = lumina::ScrollEvent::new(200.0, 300.0, 0.0, -120.0).with_precise(true);
        assert!(
            !tree.handle_scroll_event(&mut ctx, event),
            "nothing to scroll: propagate"
        );
        assert_eq!(signal.get().offset(), 0.0);
    }

    /// The behaviour the fix protects, at runtime shape: a non-edge horizontal
    /// pan under the wrapper claims a horizontal touch drag. It is *not*
    /// edge-filtered, so `13e1ece`'s edge exemption does not cover it — only the
    /// wrapper declining the horizontal offer keeps it from being starved into a
    /// vertical scroll. The lumina-side analog is
    /// `an_edge_pan_outranks_a_hungry_scroller_under_the_finger`, but that drives
    /// a stub scroller; this drives the real `wrap_in_scroll_container`.
    #[test]
    fn a_horizontal_pan_under_the_wrapper_claims_the_touch_drag() {
        use lumina::{InteractionContext, PanAxis, PanGesture, PanPhase};
        use std::sync::{Arc, Mutex};
        use winit::event::TouchPhase;

        let began = Arc::new(Mutex::new(false));
        let began_in = began.clone();

        let mut seeded = crate::ScrollState::new();
        seeded.set_bounds(0.0, 0.0, 2000.0, 600.0);
        let signal = Signal::new(seeded);
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column().width_percent(100.0).height(2000.0))
            .on_pan(PanGesture::new(PanAxis::Horizontal), move |phase| {
                if matches!(phase, PanPhase::Begin { .. }) {
                    *began_in.lock().unwrap() = true;
                }
                EventResult::Consume
            });
        let wrapped = wrap_in_scroll_container(fill_auto_scroll_root(app_root), &signal);
        let mut tree = ViewTree::new(wrapped).expect("tree");
        tree.compute_layout(400.0, 600.0).expect("layout");

        let mut ctx = InteractionContext::new();
        // A real phone flick: the first move jumps past the 8 px touch slop
        // horizontally, so arbitration runs on a fully-formed horizontal drag.
        tree.handle_touch(&mut ctx, 1, TouchPhase::Started, 200.0, 300.0);
        tree.compute_layout(400.0, 600.0).expect("layout");
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 240.0, 304.0);

        assert!(
            *began.lock().unwrap(),
            "the wrapper is a vertical scroller; a horizontal drag must reach the \
             pan under it, not be swallowed as a vertical scroll"
        );
    }

    /// A list scroll view inside the runner's own wrapper, dragged by touch at
    /// runtime shape. Returns the tree, the list's scroll signal seeded at
    /// `list_offset` (of a 700 px range), and the page's.
    fn list_in_a_tall_page(
        list_offset: f32,
    ) -> (
        ViewTree,
        Signal<crate::ScrollState>,
        Signal<crate::ScrollState>,
    ) {
        let mut list_state = crate::ScrollState::new();
        list_state.set_bounds(0.0, 0.0, 1000.0, 300.0);
        list_state.set_offset(list_offset);
        let list_signal = Signal::new(list_state);
        let list = crate::widgets::scroll_view(
            View::new().style(Style::new().width(400.0).height(1000.0)),
        )
        .scroll(&list_signal)
        .viewport_height(300.0)
        .content_height(1000.0)
        .build();

        let mut page_state = crate::ScrollState::new();
        page_state.set_bounds(0.0, 0.0, 2000.0, 600.0);
        let page_signal = Signal::new(page_state);
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column().width_percent(100.0).height(2000.0))
            .child(list);
        let wrapped = wrap_in_scroll_container(fill_auto_scroll_root(app_root), &page_signal);
        let mut tree = ViewTree::new(wrapped).expect("tree");
        tree.compute_layout(400.0, 600.0).expect("layout");
        (tree, list_signal, page_signal)
    }

    /// A list already at its end hands a new drag to the page, as a browser
    /// page does under a pinned inner list.
    #[test]
    fn a_drag_on_a_list_at_its_end_scrolls_the_page() {
        use lumina::InteractionContext;
        use winit::event::TouchPhase;

        let (mut tree, list, page) = list_in_a_tall_page(700.0);
        let mut ctx = InteractionContext::new();

        // The finger moves up: the content would scroll down, past the list's end.
        tree.handle_touch(&mut ctx, 1, TouchPhase::Started, 200.0, 250.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 200.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 150.0);

        assert_eq!(list.get().offset(), 700.0, "the list is at its end");
        assert!(page.get().offset() > 0.0, "the page takes the drag");
    }

    /// A drag the list took stays with the list when it reaches its end: the
    /// page moves only on the next gesture.
    #[test]
    fn a_drag_that_runs_a_list_out_does_not_scroll_the_page() {
        use lumina::InteractionContext;
        use winit::event::TouchPhase;

        let (mut tree, list, page) = list_in_a_tall_page(690.0);
        let mut ctx = InteractionContext::new();

        tree.handle_touch(&mut ctx, 1, TouchPhase::Started, 200.0, 250.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 200.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 150.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 100.0);

        assert!(list.get().offset() > 690.0, "the list took the drag");
        assert_eq!(page.get().offset(), 0.0, "the page never moves mid-gesture");
    }
}

#[cfg(test)]
mod reveal_tests {
    use super::*;
    use lumina::{Overflow, Style, View};

    /// A field parked under the keyboard gets its scroll container adjusted
    /// (clamped to the container's real scroll range).
    #[test]
    fn reveal_scrolls_focused_field_toward_visible_region() {
        // 840 of content in a 600-tall viewport; the field is the last 40.
        let field = View::new()
            .key("reveal-field")
            .style(Style::new().width(100.0).height(40.0));
        let spacer = View::new().style(Style::new().width(100.0).height(800.0));
        let content = View::new()
            .key("reveal-content")
            .style(Style::new().column().width(200.0))
            .child(spacer)
            .child(field);
        let viewport = View::new()
            .key("reveal-viewport")
            .style(
                Style::new()
                    .width(200.0)
                    .height(600.0)
                    .overflow(Overflow::Scroll),
            )
            .child(content);
        let mut tree = ViewTree::new(View::new().child(viewport)).expect("tree");
        tree.compute_layout(400.0, 600.0).expect("layout");

        let signal = Signal::new(crate::ScrollState::new());
        {
            let mut state = signal.get();
            state.set_bounds(0.0, 0.0, 840.0, 600.0);
            signal.set(state);
        }
        crate::register_scroll_container(crate::ScrollContainer::new(
            "reveal-viewport",
            &crate::ScrollController::from_signals(
                &signal,
                None,
                None,
                crate::ScrollAxis::Vertical,
            ),
        ));

        // Keyboard covers the bottom half: only y 0..300 stays visible.
        reveal_in_tree(
            &tree,
            "reveal-field",
            lumina::Rect::new(0.0, 0.0, 400.0, 300.0),
        );

        // The adjustment is animated; run the spring to rest. The needed
        // scroll (548) exceeds the range, so it clamps to max (240).
        let mut state = signal.get();
        for _ in 0..600 {
            state.tick(1.0 / 60.0);
        }
        assert!(
            (state.offset() - 240.0).abs() < 1.0,
            "expected clamped max scroll 240, got {}",
            state.offset()
        );
    }

    /// The screen reader's half of the same behaviour: the engine records
    /// what was asked during the frame, and the runner performs it against
    /// the registered containers — the two lines above `unobscured_region`.
    #[test]
    fn a_screen_reader_can_ask_for_a_row_to_be_revealed() {
        use lumina::a11y::AccessibilityAction;
        use lumina::layout::InteractionContext;

        let row = View::new()
            .key("far-row")
            .role(lumina::Role::ListItem)
            .style(Style::new().width(100.0).height(40.0));
        let spacer = View::new().style(Style::new().width(100.0).height(800.0));
        // An explicit content height: a column inside the viewport otherwise
        // shrinks to it, and the row would never be out of sight.
        let content = View::new()
            .style(Style::new().column().width(200.0).height(840.0))
            .child(spacer)
            .child(row);
        let viewport = View::new()
            .key("at-viewport")
            .style(
                Style::new()
                    .width(200.0)
                    .height(600.0)
                    .overflow(Overflow::Scroll),
            )
            .child(content);
        let mut tree = ViewTree::new(View::new().child(viewport)).expect("tree");
        tree.compute_layout(400.0, 600.0).expect("layout");

        let signal = Signal::new(crate::ScrollState::new());
        {
            let mut state = signal.get();
            state.set_bounds(0.0, 0.0, 840.0, 600.0);
            signal.set(state);
        }
        crate::register_scroll_container(crate::ScrollContainer::new(
            "at-viewport",
            &crate::ScrollController::from_signals(
                &signal,
                None,
                None,
                crate::ScrollAxis::Vertical,
            ),
        ));

        let target = tree.find_view_by_key("far-row").expect("row");
        let mut ctx = InteractionContext::new();
        assert!(tree.perform_accessibility_action(&mut ctx, AccessibilityAction::Reveal(target)));

        let key = tree
            .take_reveal_request()
            .expect("the request was recorded");
        reveal_in_tree(&tree, &key, lumina::Rect::new(0.0, 0.0, 400.0, 600.0));

        let mut state = signal.get();
        for _ in 0..600 {
            state.tick(1.0 / 60.0);
        }
        assert!(
            state.offset() > 200.0,
            "the row was scrolled into sight, offset {}",
            state.offset()
        );
    }

    /// A field already visible must not move.
    #[test]
    fn reveal_leaves_visible_field_alone() {
        let field = View::new()
            .key("still-field")
            .style(Style::new().width(100.0).height(40.0));
        let content = View::new().style(Style::new().width(200.0)).child(field);
        let viewport = View::new()
            .key("still-viewport")
            .style(
                Style::new()
                    .width(200.0)
                    .height(600.0)
                    .overflow(Overflow::Scroll),
            )
            .child(content);
        let mut tree = ViewTree::new(View::new().child(viewport)).expect("tree");
        tree.compute_layout(400.0, 600.0).expect("layout");

        let signal = Signal::new(crate::ScrollState::new());
        {
            let mut state = signal.get();
            state.set_bounds(0.0, 0.0, 840.0, 600.0);
            signal.set(state);
        }
        crate::register_scroll_container(crate::ScrollContainer::new(
            "still-viewport",
            &crate::ScrollController::from_signals(
                &signal,
                None,
                None,
                crate::ScrollAxis::Vertical,
            ),
        ));

        reveal_in_tree(
            &tree,
            "still-field",
            lumina::Rect::new(0.0, 0.0, 400.0, 300.0),
        );

        let mut state = signal.get();
        for _ in 0..60 {
            state.tick(1.0 / 60.0);
        }
        assert_eq!(state.offset(), 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // -----------------------------------------------------------------
    // on_interval — builder + state-machine helpers
    //
    // The fire/scheduling helpers are extracted as free functions so
    // the tests below can drive them with hand-built `IntervalCallback`
    // slices and synthetic `Instant`s, without constructing a real
    // `RunnerState` or running a winit event loop.
    // -----------------------------------------------------------------

    fn make_callback(counter: &Rc<Cell<u32>>) -> Box<dyn FnMut()> {
        let counter = counter.clone();
        Box::new(move || counter.set(counter.get() + 1))
    }

    fn make_interval(
        interval: Duration,
        next_wake: Instant,
        f: Box<dyn FnMut()>,
    ) -> IntervalCallback {
        IntervalCallback {
            interval,
            next_wake,
            f,
        }
    }

    #[test]
    fn an_app_hints_its_glyphs_and_blends_in_srgb_by_default() {
        let builder = crate::app("Test").build(|_cx| View::new());
        let config = &builder.renderer_config;
        assert_eq!(config.glyph_hinting, lumina::GlyphHinting::Hinted);
        assert_eq!(config.blend_space, lumina::BlendSpace::Srgb);
        assert_eq!(
            (
                config.max_backdrop_regions,
                config.glyph_atlas_size,
                config.glyph_atlas_max_size
            ),
            (None, None, None),
            "the engine's own defaults"
        );
    }

    #[test]
    fn renderer_options_reach_the_renderer_config() {
        let builder = crate::app("Test")
            .glyph_hinting(lumina::GlyphHinting::Unhinted)
            .blend_space(lumina::BlendSpace::Linear)
            .max_backdrop_regions(12)
            .glyph_atlas_size(2048)
            .glyph_atlas_max_size(8192)
            .build(|_cx| View::new());
        let config = &builder.renderer_config;
        assert_eq!(config.glyph_hinting, lumina::GlyphHinting::Unhinted);
        assert_eq!(config.blend_space, lumina::BlendSpace::Linear);
        assert_eq!(
            (
                config.max_backdrop_regions,
                config.glyph_atlas_size,
                config.glyph_atlas_max_size
            ),
            (Some(12), Some(2048), Some(8192))
        );
    }

    #[test]
    fn on_interval_registers_callback() {
        let builder = crate::app("Test")
            .on_interval(Duration::from_millis(100), || {})
            .build(|_cx| View::new());

        assert_eq!(builder.intervals.len(), 1);
        assert_eq!(builder.intervals[0].0, Duration::from_millis(100));
    }

    #[test]
    fn on_interval_multiple_callbacks_register_in_order() {
        let builder = crate::app("Test")
            .on_interval(Duration::from_millis(50), || {})
            .on_interval(Duration::from_millis(200), || {})
            .on_interval(Duration::from_millis(1000), || {})
            .build(|_cx| View::new());

        assert_eq!(builder.intervals.len(), 3);
        assert_eq!(builder.intervals[0].0, Duration::from_millis(50));
        assert_eq!(builder.intervals[1].0, Duration::from_millis(200));
        assert_eq!(builder.intervals[2].0, Duration::from_millis(1000));
    }

    #[test]
    fn on_interval_zero_is_clamped_to_one_millisecond() {
        let builder = crate::app("Test")
            .on_interval(Duration::ZERO, || {})
            .build(|_cx| View::new());

        assert_eq!(builder.intervals.len(), 1);
        assert_eq!(builder.intervals[0].0, Duration::from_millis(1));
    }

    #[test]
    fn fire_due_intervals_fires_when_deadline_passed() {
        let counter = Rc::new(Cell::new(0u32));
        let start = Instant::now();
        let mut intervals = vec![make_interval(
            Duration::from_millis(100),
            start + Duration::from_millis(100),
            make_callback(&counter),
        )];

        // Before deadline: nothing fires.
        fire_due_intervals(&mut intervals, start + Duration::from_millis(50));
        assert_eq!(counter.get(), 0);

        // At deadline: fires once.
        fire_due_intervals(&mut intervals, start + Duration::from_millis(100));
        assert_eq!(counter.get(), 1);
        // Reschedules from `now`, not from the original deadline.
        assert_eq!(intervals[0].next_wake, start + Duration::from_millis(200));

        // Past the new deadline: fires again.
        fire_due_intervals(&mut intervals, start + Duration::from_millis(250));
        assert_eq!(counter.get(), 2);
        assert_eq!(intervals[0].next_wake, start + Duration::from_millis(350));
    }

    #[test]
    fn fire_due_intervals_drops_missed_intervals_after_long_pause() {
        // Simulate system suspend / very slow frame: many intervals
        // worth of time has passed since the last fire. We should
        // fire ONCE, not catch up.
        let counter = Rc::new(Cell::new(0u32));
        let start = Instant::now();
        let mut intervals = vec![make_interval(
            Duration::from_millis(100),
            start + Duration::from_millis(100),
            make_callback(&counter),
        )];

        // Pretend a full second elapsed without firing.
        fire_due_intervals(&mut intervals, start + Duration::from_secs(1));
        assert_eq!(counter.get(), 1, "should fire once, not catch up");
        // Next deadline is rescheduled from the late `now`.
        assert_eq!(
            intervals[0].next_wake,
            start + Duration::from_secs(1) + Duration::from_millis(100)
        );
    }

    #[test]
    fn fire_due_intervals_handles_multiple_independent_callbacks() {
        let count_a = Rc::new(Cell::new(0u32));
        let count_b = Rc::new(Cell::new(0u32));
        let start = Instant::now();

        let mut intervals = vec![
            make_interval(
                Duration::from_millis(50),
                start + Duration::from_millis(50),
                make_callback(&count_a),
            ),
            make_interval(
                Duration::from_millis(200),
                start + Duration::from_millis(200),
                make_callback(&count_b),
            ),
        ];

        // At t=60ms: only A is due.
        fire_due_intervals(&mut intervals, start + Duration::from_millis(60));
        assert_eq!(count_a.get(), 1);
        assert_eq!(count_b.get(), 0);

        // At t=210ms: B is now due. A's next wake is now 60+50=110ms,
        // so it's also due.
        fire_due_intervals(&mut intervals, start + Duration::from_millis(210));
        assert_eq!(count_a.get(), 2);
        assert_eq!(count_b.get(), 1);
    }

    #[test]
    fn next_interval_wake_returns_earliest_deadline() {
        let start = Instant::now();
        let intervals = vec![
            make_interval(
                Duration::from_millis(500),
                start + Duration::from_millis(500),
                Box::new(|| {}),
            ),
            make_interval(
                Duration::from_millis(50),
                start + Duration::from_millis(50),
                Box::new(|| {}),
            ),
            make_interval(
                Duration::from_millis(200),
                start + Duration::from_millis(200),
                Box::new(|| {}),
            ),
        ];

        let earliest = next_interval_wake(&intervals).unwrap();
        assert_eq!(earliest, start + Duration::from_millis(50));
    }

    #[test]
    fn next_interval_wake_returns_none_for_empty_list() {
        let intervals: Vec<IntervalCallback> = Vec::new();
        assert!(next_interval_wake(&intervals).is_none());
    }

    #[test]
    fn fire_due_intervals_no_op_on_empty_list() {
        // Defensive: empty intervals must not panic or do anything weird.
        let mut intervals: Vec<IntervalCallback> = Vec::new();
        fire_due_intervals(&mut intervals, Instant::now());
        assert!(intervals.is_empty());
    }

    // -----------------------------------------------------------------
    // earliest_wake — unified deadline merge for about_to_wait
    //
    // Tests the helper that picks the earliest pending deadline across
    // cursor blink, tooltip delay, and periodic intervals so a single
    // `ControlFlow::WaitUntil` fires whichever is most urgent.
    // -----------------------------------------------------------------

    #[test]
    fn earliest_wake_returns_none_for_empty_slice() {
        let deadlines: [Option<Instant>; 0] = [];
        assert!(earliest_wake(&deadlines).is_none());
    }

    #[test]
    fn earliest_wake_returns_none_when_all_entries_are_none() {
        let deadlines = [None, None, None];
        assert!(earliest_wake(&deadlines).is_none());
    }

    #[test]
    fn earliest_wake_returns_only_some_when_one_entry_is_some() {
        let start = Instant::now();
        let only = start + Duration::from_millis(150);
        let deadlines = [None, Some(only), None];
        assert_eq!(earliest_wake(&deadlines), Some(only));
    }

    #[test]
    fn earliest_wake_returns_minimum_across_multiple_some_entries() {
        // The whole point of unification: a near-future interval must
        // not be preempted by a farther-future blink boundary just
        // because blink was registered first.
        let start = Instant::now();
        let blink = start + Duration::from_millis(200); // farther
        let tooltip = start + Duration::from_millis(120); // middle
        let interval = start + Duration::from_millis(50); // earliest
        let deadlines = [Some(blink), Some(tooltip), Some(interval)];
        assert_eq!(earliest_wake(&deadlines), Some(interval));
    }

    #[test]
    fn earliest_wake_skips_none_entries_when_picking_minimum() {
        let start = Instant::now();
        let a = start + Duration::from_millis(300);
        let b = start + Duration::from_millis(80);
        let deadlines = [Some(a), None, Some(b), None];
        assert_eq!(earliest_wake(&deadlines), Some(b));
    }

    #[test]
    fn earliest_wake_does_not_filter_past_deadlines() {
        // A subsystem signals "redraw immediately" by returning a
        // deadline at or before `now`. The unified caller must see
        // that past instant so it can request a redraw rather than
        // calling WaitUntil(<stale-instant>).
        let now = Instant::now();
        let already_due = now - Duration::from_millis(10);
        let future = now + Duration::from_millis(500);
        let deadlines = [Some(future), Some(already_due)];
        let earliest = earliest_wake(&deadlines).expect("non-empty");
        assert!(earliest <= now, "past deadline must propagate out");
        assert_eq!(earliest, already_due);
    }

    #[test]
    fn on_key_event_registers_callback() {
        let called = Rc::new(Cell::new(false));
        let called_clone = called.clone();

        let builder = crate::app("Test")
            .on_key_event(move |_key, _pressed, _mods| {
                called_clone.set(true);
            })
            .build(|_cx| View::new());

        assert_eq!(builder.key_event_fns.len(), 1);
    }

    #[test]
    fn on_key_event_multiple_callbacks() {
        let builder = crate::app("Test")
            .on_key_event(|_key, _pressed, _mods| {})
            .on_key_event(|_key, _pressed, _mods| {})
            .on_key_event(|_key, _pressed, _mods| {})
            .build(|_cx| View::new());

        assert_eq!(builder.key_event_fns.len(), 3);
    }

    #[test]
    fn key_event_callback_receives_press_and_release() {
        let log: Rc<RefCell<Vec<(Key, bool)>>> = Rc::new(RefCell::new(Vec::new()));
        let log_clone = log.clone();

        let mut fns: Vec<Box<dyn FnMut(Key, bool, Modifiers)>> =
            vec![Box::new(move |key, pressed, _mods| {
                log_clone.borrow_mut().push((key, pressed));
            })];

        // Simulate press
        let mods = Modifiers::none();
        for f in &mut fns {
            f(Key::Space, true, mods);
        }
        // Simulate release
        for f in &mut fns {
            f(Key::Space, false, mods);
        }

        let entries = log.borrow();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], (Key::Space, true));
        assert_eq!(entries[1], (Key::Space, false));
    }

    #[test]
    fn key_event_callback_receives_modifiers() {
        let captured: Rc<RefCell<Option<Modifiers>>> = Rc::new(RefCell::new(None));
        let captured_clone = captured.clone();

        let mut fns: Vec<Box<dyn FnMut(Key, bool, Modifiers)>> =
            vec![Box::new(move |_key, _pressed, mods| {
                *captured_clone.borrow_mut() = Some(mods);
            })];

        let mods = Modifiers {
            shift: true,
            ctrl: false,
            alt: true,
            meta: false,
        };
        for f in &mut fns {
            f(Key::A, true, mods);
        }

        let captured = captured.borrow();
        let m = captured.unwrap();
        assert!(m.shift);
        assert!(!m.ctrl);
        assert!(m.alt);
        assert!(!m.meta);
    }

    #[test]
    fn key_event_all_callbacks_fire() {
        let count = Rc::new(Cell::new(0u32));
        let c1 = count.clone();
        let c2 = count.clone();

        let mut fns: Vec<Box<dyn FnMut(Key, bool, Modifiers)>> = vec![
            Box::new(move |_k, _p, _m| c1.set(c1.get() + 1)),
            Box::new(move |_k, _p, _m| c2.set(c2.get() + 1)),
        ];

        for f in &mut fns {
            f(Key::Enter, true, Modifiers::none());
        }

        assert_eq!(count.get(), 2);
    }
}
