//! Multi-window types and window manager handle for [`AppBuilder`](super::AppBuilder).
//!
//! Single-window apps (`lumina_ui::app("Title").build(|cx| ...).run()`) never
//! need to touch these types. Multi-window desktop apps can declare initial
//! secondary windows via [`AppBuilder::with_window`](super::AppBuilder::with_window),
//! or open, focus, and close windows dynamically through [`AppContext`](super::AppContext)
//! or [`WindowManager`].

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use lumina::{Color, Key, Modifiers, Signal, View, ViewTree};
#[cfg(not(target_arch = "wasm32"))]
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::WindowEvent;
#[cfg(not(target_arch = "wasm32"))]
use winit::window::Window;
use winit::window::WindowAttributes;

#[cfg(not(target_arch = "wasm32"))]
use super::FileDropEvent;
use super::{AppContext, BackgroundSource, SetupContext};

pub(crate) type WindowAttributesFn = Box<dyn Fn(WindowAttributes) -> WindowAttributes>;
pub(crate) type BuildFn = Box<dyn FnMut(&AppContext) -> View>;

/// Opaque identifier for an application window managed by the app runner.
///
/// The initial window created by [`app()`](super::app) is always
/// [`WindowId::PRIMARY`]. Secondary windows opened via
/// [`AppBuilder::with_window`](super::AppBuilder::with_window),
/// [`AppContext::open_window`](super::AppContext::open_window), or
/// [`SetupContext::open_window`](super::SetupContext::open_window) receive
/// distinct, monotonically increasing IDs that are never reused after close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(u64);

impl WindowId {
    /// Identifier of the primary application window created by [`app()`](super::app).
    pub const PRIMARY: Self = Self(0);

    /// Returns `true` if this handle refers to [`WindowId::PRIMARY`].
    pub const fn is_primary(self) -> bool {
        self.0 == 0
    }

    /// Returns the raw numeric identifier (useful for diagnostics or stable keys).
    pub const fn raw(self) -> u64 {
        self.0
    }

    pub(crate) const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

impl fmt::Display for WindowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_primary() {
            f.write_str("primary")
        } else {
            write!(f, "window-{}", self.0)
        }
    }
}

/// Controls when closing a window exits the application event loop.
///
/// Configured via [`AppBuilder::close_policy`](super::AppBuilder::close_policy).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ClosePolicy {
    /// Closing [`WindowId::PRIMARY`] exits the application (after consulting
    /// close handlers on open windows). Closing a secondary window closes only
    /// that window.
    ///
    /// This is the default, matching single-window apps and main-window plus
    /// utility-palette layouts.
    #[default]
    ExitOnPrimaryClose,
    /// Closing any window — including [`WindowId::PRIMARY`] — closes only that
    /// window; the application exits once the last open window closes.
    ///
    /// Ideal for document-based apps where multiple independent windows exist.
    ExitWhenAllClosed,
}

/// Specification for creating a secondary application window.
///
/// Pass to [`AppBuilder::with_window`](super::AppBuilder::with_window),
/// [`AppContext::open_window`](super::AppContext::open_window), or
/// [`SetupContext::open_window`](super::SetupContext::open_window).
/// Builder methods mirror [`AppBuilder`](super::AppBuilder).
pub struct WindowSpec {
    pub(crate) title: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) min_width: Option<u32>,
    pub(crate) min_height: Option<u32>,
    pub(crate) max_width: Option<u32>,
    pub(crate) max_height: Option<u32>,
    pub(crate) position: Option<(i32, i32)>,
    pub(crate) maximized: bool,
    pub(crate) resizable: Option<bool>,
    pub(crate) decorations: bool,
    pub(crate) transparent: bool,
    pub(crate) macos_chrome: Option<lumina::MacosWindowChrome>,
    pub(crate) window_attributes_fns: Vec<WindowAttributesFn>,
    pub(crate) background: Option<BackgroundSource>,
    pub(crate) scrollable: bool,
    pub(crate) direction: Option<lumina::Direction>,
    pub(crate) continuous_redraw: bool,
    pub(crate) renderer_config: lumina::RendererConfig,
    pub(crate) setup_fn: Option<Box<dyn FnOnce(&mut SetupContext)>>,
    pub(crate) command_fn: Option<Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) close_fn: Option<Box<dyn FnMut() -> bool>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) file_drop_fn: Option<Box<dyn FnMut(FileDropEvent)>>,
    pub(crate) event_fn: Option<Box<dyn FnMut(&WindowEvent)>>,
    pub(crate) key_event_fns: Vec<Box<dyn FnMut(Key, bool, Modifiers)>>,
    pub(crate) tick_fns: Vec<Box<dyn FnMut(f32)>>,
    pub(crate) after_tick_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) after_build_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) after_layout_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) frame_fns: Vec<Box<dyn FnMut(&ViewTree)>>,
}

