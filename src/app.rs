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
//!                 .gap(8.0)
//!                 .into()
//!         })
//!         .run();
//! }
//! ```

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use lumina::{Color, Effect, Engine, Key, Renderer, Shortcut, ShortcutRegistry, Signal, View, ViewTree};
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::Window;

use crate::overlay::StandardResolver;
use crate::theme::ThemeContext;

/// A cloneable, `Send` handle for posting closures to the main thread.
///
/// Background threads can use this to safely update signals after completing
/// async work. Closures sent through this channel run on the main thread
/// during the next frame, where signal updates are safe.
///
/// Obtained via [`AppContext::main_thread_sender()`].
#[derive(Clone)]
pub struct MainThreadSender {
    tx: std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>,
}

impl MainThreadSender {
    /// Sends a closure to be executed on the main thread.
    ///
    /// The closure runs during the next frame's `RedrawRequested` handling,
    /// before the rebuild check. Signal updates inside the closure trigger
    /// rebuilds naturally.
    pub fn send(&self, f: impl FnOnce() + Send + 'static) {
        let _ = self.tx.send(Box::new(f));
    }
}

/// An OS-level file drag-and-drop event.
///
/// Winit sends one event per file, so multi-file drops produce
/// multiple `Dropped` events in sequence.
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
    main_thread_sender: MainThreadSender,
}

impl AppContext {
    /// Returns the window.
    pub fn window(&self) -> &Window {
        &self.window
    }

