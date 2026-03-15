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

use std::sync::Arc;
use std::time::Instant;

use lumina::{Engine, Renderer, View, ViewTree, take_needs_rebuild};
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::Window;

use crate::overlay::StandardResolver;
use crate::theme::ThemeContext;

/// Context passed to the build function each frame.
pub struct AppContext {
    window: Arc<Window>,
    start_time: Instant,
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
    setup_fn: Option<Box<dyn FnOnce(&mut SetupContext)>>,
    build_fn: Option<Box<dyn FnMut(&AppContext) -> View>>,
    shortcuts: Vec<(KeyCode, Box<dyn FnMut()>)>,
}

impl AppBuilder {
    fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: 800,
            height: 600,
            min_width: None,
            min_height: None,
            setup_fn: None,
            build_fn: None,
            shortcuts: Vec::new(),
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
    pub fn shortcut(mut self, key: KeyCode, handler: impl FnMut() + 'static) -> Self {
        self.shortcuts.push((key, Box::new(handler)));
        self
    }

    /// Runs the application. This function blocks until the window is closed.
    pub fn run(self) {
        #[cfg(not(feature = "devtools"))]
        env_logger::init();

        let event_loop = EventLoop::new().expect("Failed to create event loop");
        event_loop.set_control_flow(ControlFlow::Poll);

        let mut runner = RunnerState {
            title: self.title,
            width: self.width,
            height: self.height,
            min_width: self.min_width,
            min_height: self.min_height,
            setup_fn: self.setup_fn,
            build_fn: self.build_fn.expect("build() must be called before run()"),
            shortcuts: self.shortcuts,
            window: None,
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            start_time: Instant::now(),
            #[cfg(feature = "devtools")]
            devtools: None,
            #[cfg(feature = "inspector")]
            inspector: crate::tools::Inspector::new(),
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
    setup_fn: Option<Box<dyn FnOnce(&mut SetupContext)>>,
    build_fn: Box<dyn FnMut(&AppContext) -> View>,
    shortcuts: Vec<(KeyCode, Box<dyn FnMut()>)>,

    // Framework
    window: Option<Arc<Window>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,
    start_time: Instant,

    #[cfg(feature = "devtools")]
    devtools: Option<lumina_devtools::DevToolsServer>,
    #[cfg(feature = "inspector")]
    inspector: crate::tools::Inspector,
    #[cfg(feature = "inspector")]
    inspector_panel: crate::tools::InspectorPanel,
}

impl RunnerState {
    fn rebuild(&mut self) {
        let window = match &self.window {
            Some(w) => w.clone(),
            None => return,
        };

        // Reset per-build ID counters so overlay/menu keys are deterministic
        crate::reset_build_ids();

        let cx = AppContext {
            window,
            start_time: self.start_time,
        };

        let view = (self.build_fn)(&cx);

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
            .with_inner_size(LogicalSize::new(self.width, self.height));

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

        self.rebuild();

        // Clear dirty flag so the initial build doesn't trigger an
        // immediate second rebuild next frame.
        let _ = take_needs_rebuild();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        if let (Some(renderer), Some(tree)) = (&mut self.renderer, &mut self.view_tree) {
            renderer.dispatch_event(tree, &event);
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed =>
            {
                // F12 toggles inspector (works even during text editing)
                #[cfg(feature = "inspector")]
                if matches!(event.physical_key, PhysicalKey::Code(KeyCode::F12)) {
                    self.inspector_panel.toggle();
                    return;
                }

                // Skip shortcuts when a text widget has focus
                if let (Some(renderer), Some(tree)) = (&self.renderer, &self.view_tree) {
                    if tree.focused_view_wants_ime(renderer.interaction_state()) {
                        return;
                    }
                }

                if let PhysicalKey::Code(code) = event.physical_key {
                    for (key, handler) in &mut self.shortcuts {
                        if *key == code {
                            handler();
                            return;
                        }
                    }
                }
            }

            WindowEvent::Resized(_) => {
                self.rebuild();
            }

            WindowEvent::RedrawRequested => {
                if take_needs_rebuild() {
                    self.rebuild();
                }

                #[cfg(feature = "inspector")]
                if let Some(tree) = &mut self.view_tree {
                    self.inspector_panel.update(tree, &self.inspector);
                }

                let Some(renderer) = &mut self.renderer else {
                    return;
                };
                let Some(tree) = &mut self.view_tree else {
                    return;
                };

                // Tick animations
                self.engine.update_timing();
                while self.engine.consume_tick() {
                    self.engine
                        .tick_animations(renderer.interaction_state_mut());
                    tree.update_overlay_animations(self.engine.tick_rate().as_secs_f32());
                }

                // Render
                let bg = ThemeContext::current_theme().colors().background;
                let clear_color = wgpu::Color {
                    r: bg.r as f64,
                    g: bg.g as f64,
                    b: bg.b as f64,
                    a: 1.0,
                };

                let time = self.start_time.elapsed().as_secs_f32();
                let result = renderer
                    .frame(clear_color, time)
                    .map(|frame| frame.animated_view_tree(tree).present());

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

            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