impl WindowSpec {
    /// Creates a new secondary window specification with the given title and
    /// default size (`800×600`).
    pub fn new(title: impl Into<String>) -> Self {
        let mut renderer_config = lumina::RendererConfig::default();
        renderer_config.blend_space = lumina::BlendSpace::Srgb;
        Self {
            title: title.into(),
            width: 800,
            height: 600,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            position: None,
            maximized: false,
            resizable: None,
            decorations: true,
            transparent: false,
            macos_chrome: None,
            window_attributes_fns: Vec::new(),
            background: None,
            scrollable: false,
            direction: None,
            continuous_redraw: false,
            renderer_config,
            setup_fn: None,
            command_fn: None,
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
        }
    }

    /// Returns the configured initial title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the configured initial logical size `(width, height)`.
    pub fn configured_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns the configured initial logical outer position `(x, y)`, if set.
    pub fn configured_position(&self) -> Option<(i32, i32)> {
        self.position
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

    /// Sets the maximum window size in logical pixels.
    pub fn max_size(mut self, width: u32, height: u32) -> Self {
        self.max_width = Some(width);
        self.max_height = Some(height);
        self
    }

    /// Sets the initial outer window position in logical screen coordinates.
    pub fn position(mut self, x: i32, y: i32) -> Self {
        self.position = Some((x, y));
        self
    }

    /// Starts the window maximized.
    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    /// Sets whether the window is resizable. Defaults to `true`.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = Some(resizable);
        self
    }