    /// Elapsed time since the app started, in seconds.
    pub fn elapsed(&self) -> f32 {
        self.start_time.elapsed().as_secs_f32()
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
    close_fn: Option<Box<dyn FnMut() -> bool>>,
    file_drop_fn: Option<Box<dyn FnMut(FileDropEvent)>>,
    event_fn: Option<Box<dyn FnMut(&WindowEvent)>>,
    tick_fns: Vec<Box<dyn FnMut(f32)>>,
    after_build_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    frame_fns: Vec<Box<dyn FnMut(&ViewTree)>>,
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
            close_fn: None,
            file_drop_fn: None,
            event_fn: None,
            tick_fns: Vec::new(),
            after_build_fns: Vec::new(),
            frame_fns: Vec::new(),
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

    /// Registers a fixed-timestep tick callback (called at 240 Hz).
    ///
    /// Use this for scroll physics, custom animation, or any per-tick logic.
    /// The `dt` parameter is the fixed timestep interval in seconds.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let scroll = ScrollController::new(400.0, 1500.0);
    ///
    /// lumina_ui::app("Scroll Demo")
    ///     .on_tick({
    ///         let mut scroll = scroll.clone();
    ///         move |dt| scroll.tick(dt)
    ///     })
    ///     .build(move |_cx| { /* ... */ })
    ///     .run();
    /// ```
    pub fn on_tick(mut self, f: impl FnMut(f32) + 'static) -> Self {
        self.tick_fns.push(Box::new(f));
        self
    }

    /// Registers a callback that runs after each UI rebuild.
    ///
    /// Use this to apply scroll offsets or other ViewTree modifications
    /// that must happen after `set_root()`.
    ///
    /// # Example
    ///
    /// ```ignore
    /// lumina_ui::app("Scroll Demo")
    ///     .after_build({
    ///         let scroll = scroll.clone();
    ///         move |tree| {
    ///             apply_scroll_offset(tree, scroll.offset(), content_h, viewport_h);
    ///         }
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

    /// Runs the application. This function blocks until the window is closed.
    pub fn run(self) {
        #[cfg(not(feature = "devtools"))]
        env_logger::init();

        let event_loop = EventLoop::new().expect("Failed to create event loop");
        event_loop.set_control_flow(ControlFlow::Poll);

        // Main-thread callback channel for background tasks
        let (main_tx, main_rx) = std::sync::mpsc::channel();
        let main_thread_sender = MainThreadSender { tx: main_tx };

        // Build display-only registry for shortcut_overlay()
        let shortcut_registry = Rc::new({
            let mut reg = ShortcutRegistry::new();
            for entry in &self.shortcuts {
                reg.register(entry.shortcut.clone(), entry.name.clone());
            }
            reg
        });

        let mut runner = RunnerState {
            title: self.title,
            width: self.width,
            height: self.height,
            min_width: self.min_width,
            min_height: self.min_height,
            maximized: self.maximized,
            resizable: self.resizable,
            background: self.background,
            setup_fn: self.setup_fn,
            build_fn: Rc::new(RefCell::new(
                self.build_fn.expect("build() must be called before run()"),
            )),
            shortcuts: self.shortcuts,
            shortcut_registry,
            close_fn: self.close_fn,
            file_drop_fn: self.file_drop_fn,
            event_fn: self.event_fn,
            modifiers: winit::keyboard::ModifiersState::empty(),
            tick_fns: self.tick_fns,
            after_build_fns: self.after_build_fns,
            frame_fns: self.frame_fns,
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            start_time: Instant::now(),
            pending_view: Rc::new(RefCell::new(None)),
            needs_rebuild: Rc::new(Cell::new(false)),
            main_thread_sender,
            main_thread_rx: main_rx,
            _build_effect: None,
            #[cfg(feature = "devtools")]
            devtools: None,
            #[cfg(feature = "inspector")]
            inspector: lumina::Inspector::new(),
            #[cfg(feature = "inspector")]
            inspector_panel: crate::tools::InspectorPanel::new(),
        };

        event_loop.run_app(&mut runner).expect("Event loop error");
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
    close_fn: Option<Box<dyn FnMut() -> bool>>,
    file_drop_fn: Option<Box<dyn FnMut(FileDropEvent)>>,
    event_fn: Option<Box<dyn FnMut(&WindowEvent)>>,
    modifiers: winit::keyboard::ModifiersState,
    tick_fns: Vec<Box<dyn FnMut(f32)>>,
    after_build_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    frame_fns: Vec<Box<dyn FnMut(&ViewTree)>>,

    // Framework
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,
    start_time: Instant,

    // Build tracking — Effect-based dependency tracking.
    //
    // The build function runs inside an Effect, which tracks which signals
    // were read (via Signal::get()). Only those signals trigger rebuilds.
    // Widget-internal signals (menu open state, hover highlights, etc.) are
    // created during build but NOT read, so they don't trigger rebuilds.
    // This matches the old per-example pattern where only user-facing signals
    // (e.g. dark_mode) triggered set_root().
    pending_view: Rc<RefCell<Option<View>>>,
    needs_rebuild: Rc<Cell<bool>>,
    main_thread_sender: MainThreadSender,
    main_thread_rx: std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>,
    _build_effect: Option<Effect>,

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,
    #[cfg(feature = "inspector")]
    inspector: lumina::Inspector,
    #[cfg(feature = "inspector")]
    inspector_panel: crate::tools::InspectorPanel,
}

impl RunnerState {
    /// Creates (or recreates) the build Effect.
    ///
    /// The Effect runs the build function immediately (producing a pending View)
    /// and tracks which signals were read. When those signals change later, the
    /// Effect re-runs automatically, producing a new pending View.
    ///
    /// This is the key mechanism for selective rebuilds: only signals read during
    /// the build function trigger rebuilds. Widget-internal signals (menu open/close,
    /// submenu visibility, hover highlights) are NOT read during build and thus
    /// don't trigger rebuilds — they're consumed by the overlay resolver each frame.
    fn create_build_effect(&mut self) {
        // Drop old effect first (cleans up signal subscriptions)
        self._build_effect = None;

        let build_fn = self.build_fn.clone();
        let pending_view = self.pending_view.clone();
        let needs_rebuild = self.needs_rebuild.clone();
        let window = self.window.clone().unwrap();
        let start_time = self.start_time;
        let shortcut_registry = self.shortcut_registry.clone();
        let main_thread_sender = self.main_thread_sender.clone();

        self._build_effect = Some(Effect::new(move || {
            crate::reset_build_ids();
            let cx = AppContext {
                window: window.clone(),
                start_time,
                shortcut_registry: shortcut_registry.clone(),
                main_thread_sender: main_thread_sender.clone(),
            };
            let view = (build_fn.borrow_mut())(&cx);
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

        if let Some(ref mut tree) = self.view_tree {
            if let Err(e) = tree.set_root(view) {
                eprintln!("Failed to set root: {e}");
            }
        } else {
            match ViewTree::new(view) {
                Ok(mut tree) => {
                    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
                    self.view_tree = Some(tree);
                }
                Err(e) => eprintln!("Failed to create ViewTree: {e}"),
            }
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

impl winit::application::ApplicationHandler for RunnerState {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let mut attrs = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(LogicalSize::new(self.width, self.height))
            .with_maximized(self.maximized)
            .with_resizable(self.resizable.unwrap_or(true));

        if let (Some(w), Some(h)) = (self.min_width, self.min_height) {
            attrs = attrs.with_min_inner_size(LogicalSize::new(w, h));
        }

        let (mut renderer, window) =
            pollster::block_on(Renderer::create_window(attrs, event_loop))
                .expect("Failed to create renderer");

        self.window = Some(window.clone());

        // Run user setup (icon loading, theme configuration, etc.)
        if let Some(setup) = self.setup_fn.take() {
            let mut ctx = SetupContext {
                renderer: &mut renderer,
                window: &window,
            };
            setup(&mut ctx);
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
                Ok(()) => self.devtools = Some(dt),
                Err(e) => eprintln!("Failed to start devtools server: {e}"),
            }
        }

        // Create the build Effect — runs build_fn immediately, tracks signal deps
        self.create_build_effect();
        self.apply_pending_view();
        self.needs_rebuild.set(false);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        // User event hook — observes all events before built-in handling
        if let Some(f) = &mut self.event_fn {
            f(&event);
        }

        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            renderer.dispatch_event(tree, &event);
        }

        match event {
            WindowEvent::CloseRequested => {
                let should_close = match &mut self.close_fn {
                    Some(f) => f(),
                    None => true,
                };
                if should_close {
                    event_loop.exit();
                }
            }

            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed =>
            {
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
                    let ctrl = self.modifiers.control_key();
                    let shift = self.modifiers.shift_key();
                    let alt = self.modifiers.alt_key();
                    let cmd = self.modifiers.super_key();

                    // Global shortcuts fire even when a text widget has focus
                    for entry in &mut self.shortcuts {
                        if entry.global
                            && entry.shortcut.matches(key.clone(), ctrl, shift, alt, cmd)
                        {
                            (entry.handler)();
                            return;
                        }
                    }

                    // Skip normal shortcuts when a text widget has focus
                    if let (Some(renderer), Some(tree)) =
                        (&self.renderer, &self.view_tree)
                    {
                        if tree.focused_view_wants_ime(renderer.interaction_state()) {
                            return;
                        }
                    }

                    for entry in &mut self.shortcuts {
                        if !entry.global
                            && entry.shortcut.matches(key.clone(), ctrl, shift, alt, cmd)
                        {
                            (entry.handler)();
                            return;
                        }
                    }
                }
            }

            WindowEvent::Resized(_) => {
                // Window size isn't a signal, so the Effect won't catch it.
                // Recreate the Effect to force a rebuild with the new size.
                self.create_build_effect();
                self.apply_pending_view();
                self.needs_rebuild.set(false);
            }

            WindowEvent::RedrawRequested => {
                // Drain main-thread callback channel (background task results)
                while let Ok(f) = self.main_thread_rx.try_recv() {
                    f();
                }

                if self.needs_rebuild.get() {
                    self.needs_rebuild.set(false);
                    self.apply_pending_view();
                }

                #[cfg(feature = "inspector")]
                if let Some(tree) = &mut self.view_tree {
                    self.inspector_panel.update(tree, &mut self.inspector);
                }

                // Tick animations and user callbacks
                if let (Some(renderer), Some(tree)) =
                    (&mut self.renderer, &mut self.view_tree)
                {
                    self.engine.update_timing();
                    let dt = self.engine.tick_rate().as_secs_f32();
                    while self.engine.consume_tick() {
                        self.engine
                            .tick_animations(renderer.interaction_state_mut());
                        tree.update_overlay_animations(dt);
                        for f in &mut self.tick_fns {
                            f(dt);
                        }
                    }
                }

                // Per-frame callbacks (read-only ViewTree access, e.g. drag position)
                if let Some(tree) = &self.view_tree {
                    for f in &mut self.frame_fns {
                        f(tree);
                    }
                }

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                // Layout (resolves overlays, measures text)
                let (w, h) = renderer.size();
                if let Err(e) = renderer.layout_view_tree(tree, w, h) {
                    eprintln!("Layout error: {e}");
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

                let time = self.start_time.elapsed().as_secs_f32();
                let result = renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.animated_clipped_view_tree(tree, 1.0).present());

                match result {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => eprintln!("Render error: {e}"),
                    Err(e) => eprintln!("Frame error: {e}"),
                }

                #[cfg(feature = "devtools")]
                if let (Some(dt), Some(tree)) = (&self.devtools, &self.view_tree) {
                    dt.tick(tree, self.renderer.as_mut());
                }

                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = mods.state();
            }

            WindowEvent::HoveredFile(path) => {
                if let Some(f) = &mut self.file_drop_fn {
                    f(FileDropEvent::Hovered { path });
                }
            }

            WindowEvent::DroppedFile(path) => {
                if let Some(f) = &mut self.file_drop_fn {
                    f(FileDropEvent::Dropped { path });
                }
            }

            WindowEvent::HoveredFileCancelled => {
                if let Some(f) = &mut self.file_drop_fn {
                    f(FileDropEvent::Cancelled);
                }
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