    /// Enables or disables native OS window decorations (titlebar and frame).
    /// Defaults to `true`.
    pub fn decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    /// Enables or disables a transparent OS window and swapchain surface.
    pub fn transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self.renderer_config.transparent = transparent;
        self
    }

    /// Configures native macOS window chrome (unified transparent titlebar,
    /// relocated traffic lights, behind-window vibrancy, and floating utility
    /// window styling) for this secondary window.
    ///
    /// On macOS, automatically enables [`transparent`](Self::transparent)`(true)`
    /// when `chrome.vibrancy` is `Some` so behind-window blur shows through
    /// translucent surfaces out of the box. On non-macOS targets, chrome
    /// overrides are ignored cleanly and the window keeps its configured
    /// (default opaque) surface.
    pub fn macos_chrome(mut self, chrome: lumina::MacosWindowChrome) -> Self {
        #[cfg(target_os = "macos")]
        if chrome.vibrancy.is_some() {
            self.transparent = true;
            self.renderer_config.transparent = true;
        }
        self.macos_chrome = Some(chrome);
        self
    }

    /// Enables a unified transparent macOS titlebar (full-size content view,
    /// transparent titlebar, hidden native title), preserving any previously
    /// configured traffic-light inset, vibrancy, or utility-window settings.
    pub fn unified_titlebar(mut self) -> Self {
        let chrome = self
            .macos_chrome
            .get_or_insert_with(lumina::MacosWindowChrome::default);
        let inset = chrome.titlebar.as_ref().and_then(|t| t.traffic_light_inset);
        let mut style = lumina::MacosTitlebarStyle::unified();
        style.traffic_light_inset = inset;
        chrome.titlebar = Some(style);
        self
    }

    /// Sets the macOS traffic-light button inset `[x, y]` in logical points
    /// from the top-left of this window.
    ///
    /// If no titlebar style has been configured yet, enables
    /// [`MacosTitlebarStyle::unified`](lumina::MacosTitlebarStyle::unified).
    pub fn traffic_light_inset(mut self, x: f64, y: f64) -> Self {
        let chrome = self
            .macos_chrome
            .get_or_insert_with(lumina::MacosWindowChrome::default);
        let titlebar = chrome
            .titlebar
            .get_or_insert_with(lumina::MacosTitlebarStyle::unified);
        titlebar.traffic_light_inset = Some([x, y]);
        self
    }

    /// Enables a behind-window macOS `NSVisualEffectView` vibrancy underlay
    /// with `material`. On macOS, automatically enables a transparent window
    /// surface so translucent Lumina regions reveal the blurred desktop behind
    /// them; on non-macOS targets, this is a clean no-op and leaves window
    /// transparency unchanged.
    pub fn macos_vibrancy(mut self, material: lumina::MacosVibrancyMaterial) -> Self {
        #[cfg(target_os = "macos")]
        {
            self.transparent = true;
            self.renderer_config.transparent = true;
        }
        let chrome = self
            .macos_chrome
            .get_or_insert_with(lumina::MacosWindowChrome::default);
        chrome.vibrancy = Some(lumina::MacosVibrancy::new(material));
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

    /// Sets whether the window's root content is wrapped in a vertical scroll
    /// container (default: `false`).
    pub fn scroll(mut self, enabled: bool) -> Self {
        self.scrollable = enabled;
        self
    }

    /// Sets the root layout and text direction for this window.
    pub fn direction(mut self, direction: lumina::Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Sets the color space alpha blending and compositing run in for this window.
    pub fn blend_space(mut self, space: lumina::BlendSpace) -> Self {
        self.renderer_config.blend_space = space;
        self
    }

    /// Sets the requested output color gamut for this window's swapchain.
    pub fn color_gamut(mut self, gamut: lumina::ColorGamut) -> Self {
        self.renderer_config.color_gamut = gamut;
        if gamut.is_wide() {
            self.renderer_config.blend_space = lumina::BlendSpace::Linear;
        }
        self
    }

    /// Sets how many backdrop-blur regions a frame may render in this window.
    pub fn max_backdrop_regions(mut self, regions: usize) -> Self {
        self.renderer_config =
            std::mem::take(&mut self.renderer_config).with_max_backdrop_regions(regions);
        self
    }

    /// Disables idle frame suppression for this window, rendering every frame
    /// while visible.
    pub fn continuous_redraw(mut self) -> Self {
        self.continuous_redraw = true;
        self
    }

    /// Customizes the underlying `winit::window::WindowAttributes` before the
    /// OS window is created.
    pub fn window_attributes(
        mut self,
        configure: impl Fn(WindowAttributes) -> WindowAttributes + 'static,
    ) -> Self {
        self.window_attributes_fns.push(Box::new(configure));
        self
    }

    /// Registers a one-time setup callback invoked after this window's renderer
    /// is created and before its first build.
    pub fn on_setup(mut self, f: impl FnOnce(&mut SetupContext) + 'static) -> Self {
        self.setup_fn = Some(Box::new(f));
        self
    }

    /// Registers a close handler for this window. Return `true` to allow
    /// closing, `false` to cancel.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn on_close(mut self, f: impl FnMut() -> bool + 'static) -> Self {
        self.close_fn = Some(Box::new(f));
        self
    }

    /// Registers a handler for OS-level file drag-and-drop events on this window.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn on_file_drop(mut self, f: impl FnMut(FileDropEvent) + 'static) -> Self {
        self.file_drop_fn = Some(Box::new(f));
        self
    }

    /// Registers an observer for raw `winit` window events delivered to this window.
    pub fn on_window_event(mut self, f: impl FnMut(&WindowEvent) + 'static) -> Self {
        self.event_fn = Some(Box::new(f));
        self
    }

    /// Registers a key event callback firing for presses and releases while
    /// this window is focused.
    pub fn on_key_event(mut self, f: impl FnMut(Key, bool, Modifiers) + 'static) -> Self {
        self.key_event_fns.push(Box::new(f));
        self
    }

    /// Registers a window-scoped fallback handler for
    /// [`StandardCommand`](lumina::StandardCommand) values not consumed by the
    /// focused view in this window (runs before the app-level `on_command`).
    pub fn on_command(mut self, f: impl FnMut(lumina::StandardCommand) -> bool + 'static) -> Self {
        self.command_fn = Some(Box::new(f));
        self
    }

    /// Registers a fixed-timestep tick callback (240 Hz while awake) for this window.
    pub fn on_tick(mut self, f: impl FnMut(f32) + 'static) -> Self {
        self.tick_fns.push(Box::new(f));
        self
    }

    /// Registers a per-frame callback invoked after physics ticks and scroll
    /// offsets on this window's [`ViewTree`].
    pub fn after_tick(mut self, f: impl FnMut(&mut ViewTree) + 'static) -> Self {
        self.after_tick_fns.push(Box::new(f));
        self
    }

    /// Registers a callback invoked after each UI rebuild on this window's [`ViewTree`].
    pub fn after_build(mut self, f: impl FnMut(&mut ViewTree) + 'static) -> Self {
        self.after_build_fns.push(Box::new(f));
        self
    }

    /// Registers a callback invoked after each layout pass on this window's [`ViewTree`].
    pub fn after_layout(mut self, f: impl FnMut(&mut ViewTree) + 'static) -> Self {
        self.after_layout_fns.push(Box::new(f));
        self
    }

    /// Registers a per-frame read-only observer for this window's [`ViewTree`].
    pub fn on_frame(mut self, f: impl FnMut(&ViewTree) + 'static) -> Self {
        self.frame_fns.push(Box::new(f));
        self
    }

    /// Builds `winit::window::WindowAttributes` matching this specification.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn to_window_attributes(&self) -> WindowAttributes {
        let attrs = Window::default_attributes()
            .with_title(&self.title)
            .with_maximized(self.maximized)
            .with_resizable(self.resizable.unwrap_or(true))
            .with_decorations(self.decorations)
            .with_transparent(self.transparent);
        #[cfg(not(target_os = "ios"))]
        let attrs = attrs.with_inner_size(LogicalSize::new(self.width, self.height));
        let attrs = if let (Some(w), Some(h)) = (self.min_width, self.min_height) {
            attrs.with_min_inner_size(LogicalSize::new(w, h))
        } else {
            attrs
        };
        let attrs = if let (Some(w), Some(h)) = (self.max_width, self.max_height) {
            attrs.with_max_inner_size(LogicalSize::new(w, h))
        } else {
            attrs
        };
        let attrs = if let Some((x, y)) = self.position {
            attrs.with_position(LogicalPosition::new(x, y))
        } else {
            attrs
        };
        #[cfg(target_os = "macos")]
        let attrs = super::apply_macos_chrome_window_attributes(attrs, self.macos_chrome.as_ref());
        self.window_attributes_fns
            .iter()
            .fold(attrs, |acc, configure| configure(acc))
    }
}

pub(crate) enum WindowCommand {
    #[cfg(not(target_arch = "wasm32"))]
    Open {
        id: WindowId,
        spec: Box<WindowSpec>,
        build: BuildFn,
    },
    Close(WindowId),
    Focus(WindowId),
    SetTitle(WindowId, String),
    SetMacosChrome(WindowId, lumina::MacosWindowChrome),
    BeginOutboundDrag(WindowId, lumina::OutboundDragPayload),
}

struct WindowManagerInner {
    next_id: Cell<u64>,
    open_windows: Signal<Vec<WindowId>>,
    titles: RefCell<HashMap<WindowId, String>>,
    titles_rev: Signal<u64>,
    commands: RefCell<Vec<WindowCommand>>,
    #[cfg(not(target_arch = "wasm32"))]
    proxy: RefCell<Option<winit::event_loop::EventLoopProxy<()>>>,
}

/// Cloneable handle for opening, closing, focusing, and inspecting application
/// windows at runtime.
///
/// Obtain one via [`AppContext::windows`](super::AppContext::windows) or
/// [`SetupContext::windows`](super::SetupContext::windows), or call the
/// convenience wrappers directly on [`AppContext`](super::AppContext).
#[derive(Clone)]
pub struct WindowManager {
    inner: Rc<WindowManagerInner>,
}

impl Default for WindowManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowManager {
    pub(crate) fn new() -> Self {
        Self {
            inner: Rc::new(WindowManagerInner {
                next_id: Cell::new(1),
                open_windows: Signal::new(Vec::new()),
                titles: RefCell::new(HashMap::new()),
                titles_rev: Signal::new(0),
                commands: RefCell::new(Vec::new()),
                #[cfg(not(target_arch = "wasm32"))]
                proxy: RefCell::new(None),
            }),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn set_event_loop_proxy(&self, proxy: winit::event_loop::EventLoopProxy<()>) {
        *self.inner.proxy.borrow_mut() = Some(proxy);
    }

    pub(crate) fn wake_loop(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(proxy) = self.inner.proxy.borrow().as_ref() {
            let _ = proxy.send_event(());
        }
    }

    pub(crate) fn alloc_id(&self) -> WindowId {
        let next = self.inner.next_id.get();
        self.inner.next_id.set(next.saturating_add(1));
        WindowId::from_raw(next)
    }

    pub(crate) fn mark_opened(&self, id: WindowId, title: String) {
        self.inner.titles.borrow_mut().insert(id, title);
        self.inner
            .titles_rev
            .update(|rev| *rev = rev.wrapping_add(1));
        self.inner.open_windows.update(|ids| {
            if !ids.contains(&id) {
                ids.push(id);
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn mark_closed(&self, id: WindowId) {
        self.inner.titles.borrow_mut().remove(&id);
        self.inner
            .titles_rev
            .update(|rev| *rev = rev.wrapping_add(1));
        self.inner.open_windows.update(|ids| {
            ids.retain(|&existing| existing != id);
        });
    }

    pub(crate) fn record_title(&self, id: WindowId, title: String) {
        let changed = {
            let mut map = self.inner.titles.borrow_mut();
            if map.get(&id).is_some_and(|existing| existing == &title) {
                false
            } else {
                map.insert(id, title);
                true
            }
        };
        if changed {
            self.inner
                .titles_rev
                .update(|rev| *rev = rev.wrapping_add(1));
        }
    }

    pub(crate) fn drain_commands(&self) -> Vec<WindowCommand> {
        self.inner.commands.borrow_mut().drain(..).collect()
    }

    /// Queues creation of a new secondary window and wakes the event loop so
    /// it materializes on the next turn.
    ///
    /// Returns the new window's [`WindowId`] immediately so callers can store
    /// it for subsequent [`focus_window`](Self::focus_window) or
    /// [`close_window`](Self::close_window) calls. Works from `on_setup`,
    /// button `on_click`, menu actions, and shortcuts.
    ///
    /// On `wasm32`, browsers are single-canvas per tab: logs a warning and
    /// returns a handle that remains closed.
    pub fn open_window(
        &self,
        spec: WindowSpec,
        build: impl FnMut(&AppContext) -> View + 'static,
    ) -> WindowId {
        let id = self.alloc_id();
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (spec, build);
            tracing::warn!("open_window is not supported on wasm32 (single-canvas tab)");
            id
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.inner.commands.borrow_mut().push(WindowCommand::Open {
                id,
                spec: Box::new(spec),
                build: Box::new(build),
            });
            self.wake_loop();
            id
        }
    }

    /// Requests closing the window identified by `id`.
    ///
    /// Routes through that window's `on_close` handler and honors the app's
    /// [`ClosePolicy`]. No-op if `id` is not currently open.
    pub fn close_window(&self, id: WindowId) {
        self.inner
            .commands
            .borrow_mut()
            .push(WindowCommand::Close(id));
        self.wake_loop();
    }

    /// Requests OS focus for the window identified by `id` (un-minimizing it
    /// first if minimized). No-op if `id` is not currently open.
    pub fn focus_window(&self, id: WindowId) {
        self.inner
            .commands
            .borrow_mut()
            .push(WindowCommand::Focus(id));
        self.wake_loop();
    }

    /// Updates the OS title of the window identified by `id`.
    pub fn set_window_title(&self, id: WindowId, title: impl Into<String>) {
        let title = title.into();
        self.record_title(id, title.clone());
        self.inner
            .commands
            .borrow_mut()
            .push(WindowCommand::SetTitle(id, title));
        self.wake_loop();
    }

    /// Updates the native macOS window chrome (titlebar, traffic lights,
    /// vibrancy, and utility-window styling) of the window identified by `id`.
    ///
    /// No-op on non-macOS targets or if `id` is not currently open.
    pub fn set_macos_chrome(&self, id: WindowId, chrome: lumina::MacosWindowChrome) {
        self.inner
            .commands
            .borrow_mut()
            .push(WindowCommand::SetMacosChrome(id, chrome));
        self.wake_loop();
    }

    /// Starts an outbound OS drag-and-drop session carrying `payload` from the
    /// window identified by `id`.
    ///
    /// No-op on unsupported targets or if `id` is not currently open.
    pub fn begin_outbound_drag(&self, id: WindowId, payload: lumina::OutboundDragPayload) {
        self.inner
            .commands
            .borrow_mut()
            .push(WindowCommand::BeginOutboundDrag(id, payload));
        self.wake_loop();
    }

    /// Returns `true` if `id` is currently open.
    ///
    /// Reactive: calling this inside a build, `component()`, or `menu_bar()`
    /// closure automatically subscribes to window open/close updates.
    pub fn is_window_open(&self, id: WindowId) -> bool {
        self.inner.open_windows.with(|ids| ids.contains(&id))
    }

    /// Returns the IDs of all currently open windows in creation order.
    ///
    /// Reactive: calling this inside a build, `component()`, or `menu_bar()`
    /// closure automatically subscribes to window open/close updates.
    pub fn open_window_ids(&self) -> Vec<WindowId> {
        self.inner.open_windows.get()
    }

    /// Returns the reactive [`Signal<Vec<WindowId>>`] listing all open windows
    /// in creation order.
    pub fn open_windows_signal(&self) -> Signal<Vec<WindowId>> {
        self.inner.open_windows.clone()
    }

    /// Returns the current title of `id` if it is open.
    ///
    /// Reactive: subscribes to title updates as well as window open/close.
    pub fn window_title(&self, id: WindowId) -> Option<String> {
        let _ = self.inner.titles_rev.get();
        self.inner.titles.borrow().get(&id).cloned()
    }
}

/// Snapshot metadata for one open window, structured for future
/// `lumina-devtools` multi-window inspection (`ListWindows` / `SelectWindow`).
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub(crate) struct WindowSummary {
    pub(crate) id: WindowId,
    pub(crate) title: String,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) focused: bool,
    pub(crate) is_primary: bool,
}
